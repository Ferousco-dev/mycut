// mycut-av: MyCut's export engine, built on Apple's AVFoundation and Core Image.
//
//   mycut-av export <plan.json> <out.mp4>
//   mycut-av transcribe <plan.json> <words.json>
//   mycut-av fetch <https url> <out file> <max bytes>
//
// transcribe mixes the plan's sound and runs the Mac's own speech
// recognition on it (fully on this Mac, nothing is sent anywhere). It
// writes the words with their timeline times as JSON.
//
// The plan is written by crates/media from a checked project. Progress goes
// to stdout as "progress 0.42" lines, then "done". Failures print one line,
// "error <code> <message>", and exit with status 1. Nothing else is printed.

import AVFoundation
import AppKit
import CoreImage
import Foundation
import Speech

// MARK: - Plan (mirrors crates/media/src/plan.rs)

struct Plan: Decodable {
    let width: Int
    let height: Int
    let fpsNum: Int32
    let fpsDen: Int64
    let duration: Double
    let codec: String
    let layers: [Layer]
    let audio: [Sound]
}

struct Layer: Decodable { let clips: [Item] }

struct Look: Decodable {
    let brightness: Double
    let contrast: Double
    let saturation: Double
    let warmth: Double
    let blur: Double
    let vignette: Double
    let filter: String
    let film: String?
    let filmAmount: Double
}

// MARK: - Film looks (.cube colour tables)

/// Colour tables read once per export, shared by the compositor threads.
final class Cubes: @unchecked Sendable {
    static let shared = Cubes()
    private var cache: [String: (Int, Data)] = [:]
    private let lock = NSLock()

    func table(_ path: String) -> (Int, Data)? {
        lock.lock()
        defer { lock.unlock() }
        if let hit = cache[path] { return hit }
        guard let parsed = parseCube(path) else { return nil }
        cache[path] = parsed
        return parsed
    }
}

/// Reads a .cube file into Core Image's colour cube layout (RGBA floats, red fastest).
func parseCube(_ path: String) -> (Int, Data)? {
    guard let text = try? String(contentsOfFile: path, encoding: .utf8) else { return nil }
    var size = 0
    var values: [Float] = []
    for raw in text.split(whereSeparator: \.isNewline) {
        let line = raw.trimmingCharacters(in: .whitespaces)
        if line.isEmpty || line.hasPrefix("#") { continue }
        if line.hasPrefix("LUT_3D_SIZE") {
            size = Int(line.split(separator: " ").last ?? "") ?? 0
            guard (2...128).contains(size) else { return nil }
            values.reserveCapacity(size * size * size * 4)
            continue
        }
        let parts = line.split(separator: " ").compactMap { Float($0) }
        if parts.count == 3, size > 0 {
            values.append(contentsOf: [parts[0], parts[1], parts[2], 1])
        }
    }
    guard size > 0, values.count == size * size * size * 4 else { return nil }
    return (size, values.withUnsafeBufferPointer { Data(buffer: $0) })
}

func withFilm(_ image: CIImage, path: String, amount: Double) -> CIImage {
    guard let (size, data) = Cubes.shared.table(path),
          let space = CGColorSpace(name: CGColorSpace.sRGB) else { return image }
    let graded = filtered("CIColorCubeWithColorSpace", image, [
        "inputCubeDimension": size, "inputCubeData": data, "inputColorSpace": space,
    ])
    if amount >= 0.999 { return graded }
    return filtered("CIDissolveTransition", image, [kCIInputTargetImageKey: graded, kCIInputTimeKey: max(0, amount)])
}

struct TextSpec: Decodable {
    let text: String
    let font: String
    let size: Double
    let color: [Double]
    let bold: Bool
    let caps: Bool
    let outline: Double
    let outlineColor: [Double]
    let shadow: Double
    let background: [Double]
}

func nsColor(_ c: [Double]) -> NSColor {
    NSColor(srgbRed: c[0], green: c[1], blue: c[2], alpha: c[3])
}

struct Item: Decodable {
    let kind: String  // video, image, text
    let path: String?
    let at: Double
    let from: Double
    let length: Double
    let opacity: Double
    let x: Double
    let y: Double
    let scale: Double
    let rotation: Double
    let fadeIn: Double
    let fadeOut: Double
    let look: Look
    let text: TextSpec?
}

