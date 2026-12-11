// Moving the pointer, clicking and typing the way a person does on a
// screen recording: curved, unhurried glides that slow down on arrival,
// circling a small thing to point it out, and typing at a human pace.

import AppKit
import CoreGraphics
import Foundation

/// One thing to do, checked by MyCut before it gets here.
struct Act: Decodable {
    /// point, click, circle, type, key or scroll
    let kind: String
    let x: Double?
    let y: Double?
    /// Size of the thing pointed at, for circling it.
    let w: Double?
    let h: Double?
    let text: String?
    let keys: String?
    let clicks: Int?
    let right: Bool?
    let amount: Int?
    /// Where a drag ends.
    let x2: Double?
    let y2: Double?
    /// Seconds to rest on the spot afterwards.
    let rest: Double?
}

let source = CGEventSource(stateID: .hidSystemState)
let tick = 1.0 / 120.0

func pointer() -> CGPoint {
    CGEvent(source: nil)?.location ?? .zero
}

func sleep(_ seconds: Double) {
    if seconds > 0 { usleep(useconds_t(seconds * 1_000_000)) }
}

/// Set while the button is held, so moves become drags.
var holding = false

func moveEvent(_ p: CGPoint) {
    let e = CGEvent(mouseEventSource: source, mouseType: holding ? .leftMouseDragged : .mouseMoved, mouseCursorPosition: p, mouseButton: .left)
    e?.flags = []
    e?.post(tap: .cghidEventTap)
}

/// Smooth start and stop, the way a hand moves (minimum jerk).
func ease(_ t: Double) -> Double {
    t * t * t * (10 - 15 * t + 6 * t * t)
}

/// Glides from where the pointer is to `to` along a gentle curve.
func glide(to: CGPoint, seconds: Double? = nil) {
    let from = pointer()
    let dx = to.x - from.x
    let dy = to.y - from.y
    let distance = hypot(dx, dy)
    if distance < 1 { return }
    // Longer moves take longer, as with a real hand, within limits.
    let length = seconds ?? min(1.2, max(0.3, 0.22 + distance / 1700))
    // The curve bows a little to one side.
    let bow = Double.random(in: 0.06...0.16) * (Bool.random() ? 1 : -1)
    let nx = -dy / distance
    let ny = dx / distance
    let c1 = CGPoint(x: from.x + dx * 0.3 + nx * distance * bow, y: from.y + dy * 0.3 + ny * distance * bow)
    let c2 = CGPoint(x: from.x + dx * 0.75 + nx * distance * bow * 0.4, y: from.y + dy * 0.75 + ny * distance * bow * 0.4)
    let steps = max(8, Int(length / tick))
    for i in 1...steps {
        let t = ease(Double(i) / Double(steps))
        let u = 1 - t
        let x = u * u * u * from.x + 3 * u * u * t * c1.x + 3 * u * t * t * c2.x + t * t * t * to.x
        let y = u * u * u * from.y + 3 * u * u * t * c1.y + 3 * u * t * t * c2.y + t * t * t * to.y
        // A hand is never perfectly steady, except where it lands.
        let shake = i < steps ? Double.random(in: -0.5...0.5) : 0
        moveEvent(CGPoint(x: x + shake, y: y + shake))
        sleep(tick)
    }
}

/// Glides to `to`. Near the bottom edge it goes down to the edge first and
/// waits, so a hidden Dock slides up the way it does for a person.
func reach(_ to: CGPoint) {
    let bottom = CGDisplayBounds(CGMainDisplayID()).maxY
    if to.y > bottom - 110 {
        glide(to: CGPoint(x: to.x, y: bottom - 1))
        sleep(0.8)
    }
    glide(to: to)
}

/// Circles a spot once and a bit, a little unevenly, to point it out.
func circle(around c: CGPoint, w: Double, h: Double) {
    let rx = max(28, w / 2 + 14)
    let ry = max(22, h / 2 + 12)
    let start = Double.random(in: 0..<(2 * .pi))
    glide(to: CGPoint(x: c.x + rx * cos(start), y: c.y + ry * sin(start)))
    let turns = 1.3
    let length = 1.3
    let steps = Int(length / tick)
    let wobble = Double.random(in: 0...(2 * .pi))
    for i in 1...steps {
        let t = Double(i) / Double(steps)
        let a = start + 2 * .pi * turns * t
        let k = 1 + 0.07 * sin(3 * a + wobble)
        moveEvent(CGPoint(x: c.x + rx * k * cos(a), y: c.y + ry * k * sin(a)))
        sleep(tick)
    }
    glide(to: c, seconds: 0.35)
}

func click(at p: CGPoint, count: Int, right: Bool) {
    let (down, up, button): (CGEventType, CGEventType, CGMouseButton) =
        right ? (.rightMouseDown, .rightMouseUp, .right) : (.leftMouseDown, .leftMouseUp, .left)
    sleep(Double.random(in: 0.08...0.16))
    for n in 1...max(1, min(count, 3)) {
        for type in [down, up] {
            let e = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: p, mouseButton: button)
            e?.setIntegerValueField(.mouseEventClickState, value: Int64(n))
            e?.flags = []
            e?.post(tap: .cghidEventTap)
            sleep(type == down ? Double.random(in: 0.06...0.11) : 0.09)
        }
    }
}

