// Film looks, colour and blur settings, placement and text, all in Core Image.

import AppKit
import CoreImage
import Foundation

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
func placed(_ image: CIImage, pose item: Pose, canvas: CGSize, fit: Bool) -> CIImage {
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
    let string = NSMutableAttributedString(string: words, attributes: fill)
    // The word being spoken, for karaoke captions.
    if let m = spec.mark, m.count == 2, let h = spec.highlight, h.count == 4 {
        let length = (words as NSString).length
        let start = max(0, min(m[0], length))
        string.addAttribute(.foregroundColor, value: nsColor(h), range: NSRange(location: start, length: max(0, min(m[1], length - start))))
    }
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
