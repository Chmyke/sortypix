//! ROLE: Turns a photo file by a quarter without loss: the EXIF orientation of JPEG and TIFF,
//! the pixels of PNG and BMP. Other formats (camera RAW, HEIC, WebP, GIF, JPEG XL) are never
//! written: their turn stays a display of the session.
//! OWNER: Engine calls it on the worker; the undo applies the opposite turn.
use sortypix_i18n::t;
use std::{
    fs,
    io::{Seek, SeekFrom, Write},
    path::Path,
    time::{Duration, SystemTime},
};

/// How a file can be turned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// The orientation tag changes; the image data is untouched.
    Orientation,
    /// The pixels are turned and saved again, losslessly.
    Pixels,
}

pub fn method(path: &Path) -> Option<Method> {
    match crate::catalog::extension(path).as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" | "tif" | "tiff" => Some(Method::Orientation),
        "png" | "bmp" => Some(Method::Pixels),
        _ => None,
    }
}

/// The file's modification time moves by this much on a turn, so thumbnail caches keyed by the
/// exact time (Explorer's, Sortypix's) see the change.
const STAMP_STEP: Duration = Duration::from_micros(1);

/// `modified` moved by [`STAMP_STEP`] within the same second: the date order, which counts in
/// seconds, keeps the photo in its place.
fn stamped(modified: SystemTime) -> SystemTime {
    let nanos = modified
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    if u64::from(nanos) + (STAMP_STEP.as_nanos() as u64) < 1_000_000_000 {
        modified + STAMP_STEP
    } else {
        modified - STAMP_STEP
    }
}

/// What a turn changed, for the undo to put the file back exactly as it was.
pub struct Turned {
    pub clockwise: bool,
    /// The file's modification time before the turn.
    pub modified: SystemTime,
    /// The file's bytes before the turn, when it was rewritten (an EXIF added or grown,
    /// pixels saved again); `None` when only the orientation's two bytes changed, which the
    /// opposite turn restores.
    original: Option<Vec<u8>>,
}

/// Turns `path` a quarter clockwise or counterclockwise.
pub fn turn(path: &Path, clockwise: bool) -> Result<Turned, String> {
    let fail = |e: String| format!("{}: {e}", path.display());
    let modified = fs::metadata(path)
        .and_then(|m| m.modified())
        .map_err(|e| fail(e.to_string()))?;
    let before = fs::read(path).map_err(|e| fail(e.to_string()))?;
    match method(path) {
        Some(Method::Orientation) => turn_orientation(path, clockwise),
        Some(Method::Pixels) => turn_pixels(path, clockwise),
        None => Err(t("this format is never written").into()),
    }
    .map_err(fail)?;
    set_modified(path, stamped(modified)).map_err(|e| fail(e.to_string()))?;
    let after = fs::read(path).map_err(|e| fail(e.to_string()))?;
    let patched = after.len() == before.len()
        && after.iter().zip(&before).filter(|(a, b)| a != b).count() <= 2;
    Ok(Turned {
        clockwise,
        modified,
        original: (!patched).then_some(before),
    })
}

/// The undo: the file as it was, byte for byte, with its modification time.
pub fn turn_back(path: &Path, turned: &Turned) -> Result<(), String> {
    let fail = |e: String| format!("{}: {e}", path.display());
    match &turned.original {
        Some(bytes) => replace(path, bytes).map_err(fail)?,
        None => {
            turn(path, !turned.clockwise)?;
        }
    }
    set_modified(path, turned.modified).map_err(|e| fail(e.to_string()))
}

fn set_modified(path: &Path, time: SystemTime) -> std::io::Result<()> {
    fs::File::options()
        .write(true)
        .open(path)?
        .set_modified(time)
}

