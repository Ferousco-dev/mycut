//! The timeline and the commands that change it.
//!
//! Every change goes through [`Editor::run`], so every change can be undone,
//! and each one records who made it: you, the CLI, or an AI tool.

mod command;
pub mod file;
mod keys;
mod model;

pub use command::{CaptionLine, Command, Created, EditError, TextChange};
pub use file::FileError;
pub use keys::{Ease, Key, Keys, MAX_KEYS, Prop, value_at};
pub use model::{
    Background, Clip, ClipContent, Credit, FilmLook, Filter, Id, Look, MAX_WORDS, MediaAsset,
    MediaKind, Project, Rgba, Settings, TextStyle, Timeline, Track, TrackKind, Transform,
    WordStyle,
};
pub use model::{MAX_MARKERS, MAX_NOTE_CHARS, MAX_TRANSITION, Marker, Transition, TransitionKind};

use serde::{Deserialize, Serialize};

/// Who made a change. AI tools give their own name, like "Claude Code".
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Author {
    User,
    Cli,
    Agent(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub label: String,
    pub author: Author,
}

#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    change: Change,
    before: Project,
}

/// Undo steps kept. Older ones drop off.
pub const MAX_UNDO: usize = 200;

/// The undo and redo stacks, saved next to a project so the CLI can undo
/// across separate runs.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<(Entry, Project)>,
}

/// Holds a project and its undo history.
#[derive(Debug)]
pub struct Editor {
    project: Project,
    undo: Vec<Entry>,
    redo: Vec<(Entry, Project)>,
}

impl Editor {
    pub fn new(project: Project) -> Self {
        Self {
            project,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// Rebuilds an editor from a saved project and history. A history
    /// with a project that fails the file checks is dropped, not trusted.
    pub fn with_history(project: Project, history: History) -> Self {
        let sound = history
            .undo
            .iter()
            .map(|e| &e.before)
            .chain(
                history
                    .redo
                    .iter()
                    .flat_map(|(e, after)| [&e.before, after]),
            )
            .all(|p| file::validate(p).is_ok());
        let (undo, redo) = if sound {
            (history.undo, history.redo)
        } else {
            (Vec::new(), Vec::new())
        };
        Self {
            project,
            undo,
            redo,
        }
    }

    pub fn into_parts(self) -> (Project, History) {
        (
            self.project,
            History {
                undo: self.undo,
                redo: self.redo,
            },
        )
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Applies a command fully or not at all.
    pub fn run(&mut self, command: Command, author: Author) -> Result<Created, EditError> {
        let label = command.label();
        let mut next = self.project.clone();
        let created = command::apply(&mut next, command)?;
        let before = std::mem::replace(&mut self.project, next);
        self.undo.push(Entry {
            change: Change {
                label: label.to_owned(),
                author,
            },
            before,
        });
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
        Ok(created)
    }

    pub fn undo(&mut self) -> Result<Change, EditError> {
        let entry = self.undo.pop().ok_or(EditError::NothingToUndo)?;
        let after = std::mem::replace(&mut self.project, entry.before.clone());
        let change = entry.change.clone();
        self.redo.push((entry, after));
        Ok(change)
    }

    pub fn redo(&mut self) -> Result<Change, EditError> {
        let (entry, after) = self.redo.pop().ok_or(EditError::NothingToRedo)?;
        self.project = after;
        let change = entry.change.clone();
        self.undo.push(entry);
        Ok(change)
    }

    /// Undoes the latest run of changes by one author, like "undo
    /// everything Claude just did". Returns how many were undone.
    pub fn undo_author(&mut self, author: &Author) -> usize {
        let mut count = 0;
        while self.undo.last().is_some_and(|e| &e.change.author == author) {
            if self.undo().is_err() {
                break;
            }
            count += 1;
        }
        count
    }

    /// Newest first.
    pub fn history(&self) -> impl Iterator<Item = &Change> {
        self.undo.iter().rev().map(|e| &e.change)
    }
}

#[cfg(test)]
mod tests;
