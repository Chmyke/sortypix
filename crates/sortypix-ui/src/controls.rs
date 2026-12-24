use crate::{
    gallery::Gallery,
    shortcuts::{self, Action},
};
use eframe::egui;
use sortypix_app::worker::Command;
use sortypix_core::Decision;
use sortypix_i18n::t;
impl Gallery {
    pub(crate) fn shortcut_tip(&self, action: Action) -> String {
        let binding = shortcuts::binding(&self.settings, action);
        if binding.key.is_empty() {
            action.label().into()
        } else {
            format!("{} · {}", action.label(), shortcuts::label(&binding))
        }
    }
    /// The rotation control's tooltip, which says whether the file itself turns.
    pub(crate) fn rotate_tip(&self, index: usize) -> String {
        let written = self
            .photos
            .get(index)
            .is_some_and(|p| sortypix_app::rotation::method(p.display_source(false)).is_some());
        format!(
            "{} · {}\n{}",
            self.shortcut_tip(Action::RotateRight),
            t("Shift+click: rotate left"),
            if written {
                t("The file is turned, without loss")
            } else {
                t("RAW, HEIC and similar files are never changed: the turn is only shown")
            }
        )
    }
    pub(crate) fn keyboard(&mut self, ctx: &egui::Context) {
        if self.busy || self.shortcut_editor.open {
            return;
        }
        if self.ai_typing(ctx) {
            return;
        }
        let action = ctx.input(|i| {
            i.events.iter().find_map(|event| {
                if let egui::Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    repeat: false,
                    ..
                } = event
                {
                    shortcuts::resolve(&self.settings, *key, *modifiers)
                        .map(|action| (action, *key, *modifiers))
                } else {
                    None
                }
            })
        });
        if let Some((action, key, modifiers)) = action {
            ctx.input_mut(|i| i.consume_key(modifiers, key));
            self.perform(action, ctx);
        }
    }
    pub(crate) fn perform(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Open => self.choose(ctx.clone()),
            Action::OpenSource => {
                if let Some(root) = self.root.clone() {
                    self.open_explorer(root);
                }
            }
            Action::Refresh => {
                if self.root.is_some() {
                    self.send(Command::Refresh);
                }
            }
            Action::OpenKept => self.open_sorted_folder(Decision::Keep),
            Action::OpenRejected => self.open_sorted_folder(Decision::Reject),
            Action::Undo => self.undo(),
            Action::KeepAll | Action::RejectAll => self.decide(
                self.photos.iter().map(|p| p.id).collect(),
                if action == Action::KeepAll {
                    Decision::Keep
                } else {
                    Decision::Reject
                },
            ),
            Action::Keep if self.viewer && self.scene().len() > 1 => self.settle_on(self.selected),
            Action::Reject if self.comparing() => self.settle_marked(),
            // Nothing is decided on a series before its photos are seen, side by side.
            Action::Keep | Action::Reject if !self.viewer && self.scene().len() > 1 => {
                self.compare_from_grid()
            }
            Action::Keep | Action::Reject | Action::RotateRight | Action::RotateLeft => {
                if let Some(id) = self.current_id() {
                    match action {
                        Action::Keep => self.decide(vec![id], Decision::Keep),
                        Action::Reject => self.decide(vec![id], Decision::Reject),
                        _ => {
                            self.send(Command::Rotate(id, action == Action::RotateRight));
                        }
                    }
                }
            }
            Action::Collapse => {
                self.ai.card = None;
                if self.viewer && self.compare.solo && self.scene().len() > 1 {
                    self.compare.solo = false;
                    self.zoom = false;
                } else {
                    self.leave_viewer();
                }
            }
            // In a series: the outlined photo alone, then back side by side.
            Action::Expand if self.viewer && self.scene().len() > 1 => {
                self.compare.solo = !self.compare.solo;
                self.zoom = false;
                self.pan = egui::Vec2::ZERO;
            }
            Action::Expand if !self.photos.is_empty() && !self.viewer => self.enter_viewer(),
            Action::Zoom if self.viewer => {
                self.zoom = !self.zoom;
                self.pan = egui::Vec2::ZERO;
            }
            Action::Next | Action::Previous | Action::Down | Action::Up => {
                if self.viewer && matches!(action, Action::Down | Action::Up) {
                    return;
                }
                let last = self.photos.len().saturating_sub(1);
                if self.viewer {
                    let to = match action {
                        Action::Next => (self.selected + 1).min(last),
                        _ => self.selected.saturating_sub(1),
                    };
                    if self.scene().contains(&to) {
                        self.outline(to);
                    } else {
                        self.selected = to;
                        self.compare.solo = false;
                    }
                } else {
                    let at = crate::scenes::scene_at(&self.scenes, self.selected);
                    let to = match action {
                        Action::Down => self.layout.vertical(at, true),
                        Action::Up => self.layout.vertical(at, false),
                        Action::Next => at + 1,
                        _ => at.saturating_sub(1),
                    };
                    if let Some(scene) = self.scenes.get(to) {
                        self.selected = scene.start;
                    }
                }
                self.pan = egui::Vec2::ZERO;
                self.grid_scroll_to_focus = true;
            }
            Action::GroupSeries => self.toggle_series(),
            Action::PhotoCard => self.ai_card_shortcut(),
            _ => {}
        }
    }
}
