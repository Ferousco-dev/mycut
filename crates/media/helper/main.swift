// mycut-av: MyCut's export engine, built on Apple's AVFoundation and Core Image.
//
//   mycut-av export <plan.json> <out.mp4>
//   mycut-av transcribe <plan.json> <words.json>
//   mycut-av fetch <https url> <out file> <max bytes>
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
} else if args.count == 4 && args[1] == "peaks" {
    peaks(inPath: args[2], outPath: args[3])
} else if args.count == 4 && args[1] == "lengths" {
    lengths(listPath: args[2], outPath: args[3])
} else if args.count == 4 && args[1] == "transcribe" {
    transcribe(planPath: args[2], outPath: args[3])
} else {
    fail("usage", "usage: mycut-av export|transcribe|levels <plan.json> <out>")
}
