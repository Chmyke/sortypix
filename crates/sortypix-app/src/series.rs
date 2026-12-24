//! ROLE: Finds the series of a folder (the same scene taken several times in a row) and measures
//! how sharp a photo is, without any model. Pure: decoded pixels in, groups out.
//! OWNER: `similar.rs` feeds it in the background; the interface shows one series as one scene.
//! INVARIANTS: Deterministic. A series never holds more than [`MAX_SERIES`] photos, and every
//! photo of it resembles a neighbour taken just before or after it.
//!
//! Calibration, 2026-12-23. Resemblance is the best correlation of two 48 x 48 grey images over
//! small shifts, so a hand-held reframing still matches. Two sets of real photos set the rule, so
//! neither is an independent proof:
//! - 31 bursts of one day labelled by eye (`tests/ai/calibration-bursts.json`, 171 pairs): no
//!   wrong pair, 0.93 found; the 400 MB CLIP model it replaces found 0.87 at the same precision;
//! - 137 links judged by eye on four other days: 1 wrong, against 10 before the colours counted.
//!
//! A series can still hold two different photos: the interface always shows them side by side
//! before a choice.
use crate::decode::DecodedImage;

/// Side of the grey image two photos are compared on.
const SIDE: usize = 48;
/// Largest shift tried, in pixels of that image (an eighth of the frame).
const SHIFT: isize = 6;
/// Colour histogram: 8 levels per channel.
const LEVELS: usize = 8;
const BINS: usize = LEVELS * LEVELS * LEVELS;
/// Shots this close (seconds) only need a loose resemblance: people move, the scene stays.
const CLOSE_S: i64 = 6;
const CLOSE_MIN: f32 = 0.35;
/// Up to this gap, or without a capture time, the frame must really be the same.
const NEAR_S: i64 = 30;
const NEAR_MIN: f32 = 0.75;
const UNDATED_MIN: f32 = 0.85;
/// One scene has either the same frame ([`SAME_FRAME`], whatever the exposure or a shake did to
/// the colours, down to [`COLORS_FLOOR`]) or the same colours (people moved, the place stayed).
/// Middling on both is another view of the same place: another photo.
const SAME_FRAME: f32 = 0.65;
const SAME_COLORS: f32 = 0.75;
const COLORS_FLOOR: f32 = 0.25;
/// Two photos of one scene have nearly the same proportions (logarithm of the ratio).
const SHAPE_MAX: f32 = 0.12;
/// How many previous photos a new one is compared with (another shot can slip in between).
const WINDOW: usize = 3;
/// More photos than this cannot be compared on one screen: a longer run is cut at its weakest
/// link.
pub const MAX_SERIES: usize = 9;

/// What is kept of a photo to compare it: small, so thousands stay in memory.
#[derive(Clone)]
pub struct Look {
    grey: Box<[f32]>,
    colors: Box<[f32]>,
    shape: f32,
}

/// One photo as the grouping sees it, in capture order.
#[derive(Clone, Copy)]
pub struct Shot<'a> {
    /// `None`: not read yet, or unreadable. It joins no series.
    pub look: Option<&'a Look>,
    /// EXIF capture time in seconds.
    pub time: Option<i64>,
}

impl Look {
    pub fn of(image: &DecodedImage) -> Option<Self> {
        let (width, height) = (image.width as usize, image.height as usize);
        if width == 0 || height == 0 || image.rgba.len() < width * height * 4 {
            return None;
        }
        let mut sums = vec![0f32; SIDE * SIDE];
        let mut counts = vec![0f32; SIDE * SIDE];
        let mut colors = vec![0f32; BINS];
        for y in 0..height {
            let row = y * SIDE / height * SIDE;
            for x in 0..width {
                let p = &image.rgba[(y * width + x) * 4..][..3];
                let at = row + x * SIDE / width;
                sums[at] += luma(p);
                counts[at] += 1.;
                let level = |c: u8| usize::from(c) * LEVELS / 256;
                colors[(level(p[0]) * LEVELS + level(p[1])) * LEVELS + level(p[2])] += 1.;
            }
        }
        // An image smaller than the grid leaves holes: it takes the pixel before.
        let mut last = 0.;
        for (sum, count) in sums.iter_mut().zip(&counts) {
            if *count > 0. {
                last = *sum / count;
            }
            *sum = last;
        }
        let total = (width * height) as f32;
        colors.iter_mut().for_each(|c| *c /= total);
        Some(Self {
            grey: sums.into(),
            colors: colors.into(),
            shape: (width as f32 / height as f32).ln(),
        })
    }
    /// How much two photos show the same frame, from about 0 to 1; `None` when their colours or
    /// proportions already say they do not.
    fn resemblance(&self, other: &Self) -> Option<f32> {
        if (self.shape - other.shape).abs() > SHAPE_MAX {
            return None;
        }
        let common: f32 = self
            .colors
            .iter()
            .zip(&other.colors)
            .map(|(a, b)| a.min(*b))
            .sum();
        if common < COLORS_FLOOR {
            return None;
        }
        let mut best = -1f32;
        for dy in -SHIFT..=SHIFT {
            for dx in -SHIFT..=SHIFT {
                best = best.max(correlation(&self.grey, &other.grey, dx, dy));
            }
        }
        (common >= SAME_COLORS || best >= SAME_FRAME).then_some(best)
    }
}