struct Sound: Decodable {
    let path: String
    let at: Double
    let from: Double
    let length: Double
    let volume: Double
    let fadeIn: Double
    let fadeOut: Double
}

// MARK: - Output

func say(_ line: String) {
    FileHandle.standardOutput.write((line + "\n").data(using: .utf8)!)
}

func fail(_ code: String, _ message: String) -> Never {
    say("error \(code) \(message)")
    exit(1)
}

// MARK: - What the compositor draws

/// One clip ready to draw: where it is in time, its picture source, its settings.
final class Drawable {
    let item: Item
    var trackID: CMPersistentTrackID = kCMPersistentTrackID_Invalid
    var orient = CGAffineTransform.identity
    var still: CIImage?

    init(item: Item) { self.item = item }

    func active(at t: Double) -> Bool { t >= item.at && t < item.at + item.length }

    /// Opacity at time t, with fades.
    func alpha(at t: Double) -> Double {
        var a = item.opacity
        let into = t - item.at
        let left = item.at + item.length - t
        if item.fadeIn > 0 && into < item.fadeIn { a *= max(0, into / item.fadeIn) }
        if item.fadeOut > 0 && left < item.fadeOut { a *= max(0, left / item.fadeOut) }
        return a
    }
}

final class Instruction: NSObject, AVVideoCompositionInstructionProtocol {
    let timeRange: CMTimeRange
    let enablePostProcessing = false
    let containsTweening = true
    let requiredSourceTrackIDs: [NSValue]?
    let passthroughTrackID = kCMPersistentTrackID_Invalid
    let layers: [[Drawable]]
    let size: CGSize

    init(range: CMTimeRange, layers: [[Drawable]], size: CGSize) {
        timeRange = range
        self.layers = layers
        self.size = size
        let ids = layers.flatMap { $0 }.map(\.trackID).filter { $0 != kCMPersistentTrackID_Invalid }
        requiredSourceTrackIDs = Array(Set(ids)).map { NSNumber(value: $0) }
    }
}

final class Compositor: NSObject, AVVideoCompositing {
    private let context = CIContext(options: [.cacheIntermediates: false])
    private let queue = DispatchQueue(label: "mycut.compose")

    let sourcePixelBufferAttributes: [String: any Sendable]? = [
        kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
    ]
    let requiredPixelBufferAttributesForRenderContext: [String: any Sendable] = [
        kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
    ]

    func renderContextChanged(_ newRenderContext: AVVideoCompositionRenderContext) {}

    func startRequest(_ request: AVAsynchronousVideoCompositionRequest) {
        queue.async {
            autoreleasepool {
                guard let instruction = request.videoCompositionInstruction as? Instruction,
                      let out = request.renderContext.newPixelBuffer()
                else {
                    request.finish(with: NSError(domain: "mycut", code: 1))
                    return
                }
                let t = request.compositionTime.seconds
                let rect = CGRect(origin: .zero, size: instruction.size)
                var frame = CIImage(color: .black).cropped(to: rect)
                for layer in instruction.layers {
                    guard let d = layer.first(where: { $0.active(at: t) }) else { continue }
                    var picture: CIImage?
                    if d.item.kind == "video" {
                        if let buffer = request.sourceFrame(byTrackID: d.trackID) {
                            picture = CIImage(cvPixelBuffer: buffer).transformed(by: d.orient)
                        }
                    } else {
                        picture = d.still
                    }
                    guard var image = picture else { continue }
                    image = image.transformed(by: CGAffineTransform(translationX: -image.extent.minX, y: -image.extent.minY))
                    image = styled(image, look: d.item.look, canvas: instruction.size)
                    image = placed(image, item: d.item, canvas: instruction.size, fit: d.item.kind != "text")
                    image = faded(image, alpha: d.alpha(at: t))
                    frame = image.composited(over: frame)
                }
                self.context.render(frame.cropped(to: rect), to: out)
                request.finish(withComposedVideoFrame: out)
            }
        }
    }
}

// MARK: - Looks

func filtered(_ name: String, _ image: CIImage, _ params: [String: Any] = [:]) -> CIImage {
    guard let f = CIFilter(name: name) else { return image }
    f.setValue(image, forKey: kCIInputImageKey)
    for (k, v) in params { f.setValue(v, forKey: k) }
    return f.outputImage ?? image
}

