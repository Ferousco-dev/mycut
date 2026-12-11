use std::fmt;

use mycut_time::MediaTime;

use crate::model::{
    Clip, ClipContent, Id, MediaAsset, MediaKind, Project, Track, TrackKind, Transform,
};

/// The only way to change a project (RULE.md ARC-1). The app, the CLI and
/// AI tools all send these.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    ImportMedia {
        path: String,
        kind: MediaKind,
        duration: Option<MediaTime>,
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
        } => {
            if duration.is_some_and(|d| d <= MediaTime::ZERO) {
                return Err(EditError::BadValue("media length"));
            }
            let id = project.new_id();
            project.media.push(MediaAsset {
                id,
                path,
                kind,
                duration,
            });
            created.push(id);
        }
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
        } => {
            check_source(project, &content, source_start, duration)?;
            let id = project.new_id();
            let clip = Clip {
                id,
                content,
                start: at,
                duration,
                source_start,
                volume: 1.0,
                opacity: 1.0,
                transform: Transform::default(),
            };
            place(project, track, clip)?;
            created.push(id);
        }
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
            if let Some(m) = muted {
                target.muted = m;
            }
            if let Some(h) = hidden {
                target.hidden = h;
            }
            if let Some(l) = locked {
                target.locked = l;
            }
        }
        Command::Batch(commands) => {
            for command in commands {
                run(project, command, created)?;
            }
        }
    }
    Ok(())
}

fn delete(project: &mut Project, clips: Vec<Id>, ripple: bool) -> Result<(), EditError> {
    for clip in clips {
        let (track_id, removed) = clip_ref(project, clip)?;
        take_clip(project, clip)?;
        let track = editable_track(project, track_id)?;
        if ripple && track.kind != TrackKind::Main {
            for later in track.clips.iter_mut().filter(|c| c.start >= removed.end()) {
                later.start = later.start - removed.duration;
            }
        }
    }
    Ok(())
}

fn split(project: &mut Project, clip: Id, at: MediaTime) -> Result<Id, EditError> {
    let (track_id, original) = clip_ref(project, clip)?;
    if !original.contains(at) {
        return Err(EditError::OutOfRange);
    }
    let first_len = at - original.start;
    let new_id = project.new_id();
    let track = editable_track(project, track_id)?;
    let index = track
        .clips
        .iter()
        .position(|c| c.id == clip)
        .ok_or(EditError::NotFound("clip"))?;
    let left = &mut track.clips[index];
    let mut right = left.clone();
    left.duration = first_len;
    right.id = new_id;
    right.start = at;
    right.duration = original.duration - first_len;
    right.source_start = original.source_start + first_len;
    track.clips.insert(index + 1, right);
    Ok(new_id)
}

fn trim(
    project: &mut Project,
    clip: Id,
    start: Option<MediaTime>,
    end: Option<MediaTime>,
) -> Result<(), EditError> {
    let (track_id, original) = clip_ref(project, clip)?;
    let new_start = start.unwrap_or(original.start);
    let new_end = end.unwrap_or(original.end());
    if new_end <= new_start {
        return Err(EditError::BadValue("clip length"));
    }
    let mut trimmed = original.clone();
    trimmed.source_start = original.source_start + (new_start - original.start);
    trimmed.start = new_start;
    trimmed.duration = new_end - new_start;
    if trimmed.source_start.is_negative() {
        return Err(EditError::OutOfRange);
    }
    check_source(
        project,
        &trimmed.content,
        trimmed.source_start,
        trimmed.duration,
    )?;
    let track = editable_track(project, track_id)?;
    if track.kind == TrackKind::Main {
        // Trimming on the main track keeps the clip's place in the story.
        let slot = track
            .clips
            .iter_mut()
            .find(|c| c.id == clip)
            .ok_or(EditError::NotFound("clip"))?;
        *slot = trimmed;
        close_gaps(track);
    } else {
        take_clip(project, clip)?;
        place(project, track_id, trimmed)?;
    }
    Ok(())
}