/// Presses on `from`, carries it to `to` and lets go, like a hand.
func drag(from: CGPoint, to: CGPoint) {
    glide(to: from)
    sleep(Double.random(in: 0.15...0.25))
    let down = CGEvent(mouseEventSource: source, mouseType: .leftMouseDown, mouseCursorPosition: from, mouseButton: .left)
    down?.flags = []
    down?.post(tap: .cghidEventTap)
    holding = true
    // A short pull first, so the app sees a drag start.
    sleep(0.2)
    glide(to: CGPoint(x: from.x + 6, y: from.y + 4), seconds: 0.15)
    sleep(0.15)
    reach(to)
    // Hover over the drop spot so it can light up.
    sleep(0.5)
    holding = false
    let up = CGEvent(mouseEventSource: source, mouseType: .leftMouseUp, mouseCursorPosition: to, mouseButton: .left)
    up?.flags = []
    up?.post(tap: .cghidEventTap)
}

func typeText(_ s: String) {
    for ch in s {
        if ch == "\n" {
            press(36, flags: [])
        } else {
            let units = Array(String(ch).utf16)
            for isDown in [true, false] {
                let e = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: isDown)
                // No held modifiers, or the letters turn into shortcuts.
                e?.flags = []
                e?.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units)
                e?.post(tap: .cghidEventTap)
                sleep(0.008)
            }
        }
        // People slow down a touch after a word or sentence.
        let pause = " .,!?".contains(ch) ? Double.random(in: 0.09...0.2) : Double.random(in: 0.04...0.11)
        sleep(pause)
    }
}

let keyCodes: [String: CGKeyCode] = [
    "a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11,
    "q": 12, "w": 13, "e": 14, "r": 15, "y": 16, "t": 17, "1": 18, "2": 19, "3": 20, "4": 21,
    "6": 22, "5": 23, "=": 24, "9": 25, "7": 26, "-": 27, "8": 28, "0": 29, "]": 30, "o": 31,
    "u": 32, "[": 33, "i": 34, "p": 35, "l": 37, "j": 38, "'": 39, "k": 40, ";": 41, "\\": 42,
    ",": 43, "/": 44, "n": 45, "m": 46, ".": 47, "`": 50,
    "return": 36, "enter": 36, "tab": 48, "space": 49, "delete": 51, "backspace": 51,
    "escape": 53, "esc": 53, "left": 123, "right": 124, "down": 125, "up": 126,
    "home": 115, "end": 119, "pageup": 116, "pagedown": 121, "forwarddelete": 117,
]

func press(_ code: CGKeyCode, flags: CGEventFlags) {
    for isDown in [true, false] {
        let e = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: isDown)
        e?.flags = flags
        e?.post(tap: .cghidEventTap)
        sleep(0.03)
    }
}

/// Keys like "cmd+shift+s" or "return".
func pressKeys(_ combo: String) {
    var flags: CGEventFlags = []
    var key: CGKeyCode?
    for part in combo.lowercased().split(separator: "+").map(String.init) {
        switch part {
        case "cmd", "command": flags.insert(.maskCommand)
        case "shift": flags.insert(.maskShift)
        case "alt", "option", "opt": flags.insert(.maskAlternate)
        case "ctrl", "control": flags.insert(.maskControl)
        default: key = keyCodes[part]
        }
    }
    guard let key else { fail("bad_key", "Use keys like cmd+s, return, tab, escape or up.") }
    // A real keyboard marks arrow and page keys as function keys; without
    // that, shortcuts like ctrl+left (switch desktop) are ignored.
    if (115...126).contains(key) {
        flags.insert(.maskSecondaryFn)
        if (123...126).contains(key) { flags.insert(.maskNumericPad) }
    }
    press(key, flags: flags)
}

/// Scrolls smoothly, a few pixels at a time. Positive is down.
func scroll(_ lines: Int) {
    let total = lines * 40
    let steps = max(6, abs(lines) * 4)
    for i in 1...steps {
        let share = Int32((Double(total) * (ease(Double(i) / Double(steps)) - ease(Double(i - 1) / Double(steps)))).rounded())
        CGEvent(scrollWheelEvent2Source: source, units: .pixel, wheelCount: 1, wheel1: -share, wheel2: 0, wheel3: 0)?
            .post(tap: .cghidEventTap)
        sleep(tick)
    }
}

func act(json: String) {
    guard AXIsProcessTrusted() else { fail("no_accessibility", noAccessibility) }
    guard let data = json.data(using: .utf8), let a = try? JSONDecoder().decode(Act.self, from: data) else {
        fail("bad_act", "Couldn't read what to do.")
    }
    let spot = a.x.flatMap { x in a.y.map { CGPoint(x: x, y: $0) } }
    switch a.kind {
    case "point":
        if let spot { reach(spot) }
    case "circle":
        if let spot { circle(around: spot, w: a.w ?? 0, h: a.h ?? 0) }
    case "click":
        if let spot {
            reach(spot)
            click(at: spot, count: a.clicks ?? 1, right: a.right ?? false)
        }
    case "drag":
        if let spot, let x2 = a.x2, let y2 = a.y2 { drag(from: spot, to: CGPoint(x: x2, y: y2)) }
    case "type":
        typeText(a.text ?? "")
    case "key":
        pressKeys(a.keys ?? "")
    case "scroll":
        if let spot { glide(to: spot) }
        scroll(a.amount ?? 3)
    default:
        fail("bad_act", "Unknown action.")
    }
    sleep(min(a.rest ?? 0, 10))
    print("done")
}