func styled(_ input: CIImage, look: Look, canvas: CGSize) -> CIImage {
    let extent = input.extent
    var image = input
    if let film = look.film, look.filmAmount > 0 {
        image = withFilm(image, path: film, amount: look.filmAmount)
    }
    switch look.filter {
    case "mono": image = filtered("CIPhotoEffectMono", image)
    case "noir": image = filtered("CIPhotoEffectNoir", image)
    case "chrome": image = filtered("CIPhotoEffectChrome", image)
    case "fade": image = filtered("CIPhotoEffectFade", image)
    case "warm": image = filtered("CIPhotoEffectTransfer", image)
    case "cool": image = filtered("CIPhotoEffectProcess", image)
    case "vivid": image = filtered("CIVibrance", image, ["inputAmount": 0.9])
    default: break
    }
    if look.brightness != 0 || look.contrast != 1 || look.saturation != 1 {
        image = filtered("CIColorControls", image, [
            kCIInputBrightnessKey: look.brightness * 0.5,
            kCIInputContrastKey: look.contrast,
            kCIInputSaturationKey: look.saturation,
        ])
    }
    if look.warmth != 0 {
        // A lower target temperature warms the picture (checked: 4000 K turns grey orange).
        image = filtered("CITemperatureAndTint", image, [
            "inputNeutral": CIVector(x: 6500, y: 0),
            "inputTargetNeutral": CIVector(x: 6500 - look.warmth * 2000, y: 0),
        ])
    }
    if look.blur > 0 {
        let radius = look.blur * 30 * Double(canvas.width) / 1920
        image = filtered("CIGaussianBlur", image.clampedToExtent(), [kCIInputRadiusKey: radius]).cropped(to: extent)
    }
    if look.vignette > 0 {
        image = filtered("CIVignetteEffect", image, [
            kCIInputCenterKey: CIVector(x: extent.midX, y: extent.midY),
            kCIInputRadiusKey: hypot(extent.width, extent.height) * 0.5,
            kCIInputIntensityKey: look.vignette,
            "inputFalloff": 0.6,
        ])
    }
    return image.cropped(to: extent)
}

/// Fits the picture in the canvas (videos and photos), then applies the
/// clip's scale, turn and position. Position is from the centre, -1 to 1.
func placed(_ image: CIImage, item: Item, canvas: CGSize, fit: Bool) -> CIImage {
    let w = image.extent.width, h = image.extent.height
    guard w > 0, h > 0 else { return image }
    let base = fit ? min(canvas.width / w, canvas.height / h) : 1
    let s = base * item.scale
    var t = CGAffineTransform(translationX: -w / 2, y: -h / 2)
    t = t.concatenating(CGAffineTransform(scaleX: s, y: s))
    t = t.concatenating(CGAffineTransform(rotationAngle: -item.rotation * .pi / 180))
    t = t.concatenating(CGAffineTransform(
        translationX: canvas.width / 2 + item.x * canvas.width / 2,
        y: canvas.height / 2 + item.y * canvas.height / 2))
    return image.transformed(by: t)
}

func faded(_ image: CIImage, alpha: Double) -> CIImage {
    if alpha >= 0.999 { return image }
    return filtered("CIColorMatrix", image, ["inputAVector": CIVector(x: 0, y: 0, z: 0, w: alpha)])
}

