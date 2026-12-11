mod clips;
mod keyframes;
mod markers;
mod place;
mod sound;
mod text;
mod timing;

use crate::keys::{Ease, Prop};
use crate::model::{
    ClipContent, Credit, Id, Look, MediaKind, Project, TextStyle, Track, TrackKind, Transform,
    Transition,
};
use clips::{delete, import_media, insert, set_clip, set_fades, set_settings, split, trim};
use keyframes::edit_keys;
use markers::edit_markers;
use mycut_time::{FrameRate, MediaTime};
use place::{clip_mut, place, remove_time, take_clip};
use sound::edit_sound;
use std::fmt;
pub use text::{CaptionLine, TextChange};
use text::{add_captions, set_text, style_captions};
use timing::edit_timing;

/// Longest text accepted in one clip.
pub(crate) const MAX_TEXT_CHARS: usize = 10_000;
/// Largest canvas side, in pixels.
pub(crate) const MAX_SIZE_PX: u32 = 8192;

/// The only way to change a project (RULE.md ARC-1). The app, the CLI and
/// AI tools all send these.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    ImportMedia {
        path: String,
        kind: MediaKind,
        duration: Option<MediaTime>,
        credit: Option<Credit>,
    },
    AddTrack {
        kind: TrackKind,
    },
    InsertClip {
        track: Id,
        content: ClipContent,
        at: MediaTime,
        duration: MediaTime,
        source_start: MediaTime,
    },
    MoveClip {
        clip: Id,
        track: Id,
        start: MediaTime,
    },
    SplitClip {
        clip: Id,
        at: MediaTime,
    },
    /// Move a clip's left and/or right edge to a new timeline time.
    TrimClip {
        clip: Id,
        start: Option<MediaTime>,
        end: Option<MediaTime>,
    },
    /// Removes clips. With `ripple`, later clips on the same track move left
    /// to close the gap. The main track always closes gaps.
    DeleteClips {
        clips: Vec<Id>,
        ripple: bool,
    },
    SetClip {
        clip: Id,
        volume: Option<f32>,
        opacity: Option<f32>,
        transform: Option<Transform>,
    },
    SetTrack {
        track: Id,
        muted: Option<bool>,
        hidden: Option<bool>,
        locked: Option<bool>,
    },
    /// Colour and effects for one clip, replacing its current look.
    SetLook {
        clip: Id,
        look: Look,
    },
    /// Fade in and out lengths. Together they can't be longer than the clip.
    SetFades {
        clip: Id,
        fade_in: Option<MediaTime>,
        fade_out: Option<MediaTime>,
    },
    /// The words and style of a text clip.
    SetText {
        clip: Id,
        text: Option<String>,
        change: TextChange,
    },
    /// Restyles every line on a caption track at once. `y` moves them all.
    StyleCaptions {
        track: Id,
        change: TextChange,
        y: Option<f32>,
    },
    /// Canvas size and frame rate.
    SetSettings {
        width: Option<u32>,
        height: Option<u32>,
        frame_rate: Option<FrameRate>,
    },
    /// A new overlay track of captions, all in one step. `y` places them,
    /// -1 (bottom) to 1 (top).
    AddCaptions {
        lines: Vec<CaptionLine>,
        style: TextStyle,
        y: f32,
    },
    /// Takes stretches of timeline time out of every track, closing each
    /// gap so picture, sound and captions stay in sync. Ranges are
    /// `(start, end)`, in order and not overlapping.
    RemoveTime {
        ranges: Vec<(MediaTime, MediaTime)>,
    },
    /// Adds a keyframe at a timeline time, or replaces the one there.
    SetKey {
        clip: Id,
        prop: Prop,
        at: MediaTime,
        value: f32,
        ease: Ease,
    },
    /// Removes the keyframe nearest a timeline time (within 20 ms).
    RemoveKey {
        clip: Id,
        prop: Prop,
        at: MediaTime,
    },
    /// Removes every keyframe of one setting, or of all of them.
    ClearKeys {
        clip: Id,
        prop: Option<Prop>,
    },
    /// Plays a video or sound clip faster or slower. With `to`, the speed
    /// ramps smoothly from `speed` to `to` across the clip.
    SetSpeed {
        clip: Id,
        speed: f32,
        to: Option<f32>,
    },
    /// Holds the frame at `at` for `length`, pushing the rest of the
    /// track later.
    Freeze {
        clip: Id,
        at: MediaTime,
        length: MediaTime,
    },
    /// Points a video clip at `path`, a copy of its footage played
    /// backwards (made by the export helper), so it plays in reverse.
    /// The copy is silent.
    Reverse {
        clip: Id,
        path: String,
        duration: MediaTime,
    },
    /// Sets or removes the transition into a main-track clip from the one
    /// before it.
    SetTransition {
        clip: Id,
        transition: Option<Transition>,
    },
    /// Moves a video clip's sound to its own clip on an audio track, so it
    /// can be trimmed and moved on its own.
    DetachAudio {
        clip: Id,
    },
    /// Lets sound cross the cut before a main-track clip: a J cut starts
    /// the next clip's sound early, an L cut carries this clip's sound on.
    SplitCut {
        clip: Id,
        early: bool,
        length: MediaTime,
    },
    AddMarker {
        at: MediaTime,
        note: String,
    },
    SetMarker {
        marker: Id,
        at: Option<MediaTime>,
        note: Option<String>,
    },
    RemoveMarker {
        marker: Id,
    },
    /// Runs all or none, undone as one step.
    Batch(Vec<Command>),
}

