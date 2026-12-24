//! ROLE: A series side by side: one gesture keeps the best shot and rejects the others.
//! OWNER: `Gallery::viewer` shows it when the current scene holds several photos.
//! INVARIANTS: Every gesture here is one entry of the undo history. The outlined photo is the
//! one a click or the Keep key keeps; the sharpest is outlined first, until the person moves.
use crate::{gallery::Gallery, icons, shortcuts::Action, textures, theme};
use eframe::egui::{self, Align2, FontId, Rect, Sense, Stroke, StrokeKind, Vec2};
use sortypix_core::{Decision, PhotoId};
use sortypix_i18n::{t, tf};
use std::{collections::BTreeSet, ops::Range};

const GAP: f32 = 8.;
/// A second click this soon after the one that opened the series was meant for the grid: it
/// must not decide on photos nobody has seen yet.
const SEEN_AFTER: std::time::Duration = std::time::Duration::from_millis(250);
const HINT: f32 = 26.;
/// How much closer the magnifier looks.
const MAGNIFY: f32 = 3.;
/// Up to this many photos, the magnifier takes images above 1600 px: they fit in the texture budget.
const DETAILED: usize = 4;
/// Below this share of the sharpest photo, a photo is said to be blurred. On the test folder,
/// shaken takes stay under 0.2 and steady ones above 0.88.
const BLURRED: f32 = 0.35;
/// The sharpest is only named when it stands out from the least sharp by this much.
const STANDS_OUT: f32 = 1.3;

#[derive(Default)]
pub(crate) struct Compare {
    /// Photos to keep together (Shift+click, Space).
    pub marked: BTreeSet<PhotoId>,
    /// One photo of the series alone, as large as the window.
    pub solo: bool,
    /// Opened by a click on the grid: the decision goes back to it.
    pub from_grid: bool,
    /// The person chose the outlined photo of the series that starts with this photo.
    chosen: Option<PhotoId>,
    /// When a gesture in the grid opened it.
    opened: Option<std::time::Instant>,
    /// Where each photo was last drawn, by its place in the grid (`--play`).
    pub shown: Vec<(usize, Rect)>,
}

/// Where each photo of a series is drawn: the rows and columns that show them largest.
fn tiles(bounds: Rect, ratios: &[f32]) -> Vec<Rect> {
    let count = ratios.len();
    let cell = |columns: usize| {
        let rows = count.div_ceil(columns);
        let gaps = egui::vec2((columns - 1) as f32, (rows - 1) as f32) * GAP;
        ((bounds.size() - gaps) / egui::vec2(columns as f32, rows as f32)).max(Vec2::splat(1.))
    };
    let area = |columns: usize| {
        let size = cell(columns);
        ratios
            .iter()
            .map(|ratio| textures::fit(egui::vec2(*ratio, 1.), size, 0))
            .map(|fitted| fitted.x * fitted.y)
            .sum::<f32>()
    };
    let columns = (1..=count)
        .max_by(|a, b| area(*a).total_cmp(&area(*b)))
        .unwrap_or(1);
    let size = cell(columns);
    let fitted: Vec<Vec2> = ratios
        .iter()
        .map(|ratio| textures::fit(egui::vec2(*ratio, 1.), size, 0))
        .collect();
    // Neighbours touch, so the eye goes from one to the other; the whole is centred.
    let height = |row: &[Vec2]| row.iter().map(|s| s.y).fold(0., f32::max);
    let rows: Vec<&[Vec2]> = fitted.chunks(columns).collect();
    let total = rows.iter().map(|row| height(row) + GAP).sum::<f32>() - GAP;
    let mut top = bounds.center().y - total / 2.;
    let mut out = Vec::with_capacity(count);
    for row in rows {
        let width = row.iter().map(|s| s.x + GAP).sum::<f32>() - GAP;
        let mut left = bounds.center().x - width / 2.;
        for photo in row {
            let at = egui::pos2(left, top + (height(row) - photo.y) / 2.);
            out.push(Rect::from_min_size(at, *photo));
            left += photo.x + GAP;
        }
        top += height(row) + GAP;
    }
    out
}

/// What the sharpness of the photos of a series says, once all are measured (`None`: a photo
/// that cannot be read).
fn verdict(sharpness: &[Option<f32>]) -> Option<(usize, bool, Vec<bool>)> {
    let (best, top) = sharpness
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.map(|s| (i, s)))
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))?;
    let least = sharpness.iter().flatten().copied().fold(top, f32::min);
    let blurred = sharpness
        .iter()
        .map(|s| s.is_some_and(|s| s < top * BLURRED))
        .collect();
    Some((best, top > least * STANDS_OUT, blurred))
}

