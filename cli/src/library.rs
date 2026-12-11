//! `mycut library`: open-licence media from the web.

use std::path::PathBuf;

use mycut_project::Author;
use serde_json::{Value, json};

use crate::Failure;
use crate::Lib;
use crate::project::run_tool;

pub(crate) fn shelf(name: &str) -> Result<mycut_library::Shelf, Failure> {
    match name {
        "music" => Ok(mycut_library::Shelf::Music),
        "effects" | "sound" | "sfx" => Ok(mycut_library::Shelf::Effects),
        "stickers" => Ok(mycut_library::Shelf::Stickers),
        _ => Err(Failure::Usage(
            "The shelf is music, effects or stickers.".into(),
        )),
    }
}

pub(crate) fn library(cmd: Lib) -> Result<Value, Failure> {
    match cmd {
        Lib::Search {
            shelf: name,
            query,
            page,
        } => {
            let found = mycut_library::search(shelf(&name)?, &query.join(" "), page)
                .map_err(Failure::Library)?;
            Ok(json!(found))
        }
        Lib::Add {
            file: path,
            shelf: name,
            query,
            pick,
            page,
            agent,
        } => {
            let found = mycut_library::search(shelf(&name)?, &query.join(" "), page)
                .map_err(Failure::Library)?;
            let item = pick
                .checked_sub(1)
                .and_then(|i| found.get(i))
                .ok_or_else(|| {
                    Failure::Usage(format!(
                        "There are {} results; pick one of them.",
                        found.len()
                    ))
                })?;
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .ok_or_else(|| Failure::Usage("HOME is not set.".into()))?;
            let cancel = std::sync::atomic::AtomicBool::new(false);
            eprintln!("downloading {}", item.title);
            let saved = mycut_library::download(item, &home.join("Movies/MyCut/Library"), &cancel)
                .map_err(Failure::Library)?;
            let credit = item.credit();
            let mut args = json!({
                "path": saved.display().to_string(),
                "kind": if item.ext == "png" { "image" } else { "audio" },
                "credit_line": credit.line, "credit_license": credit.license,
                "credit_title": credit.title, "credit_creator": credit.creator, "credit_url": credit.url,
            });
            if let Some(s) = item.seconds {
                args["length"] = json!(format!("{s}s"));
            }
            run_tool(
                &path,
                "media.import",
                &args,
                agent.map_or(Author::Cli, Author::Agent),
            )
        }
        Lib::Looks => Ok(json!(
            mycut_project::FilmLook::ALL
                .iter()
                .map(|l| l.name())
                .collect::<Vec<_>>()
        )),
        Lib::Look { name } => {
            let look = mycut_project::FilmLook::from_name(&name).ok_or_else(|| {
                Failure::Usage("Run `mycut library looks` to see the names.".into())
            })?;
            let path = mycut_library::ensure_film(look).map_err(Failure::Library)?;
            Ok(json!({ "ready": path.display().to_string() }))
        }
    }
}
