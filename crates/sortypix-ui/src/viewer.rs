use crate::{
    commands::{UiCommand, click},
    gallery::Gallery,
    textures,
};
use eframe::egui::{self, Color32, Rect, Sense};
use sortypix_app::worker::Command;
use sortypix_core::Decision;
use sortypix_i18n::t;
impl Gallery {
    pub(crate) fn viewer(&mut self, ui: &mut egui::Ui) {
        if self.comparing() {
            return self.compare_view(ui);
        }
        let Some(photo) = self.photos.get(self.selected).cloned() else {
            return;
        };
        let scene = self.scene();
        let turns = self.turns[self.selected];
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let pixels_per_point = ui.ctx().pixels_per_point();
        let fit_source = photo.display_source(false);
        let fit_edge = view_edge(&photo, turns, rect.size(), pixels_per_point);
        let native_source = photo.display_source(true);
        let preview_only = self.zoom
            && self.textures.error(native_source, 0).is_some()
            && fit_source != native_source;
        let source = if self.zoom && !preview_only {
            native_source
        } else {
            fit_source
        };
        // Native pixels only for 100% zoom; the fitted view keeps showing meanwhile.
        let (picture, is_native) = if self.zoom {
            let requested = self.textures.immediate(source, 0);
            if self.textures.cached(source, 0).is_some() {
                (requested, true)
            } else {
                (
                    self.textures.cached(fit_source, fit_edge).or(requested),
                    false,
                )
            }
        } else {
            (self.textures.immediate(fit_source, fit_edge), false)
        };
        if let Some(texture) = picture {
            let native = if turns % 2 == 1 {
                egui::vec2(texture.size_vec2().y, texture.size_vec2().x)
            } else {
                texture.size_vec2()
            };
            let size = if is_native {
                native / pixels_per_point
            } else {
                textures::fit(texture.size_vec2(), rect.size(), turns)
            };
            if self.zoom && response.dragged() {
                self.pan += response.drag_delta();
            }
            let bound = (size - rect.size()).max(egui::Vec2::ZERO) * 0.5;
            self.pan = self.pan.clamp(-bound, bound);
            textures::paint(
                &ui.painter().with_clip_rect(rect),
                Rect::from_center_size(rect.center() + self.pan, size),
                &texture,
                turns,
            );
        } else {
            let text = self
                .textures
                .error(source, if self.zoom { 0 } else { fit_edge })
                .unwrap_or(t("Loading full resolution…"));
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(16.),
                crate::theme::DIM,
            );
        }
        if preview_only {
            ui.painter().text(
                rect.left_top() + egui::vec2(12., 12.),
                egui::Align2::LEFT_TOP,
                t("JPEG preview · RAW native resolution unavailable"),
                egui::FontId::proportional(14.),
                crate::theme::AMBER,
            );
        }
        let collapse_rect = crate::icons::corner(rect);
        let collapse = corner_button(
            ui,
            collapse_rect,
            ("collapse", photo.id.0),
            crate::icons::Icon::Contract,
        );
        if let Some(d) = &mut self.diagnostic {
            d.collapse_target = Some(collapse_rect.center());
        }
        if let Some(rotate_rect) = crate::icons::left_corner(rect) {
            let rotate = corner_button(
                ui,
                rotate_rect,
                ("rotate", photo.id.0),
                crate::icons::Icon::Rotate,
            );
            if rotate
                .on_hover_text(self.rotate_tip(self.selected))
                .clicked()
                && !self.shortcut_editor.open
            {
                let right = !ui.input(|i| i.modifiers.shift);
                self.send(Command::Rotate(photo.id, right));
                return;
            }
        }
        if collapse
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(self.shortcut_tip(crate::shortcuts::Action::Collapse))
            .clicked()
        {
            self.perform(crate::shortcuts::Action::Collapse, ui.ctx());
            return;
        }
        // One photo of a series, looked at alone.
        if scene.len() > 1 {
            let place = format!("{} / {}", self.selected - scene.start + 1, scene.len());
            crate::compare::chip(
                ui,
                rect.shrink2(egui::vec2(48., 0.)),
                &place,
                crate::theme::TEXT,
            );
        }
        if !self.busy
            && !self.shortcut_editor.open
            && (response.clicked() || response.secondary_clicked() || response.middle_clicked())
            && !self.zoom
        {
            match click(
                photo.id,
                response.secondary_clicked(),
                self.settings.swapped,
                ui.input(|i| i.modifiers.ctrl),
                response.middle_clicked(),
                response.dragged(),
            ) {
                Some(UiCommand::Decide(_, Decision::Keep)) if scene.len() > 1 => {
                    self.settle_on(self.selected)
                }
                Some(UiCommand::Decide(id, decision)) => self.decide(vec![id], decision),
                Some(UiCommand::RejectThrough(_)) => self.decide(
                    self.photos[..scene.end].iter().map(|p| p.id).collect(),
                    Decision::Reject,
                ),
                None => {}
            }
        }
        self.preload_around(rect, ui);
    }
}

impl Gallery {
    /// A decision shows the next scene: the one after it comes second, the previous last.
    pub(crate) fn preload_around(&mut self, bounds: Rect, ui: &egui::Ui) {
        let at = crate::scenes::scene_at(&self.scenes, self.selected);
        self.preload_scene(at + 1, bounds, ui);
        let screen = textures::thumbnail_edge(bounds.size(), ui.ctx().pixels_per_point());
        if textures::preload_second_ahead(screen) {
            self.preload_scene(at + 2, bounds, ui);
        }
        if at > 0 {
            self.preload_scene(at - 1, bounds, ui);
        }
    }
}

/// Bucket for `photo` fitted to `bounds`, from its catalog proportions.
pub(crate) fn view_edge(
    photo: &sortypix_app::catalog::PhysicalPhoto,
    turns: u8,
    bounds: egui::Vec2,
    pixels_per_point: f32,
) -> u32 {
    let fitted = textures::fit(egui::vec2(photo.aspect_ratio, 1.), bounds, turns);
    textures::view_edge(photo.display_source(false), fitted, pixels_per_point)
}

/// Permanent corner control of the full-screen view; never sorts the photo.
pub(crate) fn corner_button(
    ui: &mut egui::Ui,
    rect: Rect,
    salt: (&str, u64),
    icon: crate::icons::Icon,
) -> egui::Response {
    let response = ui.interact(rect, ui.id().with(salt), Sense::click());
    ui.painter()
        .rect_filled(rect, 7, Color32::from_black_alpha(220));
    crate::icons::paint(
        ui.painter(),
        rect,
        icon,
        if response.hovered() {
            crate::theme::BLUE
        } else {
            crate::theme::TEXT
        },
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
