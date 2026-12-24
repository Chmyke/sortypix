//! ROLE: What one cell of the grid stands for: a photo, or a series (the same scene taken
//! several times) decided at once. Pure: the photos in display order in, their runs out.
//! OWNER: `Gallery.scenes`, recomputed whenever `Gallery.photos` changes.
//! INVARIANTS: The scenes cover `photos` in order, without gap or overlap; only photos of one
//! series share a scene.
use sortypix_core::PhotoId;
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

/// The series of the open folder, as the scout last found them.
#[derive(Default)]
pub(crate) struct Series {
    of: HashMap<PhotoId, usize>,
}
impl Series {
    pub fn new(series: &[Vec<PhotoId>]) -> Self {
        Self {
            of: series
                .iter()
                .enumerate()
                .flat_map(|(n, ids)| ids.iter().map(move |id| (*id, n)))
                .collect(),
        }
    }
    pub fn of(&self, id: PhotoId) -> Option<usize> {
        self.of.get(&id).copied()
    }
    /// Places of `ids` (display order) with each series gathered where its first photo is, its
    /// photos in the order they are given.
    pub fn gather(&self, ids: &[PhotoId]) -> Vec<usize> {
        let mut members: HashMap<usize, Vec<usize>> = HashMap::new();
        for (at, id) in ids.iter().enumerate() {
            if let Some(series) = self.of(*id) {
                members.entry(series).or_default().push(at);
            }
        }
        let mut placed = HashSet::new();
        let mut out = Vec::with_capacity(ids.len());
        for (at, id) in ids.iter().enumerate() {
            match self.of(*id) {
                None => out.push(at),
                Some(series) if placed.insert(series) => {
                    out.extend(members.remove(&series).unwrap_or_default());
                }
                Some(_) => {}
            }
        }
        out
    }
    /// The scenes of `ids`, already gathered.
    pub fn scenes(&self, ids: impl Iterator<Item = PhotoId>) -> Vec<Range<usize>> {
        let mut scenes: Vec<Range<usize>> = Vec::new();
        let mut last = None;
        for (at, id) in ids.enumerate() {
            let series = self.of(id);
            match scenes.last_mut() {
                Some(scene) if series.is_some() && series == last => scene.end = at + 1,
                _ => scenes.push(at..at + 1),
            }
            last = series;
        }
        scenes
    }
}

/// The scene that holds the photo at `index` (the last one when there are fewer photos).
pub(crate) fn scene_at(scenes: &[Range<usize>], index: usize) -> usize {
    scenes
        .partition_point(|scene| scene.end <= index)
        .min(scenes.len().saturating_sub(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(ids: &[u64]) -> Vec<PhotoId> {
        ids.iter().copied().map(PhotoId).collect()
    }

    #[test]
    fn a_series_is_gathered_at_its_first_photo_and_makes_one_scene() {
        let series = Series::new(&[ids(&[1, 2, 4]), ids(&[7, 8])]);
        let shown = ids(&[0, 1, 2, 3, 4, 7, 8, 9]);
        let order = series.gather(&shown);
        assert_eq!(order, [0, 1, 2, 4, 3, 5, 6, 7]);
        let gathered: Vec<PhotoId> = order.iter().map(|&i| shown[i]).collect();
        let scenes = series.scenes(gathered.iter().copied());
        assert_eq!(scenes, [0..1, 1..4, 4..5, 5..7, 7..8]);
        assert_eq!(scene_at(&scenes, 0), 0);
        assert_eq!(scene_at(&scenes, 3), 1);
        assert_eq!(scene_at(&scenes, 7), 4);
        assert_eq!(scene_at(&scenes, 99), 4);
        assert_eq!(scene_at(&[], 5), 0);
    }
    #[test]
    fn the_shown_order_decides_inside_a_series() {
        let series = Series::new(&[ids(&[1, 2, 3])]);
        assert_eq!(series.gather(&ids(&[3, 0, 2, 1])), [0, 2, 3, 1]);
    }
    #[test]
    fn without_series_every_photo_is_a_scene() {
        let series = Series::default();
        assert_eq!(series.gather(&ids(&[5, 6])), [0, 1]);
        assert_eq!(series.scenes(ids(&[5, 6]).into_iter()), [0..1, 1..2]);
        assert!(series.scenes(std::iter::empty()).is_empty());
    }
}