impl Gallery {
    pub(crate) fn scene(&self) -> Range<usize> {
        let at = crate::scenes::scene_at(&self.scenes, self.selected);
        self.scenes.get(at).cloned().unwrap_or(0..0)
    }
    /// The viewer shows a whole series, not one photo.
    pub(crate) fn comparing(&self) -> bool {
        self.viewer && !self.compare.solo && self.scene().len() > 1
    }
    /// Opens the current scene in the window itself: the grid comes back after the decision.
    pub(crate) fn compare_from_grid(&mut self) {
        self.selected = self.scene().start;
        self.compare = Compare {
            from_grid: true,
            opened: Some(std::time::Instant::now()),
            ..Default::default()
        };
        self.viewer = true;
        self.zoom = false;
    }
    /// Keeps these photos of the current series and rejects its others, in one gesture.
    pub(crate) fn settle(&mut self, keep: &BTreeSet<PhotoId>) {
        if self
            .compare
            .opened
            .is_some_and(|at| at.elapsed() < SEEN_AFTER)
        {
            return;
        }
        let scene = self.scene();
        // Kept photos move first: a failure on the way never leaves only rejected ones.
        let photos = &self.photos[scene.clone()];
        let (kept, others): (Vec<_>, Vec<_>) = photos.iter().partition(|p| keep.contains(&p.id));
        let choices = kept
            .into_iter()
            .chain(others)
            .map(|p| {
                let decision = if keep.contains(&p.id) {
                    Decision::Keep
                } else {
                    Decision::Reject
                };
                (p.id, decision)
            })
            .collect();
        // The scene that follows takes this place.
        self.selected = scene.start;
        self.sort(choices);
        self.compare.marked.clear();
        self.compare.chosen = None;
        if self.compare.from_grid {
            self.leave_viewer();
        }
    }
    /// Keeps the marked photos only: with none marked, the whole series is rejected.
    pub(crate) fn settle_marked(&mut self) {
        let keep = self.compare.marked.clone();
        self.settle(&keep);
    }
    /// Keeps the photo at `index`, with those marked before.
    pub(crate) fn settle_on(&mut self, index: usize) {
        let mut keep = self.compare.marked.clone();
        keep.extend(self.photos.get(index).map(|p| p.id));
        self.settle(&keep);
    }
    fn mark(&mut self, index: usize) {
        if let Some(id) = self.photos.get(index).map(|p| p.id)
            && !self.compare.marked.remove(&id)
        {
            self.compare.marked.insert(id);
        }
    }
    /// The person outlines a photo of the series: the sharpest no longer takes the outline.
    pub(crate) fn outline(&mut self, index: usize) {
        self.selected = index;
        let start = self.scene().start;
        self.compare.chosen = self.photos.get(start).map(|p| p.id);
    }
    /// Digits and Space, unless the person gave them to another command.
    pub(crate) fn compare_keys(&mut self, ctx: &egui::Context) {
        use egui::Key;
        const DIGITS: [Key; 9] = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
        ];
        let free = |key| {
            crate::shortcuts::resolve(&self.settings, key, egui::Modifiers::NONE).is_none()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key))
        };
        let scene = self.scene();
        let digit = DIGITS[..scene.len().min(9)]
            .iter()
            .position(|&key| free(key));
        let space = free(Key::Space);
        if let Some(n) = digit {
            self.settle_on(scene.start + n);
        } else if space {
            self.mark(self.selected);
        }
    }
    pub(crate) fn compare_view(&mut self, ui: &mut egui::Ui) {
        let scene = self.scene();
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let bounds = Rect::from_min_max(rect.min, rect.max - egui::vec2(0., HINT));
        let photos: Vec<_> = self.photos[scene.clone()].to_vec();
        let ratios: Vec<f32> = photos
            .iter()
            .zip(&self.turns[scene.clone()])
            .map(|(p, turns)| {
                if turns % 2 == 1 {
                    1. / p.aspect_ratio
                } else {
                    p.aspect_ratio
                }
            })
            .collect();
        let tiles = tiles(bounds, &ratios);
        let edge = self.compare_edge(&tiles, ui.ctx().pixels_per_point());
        let sharpness: Vec<Option<Option<f32>>> = photos
            .iter()
            .map(|p| self.textures.sharpness(p.display_source(false), edge))
            .collect();
        // Named once every photo is measured, so the outline moves at most once.
        let verdict = sharpness
            .iter()
            .copied()
            .collect::<Option<Vec<_>>>()
            .and_then(|all| verdict(&all));
        if let Some((best, ..)) = &verdict
            && self.compare.chosen != Some(photos[0].id)
        {
            self.outline(scene.start + best);
        }
        let magnify = self.zoom || ui.input(|i| i.modifiers.alt);
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
        let mut focus = egui::vec2(0.5, 0.5);
        for (tile, ratio) in tiles.iter().zip(&ratios) {
            let size = textures::fit(egui::vec2(*ratio, 1.), tile.size(), 0);
            let shown = Rect::from_center_size(tile.center(), size);
            if let Some(at) = pointer.filter(|at| tile.contains(*at)) {
                focus = ((at - shown.min) / size).clamp(Vec2::ZERO, Vec2::splat(1.));
            }
        }
        let mut gesture = None;
        self.compare.shown = scene.clone().zip(tiles.iter().copied()).collect();
        for (n, ((photo, tile), ratio)) in photos.iter().zip(&tiles).zip(&ratios).enumerate() {
            let index = scene.start + n;
            let turns = self.turns[index];
            let source = photo.display_source(false);
            let response =
                ui.interact(*tile, ui.id().with(("compare", photo.id.0)), Sense::click());
            if response.hovered() && moved && self.selected != index {
                self.outline(index);
            }
            let size = textures::fit(egui::vec2(*ratio, 1.), tile.size(), 0);
            let shown = Rect::from_center_size(tile.center(), size);
            let near = if magnify && (edge < 1600 || photos.len() <= DETAILED) {
                textures::next_edge(edge)
            } else {
                edge
            };
            let picture = self.textures.immediate(source, edge);
            let picture = if near == edge {
                picture
            } else {
                self.textures.closer(source, near).or(picture)
            };
            let painter = ui.painter().with_clip_rect(shown);
            match picture {
                Some(picture) if magnify => {
                    let large = size * MAGNIFY;
                    let min = shown.min + (size - large) * focus;
                    textures::paint(&painter, Rect::from_min_size(min, large), &picture, turns);
                }
                Some(picture) => textures::paint(&painter, shown, &picture, turns),
                None => {
                    let text = self.textures.error(source, edge).unwrap_or(t("Loading…"));
                    painter.text(
                        shown.center(),
                        Align2::CENTER_CENTER,
                        text,
                        FontId::proportional(14.),
                        theme::DIM,
                    );
                }
            }
            let marked = self.compare.marked.contains(&photo.id);
            let outlined = index == self.selected;
            if marked || outlined {
                let color = if marked { theme::GREEN } else { theme::BLUE };
                ui.painter()
                    .rect_stroke(shown, 4, Stroke::new(3., color), StrokeKind::Outside);
            }
            let mut label = (n + 1).to_string();
            let mut color = theme::TEXT;
            if marked {
                label = format!("{label} · {}", t("Kept"));
                color = theme::GREEN;
            } else if let Some((best, clear, blurred)) = &verdict {
                if *clear && *best == n {
                    label = format!("{label} · {}", t("Sharpest"));
                    color = theme::GREEN;
                } else if blurred[n] {
                    label = format!("{label} · {}", t("Blurred"));
                    color = theme::RED;
                }
            }
            chip(ui, shown, &label, color);
            let alone = icons::corner(shown);
            if crate::viewer::corner_button(ui, alone, ("alone", photo.id.0), icons::Icon::Expand)
                .on_hover_text(self.shortcut_tip(Action::Expand))
                .clicked()
            {
                gesture = Some(Gesture::Alone(index));
            } else if response.clicked() || response.secondary_clicked() {
                let keep = response.secondary_clicked() == self.settings.swapped;
                gesture = Some(if ui.input(|i| i.modifiers.shift) {
                    Gesture::Mark(index)
                } else if keep {
                    Gesture::Keep(index)
                } else {
                    Gesture::Reject
                });
            }
        }
        self.compare_hint(
            ui,
            Rect::from_min_max(egui::pos2(rect.left(), bounds.bottom()), rect.max),
        );
        self.preload_around(rect, ui);
        if self.busy || self.shortcut_editor.open {
            return;
        }
        match gesture {
            Some(Gesture::Keep(index)) => self.settle_on(index),
            Some(Gesture::Reject) => self.settle_marked(),
            Some(Gesture::Mark(index)) => self.mark(index),
            Some(Gesture::Alone(index)) => {
                self.outline(index);
                self.compare.solo = true;
            }
            None => {}
        }
    }
    /// One size for the whole series: the sharpness of its photos is only comparable then.
    fn compare_edge(&self, tiles: &[Rect], pixels_per_point: f32) -> u32 {
        let largest = tiles
            .iter()
            .fold(Vec2::ZERO, |size, tile| size.max(tile.size()));
        textures::thumbnail_edge(largest, pixels_per_point).clamp(800, 1600)
    }
    /// The photos of the scene at `at`, asked for before it is shown.
    pub(crate) fn preload_scene(&mut self, at: usize, bounds: Rect, ui: &egui::Ui) {
        let Some(scene) = self.scenes.get(at).cloned() else {
            return;
        };
        let pixels_per_point = ui.ctx().pixels_per_point();
        let photos = &self.photos[scene.clone()];
        let edge = if let [photo] = photos {
            crate::viewer::view_edge(
                photo,
                self.turns[scene.start],
                bounds.size(),
                pixels_per_point,
            )
        } else {
            let ratios: Vec<f32> = photos.iter().map(|p| p.aspect_ratio).collect();
            self.compare_edge(&tiles(bounds, &ratios), pixels_per_point)
        };
        for photo in photos {
            self.textures.immediate(photo.display_source(false), edge);
        }
    }
    fn compare_hint(&self, ui: &egui::Ui, rect: Rect) {
        let others = self.scene().len().saturating_sub(1);
        let key =
            |action| crate::shortcuts::label(&crate::shortcuts::binding(&self.settings, action));
        let click = if self.settings.swapped {
            t("Right click the photo to keep, the other {n} are rejected")
        } else {
            t("Click the photo to keep, the other {n} are rejected")
        };
        let reject = if self.compare.marked.is_empty() {
            t("{keys} or {click}: reject them all")
        } else {
            t("{keys} or {click}: reject the others")
        };
        let reject_click = if self.settings.swapped {
            t("left click")
        } else {
            t("right click")
        };
        let hint = [
            click.replace("{n}", &others.to_string()),
            t("Shift+click: keep several").into(),
            reject
                .replace("{keys}", &key(Action::Reject))
                .replace("{click}", reject_click),
            tf("{keys}: magnifier", &[("keys", &key(Action::Zoom))]),
        ]
        .join("   ·   ");
        ui.painter().text(
            rect.center_bottom() - egui::vec2(0., 4.),
            Align2::CENTER_BOTTOM,
            hint,
            FontId::proportional(14.),
            theme::DIM,
        );
    }
}