/// Draws a text clip once, at its size in canvas pixels.
func textImage(_ spec: TextSpec) -> CIImage? {
    var font = NSFont(name: spec.font, size: spec.size)
        ?? NSFont.systemFont(ofSize: spec.size, weight: spec.bold ? .bold : .regular)
    let manager = NSFontManager.shared
    font = spec.bold ? manager.convert(font, toHaveTrait: .boldFontMask) : manager.convert(font, toNotHaveTrait: .boldFontMask)
    let words = spec.caps ? spec.text.uppercased() : spec.text
    let shadow = NSShadow()
    shadow.shadowColor = NSColor(white: 0, alpha: min(1, max(0, spec.shadow)))
    shadow.shadowBlurRadius = spec.size * 0.12
    shadow.shadowOffset = NSSize(width: 0, height: -spec.size * 0.03)
    let paragraph = NSMutableParagraphStyle()
    paragraph.alignment = .center
    var fill: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: nsColor(spec.color), .paragraphStyle: paragraph]
    // The outline is drawn first, twice as thick, so the letters keep their full shape on top.
    let hasOutline = spec.outline > 0 && spec.outlineColor[3] > 0
    var edge = fill
    edge[.strokeColor] = nsColor(spec.outlineColor)
    edge[.strokeWidth] = spec.outline * 200
    if spec.shadow > 0 {
        if hasOutline { edge[.shadow] = shadow } else { fill[.shadow] = shadow }
    }
    let string = NSAttributedString(string: words, attributes: fill)
    let outlined = NSAttributedString(string: words, attributes: edge)
    let hasBox = spec.background[3] > 0
    let pad = spec.size * (0.3 + spec.outline)
    let bounds = string.boundingRect(with: NSSize(width: 100_000, height: 100_000), options: [.usesLineFragmentOrigin])
    let size = NSSize(width: ceil(bounds.width + pad * 2), height: ceil(bounds.height + pad * 2))
    guard size.width > 0, size.height > 0, size.width < 16_384, size.height < 16_384,
          let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(size.width), pixelsHigh: Int(size.height),
                                     bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                                     colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0),
          let ctx = NSGraphicsContext(bitmapImageRep: rep)
    else { return nil }
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = ctx
    let rect = NSRect(x: pad, y: pad, width: bounds.width, height: bounds.height)
    if hasBox {
        let box = rect.insetBy(dx: -spec.size * 0.3, dy: -spec.size * 0.12)
        nsColor(spec.background).setFill()
        NSBezierPath(roundedRect: box, xRadius: spec.size * 0.18, yRadius: spec.size * 0.18).fill()
    }
    if hasOutline { outlined.draw(with: rect, options: [.usesLineFragmentOrigin]) }
    string.draw(with: rect, options: [.usesLineFragmentOrigin])
    NSGraphicsContext.restoreGraphicsState()
    return rep.cgImage.map { CIImage(cgImage: $0) }
}

// MARK: - A black clip that runs under everything

/// Writes a one-frame black movie. Stretched under the whole timeline, it
/// makes sure there is a frame to draw on even where only text or photos are.
func blackMovie(in folder: URL) -> URL {
    let url = folder.appendingPathComponent("black.mov")
    try? FileManager.default.removeItem(at: url)
    guard let writer = try? AVAssetWriter(outputURL: url, fileType: .mov) else { fail("export_failed", "Couldn't start the export.") }
    let input = AVAssetWriterInput(mediaType: .video, outputSettings: [
        AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: 64, AVVideoHeightKey: 64,
    ])
    let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: [
        kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
        kCVPixelBufferWidthKey as String: 64, kCVPixelBufferHeightKey as String: 64,
    ])
    writer.add(input)
    writer.startWriting()
    writer.startSession(atSourceTime: .zero)
    var buffer: CVPixelBuffer?
    CVPixelBufferCreate(nil, 64, 64, kCVPixelFormatType_32BGRA, nil, &buffer)
    if let b = buffer {
        CVPixelBufferLockBaseAddress(b, [])
        memset(CVPixelBufferGetBaseAddress(b), 0, CVPixelBufferGetDataSize(b))
        CVPixelBufferUnlockBaseAddress(b, [])
        while !input.isReadyForMoreMediaData { Thread.sleep(forTimeInterval: 0.01) }
        adaptor.append(b, withPresentationTime: .zero)
    }
    input.markAsFinished()
    writer.endSession(atSourceTime: CMTime(value: 1, timescale: 30))
    let done = DispatchSemaphore(value: 0)
    writer.finishWriting { done.signal() }
    done.wait()
    if writer.status != .completed { fail("export_failed", "Couldn't start the export.") }
    return url
}

// MARK: - Export

func cm(_ seconds: Double) -> CMTime { CMTime(seconds: seconds, preferredTimescale: 120_000) }
func range(_ start: Double, _ length: Double) -> CMTimeRange { CMTimeRange(start: cm(start), duration: cm(length)) }

