import AVFoundation
import Foundation

/// The timeline's sound as 16 kHz mono 16-bit WAV, the form Whisper reads.
func speechWav(planPath: String, outPath: String) {
    let plan = readPlan(planPath)
    guard plan.duration > 0 else { fail("empty", "There's nothing on the timeline to listen to.") }
    let folder = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("mycut-speech-\(getpid())", isDirectory: true).creatingFolder()
    defer { try? FileManager.default.removeItem(at: folder) }
    let mixed = folder.appendingPathComponent("sound.m4a")
    say("progress 0.05")
    mixdown(plan, to: mixed)
    say("progress 0.5")
    writeWav(from: mixed, to: outPath, rate: 16_000)
    say("done")
}

/// Any sound file as mono 16-bit WAV, at its own rate. Pocket TTS only
/// reads this kind of file for a voice to clone.
func toWav(inPath: String, outPath: String) {
    let url = URL(fileURLWithPath: inPath)
    guard let input = try? AVAudioFile(forReading: url) else { fail("bad_sound", "Couldn't read that sound file.") }
    writeWav(from: url, to: outPath, rate: input.processingFormat.sampleRate)
    say("done")
}

func writeWav(from url: URL, to outPath: String, rate: Double) {
    guard let input = try? AVAudioFile(forReading: url),
          let target = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: rate, channels: 1, interleaved: true),
          let converter = AVAudioConverter(from: input.processingFormat, to: target)
    else { fail("speech_failed", "Couldn't read the sound.") }
    let settings: [String: Any] = [
        AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: rate, AVNumberOfChannelsKey: 1,
        AVLinearPCMBitDepthKey: 16, AVLinearPCMIsFloatKey: false, AVLinearPCMIsBigEndianKey: false,
    ]
    guard let output = try? AVAudioFile(forWriting: URL(fileURLWithPath: outPath), settings: settings, commonFormat: .pcmFormatInt16, interleaved: true) else {
        fail("speech_failed", "Couldn't write the sound.")
    }
    let chunk: AVAudioFrameCount = 32_768
    var finished = false
    while !finished {
        guard let out = AVAudioPCMBuffer(pcmFormat: target, frameCapacity: chunk) else { break }
        var error: NSError?
        let status = converter.convert(to: out, error: &error) { _, inputStatus in
            guard let buf = AVAudioPCMBuffer(pcmFormat: input.processingFormat, frameCapacity: chunk),
                  (try? input.read(into: buf, frameCount: chunk)) != nil, buf.frameLength > 0
            else { inputStatus.pointee = .endOfStream; return nil }
            inputStatus.pointee = .haveData
            return buf
        }
        if out.frameLength > 0 { try? output.write(from: out) }
        if status == .endOfStream || status == .error || out.frameLength == 0 { finished = true }
    }
}
