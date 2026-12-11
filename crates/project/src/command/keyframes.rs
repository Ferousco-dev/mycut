//! Adding, removing and clearing keyframes.

use super::place::editable_clip;
use super::{Command, EditError};
use crate::keys::{Key, Keys};
use crate::model::Project;
use mycut_time::MediaTime;

/// Adds, removes or clears keyframes.
pub(super) fn edit_keys(project: &mut Project, command: &Command) -> Result<(), EditError> {
    match *command {
        Command::SetKey {
            clip,
            prop,
            at,
            value,
            ease,
        } => {
            if !prop.allows(value) {
                return Err(EditError::BadValue(prop.name()));
            }
            let c = editable_clip(project, clip)?;
            if at < c.start || at > c.end() {
                return Err(EditError::OutOfRange);
            }
            let source = c.source_at(at);
            c.keys.set(
                prop,
                Key {
                    at: source,
                    value,
                    ease,
                },
            );
            if c.keys.get(prop).len() > crate::keys::MAX_KEYS {
                return Err(EditError::BadValue("number of keyframes"));
            }
        }
        Command::RemoveKey { clip, prop, at } => {
            let c = editable_clip(project, clip)?;
            let source = c.source_at(at);
            let near = MediaTime::from_millis(20);
            let list = c.keys.get_mut(prop);
            let i = list
                .iter()
                .position(|k| k.at.max(source) - k.at.min(source) <= near)
                .ok_or(EditError::NotFound("keyframe"))?;
            list.remove(i);
        }
        Command::ClearKeys { clip, prop } => {
            let c = editable_clip(project, clip)?;
            match prop {
                Some(p) => c.keys.get_mut(p).clear(),
                None => c.keys = Keys::default(),
            }
        }
        _ => {}
    }
    Ok(())
}
