// Sound: volume envelopes, the mixdown, and mycut-av levels.

import AVFoundation
import Foundation

/// Volume, fades and volume keyframes for one piece of sound.
func applyVolume(_ s: Sound, to mix: AVMutableAudioMixInputParameters, boost: Double = 1) {
    let level = { (v: Double) in Float(min(1, max(0, v / boost))) }
    let points = s.envelope.filter { $0.count == 2 }
    if points.count >= 2 {
        mix.setVolume(level(points[0][1]), at: .zero)
        for (a, b) in zip(points, points.dropFirst()) where b[0] > a[0] {
            mix.setVolumeRamp(fromStartVolume: level(a[1]), toEndVolume: level(b[1]), timeRange: range(a[0], b[0] - a[0]))
        }
        return
    }
    let v = level(s.volume)
    mix.setVolume(v, at: .zero)
    if s.fadeIn > 0 { mix.setVolumeRamp(fromStartVolume: 0, toEndVolume: v, timeRange: range(s.at, s.fadeIn)) }
    if s.fadeOut > 0 { mix.setVolumeRamp(fromStartVolume: v, toEndVolume: 0, timeRange: range(s.at + s.length - s.fadeOut, s.fadeOut)) }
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
        try? insert(source, from: s.from, length: s.length, speed: s.speed, into: track, at: s.at)
        let mix = AVMutableAudioMixInputParameters(track: track)
        applyVolume(s, to: mix)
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

// MARK: - Levels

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
