use std::fmt;

use mycut_time::{FrameRate, MediaTime};

use crate::model::{
    Clip, ClipContent, Credit, Id, Look, MAX_OUTLINE, MediaAsset, MediaKind, Project, Rgba,
    TextStyle, Track, TrackKind, Transform,
};

/// Most caption lines one command may add.
const MAX_CAPTIONS: usize = 5000;

/// Changes to a text style. Anything left out stays as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextChange {
    pub font: Option<String>,
    pub size: Option<f32>,
    pub color: Option<Rgba>,
    pub bold: Option<bool>,
    pub caps: Option<bool>,
    pub outline: Option<f32>,
    pub outline_color: Option<Rgba>,
    pub shadow: Option<f32>,
    pub background: Option<Rgba>,
}

impl TextChange {
    fn check(&self) -> Result<(), EditError> {
        if self
            .font
            .as_ref()
            .is_some_and(|f| f.trim().is_empty() || f.chars().count() > MAX_FONT_CHARS)
        {
            return Err(EditError::BadValue("font"));
        }
        if self
            .size
            .is_some_and(|v| !(v.is_finite() && v > 0.0 && v <= 2000.0))
        {
            return Err(EditError::BadValue("text size"));
        }
        if self
            .outline
            .is_some_and(|v| !(0.0..=MAX_OUTLINE).contains(&v))
        {
            return Err(EditError::BadValue("outline"));
        }
        if self.shadow.is_some_and(|v| !(0.0..=1.0).contains(&v)) {
            return Err(EditError::BadValue("shadow"));
        }
        Ok(())
    }

    fn apply(&self, style: &mut TextStyle) {
        if let Some(f) = &self.font {
            style.font.clone_from(f);
        }
        style.size = self.size.unwrap_or(style.size);
        style.color = self.color.unwrap_or(style.color);
        style.bold = self.bold.unwrap_or(style.bold);
        style.caps = self.caps.unwrap_or(style.caps);
        style.outline = self.outline.unwrap_or(style.outline);
        style.outline_color = self.outline_color.unwrap_or(style.outline_color);
        style.shadow = self.shadow.unwrap_or(style.shadow);
        style.background = self.background.unwrap_or(style.background);
    }
}

/// One caption: its words and when it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptionLine {
    pub text: String,
    pub at: MediaTime,
    pub duration: MediaTime,
}

