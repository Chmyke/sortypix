use sortypix_app::{catalog::PhotoMetadata, engine::Engine};
use sortypix_core::Decision;
use std::fs;
#[test]
fn history_interleaves_rotation_moves_and_folder_changes() {
    let a = tempfile::tempdir().expect("a");
    let b = tempfile::tempdir().expect("b");
    fs::write(a.path().join("a.webp"), "a").expect("a");
    fs::write(b.path().join("b.jpg"), "b").expect("b");
    let mut e = Engine::default();
    e.open(a.path()).expect("open");
    let id = e.photos()[0].id;
    e.rotate(id, true).expect("rotate");
    e.decide(&[id], Decision::Keep).expect("keep");
    e.open(b.path()).expect("open b");
    let bid = e.photos()[0].id;
    e.decide(&[bid], Decision::Reject).expect("reject");
    e.undo().expect("undo b");
    e.undo().expect("undo a");
    e.open(a.path()).expect("reopen");
    assert_eq!(e.photos()[0].id, id);
    assert_eq!(e.turns(id), 1);
    e.undo().expect("rotation");
    assert_eq!(e.turns(id), 0);
    assert_eq!(e.undo_count(), 0);
    assert_eq!(fs::read(a.path().join("a.webp")).expect("a"), b"a");
}
#[test]
fn missing_folder_and_undo_conflict_do_not_lose_history() {
    let a = tempfile::tempdir().expect("a");
    fs::write(a.path().join("a.jpg"), "a").expect("a");
    let mut e = Engine::default();
    e.open(a.path()).expect("open");
    e.decide(&[e.photos()[0].id], Decision::Reject)
        .expect("reject");
    assert!(e.open(&a.path().join("gone")).is_err());
    fs::write(a.path().join("a.jpg"), "foreign").expect("foreign");
    assert!(e.undo().is_err());
    assert_eq!(e.undo_count(), 1);
    fs::remove_file(a.path().join("a.jpg")).expect("fixture removal");
    e.undo().expect("retry");
    assert_eq!(fs::read(a.path().join("a.jpg")).expect("a"), b"a");
}

#[test]
fn final_metadata_does_not_restore_a_photo_sorted_during_enrichment() {
    let dir = tempfile::tempdir().expect("folder");
    let first = dir.path().join("a.jpg");
    let second = dir.path().join("b.jpg");
    fs::write(&first, b"a").expect("first");
    fs::write(&second, b"b").expect("second");
    let mut engine = Engine::default();
    engine.open_provisional(dir.path()).expect("open");
    let opened = engine.photos();
    let first_id = opened[0].id;
    let metadata = vec![
        PhotoMetadata {
            key: opened[0].members[0].clone(),
            timestamp: 2,
            aspect_ratio: 0.5,
            capture_time: None,
        },
        PhotoMetadata {
            key: opened[1].members[0].clone(),
            timestamp: 1,
            aspect_ratio: 2.0,
            capture_time: Some(1),
        },
    ];

    engine.decide(&[first_id], Decision::Keep).expect("keep");
    engine.apply_metadata(metadata);

    let remaining = engine.photos();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].members[0], opened[1].members[0]);
    assert_eq!(remaining[0].aspect_ratio, 2.0);
    assert_eq!(remaining[0].capture_time, Some(1));
}

#[test]
fn a_photo_removed_by_another_program_leaves_without_an_error_loop() {
    let dir = tempfile::tempdir().expect("folder");
    for name in ["a.jpg", "b.jpg", "c.NEF", "c.jpg"] {
        fs::write(dir.path().join(name), name).expect("photo");
    }
    let mut engine = Engine::default();
    engine.open(dir.path()).expect("open");
    let photos = engine.photos();
    let id = |stem: &str| {
        photos
            .iter()
            .find(|p| p.members[0].file_stem().is_some_and(|s| s == stem))
            .expect("photo")
            .id
    };
    fs::remove_file(dir.path().join("a.jpg")).expect("other program");
    let error = engine.decide(&[id("a")], Decision::Keep).unwrap_err();
    assert!(error.contains("removed by another program"), "{error}");
    assert_eq!(engine.photos().len(), 2);
    assert_eq!(engine.undo_count(), 0);
    // A selection with a vanished photo still sorts the others, in one gesture.
    fs::remove_file(dir.path().join("b.jpg")).expect("other program");
    fs::remove_file(dir.path().join("c.NEF")).expect("raw only");
    assert!(
        engine
            .decide(&[id("b"), id("c")], Decision::Reject)
            .is_err()
    );
    assert!(engine.photos().is_empty());
    assert_eq!(engine.undo_count(), 1);
    assert_eq!(
        fs::read(dir.path().join("rejected/c.jpg")).expect("moved"),
        b"c.jpg"
    );
    engine.undo().expect("undo");
    assert!(dir.path().join("c.jpg").exists());
}

