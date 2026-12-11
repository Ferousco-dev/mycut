//! `mycut`: edit `MyCut` projects from the terminal.
//!
//! Every edit goes through the tool registry, so the terminal, the app and
//! AI tools share one list of actions. Add `--json` for output programs
//! can read.

use std::process::ExitCode;

use clap::Parser;
use mycut_project::{Author, FileError};
use mycut_tools::ToolError;
use serde_json::{Value, json};

mod cmd;
mod demo;
mod library;
mod mcp;
mod mcp_list;
mod media;
mod narrate;
mod project;
mod record;
mod screen;
mod srt;
mod voice;
mod words;

use cmd::{Cmd, Lib};
use library::library;
use media::{captions, duck, export, quiet, reverse, sounds};
use project::{new_project, parse_pairs, run_tool};

#[derive(Parser, Debug)]
#[command(
    name = "mycut",
    version,
    about = "Edit MyCut projects from the terminal"
)]
struct Cli {
    /// Print JSON instead of plain text.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Cmd,
}

enum Failure {
    File(FileError),
    Tool(ToolError),
    Usage(String),
    Export(mycut_media::ExportError),
    Library(mycut_library::LibraryError),
}

impl Failure {
    fn code(&self) -> &str {
        match self {
            Self::File(e) => e.code(),
            Self::Tool(e) => e.code(),
            Self::Usage(_) => "usage",
            Self::Export(e) => e.code(),
            Self::Library(e) => e.code(),
        }
    }

