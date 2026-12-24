//! ROLE: With the AI models only. Mark kinds, the "show only" filter of the order menu and the badges
//! hidden by choice: pure, no egui, no model.
//! OWNER: `Ai::arrange` filters the arranged view with [`apply`]; `marks::paint` asks a mark
//! for its first badge not hidden.
//! INVARIANTS: Filtering never changes the marks: they are computed on the whole arranged view
//! first, so "Low score only" shows the photos the grid marks as low, plus their series. A hidden badge hides
//! the badge only; the red outline of a suggested photo stays (it is what "Reject suggested"
//! would move).
use std::collections::HashSet;

use super::suggest::Marks;
use sortypix_i18n::t;

/// The two kinds of marks of the design board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Among the lowest scores of the "Suggest" share (red score badge).
    Low,
    /// Unlike the rest of the folder (amber).
    OffTopic,
}

impl Kind {
    pub(crate) const ALL: [Kind; 2] = [Kind::Low, Kind::OffTopic];

    /// Its badge toggle in the menu ("Low score badge").
    pub(crate) fn badge_label(self) -> &'static str {
        match self {
            Kind::Low => t("Low score badge"),
            Kind::OffTopic => t("Off-topic badge"),
        }
    }

    /// Key in the shared settings.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Kind::Low => "low",
            Kind::OffTopic => "off_topic",
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.key() == key)
    }
}

/// A set of kinds (the kinds of one mark, or the badges hidden).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Kinds {
    pub low: bool,
    pub off_topic: bool,
}

impl Kinds {
    pub(crate) fn has(self, kind: Kind) -> bool {
        match kind {
            Kind::Low => self.low,
            Kind::OffTopic => self.off_topic,
        }
    }

    pub(crate) fn set(&mut self, kind: Kind, on: bool) {
        match kind {
            Kind::Low => self.low = on,
            Kind::OffTopic => self.off_topic = on,
        }
    }
}

/// The "Show" entries of the menu: everything, or only the photos with one kind of mark.
pub(crate) fn show_label(show: Option<Kind>) -> &'static str {
    match show {
        None => t("All photos"),
        Some(Kind::Low) => t("Low score only"),
        Some(Kind::OffTopic) => t("Off-topic only"),
    }
}

/// The photos of `view` (indices, display order) that `show` keeps, each with the whole series
/// it belongs to (`series` gives a photo's), so the others stay at hand to compare; `id`
/// gives a photo's key in `marks`. Order is kept.
pub(crate) fn apply(
    view: &[usize],
    id: impl Fn(usize) -> u64,
    series: impl Fn(usize) -> Option<usize>,
    marks: &Marks,
    show: Option<Kind>,
) -> Vec<usize> {
    let Some(kind) = show else {
        return view.to_vec();
    };
    let kept = |i: usize| marks.by_id.get(&id(i)).is_some_and(|m| m.kinds.has(kind));
    let found: HashSet<usize> = view
        .iter()
        .filter(|&&i| kept(i))
        .filter_map(|&i| series(i))
        .collect();
    view.iter()
        .copied()
        .filter(|&i| kept(i) || series(i).is_some_and(|s| found.contains(&s)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::suggest::Mark;

    fn mark(low: bool, off_topic: bool) -> Mark {
        Mark {
            suggested: low || off_topic,
            badges: Vec::new(),
            kinds: Kinds { low, off_topic },
            tip: String::new(),
        }
    }

    #[test]
    fn show_only_keeps_the_photos_of_that_kind_in_order_with_their_series() {
        let mut marks = Marks::default();
        marks.by_id.insert(10, mark(true, false));
        marks.by_id.insert(11, mark(false, true));
        // View indices 0..4 hold ids 13, 12, 11, 10 (13 and 12 have no mark).
        let view = [0, 1, 2, 3];
        let id = |i: usize| 13 - i as u64;
        let alone = |_: usize| None;
        assert_eq!(apply(&view, id, alone, &marks, None), view);
        assert_eq!(apply(&view, id, alone, &marks, Some(Kind::Low)), [3]);
        assert_eq!(apply(&view, id, alone, &marks, Some(Kind::OffTopic)), [2]);
        assert!(apply(&[], id, alone, &marks, Some(Kind::Low)).is_empty());
        assert!(apply(&view, id, alone, &Marks::default(), Some(Kind::Low)).is_empty());
        let series = |i: usize| [0, 2].contains(&i).then_some(7);
        assert_eq!(
            apply(&view, id, series, &marks, Some(Kind::OffTopic)),
            [0, 2]
        );
        assert_eq!(apply(&view, id, series, &marks, Some(Kind::Low)), [3]);
    }

    #[test]
    fn kinds_and_keys_round_trip() {
        let mut kinds = Kinds::default();
        for kind in Kind::ALL {
            assert_eq!(Kind::from_key(kind.key()), Some(kind));
            kinds.set(kind, true);
            assert!(kinds.has(kind));
            for label in [kind.badge_label(), show_label(Some(kind))] {
                assert!(!label.contains('\u{2014}') && !label.contains(" \u{2013} ")); // dash-ok
            }
        }
        assert_eq!(
            kinds,
            Kinds {
                low: true,
                off_topic: true
            }
        );
        assert_eq!(Kind::from_key("everything"), None);
    }
}