impl Command {
    pub fn label(&self) -> &'static str {
        match self {
            Self::ImportMedia { .. } => "Import media",
            Self::AddTrack { .. } => "Add track",
            Self::InsertClip { .. } => "Add clip",
            Self::MoveClip { .. } => "Move clip",
            Self::SplitClip { .. } => "Split clip",
            Self::TrimClip { .. } => "Trim clip",
            Self::DeleteClips { .. } => "Delete clips",
            Self::SetClip { .. } => "Change clip",
            Self::SetTrack { .. } => "Change track",
            Self::SetLook { .. } => "Change look",
            Self::SetFades { .. } => "Change fades",
            Self::SetText { .. } => "Edit text",
            Self::StyleCaptions { .. } => "Change caption style",
            Self::SetSettings { .. } => "Change project settings",
            Self::AddCaptions { .. } => "Add captions",
            Self::RemoveTime { .. } => "Remove quiet parts",
            Self::SetKey { .. } => "Add keyframe",
            Self::RemoveKey { .. } => "Remove keyframe",
            Self::ClearKeys { .. } => "Clear keyframes",
            Self::SetSpeed { to: None, .. } => "Change speed",
            Self::SetSpeed { .. } => "Speed ramp",
            Self::Freeze { .. } => "Freeze frame",
            Self::Reverse { .. } => "Reverse clip",
            Self::SetTransition {
                transition: Some(_),
                ..
            } => "Add transition",
            Self::SetTransition { .. } => "Remove transition",
            Self::DetachAudio { .. } => "Detach sound",
            Self::SplitCut { early: true, .. } => "J cut",
            Self::SplitCut { .. } => "L cut",
            Self::AddMarker { .. } => "Add marker",
            Self::SetMarker { .. } => "Change marker",
            Self::RemoveMarker { .. } => "Remove marker",
            Self::Batch(_) => "Several changes",
        }
    }
}

/// Machine code plus a plain sentence a person can act on (RULE.md, Errors).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    NotFound(&'static str),
    TrackLocked,
    WrongTrack,
    Overlap,
    OutOfRange,
    BadValue(&'static str),
    NothingToUndo,
    NothingToRedo,
}

impl EditError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound(_) => "not_found",
            Self::TrackLocked => "track_locked",
            Self::WrongTrack => "wrong_track",
            Self::Overlap => "overlap",
            Self::OutOfRange => "out_of_range",
            Self::BadValue(_) => "bad_value",
            Self::NothingToUndo => "nothing_to_undo",
            Self::NothingToRedo => "nothing_to_redo",
        }
    }
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(what) => write!(f, "That {what} isn't in this project anymore."),
            Self::TrackLocked => f.write_str("That track is locked. Unlock it to edit."),
            Self::WrongTrack => {
                f.write_str("That kind of clip can't go on this track. Try another track.")
            }
            Self::Overlap => {
                f.write_str("Another clip is already there. Pick an empty spot or another track.")
            }
            Self::OutOfRange => f.write_str("That's outside the clip. Pick a time inside it."),
            Self::BadValue(what) => write!(f, "The {what} is out of range."),
            Self::NothingToUndo => f.write_str("There's nothing to undo."),
            Self::NothingToRedo => f.write_str("There's nothing to redo."),
        }
    }
}

