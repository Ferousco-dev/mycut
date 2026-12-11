//! Finding, taking and placing clips, and taking time out of the timeline.

use super::EditError;
use crate::model::{Clip, ClipContent, Id, Project, Track, TrackKind};
use mycut_time::MediaTime;

/// A clip on an unlocked track, ready to change.
pub(super) fn clip_mut(project: &mut Project, clip: Id) -> Result<&mut Clip, EditError> {
    let (track_id, _) = clip_ref(project, clip)?;
    editable_track(project, track_id)?
        .clips
        .iter_mut()
        .find(|c| c.id == clip)
        .ok_or(EditError::NotFound("clip"))
}

pub(super) fn check_source(
    project: &Project,
    content: &ClipContent,
    source_start: MediaTime,
    duration: MediaTime,
) -> Result<(), EditError> {
    if duration.is_negative() {
        return Err(EditError::BadValue("clip length"));
    }
    if source_start.is_negative() {
        return Err(EditError::OutOfRange);
    }
    if let ClipContent::Media { media, kind } = content {
        let asset = project
            .media(*media)
            .ok_or(EditError::NotFound("media file"))?;
        if !kind.plays(asset.kind) {
            return Err(EditError::BadValue("media type"));
        }
        if let Some(length) = asset.duration
            && source_start + duration > length + crate::model::ROUNDING
        {
            return Err(EditError::OutOfRange);
        }
    }
    Ok(())
}

pub(super) fn clip_ref(project: &Project, clip: Id) -> Result<(Id, Clip), EditError> {
    project
        .timeline
        .find_clip(clip)
        .map(|(t, c)| (t.id, c.clone()))
        .ok_or(EditError::NotFound("clip"))
}

pub(super) fn editable_track(project: &mut Project, track: Id) -> Result<&mut Track, EditError> {
    let track = project
        .timeline
        .track_mut(track)
        .ok_or(EditError::NotFound("track"))?;
    if track.locked {
        return Err(EditError::TrackLocked);
    }
    Ok(track)
}

pub(super) fn take_clip(project: &mut Project, clip: Id) -> Result<Clip, EditError> {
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
pub(super) fn place(project: &mut Project, track: Id, mut clip: Clip) -> Result<(), EditError> {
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

pub(super) fn close_gaps(track: &mut Track) {
    let mut cursor = MediaTime::ZERO;
    for clip in &mut track.clips {
        clip.start = cursor;
        cursor = clip.end();
    }
}

/// Most ranges one `RemoveTime` takes.
pub(crate) const MAX_RANGES: usize = 5000;

pub(super) fn remove_time(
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
    // Markers inside a removed part move to where it was; later ones move up.
    for &(a, b) in ranges.iter().rev() {
        for m in &mut timeline.markers {
            if m.at >= b {
                m.at = m.at - (b - a);
            } else if m.at > a {
                m.at = a;
            }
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
        right.source_start = right.source_at(b);
        right.start = a;
        right.duration = end - b;
        right.fade_in = MediaTime::ZERO;
        right.transition = None;
        return vec![tidy(left), tidy(right)];
    }
    if clip.start < a {
        let mut left = clip;
        left.duration = a - left.start;
        return vec![tidy(left)];
    }
    let mut right = clip;
    right.source_start = right.source_at(b);
    right.start = a;
    right.duration = end - b;
    vec![tidy(right)]
}

/// A clip on a track that isn't locked.
pub(super) fn editable_clip(project: &mut Project, clip: Id) -> Result<&mut Clip, EditError> {
    let (track_id, _) = clip_ref(project, clip)?;
    editable_track(project, track_id)?
        .clips
        .iter_mut()
        .find(|c| c.id == clip)
        .ok_or(EditError::NotFound("clip"))
}
