//! `mycut`: edit `MyCut` projects from the terminal.
//!
//! Every edit goes through the tool registry, so the terminal, the app and
//! AI tools share one list of actions. Add `--json` for output programs
//! can read.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use mycut_project::{Author, Editor, FileError, Project, Settings, file};
use mycut_time::FrameRate;
use mycut_tools::ToolError;
use serde_json::{Map, Value, json};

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
        Cmd::Export { file, out, hevc } => export(&file, out, hevc),
        Cmd::Library(lib) => library(lib),
        Cmd::Captions { file, agent } => captions(&file, agent.map_or(Author::Cli, Author::Agent)),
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

fn shelf(name: &str) -> Result<mycut_library::Shelf, Failure> {
    match name {
        "music" => Ok(mycut_library::Shelf::Music),
        "effects" | "sound" | "sfx" => Ok(mycut_library::Shelf::Effects),
        "stickers" => Ok(mycut_library::Shelf::Stickers),
        _ => Err(Failure::Usage(
            "The shelf is music, effects or stickers.".into(),
        )),
    }
}

fn library(cmd: Lib) -> Result<Value, Failure> {
    match cmd {
        Lib::Search {
            shelf: name,
            query,
            page,
        } => {
            let found = mycut_library::search(shelf(&name)?, &query.join(" "), page)
                .map_err(Failure::Library)?;
            Ok(json!(found))
        }
        Lib::Add {
            file: path,
            shelf: name,
            query,
            pick,
            page,
            agent,
        } => {
            let found = mycut_library::search(shelf(&name)?, &query.join(" "), page)
                .map_err(Failure::Library)?;
            let item = pick
                .checked_sub(1)
                .and_then(|i| found.get(i))
                .ok_or_else(|| {
                    Failure::Usage(format!(
                        "There are {} results; pick one of them.",
                        found.len()
                    ))
                })?;
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .ok_or_else(|| Failure::Usage("HOME is not set.".into()))?;
            let cancel = std::sync::atomic::AtomicBool::new(false);
            eprintln!("downloading {}", item.title);
            let saved = mycut_library::download(item, &home.join("Movies/MyCut/Library"), &cancel)
                .map_err(Failure::Library)?;
            let credit = item.credit();
            let mut args = json!({
                "path": saved.display().to_string(),
                "kind": if item.ext == "png" { "image" } else { "audio" },
                "credit_line": credit.line, "credit_license": credit.license,
                "credit_title": credit.title, "credit_creator": credit.creator, "credit_url": credit.url,
            });
            if let Some(s) = item.seconds {
                args["length"] = json!(format!("{s}s"));
            }
            run_tool(
                &path,
                "media.import",
                &args,
                agent.map_or(Author::Cli, Author::Agent),
            )
        }
        Lib::Looks => Ok(json!(
            mycut_project::FilmLook::ALL
                .iter()
                .map(|l| l.name())
                .collect::<Vec<_>>()
        )),
        Lib::Look { name } => {
            let look = mycut_project::FilmLook::from_name(&name).ok_or_else(|| {
                Failure::Usage("Run `mycut library looks` to see the names.".into())
            })?;
            let path = mycut_library::ensure_film(look).map_err(Failure::Library)?;
            Ok(json!({ "ready": path.display().to_string() }))
        }
    }
}

fn captions(path: &Path, author: Author) -> Result<Value, Failure> {
    let project = file::open(path).map_err(Failure::File)?;
    let cancel = std::sync::atomic::AtomicBool::new(false);
    eprintln!("listening to the sound on this Mac");
    let words = mycut_media::transcribe(&project, &cancel, |_| {}).map_err(Failure::Export)?;
    let s = &project.settings;
    let lines = mycut_media::lines(&words, if s.width < s.height { 28 } else { 42 });
    if lines.is_empty() {
        return Err(Failure::Usage(
            "No speech was heard on the timeline.".into(),
        ));
    }
    run_tool(path, "captions.add", &json!({ "lines": lines }), author)
}

