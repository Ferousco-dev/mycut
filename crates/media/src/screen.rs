//! Seeing and using the screen as text: the Mac's accessibility tree turned
//! into a short numbered map, and pointer, click and typing that move like
//! a person on a screen recording. Pictures on screen are cut out on their
//! own, so an agent looks only at the ones it needs.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::{ExportError, cache_dir, helper};

/// One thing on screen, in screen points from the top left.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Element {
    pub n: usize,
    pub role: String,
    pub label: String,
    pub value: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub depth: usize,
    pub enabled: bool,
    pub focused: bool,
    pub image: Option<PathBuf>,
}

impl Element {
    pub fn centre(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ScreenMap {
    pub app: String,
    pub window: String,
    pub width: f64,
    pub height: f64,
    pub elements: Vec<Element>,
}

/// Longest text typed in one go.
pub const MAX_TYPE_CHARS: usize = 2000;
/// Longest rest after an action, in seconds.
const MAX_REST: f64 = 10.0;

fn failed(code: &str, message: &str) -> ExportError {
    ExportError::Helper {
        code: code.into(),
        message: message.into(),
    }
}

fn dir() -> Result<PathBuf, ExportError> {
    let dir = cache_dir()?.join("screen");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn run(args: &[&std::ffi::OsStr]) -> Result<(), ExportError> {
    let out = Command::new(helper()?)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if let Some(rest) = text.lines().find_map(|l| l.strip_prefix("error ")) {
        let (code, message) = rest.split_once(' ').unwrap_or((rest, ""));
        return Err(failed(code, message));
    }
    if text.lines().any(|l| l == "done") {
        Ok(())
    } else {
        Err(failed("helper_failed", "The screen helper stopped early."))
    }
}

/// An app name the helper may look for: plain words, dots and dashes.
fn app_ok(name: &str) -> bool {
    name.len() <= 80
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_'))
}

/// Reads the app in front (or the one named) into a map, and keeps it so
/// actions can name things by number.
pub fn read_screen(app: Option<&str>) -> Result<ScreenMap, ExportError> {
    let app = app.unwrap_or("");
    if !app_ok(app) {
        return Err(failed("bad_app", "Give the app's name, like Safari."));
    }
    let dir = dir()?;
    // Old cut-outs would be mistaken for this screen's pictures.
    for entry in fs::read_dir(&dir)?.flatten() {
        if entry.path().extension().is_some_and(|e| e == "png") {
            let _ = fs::remove_file(entry.path());
        }
    }
    let out = dir.join("last.json");
    run(&[
        "screen".as_ref(),
        out.as_os_str(),
        dir.as_os_str(),
        app.as_ref(),
    ])?;
    let bytes = fs::read(&out)?;
    serde_json::from_slice(&bytes).map_err(|_| failed("bad_map", "Couldn't read the screen map."))
}

/// The last map read, for finding things by number.
pub fn last_screen() -> Result<ScreenMap, ExportError> {
    let bytes = fs::read(dir()?.join("last.json"))
        .map_err(|_| failed("no_map", "Read the screen first: mycut screen."))?;
    serde_json::from_slice(&bytes).map_err(|_| failed("bad_map", "Couldn't read the screen map."))
}

/// The map as short Markdown: one numbered line per thing, nested as on
/// screen, with the centre point and any picture's cut-out.
pub fn markdown(map: &ScreenMap) -> String {
    let mut out = String::new();
    let title = if map.window.is_empty() {
        map.app.clone()
    } else {
        format!("{}: {}", map.app, map.window)
    };
    let _ = writeln!(out, "# {title}");
    let _ = writeln!(
        out,
        "Screen {}x{} points. Act on a number: mycut screen click 12, point 12, circle 12.\n",
        map.width.round(),
        map.height.round()
    );
    if map.elements.is_empty() {
        out.push_str("Nothing readable in this window. Its app may not support accessibility; look at a screenshot instead.\n");
    }
    for e in &map.elements {
        let indent = "  ".repeat(e.depth.min(8));
        let mut line = format!("{indent}- [{}] {}", e.n, e.role);
        if !e.label.is_empty() {
            let _ = write!(line, " \"{}\"", e.label);
        }
        if !e.value.is_empty() {
            let sep = if e.label.is_empty() { " " } else { " = " };
            let _ = write!(line, "{sep}\"{}\"", e.value);
        }
        let (cx, cy) = e.centre();
        let _ = write!(line, " @{},{}", cx.round(), cy.round());
        if !e.enabled {
            line.push_str(" (off)");
        }
        if e.focused {
            line.push_str(" (focused)");
        }
        if let Some(img) = &e.image {
            let _ = write!(line, " (picture: {})", img.display());
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// Where an action happens: a numbered thing from the last map, or a point.
#[derive(Debug, Clone, PartialEq)]
pub enum Spot {
    Element(usize),
    Point(f64, f64),
}

impl Spot {
    /// `12` is thing 12; `640,400` is a point.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if let Some((x, y)) = text.split_once(',') {
            let (x, y) = (x.trim().parse().ok()?, y.trim().parse().ok()?);
            return (f64::is_finite(x) && f64::is_finite(y)).then_some(Spot::Point(x, y));
        }
        text.parse().ok().map(Spot::Element)
    }

    /// The centre and size of the spot.
    fn resolve(&self) -> Result<(f64, f64, f64, f64), ExportError> {
        match self {
            Spot::Point(x, y) => Ok((*x, *y, 0.0, 0.0)),
            Spot::Element(n) => {
                let map = last_screen()?;
                let e = map.elements.iter().find(|e| e.n == *n).ok_or_else(|| {
                    failed(
                        "no_such_thing",
                        "That number isn't on the last screen map. Read the screen again.",
                    )
                })?;
                let (cx, cy) = e.centre();
                Ok((cx, cy, e.w, e.h))
            }
        }
    }
}

/// Something to do on screen.
#[derive(Debug, Clone)]
pub enum Action {
    /// Glide the pointer there and rest.
    Point(Spot),
    /// Glide there and circle it, to point it out.
    Circle(Spot),
    Click {
        at: Spot,
        clicks: u8,
        right: bool,
    },
    /// Press on one spot, carry it to another and let go.
    Drag {
        from: Spot,
        to: Spot,
    },
    Type(String),
    /// Keys like `cmd+s` or `return`.
    Key(String),
    /// Lines to scroll at a spot; positive is down.
    Scroll {
        at: Spot,
        lines: i32,
    },
}

fn keys_ok(keys: &str) -> bool {
    !keys.is_empty()
        && keys.len() <= 40
        && keys
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-=[];',./\\`".contains(c))
}

/// Does `action`, then rests `rest` seconds so a recording can breathe.
pub fn act(action: &Action, rest: f64) -> Result<(), ExportError> {
    let rest = if rest.is_finite() {
        rest.clamp(0.0, MAX_REST)
    } else {
        0.0
    };
    let mut job = serde_json::json!({ "rest": rest });
    let spot = |job: &mut serde_json::Value, kind: &str, s: &Spot| -> Result<(), ExportError> {
        let (x, y, w, h) = s.resolve()?;
        job["kind"] = kind.into();
        job["x"] = x.into();
        job["y"] = y.into();
        job["w"] = w.into();
        job["h"] = h.into();
        Ok(())
    };
    match action {
        Action::Point(s) => spot(&mut job, "point", s)?,
        Action::Circle(s) => spot(&mut job, "circle", s)?,
        Action::Click { at, clicks, right } => {
            spot(&mut job, "click", at)?;
            job["clicks"] = (*clicks).clamp(1, 3).into();
            job["right"] = (*right).into();
        }
        Action::Drag { from, to } => {
            spot(&mut job, "drag", from)?;
            let (x2, y2, _, _) = to.resolve()?;
            job["x2"] = x2.into();
            job["y2"] = y2.into();
        }
        Action::Type(text) => {
            if text.is_empty() || text.chars().count() > MAX_TYPE_CHARS {
                return Err(failed("bad_text", "Type 1 to 2000 characters at a time."));
            }
            job["kind"] = "type".into();
            job["text"] = text.as_str().into();
        }
        Action::Key(keys) => {
            if !keys_ok(keys) {
                return Err(failed(
                    "bad_key",
                    "Use keys like cmd+s, return, tab, escape or up.",
                ));
            }
            job["kind"] = "key".into();
            job["keys"] = keys.as_str().into();
        }
        Action::Scroll { at, lines } => {
            spot(&mut job, "scroll", at)?;
            job["amount"] = (*lines).clamp(-50, 50).into();
        }
    }
    run(&["act".as_ref(), job.to_string().as_ref()])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(n: usize, role: &str, label: &str, value: &str, depth: usize) -> Element {
        Element {
            n,
            role: role.into(),
            label: label.into(),
            value: value.into(),
            x: 100.0,
            y: 40.0,
            w: 60.0,
            h: 20.0,
            depth,
            enabled: true,
            focused: false,
            image: None,
        }
    }

    #[test]
    fn the_map_reads_as_short_numbered_lines() {
        let mut pic = el(3, "image", "Album cover", "", 1);
        pic.image = Some(PathBuf::from("/c/3.png"));
        let mut field = el(2, "textfield", "Search", "cats", 1);
        field.focused = true;
        let map = ScreenMap {
            app: "Music".into(),
            window: "Library".into(),
            width: 1512.0,
            height: 982.0,
            elements: vec![el(1, "toolbar", "Top", "", 0), field, pic],
        };
        let md = markdown(&map);
        assert!(md.starts_with("# Music: Library\n"));
        assert!(md.contains("- [1] toolbar \"Top\" @130,50\n"));
        assert!(md.contains("  - [2] textfield \"Search\" = \"cats\" @130,50 (focused)\n"));
        assert!(md.contains("  - [3] image \"Album cover\" @130,50 (picture: /c/3.png)\n"));
    }

    #[test]
    fn spots_are_numbers_or_points() {
        assert_eq!(Spot::parse("12"), Some(Spot::Element(12)));
        assert_eq!(Spot::parse("640, 400"), Some(Spot::Point(640.0, 400.0)));
        assert_eq!(Spot::parse("x"), None);
        assert_eq!(Spot::parse("NaN,1"), None);
    }

    #[test]
    fn only_plain_keys_and_names_reach_the_helper() {
        assert!(keys_ok("cmd+shift+s"));
        assert!(!keys_ok("cmd+s; rm -rf"));
        assert!(app_ok("Google Chrome"));
        assert!(!app_ok("../../etc"));
    }
}
