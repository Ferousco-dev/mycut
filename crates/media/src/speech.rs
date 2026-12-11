//! Hearing the timeline: where people talk, where they pause, and which
//! tracks are voice or music.

use std::ffi::OsStr;
use std::fs;
use std::sync::atomic::AtomicBool;

use mycut_project::{Clip, ClipContent, Id, MediaKind, Project, Track};
use mycut_time::MediaTime;

use crate::{
    Codec, ExportError, Levels, Quiet, fnv, helper, loud_spans, plan, quiet, quiet_spans,
    run_helper,
};

/// Finds pauses in the main track's sound (music and overlays are left
/// out, so a music bed doesn't hide them). Times are timeline time.
pub fn quiet_parts(
    project: &Project,
    q: Quiet,
    cancel: &AtomicBool,
    mut progress: impl FnMut(f64),
) -> Result<Vec<(MediaTime, MediaTime)>, ExportError> {
    let mut speech = project.clone();
    speech.timeline.overlays.clear();
    speech.timeline.audio.clear();
    Ok(quiet_spans(&levels(&speech, cancel, &mut progress)?, q))
}

/// The usual guess for ducking: the voice is the main track plus audio
/// tracks of detached sound (sound clips from video files); the music is
/// every clip of 5 s or more on the other audio tracks. Shorter clips are
/// sound effects and keep their punch.
///
/// `voice` names the speech tracks instead of guessing (a voiceover file
/// on a sound track, say); the music is then every other sound track.
pub fn voice_and_music(project: &Project, voice: Option<&[Id]>) -> (Vec<Id>, Vec<Id>) {
    let tl = &project.timeline;
    if let Some(voice) = voice {
        let music = tl
            .audio
            .iter()
            .filter(|t| !t.locked && !voice.contains(&t.id))
            .flat_map(|t| t.clips.iter().filter(|c| is_music(c)).map(|c| c.id))
            .collect();
        return (voice.to_vec(), music);
    }
    // Detached sound from a video, or voice lines MyCut spoke.
    let from_video = |t: &Track| {
        !t.clips.is_empty()
            && t.clips.iter().all(|c| match c.content {
                ClipContent::Media { media, .. } => project.media(media).is_some_and(|m| {
                    m.kind == MediaKind::Video || crate::voice::is_voice_file(&m.path)
                }),
                ClipContent::Text(_) => false,
            })
    };
    let mut voice = vec![tl.main.id];
    let mut music = Vec::new();
    for t in &tl.audio {
        if from_video(t) {
            voice.push(t.id);
        } else if !t.locked {
            music.extend(t.clips.iter().filter(|c| is_music(c)).map(|c| c.id));
        }
    }
    (voice, music)
}

/// Long enough to be a music bed rather than a sound effect.
fn is_music(clip: &Clip) -> bool {
    clip.duration >= MediaTime::from_secs(5)
}

/// Where someone is talking on the `voice` tracks, for ducking music.
pub fn speech_parts(
    project: &Project,
    voice: &[Id],
    q: Quiet,
    cancel: &AtomicBool,
    mut progress: impl FnMut(f64),
) -> Result<Vec<(MediaTime, MediaTime)>, ExportError> {
    let mut speech = project.clone();
    let tl = &mut speech.timeline;
    if !voice.contains(&tl.main.id) {
        tl.main.clips.clear();
    }
    tl.overlays.clear();
    tl.audio.retain(|t| voice.contains(&t.id));
    if tl.duration() <= MediaTime::ZERO {
        return Ok(Vec::new());
    }
    Ok(loud_spans(&levels(&speech, cancel, &mut progress)?, q))
}

/// Loudness of a project's sound every 20 ms.
fn levels(
    project: &Project,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(f64),
) -> Result<Levels, ExportError> {
    let plan = plan(project, Codec::H264)?;
    let helper = helper()?;
    let tag = format!("{}-{}", std::process::id(), fnv(b"levels"));
    let plan_path = std::env::temp_dir().join(format!("mycut-levels-{tag}.json"));
    let out_path = std::env::temp_dir().join(format!("mycut-levels-out-{tag}.json"));
    fs::write(
        &plan_path,
        serde_json::to_vec(&plan).map_err(std::io::Error::other)?,
    )?;
    let args = [
        OsStr::new("levels"),
        plan_path.as_os_str(),
        out_path.as_os_str(),
    ];
    let result = run_helper(&helper, &args, &out_path, cancel, progress)
        .and_then(|()| quiet::read_levels(&out_path));
    let _ = fs::remove_file(&plan_path);
    let _ = fs::remove_file(&out_path);
    result
}
