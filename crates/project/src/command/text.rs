//! Text clips, caption styles and adding captions.

use super::clips::insert;
use super::place::clip_mut;
use super::{Created, EditError, MAX_TEXT_CHARS};
use crate::model::{
    ClipContent, Id, MAX_OUTLINE, MAX_WORDS, Project, Rgba, TextStyle, Track, TrackKind, WordStyle,
};
use mycut_time::MediaTime;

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
    pub animate: Option<WordStyle>,
    pub highlight: Option<Rgba>,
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
        style.animate = self.animate.unwrap_or(style.animate);
        style.highlight = self.highlight.unwrap_or(style.highlight);
    }
}

/// One caption: its words and when it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptionLine {
    pub text: String,
    pub at: MediaTime,
    pub duration: MediaTime,
    /// When each word starts, from the line's start. Dropped unless there's
    /// one per word.
    pub words: Vec<MediaTime>,
}

/// Longest font name accepted.
const MAX_FONT_CHARS: usize = 100;

pub(super) fn add_captions(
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
        if line.words.len() > MAX_WORDS {
            return Err(EditError::BadValue("caption words"));
        }
        let mut words = TextStyle {
            text: text.to_owned(),
            words: line.words,
            ..style.clone()
        };
        if words.word_times().is_empty() {
            words.words.clear();
        }
        let content = ClipContent::Text(words);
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

pub(super) fn set_text(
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
        // Word times only survive an edit that keeps every word in place.
        if style.word_times().is_empty() {
            style.words.clear();
        }
    }
    change.apply(style);
    Ok(())
}

pub(super) fn style_captions(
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
