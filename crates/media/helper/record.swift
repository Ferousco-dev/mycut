// Recording the screen or one window with ScreenCaptureKit, plus the
// cursor's path, so edits can zoom in on where things happen.

import AppKit
import Foundation
import ScreenCaptureKit

/// Something that can be recorded: a display or a window.
struct Shareable: Encodable {
    let id: UInt32
    let kind: String
    let app: String
    let title: String
    let width: Int
    let height: Int
}

/// Where the cursor was, for one recording. Positions are 0 to 1 across the
/// recorded area, from its top left; `down` is 1 while the mouse is pressed.
struct CursorPath: Encodable {
    let fps: Int
    let width: Int
    let height: Int
    /// [seconds, x, y, down]
    var points: [[Double]]
}

let noPermission = "Allow screen recording for the app that runs mycut (System Settings, Privacy & Security, Screen & System Audio Recording), then try again."

func shareableContent() -> SCShareableContent {
    let done = DispatchSemaphore(value: 0)
    var content: SCShareableContent?
    Task {
        content = try? await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true)
        done.signal()
    }
    done.wait()
    guard let content else { fail("no_permission", noPermission) }
    return content
}

/// Real app windows: on screen, normal level, a usable size, not our own.
func recordableWindows(_ content: SCShareableContent) -> [SCWindow] {
    content.windows.filter { w in
        w.windowLayer == 0 && w.frame.width >= 120 && w.frame.height >= 80
            && w.owningApplication.map { !$0.applicationName.isEmpty } == true
    }
}

/// Writes what can be recorded as JSON: displays first, then windows.
func windows(outPath: String) {
    let content = shareableContent()
    var list = content.displays.map {
        Shareable(id: $0.displayID, kind: "display", app: "", title: $0.displayID == CGMainDisplayID() ? "Main display" : "Display",
                  width: $0.width, height: $0.height)
    }
    list += recordableWindows(content).map {
        Shareable(id: $0.windowID, kind: "window", app: $0.owningApplication?.applicationName ?? "",
                  title: $0.title ?? "", width: Int($0.frame.width), height: Int($0.frame.height))
    }
    guard let data = try? JSONEncoder().encode(list), FileManager.default.createFile(atPath: outPath, contents: data) else {
        fail("write_failed", "Couldn't write the list.")
    }
    say("done")
}

final class Recorder: NSObject, SCRecordingOutputDelegate, SCStreamDelegate {
    let finished = DispatchSemaphore(value: 0)
    private let lock = NSLock()
    private var startedAt: Date?
    private(set) var failure: String?

    var started: Date? { lock.lock(); defer { lock.unlock() }; return startedAt }

    func recordingOutputDidStartRecording(_ recordingOutput: SCRecordingOutput) {
        lock.lock(); startedAt = Date(); lock.unlock()
        say("recording")
    }
    func recordingOutputDidFinishRecording(_ recordingOutput: SCRecordingOutput) { finished.signal() }
    func recordingOutput(_ recordingOutput: SCRecordingOutput, didFailWithError error: Error) {
        failure = error.localizedDescription
        finished.signal()
    }
    func stream(_ stream: SCStream, didStopWithError error: Error) {
        failure = error.localizedDescription
        finished.signal()
    }
}

