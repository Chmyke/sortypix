//! Finds the series of a folder as the application does, and judges them against the scenes of
//! `scripts/create-holiday.py`.
//!
//! `cargo run -p sortypix-app --release --example series_probe -- <folder> [truth.json]`
//!
//! Prints the time, the scenes, and with a truth file the pairs found (precision, recall), the
//! first neighbours left apart and the first ones joined wrongly. The files are only read. The
//! truth may hold `taken` (seconds) for photos that lost their EXIF date.
use sortypix_app::{
    catalog::PhysicalPhoto,
    engine::Engine,
    similar::{Found, Scout},
};
use std::{collections::HashMap, path::Path, sync::Arc, time::Instant};

fn name(photo: &PhysicalPhoto) -> String {
    let name = photo.members[0].file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().expect("a folder");
    let mut engine = Engine::default();
    engine
        .open_provisional(Path::new(&folder))
        .expect("open the folder");
    let truth: Option<serde_json::Value> = arguments.next().map(|path| {
        serde_json::from_slice(&std::fs::read(path).expect("read the truth")).expect("json")
    });
    let mut photos = engine.photos();
    for photo in &mut photos {
        let known = truth
            .as_ref()
            .and_then(|t| t[name(photo)]["taken"].as_i64());
        photo.capture_time =
            known.or_else(|| sortypix_app::metadata::capture_time(&photo.members[0]));
    }
    photos.sort_by_key(|photo| (photo.capture_time, photo.members[0].clone()));
    let start = Instant::now();
    let scout = Scout::start(Arc::new(|| {}));
    scout.look_at(photos.clone());
    let mut first = None;
    let found: Found = loop {
        std::thread::sleep(std::time::Duration::from_millis(5));
        if let Some(found) = scout.poll() {
            first.get_or_insert(start.elapsed());
            if found.done == found.total {
                break found;
            }
        }
    };
    let grouped: usize = found.series.iter().map(Vec::len).sum();
    println!(
        "{} photos, {} scenes, first answer {:.2} s, all {:.2} s",
        photos.len(),
        photos.len() - grouped + found.series.len(),
        first.unwrap_or_default().as_secs_f32(),
        start.elapsed().as_secs_f32()
    );
    let Some(truth) = truth else {
        return;
    };
    let scene = |photo: &PhysicalPhoto| truth[name(photo)]["scene"].as_str().unwrap_or("?");
    let mut of = HashMap::new();
    for (n, series) in found.series.iter().enumerate() {
        of.extend(series.iter().map(|id| (*id, n)));
    }
    let (mut wanted, mut predicted, mut right) = (0, 0, 0);
    let (mut missed, mut wrong) = (Vec::new(), Vec::new());
    for (i, a) in photos.iter().enumerate() {
        for (j, b) in photos.iter().enumerate().skip(i + 1) {
            let same = scene(a) == scene(b);
            let together = of.get(&a.id).is_some_and(|n| of.get(&b.id) == Some(n));
            wanted += usize::from(same);
            predicted += usize::from(together);
            right += usize::from(same && together);
            if same && !together && j == i + 1 {
                missed.push(format!("{} {}", name(a), name(b)));
            }
            if together && !same && j == i + 1 {
                wrong.push(format!("{} {}", name(a), name(b)));
            }
        }
    }
    println!(
        "precision {:.3} recall {:.3} ({wanted} pairs)\n{} neighbours left apart: {}\n{} joined wrongly: {}",
        right as f32 / predicted.max(1) as f32,
        right as f32 / wanted.max(1) as f32,
        missed.len(),
        missed[..missed.len().min(12)].join(", "),
        wrong.len(),
        wrong[..wrong.len().min(24)].join(", ")
    );
}