fn set_clip(
    project: &mut Project,
    clip: Id,
    volume: Option<f32>,
    opacity: Option<f32>,
    transform: Option<Transform>,
) -> Result<(), EditError> {
    if volume.is_some_and(|v| !(0.0..=4.0).contains(&v)) {
        return Err(EditError::BadValue("volume"));
    }
    if opacity.is_some_and(|o| !(0.0..=1.0).contains(&o)) {
        return Err(EditError::BadValue("opacity"));
    }
    if transform.is_some_and(|t| {
        !(t.scale > 0.0
            && [t.scale, t.x, t.y, t.rotation_deg]
                .iter()
                .all(|v| v.is_finite()))
    }) {
        return Err(EditError::BadValue("scale"));
    }
    let (track_id, _) = clip_ref(project, clip)?;
    let track = editable_track(project, track_id)?;
    let target = track
        .clips
        .iter_mut()
        .find(|c| c.id == clip)
        .ok_or(EditError::NotFound("clip"))?;
    if let Some(v) = volume {
        target.volume = v;
    }
    if let Some(o) = opacity {
        target.opacity = o;
    }
    if let Some(t) = transform {
        target.transform = t;
    }
    Ok(())
}

fn check_source(
    project: &Project,
    content: &ClipContent,
    source_start: MediaTime,
    duration: MediaTime,
) -> Result<(), EditError> {
    if duration <= MediaTime::ZERO {
        return Err(EditError::BadValue("clip length"));
    }
    if source_start.is_negative() {
        return Err(EditError::OutOfRange);
    }
    if let ClipContent::Media { media, kind } = content {
        let asset = project
            .media(*media)
            .ok_or(EditError::NotFound("media file"))?;
        if asset.kind != *kind {
            return Err(EditError::BadValue("media type"));
        }
        if let Some(length) = asset.duration
            && source_start + duration > length
        {
            return Err(EditError::OutOfRange);
        }
    }
    Ok(())
}

fn clip_ref(project: &Project, clip: Id) -> Result<(Id, Clip), EditError> {
    project
        .timeline
        .find_clip(clip)
        .map(|(t, c)| (t.id, c.clone()))
        .ok_or(EditError::NotFound("clip"))
}

fn editable_track(project: &mut Project, track: Id) -> Result<&mut Track, EditError> {
    let track = project
        .timeline
        .track_mut(track)
        .ok_or(EditError::NotFound("track"))?;
    if track.locked {
        return Err(EditError::TrackLocked);
    }
    Ok(track)
}

fn take_clip(project: &mut Project, clip: Id) -> Result<Clip, EditError> {
    let (track_id, _) = clip_ref(project, clip)?;
    let track = editable_track(project, track_id)?;
    let index = track
        .clips
        .iter()
        .position(|c| c.id == clip)
        .ok_or(EditError::NotFound("clip"))?;
    let removed = track.clips.remove(index);
    if track.kind == TrackKind::Main {
        close_gaps(track);
    }
    Ok(removed)
}

/// Puts a clip on a track. On the main track it slots in at the nearest
/// edit point and everything stays end to end. Elsewhere it must fit.
fn place(project: &mut Project, track: Id, mut clip: Clip) -> Result<(), EditError> {
    if clip.start.is_negative() {
        return Err(EditError::BadValue("start time"));
    }
    let track = editable_track(project, track)?;
    if !track.accepts(&clip.content) {
        return Err(EditError::WrongTrack);
    }
    if track.kind == TrackKind::Main {
        let index = track
            .clips
            .iter()
            .position(|c| clip.start < c.start + MediaTime::from_ticks(c.duration.ticks() / 2))
            .unwrap_or(track.clips.len());
        clip.start = MediaTime::ZERO;
        track.clips.insert(index, clip);
        close_gaps(track);
        return Ok(());
    }
    if track
        .clips
        .iter()
        .any(|c| clip.start < c.end() && c.start < clip.end())
    {
        return Err(EditError::Overlap);
    }
    let index = track.clips.partition_point(|c| c.start < clip.start);
    track.clips.insert(index, clip);
    Ok(())
}

fn close_gaps(track: &mut Track) {
    let mut cursor = MediaTime::ZERO;
    for clip in &mut track.clips {
        clip.start = cursor;
        cursor = clip.end();
    }
}
