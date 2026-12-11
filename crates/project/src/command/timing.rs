//! Speed, ramps, freeze frames, reversing and transitions.

use super::clips::split;
use super::place::{clip_ref, close_gaps, editable_clip, editable_track, place, take_clip};
use super::{Command, Created, EditError};
use crate::keys::{Ease, Prop};
use crate::model::{Clip, ClipContent, Id, MediaAsset, MediaKind, Project, TrackKind, Transition};
use mycut_time::MediaTime;

/// Pieces a speed ramp is cut into. Each plays at one speed; eight reads
/// as a smooth curve.
const RAMP_STEPS: u32 = 8;

/// Plays `source_len` of footage at speed `s`, keeping fades inside the clip.
fn play_at(c: &mut Clip, source_len: MediaTime, s: f32) {
    c.speed = s;
    c.duration = source_len
        .scaled(1.0 / f64::from(s))
        .max(MediaTime::from_ticks(1));
    c.fade_in = c.fade_in.clamp_to(MediaTime::ZERO, c.duration);
    c.fade_out = c.fade_out.clamp_to(MediaTime::ZERO, c.duration - c.fade_in);
}

fn set_speed(
    project: &mut Project,
    clip: Id,
    speed: f32,
    to: Option<f32>,
    created: &mut Vec<Id>,
) -> Result<(), EditError> {
    let ok = |s: f32| s.is_finite() && crate::model::SPEED_RANGE.contains(&s);
    if !ok(speed) || to.is_some_and(|t| !ok(t)) {
        return Err(EditError::BadValue("speed"));
    }
    let (track_id, original) = clip_ref(project, clip)?;
    if !matches!(
        original.content,
        ClipContent::Media {
            kind: MediaKind::Video | MediaKind::Audio,
            ..
        }
    ) || original.speed == 0.0
    {
        return Err(EditError::BadValue(
            "clip (only moving video and sound have a speed)",
        ));
    }
    let source_len = original.source_len();
    let mut pieces = Vec::new();
    match to {
        None => {
            let mut c = original.clone();
            play_at(&mut c, source_len, speed);
            pieces.push(c);
        }
        Some(to) => {
            let step = MediaTime::from_ticks(source_len.ticks() / i64::from(RAMP_STEPS));
            if step < MediaTime::from_millis(20) {
                return Err(EditError::BadValue("clip length (too short to ramp)"));
            }
            let end = original.source_start + source_len;
            let mut from = original.source_start;
            for n in 0..RAMP_STEPS {
                let mut piece = original.clone();
                if n > 0 {
                    piece.id = project.new_id();
                    created.push(piece.id);
                    piece.fade_in = MediaTime::ZERO;
                    piece.transition = None;
                }
                if n + 1 < RAMP_STEPS {
                    piece.fade_out = MediaTime::ZERO;
                }
                let len = if n + 1 == RAMP_STEPS {
                    end - from
                } else {
                    step
                };
                piece.source_start = from;
                let along = (f64::from(n) + 0.5) / f64::from(RAMP_STEPS);
                let (first, last) = (f64::from(speed), f64::from(to));
                #[allow(clippy::cast_possible_truncation)]
                let here = (first + (last - first) * Ease::InOut.apply(along)) as f32;
                play_at(&mut piece, len, here);
                // Rounding can move the end by a tick; the next piece starts exactly there.
                from = piece.source_start + piece.source_len();
                pieces.push(piece);
            }
        }
    }
    // End to end from where the clip started.
    let mut cursor = original.start;
    for c in &mut pieces {
        c.start = cursor;
        cursor = c.end();
    }
    take_clip(project, clip)?;
    let main = editable_track(project, track_id)?.kind == TrackKind::Main;
    if main {
        let track = editable_track(project, track_id)?;
        let index = track.clips.partition_point(|c| c.start < original.start);
        for (i, c) in pieces.into_iter().enumerate() {
            track.clips.insert(index + i, c);
        }
        close_gaps(track);
    } else {
        for c in pieces {
            place(project, track_id, c)?;
        }
    }
    Ok(())
}

