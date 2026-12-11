use super::*;
use serde_json::json;

#[test]
fn only_allowed_https_hosts_pass() {
    assert!(allowed("https://cdn.freesound.org/previews/1/2.mp3"));
    assert!(allowed("https://api.openverse.org/v1/audio/?q=x"));
    assert!(
        !allowed("http://cdn.freesound.org/a.mp3"),
        "plain http is refused"
    );
    assert!(!allowed("https://cdn.freesound.org.evil.example/a.mp3"));
    assert!(!allowed("https://evil.example/?https://cdn.freesound.org/"));
    assert!(!allowed("file:///etc/passwd"));
}

#[test]
fn searches_are_encoded() {
    assert_eq!(encode(" calm piano & rain "), "calm%20piano%20%26%20rain");
    assert_eq!(encode("café"), "caf%C3%A9");
}

#[test]
fn openverse_results_keep_only_playable_files_from_allowed_hosts() {
    let body = json!({"results": [
        {"id": "ed8f3329-f2de", "title": "At last, calm", "creator": "Tymphony", "license": "by-sa",
         "license_version": "3.0", "url": "https://prod-1.storage.jamendo.com/?trackid=1&format=mp32",
         "foreign_landing_url": "https://www.jamendo.com/track/1", "filetype": "mp32", "duration": 179_000,
         "attribution": "\"At last, calm\" by Tymphony is licensed under CC BY-SA 3.0."},
        {"id": "b", "title": "ogg file", "license": "cc0", "url": "https://upload.wikimedia.org/a.ogg",
         "filetype": "ogg", "attribution": "x"},
        {"id": "c", "title": "other host", "license": "cc0", "url": "https://evil.example/a.mp3",
         "filetype": "mp3", "attribution": "x"},
        {"id": "../../d", "title": "bad id", "license": "cc0", "url": "https://cdn.freesound.org/a.mp3",
         "filetype": "mp3", "attribution": "x"},
    ]});
    let found = openverse(body.to_string().as_bytes(), Shelf::Music);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].license, "CC BY-SA 3.0");
    assert_eq!(found[0].ext, "mp3");
    assert_eq!(found[0].seconds, Some(179.0));
    assert!(found[0].credit().is_valid());
}

#[test]
fn stickers_match_every_word_and_skip_skin_tones() {
    let index = json!([
        {"hexcode": "1F525", "annotation": "fire", "tags": "flame, hot", "openmoji_tags": "", "openmoji_author": "A", "skintone": ""},
        {"hexcode": "1F44D", "annotation": "thumbs up", "tags": "like", "openmoji_tags": "", "openmoji_author": "B", "skintone": ""},
        {"hexcode": "1F44D-1F3FB", "annotation": "thumbs up: light skin tone", "tags": "", "openmoji_tags": "", "openmoji_author": "B", "skintone": 1},
    ]);
    let bytes = index.to_string();
    let hot = stickers(bytes.as_bytes(), "hot flame", 1);
    assert_eq!(hot.len(), 1);
    assert_eq!(hot[0].file, format!("{OPENMOJI}/color/618x618/1F525.png"));
    assert!(allowed(&hot[0].file) && allowed(&hot[0].preview));
    assert_eq!(
        stickers(bytes.as_bytes(), "thumbs", 1).len(),
        1,
        "skin tone variants are left out"
    );
    assert_eq!(stickers(bytes.as_bytes(), "", 1).len(), 2);
}

#[test]
fn film_curves_read_the_grey_axis() {
    let mut cube = String::from("TITLE test\nLUT_3D_SIZE 2\n");
    for b in 0..2 {
        for g in 0..2 {
            for r in 0..2 {
                // A look that lifts blacks a little and keeps everything else.
                let lift = |v: i32| if v == 0 { 0.1 } else { 1.0 };
                let _ = writeln!(cube, "{} {} {}", lift(r), lift(g), lift(b));
            }
        }
    }
    let Some([r, g, b]) = curves(&cube) else {
        unreachable!("the table didn't read")
    };
    assert_eq!(r, vec![0.1, 1.0]);
    assert_eq!(g, r);
    assert_eq!(b, r);
    assert!(
        curves("LUT_3D_SIZE 2\n0 0 0\n").is_none(),
        "a short table is refused"
    );
}

#[test]
fn every_film_look_has_a_file_name_that_encodes_cleanly() {
    for look in FilmLook::ALL {
        assert!(
            Path::new(look.file())
                .extension()
                .is_some_and(|e| e == "cube")
        );
        assert_eq!(FilmLook::from_name(look.name()), Some(look));
        assert!(allowed(&format!("{FILMS}/{}", encode(look.file()))));
    }
}