enum Gesture {
    Keep(usize),
    /// The same as the key: every photo that is not marked.
    Reject,
    Mark(usize),
    Alone(usize),
}

/// A short label over the bottom left of a photo.
pub(crate) fn chip(ui: &egui::Ui, photo: Rect, text: &str, color: egui::Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), FontId::proportional(14.), color);
    let size = galley.size() + egui::vec2(14., 6.);
    let at = photo.left_bottom() + egui::vec2(6., -6. - size.y);
    let rect = Rect::from_min_size(at, size);
    ui.painter()
        .rect_filled(rect, 7, egui::Color32::from_black_alpha(220));
    ui.painter()
        .galley(rect.min + egui::vec2(7., 3.), galley, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_use_the_window_and_never_overlap() {
        let bounds = Rect::from_min_size(egui::pos2(10., 40.), egui::vec2(1600., 900.));
        for count in 2..=sortypix_app::series::MAX_SERIES {
            for ratio in [0.66, 1., 1.5, 3.] {
                let tiles = tiles(bounds, &vec![ratio; count]);
                assert_eq!(tiles.len(), count);
                for (i, tile) in tiles.iter().enumerate() {
                    assert!(bounds.expand(0.5).contains_rect(*tile), "{count} {ratio}");
                    assert!(
                        tiles[..i]
                            .iter()
                            .all(|other| !other.shrink(0.5).intersects(tile.shrink(0.5)))
                    );
                }
            }
        }
        // Two landscapes on a wide screen stand side by side, two panoramas one above the other.
        let side = tiles(bounds, &[1.5, 1.5]);
        assert_eq!(side[0].top(), side[1].top());
        let stacked = tiles(bounds, &[4., 4.]);
        assert_eq!(stacked[0].left(), stacked[1].left());
    }
    #[test]
    fn the_sharpest_is_named_only_when_it_stands_out() {
        let (best, clear, blurred) = verdict(&[Some(1.), Some(8.), Some(7.)]).unwrap();
        assert_eq!((best, clear), (1, true));
        assert_eq!(blurred, [true, false, false]);
        let (best, clear, blurred) = verdict(&[Some(7.), Some(7.5), None]).unwrap();
        assert_eq!((best, clear), (1, false));
        assert_eq!(blurred, [false; 3]);
        assert_eq!(
            verdict(&[Some(2.), Some(2.)]).unwrap().0,
            0,
            "ties: the first"
        );
        assert!(verdict(&[None, None]).is_none());
    }
}