    fn message(&self) -> String {
        match self {
            Self::File(e) => e.to_string(),
            Self::Tool(e) => e.to_string(),
            Self::Usage(m) => m.clone(),
            Self::Export(e) => e.to_string(),
            Self::Library(e) => e.to_string(),
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match dispatch(cli.command) {
        Ok(Value::Null) => ExitCode::SUCCESS,
        Ok(out) => {
            print(&out, cli.json);
            ExitCode::SUCCESS
        }
        Err(f) => {
            if cli.json {
                println!(
                    "{}",
                    json!({ "error": { "code": f.code(), "message": f.message() } })
                );
            } else {
                eprintln!("{}", f.message());
            }
            ExitCode::FAILURE
        }
    }
}

fn dispatch(command: Cmd) -> Result<Value, Failure> {
    match command {
        Cmd::New { file, size, fps } => new_project(&file, &size, &fps),
        Cmd::Tools { query } => {
            let tools = mycut_tools::search(&query.join(" "));
            Ok(json!(tools))
        }
        Cmd::Run {
            file,
            tool,
            args,
            args_json,
            agent,
        } => {
            let args = match args_json {
                Some(text) => serde_json::from_str(&text)
                    .map_err(|_| Failure::Usage("--args-json isn't valid JSON.".into()))?,
                None => parse_pairs(&args)?,
            };
            let author = agent.map_or(Author::Cli, Author::Agent);
            run_tool(&file, &tool, &args, author)
        }
        Cmd::Show { file } => run_tool(&file, "timeline.show", &Value::Null, Author::Cli),
        Cmd::Export {
            file,
            out,
            hevc,
            loudness,
            as_mixed,
            places,
        } => {
            let made = export(&file, out, hevc, (!as_mixed).then_some(loudness))?;
            media::publish(made, &places)
        }
        Cmd::Library(lib) => library(lib),
        Cmd::Sounds { words } => sounds(&words),
        Cmd::Record(rec) => record::record(rec),
        Cmd::Srt { file, out } => srt::srt(&file, out),
        Cmd::Mcp => mcp::serve(),
        Cmd::Screen { app, act } => screen::screen(app.as_deref(), act),
        Cmd::Narrate {
            file,
            lines,
            voice,
            agent,
        } => narrate::narrate(
            &file,
            &lines,
            voice.as_deref(),
            &agent.map_or(Author::Cli, Author::Agent),
        ),
        other => dispatch_speech(other),
    }
}

/// The commands that speak, listen to or polish the sound and words.
fn dispatch_speech(command: Cmd) -> Result<Value, Failure> {
    match command {
        Cmd::Demo {
            file,
            title,
            whisper,
            words,
            dry,
            agent,
            zoom,
            join,
        } => demo::demo(
            &file,
            &demo::DemoJob {
                title: title.as_deref(),
                whisper,
                words: &words,
                dry,
                zoom: &zoom,
                join: &join,
            },
            &Author::Agent(agent),
        ),
        Cmd::Words {
            file,
            whisper,
            cut,
            retakes,
            dry,
            agent,
        } => words::words(
            &file,
            &words::WordsJob {
                whisper,
                cut: cut.as_deref(),
                retakes,
                dry,
            },
            agent.map_or(Author::Cli, Author::Agent),
        ),
        Cmd::Voice {
            file,
            text,
            voice,
            at,
            agent,
        } => voice::voice(
            &file,
            &text,
            voice.as_deref(),
            at.as_deref(),
            agent.map_or(Author::Cli, Author::Agent),
        ),
        Cmd::Captions {
            file,
            whisper,
            agent,
        } => captions(&file, whisper, agent.map_or(Author::Cli, Author::Agent)),
        Cmd::Duck {
            file,
            amount,
            voice,
            agent,
        } => duck(
            &file,
            amount,
            voice,
            agent.map_or(Author::Cli, Author::Agent),
        ),
        Cmd::Reverse { file, clip, agent } => {
            reverse(&file, clip, agent.map_or(Author::Cli, Author::Agent))
        }
        Cmd::Quiet {
            file,
            floor,
            min,
            pad,
            dry,
            agent,
        } => {
            let q = mycut_media::Quiet {
                floor_db: floor,
                min_secs: min,
                pad_secs: pad,
            };
            quiet(&file, q, dry, agent.map_or(Author::Cli, Author::Agent))
        }
        other => Err(Failure::Usage(format!("{other:?} isn't handled here."))),
    }
}

fn print(out: &Value, as_json: bool) {
    if as_json {
        println!("{out}");
        return;
    }
    if let Some(tools) = out
        .as_array()
        .filter(|a| a.iter().all(|t| t.get("id").is_some()))
    {
        for t in tools {
            let words = t["words"].as_array().map(|w| {
                w.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            });
            println!(
                "{:<18} {:<32} {}",
                t["id"].as_str().unwrap_or_default(),
                t["title"].as_str().unwrap_or_default(),
                words.unwrap_or_default()
            );
        }
        return;
    }
    // Text made to be read as it is, like the screen map.
    if let Some(text) = out.as_str() {
        println!("{text}");
        return;
    }
    match serde_json::to_string_pretty(out) {
        Ok(text) => println!("{text}"),
        Err(_) => println!("{out}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mycut_project::file;

    #[test]
    fn pairs_read_numbers_as_numbers_and_the_rest_as_text() {
        let args = [
            "clip=4",
            "at=12s",
            "ripple=true",
            "clips=[1,2]",
            "text=Hello there",
            "name=\"7\"",
        ]
        .map(String::from);
        let Ok(v) = parse_pairs(&args) else {
            unreachable!("pairs should parse")
        };
        assert_eq!(v["clip"], 4);
        assert_eq!(v["at"], "12s");
        assert_eq!(v["ripple"], true);
        assert_eq!(v["clips"], json!([1, 2]));
        assert_eq!(v["text"], "Hello there");
        assert_eq!(v["name"], "\"7\"");
        assert!(parse_pairs(&["oops".to_owned()]).is_err());
    }

    #[test]
    fn a_project_made_on_disk_can_be_edited_and_undone_across_runs() {
        let dir = std::env::temp_dir().join(format!("mycut-cli-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("t.mycut");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(file::history_path(&path));

        assert!(new_project(&path, "1920x1080", "30").is_ok());
        assert!(
            new_project(&path, "1920x1080", "30").is_err(),
            "won't overwrite"
        );
        let import = json!({"path": "a.mp4", "kind": "video", "length": 60});
        assert!(run_tool(&path, "media.import", &import, Author::Cli).is_ok());
        let added = run_tool(
            &path,
            "clip.add",
            &json!({"media": 2, "at": 0}),
            Author::Agent("Claude Code".into()),
        );
        assert!(added.is_ok());

        let undone = run_tool(
            &path,
            "edit.undo_agent",
            &json!({"name": "Claude Code"}),
            Author::Cli,
        );
        assert_eq!(undone.ok().map(|v| v["undone"].clone()), Some(json!(1)));
        let reopened = file::open(&path)
            .ok()
            .map(|p| (p.media.len(), p.timeline.main.clips.len()));
        assert_eq!(reopened, Some((1, 0)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
