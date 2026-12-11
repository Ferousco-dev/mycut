// A light copy of a big video for the editor's viewer to play, so playback
// stays smooth. Export always reads the original. A video that is already
// small enough, or turned (a phone video), is left alone: nothing is
// written and the editor plays the original.

import AVFoundation
import Foundation

/// Videos up to this long side already play smoothly.
let proxyAbove: CGFloat = 1920

func proxy(inPath: String, outPath: String, longSide: Int) {
    let asset = AVURLAsset(url: URL(fileURLWithPath: inPath))
    guard let track = asset.tracks(withMediaType: .video).first else {
        fail("proxy_failed", "Couldn't read this video.")
    }
    let size = track.naturalSize
    let longest = max(size.width, size.height)
    guard track.preferredTransform.isIdentity, longest > proxyAbove, longSide > 0 else {
        print("done")
        return
    }
    let scale = CGFloat(longSide) / longest
    let even = { (v: CGFloat) in max(2, Int((v * scale / 2).rounded()) * 2) }
    encode(inPath: inPath, outPath: outPath, width: even(size.width), height: even(size.height), videoKbps: 3000, audioKbps: 128)
}
