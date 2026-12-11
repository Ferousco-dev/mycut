//! Every action `MyCut` can take, in one list (RULE.md DEV-7).
//!
//! The app, the `mycut` command and AI tools all find and run actions
//! through this registry. Each tool has an id, a title, the words people
//! use for it, and its parameters. Arguments come in as JSON and are
//! checked here before anything reaches the project.

mod args;
mod editing;
mod follow;
mod keys;
mod look;
mod project;
mod sound;
mod text;
mod timing;

use mycut_project::{Author, Command, EditError, Editor};
use serde::Serialize;
use serde_json::{Value, json};

pub use args::Args;

/// What a tool does to the project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    /// Changes the project. Undoable.
    Edit,
    /// Reads only.
    View,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Param {
    pub name: &'static str,
    /// `id`, `ids`, `time`, `number`, `text`, `bool` or a list of choices.
    pub kind: &'static str,
    pub required: bool,
    pub help: &'static str,
}

const fn p(name: &'static str, kind: &'static str, help: &'static str) -> Param {
    Param {
        name,
        kind,
        required: true,
        help,
    }
}

const fn opt(name: &'static str, kind: &'static str, help: &'static str) -> Param {
    Param {
        name,
        kind,
        required: false,
        help,
    }
}

type Handler = fn(&mut Editor, &Args, Author) -> Result<Value, ToolError>;

#[derive(Clone, Copy, Serialize)]
pub struct Tool {
    pub id: &'static str,
    pub title: &'static str,
    pub kind: ToolKind,
    /// Words people use for this, for search and the small local model.
    pub words: &'static [&'static str],
    pub params: &'static [Param],
    #[serde(skip)]
    run: Handler,
}

impl std::fmt::Debug for Tool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tool")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Why a tool didn't run. `code()` is for programs, `Display` for people.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum ToolError {
    #[error("There's no tool called \"{0}\". Run `mycut tools` to see them all.")]
    UnknownTool(String),
    #[error("Add `{0}`: this tool needs it.")]
    MissingArg(&'static str),
    #[error("`{name}` should be {expected}.")]
    BadArg {
        name: &'static str,
        expected: &'static str,
    },
    #[error("{0}")]
    Edit(#[from] EditError),
}

impl ToolError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownTool(_) => "unknown_tool",
            Self::MissingArg(_) => "missing_arg",
            Self::BadArg { .. } => "bad_arg",
            Self::Edit(e) => e.code(),
        }
    }
}

/// All tools, in the order they're listed.
pub fn all() -> &'static [Tool] {
    &TOOLS
}

pub fn find(id: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.id == id)
}

/// Tools that match what someone typed, best first. Matches whole words in
/// the title and word list, then prefixes.
pub fn search(query: &str) -> Vec<&'static Tool> {
    let terms: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_lowercase)
        .collect();
    if terms.is_empty() {
        return TOOLS.iter().collect();
    }
    let mut scored: Vec<(usize, &Tool)> = TOOLS
        .iter()
        .filter_map(|tool| {
            let hay: Vec<String> = tool
                .title
                .split(' ')
                .chain(tool.words.iter().flat_map(|w| w.split(' ')))
                .map(str::to_lowercase)
                .collect();
            // People lead with the action ("mute the music"), so earlier
            // words count for more.
            let score: usize = terms
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let weight = terms.len() - i;
                    if hay.iter().any(|h| h == t) {
                        3 * weight
                    } else if hay.iter().any(|h| h.starts_with(t.as_str())) {
                        weight
                    } else {
                        0
                    }
                })
                .sum();
            (score > 0).then_some((score, tool))
        })
        .collect();
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scored.into_iter().map(|(_, t)| t).collect()
}

/// Runs a tool by id with JSON arguments.
pub fn run(
    editor: &mut Editor,
    id: &str,
    args: &Value,
    author: Author,
) -> Result<Value, ToolError> {
    let tool = find(id).ok_or_else(|| ToolError::UnknownTool(id.to_owned()))?;
    let args = Args::new(args, editor.project().settings.frame_rate)?;
    (tool.run)(editor, &args, author)
}

fn edit(editor: &mut Editor, command: Command, author: Author) -> Result<Value, ToolError> {
    let label = command.label();
    let created = editor.run(command, author)?;
    Ok(json!({ "done": label, "created": created }))
}

/// Every tool, in the order they're listed. Each topic module holds a run
/// of them; the order here is the order people see.
static TOOLS: [Tool; COUNT] = concat(&[
    project::INFO,
    editing::CLIPS,
    keys::KEYS,
    timing::TIMING,
    follow::FOLLOW,
    sound::SOUND,
    look::LOOK,
    text::TEXT,
    project::SETTINGS,
    text::CAPTIONS,
    project::HISTORY,
]);

const COUNT: usize = project::INFO.len()
    + editing::CLIPS.len()
    + keys::KEYS.len()
    + timing::TIMING.len()
    + follow::FOLLOW.len()
    + sound::SOUND.len()
    + look::LOOK.len()
    + text::TEXT.len()
    + project::SETTINGS.len()
    + text::CAPTIONS.len()
    + project::HISTORY.len();

/// Joins the topic lists into one array at compile time.
const fn concat<const N: usize>(parts: &[&[Tool]]) -> [Tool; N] {
    let mut out = [parts[0][0]; N];
    let mut n = 0;
    let mut i = 0;
    while i < parts.len() {
        let mut j = 0;
        while j < parts[i].len() {
            out[n] = parts[i][j];
            n += 1;
            j += 1;
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests;
