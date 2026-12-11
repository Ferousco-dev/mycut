// mycut-av export: the whole timeline to an MP4.

import AVFoundation
import CoreImage
import Foundation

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
        // Two tracks taking turns, so both sides of a transition can be read at once.
        var pair: [AVMutableCompositionTrack?] = [nil, nil]
        for (n, item) in layer.clips.enumerated() {
            let d = Drawable(item: item)
            switch item.kind {
            case "video":
                guard let path = item.path, let source = asset(path).tracks(withMediaType: .video).first else { continue }
                if pair[n % 2] == nil { pair[n % 2] = composition.addMutableTrack(withMediaType: .video, preferredTrackID: kCMPersistentTrackID_Invalid) }
                let track = pair[n % 2]
                do {
                    // In time order: inserting shifts anything already after that point.
                    try handles(source, item: item, lead: d.lead, tail: 0, into: track)
                    try insert(source, from: item.from, length: item.length, speed: item.speed, into: track, at: item.at)
                    try handles(source, item: item, lead: 0, tail: d.tail, into: track)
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
        try? insert(source, from: s.from, length: s.length, speed: s.speed, into: track, at: s.at)
        let mix = AVMutableAudioMixInputParameters(track: track)
        applyVolume(s, to: mix, boost: plan.boost)
        mixes.append(mix)
    }

    let video = AVMutableVideoComposition()
    video.customVideoCompositorClass = Compositor.self
    video.renderSize = size
    video.frameDuration = CMTime(value: plan.fpsDen, timescale: plan.fpsNum)
    video.instructions = [Instruction(range: total, layers: layers, size: size)]
    var audioMix: AVMutableAudioMix? = AVMutableAudioMix()
    audioMix?.inputParameters = mixes
    // Loudness and volumes over 100% need one more pass over the mixed sound.
    if !mixes.isEmpty && (plan.loudness != nil || plan.boost > 1) {
        let work = out.deletingLastPathComponent().appendingPathComponent(".mycut-export", isDirectory: true).creatingFolder()
        let sound = work.appendingPathComponent("sound-\(getpid()).caf")
        let tracks = composition.tracks(withMediaType: .audio)
        guard let mix = audioMix, let gain = finishSound(composition, tracks: tracks, mix: mix, plan: plan, to: sound) else {
            fail("export_failed", "Couldn't mix the sound.")
        }
        // Removing the old tracks makes the export fail, so they stay, silent.
        // Keep the asset alive: its track can't be copied once it's gone.
        let finished = AVURLAsset(url: sound)
        if let source = finished.tracks(withMediaType: .audio).first,
           let track = composition.addMutableTrack(withMediaType: .audio, preferredTrackID: kCMPersistentTrackID_Invalid) {
            do {
                try track.insertTimeRange(CMTimeRange(start: .zero, duration: min(source.timeRange.duration, total.duration)), of: source, at: .zero)
            } catch {
                fail("export_failed", "Couldn't add the finished sound.")
            }
        } else {
            fail("export_failed", "Couldn't add the finished sound.")
        }
        let silent = AVMutableAudioMix()
        silent.inputParameters = tracks.map { t in
            let p = AVMutableAudioMixInputParameters(track: t)
            p.setVolume(0, at: .zero)
            return p
        }
        audioMix = silent
        say("gain \(gain)")
    }

    let preset = plan.codec == "hevc" ? AVAssetExportPresetHEVCHighestQuality : AVAssetExportPresetHighestQuality
    guard let session = AVAssetExportSession(asset: composition, presetName: preset) else {
        fail("export_failed", "This Mac can't export with those settings.")
    }
    session.outputURL = out
    session.outputFileType = .mp4
    // Sped-up or slowed sound keeps its pitch.
    session.audioTimePitchAlgorithm = .spectral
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