/// The EXIF orientation after a quarter turn of the displayed image.
pub fn turned(orientation: u16, clockwise: bool) -> u16 {
    // Each orientation is a mirror (or not) followed by quarter turns clockwise.
    const TABLE: [(u16, u8, bool); 8] = [
        (1, 0, false),
        (2, 0, true),
        (3, 2, false),
        (4, 2, true),
        (5, 3, true),
        (6, 1, false),
        (7, 1, true),
        (8, 3, false),
    ];
    let (_, turns, mirror) = TABLE
        .iter()
        .copied()
        .find(|(o, ..)| *o == orientation)
        .unwrap_or(TABLE[0]);
    let turns = (turns + if clockwise { 1 } else { 3 }) % 4;
    TABLE
        .iter()
        .find(|(_, t, m)| *t == turns && *m == mirror)
        .map_or(1, |(o, ..)| *o)
}

const ORIENTATION_TAG: u16 = 0x0112;

/// Byte order of a TIFF structure (EXIF uses the same).
#[derive(Clone, Copy)]
struct Order(bool);
impl Order {
    fn read(header: &[u8]) -> Option<Self> {
        match header.get(..4)? {
            [b'I', b'I', 42, 0] => Some(Self(true)),
            [b'M', b'M', 0, 42] => Some(Self(false)),
            _ => None,
        }
    }
    fn u16(self, b: &[u8], at: usize) -> Option<u16> {
        let v: [u8; 2] = b.get(at..at + 2)?.try_into().ok()?;
        Some(if self.0 {
            u16::from_le_bytes(v)
        } else {
            u16::from_be_bytes(v)
        })
    }
    fn u32(self, b: &[u8], at: usize) -> Option<u32> {
        let v: [u8; 4] = b.get(at..at + 4)?.try_into().ok()?;
        Some(if self.0 {
            u32::from_le_bytes(v)
        } else {
            u32::from_be_bytes(v)
        })
    }
    fn put16(self, v: u16) -> [u8; 2] {
        if self.0 {
            v.to_le_bytes()
        } else {
            v.to_be_bytes()
        }
    }
    fn put32(self, v: u32) -> [u8; 4] {
        if self.0 {
            v.to_le_bytes()
        } else {
            v.to_be_bytes()
        }
    }
}

/// What a turn changes in a TIFF structure (`tiff` starts at its header).
enum Edit {
    /// Two bytes at this offset of the structure hold the new orientation.
    Patch(usize, [u8; 2]),
    /// IFD0 lacks an orientation: a copy of it with one is added at the end of the structure,
    /// and the header points to it. Nothing else moves, so every other offset stays valid.
    Append(Vec<u8>),
}

fn tiff_edit(tiff: &[u8], clockwise: bool) -> Result<Edit, String> {
    let bad = || t("unreadable EXIF").to_string();
    let order = Order::read(tiff).ok_or_else(bad)?;
    let ifd = order.u32(tiff, 4).ok_or_else(bad)? as usize;
    let count = order.u16(tiff, ifd).ok_or_else(bad)? as usize;
    let entries = ifd + 2;
    let next = order.u32(tiff, entries + count * 12).ok_or_else(bad)?;
    let mut copied = Vec::with_capacity(count + 1);
    for n in 0..count {
        let at = entries + n * 12;
        let entry = tiff.get(at..at + 12).ok_or_else(bad)?;
        let tag = order.u16(entry, 0).ok_or_else(bad)?;
        if tag == ORIENTATION_TAG {
            let kind = order.u16(entry, 2).ok_or_else(bad)?;
            if kind != 3 {
                return Err(bad());
            }
            let value = order.u16(entry, 8).ok_or_else(bad)?;
            return Ok(Edit::Patch(at + 8, order.put16(turned(value, clockwise))));
        }
        copied.push((tag, entry));
    }
    let mut entry = Vec::with_capacity(12);
    entry.extend(order.put16(ORIENTATION_TAG));
    entry.extend(order.put16(3));
    entry.extend(order.put32(1));
    entry.extend(order.put16(turned(1, clockwise)));
    entry.extend([0, 0]);
    let mut appended = Vec::new();
    if tiff.len() % 2 == 1 {
        appended.push(0);
    }
    let start = tiff.len() + appended.len();
    appended.extend(order.put16(count as u16 + 1));
    // IFD entries stay sorted by tag.
    let place = copied
        .iter()
        .position(|(tag, _)| *tag > ORIENTATION_TAG)
        .unwrap_or(copied.len());
    for (n, (_, old)) in copied.iter().enumerate() {
        if n == place {
            appended.extend(&entry);
        }
        appended.extend(*old);
    }
    if place == copied.len() {
        appended.extend(&entry);
    }
    appended.extend(order.put32(next));
    let mut edit = order.put32(start as u32).to_vec();
    edit.extend(appended);
    Ok(Edit::Append(edit))
}