fn quiet(path: &Path, q: mycut_media::Quiet, dry: bool, author: Author) -> Result<Value, Failure> {
    if !q.is_valid() {
        return Err(Failure::Usage(
            "Use --floor from -80 to -10, --min from 0.2 to 10 and --pad from 0 to 1.".into(),
        ));
    }
    let project = file::open(path).map_err(Failure::File)?;
    let cancel = std::sync::atomic::AtomicBool::new(false);
    eprintln!("listening for pauses on this Mac");
    let spans = mycut_media::quiet_parts(&project, q, &cancel, |_| {}).map_err(Failure::Export)?;
    let total: f64 = spans
        .iter()
        .map(|(a, b)| (*b - *a).as_secs_f64())
        .sum::<f64>()
        + 0.0;
    let list: Vec<[f64; 2]> = spans
        .iter()
        .map(|(a, b)| [round2(a.as_secs_f64()), round2(b.as_secs_f64())])
        .collect();
    if spans.is_empty() || dry {
        return Ok(json!({ "pauses": list, "seconds": round2(total) }));
    }
    let mut out = run_tool(path, "time.remove", &json!({ "ranges": list }), author)?;
    out["pauses"] = json!(list.len());
    out["seconds"] = json!(round2(total));
    Ok(out)
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

fn export(path: &Path, out: Option<PathBuf>, hevc: bool) -> Result<Value, Failure> {
    let project = file::open(path).map_err(Failure::File)?;
    let out = if let Some(p) = out {
        p
    } else {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| Failure::Usage("Give a place to save it with --out.".into()))?;
        let dir = home.join("Movies/MyCut");
        std::fs::create_dir_all(&dir)
            .map_err(|e| Failure::Export(mycut_media::ExportError::Io(e)))?;
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Export");
        mycut_media::free_path(&dir.join(format!("{name}.mp4")))
    };
    let codec = if hevc {
        mycut_media::Codec::Hevc
    } else {
        mycut_media::Codec::H264
    };
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let mut shown = -1;
    mycut_media::export(&project, &out, codec, &cancel, |p| {
        // Whole tens only, so a long export doesn't flood the terminal.
        #[allow(clippy::cast_possible_truncation)]
        let tens = (p * 10.0) as i32;
        if tens != shown {
            shown = tens;
            eprintln!("exporting {}%", tens * 10);
        }
    })
    .map_err(Failure::Export)?;
    Ok(json!({ "exported": out.display().to_string() }))
}

fn new_project(path: &Path, size: &str, fps: &str) -> Result<Value, Failure> {
    if path.exists() {
        return Err(Failure::Usage(format!(
            "{} already exists. Pick another name.",
            path.display()
        )));
    }
    let (w, h) = size
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .ok_or_else(|| Failure::Usage("Size should look like 1920x1080.".into()))?;
    let frame_rate = match fps {
        "24" => FrameRate::FPS_24,
        "25" => FrameRate::FPS_25,
        "30" => FrameRate::FPS_30,
        "60" => FrameRate::FPS_60,
        "29.97" => FrameRate::NTSC_30,
        _ => {
            return Err(Failure::Usage(
                "Frame rate should be 24, 25, 30, 60 or 29.97.".into(),
            ));
        }
    };
    let project = Project::new(Settings {
        width: w,
        height: h,
        frame_rate,
        ..Settings::default()
    });
    file::validate(&project)
        .map_err(|why| Failure::Usage(format!("That project won't work: {why}.")))?;
    file::save(&project, path).map_err(Failure::File)?;
    Ok(json!({ "created": path.display().to_string() }))
}

fn run_tool(path: &Path, tool: &str, args: &Value, author: Author) -> Result<Value, Failure> {
    let project = file::open(path).map_err(Failure::File)?;
    let mut editor = Editor::with_history(project, file::open_history(path));
    let before = editor.project().clone();
    let out = mycut_tools::run(&mut editor, tool, args, author).map_err(Failure::Tool)?;
    if *editor.project() != before || tool.starts_with("edit.") {
        let (project, history) = editor.into_parts();
        file::save(&project, path).map_err(Failure::File)?;
        file::save_history(&history, path).map_err(Failure::File)?;
    }
    Ok(out)
}

fn parse_pairs(pairs: &[String]) -> Result<Value, Failure> {
    let mut map = Map::new();
    for pair in pairs {
        let (name, raw) = pair
            .split_once('=')
            .ok_or_else(|| Failure::Usage(format!("`{pair}` should look like name=value.")))?;
        let value = serde_json::from_str::<Value>(raw)
            .ok()
            .filter(|v| !v.is_string())
            .unwrap_or_else(|| Value::String(raw.to_owned()));
        map.insert(name.to_owned(), value);
    }
    Ok(Value::Object(map))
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
