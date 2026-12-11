//! Basic clip edits: add, split, trim, delete, fades, settings, import.

use super::place::{
    check_source, clip_mut, clip_ref, close_gaps, editable_track, place, take_clip,
};
use super::{Created, EditError, MAX_SIZE_PX};
use crate::keys::Keys;
use crate::model::{
    Clip, ClipContent, Credit, Id, Look, MediaAsset, MediaKind, Project, TrackKind, Transform,
};
use mycut_time::{FrameRate, MediaTime};

pub(super) fn delete(project: &mut Project, clips: Vec<Id>, ripple: bool) -> Result<(), EditError> {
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

pub(super) fn split(project: &mut Project, clip: Id, at: MediaTime) -> Result<Id, EditError> {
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
    right.transition = None;
    right.start = at;
    right.duration = original.duration - first_len;
    right.source_start = original.source_at(at);
    right.fade_out = right.fade_out.clamp_to(MediaTime::ZERO, right.duration);
    track.clips.insert(index + 1, right);
    Ok(new_id)
}

pub(super) fn trim(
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
    trimmed.source_start = original.source_at(new_start);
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
        trimmed.source_len(),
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

pub(super) fn set_clip(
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

pub(super) fn insert(
    project: &mut Project,
    track: Id,
    content: ClipContent,
    at: MediaTime,
    duration: MediaTime,
    source_start: MediaTime,
) -> Result<Id, EditError> {
    if duration <= MediaTime::ZERO {
        return Err(EditError::BadValue("clip length"));
    }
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
        keys: Keys::default(),
        speed: 1.0,
        transition: None,
    };
    place(project, track, clip)?;
    Ok(id)
}

pub(super) fn set_fades(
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

pub(super) fn set_settings(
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

pub(super) fn import_media(
    project: &mut Project,
    path: String,
    kind: MediaKind,
    duration: Option<MediaTime>,
    credit: Option<Credit>,
    created: &mut Created,
) -> Result<(), EditError> {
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
    Ok(())
}
