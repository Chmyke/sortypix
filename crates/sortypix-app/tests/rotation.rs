//! Turning files on disk: lossless, readable by the decoders, and reversible.
use sortypix_app::{decode, metadata::orientation, rotation};
use std::{fs, path::Path};

fn fixtures() -> std::path::PathBuf {
    std::env::var_os("SORTYPIX_FIXTURES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
        })
}

/// Width and height as Sortypix shows the file.
fn shown(path: &Path) -> (u32, u32) {
    let image = decode::decode(path, None).expect("decodes");
    (image.width, image.height)
}

#[test]
fn camera_jpegs_change_only_their_orientation() {
    let dir = tempfile::tempdir().unwrap();
    for start in 1..=8 {
        let path = dir.path().join(format!("o{start}.jpg"));
        fs::copy(fixtures().join(format!("orientation-{start}.jpg")), &path).unwrap();
        let original = fs::read(&path).unwrap();
        let (w, h) = shown(&path);
        let turned = rotation::turn(&path, true).unwrap();
        assert_eq!(orientation(&path), rotation::turned(start, true));
        assert_eq!(shown(&path), (h, w), "orientation {start}");
        let bytes = fs::read(&path).unwrap();
        assert_eq!(bytes.len(), original.len(), "the image data is untouched");
        let differing = original.iter().zip(&bytes).filter(|(a, b)| a != b).count();
        assert!(differing <= 2);
        rotation::turn_back(&path, &turned).unwrap();
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(
            fs::metadata(&path).unwrap().modified().unwrap(),
            turned.modified
        );
    }
}

#[test]
fn a_jpeg_without_exif_gains_one_and_keeps_its_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plain.jpg");
    image::RgbImage::from_fn(16, 8, |x, y| image::Rgb([x as u8 * 16, y as u8 * 30, 90]))
        .save(&path)
        .unwrap();
    let pixels = image::open(&path).unwrap().to_rgb8();
    let original = fs::read(&path).unwrap();
    let turned = rotation::turn(&path, false).unwrap();
    assert_eq!(orientation(&path), 8);
    assert_eq!(shown(&path), (8, 16));
    // Without applying the orientation, the stored image is the same as before.
    assert_eq!(image::open(&path).unwrap().to_rgb8(), pixels);
    rotation::turn_back(&path, &turned).unwrap();
    assert_eq!(
        fs::read(&path).unwrap(),
        original,
        "the undo restores every byte"
    );
}

#[test]
fn a_tiff_without_orientation_gets_one_appended() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("scan.tif");
    image::RgbImage::from_fn(6, 3, |x, _| image::Rgb([x as u8 * 40, 0, 0]))
        .save(&path)
        .unwrap();
    assert_eq!(orientation(&path), 1);
    rotation::turn(&path, true).unwrap();
    assert_eq!(orientation(&path), 6);
    assert_eq!(shown(&path), (3, 6));
    rotation::turn(&path, true).unwrap();
    assert_eq!(
        orientation(&path),
        3,
        "the second turn patches the tag in place"
    );
}

#[test]
fn png_pixels_turn_losslessly_and_come_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("drawing.png");
    let original = image::RgbaImage::from_fn(5, 2, |x, y| image::Rgba([x as u8, y as u8, 7, 200]));
    original.save(&path).unwrap();
    let bytes = fs::read(&path).unwrap();
    let turned = rotation::turn(&path, true).unwrap();
    let pixels = image::open(&path).unwrap().to_rgba8();
    assert_eq!(pixels.dimensions(), (2, 5));
    assert_eq!(pixels, image::imageops::rotate90(&original));
    rotation::turn_back(&path, &turned).unwrap();
    assert_eq!(
        fs::read(&path).unwrap(),
        bytes,
        "the undo restores every byte"
    );
    // Nothing is left beside the photo.
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn other_formats_and_broken_files_are_never_written() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["photo.nef", "photo.heic", "photo.webp", "photo.gif"] {
        let path = dir.path().join(name);
        fs::write(&path, "data").unwrap();
        assert!(rotation::method(&path).is_none());
        assert!(rotation::turn(&path, true).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"data");
    }
    let broken = dir.path().join("broken.jpg");
    fs::write(&broken, "not a jpeg").unwrap();
    assert!(rotation::turn(&broken, true).is_err());
    assert_eq!(fs::read(&broken).unwrap(), b"not a jpeg");
}
