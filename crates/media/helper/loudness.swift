// Loudness measuring and the final sound pass of an export.

import AVFoundation
import Foundation

// MARK: - Loudness (ITU-R BS.1770 / EBU R128)

/// K-weighting for one channel at 48 kHz: a high shelf, then a high pass.
struct KWeight {
    private var s1 = (0.0, 0.0), s2 = (0.0, 0.0)
    mutating func callAsFunction(_ x: Double) -> Double {
        // Transposed direct form II biquads.
        let y1 = 1.53512485958697 * x + s1.0
        s1.0 = -2.69169618940638 * x + 1.69065929318241 * y1 + s1.1
        s1.1 = 1.19839281085285 * x - 0.73248077421585 * y1
        let y2 = y1 + s2.0
        s2.0 = -2.0 * y1 + 1.99004745483398 * y2 + s2.1
        s2.1 = y1 - 0.99007225036621 * y2
        return y2
    }
}

/// Integrated loudness from 100 ms mean squares (all channels summed):
/// 400 ms blocks every 100 ms, gated at -70 LUFS and then 10 LU below.
func integratedLoudness(_ squares: [Double]) -> Double? {
    guard squares.count >= 4 else { return nil }
    let blocks = (0...(squares.count - 4)).map { i in squares[i..<(i + 4)].reduce(0, +) / 4 }
    let lufs = { (ms: Double) in -0.691 + 10 * log10(max(ms, 1e-12)) }
    let loud = blocks.filter { lufs($0) > -70 }
    guard !loud.isEmpty else { return nil }
    let relative = lufs(loud.reduce(0, +) / Double(loud.count)) - 10
    let kept = loud.filter { lufs($0) > relative }
    guard !kept.isEmpty else { return nil }
    return lufs(kept.reduce(0, +) / Double(kept.count))
}

/// Reads the mixed sound of `tracks` as 48 kHz stereo float, in chunks.
func readMix(_ asset: AVAsset, tracks: [AVAssetTrack], mix: AVAudioMix, each: ([Float]) -> Void) -> Bool {
    guard let reader = try? AVAssetReader(asset: asset) else { return false }
    let output = AVAssetReaderAudioMixOutput(audioTracks: tracks, audioSettings: [
        AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: 48_000, AVNumberOfChannelsKey: 2,
        AVLinearPCMBitDepthKey: 32, AVLinearPCMIsFloatKey: true, AVLinearPCMIsNonInterleaved: false, AVLinearPCMIsBigEndianKey: false,
    ])
    output.audioMix = mix
    output.audioTimePitchAlgorithm = .spectral
    guard reader.canAdd(output) else { return false }
    reader.add(output)
    guard reader.startReading() else { return false }
    while let buffer = output.copyNextSampleBuffer() {
        guard let block = CMSampleBufferGetDataBuffer(buffer) else { continue }
        let length = CMBlockBufferGetDataLength(block)
        var samples = [Float](repeating: 0, count: length / 4)
        samples.withUnsafeMutableBytes { raw in
            _ = CMBlockBufferCopyDataBytes(block, atOffset: 0, dataLength: length, destination: raw.baseAddress!)
        }
        each(samples)
    }
    return reader.status == .completed
}

/// Measures the mix, then writes it again with the gain that reaches the
/// plan's loudness (or the boost for volumes over 100%), under a -1 dB
/// ceiling. Returns the gain used, in dB.
func finishSound(_ asset: AVAsset, tracks: [AVAssetTrack], mix: AVAudioMix, plan: Plan, to url: URL) -> Double? {
    var gainDb = 20 * log10(plan.boost)
    if let target = plan.loudness {
        var weights = [KWeight(), KWeight()]
        var squares: [Double] = []
        var sum = 0.0, count = 0
        let ok = readMix(asset, tracks: tracks, mix: mix) { samples in
            var i = 0
            while i + 1 < samples.count {
                let l = weights[0](Double(samples[i])), r = weights[1](Double(samples[i + 1]))
                sum += l * l + r * r
                count += 1
                if count == 4800 { squares.append(sum / 4800); sum = 0; count = 0 }
                i += 2
            }
        }
        guard ok else { return nil }
        // Silence stays as it is; otherwise move to the target, within reason.
        if let measured = integratedLoudness(squares) {
            gainDb = min(20, max(-20, target - measured))
        }
    }
    let gain = pow(10, gainDb / 20)
    guard let format = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: 48_000, channels: 2, interleaved: false),
          // 24-bit whole-number samples: the exporter won't take float.
          let file = try? AVAudioFile(forWriting: url, settings: [
              AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: 48_000, AVNumberOfChannelsKey: 2,
              AVLinearPCMBitDepthKey: 24, AVLinearPCMIsFloatKey: false, AVLinearPCMIsBigEndianKey: false,
          ], commonFormat: .pcmFormatFloat32, interleaved: false)
    else { return nil }
    // -1.5 dB on samples keeps true peaks under -1 dB after AAC encoding.
    let ceiling = pow(10, -1.5 / 20)
    let release = 1 - exp(-1 / (0.08 * 48_000))
    var reduce = 1.0
    let ok = readMix(asset, tracks: tracks, mix: mix) { samples in
        let frames = samples.count / 2
        guard frames > 0, let pcm = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(frames)),
              let ch = pcm.floatChannelData else { return }
        for f in 0..<frames {
            let l = Double(samples[2 * f]) * gain, r = Double(samples[2 * f + 1]) * gain
            let peak = max(abs(l), abs(r))
            // Instant pull-down above the ceiling, slow recovery after.
            if peak * reduce > ceiling { reduce = ceiling / peak } else { reduce += (1 - reduce) * release }
            ch[0][f] = Float(l * reduce)
            ch[1][f] = Float(r * reduce)
        }
        pcm.frameLength = AVAudioFrameCount(frames)
        try? file.write(from: pcm)
    }
    // Finishes the file so it can be read back.
    file.close()
    return ok ? gainDb : nil
}
