// The custom video compositor: draws every clip of a frame, with transitions.

import AVFoundation
import CoreImage
import Foundation


/// What a transition does to one of its two clips at one moment.
/// Must match ui/src/keys.ts `transitionFx`.
struct Fx {
    var alpha = 1.0
    /// Sideways shift, as a share of the frame width.
    var dx = 0.0
    var scale = 1.0
    /// Visible part of the frame, as shares of its width.
    var visible: (Double, Double)?
    /// Colour drawn under the clip (dips).
    var under: CIColor?
}

func smooth(_ p: Double) -> Double {
    let t = min(1, max(0, p))
    return t < 0.5 ? 4 * t * t * t : 1 - pow(-2 * t + 2, 3) / 2
}

/// `incoming` is the clip after the cut; `p` runs 0 to 1 across the transition.
func transitionFx(_ kind: String, incoming: Bool, p: Double) -> Fx {
    let e = smooth(p)
    var fx = Fx()
    switch (kind, incoming) {
    case ("dissolve", true): fx.alpha = e
    case ("dip_black", _), ("dip_white", _):
        fx.alpha = incoming ? max(0, 2 * e - 1) : max(0, 1 - 2 * e)
        if fx.alpha > 0 { fx.under = kind == "dip_white" ? CIColor(red: 1, green: 1, blue: 1) : CIColor(red: 0, green: 0, blue: 0) }
    case ("slide_left", true): fx.dx = 1 - e
    case ("slide_right", true): fx.dx = -(1 - e)
    case ("push_left", _): fx.dx = incoming ? 1 - e : -e
    case ("push_right", _): fx.dx = incoming ? -(1 - e) : e
    case ("zoom", false): fx.scale = 1 + 0.5 * e; fx.alpha = 1 - e
    case ("zoom", true): fx.alpha = e
    case ("wipe_left", true): fx.visible = (1 - e, 1)
    case ("wipe_right", true): fx.visible = (0, e)
    default: break
    }
    return fx
}

// MARK: - What the compositor draws

/// One clip ready to draw: where it is in time, its picture source, its settings.
final class Drawable {
    let item: Item
    var trackID: CMPersistentTrackID = kCMPersistentTrackID_Invalid
    var orient = CGAffineTransform.identity
    var still: CIImage?

    init(item: Item) { self.item = item }

    /// Time drawn before the clip's start and after its end, for transitions.
    var lead: Double { (item.transIn?.length ?? 0) / 2 }
    var tail: Double { (item.transOut?.length ?? 0) / 2 }

    func active(at t: Double) -> Bool { t >= item.at - lead && t < item.at + item.length + tail }

    /// The transition this clip is part of at time t, if any.
    func transition(at t: Double) -> Fx? {
        if let tr = item.transIn, tr.length > 0, t < item.at + tr.length / 2 {
            return transitionFx(tr.kind, incoming: true, p: (t - (item.at - tr.length / 2)) / tr.length)
        }
        let end = item.at + item.length
        if let tr = item.transOut, tr.length > 0, t >= end - tr.length / 2 {
            return transitionFx(tr.kind, incoming: false, p: (t - (end - tr.length / 2)) / tr.length)
        }
        return nil
    }

    /// Position, size, turn and opacity at time t.
    func pose(at t: Double) -> Pose {
        let i = item
        var p = Pose(x: i.x, y: i.y, scale: i.scale, rotation: i.rotation, opacity: i.opacity)
        if let m = i.motion, !m.frames.isEmpty {
            let n = min(m.frames.count - 1, max(0, Int(((t - i.at) * m.fps).rounded())))
            let f = m.frames[n]
            if f.count == 5 {
                p = Pose(x: Double(f[0]), y: Double(f[1]), scale: Double(f[2]), rotation: Double(f[3]), opacity: Double(f[4]))
            }
        }
        return p
    }

    /// Opacity at time t, with keyframes and fades.
    func alpha(at t: Double) -> Double {
        var a = pose(at: t).opacity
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
                    for d in layer where d.active(at: t) {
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
                    image = placed(image, pose: d.pose(at: t), canvas: instruction.size, fit: d.item.kind != "text")
                    var alpha = d.alpha(at: min(max(t, d.item.at), d.item.at + d.item.length - 0.0001))
                    if let fx = d.transition(at: t) {
                        if let color = fx.under { frame = CIImage(color: color).cropped(to: rect).composited(over: frame) }
                        let w = instruction.size.width, cx = w / 2, cy = instruction.size.height / 2
                        if fx.scale != 1 {
                            image = image.transformed(by: CGAffineTransform(translationX: -cx, y: -cy)
                                .concatenating(CGAffineTransform(scaleX: fx.scale, y: fx.scale))
                                .concatenating(CGAffineTransform(translationX: cx, y: cy)))
                        }
                        if fx.dx != 0 { image = image.transformed(by: CGAffineTransform(translationX: fx.dx * w, y: 0)) }
                        if let (a, b) = fx.visible {
                            image = image.cropped(to: CGRect(x: a * w, y: 0, width: max(0, (b - a) * w), height: instruction.size.height))
                        }
                        alpha *= fx.alpha
                    }
                    image = faded(image, alpha: alpha)
                    frame = image.composited(over: frame)
                    }
                }
                self.context.render(frame.cropped(to: rect), to: out)
                request.finish(withComposedVideoFrame: out)
            }
        }
    }
}