#[test]
fn an_ordinary_folder_is_not_read_only() {
    let dir = tempfile::tempdir().expect("folder");
    fs::write(dir.path().join("a.jpg"), "a").expect("photo");
    let mut engine = Engine::default();
    engine.open(dir.path()).expect("open");
    assert!(!engine.read_only());
}

#[cfg(target_os = "linux")]
#[test]
fn a_read_only_folder_shows_its_photos_and_refuses_gestures() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("folder");
    fs::write(dir.path().join("a.jpg"), "a").expect("photo");
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555)).expect("lock");
    let mut engine = Engine::default();
    engine.open(dir.path()).expect("open");
    // root ignores permissions: the check only holds for an ordinary user.
    if engine.read_only() {
        let error = engine
            .decide(&[engine.photos()[0].id], Decision::Keep)
            .unwrap_err();
        assert_eq!(error, sortypix_app::engine::read_only_message());
        assert_eq!(engine.photos().len(), 1);
    }
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).expect("unlock");
}

#[test]
fn undo_puts_the_photo_back_in_its_place_without_listing_the_folder_again() {
    let dir = tempfile::tempdir().expect("folder");
    let fixtures = std::env::var_os("SORTYPIX_FIXTURES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
        });
    // Three photos: b carries an EXIF date (2025), a and c only their file time (now).
    fs::write(dir.path().join("a.jpg"), "a").expect("a");
    fs::copy(fixtures.join("orientation-1.jpg"), dir.path().join("b.jpg")).expect("b");
    fs::write(dir.path().join("c.NEF"), "c").expect("c raw");
    fs::write(dir.path().join("c.jpg"), "c jpeg").expect("c jpeg");
    let mut engine = Engine::default();
    engine.open(dir.path()).expect("open");
    let before: Vec<_> = engine.photos().iter().map(|p| p.members.clone()).collect();
    let name =
        |p: &sortypix_app::catalog::PhysicalPhoto| p.members[0].file_name().unwrap().to_owned();
    assert_eq!(name(&engine.photos()[0]), "b.jpg", "oldest first");
    let ids: Vec<_> = engine.photos().iter().map(|p| p.id).collect();
    let (b, c) = (ids[0], ids[2]);
    engine.decide(&[b, c], Decision::Reject).expect("reject");
    assert_eq!(engine.photos().len(), 1);
    // A file another program adds meanwhile is not listed by an undo.
    fs::write(dir.path().join("new.jpg"), "new").expect("new");
    engine.undo().expect("undo");
    let after = engine.photos();
    assert_eq!(
        after.iter().map(|p| p.members.clone()).collect::<Vec<_>>(),
        before,
        "same photos in the same order, the pair kept together"
    );
    assert_eq!(after[0].id, b);
    assert_eq!(after[2].id, c);
    assert_eq!(
        after[0].capture_time,
        Some(1_748_781_000),
        "metadata read again"
    );
    assert!(engine.decide(&[b], Decision::Keep).is_ok(), "pending again");
}