func export(planPath: String, outPath: String) {
    guard let data = FileManager.default.contents(atPath: planPath) else { fail("bad_plan", "The export plan is missing.") }
    let decoder = JSONDecoder()
    decoder.keyDecodingStrategy = .convertFromSnakeCase
    guard let plan = try? decoder.decode(Plan.self, from: data) else { fail("bad_plan", "The export plan couldn't be read.") }
    guard plan.duration > 0 else { fail("empty", "There's nothing on the timeline to export.") }
    let out = URL(fileURLWithPath: outPath)
    try? FileManager.default.removeItem(at: out)
    let size = CGSize(width: plan.width, height: plan.height)
    let total = range(0, plan.duration)

    let composition = AVMutableComposition()
    var assets: [String: AVURLAsset] = [:]
    func asset(_ path: String) -> AVURLAsset {
        if let a = assets[path] { return a }
        guard FileManager.default.isReadableFile(atPath: path) else {
            fail("missing_media", "A media file is missing: \((path as NSString).lastPathComponent). Put it back or remove its clips.")
        }
        let a = AVURLAsset(url: URL(fileURLWithPath: path), options: [AVURLAssetPreferPreciseDurationAndTimingKey: true])
        assets[path] = a
        return a
    }

    // The black base, stretched to the full length.
    let base = composition.addMutableTrack(withMediaType: .video, preferredTrackID: kCMPersistentTrackID_Invalid)
    let blackAsset = AVURLAsset(url: blackMovie(in: out.deletingLastPathComponent().appendingPathComponent(".mycut-export", isDirectory: true).creatingFolder()))
    if let bt = blackAsset.tracks(withMediaType: .video).first {
        let one = CMTimeRange(start: .zero, duration: CMTime(value: 1, timescale: 30))
        try? base?.insertTimeRange(one, of: bt, at: .zero)
        base?.scaleTimeRange(CMTimeRange(start: .zero, duration: one.duration), toDuration: total.duration)
    }

    // Pictures, one composition track per layer.
    var layers: [[Drawable]] = []
    for layer in plan.layers {
        var drawn: [Drawable] = []
        var track: AVMutableCompositionTrack?
        for item in layer.clips {
            let d = Drawable(item: item)
            switch item.kind {
            case "video":
                guard let path = item.path, let source = asset(path).tracks(withMediaType: .video).first else { continue }
                if track == nil { track = composition.addMutableTrack(withMediaType: .video, preferredTrackID: kCMPersistentTrackID_Invalid) }
                do {
                    try track?.insertTimeRange(range(item.from, item.length), of: source, at: cm(item.at))
                } catch {
                    fail("media_unreadable", "Couldn't read \((path as NSString).lastPathComponent).")
                }
                d.trackID = track?.trackID ?? kCMPersistentTrackID_Invalid
                d.orient = source.preferredTransform
            case "image":
                guard let path = item.path,
                      let image = CIImage(contentsOf: URL(fileURLWithPath: path), options: [.applyOrientationProperty: true])
                else { fail("missing_media", "A photo is missing or unreadable.") }
                d.still = image
            case "text":
                guard let spec = item.text else { continue }
                d.still = textImage(spec)
            default:
                continue
            }
            drawn.append(d)
        }
        layers.append(drawn)
    }

    // Sound, one composition track per piece, with volume and fades.
    var mixes: [AVMutableAudioMixInputParameters] = []
    for s in plan.audio {
        guard let source = asset(s.path).tracks(withMediaType: .audio).first,
              let track = composition.addMutableTrack(withMediaType: .audio, preferredTrackID: kCMPersistentTrackID_Invalid)
        else { continue }
        try? track.insertTimeRange(range(s.from, s.length), of: source, at: cm(s.at))
        let mix = AVMutableAudioMixInputParameters(track: track)
        let v = Float(min(1, max(0, s.volume)))
        mix.setVolume(v, at: .zero)
        if s.fadeIn > 0 { mix.setVolumeRamp(fromStartVolume: 0, toEndVolume: v, timeRange: range(s.at, s.fadeIn)) }
        if s.fadeOut > 0 { mix.setVolumeRamp(fromStartVolume: v, toEndVolume: 0, timeRange: range(s.at + s.length - s.fadeOut, s.fadeOut)) }
        mixes.append(mix)
    }

    let video = AVMutableVideoComposition()
    video.customVideoCompositorClass = Compositor.self
    video.renderSize = size
    video.frameDuration = CMTime(value: plan.fpsDen, timescale: plan.fpsNum)
    video.instructions = [Instruction(range: total, layers: layers, size: size)]
    let audioMix = AVMutableAudioMix()
    audioMix.inputParameters = mixes

    let preset = plan.codec == "hevc" ? AVAssetExportPresetHEVCHighestQuality : AVAssetExportPresetHighestQuality
    guard let session = AVAssetExportSession(asset: composition, presetName: preset) else {
        fail("export_failed", "This Mac can't export with those settings.")
    }
    session.outputURL = out
    session.outputFileType = .mp4
    session.videoComposition = video
    session.audioMix = audioMix
    session.timeRange = total
    session.shouldOptimizeForNetworkUse = true

    let done = DispatchSemaphore(value: 0)
    session.exportAsynchronously { done.signal() }
    var last = -1
    while done.wait(timeout: .now() + 0.25) == .timedOut {
        let p = Int(session.progress * 100)
        if p != last { say("progress \(Double(p) / 100)"); last = p }
    }
    try? FileManager.default.removeItem(at: out.deletingLastPathComponent().appendingPathComponent(".mycut-export"))
    switch session.status {
    case .completed:
        say("progress 1.0")
        say("done")
    case .cancelled:
        fail("cancelled", "The export was stopped.")
    default:
        let reason = session.error?.localizedDescription ?? "unknown reason"
        fail("export_failed", "The export didn't finish: \(reason)")
    }
}

