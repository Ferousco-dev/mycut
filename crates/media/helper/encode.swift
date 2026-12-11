// Re-encoding a finished video for one place it will be posted: its size,
// bitrate and shape. A video that doesn't match the frame's shape is fitted
// inside it over a soft, darkened blur of itself, so nothing is cut off.

import AVFoundation
import CoreImage
import Foundation

func encode(inPath: String, outPath: String, width: Int, height: Int, videoKbps: Int, audioKbps: Int) {
    let asset = AVURLAsset(url: URL(fileURLWithPath: inPath))
    guard let vTrack = asset.tracks(withMediaType: .video).first,
          let reader = try? AVAssetReader(asset: asset)
    else { fail("encode_failed", "Couldn't read the exported video.") }
    let aTrack = asset.tracks(withMediaType: .audio).first
    let seconds = max(CMTimeGetSeconds(asset.duration), 0.1)

    let vOut = AVAssetReaderTrackOutput(track: vTrack, outputSettings: [
        kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
    ])
    vOut.alwaysCopiesSampleData = false
    reader.add(vOut)
    var aOut: AVAssetReaderTrackOutput?
    if let aTrack {
        let o = AVAssetReaderTrackOutput(track: aTrack, outputSettings: [AVFormatIDKey: kAudioFormatLinearPCM])
        reader.add(o)
        aOut = o
    }

    let url = URL(fileURLWithPath: outPath)
    try? FileManager.default.removeItem(at: url)
    guard let writer = try? AVAssetWriter(outputURL: url, fileType: .mp4) else {
        fail("encode_failed", "Couldn't start the export.")
    }
    writer.shouldOptimizeForNetworkUse = true
    let vIn = AVAssetWriterInput(mediaType: .video, outputSettings: [
        AVVideoCodecKey: AVVideoCodecType.h264,
        AVVideoWidthKey: width,
        AVVideoHeightKey: height,
        AVVideoCompressionPropertiesKey: [
            AVVideoAverageBitRateKey: videoKbps * 1000,
            AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel,
            AVVideoMaxKeyFrameIntervalKey: 60,
            AVVideoH264EntropyModeKey: AVVideoH264EntropyModeCABAC,
        ],
    ])
    vIn.expectsMediaDataInRealTime = false
    let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: vIn, sourcePixelBufferAttributes: [
        kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
        kCVPixelBufferWidthKey as String: width,
        kCVPixelBufferHeightKey as String: height,
    ])
    writer.add(vIn)
    var aIn: AVAssetWriterInput?
    if aOut != nil {
        let i = AVAssetWriterInput(mediaType: .audio, outputSettings: [
            AVFormatIDKey: kAudioFormatMPEG4AAC,
            AVSampleRateKey: 48000,
            AVNumberOfChannelsKey: 2,
            AVEncoderBitRateKey: audioKbps * 1000,
        ])
        i.expectsMediaDataInRealTime = false
        writer.add(i)
        aIn = i
    }
    guard reader.startReading(), writer.startWriting() else {
        fail("encode_failed", "Couldn't start the export.")
    }
    writer.startSession(atSourceTime: .zero)

    let context = CIContext(options: [.cacheIntermediates: false])
    let frame = CGRect(x: 0, y: 0, width: width, height: height)
    let group = DispatchGroup()
    var lastShown = -1

    group.enter()
    vIn.requestMediaDataWhenReady(on: DispatchQueue(label: "video")) {
        while vIn.isReadyForMoreMediaData {
            guard let sample = vOut.copyNextSampleBuffer() else {
                vIn.markAsFinished()
                group.leave()
                return
            }
            let time = CMSampleBufferGetPresentationTimeStamp(sample)
            guard let src = CMSampleBufferGetImageBuffer(sample),
                  let pool = adaptor.pixelBufferPool
            else { continue }
            var dst: CVPixelBuffer?
            CVPixelBufferPoolCreatePixelBuffer(nil, pool, &dst)
            guard let dst else { continue }
            context.render(fitted(CIImage(cvPixelBuffer: src), into: frame), to: dst)
            adaptor.append(dst, withPresentationTime: time)
            let shown = Int(CMTimeGetSeconds(time) / seconds * 20)
            if shown != lastShown {
                lastShown = shown
                print("progress \(Double(shown) / 20)")
            }
        }
    }
    if let aIn, let aOut {
        group.enter()
        aIn.requestMediaDataWhenReady(on: DispatchQueue(label: "audio")) {
            while aIn.isReadyForMoreMediaData {
                guard let sample = aOut.copyNextSampleBuffer() else {
                    aIn.markAsFinished()
                    group.leave()
                    return
                }
                aIn.append(sample)
            }
        }
    }
    group.wait()
    let done = DispatchSemaphore(value: 0)
    writer.finishWriting { done.signal() }
    done.wait()
    guard writer.status == .completed, reader.status == .completed else {
        fail("encode_failed", "The export didn't finish.")
    }
    print("done")
}

/// `image` scaled to fit `frame`, centred over a blurred fill when the
/// shapes differ.
func fitted(_ image: CIImage, into frame: CGRect) -> CIImage {
    let e = image.extent
    let fit = min(frame.width / e.width, frame.height / e.height)
    let front = image
        .transformed(by: CGAffineTransform(scaleX: fit, y: fit))
        .transformed(by: CGAffineTransform(
            translationX: (frame.width - e.width * fit) / 2 - e.minX * fit,
            y: (frame.height - e.height * fit) / 2 - e.minY * fit
        ))
    // Same shape: nothing to fill.
    if abs(e.width * fit - frame.width) < 2 && abs(e.height * fit - frame.height) < 2 {
        return front.cropped(to: frame)
    }
    let fill = max(frame.width / e.width, frame.height / e.height)
    let back = image
        .transformed(by: CGAffineTransform(scaleX: fill, y: fill))
        .transformed(by: CGAffineTransform(
            translationX: (frame.width - e.width * fill) / 2,
            y: (frame.height - e.height * fill) / 2
        ))
        .clampedToExtent()
        .applyingGaussianBlur(sigma: 40)
        .applyingFilter("CIExposureAdjust", parameters: [kCIInputEVKey: -1.2])
        .cropped(to: frame)
    return front.composited(over: back)
}