fn freeze(
    project: &mut Project,
    clip: Id,
    at: MediaTime,
    length: MediaTime,
    created: &mut Vec<Id>,
) -> Result<(), EditError> {
    if length <= MediaTime::ZERO || length > MediaTime::from_secs(600) {
        return Err(EditError::BadValue("freeze length"));
    }
    let (track_id, original) = clip_ref(project, clip)?;
    if !matches!(
        original.content,
        ClipContent::Media {
            kind: MediaKind::Video,
            ..
        }
    ) {
        return Err(EditError::BadValue("clip (only video can freeze)"));
    }
    if at < original.start || at > original.end() {
        return Err(EditError::OutOfRange);
    }
    let mut still = original.clone();
    still.id = project.new_id();
    created.push(still.id);
    // The last frame of a clip sits just before its end.
    still.source_start = original.source_at(at.min(original.end() - MediaTime::from_millis(1)));
    still.start = at;
    still.duration = length;
    still.speed = 0.0;
    still.transition = None;
    still.fade_in = MediaTime::ZERO;
    still.fade_out = MediaTime::ZERO;
    if original.contains(at) {
        created.push(split(project, clip, at)?);
    }
    let track = editable_track(project, track_id)?;
    for c in &mut track.clips {
        if c.start >= at {
            c.start = c.start + length;
        }
    }
    let index = track.clips.partition_point(|c| c.start < at);
    track.clips.insert(index, still);
    if track.kind == TrackKind::Main {
        close_gaps(track);
    }
    Ok(())
}

fn reverse(
    project: &mut Project,
    clip: Id,
    path: String,
    duration: MediaTime,
    created: &mut Vec<Id>,
) -> Result<(), EditError> {
    let (_, original) = clip_ref(project, clip)?;
    if !matches!(
        original.content,
        ClipContent::Media {
            kind: MediaKind::Video,
            ..
        }
    ) || original.speed == 0.0
    {
        return Err(EditError::BadValue(
            "clip (only moving video can be reversed)",
        ));
    }
    let played = original.source_len();
    // The copy holds exactly the part the clip plays, give or take a frame.
    if path.is_empty() || (duration - played).ticks().abs() > MediaTime::from_millis(100).ticks() {
        return Err(EditError::BadValue("reversed copy"));
    }
    let media = project.new_id();
    project.media.push(MediaAsset {
        id: media,
        path,
        kind: MediaKind::Video,
        duration: Some(duration.max(played)),
        credit: None,
    });
    created.push(media);
    let c = editable_clip(project, clip)?;
    c.content = ClipContent::Media {
        media,
        kind: MediaKind::Video,
    };
    // Animation stays at the same moments on the timeline; the copy starts at 0.
    let from = c.source_start;
    for p in Prop::ALL {
        for k in c.keys.get_mut(p).iter_mut() {
            k.at = k.at - from;
        }
    }
    c.source_start = MediaTime::ZERO;
    Ok(())
}

fn set_transition(
    project: &mut Project,
    clip: Id,
    transition: Option<Transition>,
) -> Result<(), EditError> {
    let main = &project.timeline.main;
    let index = main
        .clips
        .iter()
        .position(|c| c.id == clip)
        .ok_or(EditError::BadValue(
            "clip (transitions go between clips on the main track)",
        ))?;
    if let Some(t) = transition {
        let Some(before) = index.checked_sub(1).map(|i| &main.clips[i]) else {
            return Err(EditError::BadValue(
                "clip (the first clip has nothing before it)",
            ));
        };
        let room = before.duration.min(main.clips[index].duration);
        if t.length <= MediaTime::ZERO || t.length > crate::model::MAX_TRANSITION || t.length > room
        {
            return Err(EditError::BadValue("transition length"));
        }
    }
    editable_clip(project, clip)?.transition = transition;
    Ok(())
}

/// Speed, freeze frames, reversing and transitions.
pub(super) fn edit_timing(
    project: &mut Project,
    command: Command,
    created: &mut Created,
) -> Result<(), EditError> {
    match command {
        Command::SetSpeed { clip, speed, to } => set_speed(project, clip, speed, to, created)?,
        Command::Freeze { clip, at, length } => freeze(project, clip, at, length, created)?,
        Command::Reverse {
            clip,
            path,
            duration,
        } => reverse(project, clip, path, duration, created)?,
        Command::SetTransition { clip, transition } => set_transition(project, clip, transition)?,
        _ => {}
    }
    Ok(())
}