fn luma(p: &[u8]) -> f32 {
    0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2])
}

/// Correlation of the overlap of `a` and `b` shifted by (`dx`, `dy`).
fn correlation(a: &[f32], b: &[f32], dx: isize, dy: isize) -> f32 {
    let side = SIDE as isize;
    let width = (side - dx.abs()) as usize;
    let height = (side - dy.abs()) as usize;
    let (ax, bx) = (dx.max(0) as usize, (-dx).max(0) as usize);
    let (ay, by) = (dy.max(0) as usize, (-dy).max(0) as usize);
    let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0f32, 0f32, 0f32, 0f32, 0f32);
    for y in 0..height {
        let ra = &a[(ay + y) * SIDE + ax..][..width];
        let rb = &b[(by + y) * SIDE + bx..][..width];
        let (mut la, mut lb, mut laa, mut lbb, mut lab) = (0f32, 0f32, 0f32, 0f32, 0f32);
        for (&p, &q) in ra.iter().zip(rb) {
            la += p;
            lb += q;
            laa += p * p;
            lbb += q * q;
            lab += p * q;
        }
        sa += la;
        sb += lb;
        saa += laa;
        sbb += lbb;
        sab += lab;
    }
    let n = (width * height) as f32;
    let spread = (saa / n - (sa / n).powi(2)).max(0.) * (sbb / n - (sb / n).powi(2)).max(0.);
    // Two flat images (a covered lens) correlate with anything: they do not count.
    if spread < 1. {
        return 0.;
    }
    (sab / n - sa / n * sb / n) / spread.sqrt()
}

/// How strongly `b`, taken after `a`, continues its series; `None` when it does not.
pub fn link(a: Shot<'_>, b: Shot<'_>) -> Option<f32> {
    let needed = match (a.time, b.time) {
        (Some(a), Some(b)) if (b - a).abs() <= CLOSE_S => CLOSE_MIN,
        (Some(a), Some(b)) if (b - a).abs() <= NEAR_S => NEAR_MIN,
        (Some(_), Some(_)) => return None,
        _ => UNDATED_MIN,
    };
    a.look?.resemblance(b.look?).filter(|r| *r >= needed)
}

