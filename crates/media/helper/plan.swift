// The export plan, decoded from JSON (mirrors crates/media/src/plan.rs).

import AppKit
import Foundation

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
    /// Target loudness in LUFS (-14 for social), or nil to leave it.
    let loudness: Double?
}

extension Plan {
    /// Loudest volume asked for. The mixer stops at 1, so louder mixes are
    /// turned down by this much and brought back up afterwards.
    var boost: Double {
        let peaks = audio.map { s in max(s.volume, s.envelope.compactMap { $0.count == 2 ? $0[1] : nil }.max() ?? 0) }
        return max(1, min(4, peaks.max() ?? 1))
    }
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
    /// Characters to colour with `highlight`: [start, length] in UTF-16 units.
    let mark: [Int]?
    let highlight: [Double]?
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
    /// Footage seconds per timeline second; 0 holds one frame.
    let speed: Double
    let opacity: Double
    let x: Double
    let y: Double
    let scale: Double
    let rotation: Double
    let fadeIn: Double
    let fadeOut: Double
    let look: Look
    let text: TextSpec?
    let motion: Motion?
    let transIn: Trans?
    let transOut: Trans?
}

/// Keyframed movement worked out by MyCut, one entry per frame:
/// x, y, scale, rotation, opacity.
struct Motion: Decodable {
    let fps: Double
    let frames: [[Float]]
}

/// A transition across a cut, centred on it.
struct Trans: Decodable {
    let kind: String
    let length: Double
}

/// Where a clip sits at one moment.
struct Pose {
    var x, y, scale, rotation, opacity: Double
}

struct Sound: Decodable {
    let path: String
    let at: Double
    let from: Double
    let length: Double
    /// Footage seconds per timeline second; 0 holds one frame.
    let speed: Double
    let volume: Double
    let fadeIn: Double
    let fadeOut: Double
    /// [time, volume] every 50 ms when the volume is keyframed.
    let envelope: [[Double]]
}