fn turn_orientation(path: &Path, clockwise: bool) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    if bytes.starts_with(&[0xFF, 0xD8]) {
        turn_jpeg(path, &bytes, clockwise)
    } else {
        turn_tiff(path, &bytes, clockwise)
    }
}

fn turn_tiff(path: &Path, bytes: &[u8], clockwise: bool) -> Result<(), String> {
    let mut file = fs::File::options()
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    match tiff_edit(bytes, clockwise)? {
        Edit::Patch(at, value) => patch(&mut file, at as u64, &value),
        Edit::Append(edit) => {
            let (header, tail) = edit.split_at(4);
            file.seek(SeekFrom::End(0))
                .and_then(|_| file.write_all(tail))
                .and_then(|_| file.sync_all())
                .map_err(|e| e.to_string())?;
            patch(&mut file, 4, header)
        }
    }
}

fn patch(file: &mut fs::File, at: u64, bytes: &[u8]) -> Result<(), String> {
    file.seek(SeekFrom::Start(at))
        .and_then(|_| file.write_all(bytes))
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())
}

/// Where the EXIF segment of a JPEG is, and where a new one would go.
struct JpegExif {
    /// Offset of the APP1 marker and of its TIFF header, when the file has EXIF.
    exif: Option<(usize, usize)>,
    /// After the SOI and a JFIF APP0, which must stay first.
    insert_at: usize,
}

fn find_exif(bytes: &[u8]) -> Result<JpegExif, String> {
    let mut at = 2;
    let mut insert_at = 2;
    loop {
        let marker = bytes.get(at..at + 2).ok_or(t("truncated JPEG"))?;
        if marker[0] != 0xFF {
            return Err(t("unreadable JPEG").into());
        }
        // Image data or end: no EXIF before it.
        if matches!(marker[1], 0xDA | 0xD9) {
            return Ok(JpegExif {
                exif: None,
                insert_at,
            });
        }
        let length = u16::from_be_bytes([
            *bytes.get(at + 2).ok_or(t("truncated JPEG"))?,
            *bytes.get(at + 3).ok_or(t("truncated JPEG"))?,
        ]) as usize;
        let payload = at + 4;
        if marker[1] == 0xE1 && bytes.get(payload..payload + 6) == Some(b"Exif\0\0") {
            return Ok(JpegExif {
                exif: Some((at, payload + 6)),
                insert_at,
            });
        }
        if marker[1] == 0xE0 && at == 2 {
            insert_at = at + 2 + length;
        }
        at += 2 + length;
    }
}

fn turn_jpeg(path: &Path, bytes: &[u8], clockwise: bool) -> Result<(), String> {
    let found = find_exif(bytes)?;
    let Some((segment, tiff)) = found.exif else {
        // No EXIF: a minimal one holding only the orientation.
        let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01".to_vec();
        exif.extend(turned(1, clockwise).to_be_bytes());
        exif.extend([0, 0, 0, 0, 0, 0]);
        let mut out = bytes[..found.insert_at].to_vec();
        out.extend([0xFF, 0xE1]);
        out.extend(((exif.len() + 2) as u16).to_be_bytes());
        out.extend(exif);
        out.extend(&bytes[found.insert_at..]);
        return replace(path, &out);
    };
    let length = u16::from_be_bytes([bytes[segment + 2], bytes[segment + 3]]) as usize;
    let end = segment + 2 + length;
    let structure = bytes.get(tiff..end).ok_or(t("truncated EXIF"))?;
    match tiff_edit(structure, clockwise)? {
        Edit::Patch(at, value) => {
            let mut file = fs::File::options()
                .write(true)
                .open(path)
                .map_err(|e| e.to_string())?;
            patch(&mut file, (tiff + at) as u64, &value)
        }
        Edit::Append(edit) => {
            let (header, tail) = edit.split_at(4);
            let length = length + tail.len();
            if length > usize::from(u16::MAX) {
                return Err(t("its EXIF is too large to hold an orientation").into());
            }
            let mut out = bytes[..segment + 2].to_vec();
            out.extend((length as u16).to_be_bytes());
            out.extend(&bytes[segment + 4..tiff + 4]);
            out.extend(header);
            out.extend(&bytes[tiff + 8..end]);
            out.extend(tail);
            out.extend(&bytes[end..]);
            replace(path, &out)
        }
    }
}

