//! Commands that run Apple's media engine: export, captions, pauses,
//! ducking, reversing and your own sounds.

use std::path::{Path, PathBuf};

use mycut_project::{Author, Id, file};
use serde_json::{Value, json};

use crate::Failure;
use crate::project::run_tool;

pub(crate) fn captions(path: &Path, whisper: bool, author: Author) -> Result<Value, Failure> {
    let project = file::open(path).map_err(Failure::File)?;
    let cancel = std::sync::atomic::AtomicBool::new(false);
    eprintln!("listening to the sound on this Mac");
    let words = if whisper {
        mycut_media::transcribe_whisper(&project, &cancel, |_| {})
    } else {
        mycut_media::transcribe(&project, &cancel, |_| {})
    }
    .map_err(Failure::Export)?;
    let s = &project.settings;
    let lines = mycut_media::lines(&words, if s.width < s.height { 28 } else { 42 });
    if lines.is_empty() {
        return Err(Failure::Usage(
            "No speech was heard on the timeline.".into(),
        ));
    }
    run_tool(path, "captions.add", &json!({ "lines": lines }), author)
}

pub(crate) fn quiet(
    path: &Path,
    q: mycut_media::Quiet,
    dry: bool,
    author: Author,
) -> Result<Value, Failure> {
    if !q.is_valid() {
        return Err(Failure::Usage(
            "Use --floor from -80 to -10, --min from 0.2 to 10 and --pad from 0 to 1.".into(),
        ));
    }
    let project = file::open(path).map_err(Failure::File)?;
    let cancel = std::sync::atomic::AtomicBool::new(false);
    eprintln!("listening for pauses on this Mac");
    let spans = mycut_media::quiet_parts(&project, q, &cancel, |_| {}).map_err(Failure::Export)?;
    let total: f64 = spans
        .iter()
        .map(|(a, b)| (*b - *a).as_secs_f64())
        .sum::<f64>()
        + 0.0;
    let list: Vec<[f64; 2]> = spans
        .iter()
        .map(|(a, b)| [round2(a.as_secs_f64()), round2(b.as_secs_f64())])
        .collect();
    if spans.is_empty() || dry {
        return Ok(json!({ "pauses": list, "seconds": round2(total) }));
    }
    let mut out = run_tool(path, "time.remove", &json!({ "ranges": list }), author)?;
    out["pauses"] = json!(list.len());
    out["seconds"] = json!(round2(total));
    Ok(out)
}

/// Folder beside a project for files the editor makes from its footage.
pub(crate) fn renders_dir(project: &Path) -> PathBuf {
    project
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("MyCut renders")
}

pub(crate) fn sounds(words: &[String]) -> Result<Value, Failure> {
    let dir = mycut_media::sounds_folder().map_err(Failure::Export)?;
    let found = mycut_media::find_sounds(&dir, words).map_err(Failure::Export)?;
    let note = if found.is_empty() {
        "Nothing matches. Ask the owner to add the sound to this folder."
    } else if found.len() == mycut_media::MAX_RESULTS {
        "Showing the first 50. Add words to narrow it down."
    } else {
        ""
    };
    Ok(json!({ "folder": dir, "sounds": found, "note": note }))
}

pub(crate) fn duck(
    path: &Path,
    amount: f32,
    voice: Option<Vec<u64>>,
    author: Author,
) -> Result<Value, Failure> {
    let project = file::open(path).map_err(Failure::File)?;
    let named: Option<Vec<Id>> = voice.map(|v| v.into_iter().map(Id).collect());
    if let Some(named) = &named
        && let Some(bad) = named.iter().find(|id| {
            project.timeline.main.id != **id && !project.timeline.audio.iter().any(|t| t.id == **id)
        })
    {
        return Err(Failure::Usage(format!(
            "Track {} isn't the main track or a sound track.",
            bad.0
        )));
    }
    let (voice, music) = mycut_media::voice_and_music(&project, named.as_deref());
    if music.is_empty() {
        return Err(Failure::Usage(
            "There's no music on a sound track to lower.".into(),
        ));
    }
    let cancel = std::sync::atomic::AtomicBool::new(false);
    eprintln!("listening for speech on this Mac");
    let quiet = mycut_media::Quiet {
        floor_db: -35.0,
        min_secs: 0.4,
        pad_secs: 0.1,
    };
    let talk = mycut_media::speech_parts(&project, &voice, quiet, &cancel, |_| {})
        .map_err(Failure::Export)?;
    if talk.is_empty() {
        return Ok(json!({ "talk": 0, "note": "No speech found, so nothing was lowered." }));
    }
    let ranges: Vec<[f64; 2]> = talk
        .iter()
        .map(|(a, b)| [a.as_secs_f64(), b.as_secs_f64()])
        .collect();
    let ids: Vec<u64> = music.iter().map(|id| id.0).collect();
    let mut out = run_tool(
        path,
        "audio.duck",
        &json!({ "clips": ids, "ranges": ranges, "amount": amount }),
        author,
    )?;
    out["talk"] = json!(talk.len());
    Ok(out)
}

