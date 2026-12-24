//! ROLE: With the AI models only. Which photos the grid shows, in which order: pure, no egui, no model.
//! OWNER: `Ai::arrange` feeds it the facts of the folder in capture order (the worker's order).
//! INVARIANTS: The result is a list of distinct indices into the facts. Photos not analysed yet
//! never match a search, and follow the analysed ones in capture order in the AI orders. A series
//! is shown whole or not at all; `crate::scenes` gathers its photos in every order.
use std::collections::HashSet;

use sortypix_ai::{Likely, SEARCH_MIN};
use sortypix_app::order::FileOrder;
use sortypix_i18n::t;

/// What the analysis knows of one photo of the folder (all `None` until it is analysed).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Facts {
    /// Aesthetic score (LAION scale, about 1 to 10).
    pub score: Option<f32>,
    /// Off-topic score (robust z) from the latest folder analysis.
    pub off_topic: Option<f32>,
    /// Rank in the coverage order ("Most varied first"), off-topic photos last.
    pub coverage: Option<usize>,
    /// Cosine with the current search query, when there is one.
    pub similarity: Option<f32>,
    /// The photo matches the whole search (free words at `SEARCH_MIN` and every tag), with the
    /// key that ranks it in "Best match" (the cosine, else the tags' mean probability).
    pub matched: Option<f32>,
    /// Likely reason of a low score, from the latest folder analysis.
    pub reason: Option<Likely>,
}

/// The order menu, outside a search (and inside one when "Best match" is not chosen).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Order {
    Oldest,
    Newest,
    /// File name, size: shared with Sortypix ([`FileOrder`]), ranked by [`arrange_ranked`].
    Name,
    Largest,
    Smallest,
    LowestScore,
    HighestScore,
    MostVaried,
}

impl Order {
    pub(crate) const ALL: [Order; 8] = [
        Order::Oldest,
        Order::Newest,
        Order::Name,
        Order::Largest,
        Order::Smallest,
        Order::LowestScore,
        Order::HighestScore,
        Order::MostVaried,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self.file() {
            Some(file) => file.label(),
            None => match self {
                Order::LowestScore => t("Lowest score first"),
                Order::HighestScore => t("Highest score first"),
                _ => t("Most varied first"),
            },
        }
    }

    /// Orders that need the analysis (off while the model is unavailable).
    pub(crate) fn needs_model(self) -> bool {
        matches!(
            self,
            Order::LowestScore | Order::HighestScore | Order::MostVaried
        )
    }

    /// The file order this is, shared with Sortypix; `None` for the AI orders.
    pub(crate) fn file(self) -> Option<FileOrder> {
        Some(match self {
            Order::Oldest => FileOrder::Oldest,
            Order::Newest => FileOrder::Newest,
            Order::Name => FileOrder::Name,
            Order::Largest => FileOrder::Largest,
            Order::Smallest => FileOrder::Smallest,
            _ => return None,
        })
    }

    pub(crate) fn from_file(file: FileOrder) -> Self {
        match file {
            FileOrder::Oldest => Order::Oldest,
            FileOrder::Newest => Order::Newest,
            FileOrder::Name => Order::Name,
            FileOrder::Largest => Order::Largest,
            FileOrder::Smallest => Order::Smallest,
        }
    }

    /// Ranked by name or size, which `arrange` cannot know from the facts.
    pub(crate) fn ranked(self) -> bool {
        matches!(self, Order::Name | Order::Largest | Order::Smallest)
    }
}

/// How well a photo matches the search, if it does. `free`: `None` without free words, else the
/// photo's cosine with them (`None` until it is analysed); `tags`: `None` without tags, else the
/// mean probability of the asked tags on the photo (`None` when one is missing). The free words
/// need [`SEARCH_MIN`]; the key ranks "Best match" (the cosine, else the tags' probability).
pub(crate) fn matched(free: Option<Option<f32>>, tags: Option<Option<f32>>) -> Option<f32> {
    let free = match free {
        None => None,
        Some(similarity) => Some(similarity.filter(|s| *s >= SEARCH_MIN)?),
    };
    let tags = match tags {
        None => None,
        Some(mean) => Some(mean?),
    };
    free.or(tags)
}

/// How the grid is arranged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Arrangement {
    pub order: Order,
    /// A search query is applied: only matching photos are shown.
    pub searching: bool,
    /// Inside a search, ranked by similarity ("Best match") rather than by `order`.
    pub best_match: bool,
}

