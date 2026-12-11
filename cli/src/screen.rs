//! `mycut screen`: the app in front as a numbered text map, and acting on
//! it like a person on a screen recording.

use clap::Subcommand;
use mycut_media::{ScreenAction, Spot};
use serde_json::{Value, json};

use crate::Failure;

#[derive(Subcommand, Debug)]
pub(crate) enum ScreenAct {
    /// Glide the pointer to a thing (its number) or a point (x,y) and rest there.
    Point {
        at: String,
        /// Seconds to rest afterwards.
        #[arg(long, default_value_t = 0.6)]
        rest: f64,
    },
    /// Glide there and circle it, to show the viewer where to look.
    Circle {
        at: String,
        #[arg(long, default_value_t = 0.4)]
        rest: f64,
    },
    /// Glide there and click.
    Click {
        at: String,
        #[arg(long)]
        double: bool,
        #[arg(long)]
        right: bool,
        #[arg(long, default_value_t = 0.5)]
        rest: f64,
    },
    /// Press on one thing, carry it to another and let go (like dragging a
    /// folder onto an app).
    Drag {
        from: String,
        to: String,
        #[arg(long, default_value_t = 0.6)]
        rest: f64,
    },
    /// Type text at a person's pace into whatever has focus.
    Type {
        text: String,
        #[arg(long, default_value_t = 0.4)]
        rest: f64,
    },
    /// Press keys, like cmd+s or return.
    Key {
        keys: String,
        #[arg(long, default_value_t = 0.4)]
        rest: f64,
    },
    /// Scroll smoothly at a spot; lines down, or up when negative.
    Scroll {
        at: String,
        #[arg(allow_hyphen_values = true, default_value_t = 5)]
        lines: i32,
        #[arg(long, default_value_t = 0.4)]
        rest: f64,
    },
}

fn spot(text: &str) -> Result<Spot, Failure> {
    Spot::parse(text).ok_or_else(|| {
        Failure::Usage(
            "Give a number from the screen map, like 12, or a point like 640,400.".into(),
        )
    })
}

pub(crate) fn screen(app: Option<&str>, act: Option<ScreenAct>) -> Result<Value, Failure> {
    let Some(act) = act else {
        let map = mycut_media::read_screen(app).map_err(Failure::Export)?;
        return Ok(Value::String(mycut_media::screen_markdown(&map)));
    };
    let (action, rest) = match act {
        ScreenAct::Point { at, rest } => (ScreenAction::Point(spot(&at)?), rest),
        ScreenAct::Circle { at, rest } => (ScreenAction::Circle(spot(&at)?), rest),
        ScreenAct::Click {
            at,
            double,
            right,
            rest,
        } => (
            ScreenAction::Click {
                at: spot(&at)?,
                clicks: if double { 2 } else { 1 },
                right,
            },
            rest,
        ),
        ScreenAct::Drag { from, to, rest } => (
            ScreenAction::Drag {
                from: spot(&from)?,
                to: spot(&to)?,
            },
            rest,
        ),
        ScreenAct::Type { text, rest } => (ScreenAction::Type(text), rest),
        ScreenAct::Key { keys, rest } => (ScreenAction::Key(keys), rest),
        ScreenAct::Scroll { at, lines, rest } => (
            ScreenAction::Scroll {
                at: spot(&at)?,
                lines,
            },
            rest,
        ),
    };
    mycut_media::act(&action, rest).map_err(Failure::Export)?;
    Ok(json!({ "done": true, "next": "Read the screen again if it changed: mycut screen" }))
}