pub(crate) fn reverse(path: &Path, clip: u64, author: Author) -> Result<Value, Failure> {
    let project = file::open(path).map_err(Failure::File)?;
    let cancel = std::sync::atomic::AtomicBool::new(false);
    eprintln!("reversing on this Mac");
    let (copy, length) = mycut_media::reverse_copy(
        &project,
        mycut_project::Id(clip),
        &renders_dir(path),
        &cancel,
        |_| {},
    )
    .map_err(Failure::Export)?;
    let args =
        json!({ "clip": clip, "path": copy.display().to_string(), "length": length.as_secs_f64() });
    run_tool(path, "clip.use_reversed", &args, author)
}

pub(crate) fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

pub(crate) fn export(
    path: &Path,
    out: Option<PathBuf>,
    hevc: bool,
    loudness: Option<f64>,
) -> Result<Value, Failure> {
    let project = file::open(path).map_err(Failure::File)?;
    let out = if let Some(p) = out {
        p
    } else {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| Failure::Usage("Give a place to save it with --out.".into()))?;
        let dir = home.join("Movies/MyCut");
        std::fs::create_dir_all(&dir)
            .map_err(|e| Failure::Export(mycut_media::ExportError::Io(e)))?;
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Export");
        mycut_media::free_path(&dir.join(format!("{name}.mp4")))
    };
    let codec = if hevc {
        mycut_media::Codec::Hevc
    } else {
        mycut_media::Codec::H264
    };
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let mut shown = -1;
    mycut_media::export(&project, &out, codec, loudness, &cancel, |p| {
        // Whole tens only, so a long export doesn't flood the terminal.
        #[allow(clippy::cast_possible_truncation)]
        let tens = (p * 10.0) as i32;
        if tens != shown {
            shown = tens;
            eprintln!("exporting {}%", tens * 10);
        }
    })
    .map_err(Failure::Export)?;
    Ok(json!({ "exported": out.display().to_string() }))
}

/// Makes a version of the export at `made["exported"]` for each place.
pub(crate) fn publish(mut made: Value, places: &[String]) -> Result<Value, Failure> {
    if places.is_empty() {
        return Ok(made);
    }
    let platforms = places
        .iter()
        .map(|p| {
            mycut_media::Platform::parse(p).ok_or_else(|| {
                Failure::Usage(format!(
                    "{p} isn't a place MyCut knows. Use whatsapp, twitter or tiktok."
                ))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let master = PathBuf::from(made["exported"].as_str().unwrap_or_default());
    let seconds = mycut_media::lengths(std::iter::once(master.as_path()))
        .map_err(Failure::Export)?
        .first()
        .copied()
        .flatten()
        .unwrap_or(0.0);
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let mut versions = serde_json::Map::new();
    for p in platforms {
        let stem = master
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Export");
        let out =
            mycut_media::free_path(&master.with_file_name(format!("{stem} {}.mp4", p.name())));
        eprintln!("making the {} version", p.name());
        let e = mycut_media::encode_for(&master, &out, p, seconds, &cancel, |_| {})
            .map_err(Failure::Export)?;
        let mb = std::fs::metadata(&out).map_or(0.0, |m| {
            #[allow(clippy::cast_precision_loss)]
            let bytes = m.len() as f64;
            (bytes / 1_000_000.0 * 10.0).round() / 10.0
        });
        let mut note = Vec::new();
        if seconds > p.longest() {
            note.push(format!(
                "It's longer than {}s, the most {} takes.",
                p.longest(),
                p.name()
            ));
        }
        if e.video_kbps <= mycut_media::LOWEST_KBPS {
            note.push("It's long for WhatsApp, so text may look soft. Send it as a document to keep it sharp.".to_owned());
        }
        versions.insert(
            p.name().to_owned(),
            json!({ "file": out, "megabytes": mb, "size": format!("{}x{}", e.width, e.height), "note": note.join(" ") }),
        );
    }
    made["versions"] = Value::Object(versions);
    Ok(made)
}