/// Indices of `facts` (capture order) to show, in display order. A search shows the matching
/// photos, each with its whole series (`series` gives a photo's, if any).
pub(crate) fn arrange(
    facts: &[Facts],
    series: impl Fn(usize) -> Option<usize>,
    how: Arrangement,
) -> Vec<usize> {
    let mut shown: Vec<usize> = (0..facts.len()).collect();
    if how.searching {
        let matches = |i: usize| facts[i].matched.is_some();
        let found: HashSet<usize> = shown
            .iter()
            .filter(|&&i| matches(i))
            .filter_map(|&i| series(i))
            .collect();
        shown.retain(|&i| matches(i) || series(i).is_some_and(|s| found.contains(&s)));
    }
    if how.searching && how.best_match {
        shown.sort_by(|&a, &b| {
            let (sa, sb) = (facts[a].matched, facts[b].matched);
            sb.unwrap_or(f32::MIN)
                .total_cmp(&sa.unwrap_or(f32::MIN))
                .then(a.cmp(&b))
        });
        return shown;
    }
    match how.order {
        // The ranked orders start from capture order: see `arrange_ranked`.
        Order::Oldest | Order::Name | Order::Largest | Order::Smallest => {}
        Order::Newest => shown.reverse(),
        // Analysed photos by the key, then the others in capture order (stable sort).
        Order::LowestScore => shown.sort_by(|&a, &b| {
            let (ka, kb) = (facts[a].score, facts[b].score);
            ka.is_none()
                .cmp(&kb.is_none())
                .then(ka.unwrap_or(0.).total_cmp(&kb.unwrap_or(0.)))
        }),
        Order::HighestScore => shown.sort_by(|&a, &b| {
            let (ka, kb) = (facts[a].score, facts[b].score);
            ka.is_none()
                .cmp(&kb.is_none())
                .then(kb.unwrap_or(0.).total_cmp(&ka.unwrap_or(0.)))
        }),
        Order::MostVaried => shown.sort_by_key(|&i| facts[i].coverage.unwrap_or(usize::MAX)),
    }
    shown
}

