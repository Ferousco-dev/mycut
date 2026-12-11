//! Detached sound and J and L cuts.

use super::clips::trim;
use super::place::{clip_ref, editable_clip, place};
use super::{Command, Created, EditError};
use crate::keys::Keys;
use crate::model::{Clip, ClipContent, Id, Look, MediaKind, Project, Track, TrackKind, Transform};
use mycut_time::MediaTime;

pub(super) fn edit_sound(
    project: &mut Project,
    command: &Command,
    created: &mut Created,
) -> Result<(), EditError> {
    match *command {
        Command::DetachAudio { clip } => {
            detach(project, clip, created)?;
        }
        Command::SplitCut {
            clip,
            early,
            length,
        } => split_cut(project, clip, early, length, created)?,
        _ => {}
    }
    Ok(())
}

/// The audio-track clip detached from `video`, if it still lines up with it.
fn detached_sound(project: &Project, video: &Clip) -> Option<Id> {
    let ClipContent::Media { media, .. } = video.content else {
        return None;
    };
    project
        .timeline
        .audio
        .iter()
        .flat_map(|t| &t.clips)
        .find(|c| {
            c.content
                == ClipContent::Media {
                    media,
                    kind: MediaKind::Audio,
                }
                && c.start == video.start
                && c.source_start == video.source_start
        })
        .map(|c| c.id)
}

fn detach(project: &mut Project, clip: Id, created: &mut Created) -> Result<Id, EditError> {
    let (_, video) = clip_ref(project, clip)?;
    let ClipContent::Media {
        media,
        kind: MediaKind::Video,
    } = video.content
    else {
        return Err(EditError::BadValue("clip (only video has sound to detach)"));
    };
    if video.speed == 0.0 || (video.volume == 0.0 && video.keys.volume.is_empty()) {
        return Err(EditError::BadValue("clip (it has no sound playing)"));
    }
    // Silence the picture's copy first, which also checks its track isn't locked.
    let v = editable_clip(project, clip)?;
    v.volume = 0.0;
    v.keys.volume.clear();
    let mut sound = video.clone();
    sound.id = project.new_id();
    sound.content = ClipContent::Media {
        media,
        kind: MediaKind::Audio,
    };
    sound.opacity = 1.0;
    sound.transform = Transform::default();
    sound.look = Look::NEUTRAL;
    sound.transition = None;
    sound.keys = Keys {
        volume: video.keys.volume.clone(),
        ..Keys::default()
    };
    let id = sound.id;
    put_on_audio(project, sound, created)?;
    created.push(id);
    Ok(id)
}

/// Puts a sound clip on the first audio track with room, or a new one.
fn put_on_audio(project: &mut Project, clip: Clip, created: &mut Created) -> Result<(), EditError> {
    let free = project.timeline.audio.iter().find(|t| {
        !t.locked
            && !t
                .clips
                .iter()
                .any(|c| clip.start < c.end() && c.start < clip.end())
    });
    let track = if let Some(t) = free {
        t.id
    } else {
        let id = project.new_id();
        project
            .timeline
            .audio
            .push(Track::new(id, TrackKind::Audio));
        created.push(id);
        id
    };
    place(project, track, clip)
}

/// Longest J or L cut.
const MAX_SPLIT_CUT: MediaTime = MediaTime::from_secs(10);

fn split_cut(
    project: &mut Project,
    clip: Id,
    early: bool,
    length: MediaTime,
    created: &mut Created,
) -> Result<(), EditError> {
    if length <= MediaTime::ZERO || length > MAX_SPLIT_CUT {
        return Err(EditError::BadValue("length"));
    }
    let main = &project.timeline.main.clips;
    let index = main
        .iter()
        .position(|c| c.id == clip)
        .ok_or(EditError::BadValue(
            "clip (J and L cuts go between clips on the main track)",
        ))?;
    let Some(before) = index.checked_sub(1).map(|i| main[i].clone()) else {
        return Err(EditError::BadValue(
            "clip (the first clip has nothing before it)",
        ));
    };
    let after = main[index].clone();
    let cut = after.start;
    let mut sound_of = |project: &mut Project, video: &Clip| match detached_sound(project, video) {
        Some(id) => Ok(id),
        None => detach(project, video.id, created),
    };
    let first = sound_of(project, &before)?;
    let second = sound_of(project, &after)?;
    // Make room on one side before growing into it.
    if early {
        trim(project, first, None, Some(cut - length))?;
        trim(project, second, Some(cut - length), None)?;
    } else {
        trim(project, second, Some(cut + length), None)?;
        trim(project, first, None, Some(cut + length))?;
    }
    Ok(())
}
