import AVFoundation

/// How loud a file is every 10 ms, for the timeline's sound waves: one byte
/// each, 0 for -60 dB or quieter up to 255 for full scale. A file with no
/// sound writes an empty file.
func peaks(inPath: String, outPath: String) {
    let asset = AVURLAsset(url: URL(fileURLWithPath: inPath))
    var bytes: [UInt8] = []
    if let track = asset.tracks(withMediaType: .audio).first, let reader = try? AVAssetReader(asset: asset) {
        // 8 kHz mono is plenty to see loudness and quick to read.
        let output = AVAssetReaderTrackOutput(track: track, outputSettings: [
            AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: 8_000, AVNumberOfChannelsKey: 1,
            AVLinearPCMBitDepthKey: 32, AVLinearPCMIsFloatKey: true, AVLinearPCMIsNonInterleaved: false, AVLinearPCMIsBigEndianKey: false,
        ])
        guard reader.canAdd(output) else { fail("peaks_failed", "Couldn't read the sound.") }
        reader.add(output)
        guard reader.startReading() else { fail("peaks_failed", "Couldn't read the sound.") }
        var peak: Float = 0
        var count = 0
        while let buffer = output.copyNextSampleBuffer() {
            guard let block = CMSampleBufferGetDataBuffer(buffer) else { continue }
            let length = CMBlockBufferGetDataLength(block)
            var samples = [Float](repeating: 0, count: length / 4)
            let copied = samples.withUnsafeMutableBytes { raw -> Bool in
                guard let base = raw.baseAddress else { return false }
                return CMBlockBufferCopyDataBytes(block, atOffset: 0, dataLength: length, destination: base) == kCMBlockBufferNoErr
            }
            guard copied else { continue }
            for s in samples {
                peak = max(peak, abs(s))
                count += 1
                if count == 80 {
                    let db = 20 * log10(max(peak, 1e-6))
                    bytes.append(UInt8(max(0, min(255, (db + 60) / 60 * 255))))
                    peak = 0
                    count = 0
                }
            }
        }
        guard reader.status == .completed else { fail("peaks_failed", "Couldn't read the sound.") }
    }
    guard FileManager.default.createFile(atPath: outPath, contents: Data(bytes)) else {
        fail("write_failed", "Couldn't save the sound wave.")
    }
    say("done")
}
