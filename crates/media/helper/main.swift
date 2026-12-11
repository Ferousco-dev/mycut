// mycut-av: MyCut's export engine, built on Apple's AVFoundation and Core Image.
//
//   mycut-av export <plan.json> <out.mp4>
//   mycut-av transcribe <plan.json> <words.json>
//   mycut-av fetch <https url> <out file> <max bytes>
//   mycut-av windows <out.json>
//   mycut-av record <display|display:id|window:id> <out.mov> <cursor.json> <max seconds>
//   mycut-av screen <out.json> <image dir> <app name or "">
//   mycut-av act <action json>
//   mycut-av encode <in.mp4> <out.mp4> <width> <height> <video kbps> <audio kbps>
//   mycut-av proxy <in video> <out.mp4> <long side>
//
// transcribe mixes the plan's sound and runs the Mac's own speech
// recognition on it (fully on this Mac, nothing is sent anywhere). It
// writes the words with their timeline times as JSON.
//
// The plan is written by crates/media from a checked project. Progress goes
// to stdout as "progress 0.42" lines, then "done". Failures print one line,
// "error <code> <message>", and exit with status 1. Nothing else is printed.

import Foundation

// MARK: - Main

let args = CommandLine.arguments
if args.count == 4 && args[1] == "export" {
    export(planPath: args[2], outPath: args[3])
} else if args.count == 5 && args[1] == "fetch", let max = Int64(args[4]) {
    fetch(url: args[2], outPath: args[3], max: max)
} else if args.count == 6 && args[1] == "reverse", let from = Double(args[3]), let length = Double(args[4]) {
    reverse(inPath: args[2], from: from, length: length, outPath: args[5])
} else if args.count == 4 && args[1] == "levels" {
    levels(planPath: args[2], outPath: args[3])
} else if args.count == 3 && args[1] == "windows" {
    windows(outPath: args[2])
} else if args.count == 6 && args[1] == "record", let max = Double(args[5]), max > 0 {
    record(target: args[2], outPath: args[3], cursorPath: args[4], maxSeconds: max)
} else if args.count == 4 && args[1] == "peaks" {
    peaks(inPath: args[2], outPath: args[3])
} else if args.count == 4 && args[1] == "lengths" {
    lengths(listPath: args[2], outPath: args[3])
} else if args.count == 4 && args[1] == "transcribe" {
    transcribe(planPath: args[2], outPath: args[3])
} else if args.count == 4 && args[1] == "speechwav" {
    speechWav(planPath: args[2], outPath: args[3])
} else if args.count == 5 && args[1] == "screen" {
    screen(outPath: args[2], imageDir: args[3], appName: args[4])
} else if args.count == 8 && args[1] == "encode", let w = Int(args[4]), let h = Int(args[5]), let vk = Int(args[6]), let ak = Int(args[7]) {
    encode(inPath: args[2], outPath: args[3], width: w, height: h, videoKbps: vk, audioKbps: ak)
} else if args.count == 5 && args[1] == "proxy", let side = Int(args[4]) {
    proxy(inPath: args[2], outPath: args[3], longSide: side)
} else if args.count == 3 && args[1] == "act" {
    act(json: args[2])
} else if args.count == 4 && args[1] == "towav" {
    toWav(inPath: args[2], outPath: args[3])
} else {
    fail("usage", "usage: mycut-av export|transcribe|levels <plan.json> <out>")
}
