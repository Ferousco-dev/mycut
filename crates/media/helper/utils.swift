// Small helpers shared by every command: output, times, plan reading and
// putting pieces of footage on a composition track.

import AVFoundation
import Foundation

// MARK: - Output

func say(_ line: String) {
    FileHandle.standardOutput.write((line + "\n").data(using: .utf8)!)
}

func fail(_ code: String, _ message: String) -> Never {
    say("error \(code) \(message)")
    exit(1)
}

func cm(_ seconds: Double) -> CMTime { CMTime(seconds: seconds, preferredTimescale: 120_000) }
func range(_ start: Double, _ length: Double) -> CMTimeRange { CMTimeRange(start: cm(start), duration: cm(length)) }

extension URL {
    func creatingFolder() -> URL {
        try? FileManager.default.createDirectory(at: self, withIntermediateDirectories: true)
        return self
    }
}

func readPlan(_ path: String) -> Plan {
    guard let data = FileManager.default.contents(atPath: path) else { fail("bad_plan", "The plan is missing.") }
    let decoder = JSONDecoder()
    decoder.keyDecodingStrategy = .convertFromSnakeCase
    guard let plan = try? decoder.decode(Plan.self, from: data) else { fail("bad_plan", "The plan couldn't be read.") }
    return plan
}

/// Puts `length` seconds of timeline at `at`, playing the source from `from`
/// at `speed`. Speed 0 holds a single frame.
func insert(_ source: AVAssetTrack, from: Double, length: Double, speed: Double, into track: AVMutableCompositionTrack?, at: Double) throws {
    guard let track else { return }
    let played = speed > 0 ? length * speed : 1.0 / 60.0
    // Leave a real gap when the piece starts after the track's end.
    let end = track.timeRange.end
    if cm(at) > end {
        track.insertEmptyTimeRange(CMTimeRange(start: end, end: cm(at)))
    }
    try track.insertTimeRange(range(from, played), of: source, at: cm(at))
    if abs(played - length) > 0.0005 {
        track.scaleTimeRange(range(at, played), toDuration: cm(length))
    }
}

/// Footage just before and after a clip, for a transition. Uses the real
/// frames when the file has them, and holds the first or last frame when not.
func handles(_ source: AVAssetTrack, item: Item, lead: Double, tail: Double, into track: AVMutableCompositionTrack?) throws {
    let speed = item.speed
    if lead > 0 {
        let before = item.from - lead * speed
        if speed > 0 && before >= 0 {
            try insert(source, from: before, length: lead, speed: speed, into: track, at: item.at - lead)
        } else {
            try insert(source, from: item.from, length: lead, speed: 0, into: track, at: item.at - lead)
        }
    }
    if tail > 0 {
        let after = item.from + item.length * speed
        let end = source.timeRange.end.seconds
        if speed > 0 && after + tail * speed <= end {
            try insert(source, from: after, length: tail, speed: speed, into: track, at: item.at + item.length)
        } else {
            let last = max(item.from, (speed > 0 ? after : item.from) - 1.0 / 30)
            try insert(source, from: min(last, end - 1.0 / 30), length: tail, speed: 0, into: track, at: item.at + item.length)
        }
    }
}
