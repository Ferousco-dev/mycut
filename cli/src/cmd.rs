//! Every `mycut` command and its flags, as clap reads them.

use std::path::PathBuf;

use clap::Subcommand;

use crate::record;

#[derive(Subcommand, Debug)]
pub(crate) enum Cmd {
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
    /// Caption the project's speech with the Mac's own speech recognition,
    /// or with Whisper (--whisper). Nothing leaves the Mac. The captions
    /// land on a new overlay track.
    Captions {
        file: PathBuf,
        /// Listen with your whisper-cli install instead of Apple's.
        #[arg(long)]
        whisper: bool,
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
    /// Record the Mac in pieces while you work: `mycut record start talk.mycut`,
    /// do the work, then `mycut record stop`. Each piece lands at the end
    /// of the main track, with the cursor's path saved beside it.
    #[command(subcommand)]
    Record(record::Rec),
    /// Speak a line with Pocket TTS and put it on a voice track:
    /// `mycut voice talk.mycut "Here's the new search box." --at 3s`.
    /// Without --at it goes right after the last line.
    Voice {
        file: PathBuf,
        text: String,
        /// A built-in voice such as alba or marius, or the full path of a
        /// recording to clone. Without it: your own voice, from `my_voice.*`
        /// in the Pocket TTS folder (or `MYCUT_VOICE`), else alba.
        #[arg(long)]
        voice: Option<String>,
        #[arg(long)]
        at: Option<String>,
        /// Run as an AI tool, so its changes can be undone together.
        #[arg(long = "as", value_name = "NAME")]
        agent: Option<String>,
    },
    /// Edit by transcript. Lists every spoken word with a number; --cut
    /// removes words by number (3-5,9); --retakes removes fluffed takes
    /// that were said again straight after. --dry only shows the cuts.
    Words {
        file: PathBuf,
        #[arg(long)]
        whisper: bool,
        #[arg(long, conflicts_with = "retakes")]
        cut: Option<String>,
        #[arg(long)]
        retakes: bool,
        #[arg(long)]
        dry: bool,
        /// Run as an AI tool, so its changes can be undone together.
        #[arg(long = "as", value_name = "NAME")]
        agent: Option<String>,
    },
    /// The demo recipe's finishing pass, after the pieces are recorded and
    /// voiced: zooms onto the cursor, dissolves between pieces, a title,
    /// word-by-word captions and music under the voice. One undo takes it
    /// all back. --dry only lists the steps.
    Demo {
        file: PathBuf,
        #[arg(long)]
        title: Option<String>,
        /// Caption with Whisper instead of Apple's speech recognition.
        #[arg(long)]
        whisper: bool,
        /// How caption words appear: karaoke, pop or none.
        #[arg(long, default_value = "karaoke")]
        words: String,
        #[arg(long)]
        dry: bool,
        /// The AI name its changes are undone under.
        #[arg(long = "as", value_name = "NAME", default_value = "polish")]
        agent: String,
        /// Pieces to zoom onto the cursor, by clip id (like 3,7). None by
        /// default: zoom only where something small needs a closer look.
        #[arg(long, value_delimiter = ',')]
        zoom: Vec<u64>,
        /// How pieces meet: a transition like `dissolve`, `push_left` or `wipe_left`, or `none`.
        #[arg(long, default_value = "dissolve")]
        join: String,
    },
    /// Narrate recorded pieces: one passage per piece, in order. Each is
    /// spoken in one go so it flows, and each piece is sped up, slowed or
    /// trimmed to fit its passage. Run it before `mycut demo`.
    Narrate {
        file: PathBuf,
        /// One passage per piece, in order.
        #[arg(required = true)]
        lines: Vec<String>,
        /// A built-in voice, or a recording to clone; your own voice if left out.
        #[arg(long)]
        voice: Option<String>,
        /// Run as an AI tool, so its changes can be undone together.
        #[arg(long = "as", value_name = "NAME")]
        agent: Option<String>,
    },
    /// See the app in front as a short numbered map (no pictures), or act
    /// on it the way a person would: `mycut screen`, then
    /// `mycut screen click 12`, `circle 12`, `type "hello"`, `key cmd+s`.
    Screen {
        /// Read this app instead of the one in front.
        #[arg(long)]
        app: Option<String>,
        #[command(subcommand)]
        act: Option<crate::screen::ScreenAct>,
    },
    /// Serve every tool over MCP on stdin and stdout, for Claude:
    /// `claude mcp add mycut -- mycut mcp`.
    Mcp,
    /// Save the captions as an SRT file next to the project.
    Srt {
        file: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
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
        /// Also make versions for where it'll be posted: whatsapp, twitter,
        /// tiktok (comma separated). Each is sized so the app doesn't
        /// squeeze it again.
        #[arg(long = "for", value_delimiter = ',')]
        places: Vec<String>,
    },
}

#[derive(Subcommand, Debug)]
pub(crate) enum Lib {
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