fn names(engine: &Engine) -> Vec<String> {
    let mut names: Vec<_> = engine
        .photos()
        .iter()
        .map(|p| {
            p.members[0]
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn refresh_follows_the_folder_and_keeps_identities_turns_and_undo() {
    let dir = tempfile::tempdir().expect("folder");
    for name in ["a.jpg", "b.webp", "c.jpg"] {
        fs::write(dir.path().join(name), name).expect("photo");
    }
    let mut engine = Engine::default();
    engine.open(dir.path()).expect("open");
    let id = |engine: &Engine, name: &str| {
        engine
            .photos()
            .iter()
            .find(|p| p.members[0].ends_with(name))
            .expect("photo")
            .id
    };
    let (a, b) = (id(&engine, "a.jpg"), id(&engine, "b.webp"));
    engine.rotate(b, true).expect("rotate");
    engine.decide(&[a], Decision::Keep).expect("keep");

    // Nothing changed: nothing is read again.
    let same = engine.refresh().expect("refresh");
    assert_eq!((same.added, same.removed), (0, 0));
    assert!(same.read.is_empty());

    fs::write(dir.path().join("d.png"), "d").expect("new");
    fs::remove_file(dir.path().join("c.jpg")).expect("other program");
    let changes = engine.refresh().expect("refresh");
    assert_eq!((changes.added, changes.removed), (1, 1));
    assert_eq!(changes.read.len(), 1, "only the new photo is read");
    assert!(changes.read[0].ends_with("d.png"));
    assert_eq!(names(&engine), ["b.webp", "d.png"]);
    assert_eq!(id(&engine, "b.webp"), b);
    assert_eq!(engine.turns(b), 1);
    assert_eq!(engine.undo_count(), 2);

    engine.undo().expect("undo the sorting");
    assert_eq!(names(&engine), ["a.jpg", "b.webp", "d.png"]);
    engine
        .decide(&[id(&engine, "d.png")], Decision::Reject)
        .expect("the new photo is sorted like any other");
}

#[test]
fn refresh_reads_a_rewritten_file_again_and_pairs_a_raw_that_arrives() {
    let dir = tempfile::tempdir().expect("folder");
    fs::write(dir.path().join("a.jpg"), "half").expect("still being copied");
    fs::write(dir.path().join("b.JPG"), "jpeg").expect("jpeg");
    let mut engine = Engine::default();
    engine.open(dir.path()).expect("open");
    let before: Vec<_> = engine.photos().iter().map(|p| p.id).collect();
    fs::write(dir.path().join("a.jpg"), "the whole photo").expect("copied");
    fs::write(dir.path().join("b.NEF"), "raw").expect("raw");
    let changes = engine.refresh().expect("refresh");
    assert_eq!((changes.added, changes.removed), (0, 0));
    assert_eq!(changes.read.len(), 3, "{:?}", changes.read);
    let photos = engine.photos();
    assert!(photos.iter().all(|p| before.contains(&p.id)));
    assert!(photos.iter().any(|p| p.members.len() == 2));
    assert!(photos.iter().any(|p| p.bytes == 15));
}

#[test]
fn a_new_file_named_like_a_sorted_photo_is_a_new_photo() {
    for reopen in [false, true] {
        let dir = tempfile::tempdir().expect("folder");
        let path = dir.path().join("image_0001.webp");
        fs::write(&path, "first").expect("first");
        let mut engine = Engine::default();
        engine.open(dir.path()).expect("open");
        let first = engine.photos()[0].id;
        engine.rotate(first, true).expect("rotate");
        engine.decide(&[first], Decision::Keep).expect("keep");
        // A generator writes the same name again.
        fs::write(&path, "second").expect("second");
        if reopen {
            engine.open(dir.path()).expect("reopen");
        } else {
            assert_eq!(engine.refresh().expect("refresh").added, 1);
        }
        let second = engine.photos()[0].id;
        assert_ne!(second, first);
        assert_eq!(engine.turns(second), 0, "it was never turned");
        // Other new photos never share its identity.
        fs::write(dir.path().join("z.png"), "z").expect("z");
        engine.refresh().expect("refresh");
        let ids: std::collections::BTreeSet<_> = engine.photos().iter().map(|p| p.id).collect();
        assert_eq!(ids.len(), 2);
        assert!(!ids.contains(&first));
        engine.decide(&[second], Decision::Keep).expect("sortable");
        assert_eq!(
            fs::read(dir.path().join("keep/image_0001.webp")).expect("first"),
            b"first"
        );
        assert_eq!(
            fs::read(dir.path().join("keep/image_0001_1.webp")).expect("second"),
            b"second"
        );
        engine.undo().expect("undo");
        assert_eq!(fs::read(&path).expect("back"), b"second");
        assert_eq!(engine.photos().len(), 2);
    }
}

#[test]
fn refresh_of_an_unreachable_folder_keeps_the_photos_and_history() {
    let mut engine = Engine::default();
    assert!(engine.refresh().is_err(), "no folder is open");
    let parent = tempfile::tempdir().expect("parent");
    let folder = parent.path().join("card");
    fs::create_dir(&folder).expect("folder");
    for name in ["a.jpg", "b.jpg"] {
        fs::write(folder.join(name), name).expect("photo");
    }
    engine.open(&folder).expect("open");
    engine
        .decide(&[engine.photos()[0].id], Decision::Keep)
        .expect("keep");
    let away = parent.path().join("unplugged");
    fs::rename(&folder, &away).expect("unplug");
    assert!(engine.refresh().is_err());
    assert_eq!(engine.photos().len(), 1);
    assert_eq!(engine.undo_count(), 1);
    fs::rename(&away, &folder).expect("plug again");
    fs::write(folder.join("c.jpg"), "c").expect("new");
    assert_eq!(engine.refresh().expect("refresh").added, 1);
    engine.undo().expect("undo");
    assert_eq!(engine.photos().len(), 3);
}

#[test]
fn a_refresh_while_the_metadata_is_read_keeps_the_new_photo_in_its_place() {
    let dir = tempfile::tempdir().expect("folder");
    let old = dir.path().join("z.jpg");
    fs::write(&old, "z").expect("z");
    let mut engine = Engine::default();
    engine.open_provisional(dir.path()).expect("open");
    let pending = engine.photos();
    fs::write(dir.path().join("a.jpg"), "a").expect("new");
    assert_eq!(engine.refresh().expect("refresh").added, 1);
    // The pass started at the opening ends now: it knows nothing of the new photo.
    engine.apply_metadata(vec![PhotoMetadata {
        key: pending[0].members[0].clone(),
        timestamp: 1,
        aspect_ratio: 1.5,
        capture_time: Some(1),
    }]);
    let order: Vec<_> = engine
        .photos()
        .iter()
        .map(|p| p.members[0].file_name().unwrap().to_owned())
        .collect();
    assert_eq!(order, ["z.jpg", "a.jpg"], "oldest first");
}

/// A photo whose format is never written turns on screen only; a JPEG turns on disk, its
/// proportions follow, and the undo puts the file back, modification time included.
#[test]
fn a_jpeg_turns_on_disk_and_the_undo_turns_it_back() {
    let dir = tempfile::tempdir().expect("folder");
    let path = dir.path().join("wide.jpg");
    image::RgbImage::new(8, 4).save(&path).expect("jpeg");
    fs::write(dir.path().join("raw.nef"), "raw").expect("raw");
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    let mut engine = Engine::default();
    engine.open(dir.path()).expect("open");
    let photo = |engine: &Engine, name: &str| {
        engine
            .photos()
            .into_iter()
            .find(|p| p.members[0].ends_with(name))
            .expect("photo")
    };
    let wide = photo(&engine, "wide.jpg");
    assert_eq!(wide.aspect_ratio, 2.);
    engine.rotate(wide.id, true).expect("turn");
    assert_eq!(sortypix_app::metadata::orientation(&path), 6);
    assert_eq!(photo(&engine, "wide.jpg").aspect_ratio, 0.5);
    assert_eq!(engine.turns(wide.id), 0, "the file carries the turn");
    let changed = engine.take_changed();
    assert!(changed.len() == 1 && changed[0].ends_with("wide.jpg"));
    assert_ne!(fs::metadata(&path).unwrap().modified().unwrap(), modified);
    let raw = photo(&engine, "raw.nef").id;
    engine.rotate(raw, false).expect("turn on screen");
    assert_eq!(engine.turns(raw), 3);
    assert_eq!(fs::read(dir.path().join("raw.nef")).unwrap(), b"raw");
    engine.undo().expect("undo screen turn");
    engine.undo().expect("undo file turn");
    assert_eq!(sortypix_app::metadata::orientation(&path), 1);
    assert_eq!(photo(&engine, "wide.jpg").aspect_ratio, 2.);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified);
    assert_eq!(engine.undo_count(), 0);
}
