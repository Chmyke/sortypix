use crate::{
    gallery::Gallery,
    icons::{self, Icon},
    shortcuts::Action,
    theme,
};
use eframe::egui::{self, RichText, Sense, Stroke};
use sortypix_core::Decision;
use sortypix_i18n::{t, tn};
use std::time::Instant;
impl Gallery {
    pub(crate) fn toolbar(&mut self, ui: &mut egui::Ui) {
        let now = Instant::now();
        let busy = crate::feedback::busy_shown(self.busy_since, now);
        let glow = |target: Decision, flash: Option<(Decision, Instant)>| {
            flash
                .filter(|(decision, _)| *decision == target)
                .map_or(0., |(_, at)| crate::feedback::glow(at, now))
        };
        // Why a control is greyed out, said in its tooltip.
        let wait = busy.then(|| t("Sortypix is busy: wait a moment"));
        let no_folder = self.root.is_none().then(|| t("Open a folder first"));
        let no_photos = wait
            .or(no_folder)
            .or(self.photos.is_empty().then(|| t("No photos left to sort")));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            ui.set_min_height(32.);
            if icons::button(ui, Icon::Folder, &self.shortcut_tip(Action::Open), wait).clicked() {
                self.choose(ui.ctx().clone());
            }
            for (icon, action, lit) in [
                (Icon::SourceFolder, Action::OpenSource, 0.),
                (
                    Icon::KeptFolder,
                    Action::OpenKept,
                    glow(Decision::Keep, self.flash),
                ),
                (
                    Icon::RejectedFolder,
                    Action::OpenRejected,
                    glow(Decision::Reject, self.flash),
                ),
            ] {
                if icons::lit_button(ui, icon, &self.shortcut_tip(action), no_folder, lit).clicked()
                {
                    self.perform(action, ui.ctx());
                }
            }
            let refresh = icons::button(
                ui,
                Icon::Refresh,
                &self.shortcut_tip(Action::Refresh),
                wait.or(no_folder),
            );
            if let Some(d) = &mut self.diagnostic {
                d.refresh_target = Some(refresh.rect.center());
            }
            if refresh.clicked() {
                self.perform(Action::Refresh, ui.ctx());
            }
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let help = icons::button(
                    ui,
                    Icon::Keyboard,
                    t("Settings: language, shortcuts, mouse"),
                    None,
                );
                if let Some(d) = &mut self.diagnostic {
                    d.help_target = Some(help.rect.center());
                }
                if help.clicked() {
                    self.shortcut_editor.open = true;
                }
                ui.separator();
                for (icon, action) in [
                    (Icon::RejectAll, Action::RejectAll),
                    (Icon::KeepAll, Action::KeepAll),
                ] {
                    let response = icons::button(ui, icon, &self.shortcut_tip(action), no_photos);
                    if let Some(d) = &mut self.diagnostic {
                        if action == Action::KeepAll {
                            d.keep_all_target = Some(response.rect.center());
                        } else {
                            d.reject_all_target = Some(response.rect.center());
                        }
                    }
                    if response.clicked() {
                        self.perform(action, ui.ctx());
                    }
                }
                let (mouse, response) =
                    ui.allocate_exact_size(egui::vec2(32., 32.), Sense::click());
                if response.clicked() {
                    self.settings.swapped = !self.settings.swapped;
                    let [left, right] = crate::mouse::legend(self.settings.swapped);
                    self.notice =
                        Some((format!("{} · {left} · {right}", t("Buttons swapped")), now));
                }
                if let Some(d) = &mut self.diagnostic {
                    d.mouse_target = Some(mouse.center());
                }
                crate::mouse::paint(
                    ui.painter(),
                    egui::Rect::from_center_size(mouse.center(), crate::mouse::visual_size(32.)),
                    self.settings.swapped,
                );
                let [left, right] = crate::mouse::legend(self.settings.swapped);
                let keys = format!(
                    "{}\n{}",
                    self.shortcut_tip(Action::Keep),
                    self.shortcut_tip(Action::Reject)
                );
                response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!(
                        "{left} · {right}\n{}\n{keys}\n{}",
                        crate::mouse::reject_up_to_here(),
                        t("Click to swap buttons")
                    ));
                ui.separator();
                if self.viewer {
                    if icons::button(
                        ui,
                        if self.zoom { Icon::Fit } else { Icon::Zoom },
                        &self.shortcut_tip(Action::Zoom),
                        None,
                    )
                    .clicked()
                    {
                        self.zoom = !self.zoom;
                        self.pan = egui::Vec2::ZERO;
                    }
                } else {
                    let size = &mut self.settings.thumbnail_size;
                    size_marker(ui, Icon::ThumbLarge, size, 1.);
                    size_slider(ui, size);
                    size_marker(ui, Icon::ThumbSmall, size, -1.);
                    #[cfg(feature = "ai")]
                    self.ai_order_menu(ui);
                    #[cfg(not(feature = "ai"))]
                    self.order_menu(ui);
                }
                ui.separator();
                let undo = icons::button(
                    ui,
                    Icon::Undo,
                    &format!("{} ({})", self.shortcut_tip(Action::Undo), self.undo_count),
                    wait.or((self.undo_count == 0).then(|| t("Nothing to undo yet"))),
                );
                if let Some(badge) = crate::feedback::undo_badge(self.undo_count) {
                    ui.painter().text(
                        undo.rect.right_top() + egui::vec2(-1., 1.),
                        egui::Align2::RIGHT_TOP,
                        badge,
                        egui::FontId::monospace(9.),
                        theme::DIM,
                    );
                }
                if undo.clicked() {
                    self.undo();
                }
                #[cfg(feature = "ai")]
                self.ai_controls(ui, busy);
                if busy || self.scanning {
                    crate::feedback::slow_spinner(ui).on_hover_text(if self.scanning {
                        t("Checking exact copies…")
                    } else {
                        t("Working…")
                    });
                } else if self.viewer {
                    ui.monospace(crate::feedback::position_label(
                        self.selected,
                        self.photos.len(),
                    ))
                    .on_hover_text(t("Position among the photos remaining"));
                } else {
                    #[cfg(feature = "ai")]
                    let count = self
                        .ai_count_label()
                        .unwrap_or_else(|| photo_count_label(self.photos.len()));
                    #[cfg(not(feature = "ai"))]
                    let count = photo_count_label(self.photos.len());
                    ui.monospace(count).on_hover_text(t("Photos remaining"));
                }
                #[cfg(feature = "ai")]
                self.ai_search_field(ui);
                let name = self
                    .root
                    .as_ref()
                    .map(|p| {
                        p.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    })
                    .unwrap_or_else(|| t("Open a photo folder").into());
                // The folder name takes whatever width the controls leave.
                ui.add_sized(
                    [ui.available_width().max(12.), 32.],
                    egui::Label::new(egui::RichText::new(&name).color(theme::DIM))
                        .truncate()
                        .halign(egui::Align::Min),
                )
                .on_hover_text(&name);
            });
        });
        let _separator = ui.add(egui::Separator::default().spacing(4.));
        #[cfg(feature = "ai")]
        self.ai_progress_line(ui, _separator.rect);
    }
}

