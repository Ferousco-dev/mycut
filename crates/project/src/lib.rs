//! The timeline and the commands that change it.
//!
//! Every change goes through [`Editor::run`], so every change can be undone,
//! and each one records who made it: you, the CLI, or an AI tool.

mod command;
mod model;

pub use command::{Command, Created, EditError};
pub use model::{
    Background, Clip, ClipContent, Id, MediaAsset, MediaKind, Project, Rgba, Settings, TextStyle,
    Timeline, Track, TrackKind, Transform,
};

/// Who made a change. AI tools give their own name, like "Claude Code".
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Author {
    User,
    Cli,
    Agent(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub label: &'static str,
    pub author: Author,
}

#[derive(Debug)]
struct Entry {
    change: Change,
    before: Project,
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
            change: Change { label, author },
            before,
        });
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
