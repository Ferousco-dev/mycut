//! Timeline markers.

use super::{Command, Created, EditError};
use crate::model::{MAX_MARKERS, MAX_NOTE_CHARS, Marker, Project};
use mycut_time::MediaTime;

pub(super) fn edit_markers(
    project: &mut Project,
    command: Command,
    created: &mut Created,
) -> Result<(), EditError> {
    let check = |at: MediaTime, note: &str| {
        if at.is_negative() {
            return Err(EditError::BadValue("marker time"));
        }
        if note.chars().count() > MAX_NOTE_CHARS {
            return Err(EditError::BadValue("note (too long)"));
        }
        Ok(())
    };
    match command {
        Command::AddMarker { at, note } => {
            check(at, &note)?;
            if project.timeline.markers.len() >= MAX_MARKERS {
                return Err(EditError::BadValue("number of markers"));
            }
            let id = project.new_id();
            let markers = &mut project.timeline.markers;
            let index = markers.partition_point(|m| m.at <= at);
            markers.insert(index, Marker { id, at, note });
            created.push(id);
        }
        Command::SetMarker { marker, at, note } => {
            let markers = &mut project.timeline.markers;
            let index = markers
                .iter()
                .position(|m| m.id == marker)
                .ok_or(EditError::NotFound("marker"))?;
            let mut m = markers.remove(index);
            if let Some(at) = at {
                m.at = at;
            }
            if let Some(note) = note {
                m.note = note;
            }
            check(m.at, &m.note)?;
            let index = markers.partition_point(|n| n.at <= m.at);
            markers.insert(index, m);
        }
        Command::RemoveMarker { marker } => {
            let markers = &mut project.timeline.markers;
            let before = markers.len();
            markers.retain(|m| m.id != marker);
            if markers.len() == before {
                return Err(EditError::NotFound("marker"));
            }
        }
        _ => {}
    }
    Ok(())
}