/// One step of thumbnail size: a click on a size square, a wheel notch.
const SIZE_STEP: f32 = 1.25;
/// Wheel distance of one notch, in points (egui's line scroll speed).
const NOTCH: f32 = 40.;
/// The thumbnail size after `notches` steps (negative: smaller), within the allowed sizes.
pub(crate) fn step_size(size: f32, notches: f32) -> f32 {
    (size * SIZE_STEP.powf(notches)).clamp(
        sortypix_app::settings::MIN_THUMBNAIL_SIZE,
        sortypix_app::settings::MAX_THUMBNAIL_SIZE,
    )
}
/// Small or large square beside the size slider: a click takes one step down or up.
fn size_marker(ui: &mut egui::Ui, icon: Icon, size: &mut f32, direction: f32) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(16., 24.), Sense::click());
    let color = if response.hovered() {
        theme::BLUE
    } else {
        theme::DIM
    };
    icons::paint(ui.painter(), rect, icon, color);
    let tip = if direction > 0. {
        t("Larger thumbnails")
    } else {
        t("Smaller thumbnails")
    };
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tip)
        .clicked()
    {
        *size = step_size(*size, direction);
    }
}
fn size_slider(ui: &mut egui::Ui, size: &mut f32) -> egui::Response {
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = 90.;
            ui.visuals_mut().widgets.inactive.bg_fill = theme::SLIDER_TRACK;
            ui.add(
                egui::Slider::new(
                    size,
                    sortypix_app::settings::MIN_THUMBNAIL_SIZE
                        ..=sortypix_app::settings::MAX_THUMBNAIL_SIZE,
                )
                .logarithmic(true)
                .trailing_fill(true)
                .show_value(false),
            )
        })
        .inner;
    if response.hovered() {
        let delta = ui.input_mut(|i| {
            let delta = i.smooth_scroll_delta.y;
            i.smooth_scroll_delta.y = 0.;
            delta
        });
        if delta != 0. {
            *size = step_size(*size, delta / NOTCH);
        }
    }
    response.on_hover_text(t("Thumbnail size · Scroll to resize"))
}
fn photo_count_label(count: usize) -> String {
    tn(count, "{n} photo", "{n} photos")
}
/// A menu entry with a check mark when chosen; returns (clicked, centre) for the diagnostics.
pub(crate) fn menu_entry(
    ui: &mut egui::Ui,
    label: &str,
    checked: bool,
    enabled: bool,
) -> (bool, egui::Pos2) {
    // The default fonts have no check mark glyph: it is drawn in the left padding.
    let text = RichText::new(format!("     {label}"));
    let text = if checked {
        text.color(theme::BLUE)
    } else {
        text
    };
    let response = ui.add_enabled(enabled, egui::Button::new(text).frame(false));
    if checked {
        let c = response.rect.left_center() + egui::vec2(9., 0.);
        let stroke = Stroke::new(1.6, theme::BLUE);
        let points = vec![
            c + egui::vec2(-4., 0.),
            c + egui::vec2(-1.5, 3.),
            c + egui::vec2(4., -3.5),
        ];
        ui.painter().add(egui::Shape::line(points, stroke));
    }
    (response.clicked(), response.rect.center())
}
#[cfg(not(feature = "ai"))]
impl Gallery {
    /// Date, name or size order (Sortypix AI has its own menu with its orders).
    fn order_menu(&mut self, ui: &mut egui::Ui) {
        use sortypix_app::order::FileOrder;
        let current = self.settings.order;
        let icon = if matches!(current, FileOrder::Newest | FileOrder::Largest) {
            Icon::Descending
        } else {
            Icon::Ascending
        };
        let tip = format!("{} · {}", current.label(), t("Change the order"));
        let response = icons::button(ui, icon, &tip, None);
        self.order_targets.button = Some(response.rect.center());
        let mut entries = Vec::new();
        let mut chosen = None;
        egui::Popup::menu(&response).show(|ui| {
            ui.spacing_mut().button_padding = egui::vec2(10., 4.);
            ui.spacing_mut().item_spacing.y = 2.;
            for order in FileOrder::ALL {
                let (clicked, at) = menu_entry(ui, order.label(), order == current, true);
                entries.push((order, at));
                if clicked {
                    chosen = Some(order);
                }
            }
        });
        self.order_targets.entries = entries;
        if let Some(order) = chosen {
            self.settings.set_order(order);
            self.arrange_files();
            self.selected = 0;
            self.grid_scroll_to_focus = true;
        }
    }
}
#[cfg(not(feature = "ai"))]
/// Where the order menu was drawn last frame, for the native diagnostic.
#[derive(Default)]
pub(crate) struct OrderTargets {
    pub button: Option<egui::Pos2>,
    pub entries: Vec<(sortypix_app::order::FileOrder, egui::Pos2)>,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_controls_remain_explicit_and_contrasted() {
        assert_eq!(photo_count_label(0), "0 photos");
        assert_eq!(photo_count_label(1), "1 photo");
        assert_eq!(photo_count_label(2000), "2000 photos");
        // A click or a notch is a visible step; the bounds hold.
        assert_eq!(step_size(200., 1.), 250.);
        assert_eq!(step_size(250., -1.), 200.);
        assert_eq!(
            step_size(sortypix_app::settings::MAX_THUMBNAIL_SIZE, 1.),
            sortypix_app::settings::MAX_THUMBNAIL_SIZE
        );
        let mouse = crate::mouse::visual_size(32.);
        assert_eq!(mouse.y, 32.);
        assert!(mouse.x < 22.);
        let track = crate::theme::SLIDER_TRACK;
        let background = crate::theme::BG;
        let contrast = i16::from(track.r()) - i16::from(background.r()) + i16::from(track.g())
            - i16::from(background.g())
            + i16::from(track.b())
            - i16::from(background.b());
        assert!(contrast > 100);
    }
    #[test]
    fn wheel_resizes_only_the_hovered_slider_and_is_consumed() {
        let ctx = egui::Context::default();
        let mut size = 190.;
        let mut position = egui::Pos2::ZERO;
        for frame in 0..4 {
            let wheel = frame >= 2;
            let hovered = frame != 3;
            let mut events = vec![egui::Event::PointerMoved(if hovered {
                position
            } else {
                egui::pos2(500., 400.)
            })];
            if wheel {
                events.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0., 1.),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::default(),
                });
            }
            let before = size;
            let output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let response = size_slider(ui, &mut size);
                    position = response.rect.center();
                    if frame == 2 {
                        assert!(size > before);
                        assert_eq!(ui.input(|i| i.smooth_scroll_delta.y), 0.);
                    }
                    if frame == 3 {
                        assert_eq!(size, before);
                    }
                },
            );
            output.drop_without_applying_deltas();
        }
    }
}