extension URL {
    func creatingFolder() -> URL {
        try? FileManager.default.createDirectory(at: self, withIntermediateDirectories: true)
        return self
    }
}

// MARK: - Captions

struct Word: Encodable {
    let text: String
    let start: Double
    let end: Double
}

struct Words: Encodable {
    let locale: String
    let words: [Word]
}

func readPlan(_ path: String) -> Plan {
    guard let data = FileManager.default.contents(atPath: path) else { fail("bad_plan", "The plan is missing.") }
    let decoder = JSONDecoder()
    decoder.keyDecodingStrategy = .convertFromSnakeCase
    guard let plan = try? decoder.decode(Plan.self, from: data) else { fail("bad_plan", "The plan couldn't be read.") }
    return plan
}

/// The timeline's sound, mixed into one temporary audio file, so word
/// times in it are timeline times.
func mixdown(_ plan: Plan, to url: URL) {
    let composition = AVMutableComposition()
    var mixes: [AVMutableAudioMixInputParameters] = []
    for s in plan.audio {
        guard FileManager.default.isReadableFile(atPath: s.path) else {
            fail("missing_media", "A media file is missing: \((s.path as NSString).lastPathComponent).")
        }
        let asset = AVURLAsset(url: URL(fileURLWithPath: s.path))
        guard let source = asset.tracks(withMediaType: .audio).first,
              let track = composition.addMutableTrack(withMediaType: .audio, preferredTrackID: kCMPersistentTrackID_Invalid)
        else { continue }
        try? track.insertTimeRange(range(s.from, s.length), of: source, at: cm(s.at))
        let mix = AVMutableAudioMixInputParameters(track: track)
        mix.setVolume(Float(min(1, max(0, s.volume))), at: .zero)
        mixes.append(mix)
    }
    if mixes.isEmpty { fail("no_audio", "There's no sound on the main track to listen to.") }
    let audioMix = AVMutableAudioMix()
    audioMix.inputParameters = mixes
    try? FileManager.default.removeItem(at: url)
    guard let session = AVAssetExportSession(asset: composition, presetName: AVAssetExportPresetAppleM4A) else {
        fail("transcribe_failed", "Couldn't read the sound.")
    }
    session.outputURL = url
    session.outputFileType = .m4a
    session.audioMix = audioMix
    session.timeRange = range(0, plan.duration)
    let done = DispatchSemaphore(value: 0)
    session.exportAsynchronously { done.signal() }
    done.wait()
    if session.status != .completed { fail("transcribe_failed", "Couldn't read the sound.") }
}

/// The person's language if its speech model is on this Mac, else English.
func pickLocale() async -> Locale? {
    let installed = await SpeechTranscriber.installedLocales
    let mine = Locale.current
    if let exact = installed.first(where: { $0.identifier == mine.identifier }) { return exact }
    if let sameLanguage = installed.first(where: { $0.language.languageCode == mine.language.languageCode }) { return sameLanguage }
    return installed.first(where: { $0.identifier == "en_US" }) ?? installed.first
}

