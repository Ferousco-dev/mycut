// Reading what is on screen through the Mac's accessibility tree (what
// VoiceOver reads), so an agent can see an app as text instead of pictures.
// Pictures on screen are cut out one by one, so only those get looked at.

import AppKit
import ApplicationServices
import Foundation
import ScreenCaptureKit

/// One thing on screen. Positions are screen points from the top left.
struct Element: Encodable {
    let n: Int
    let role: String
    let label: String
    let value: String
    let x: Double
    let y: Double
    let w: Double
    let h: Double
    let depth: Int
    let enabled: Bool
    let focused: Bool
    /// A cut-out of this picture, when it is one.
    var image: String?
}

struct ScreenMap: Encodable {
    let app: String
    let window: String
    let width: Double
    let height: Double
    var elements: [Element]
}

let noAccessibility = "Allow Accessibility for the app that runs mycut (System Settings, Privacy & Security, Accessibility), then try again."

/// Most things to list, so the map stays short enough to read.
let maxElements = 500
let maxDepth = 30

/// Roles worth listing. Plain groups are walked through but not listed.
let shownRoles: Set<String> = [
    "AXButton", "AXCheckBox", "AXRadioButton", "AXPopUpButton", "AXMenuButton",
    "AXTextField", "AXTextArea", "AXSearchField", "AXComboBox", "AXSlider",
    "AXLink", "AXImage", "AXStaticText", "AXHeading", "AXTab", "AXTabGroup",
    "AXMenuItem", "AXMenuBarItem", "AXDisclosureTriangle", "AXIncrementor",
    "AXCell", "AXRow", "AXToolbar", "AXWebArea", "AXSwitch", "AXToggle",
    "AXMenu", "AXScrollArea", "AXDockItem",
]

/// Roles left out unless they have a name of their own.
let silentHolders: Set<String> = [
    "AXStaticText", "AXRow", "AXCell", "AXToolbar", "AXWebArea", "AXTabGroup", "AXScrollArea",
]

func attribute(_ e: AXUIElement, _ name: String) -> CFTypeRef? {
    var v: CFTypeRef?
    return AXUIElementCopyAttributeValue(e, name as CFString, &v) == .success ? v : nil
}

func text(_ e: AXUIElement, _ name: String) -> String {
    guard let v = attribute(e, name) else { return "" }
    if let s = v as? String { return s }
    if let n = v as? NSNumber { return n.stringValue }
    return ""
}

func frame(_ e: AXUIElement) -> CGRect? {
    guard let p = attribute(e, "AXPosition"), let s = attribute(e, "AXSize"),
          CFGetTypeID(p) == AXValueGetTypeID(), CFGetTypeID(s) == AXValueGetTypeID()
    else { return nil }
    var point = CGPoint.zero
    var size = CGSize.zero
    // Both were checked to be AXValues just above, so the casts hold.
    AXValueGetValue(p as! AXValue, .cgPoint, &point)
    AXValueGetValue(s as! AXValue, .cgSize, &size)
    return CGRect(origin: point, size: size)
}

func children(_ e: AXUIElement) -> [AXUIElement] {
    (attribute(e, "AXChildren") as? [AXUIElement]) ?? []
}

func short(_ s: String, _ max: Int) -> String {
    let one = s.split(whereSeparator: \.isNewline).joined(separator: " ")
    return one.count > max ? String(one.prefix(max)) + "…" : one
}

/// The app to read: the one named, else the one in front.
func findApp(_ name: String) -> NSRunningApplication? {
    if name.isEmpty { return NSWorkspace.shared.frontmostApplication }
    // Background apps count too when named, like the Dock.
    let apps = NSWorkspace.shared.runningApplications
    let want = name.lowercased()
    return apps.first { ($0.localizedName ?? "").lowercased() == want }
        ?? apps.first { ($0.bundleIdentifier ?? "").lowercased() == want }
        ?? apps.first { ($0.localizedName ?? "").lowercased().contains(want) }
}

func walk(_ e: AXUIElement, depth: Int, visible: CGRect, into list: inout [Element]) {
    if list.count >= maxElements || depth > maxDepth { return }
    let role = text(e, "AXRole")
    var nextDepth = depth
    if shownRoles.contains(role), let f = frame(e), f.width >= 2, f.height >= 2, f.intersects(visible) {
        let label = [text(e, "AXTitle"), text(e, "AXDescription"), text(e, "AXHelp")]
            .first { !$0.isEmpty } ?? ""
        let value = role == "AXImage" ? "" : text(e, "AXValue")
        // Rows, cells and other holders only show when they have a name;
        // the text inside them says what they are.
        let says = !label.isEmpty || !value.isEmpty
        let enabled = (attribute(e, "AXEnabled") as? Bool) ?? true
        // A menu's dividers are greyed-out items with no name.
        let divider = role == "AXMenuItem" && !says && !enabled
        if (says || !silentHolders.contains(role)) && !divider {
            list.append(Element(
                n: list.count + 1, role: role == "AXStaticText" ? "text" : role == "AXDockItem" ? "dock item" : String(role.dropFirst(2)).lowercased(),
                label: short(label, 100), value: short(value, 160),
                x: f.minX, y: f.minY, w: f.width, h: f.height, depth: depth,
                enabled: enabled,
                focused: (attribute(e, "AXFocused") as? Bool) ?? false
            ))
            nextDepth = depth + 1
        }
    }
    for c in children(e) {
        walk(c, depth: nextDepth, visible: visible, into: &list)
    }
}

