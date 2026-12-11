// mycut-av transcribe: on-device speech recognition for captions.

import AVFoundation
import Foundation
import Speech

// MARK: - Captions

struct Word: Encodable {
    let text: String
    let start: Double
    let end: Double
}

struct Words: Encodable {
    let locale: String
    let words: [Word]
}

/// The person's language if its speech model is on this Mac, else English.
func pickLocale() async -> Locale? {
    let installed = await SpeechTranscriber.installedLocales
    let mine = Locale.current
    if let exact = installed.first(where: { $0.identifier == mine.identifier }) { return exact }
    if let sameLanguage = installed.first(where: { $0.language.languageCode == mine.language.languageCode }) { return sameLanguage }
    return installed.first(where: { $0.identifier == "en_US" }) ?? installed.first
}

func transcribe(planPath: String, outPath: String) {
    let plan = readPlan(planPath)
    guard plan.duration > 0 else { fail("empty", "There's nothing on the timeline to caption.") }
    let folder = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("mycut-captions-\(getpid())", isDirectory: true).creatingFolder()
    defer { try? FileManager.default.removeItem(at: folder) }
    let audioURL = folder.appendingPathComponent("sound.m4a")
    say("progress 0.05")
    mixdown(plan, to: audioURL)
    say("progress 0.15")

    let done = DispatchSemaphore(value: 0)
    var outcome: Result<Words, Error>?
    Task {
        do {
            guard SpeechTranscriber.isAvailable, let locale = await pickLocale() else {
                throw NSError(domain: "mycut", code: 2)
            }
            let transcriber = SpeechTranscriber(locale: locale, transcriptionOptions: [], reportingOptions: [], attributeOptions: [.audioTimeRange])
            let file = try AVAudioFile(forReading: audioURL)
            let collect = Task { () -> [Word] in
                var words: [Word] = []
                for try await result in transcriber.results {
                    for run in result.text.runs {
                        let piece = String(result.text[run.range].characters)
                        if let time = run.audioTimeRange {
                            let text = piece.trimmingCharacters(in: .whitespacesAndNewlines)
                            if !text.isEmpty {
                                words.append(Word(text: text, start: time.start.seconds, end: time.end.seconds))
                            }
                        } else if let last = words.last {
                            // Punctuation without its own time joins the word before it.
                            let extra = piece.trimmingCharacters(in: .whitespacesAndNewlines)
                            if !extra.isEmpty {
                                words[words.count - 1] = Word(text: last.text + extra, start: last.start, end: last.end)
                            }
                        }
                    }
                    let reached = result.range.end.seconds
                    if reached.isFinite { say("progress \(min(0.99, 0.15 + 0.85 * reached / plan.duration))") }
                }
                return words
            }
            let analyzer = SpeechAnalyzer(modules: [transcriber])
            if let end = try await analyzer.analyzeSequence(from: file) {
                try await analyzer.finalizeAndFinish(through: end)
            } else {
                await analyzer.cancelAndFinishNow()
            }
            outcome = .success(Words(locale: locale.identifier, words: try await collect.value))
        } catch {
            outcome = .failure(error)
        }
        done.signal()
    }
    done.wait()
    switch outcome {
    case .success(let words):
        let encoder = JSONEncoder()
        guard let data = try? encoder.encode(words), FileManager.default.createFile(atPath: outPath, contents: data) else {
            fail("transcribe_failed", "Couldn't save the captions.")
        }
        say("progress 1.0")
        say("done")
    case .failure(let error as NSError) where error.domain == "mycut":
        fail("no_speech_model", "This Mac has no speech model for your language yet. Add one in System Settings › Keyboard › Dictation.")
    case .failure(let error):
        fail("transcribe_failed", "Speech recognition didn't finish: \(error.localizedDescription)")
    case .none:
        fail("transcribe_failed", "Speech recognition didn't finish.")
    }
}