/// Series of `shots` (capture order): the indices of each, two photos at least.
pub fn series(shots: &[Shot<'_>]) -> Vec<Vec<usize>> {
    series_with(shots.len(), |i, j| link(shots[i], shots[j]))
}
/// [`series`] of `count` photos, with the [`link`] of two of them given by the caller.
pub fn series_with(
    count: usize,
    mut link: impl FnMut(usize, usize) -> Option<f32>,
) -> Vec<Vec<usize>> {
    let mut of: Vec<Option<usize>> = vec![None; count];
    // Members with the strength that ties each to the ones before it.
    let mut found: Vec<Vec<(usize, f32)>> = Vec::new();
    for i in 1..count {
        for j in (i.saturating_sub(WINDOW)..i).rev() {
            let Some(strength) = link(j, i) else {
                continue;
            };
            let group = *of[j].get_or_insert_with(|| {
                found.push(vec![(j, 1.)]);
                found.len() - 1
            });
            of[i] = Some(group);
            found[group].push((i, strength));
            break;
        }
    }
    let mut cut = Vec::new();
    for members in found {
        split(&members, &mut cut);
    }
    cut.sort_unstable_by_key(|members| members[0]);
    cut
}

/// Cuts a run longer than [`MAX_SERIES`] where its shots resemble each other least.
fn split(members: &[(usize, f32)], out: &mut Vec<Vec<usize>>) {
    if members.len() <= MAX_SERIES {
        if members.len() > 1 {
            out.push(members.iter().map(|(i, _)| *i).collect());
        }
        return;
    }
    // Away from the ends, so a long run gives a few series rather than crumbs.
    let margin = members.len() / 4;
    let at = (margin.max(1)..members.len() - margin)
        .min_by(|&a, &b| members[a].1.total_cmp(&members[b].1))
        .unwrap_or(members.len() / 2);
    split(&members[..at], out);
    split(&members[at..], out);
}

/// How sharp a photo is, to compare photos of one series at the same size: the finest detail
/// left in the direction that has the least (a shake erases one direction), relative to the
/// contrast (a darker take is not a blurred one). Meaningless between different scenes.
///
/// Checked on 110 series with shaken takes (`scripts/create-holiday.py`): the sharpest by this
/// measure was never a shaken one.
pub fn sharpness(image: &DecodedImage) -> f32 {
    let (width, height) = (image.width as usize, image.height as usize);
    if width < 3 || height < 3 || image.rgba.len() < width * height * 4 {
        return 0.;
    }
    let grey: Vec<f32> = image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| luma(p))
        .collect();
    let n = grey.len() as f32;
    let mean = grey.iter().sum::<f32>() / n;
    let spread = grey.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n;
    if spread < 1. {
        return 0.;
    }
    let (mut across, mut down) = (0f64, 0f64);
    for y in 1..height - 1 {
        let rows = &grey[(y - 1) * width..(y + 2) * width];
        let (above, rest) = rows.split_at(width);
        let (row, below) = rest.split_at(width);
        let (mut a, mut d) = (0f32, 0f32);
        for x in 1..width - 1 {
            let twice = 2. * row[x];
            a += (twice - row[x - 1] - row[x + 1]).powi(2);
            d += (twice - above[x] - below[x]).powi(2);
        }
        across += f64::from(a);
        down += f64::from(d);
    }
    let count = ((width - 2) * (height - 2)) as f64;
    (across.min(down) / count) as f32 / spread
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::Resolution;

    /// A textured scene; `seed` changes the scene, `shift` its framing.
    fn scene(seed: u32, shift: u32, light: f32) -> DecodedImage {
        let (width, height) = (240u32, 160u32);
        let mut rgba = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let (x, y) = (x + shift, y);
                let block = (x / 40).wrapping_mul(seed + 3) ^ (y / 40).wrapping_mul(seed + 7);
                let v = (block.wrapping_mul(2_654_435_761) >> 24) as f32;
                let fine = ((x * 7 + y * 13) % 11) as f32 * 3.;
                let v = ((v * 0.8 + fine) * light).clamp(0., 255.) as u8;
                rgba.extend([v, v / 2 + (seed * 12) as u8, 255 - v, 255]);
            }
        }
        DecodedImage {
            rgba,
            width,
            height,
            resolution: Resolution::Preview,
        }
    }
    fn blurred(image: &DecodedImage, length: usize) -> DecodedImage {
        let width = image.width as usize;
        let mut rgba = image.rgba.clone();
        for (at, value) in rgba.iter_mut().enumerate() {
            let (pixel, channel) = (at / 4, at % 4);
            let (row, x) = (pixel / width, pixel % width);
            let span = (0..length).map(|d| (x + d).min(width - 1));
            let sum: usize = span
                .map(|x| usize::from(image.rgba[(row * width + x) * 4 + channel]))
                .sum();
            *value = (sum / length) as u8;
        }
        DecodedImage {
            rgba,
            width: image.width,
            height: image.height,
            resolution: Resolution::Preview,
        }
    }
    fn found(shots: &[(DecodedImage, Option<i64>)]) -> Vec<Vec<usize>> {
        let looks: Vec<_> = shots.iter().map(|(image, _)| Look::of(image)).collect();
        let shots: Vec<_> = looks
            .iter()
            .zip(shots)
            .map(|(look, (_, time))| Shot {
                look: look.as_ref(),
                time: *time,
            })
            .collect();
        series(&shots)
    }

    #[test]
    fn retaken_scenes_form_series_and_others_stay_alone() {
        let shots = [
            (scene(1, 0, 1.), Some(100)),
            (scene(1, 9, 0.95), Some(103)),
            (scene(5, 0, 1.), Some(104)),
            (scene(1, 4, 1.), Some(106)),
            (scene(9, 0, 1.), Some(500)),
        ];
        assert_eq!(found(&shots), [[0, 1, 3]]);
    }
    #[test]
    fn the_same_place_much_later_is_another_scene() {
        let shots = [
            (scene(1, 0, 1.), Some(100)),
            (scene(1, 0, 1.), Some(100 + NEAR_S + 1)),
        ];
        assert!(found(&shots).is_empty());
        // Without a date, only a nearly identical frame counts.
        let shots = [(scene(1, 0, 1.), None), (scene(1, 5, 1.), None)];
        assert_eq!(found(&shots), [[0, 1]]);
    }
    #[test]
    fn photos_not_read_yet_and_covered_lenses_join_nothing() {
        let look = Look::of(&scene(1, 0, 1.));
        let shot = |look| Shot {
            look,
            time: Some(1),
        };
        assert!(series(&[shot(look.as_ref()), shot(None)]).is_empty());
        assert!(series(&[]).is_empty());
        let mut black = scene(1, 0, 1.);
        black.rgba.fill(0);
        let shots = [(scene(1, 0, 0.), Some(1)), (black, Some(2))];
        assert!(found(&shots).is_empty());
    }
    #[test]
    fn a_long_run_is_cut_into_screens_that_can_be_compared() {
        let shots: Vec<_> = (0..40)
            .map(|i| (scene(1, i % 5, 1.), Some(i64::from(i))))
            .collect();
        let all = found(&shots);
        assert!(all.iter().all(|s| (2..=MAX_SERIES).contains(&s.len())));
        let photos: Vec<usize> = all.concat();
        assert_eq!(photos, (0..40).collect::<Vec<_>>());
    }
    #[test]
    fn the_sharp_take_wins_whatever_its_light() {
        let sharp = scene(3, 0, 0.7);
        let shaken = blurred(&scene(3, 0, 1.), 5);
        assert!(sharpness(&sharp) > 2. * sharpness(&shaken));
        let mut flat = scene(3, 0, 1.);
        flat.rgba.fill(90);
        assert_eq!(sharpness(&flat), 0.);
    }
}
