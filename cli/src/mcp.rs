//! `mycut mcp`: the same tools over MCP (JSON-RPC, one message per line on
//! stdin and stdout), so Claude can call them as tools (DEV-1: one schema).
//! Every editing tool from the registry, plus the commands that record,
//! speak, listen and export. Edits are made as the AI author `claude`, so
//! one undo takes back a run of its changes.

use std::io::{BufRead, Write};
use std::path::PathBuf;

use mycut_project::Author;
use serde_json::{Value, json};

use crate::cmd::Cmd;
use crate::mcp_list::{list, mcp_name};
use crate::project::run_tool;
use crate::record::Rec;
use crate::screen::ScreenAct;
use crate::{Failure, dispatch};

/// Longest message read.
const MAX_LINE: usize = 10 * 1024 * 1024;
/// The AI author MCP edits are made under.
const AUTHOR: &str = "claude";
const PROTOCOL: &str = "2025-06-18";

pub(crate) fn serve() -> Result<Value, Failure> {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    let mut line = String::new();
    let mut input = stdin.lock();
    loop {
        line.clear();
        match input.read_line(&mut line) {
            Ok(0) | Err(_) => return Ok(Value::Null),
            Ok(_) => {}
        }
        if line.len() > MAX_LINE || line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            send(
                &mut out,
                &json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "Not JSON." } }),
            );
            continue;
        };
        // Notifications have no id and get no answer.
        let Some(id) = msg.get("id").cloned() else {
            continue;
        };
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let reply = match msg["method"].as_str().unwrap_or("") {
            "initialize" => Ok(json!({
                "protocolVersion": params["protocolVersion"].as_str().unwrap_or(PROTOCOL),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "mycut", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "MyCut edits .mycut video projects on this Mac. Every tool takes the project file path. Read the mycut-demo skill to make a demo video.",
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": list() })),
            "tools/call" => Ok(call(&params)),
            _ => Err(json!({ "code": -32601, "message": "No such method." })),
        };
        let body = match reply {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
        };
        send(&mut out, &body);
    }
}

fn send(out: &mut impl Write, v: &Value) {
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

fn text_arg(args: &Value, key: &str) -> Option<String> {
    args.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn bool_arg(args: &Value, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn id_arg(args: &Value, key: &str) -> Option<u32> {
    args.get(key)
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
}

fn run_named(name: &str, args: &Value) -> Result<Value, Failure> {
    let file = || {
        text_arg(args, "file")
            .map(PathBuf::from)
            .ok_or_else(|| Failure::Usage("Add `file`: the path of the .mycut project.".into()))
    };
    let agent = || Some(AUTHOR.to_owned());
    if let Some(cmd) = finishing_cmd(name, args)? {
        return dispatch(cmd);
    }
    let cmd = match name {
        "project_new" => Cmd::New {
            file: file()?,
            size: text_arg(args, "size").unwrap_or_else(|| "1920x1080".into()),
            fps: "30".into(),
        },
        "record_windows" => Cmd::Record(Rec::Windows),
        "record_start" => Cmd::Record(Rec::Start {
            file: file()?,
            window: id_arg(args, "window"),
            display: id_arg(args, "display"),
        }),
        "record_stop" => Cmd::Record(Rec::Stop { agent: agent() }),
        "voice" => Cmd::Voice {
            file: file()?,
            text: text_arg(args, "text")
                .ok_or_else(|| Failure::Usage("Add `text`: the line to speak.".into()))?,
            voice: text_arg(args, "voice"),
            at: text_arg(args, "at"),
            agent: agent(),
        },
        "narrate" => Cmd::Narrate {
            file: file()?,
            lines: args
                .get("lines")
                .and_then(Value::as_array)
                .map(|ls| {
                    ls.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            voice: text_arg(args, "voice"),
            agent: agent(),
        },
        "captions" => Cmd::Captions {
            file: file()?,
            whisper: bool_arg(args, "whisper"),
            agent: agent(),
        },
        "words" => Cmd::Words {
            file: file()?,
            whisper: bool_arg(args, "whisper"),
            cut: text_arg(args, "cut"),
            retakes: bool_arg(args, "retakes"),
            dry: bool_arg(args, "dry"),
            agent: agent(),
        },
        _ => {
            // A registry tool: clip_add is clip.add.
            let tool = mycut_tools::all()
                .iter()
                .find(|t| mcp_name(t.id) == name)
                .ok_or_else(|| Failure::Usage(format!("There's no tool called {name}.")))?;
            let mut rest = args.as_object().cloned().unwrap_or_default();
            rest.remove("file");
            return run_tool(
                &file()?,
                tool.id,
                &Value::Object(rest),
                Author::Agent(AUTHOR.into()),
            );
        }
    };
    dispatch(cmd)
}

/// The commands that polish, see the screen and export; `None` for others.
fn finishing_cmd(name: &str, args: &Value) -> Result<Option<Cmd>, Failure> {
    let file = || {
        text_arg(args, "file")
            .map(PathBuf::from)
            .ok_or_else(|| Failure::Usage("Add `file`: the path of the .mycut project.".into()))
    };
    Ok(Some(match name {
        "demo" => Cmd::Demo {
            file: file()?,
            title: text_arg(args, "title"),
            whisper: bool_arg(args, "whisper"),
            words: text_arg(args, "words").unwrap_or_else(|| "karaoke".into()),
            dry: bool_arg(args, "dry"),
            agent: "polish".into(),
            zoom: args
                .get("zoom")
                .and_then(Value::as_array)
                .map(|v| v.iter().filter_map(Value::as_u64).collect())
                .unwrap_or_default(),
            join: text_arg(args, "join").unwrap_or_else(|| "dissolve".into()),
        },
        "screen" => Cmd::Screen {
            app: text_arg(args, "app"),
            act: None,
        },
        "screen_act" => Cmd::Screen {
            app: None,
            act: Some(screen_act(args)?),
        },
        "export" => Cmd::Export {
            file: file()?,
            out: text_arg(args, "out").map(PathBuf::from),
            hevc: false,
            loudness: mycut_media::SOCIAL_LOUDNESS,
            as_mixed: false,
            places: args
                .get("for")
                .and_then(Value::as_array)
                .map(|v| {
                    v.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
        },
        "srt" => Cmd::Srt {
            file: file()?,
            out: None,
        },
        _ => return Ok(None),
    }))
}

fn screen_act(args: &Value) -> Result<ScreenAct, Failure> {
    let at = || {
        text_arg(args, "at")
            .ok_or_else(|| Failure::Usage("Add `at`: a number from the screen map, or x,y.".into()))
    };
    let words = || text_arg(args, "text").ok_or_else(|| Failure::Usage("Add `text`.".into()));
    let rest = args.get("rest").and_then(Value::as_f64).unwrap_or(0.5);
    Ok(match text_arg(args, "do").as_deref().unwrap_or("") {
        "point" => ScreenAct::Point { at: at()?, rest },
        "circle" => ScreenAct::Circle { at: at()?, rest },
        "click" => ScreenAct::Click {
            at: at()?,
            double: false,
            right: false,
            rest,
        },
        "double_click" => ScreenAct::Click {
            at: at()?,
            double: true,
            right: false,
            rest,
        },
        "right_click" => ScreenAct::Click {
            at: at()?,
            double: false,
            right: true,
            rest,
        },
        "drag" => ScreenAct::Drag {
            from: at()?,
            to: text_arg(args, "to")
                .ok_or_else(|| Failure::Usage("Add `to`: where the drag ends.".into()))?,
            rest,
        },
        "type" => ScreenAct::Type {
            text: words()?,
            rest,
        },
        "key" => ScreenAct::Key {
            keys: words()?,
            rest,
        },
        "scroll" => ScreenAct::Scroll {
            at: at()?,
            lines: args
                .get("lines")
                .and_then(Value::as_i64)
                .and_then(|v| i32::try_from(v).ok())
                .unwrap_or(5),
            rest,
        },
        _ => {
            return Err(Failure::Usage(
                "`do` is point, circle, click, double_click, right_click, drag, type, key or scroll."
                    .into(),
            ));
        }
    })
}

fn call(params: &Value) -> Value {
    let name = params["name"].as_str().unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or(Value::Null);
    match run_named(name, &args) {
        Ok(v) => {
            // Text like the screen map is sent as it is, not as quoted JSON.
            let text = v.as_str().map_or_else(|| v.to_string(), str::to_owned);
            json!({ "content": [{ "type": "text", "text": text }], "isError": false })
        }
        Err(f) => json!({
            "content": [{ "type": "text", "text": json!({ "error": { "code": f.code(), "message": f.message() } }).to_string() }],
            "isError": true,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_a_valid_unique_mcp_name() {
        let tools = list();
        let mut names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        assert!(names.iter().all(|n| {
            !n.is_empty()
                && n.len() <= 64
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        }));
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count, "no two tools share a name");
    }
}
