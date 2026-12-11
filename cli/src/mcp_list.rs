//! The tools `mycut mcp` offers, with their input schemas.

use serde_json::{Map, Value, json};

/// MCP names allow letters, digits, `_` and `-`.
pub(crate) fn mcp_name(id: &str) -> String {
    id.replace('.', "_")
}

fn prop(kind: &str, help: &str) -> Value {
    let ty = match kind {
        "id" => Some("integer"),
        "number" => Some("number"),
        "bool" => Some("boolean"),
        "text" => Some("string"),
        _ => None, // times, lists and ranges accept more than one shape
    };
    let text = format!("{kind}: {help}");
    match ty {
        Some(t) => json!({ "type": t, "description": text }),
        None => json!({ "description": text }),
    }
}

fn schema(props: &[(&str, Value, bool)]) -> Value {
    let mut p = Map::new();
    let mut required = Vec::new();
    for (name, v, needed) in props {
        p.insert((*name).to_owned(), v.clone());
        if *needed {
            required.push(*name);
        }
    }
    json!({ "type": "object", "properties": p, "required": required })
}

fn file_prop() -> (&'static str, Value, bool) {
    (
        "file",
        json!({ "type": "string", "description": "path of the .mycut project" }),
        true,
    )
}

/// The commands that aren't registry tools: name, what it does, parameters.
fn recording() -> Vec<(&'static str, &'static str, Value)> {
    let s = |d: &str| json!({ "type": "string", "description": d });
    let b = |d: &str| json!({ "type": "boolean", "description": d });
    let i = |d: &str| json!({ "type": "integer", "description": d });
    vec![
        (
            "project_new",
            "Make a new project file.",
            schema(&[file_prop(), ("size", s("canvas like 1920x1080"), false)]),
        ),
        (
            "record_windows",
            "List the displays and windows that can be recorded.",
            schema(&[]),
        ),
        (
            "record_start",
            "Start recording the screen (or one window) in the background. Drive the Mac, then call record_stop.",
            schema(&[
                file_prop(),
                ("window", i("window id from record_windows"), false),
                ("display", i("display id"), false),
            ]),
        ),
        (
            "record_stop",
            "Stop recording; the piece goes at the end of the main track.",
            schema(&[]),
        ),
        (
            "voice",
            "Speak a line in the owner's voice (or a built-in one) onto a voice track.",
            schema(&[
                file_prop(),
                ("text", s("the line"), true),
                (
                    "voice",
                    s("built-in voice like alba, or a recording's full path"),
                    false,
                ),
                (
                    "at",
                    s("time like 3s; after the last line if left out"),
                    false,
                ),
            ]),
        ),
        (
            "narrate",
            "Narrate recorded pieces: one passage per piece, in order. Each passage is spoken in one go, and each piece is sped up or trimmed to fit it. Use this, not voice, for demos.",
            schema(&[
                file_prop(),
                (
                    "lines",
                    json!({ "type": "array", "items": { "type": "string" }, "description": "one passage per piece, in order" }),
                    true,
                ),
            ]),
        ),
        (
            "captions",
            "Caption the speech on the timeline.",
            schema(&[
                file_prop(),
                (
                    "whisper",
                    b("use Whisper instead of Apple's recogniser"),
                    false,
                ),
            ]),
        ),
        (
            "words",
            "List spoken words with numbers, or cut words (cut: \"3-5,9\") or fluffed takes (retakes). Cuts take time from every track.",
            schema(&[
                file_prop(),
                ("cut", s("word numbers like 3-5,9"), false),
                ("retakes", b("cut fluffed takes"), false),
                ("dry", b("only show the cuts"), false),
            ]),
        ),
    ]
}

/// The commands that polish, see the screen and export.
fn finishing() -> Vec<(&'static str, &'static str, Value)> {
    let s = |d: &str| json!({ "type": "string", "description": d });
    let b = |d: &str| json!({ "type": "boolean", "description": d });
    let i = |d: &str| json!({ "type": "integer", "description": d });
    vec![
        (
            "demo",
            "Finishing pass you choose: transitions between pieces, a title, captions, music under the voice, and zooms only on the pieces you name. Use dry first to see the plan.",
            schema(&[
                file_prop(),
                ("title", s("title shown at the start"), false),
                ("words", s("karaoke, pop or none"), false),
                (
                    "zoom",
                    json!({ "type": "array", "items": { "type": "integer" }, "description": "clip ids to zoom onto the cursor; only where something small needs a closer look" }),
                    false,
                ),
                (
                    "join",
                    s(
                        "how pieces meet: dissolve, dip_black, slide_left, push_left, wipe_left, zoom (and _right ones), or none",
                    ),
                    false,
                ),
                ("dry", b("only list the steps"), false),
            ]),
        ),
        (
            "screen",
            "Read the app in front (or the one named) as a short numbered text map. No pictures: images on screen are cut out to files you can open only if you need to see one.",
            schema(&[("app", s("app name, like Safari"), false)]),
        ),
        (
            "screen_act",
            "Act on the screen like a person on a recording: point (glide and rest), circle (point something out), click, drag (from at to to), type (human pace), key (cmd+s), scroll. 'at' is a number from the last screen map or a point like 640,400.",
            schema(&[
                (
                    "do",
                    s("point, circle, click, double_click, right_click, drag, type, key or scroll"),
                    true,
                ),
                ("to", s("where a drag ends: a number or x,y"), false),
                ("at", s("a number from the screen map, or x,y"), false),
                ("text", s("text to type, or keys like cmd+s"), false),
                ("lines", i("lines to scroll; negative goes up"), false),
                (
                    "rest",
                    json!({ "type": "number", "description": "seconds to rest after" }),
                    false,
                ),
            ]),
        ),
        (
            "export",
            "Export the video, loudness evened to -14 LUFS.",
            schema(&[
                file_prop(),
                ("out", s("where to save the .mp4"), false),
                (
                    "for",
                    json!({ "type": "array", "items": { "type": "string" }, "description": "also make versions for whatsapp, twitter, tiktok" }),
                    false,
                ),
            ]),
        ),
        (
            "srt",
            "Save the captions as an SRT file.",
            schema(&[file_prop()]),
        ),
    ]
}

pub(crate) fn list() -> Vec<Value> {
    let mut out: Vec<Value> = recording()
        .into_iter()
        .chain(finishing())
        .map(|(name, description, input)| json!({ "name": name, "description": description, "inputSchema": input }))
        .collect();
    for t in mycut_tools::all() {
        let mut props = vec![file_prop()];
        props.extend(
            t.params
                .iter()
                .map(|p| (p.name, prop(p.kind, p.help), p.required)),
        );
        let description = format!("{}. Also known as: {}.", t.title, t.words.join(", "));
        out.push(json!({ "name": mcp_name(t.id), "description": description, "inputSchema": schema(&props) }));
    }
    out
}
