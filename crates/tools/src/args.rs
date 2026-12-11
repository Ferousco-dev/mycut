//! Checked access to a tool's JSON arguments.

use mycut_project::Id;
use mycut_time::{FrameRate, MediaTime};
use serde_json::{Map, Value};

use crate::ToolError;

/// A tool's arguments: a JSON object, read with the project's frame rate
/// so times like `"1:02:15"` (frames) parse correctly.
#[derive(Debug)]
pub struct Args<'a> {
    map: Option<&'a Map<String, Value>>,
    rate: FrameRate,
}

impl<'a> Args<'a> {
    pub fn new(value: &'a Value, rate: FrameRate) -> Result<Self, ToolError> {
        let map = match value {
            Value::Null => None,
            Value::Object(map) => Some(map),
            _ => {
                return Err(ToolError::BadArg {
                    name: "arguments",
                    expected: "an object like {\"clip\": 3}",
                });
            }
        };
        Ok(Self { map, rate })
    }

    fn get(&self, name: &str) -> Option<&'a Value> {
        self.map.and_then(|m| m.get(name)).filter(|v| !v.is_null())
    }

    pub fn text(&self, name: &'static str) -> Result<&'a str, ToolError> {
        match self.get(name) {
            None => Err(ToolError::MissingArg(name)),
            Some(Value::String(s)) => Ok(s),
            Some(_) => Err(ToolError::BadArg {
                name,
                expected: "text",
            }),
        }
    }

    /// The value as given, for arguments with their own shape.
    pub fn raw(&self, name: &'static str) -> Option<&'a Value> {
        self.get(name)
    }

    pub fn opt_text(&self, name: &'static str) -> Result<Option<&'a str>, ToolError> {
        match self.get(name) {
            None => Ok(None),
            Some(_) => self.text(name).map(Some),
        }
    }

    pub fn opt_choice(
        &self,
        name: &'static str,
        options: &[&'static str],
    ) -> Result<Option<&'static str>, ToolError> {
        match self.get(name) {
            None => Ok(None),
            Some(_) => self.choice(name, options).map(Some),
        }
    }

    pub fn choice(
        &self,
        name: &'static str,
        options: &[&'static str],
    ) -> Result<&'static str, ToolError> {
        let text = self.text(name)?;
        options
            .iter()
            .find(|o| o.eq_ignore_ascii_case(text))
            .copied()
            .ok_or(ToolError::BadArg {
                name,
                expected: "one of the listed choices",
            })
    }

    pub fn opt_id(&self, name: &'static str) -> Result<Option<Id>, ToolError> {
        self.get(name).map(|v| to_id(name, v)).transpose()
    }

    pub fn id(&self, name: &'static str) -> Result<Id, ToolError> {
        self.opt_id(name)?.ok_or(ToolError::MissingArg(name))
    }

    /// One id or a list of them.
    pub fn ids(&self, name: &'static str) -> Result<Vec<Id>, ToolError> {
        match self.get(name) {
            None => Err(ToolError::MissingArg(name)),
            Some(Value::Array(items)) if !items.is_empty() && items.len() <= 10_000 => {
                items.iter().map(|v| to_id(name, v)).collect()
            }
            Some(Value::Array(_)) => Err(ToolError::BadArg {
                name,
                expected: "a list of 1 to 10,000 ids",
            }),
            Some(v) => Ok(vec![to_id(name, v)?]),
        }
    }

    /// A number of seconds, or text like `"12s"`, `"1:20"` or `"00:01:20:15"`.
    pub fn opt_time(&self, name: &'static str) -> Result<Option<MediaTime>, ToolError> {
        let bad = ToolError::BadArg {
            name,
            expected: "a time, like 12, \"12.5s\" or \"1:20\"",
        };
        match self.get(name) {
            None => Ok(None),
            Some(Value::Number(n)) => n
                .as_f64()
                .and_then(MediaTime::from_secs_f64)
                .map(Some)
                .ok_or(bad),
            Some(Value::String(s)) => MediaTime::parse(s, self.rate).map(Some).map_err(|_| bad),
            Some(_) => Err(bad),
        }
    }

    pub fn time(&self, name: &'static str) -> Result<MediaTime, ToolError> {
        self.opt_time(name)?.ok_or(ToolError::MissingArg(name))
    }

    /// Stretches of time: `[[2, 4], ["10s", "15s"]]`, or text like
    /// `"2-4, 10s-15s"`. Sorted by start.
    pub fn ranges(&self, name: &'static str) -> Result<Vec<(MediaTime, MediaTime)>, ToolError> {
        let bad = || ToolError::BadArg {
            name,
            expected: "times like \"2s-4s, 10s-15s\"",
        };
        let one = |v: &Value| -> Result<MediaTime, ToolError> {
            match v {
                Value::Number(n) => n
                    .as_f64()
                    .and_then(MediaTime::from_secs_f64)
                    .ok_or_else(bad),
                Value::String(s) => MediaTime::parse(s.trim(), self.rate).map_err(|_| bad()),
                _ => Err(bad()),
            }
        };
        let mut out = Vec::new();
        match self.get(name) {
            None => return Err(ToolError::MissingArg(name)),
            Some(Value::Array(items)) => {
                for item in items {
                    match item.as_array().map(Vec::as_slice) {
                        Some([a, b]) => out.push((one(a)?, one(b)?)),
                        _ => return Err(bad()),
                    }
                }
            }
            Some(Value::String(text)) => {
                for part in text.split(',').filter(|p| !p.trim().is_empty()) {
                    let (a, b) = part.split_once('-').ok_or_else(bad)?;
                    out.push((
                        one(&Value::String(a.into()))?,
                        one(&Value::String(b.into()))?,
                    ));
                }
            }
            Some(_) => return Err(bad()),
        }
        if out.is_empty() || out.len() > 5000 {
            return Err(bad());
        }
        out.sort();
        Ok(out)
    }

    #[allow(clippy::cast_possible_truncation)]
    pub fn opt_num(&self, name: &'static str) -> Result<Option<f32>, ToolError> {
        match self.get(name) {
            None => Ok(None),
            Some(Value::Number(n)) => match n.as_f64() {
                Some(f) if f.is_finite() && f.abs() < 1e6 => Ok(Some(f as f32)),
                _ => Err(ToolError::BadArg {
                    name,
                    expected: "a reasonable number",
                }),
            },
            Some(_) => Err(ToolError::BadArg {
                name,
                expected: "a number",
            }),
        }
    }

    pub fn opt_bool(&self, name: &'static str) -> Result<Option<bool>, ToolError> {
        match self.get(name) {
            None => Ok(None),
            Some(Value::Bool(b)) => Ok(Some(*b)),
            Some(_) => Err(ToolError::BadArg {
                name,
                expected: "true or false",
            }),
        }
    }
}

fn to_id(name: &'static str, value: &Value) -> Result<Id, ToolError> {
    value.as_u64().map(Id).ok_or(ToolError::BadArg {
        name,
        expected: "an id number",
    })
}