/// Writes `bytes` beside `path`, then puts it in its place: a failure leaves the original.
fn replace(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path.file_name().ok_or("no file name")?.to_string_lossy();
    let temporary = path.with_file_name(format!(".{name}.sortypix-turn"));
    let written = fs::File::create(&temporary)
        .and_then(|mut f| f.write_all(bytes).and_then(|_| f.sync_all()))
        .and_then(|_| fs::rename(&temporary, path));
    if let Err(e) = written {
        let _ = fs::remove_file(&temporary);
        return Err(e.to_string());
    }
    Ok(())
}

fn turn_pixels(path: &Path, clockwise: bool) -> Result<(), String> {
    use image::{ImageDecoder, ImageEncoder};
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let png = crate::catalog::extension(path) == "png";
    if png && bytes.windows(4).any(|w| w == b"acTL") {
        return Err(t("animated PNG files are never written").into());
    }
    let cursor = std::io::Cursor::new(&bytes);
    let (image, icc) = if png {
        let mut decoder = image::codecs::png::PngDecoder::new(cursor).map_err(|e| e.to_string())?;
        let icc = decoder.icc_profile().ok().flatten();
        (
            image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?,
            icc,
        )
    } else {
        let decoder = image::codecs::bmp::BmpDecoder::new(cursor).map_err(|e| e.to_string())?;
        (
            image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?,
            None,
        )
    };
    let image = if clockwise {
        image.rotate90()
    } else {
        image.rotate270()
    };
    let mut out = Vec::new();
    let (width, height, color) = (image.width(), image.height(), image.color());
    if png {
        let mut encoder = image::codecs::png::PngEncoder::new_with_quality(
            &mut out,
            image::codecs::png::CompressionType::Best,
            image::codecs::png::FilterType::Adaptive,
        );
        if let Some(icc) = icc {
            let _ = encoder.set_icc_profile(icc);
        }
        encoder.write_image(image.as_bytes(), width, height, color.into())
    } else {
        image::codecs::bmp::BmpEncoder::new(&mut out).write_image(
            image.as_bytes(),
            width,
            height,
            color.into(),
        )
    }
    .map_err(|e| e.to_string())?;
    replace(path, &out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_turns_come_back_and_mirrors_stay_mirrored() {
        for start in 1..=8 {
            let mut o = start;
            for _ in 0..4 {
                o = turned(o, true);
            }
            assert_eq!(o, start);
            assert_eq!(turned(turned(start, true), false), start);
            let mirrored = |o: u16| [2, 4, 5, 7].contains(&o);
            assert_eq!(mirrored(turned(start, true)), mirrored(start));
        }
        assert_eq!(turned(1, true), 6);
        assert_eq!(turned(1, false), 8);
        assert_eq!(turned(6, true), 3);
        assert_eq!(turned(3, true), 8);
    }
    #[test]
    fn the_new_time_stays_in_the_same_second() {
        let second = |t: SystemTime| t.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        for nanos in [0, 500_000_000, 999_999_500] {
            let time = std::time::UNIX_EPOCH + Duration::new(1_800_000_000, nanos);
            assert_ne!(stamped(time), time);
            assert_eq!(second(stamped(time)), second(time));
        }
    }
}