func transcribe(planPath: String, outPath: String) {
    let plan = readPlan(planPath)
    guard plan.duration > 0 else { fail("empty", "There's nothing on the timeline to caption.") }
    let folder = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("mycut-captions-\(getpid())", isDirectory: true).creatingFolder()
    defer { try? FileManager.default.removeItem(at: folder) }
    let audioURL = folder.appendingPathComponent("sound.m4a")
    say("progress 0.05")
    mixdown(plan, to: audioURL)
    say("progress 0.15")

    let done = DispatchSemaphore(value: 0)
    var outcome: Result<Words, Error>?
    Task {
        do {
            guard SpeechTranscriber.isAvailable, let locale = await pickLocale() else {
                throw NSError(domain: "mycut", code: 2)
            }
            let transcriber = SpeechTranscriber(locale: locale, transcriptionOptions: [], reportingOptions: [], attributeOptions: [.audioTimeRange])
            let file = try AVAudioFile(forReading: audioURL)
            let collect = Task { () -> [Word] in
                var words: [Word] = []
                for try await result in transcriber.results {
                    for run in result.text.runs {
                        let piece = String(result.text[run.range].characters)
                        if let time = run.audioTimeRange {
                            let text = piece.trimmingCharacters(in: .whitespacesAndNewlines)
                            if !text.isEmpty {
                                words.append(Word(text: text, start: time.start.seconds, end: time.end.seconds))
                            }
                        } else if let last = words.last {
                            // Punctuation without its own time joins the word before it.
                            let extra = piece.trimmingCharacters(in: .whitespacesAndNewlines)
                            if !extra.isEmpty {
                                words[words.count - 1] = Word(text: last.text + extra, start: last.start, end: last.end)
                            }
                        }
                    }
                    let reached = result.range.end.seconds
                    if reached.isFinite { say("progress \(min(0.99, 0.15 + 0.85 * reached / plan.duration))") }
                }
                return words
            }
            let analyzer = SpeechAnalyzer(modules: [transcriber])
            if let end = try await analyzer.analyzeSequence(from: file) {
                try await analyzer.finalizeAndFinish(through: end)
            } else {
                await analyzer.cancelAndFinishNow()
            }
            outcome = .success(Words(locale: locale.identifier, words: try await collect.value))
        } catch {
            outcome = .failure(error)
        }
        done.signal()
    }
    done.wait()
    switch outcome {
    case .success(let words):
        let encoder = JSONEncoder()
        guard let data = try? encoder.encode(words), FileManager.default.createFile(atPath: outPath, contents: data) else {
            fail("transcribe_failed", "Couldn't save the captions.")
        }
        say("progress 1.0")
        say("done")
    case .failure(let error as NSError) where error.domain == "mycut":
        fail("no_speech_model", "This Mac has no speech model for your language yet. Add one in System Settings › Keyboard › Dictation.")
    case .failure(let error):
        fail("transcribe_failed", "Speech recognition didn't finish: \(error.localizedDescription)")
    case .none:
        fail("transcribe_failed", "Speech recognition didn't finish.")
    }
}

// MARK: - Downloads

/// Streams a download to disk and stops as soon as it passes the size limit.
final class Fetcher: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    let out: URL
    let max: Int64
    var file: FileHandle?
    var written: Int64 = 0
    var failure: (String, String)?
    let done = DispatchSemaphore(value: 0)

    init(out: URL, max: Int64) { self.out = out; self.max = max }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        guard let http = response as? HTTPURLResponse, http.statusCode == 200 else {
            failure = ("fetch_failed", "The file isn't available right now.")
            return completionHandler(.cancel)
        }
        if response.expectedContentLength > max {
            failure = ("too_big", "That file is too big to download.")
            return completionHandler(.cancel)
        }
        FileManager.default.createFile(atPath: out.path, contents: nil)
        file = try? FileHandle(forWritingTo: out)
        completionHandler(file == nil ? .cancel : .allow)
    }

    /// Redirects could lead off the allowed hosts, so none are followed.
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        failure = ("fetch_failed", "The file has moved. Search again.")
        completionHandler(nil)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        written += Int64(data.count)
        if written > max {
            failure = ("too_big", "That file is too big to download.")
            dataTask.cancel()
            return
        }
        file?.write(data)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: (any Error)?) {
        try? file?.close()
        if failure == nil, error != nil { failure = ("offline", "Couldn't download. Check the internet connection.") }
        done.signal()
    }
}