impl std::error::Error for EditError {}

/// Ids created by a command, so callers can refer to new things.
pub type Created = Vec<Id>;

pub(crate) fn apply(project: &mut Project, command: Command) -> Result<Created, EditError> {
    let mut created = Vec::new();
    run(project, command, &mut created)?;
    Ok(created)
}

fn run(project: &mut Project, command: Command, created: &mut Created) -> Result<(), EditError> {
    match command {
        Command::ImportMedia {
            path,
            kind,
            duration,
            credit,
        } => import_media(project, path, kind, duration, credit, created)?,
        Command::AddTrack { kind } => {
            let id = project.new_id();
            let track = Track::new(id, kind);
            match kind {
                TrackKind::Main => return Err(EditError::WrongTrack),
                TrackKind::Overlay => project.timeline.overlays.push(track),
                TrackKind::Audio => project.timeline.audio.push(track),
            }
            created.push(id);
        }
        Command::InsertClip {
            track,
            content,
            at,
            duration,
            source_start,
        } => created.push(insert(project, track, content, at, duration, source_start)?),
        Command::MoveClip { clip, track, start } => {
            let mut moved = take_clip(project, clip)?;
            moved.start = start;
            place(project, track, moved)?;
        }
        Command::SplitClip { clip, at } => created.push(split(project, clip, at)?),
        Command::TrimClip { clip, start, end } => trim(project, clip, start, end)?,
        Command::DeleteClips { clips, ripple } => delete(project, clips, ripple)?,
        Command::SetClip {
            clip,
            volume,
            opacity,
            transform,
        } => set_clip(project, clip, volume, opacity, transform)?,
        Command::SetTrack {
            track,
            muted,
            hidden,
            locked,
        } => {
            let target = project
                .timeline
                .track_mut(track)
                .ok_or(EditError::NotFound("track"))?;
            target.muted = muted.unwrap_or(target.muted);
            target.hidden = hidden.unwrap_or(target.hidden);
            target.locked = locked.unwrap_or(target.locked);
        }
        Command::SetLook { clip, look } => {
            if !look.is_valid() {
                return Err(EditError::BadValue("look"));
            }
            clip_mut(project, clip)?.look = look;
        }
        Command::SetFades {
            clip,
            fade_in,
            fade_out,
        } => set_fades(project, clip, fade_in, fade_out)?,
        Command::SetText { clip, text, change } => set_text(project, clip, text, &change)?,
        Command::StyleCaptions { track, change, y } => {
            style_captions(project, track, &change, y)?;
        }
        Command::SetSettings {
            width,
            height,
            frame_rate,
        } => set_settings(project, width, height, frame_rate)?,
        Command::AddCaptions { lines, style, y } => {
            add_captions(project, lines, &style, y, created)?;
        }
        Command::RemoveTime { ranges } => remove_time(project, &ranges, created)?,
        keyed
        @ (Command::SetKey { .. } | Command::RemoveKey { .. } | Command::ClearKeys { .. }) => {
            edit_keys(project, &keyed)?;
        }
        timing @ (Command::SetSpeed { .. }
        | Command::Freeze { .. }
        | Command::Reverse { .. }
        | Command::SetTransition { .. }) => edit_timing(project, timing, created)?,
        sound @ (Command::DetachAudio { .. } | Command::SplitCut { .. }) => {
            edit_sound(project, &sound, created)?;
        }
        marker @ (Command::AddMarker { .. }
        | Command::SetMarker { .. }
        | Command::RemoveMarker { .. }) => {
            edit_markers(project, marker, created)?;
        }
        Command::Batch(commands) => {
            for command in commands {
                run(project, command, created)?;
            }
        }
    }
    Ok(())
}
