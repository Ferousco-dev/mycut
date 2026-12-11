use super::*;
use crate::follow::{Point, focuses, plan};

/// The cursor sits at (x, y) from `from` to `to` seconds, 30 times a second.
fn stay(points: &mut Vec<Point>, from: f64, to: f64, x: f64, y: f64, down: bool) {
    let mut t = from;
    while t <= to {
        points.push(Point { t, x, y, down });
        t += 1.0 / 30.0;
    }
}

#[test]
fn the_cursor_holding_still_or_clicking_makes_a_spot() {
    let mut pts = Vec::new();
    stay(&mut pts, 0.0, 2.5, 0.2, 0.3, false); // typing in one spot: a spot
    stay(&mut pts, 2.6, 3.0, 0.9, 0.9, false); // passing through: none
    stay(&mut pts, 3.1, 3.9, 0.7, 0.2, true); // a quick click: a spot
    let found = focuses(&pts);
    assert_eq!(found.len(), 2);
    assert!((found[0].x - 0.2).abs() < 0.01 && found[0].to > 2.4);
    assert!((found[1].x - 0.7).abs() < 0.01 && found[1].from > 3.0);
}

#[test]
fn zooms_stay_inside_the_picture_and_pan_between_close_spots() {
    let mut pts = Vec::new();
    stay(&mut pts, 1.0, 3.0, 0.05, 0.05, false);
    stay(&mut pts, 3.5, 6.0, 0.6, 0.5, false);
    let keys = plan(&focuses(&pts), 2.0, 0.0, 10.0);
    // Corner spot: pushed as far as it can go without showing an edge.
    assert!(
        keys.iter().any(|k| (k.1 - 2.0).abs() < 1e-9
            && (k.2 - 1.0).abs() < 1e-9
            && (k.3 + 1.0).abs() < 1e-9)
    );
    // Close in time: no zoom-out between them, one at the very end.
    let outs: Vec<f64> = keys
        .iter()
        .filter(|k| (k.1 - 1.0).abs() < 1e-9)
        .map(|k| k.0)
        .collect();
    assert_eq!(outs.len(), 2, "zoom in once and out once: {keys:?}");
    assert!(keys.windows(2).all(|w| w[0].0 < w[1].0), "in time order");
}

#[test]
fn follow_reads_the_cursor_path_beside_the_recording() {
    let dir = std::env::temp_dir().join(format!("mycut-follow-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let movie = dir.join("Recording.mov");
    let mut pts = Vec::new();
    stay(&mut pts, 0.0, 3.0, 0.3, 0.4, true);
    let rows: Vec<[f64; 4]> = pts
        .iter()
        .map(|p| [p.t, p.x, p.y, if p.down { 1.0 } else { 0.0 }])
        .collect();
    let _ = std::fs::write(
        dir.join("Recording.cursor.json"),
        json!({ "fps": 30, "width": 100, "height": 100, "points": rows }).to_string(),
    );
    // After another clip, so timeline and recording times differ.
    let mut e = editor_with_video();
    let video = first_id(&go(
        &mut e,
        "media.import",
        json!({"path": movie, "kind": "video", "length": "6s"}),
    ));
    let clip = first_id(&go(
        &mut e,
        "clip.add",
        json!({"media": video, "at": "10s", "length": "6s"}),
    ));
    go(&mut e, "clip.follow", json!({"clip": clip}));
    let c = &e.project().timeline.main.clips[1];
    assert!(c.keys.scale.len() >= 3 && c.keys.x.len() == c.keys.scale.len());
    let peak = c
        .keys
        .value(Prop::Scale, MediaTime::from_secs(2))
        .unwrap_or(0.0);
    assert!(
        (peak - 1.8).abs() < 0.01,
        "zoomed in while the cursor works: {peak}"
    );
    // Without a cursor file it says what's needed.
    let other = first_id(&go(
        &mut e,
        "media.import",
        json!({"path": dir.join("other.mov"), "kind": "video", "length": "6s"}),
    ));
    let c2 = first_id(&go(
        &mut e,
        "clip.add",
        json!({"media": other, "at": "16s", "length": "6s"}),
    ));
    assert!(run(&mut e, "clip.follow", &json!({"clip": c2}), Author::Cli).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_spot_at_the_very_start_still_zooms_in_smoothly() {
    let mut pts = Vec::new();
    stay(&mut pts, 0.0, 4.0, 0.5, 0.5, false);
    let keys = plan(&focuses(&pts), 1.8, 0.0, 4.0);
    assert!((keys[0].1 - 1.0).abs() < 1e-9 && keys[0].0.abs() < 1e-9);
    assert!(keys[1].0 >= 0.59, "the zoom takes its time: {keys:?}");
}

#[test]
fn the_zoom_centres_where_the_cursor_rests_not_on_the_way_in() {
    let mut pts = Vec::new();
    // Glides in from the left over 0.4 s, then rests at (0.5, 0.5).
    for n in 0..12 {
        let k = f64::from(n) / 12.0;
        pts.push(Point {
            t: k * 0.4,
            x: 0.3 + 0.2 * k,
            y: 0.5,
            down: false,
        });
    }
    stay(&mut pts, 0.4, 3.0, 0.5, 0.5, false);
    let found = focuses(&pts);
    assert_eq!(found.len(), 1);
    assert!(
        (found[0].x - 0.5).abs() < 0.03,
        "centred on the rest: {:?}",
        found[0]
    );
}