func fetch(url: String, outPath: String, max: Int64) {
    guard let u = URL(string: url), u.scheme == "https" else { fail("bad_url", "MyCut only downloads over https.") }
    let out = URL(fileURLWithPath: outPath)
    let partial = out.appendingPathExtension("partial")
    try? FileManager.default.createDirectory(at: out.deletingLastPathComponent(), withIntermediateDirectories: true)
    try? FileManager.default.removeItem(at: partial)
    let fetcher = Fetcher(out: partial, max: max)
    let config = URLSessionConfiguration.ephemeral
    config.timeoutIntervalForRequest = 30
    config.httpAdditionalHeaders = ["User-Agent": "MyCut (personal video editor)"]
    let session = URLSession(configuration: config, delegate: fetcher, delegateQueue: nil)
    session.dataTask(with: u).resume()
    fetcher.done.wait()
    session.finishTasksAndInvalidate()
    if let (code, message) = fetcher.failure {
        try? FileManager.default.removeItem(at: partial)
        fail(code, message)
    }
    try? FileManager.default.removeItem(at: out)
    do { try FileManager.default.moveItem(at: partial, to: out) } catch { fail("fetch_failed", "Couldn't save the download.") }
    say("progress 1.0")
    say("done")
}

// MARK: - Loudness

struct Levels: Encodable {
    /// Seconds per value.
    let step: Double
    /// Loudness of each step in dBFS, -100 for silence.
    let db: [Float]
}

/// Measures how loud the timeline's sound is, every 20 ms, so quiet parts
/// can be found without any AI.
func levels(planPath: String, outPath: String) {
    let plan = readPlan(planPath)
    guard plan.duration > 0 else { fail("empty", "There's nothing on the timeline yet.") }
    let folder = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("mycut-levels-\(getpid())", isDirectory: true).creatingFolder()
    defer { try? FileManager.default.removeItem(at: folder) }
    let audioURL = folder.appendingPathComponent("sound.m4a")
    say("progress 0.05")
    mixdown(plan, to: audioURL)
    say("progress 0.5")
    guard let file = try? AVAudioFile(forReading: audioURL, commonFormat: .pcmFormatFloat32, interleaved: false) else {
        fail("levels_failed", "Couldn't read the sound.")
    }
    let rate = file.processingFormat.sampleRate
    let channels = Int(file.processingFormat.channelCount)
    let window = max(1, Int(rate * 0.02))
    guard let buffer = AVAudioPCMBuffer(pcmFormat: file.processingFormat, frameCapacity: AVAudioFrameCount(window * 500)) else {
        fail("levels_failed", "Couldn't read the sound.")
    }
    var db: [Float] = []
    var sum: Double = 0
    var count = 0
    while file.framePosition < file.length {
        do { try file.read(into: buffer) } catch { fail("levels_failed", "Couldn't read the sound.") }
        guard let data = buffer.floatChannelData, buffer.frameLength > 0 else { break }
        for i in 0..<Int(buffer.frameLength) {
            var v: Float = 0
            for c in 0..<channels { v += data[c][i] }
            v /= Float(channels)
            sum += Double(v * v)
            count += 1
            if count == window {
                let rms = (sum / Double(count)).squareRoot()
                db.append(rms > 0.00001 ? Float(20 * log10(rms)) : -100)
                sum = 0
                count = 0
            }
        }
        say("progress \(min(0.99, 0.5 + 0.5 * Double(file.framePosition) / Double(max(1, file.length))))")
    }
    guard let data = try? JSONEncoder().encode(Levels(step: Double(window) / rate, db: db)),
          FileManager.default.createFile(atPath: outPath, contents: data)
    else { fail("levels_failed", "Couldn't save the sound levels.") }
    say("progress 1.0")
    say("done")
}

// MARK: - Main

let args = CommandLine.arguments
if args.count == 4 && args[1] == "export" {
    export(planPath: args[2], outPath: args[3])
} else if args.count == 5 && args[1] == "fetch", let max = Int64(args[4]) {
    fetch(url: args[2], outPath: args[3], max: max)
} else if args.count == 4 && args[1] == "levels" {
    levels(planPath: args[2], outPath: args[3])
} else if args.count == 4 && args[1] == "transcribe" {
    transcribe(planPath: args[2], outPath: args[3])
} else {
    fail("usage", "usage: mycut-av export|transcribe|levels <plan.json> <out>")
}