/// A right-click menu opens at the pointer, and some apps (Finder's
/// desktop) don't list it among their children, so look right beside the
/// pointer in each direction for an open menu of this app.
func menuAtPointer(pid: pid_t) -> AXUIElement? {
    let sys = AXUIElementCreateSystemWide()
    let at = pointer()
    for (dx, dy) in [(14.0, 10.0), (14.0, -10.0), (-14.0, 10.0), (-14.0, -10.0)] {
        var hit: AXUIElement?
        guard AXUIElementCopyElementAtPosition(sys, Float(at.x + dx), Float(at.y + dy), &hit) == .success else { continue }
        var e = hit
        var steps = 0
        while let cur = e, steps < 6 {
            var owner: pid_t = 0
            AXUIElementGetPid(cur, &owner)
            if owner != pid { break }
            if text(cur, "AXRole") == "AXMenu" { return cur }
            e = attribute(cur, "AXParent").flatMap { v in
                CFGetTypeID(v) == AXUIElementGetTypeID() ? (v as! AXUIElement) : nil
            }
            steps += 1
        }
    }
    return nil
}

/// A picture of the main display, for cutting out images.
func displayShot() -> (CGImage, Double)? {
    let done = DispatchSemaphore(value: 0)
    var shot: CGImage?
    var scale = 1.0
    Task {
        defer { done.signal() }
        guard let content = try? await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true),
              let display = content.displays.first(where: { $0.displayID == CGMainDisplayID() })
        else { return }
        let config = SCStreamConfiguration()
        scale = Double(CGDisplayPixelsWide(display.displayID)) / Double(display.width)
        scale = max(scale, NSScreen.main?.backingScaleFactor ?? 1)
        config.width = Int(Double(display.width) * scale)
        config.height = Int(Double(display.height) * scale)
        config.showsCursor = false
        let filter = SCContentFilter(display: display, excludingWindows: [])
        shot = try? await SCScreenshotManager.captureImage(contentFilter: filter, configuration: config)
    }
    done.wait()
    guard let shot else { return nil }
    return (shot, scale)
}

func savePNG(_ image: CGImage, to path: String) -> Bool {
    let rep = NSBitmapImageRep(cgImage: image)
    guard let data = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? data.write(to: URL(fileURLWithPath: path))) != nil
}

func screen(outPath: String, imageDir: String, appName: String) {
    NSApplication.shared.setActivationPolicy(.prohibited)
    guard AXIsProcessTrusted() else { fail("no_accessibility", noAccessibility) }
    guard let app = findApp(appName) else { fail("no_app", "That app isn't open.") }
    let root = AXUIElementCreateApplication(app.processIdentifier)
    // Chrome and Electron apps only fill in their tree when asked.
    AXUIElementSetAttributeValue(root, "AXManualAccessibility" as CFString, kCFBooleanTrue)
    let bounds = CGDisplayBounds(CGMainDisplayID())
    let windows = (attribute(root, "AXWindows") as? [AXUIElement]) ?? []
    let focused = attribute(root, "AXFocusedWindow").flatMap { v in
        CFGetTypeID(v) == AXUIElementGetTypeID() ? (v as! AXUIElement) : nil
    }
    let front = windows.isEmpty ? nil : (focused ?? windows.first)
    // An open menu (like a right-click menu) comes first, since it covers
    // the window and is what can be clicked next. The Finder's desktop
    // comes last.
    let top = (attribute(root, "AXChildren") as? [AXUIElement]) ?? []
    var list: [Element] = []
    for menu in top where text(menu, "AXRole") == "AXMenu" {
        walk(menu, depth: 0, visible: bounds, into: &list)
    }
    if list.isEmpty, let menu = menuAtPointer(pid: app.processIdentifier) {
        walk(menu, depth: 0, visible: bounds, into: &list)
    }
    if let front {
        walk(front, depth: 0, visible: bounds, into: &list)
    }
    // A hidden Dock sits below the screen: bring it up, as a person would.
    if app.bundleIdentifier == "com.apple.dock" {
        let bottom = bounds.maxY
        glide(to: CGPoint(x: pointer().x, y: bottom - 1))
        sleep(0.9)
    }
    let isFinder = top.contains { text($0, "AXSubrole") == "AXDesktop" }
    if list.isEmpty && !isFinder {
        // Apps with no real window, like the Dock, show their items directly.
        for item in top where !["AXMenuBar", "AXWindow", "AXMenu"].contains(text(item, "AXRole")) {
            walk(item, depth: 0, visible: bounds, into: &list)
        }
    }
    for desk in top where text(desk, "AXSubrole") == "AXDesktop" && !(front.map { CFEqual($0, desk) } ?? false) {
        walk(desk, depth: 0, visible: bounds, into: &list)
    }
    // Pictures of a useful size get a cut-out of their own.
    let pictures = list.indices.filter { list[$0].role == "image" && list[$0].w >= 24 && list[$0].h >= 24 }
    if !pictures.isEmpty, let (shot, scale) = displayShot() {
        for i in pictures.prefix(40) {
            let e = list[i]
            let r = CGRect(x: (e.x - bounds.minX) * scale, y: (e.y - bounds.minY) * scale, width: e.w * scale, height: e.h * scale)
            guard let cut = shot.cropping(to: r.integral) else { continue }
            let path = (imageDir as NSString).appendingPathComponent("\(e.n).png")
            if savePNG(cut, to: path) { list[i].image = path }
        }
    }
    let map = ScreenMap(
        app: app.localizedName ?? "", window: front.map { text($0, "AXTitle") } ?? "",
        width: bounds.width, height: bounds.height, elements: list
    )
    guard let data = try? JSONEncoder().encode(map), (try? data.write(to: URL(fileURLWithPath: outPath))) != nil else {
        fail("write_failed", "Couldn't save the screen map.")
    }
    print("done")
}