/// `arrange` for the orders by name or size: `rank[i]` is the place of photo `i` in that order.
pub(crate) fn arrange_ranked(
    facts: &[Facts],
    series: impl Fn(usize) -> Option<usize>,
    how: Arrangement,
    rank: &[usize],
) -> Vec<usize> {
    let mut shown = arrange(facts, series, how);
    if how.order.ranked() && !(how.searching && how.best_match) {
        shown.sort_by_key(|&i| rank[i]);
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alone(_: usize) -> Option<usize> {
        None
    }

    fn how(order: Order) -> Arrangement {
        Arrangement {
            order,
            searching: false,
            best_match: false,
        }
    }

    fn scored(scores: &[Option<f32>]) -> Vec<Facts> {
        scores
            .iter()
            .map(|&score| Facts {
                score,
                ..Facts::default()
            })
            .collect()
    }

    #[test]
    fn capture_orders_keep_every_photo() {
        let facts = scored(&[None, Some(2.), None]);
        assert_eq!(arrange(&facts, alone, how(Order::Oldest)), [0, 1, 2]);
        assert_eq!(arrange(&facts, alone, how(Order::Newest)), [2, 1, 0]);
        assert!(arrange(&[], alone, how(Order::Newest)).is_empty());
    }

    #[test]
    fn lowest_score_first_puts_photos_not_analysed_after_in_capture_order() {
        let facts = scored(&[None, Some(5.), Some(3.), None, Some(3.), Some(4.)]);
        assert_eq!(
            arrange(&facts, alone, how(Order::LowestScore)),
            [2, 4, 5, 1, 0, 3]
        );
    }

    #[test]
    fn highest_score_first_reverses_the_scores_not_the_photos_left_to_analyse() {
        let facts = scored(&[None, Some(5.), Some(3.), None, Some(3.), Some(4.)]);
        // Ties keep capture order; photos not analysed still follow in capture order.
        assert_eq!(
            arrange(&facts, alone, how(Order::HighestScore)),
            [1, 5, 2, 4, 0, 3]
        );
        assert!(Order::HighestScore.needs_model());
    }

    #[test]
    fn most_varied_first_follows_coverage_then_capture_order() {
        let mut facts = vec![Facts::default(); 5];
        facts[3].coverage = Some(0);
        facts[1].coverage = Some(1);
        facts[4].coverage = Some(2);
        assert_eq!(
            arrange(&facts, alone, how(Order::MostVaried)),
            [3, 1, 4, 0, 2]
        );
    }

    #[test]
    fn search_keeps_analysed_photos_at_or_above_the_threshold_best_first() {
        let sims = [
            Some(SEARCH_MIN + 0.01),
            None,
            Some(SEARCH_MIN - 0.01),
            Some(SEARCH_MIN),
            Some(SEARCH_MIN + 0.05),
        ];
        let mut facts: Vec<Facts> = sims
            .iter()
            .map(|&similarity| Facts {
                similarity,
                matched: matched(Some(similarity), None),
                ..Facts::default()
            })
            .collect();
        facts[0].score = Some(1.);
        facts[3].score = Some(9.);
        facts[4].score = Some(5.);
        let mut search = Arrangement {
            order: Order::Oldest,
            searching: true,
            best_match: true,
        };
        assert_eq!(arrange(&facts, alone, search), [4, 0, 3]);
        // Another order chosen during a search: the same photos, in that order.
        search.best_match = false;
        assert_eq!(arrange(&facts, alone, search), [0, 3, 4]);
        search.order = Order::Newest;
        assert_eq!(arrange(&facts, alone, search), [4, 3, 0]);
        search.order = Order::LowestScore;
        assert_eq!(arrange(&facts, alone, search), [0, 4, 3]);
        search.order = Order::HighestScore;
        assert_eq!(arrange(&facts, alone, search), [3, 4, 0]);
        // No query applied: everything, the search is ignored.
        assert_eq!(arrange(&facts, alone, how(Order::Oldest)), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn a_search_with_nothing_analysed_shows_nothing() {
        let facts = vec![Facts::default(); 3];
        let search = Arrangement {
            order: Order::Oldest,
            searching: true,
            best_match: true,
        };
        assert!(arrange(&facts, alone, search).is_empty());
    }

    #[test]
    fn tags_and_free_words_must_all_match() {
        let low = SEARCH_MIN - 0.01;
        let high = SEARCH_MIN + 0.01;
        assert_eq!(matched(None, None), None);
        assert_eq!(matched(Some(Some(high)), None), Some(high));
        assert_eq!(matched(Some(Some(low)), None), None);
        assert_eq!(matched(Some(None), None), None);
        assert_eq!(matched(None, Some(Some(0.4))), Some(0.4));
        assert_eq!(matched(None, Some(None)), None);
        // Both: each must pass, the cosine ranks.
        assert_eq!(matched(Some(Some(high)), Some(Some(0.4))), Some(high));
        assert_eq!(matched(Some(Some(high)), Some(None)), None);
        assert_eq!(matched(Some(Some(low)), Some(Some(0.4))), None);
    }

    #[test]
    fn a_search_brings_the_whole_series_of_a_match() {
        let mut facts = vec![Facts::default(); 5];
        facts[0].matched = Some(0.3);
        facts[2].matched = Some(0.2);
        let series = |i: usize| (1..=3).contains(&i).then_some(7);
        let mut search = Arrangement {
            order: Order::Oldest,
            searching: true,
            best_match: false,
        };
        assert_eq!(arrange(&facts, series, search), [0, 1, 2, 3]);
        search.best_match = true;
        assert_eq!(arrange(&facts, series, search), [0, 2, 1, 3]);
        // No photo of the series matches: none is shown.
        facts[2].matched = None;
        assert_eq!(arrange(&facts, series, search), [0]);
    }

    #[test]
    fn name_and_size_orders_follow_the_rank() {
        let facts = vec![Facts::default(); 4];
        let rank = [1, 3, 2, 0];
        for order in [Order::Name, Order::Largest, Order::Smallest] {
            assert_eq!(
                arrange_ranked(&facts, alone, how(order), &rank),
                [3, 0, 2, 1]
            );
        }
        // The other orders ignore the rank.
        assert_eq!(
            arrange_ranked(&facts, alone, how(Order::Oldest), &rank),
            [0, 1, 2, 3]
        );
        for file in FileOrder::ALL {
            assert_eq!(Order::from_file(file).file(), Some(file));
        }
    }

    #[test]
    fn labels_are_plain_english_without_long_dashes() {
        for order in Order::ALL {
            assert!(!order.label().contains('\u{2014}') && !order.label().contains('\u{2013}')); // dash-ok
        }
        assert!(Order::LowestScore.needs_model() && !Order::Newest.needs_model());
    }
}