/// Longest font name accepted.
const MAX_FONT_CHARS: usize = 100;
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
        } => {
            if duration.is_some_and(|d| d <= MediaTime::ZERO) {
                return Err(EditError::BadValue("media length"));
            }
            if credit.as_ref().is_some_and(|c| !c.is_valid()) {
                return Err(EditError::BadValue("credit"));
            }
            let id = project.new_id();
            project.media.push(MediaAsset {
                id,
                path,
                kind,
                duration,
                credit,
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
    left.fade_out = MediaTime::ZERO;
    left.fade_in = left.fade_in.clamp_to(MediaTime::ZERO, first_len);
    right.id = new_id;
    right.fade_in = MediaTime::ZERO;
    right.start = at;
    right.duration = original.duration - first_len;
    right.source_start = original.source_start + first_len;
    right.fade_out = right.fade_out.clamp_to(MediaTime::ZERO, right.duration);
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
    trimmed.fade_in = trimmed.fade_in.clamp_to(MediaTime::ZERO, trimmed.duration);
    trimmed.fade_out = trimmed
        .fade_out
        .clamp_to(MediaTime::ZERO, trimmed.duration - trimmed.fade_in);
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

fn insert(
    project: &mut Project,
    track: Id,
    content: ClipContent,
    at: MediaTime,
    duration: MediaTime,
    source_start: MediaTime,
) -> Result<Id, EditError> {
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
        look: Look::NEUTRAL,
        fade_in: MediaTime::ZERO,
        fade_out: MediaTime::ZERO,
    };
    place(project, track, clip)?;
    Ok(id)
}

fn add_captions(
    project: &mut Project,
    lines: Vec<CaptionLine>,
    style: &TextStyle,
    y: f32,
    created: &mut Created,
) -> Result<(), EditError> {
    if lines.is_empty() || lines.len() > MAX_CAPTIONS {
        return Err(EditError::BadValue("number of captions"));
    }
    if !(y.is_finite() && (-1.0..=1.0).contains(&y)) {
        return Err(EditError::BadValue("caption position"));
    }
    if !style.is_valid() {
        return Err(EditError::BadValue("caption style"));
    }
    let track = project.new_id();
    let mut lane = Track::new(track, TrackKind::Overlay);
    lane.captions = true;
    project.timeline.overlays.push(lane);
    created.push(track);
    for line in lines {
        let text = line.text.trim();
        if text.is_empty() || text.chars().count() > MAX_TEXT_CHARS {
            return Err(EditError::BadValue("caption text"));
        }
        let content = ClipContent::Text(TextStyle {
            text: text.to_owned(),
            ..style.clone()
        });
        let id = insert(
            project,
            track,
            content,
            line.at,
            line.duration,
            MediaTime::ZERO,
        )?;
        clip_mut(project, id)?.transform.y = y;
        created.push(id);
    }
    Ok(())
}

fn set_fades(
    project: &mut Project,
    clip: Id,
    fade_in: Option<MediaTime>,
    fade_out: Option<MediaTime>,
) -> Result<(), EditError> {
    let target = clip_mut(project, clip)?;
    let fade_in = fade_in.unwrap_or(target.fade_in);
    let fade_out = fade_out.unwrap_or(target.fade_out);
    if fade_in.is_negative() || fade_out.is_negative() || fade_in + fade_out > target.duration {
        return Err(EditError::BadValue("fade length"));
    }
    target.fade_in = fade_in;
    target.fade_out = fade_out;
    Ok(())
}

fn set_settings(
    project: &mut Project,
    width: Option<u32>,
    height: Option<u32>,
    frame_rate: Option<FrameRate>,
) -> Result<(), EditError> {
    for side in [width, height].into_iter().flatten() {
        if !(16..=MAX_SIZE_PX).contains(&side) || side % 2 != 0 {
            return Err(EditError::BadValue("canvas size"));
        }
    }
    let s = &mut project.settings;
    s.width = width.unwrap_or(s.width);
    s.height = height.unwrap_or(s.height);
    s.frame_rate = frame_rate.unwrap_or(s.frame_rate);
    Ok(())
}

fn set_text(
    project: &mut Project,
    clip: Id,
    text: Option<String>,
    change: &TextChange,
) -> Result<(), EditError> {
    if text
        .as_ref()
        .is_some_and(|t| t.trim().is_empty() || t.chars().count() > MAX_TEXT_CHARS)
    {
        return Err(EditError::BadValue("text"));
    }
    change.check()?;
    let target = clip_mut(project, clip)?;
    let ClipContent::Text(style) = &mut target.content else {
        return Err(EditError::BadValue("clip type"));
    };
    if let Some(t) = text {
        style.text = t;
    }
    change.apply(style);
    Ok(())
}

fn style_captions(
    project: &mut Project,
    track: Id,
    change: &TextChange,
    y: Option<f32>,
) -> Result<(), EditError> {
    change.check()?;
    if y.is_some_and(|v| !(v.is_finite() && (-1.0..=1.0).contains(&v))) {
        return Err(EditError::BadValue("caption position"));
    }
    let target = project
        .timeline
        .track_mut(track)
        .ok_or(EditError::NotFound("track"))?;
    if !target.captions {
        return Err(EditError::BadValue("track: not a caption track"));
    }
    for clip in &mut target.clips {
        if let ClipContent::Text(style) = &mut clip.content {
            change.apply(style);
            if let Some(v) = y {
                clip.transform.y = v;
            }
        }
    }
    Ok(())
}

/// A clip on an unlocked track, ready to change.
fn clip_mut(project: &mut Project, clip: Id) -> Result<&mut Clip, EditError> {
    let (track_id, _) = clip_ref(project, clip)?;
    editable_track(project, track_id)?
        .clips
        .iter_mut()
        .find(|c| c.id == clip)
        .ok_or(EditError::NotFound("clip"))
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

/// Most ranges one `RemoveTime` takes.
pub(crate) const MAX_RANGES: usize = 5000;

fn remove_time(
    project: &mut Project,
    ranges: &[(MediaTime, MediaTime)],
    created: &mut Vec<Id>,
) -> Result<(), EditError> {
    if ranges.is_empty() || ranges.len() > MAX_RANGES {
        return Err(EditError::BadValue("list of times"));
    }
    let mut last = MediaTime::ZERO;
    for &(a, b) in ranges {
        if a < last || b <= a {
            return Err(EditError::BadValue("list of times"));
        }
        last = b;
    }
    let first = ranges[0].0;
    let Project {
        timeline, next_id, ..
    } = project;
    for track in std::iter::once(&mut timeline.main)
        .chain(&mut timeline.overlays)
        .chain(&mut timeline.audio)
    {
        if !track.clips.iter().any(|c| c.end() > first) {
            continue;
        }
        if track.locked {
            return Err(EditError::TrackLocked);
        }
        // Latest range first, so earlier times don't move under us.
        for &(a, b) in ranges.iter().rev() {
            let mut kept = Vec::with_capacity(track.clips.len() + 1);
            for clip in std::mem::take(&mut track.clips) {
                for piece in cut_clip(clip, a, b, next_id, created) {
                    kept.push(piece);
                }
            }
            track.clips = kept;
        }
        if track.kind == TrackKind::Main {
            close_gaps(track);
        }
    }
    Ok(())
}

/// What is left of one clip after `[a, b)` is taken out of the timeline.
fn cut_clip(
    clip: Clip,
    a: MediaTime,
    b: MediaTime,
    next_id: &mut u64,
    created: &mut Vec<Id>,
) -> Vec<Clip> {
    let gone = b - a;
    let end = clip.end();
    let media = matches!(clip.content, ClipContent::Media { .. });
    let tidy = |mut c: Clip| {
        c.fade_in = c.fade_in.clamp_to(MediaTime::ZERO, c.duration);
        c.fade_out = c.fade_out.clamp_to(MediaTime::ZERO, c.duration - c.fade_in);
        c
    };
    if end <= a {
        return vec![clip];
    }
    if clip.start >= b {
        let mut moved = clip;
        moved.start = moved.start - gone;
        return vec![moved];
    }
    if clip.start >= a && end <= b {
        return Vec::new();
    }
    if clip.start < a && end > b {
        if !media {
            // A title or caption just gets shorter.
            let mut short = clip;
            short.duration = short.duration - gone;
            return vec![tidy(short)];
        }
        let mut left = clip.clone();
        left.duration = a - clip.start;
        left.fade_out = MediaTime::ZERO;
        let mut right = clip;
        right.id = Id(*next_id);
        *next_id += 1;
        created.push(right.id);
        right.source_start = right.source_start + (b - right.start);
        right.start = a;
        right.duration = end - b;
        right.fade_in = MediaTime::ZERO;
        return vec![tidy(left), tidy(right)];
    }
    if clip.start < a {
        let mut left = clip;
        left.duration = a - left.start;
        return vec![tidy(left)];
    }
    let mut right = clip;
    if media {
        right.source_start = right.source_start + (b - right.start);
    }
    right.start = a;
    right.duration = end - b;
    vec![tidy(right)]
}
