//! `mycut`: edit `MyCut` projects from the terminal.
//!
//! Every edit goes through the tool registry, so the terminal, the app and
//! AI tools share one list of actions. Add `--json` for output programs
//! can read.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use mycut_project::{Author, FileError};
use mycut_tools::ToolError;
use serde_json::{Value, json};

mod library;
mod media;
mod project;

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

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Make a new, empty project file.
    New {
        file: PathBuf,
        /// Canvas size, like 1920x1080 or 1080x1920.
        #[arg(long, default_value = "1920x1080")]
        size: String,
        /// Frames per second: 24, 25, 30, 60 or 29.97.
        #[arg(long, default_value = "30")]
        fps: String,
    },
    /// List the tools, or search them: `mycut tools cut`.
    Tools { query: Vec<String> },
    /// Run a tool on a project: `mycut run talk.mycut clip.split clip=4 at=12s`.
    Run {
        file: PathBuf,
        tool: String,
        /// Arguments as name=value. Values that look like JSON (numbers,
        /// true, [1,2]) are read as JSON; anything else is text.
        args: Vec<String>,
        /// All arguments as one JSON object instead.
        #[arg(long, conflicts_with = "args")]
        args_json: Option<String>,
        /// Run as an AI tool, so its changes can be undone together.
        #[arg(long = "as", value_name = "NAME")]
        agent: Option<String>,
    },
    /// Show the timeline.
    Show { file: PathBuf },
    /// Caption the project's speech with the Mac's own speech recognition.
    /// Nothing leaves the Mac. The captions land on a new overlay track.
    Captions {
        file: PathBuf,
        /// Run as an AI tool, so its changes can be undone together.
        #[arg(long = "as", value_name = "NAME")]
        agent: Option<String>,
    },
    /// Find pauses in the main track's sound and cut them out of every
    /// track in one step. With --dry, only lists them.
    Quiet {
        file: PathBuf,
        /// Quieter than this counts as a pause, in dB (-80 to -10).
        #[arg(long, default_value_t = -35.0, allow_negative_numbers = true)]
        floor: f32,
        /// Shortest pause to cut, in seconds.
        #[arg(long, default_value_t = 0.6)]
        min: f64,
        /// Sound kept each side of a cut, in seconds.
        #[arg(long, default_value_t = 0.12)]
        pad: f64,
        /// List the pauses without cutting.
        #[arg(long)]
        dry: bool,
        /// Run as an AI tool, so its changes can be undone together.
        #[arg(long = "as", value_name = "NAME")]
        agent: Option<String>,
    },
    /// Play a video clip backwards. Renders a silent reversed copy into
    /// `MyCut renders` beside the project, then points the clip at it.
    Reverse {
        file: PathBuf,
        clip: u64,
        /// Run as an AI tool, so its changes can be undone together.
        #[arg(long = "as", value_name = "NAME")]
        agent: Option<String>,
    },
    /// Lower music while someone talks. Listens to the main track and any
    /// detached sound for speech, then dips every other sound track.
    Duck {
        file: PathBuf,
        /// How much lower, in dB (-40 to -3).
        #[arg(long, default_value_t = -12.0, allow_negative_numbers = true)]
        amount: f32,
        /// Track ids that hold speech, such as a voiceover track. Without
        /// it, the main track and any detached sound count as speech.
        #[arg(long, value_delimiter = ',')]
        voice: Option<Vec<u64>>,
        /// Run as an AI tool, so its changes can be undone together.
        #[arg(long = "as", value_name = "NAME")]
        agent: Option<String>,
    },
    /// Your own sounds in ~/Music/MyCut Sounds: `mycut sounds whoosh`.
    /// Import one with `mycut run <file> media.import path=<path>
    /// kind=audio length=<seconds>s`. Missing a sound? Ask the owner to drop
    /// it in the folder.
    Sounds {
        /// Words the file name or folder must hold. Leave out to list all.
        words: Vec<String>,
    },
    /// Open-licence music, sound effects, stickers and film looks.
    #[command(subcommand)]
    Library(Lib),
    /// Export a project to an MP4 video with Apple's video engine.
    Export {
        file: PathBuf,
        /// Where to save it. Defaults to the project's name in ~/Movies/MyCut.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Smaller HEVC file instead of H.264, which plays everywhere.
        #[arg(long)]
        hevc: bool,
        /// Even the sound out to this loudness in LUFS (-14 suits social).
        #[arg(long, default_value_t = mycut_media::SOCIAL_LOUDNESS, allow_negative_numbers = true)]
        loudness: f64,
        /// Leave the sound as mixed instead of evening it out.
        #[arg(long)]
        as_mixed: bool,
    },
}

#[derive(Subcommand, Debug)]
enum Lib {
    /// Search a shelf: `mycut library search music calm piano`.
    Search {
        /// music, effects or stickers
        shelf: String,
        query: Vec<String>,
        #[arg(long, default_value_t = 1)]
        page: usize,
    },
    /// Download a search result and import it, with its credit:
    /// `mycut library add talk.mycut music calm piano --pick 2`.
    Add {
        file: PathBuf,
        shelf: String,
        query: Vec<String>,
        /// Which result, counting from 1.
        #[arg(long, default_value_t = 1)]
        pick: usize,
        #[arg(long, default_value_t = 1)]
        page: usize,
        #[arg(long = "as", value_name = "NAME")]
        agent: Option<String>,
    },
    /// List the film looks. Use one with `clip.look film=<name>`.
    Looks,
    /// Download a film look's colour table (about 1 MB) so exports can use it.
    Look { name: String },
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
        } => export(&file, out, hevc, (!as_mixed).then_some(loudness)),
        Cmd::Library(lib) => library(lib),
        Cmd::Sounds { words } => sounds(&words),
        Cmd::Captions { file, agent } => captions(&file, agent.map_or(Author::Cli, Author::Agent)),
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
