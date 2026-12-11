// One-off jobs on media files: mycut-av reverse and mycut-av lengths.

import AVFoundation
import CoreImage
import Foundation

/// Writes `length` seconds of a video from `from`, played backwards, as a
/// silent movie. Frames are fetched one at a time from the end, so memory
/// stays flat however long the clip is.
func reverse(inPath: String, from: Double, length: Double, outPath: String) {
    guard FileManager.default.isReadableFile(atPath: inPath) else {
        fail("missing_media", "A media file is missing: \((inPath as NSString).lastPathComponent).")
    }
    guard from >= 0, length > 0, length <= 600 else { fail("bad_range", "That part of the clip can't be reversed.") }
    let asset = AVURLAsset(url: URL(fileURLWithPath: inPath))
    guard let track = asset.tracks(withMediaType: .video).first else {
        fail("media_unreadable", "Couldn't read \((inPath as NSString).lastPathComponent).")
    }
    let shown = track.naturalSize.applying(track.preferredTransform)
    let size = CGSize(width: abs(shown.width).rounded(), height: abs(shown.height).rounded())
    let fps = min(60, max(1, Double(track.nominalFrameRate > 0 ? track.nominalFrameRate : 30)))
    let count = max(1, Int((length * fps).rounded()))
    let gen = AVAssetImageGenerator(asset: asset)
    gen.appliesPreferredTrackTransform = true
    gen.requestedTimeToleranceBefore = .zero
    gen.requestedTimeToleranceAfter = .zero

    let out = URL(fileURLWithPath: outPath)
    try? FileManager.default.removeItem(at: out)
    guard let writer = try? AVAssetWriter(outputURL: out, fileType: .mov) else { fail("export_failed", "Couldn't write the reversed clip.") }
    let input = AVAssetWriterInput(mediaType: .video, outputSettings: [
        AVVideoCodecKey: AVVideoCodecType.h264,
        AVVideoWidthKey: Int(size.width),
        AVVideoHeightKey: Int(size.height),
        AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: Int(size.width * size.height * fps * 0.25)],
    ])
    input.expectsMediaDataInRealTime = false
    let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: [
        kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
        kCVPixelBufferWidthKey as String: Int(size.width),
        kCVPixelBufferHeightKey as String: Int(size.height),
    ])
    writer.add(input)
    guard writer.startWriting() else { fail("export_failed", "Couldn't write the reversed clip.") }
    writer.startSession(atSourceTime: .zero)
    let context = CIContext()
    for i in 0..<count {
        // Frame i of the output is the source frame counted back from the end.
        let t = from + length - (Double(i) + 0.5) / fps
        guard let image = try? gen.copyCGImage(at: CMTime(seconds: max(from, t), preferredTimescale: 600), actualTime: nil) else { continue }
        while !input.isReadyForMoreMediaData { usleep(2000) }
        guard let pool = adaptor.pixelBufferPool else { break }
        var buffer: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, pool, &buffer)
        guard let buffer else { continue }
        context.render(CIImage(cgImage: image), to: buffer)
        adaptor.append(buffer, withPresentationTime: CMTime(value: CMTimeValue(i), timescale: CMTimeScale(fps.rounded())))
        if i % 10 == 0 { say("progress \(Double(i) / Double(count))") }
    }
    input.markAsFinished()
    let done = DispatchSemaphore(value: 0)
    writer.finishWriting { done.signal() }
    done.wait()
    guard writer.status == .completed else { fail("export_failed", "Couldn't write the reversed clip.") }
    say("done")
}

/// Seconds of each file listed one per line, or -1 when it can't be read.
func lengths(listPath: String, outPath: String) {
    guard let list = try? String(contentsOfFile: listPath, encoding: .utf8) else { fail("bad_list", "The file list is missing.") }
    let lines = list.split(separator: "\n").map { path -> String in
        let seconds = AVURLAsset(url: URL(fileURLWithPath: String(path))).duration.seconds
        return seconds.isFinite && seconds > 0 ? String(seconds) : "-1"
    }
    guard (try? lines.joined(separator: "\n").write(toFile: outPath, atomically: true, encoding: .utf8)) != nil else {
        fail("write_failed", "Couldn't write the lengths.")
    }
    say("done")
}