/// Records `target` ("display" for the main display, "display:<id>" or
/// "window:<id>") into `outPath` until it gets SIGINT or SIGTERM, or
/// `maxSeconds` pass. Prints "recording" once frames are being written.
func record(target: String, outPath: String, cursorPath: String, maxSeconds: Double) {
    signal(SIGPIPE, SIG_IGN)
    // Window capture needs the window server connection AppKit sets up.
    // "Prohibited" keeps the helper out of the Dock: no bouncing icon.
    NSApplication.shared.setActivationPolicy(.prohibited)
    let content = shareableContent()
    let parts = target.split(separator: ":")
    let id = parts.count == 2 ? UInt32(parts[1]) : nil
    let filter: SCContentFilter
    let area: CGRect
    if parts.first == "window" {
        guard let w = recordableWindows(content).first(where: { $0.windowID == id }) else {
            fail("not_found", "That window isn't open any more. List them again with mycut record windows.")
        }
        filter = SCContentFilter(desktopIndependentWindow: w)
        area = w.frame
    } else {
        let wanted = id ?? CGMainDisplayID()
        guard let d = content.displays.first(where: { $0.displayID == wanted }) else {
            fail("not_found", "That display isn't connected.")
        }
        filter = SCContentFilter(display: d, excludingWindows: [])
        area = CGDisplayBounds(d.displayID)
    }
    let scale = Double(filter.pointPixelScale)
    let config = SCStreamConfiguration()
    // Even sizes: video encoders want them.
    config.width = (Int(filter.contentRect.width * scale) / 2) * 2
    config.height = (Int(filter.contentRect.height * scale) / 2) * 2
    config.minimumFrameInterval = CMTime(value: 1, timescale: 60)
    config.showsCursor = true
    config.capturesAudio = false

    let recorder = Recorder()
    let stream = SCStream(filter: filter, configuration: config, delegate: recorder)
    let output = SCRecordingOutputConfiguration()
    output.outputURL = URL(fileURLWithPath: outPath)
    output.outputFileType = .mov
    output.videoCodecType = .h264
    let recording = SCRecordingOutput(configuration: output, delegate: recorder)
    do { try stream.addRecordingOutput(recording) } catch { fail("record_failed", "Couldn't start recording.") }

    let began = DispatchSemaphore(value: 0)
    var startError: String?
    Task {
        do { try await stream.startCapture() } catch { startError = error.localizedDescription }
        began.signal()
    }
    began.wait()
    if startError != nil { fail("no_permission", noPermission) }

    // The cursor, 30 times a second. Reading its position needs no permission.
    var path = CursorPath(fps: 30, width: config.width, height: config.height, points: [])
    let pathLock = NSLock()
    let timer = DispatchSource.makeTimerSource(queue: DispatchQueue(label: "cursor"))
    timer.schedule(deadline: .now(), repeating: 1.0 / 30)
    timer.setEventHandler {
        guard let start = recorder.started, let at = CGEvent(source: nil)?.location else { return }
        let t = Date().timeIntervalSince(start)
        let x = (at.x - area.minX) / area.width, y = (at.y - area.minY) / area.height
        let down = NSEvent.pressedMouseButtons & 1 == 1 ? 1.0 : 0.0
        pathLock.lock()
        path.points.append([(t * 1000).rounded() / 1000, (x * 10000).rounded() / 10000, (y * 10000).rounded() / 10000, down])
        pathLock.unlock()
    }
    timer.resume()

    // Stop on a signal from `mycut record stop`, or when time runs out.
    let stop = DispatchQueue(label: "stop")
    var sources: [DispatchSourceSignal] = []
    let stopOnce = { Task { try? await stream.stopCapture() } }
    for sig in [SIGINT, SIGTERM] {
        signal(sig, SIG_IGN)
        let source = DispatchSource.makeSignalSource(signal: sig, queue: stop)
        source.setEventHandler { _ = stopOnce() }
        source.resume()
        sources.append(source)
    }
    stop.asyncAfter(deadline: .now() + maxSeconds) { _ = stopOnce() }

    recorder.finished.wait()
    timer.cancel()
    if let failure = recorder.failure, recorder.started == nil {
        fail("record_failed", "The recording stopped: \(failure)")
    }
    pathLock.lock()
    let data = try? JSONEncoder().encode(path)
    pathLock.unlock()
    guard let data, FileManager.default.createFile(atPath: cursorPath, contents: data) else {
        fail("write_failed", "Couldn't save the cursor path.")
    }
    say("done")
    _ = sources
}
