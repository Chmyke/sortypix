//! ROLE: Coordinates presentation, worker snapshots and keyboard commands.
//! OWNER: eframe owns Gallery; filesystem state stays on Worker.
use crate::textures::Textures;
use eframe::egui::{self, Color32, Rect};
use sortypix_app::{
    catalog::PhysicalPhoto,
    settings::Settings,
    worker::{Command, Worker},
};
use sortypix_core::{Decision, PhotoId};
use sortypix_i18n::{t, tf};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::Instant,
};
pub struct Gallery {
    pub(crate) worker: Worker,
    pub(crate) photos: Vec<PhysicalPhoto>,
    pub(crate) turns: Vec<u8>,
    pub(crate) settings: Settings,
    settings_path: PathBuf,
    pub(crate) restore_position: bool,
    pub(crate) scroll_offset: f32,
    /// After a refresh: the photo to keep at the top of the grid, and how much of its cell is
    /// above it. The selection does not move.
    pub(crate) anchor: Option<(PhotoId, f32)>,
    pub(crate) scroll_down: bool,
    pub(crate) grid_rect: egui::Rect,
    pub(crate) textures: Textures,
    pub(crate) root: Option<PathBuf>,
    pub(crate) selected: usize,
    pub(crate) viewer: bool,
    pub(crate) zoom: bool,
    pub(crate) pan: egui::Vec2,
    /// A command whose result the interface waits for (open, undo, rotate) is not handled yet.
    pub(crate) busy: bool,
    pub(crate) busy_since: Option<Instant>,
    /// Commands sent to the worker, every kind counted like `Snapshot.handled`.
    sent: u64,
    /// The command `busy` waits for.
    busy_seq: u64,
    /// Decisions sent and not yet in a snapshot: their photos have already left the grid, so
    /// gestures follow each other while the files move (slow USB drives, network folders).
    pub(crate) in_flight: Vec<(u64, Vec<PhotoId>)>,
    /// A decision was sent this frame: its photos leave the grid at the start of the next.
    hide_due: bool,
    /// Last sorting destination, lit briefly on its folder icon once the move happened.
    pub(crate) flash: Option<(Decision, Instant)>,
    /// Photos a refresh brought, outlined for a moment.
    pub(crate) fresh: Option<(std::collections::BTreeSet<PhotoId>, Instant)>,
    /// The undo command waiting for its snapshot (0: none): the photo it brings back is
    /// selected and shown.
    undo_seq: u64,
    pub(crate) notice: Option<(String, Instant)>,
    pub(crate) undo_count: usize,
    error: Option<String>,
    pub(crate) scanning: bool,
    chooser: Option<mpsc::Receiver<Result<Option<PathBuf>, String>>>,
    pub(crate) diagnostic: Option<crate::diagnostic::Diagnostic>,
    pub(crate) benchmark: Option<crate::benchmark::Benchmark>,
    pub(crate) session_probe: Option<crate::session_probe::Probe>,
    pub(crate) grid_scroll_to_focus: bool,
    pub(crate) visible_ready_sent: bool,
    pub(crate) catalog_final: bool,
    pub(crate) pending_transition: Option<sortypix_app::settings::Resume>,
    pub(crate) layout: crate::layout::Layout,
    pub(crate) shortcut_editor: crate::shortcuts::Editor,
    /// The worker's photos and turns in capture order, which `photos` shows in the chosen order.
    #[cfg(not(feature = "ai"))]
    base: (Vec<PhysicalPhoto>, Vec<u8>),
    #[cfg(not(feature = "ai"))]
    pub(crate) order_targets: crate::toolbar::OrderTargets,
    #[cfg(feature = "ai")]
    pub(crate) ai: crate::ai::Ai,
}
pub const ACCENT: Color32 = crate::theme::BLUE;
impl Gallery {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        folder: Option<PathBuf>,
        diagnostic: Option<PathBuf>,
        benchmark: bool,
    ) -> Self {
        let ctx = cc.egui_ctx.clone();
        crate::theme::apply(&ctx);
        let (path, cache) = if let Some(dir) = &diagnostic {
            (dir.join("settings.json"), dir.join("cache"))
        } else {
            (
                sortypix_app::settings::settings_path(),
                sortypix_app::settings::cache_dir(),
            )
        };
        let settings = Settings::load(&path);
        // The probes read English texts: they always run in English.
        sortypix_i18n::set(if diagnostic.is_some() {
            sortypix_i18n::Lang::En
        } else {
            settings.language()
        });
        let open = folder.or_else(|| settings.last_folder.clone());
        let wake_ctx = ctx.clone();
        let mut app = Self {
            worker: Worker::start(Arc::new(move || wake_ctx.request_repaint())),
            photos: Vec::new(),
            turns: Vec::new(),
            settings,
            textures: Textures::new(ctx, cache.join("v2")),
            settings_path: path,
            restore_position: false,
            scroll_offset: 0.,
            anchor: None,
            scroll_down: true,
            grid_rect: egui::Rect::NOTHING,
            root: None,
            selected: 0,
            viewer: false,
            zoom: false,
            pan: egui::Vec2::ZERO,
            busy: false,
            busy_since: None,
            sent: 0,
            busy_seq: 0,
            in_flight: Vec::new(),
            hide_due: false,
            flash: None,
            fresh: None,
            undo_seq: 0,
            notice: None,
            undo_count: 0,
            error: None,
            scanning: false,
            chooser: None,
            diagnostic: if benchmark {
                None
            } else {
                diagnostic.clone().map(crate::diagnostic::Diagnostic::new)
            },
            benchmark: if benchmark {
                diagnostic.map(crate::benchmark::Benchmark::new)
            } else {
                None
            },
            session_probe: None,
            grid_scroll_to_focus: false,
            visible_ready_sent: false,
            catalog_final: true,
            pending_transition: None,
            layout: Default::default(),
            shortcut_editor: Default::default(),
            #[cfg(not(feature = "ai"))]
            base: Default::default(),
            #[cfg(not(feature = "ai"))]
            order_targets: Default::default(),
            // Last: the worker and preview threads above must exist first (thread priorities).
            #[cfg(feature = "ai")]
            ai: crate::ai::Ai::new(&cache, cc),
        };
        if let Some(folder) = open {
            app.open(folder);
        }
        app
    }
    fn remember_window(&mut self, ctx: &egui::Context) {
        if self.diagnostic.is_some() || self.benchmark.is_some() || self.viewer {
            return;
        }
        let pixels_per_point = ctx.pixels_per_point();
        ctx.input(|i| {
            let v = i.viewport();
            if v.fullscreen == Some(true) || v.minimized == Some(true) {
                return;
            }
            if v.maximized == Some(true) {
                if let Some(window) = &mut self.settings.window {
                    window.maximized = true;
                }
            } else if let (Some(outer), Some(inner)) = (v.outer_rect, v.inner_rect) {
                let p = outer.min * pixels_per_point;
                self.settings.window = Some(sortypix_app::settings::Window {
                    position_pixels: [p.x, p.y],
                    size: [inner.width(), inner.height()],
                    maximized: false,
                });
            }
        });
    }
    pub(crate) fn send(&mut self, command: Command) -> bool {
        if self.busy {
            return false;
        }
        let decision = matches!(command, Command::Decide(..));
        match self.worker.commands.try_send(command) {
            Ok(()) => {
                self.sent += 1;
                if !decision {
                    self.busy = true;
                    self.busy_seq = self.sent;
                    self.busy_since = Some(Instant::now());
                }
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(e.to_string());
                false
            }
        }
    }
    fn open(&mut self, folder: PathBuf) {
        if self.busy {
            return;
        }
        self.restore_position = true;
        self.scroll_offset = 0.;
        self.scroll_down = true;
        self.viewer = false;
        self.selected = 0;
        self.textures.clear();
        self.visible_ready_sent = false;
        self.catalog_final = false;
        self.pending_transition = None;
        self.anchor = None;
        #[cfg(feature = "ai")]
        self.ai.folder_opened();
        self.send(Command::Open(folder));
    }
    pub(crate) fn decide(&mut self, ids: Vec<PhotoId>, decision: Decision) {
        if !ids.is_empty() {
            if self.send(Command::Decide(ids.clone(), decision)) {
                self.in_flight.push((self.sent, ids));
                self.undo_count += 1;
                // PITFALL: the grid may be drawing this frame from the current layout.
                self.hide_due = true;
            }
            self.pan = egui::Vec2::ZERO;
        }
    }
    /// Takes the photos of the decisions in flight out of the grid, keeping the selection on
    /// the same photo when it stays (else at the same place, like a snapshot).
    pub(crate) fn hide_in_flight(&mut self) {
        if self.in_flight.is_empty() {
            return;
        }
        let hidden: std::collections::BTreeSet<PhotoId> = self
            .in_flight
            .iter()
            .flat_map(|(_, ids)| ids.iter().copied())
            .collect();
        let (photos, turns, selected) = without(
            std::mem::take(&mut self.photos),
            std::mem::take(&mut self.turns),
            &hidden,
            self.selected,
        );
        self.photos = photos;
        self.turns = turns;
        self.selected = selected;
        self.layout.invalidate();
    }
    /// Shows the capture-ordered snapshot in the chosen file order.
    #[cfg(not(feature = "ai"))]
    pub(crate) fn arrange_files(&mut self) {
        let (photos, turns) = &self.base;
        let shown = sortypix_app::order::arrange(photos, self.settings.order);
        self.photos = shown.iter().map(|&i| photos[i].clone()).collect();
        self.turns = shown.iter().map(|&i| turns[i]).collect();
        self.layout.invalidate();
        self.hide_in_flight();
    }
    pub(crate) fn undo(&mut self) {
        if self.send(Command::Undo) {
            self.undo_seq = self.sent;
        }
    }
    pub(crate) fn current_id(&self) -> Option<PhotoId> {
        self.photos.get(self.selected).map(|p| p.id)
    }
    /// The photo at the top of the grid as it was last drawn. `None` at the very top, where
    /// photos that arrive above are the ones to show.
    pub(crate) fn grid_anchor(&self) -> Option<(PhotoId, f32)> {
        if self.viewer || self.scroll_offset <= 0. {
            return None;
        }
        let top = self.scroll_offset;
        let row = self.layout.visible(top, top).start;
        let index = self.layout.rows.get(row)?.start;
        let cell = self.layout.cells.get(index)?;
        let fraction = ((top - cell.top()) / cell.height()).clamp(0., 1.);
        Some((self.photos.get(index)?.id, fraction))
    }
    /// A refresh was answered: previews and analysis forget the files it read.
    fn refreshed(&mut self, found: sortypix_app::engine::Refreshed) {
        self.textures.files_changed(&found.read);
        #[cfg(feature = "ai")]
        self.ai.files_changed(&found.read);
        let notice =
            crate::feedback::refresh_notice(found.added, found.removed, !found.read.is_empty());
        self.notice = Some((notice, Instant::now()));
    }
    fn poll(&mut self, ctx: &egui::Context) {
        // Taken while the photos are still the ones the layout was made of.
        let anchor = self.grid_anchor();
        if std::mem::take(&mut self.hide_due) {
            self.hide_in_flight();
        }
        // Only the newest snapshot is shown: each one carries the whole catalog, so the
        // ones a burst of gestures queued behind it would be arranged for nothing.
        let mut newest = None;
        let mut refreshed = false;
        while let Ok(mut state) = self.worker.events.try_recv() {
            if let Some(found) = state.refreshed.take() {
                self.refreshed(found);
                self.anchor = anchor;
                refreshed = true;
            }
            if let Some(decision) = state.sorted {
                self.flash = Some((decision, Instant::now()));
            }
            if !state.changed.is_empty() {
                self.textures.files_changed(&state.changed);
                #[cfg(feature = "ai")]
                self.ai.files_changed(&state.changed);
            }
            if let Some(benchmark) = &mut self.benchmark {
                benchmark.observe_catalog(state.catalog_final);
            }
            if !self.catalog_final && state.catalog_final && self.root == state.root {
                self.pending_transition = self.settings.resume.clone();
            }
            newest = Some(state);
        }
        if let Some(state) = newest {
            let previous_id = self.photos.get(self.selected).map(|p| p.id);
            let before: std::collections::BTreeSet<PhotoId> =
                self.photos.iter().map(|p| p.id).collect();
            let undone = self.undo_seq > 0 && state.handled >= self.undo_seq;
            self.in_flight.retain(|(seq, _)| *seq > state.handled);
            self.photos = state.photos;
            self.layout.invalidate();
            self.turns = state.turns;
            self.root = state.root;
            self.undo_count = state.undo_count + self.in_flight.len();
            self.error = state.error;
            self.scanning = state.duplicates_scanning;
            self.catalog_final = state.catalog_final;
            // While the folder is listed, the worker cannot take a gesture yet.
            self.busy = state.listing || state.handled < self.busy_seq;
            self.busy_since = self
                .busy
                .then(|| self.busy_since.unwrap_or_else(Instant::now));
            #[cfg(not(feature = "ai"))]
            {
                self.base = (
                    std::mem::take(&mut self.photos),
                    std::mem::take(&mut self.turns),
                );
                self.arrange_files();
            }
            #[cfg(feature = "ai")]
            self.ai_snapshot();
            self.selected = previous_id
                .and_then(|id| self.photos.iter().position(|p| p.id == id))
                .unwrap_or(self.selected)
                .min(self.photos.len().saturating_sub(1));
            let arrived = arrivals(&before, &self.photos);
            if undone {
                self.undo_seq = 0;
                if let Some(&first) = arrived.first() {
                    self.selected = first;
                    self.grid_scroll_to_focus = true;
                }
            }
            if refreshed && !arrived.is_empty() {
                let ids = arrived.iter().map(|&i| self.photos[i].id).collect();
                self.fresh = Some((ids, Instant::now()));
            }
            if self.photos.is_empty() {
                self.viewer = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            }
            self.settings.last_folder = self.root.clone();
        }
        self.textures.poll(ctx);
        #[cfg(feature = "ai")]
        self.ai_frame(ctx);
        if !self.visible_ready_sent
            && self.root.is_some()
            && self.textures.loaded > 0
            && self.worker.commands.try_send(Command::VisibleReady).is_ok()
        {
            self.sent += 1;
            self.visible_ready_sent = true;
        }
        if let Some(receiver) = &self.chooser
            && let Ok(result) = receiver.try_recv()
        {
            self.chooser = None;
            match result {
                Ok(Some(folder)) => self.open(folder),
                Ok(None) => {}
                Err(error) => self.error = Some(error),
            }
        }
    }
    pub(crate) fn save_shortcuts(
        &mut self,
        previous: std::collections::BTreeMap<String, sortypix_app::settings::Shortcut>,
    ) {
        if let Err(error) = self.settings.save(&self.settings_path) {
            self.settings.shortcuts = previous;
            self.shortcut_editor.error = Some(tf(
                "Could not save shortcuts: {error}",
                &[("error", &error)],
            ));
        }
    }
    /// The person picks the interface language: it applies at once and is kept.
    pub(crate) fn choose_language(&mut self, lang: sortypix_i18n::Lang) {
        sortypix_i18n::set(lang);
        sortypix_i18n::remember(lang);
        self.settings.language = Some(lang.code().into());
        if let Err(error) = self.settings.save(&self.settings_path) {
            self.error = Some(tf(
                "Could not save the settings: {error}",
                &[("error", &error)],
            ));
        }
    }
    pub(crate) fn open_sorted_folder(&mut self, decision: Decision) {
        let Some(root) = &self.root else {
            return;
        };
        let folder = root.join(match decision {
            Decision::Keep => "keep",
            Decision::Reject => "rejected",
        });
        if !folder.is_dir() {
            self.error = Some(tf(
                "{folder} does not exist yet: sort a photo into it first.",
                &[("folder", &folder.display())],
            ));
            return;
        }
        self.open_explorer(folder);
    }
    pub(crate) fn open_explorer(&mut self, folder: PathBuf) {
        // The system file manager: Explorer, or the one the Linux desktop associates.
        let manager = if cfg!(windows) {
            "explorer.exe"
        } else {
            "xdg-open"
        };
        if let Err(error) = std::process::Command::new(manager).arg(folder).spawn() {
            self.error = Some(tf(
                "Could not open the folder: {error}",
                &[("error", &error)],
            ));
        }
    }
    pub(crate) fn choose(&mut self, ctx: egui::Context) {
        if self.chooser.is_some() {
            return;
        }
        let (send, receive) = mpsc::channel();
        self.chooser = Some(receive);
        std::thread::spawn(move || {
            let _ = send.send(sortypix_app::dialog::choose_folder());
            ctx.request_repaint();
        });
    }
}
impl Gallery {
    fn contents(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        self.remember_window(&ctx);
        self.keyboard(&ctx);
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(folder) = dropped
            && folder.is_dir()
            && !self.shortcut_editor.open
        {
            self.open(folder);
        }
        self.toolbar(ui);
        if self.root.is_none() {
            self.empty_screen(ui);
        } else {
            self.textures.begin_frame();
            if self.viewer {
                self.viewer(ui);
            } else {
                self.grid(ui);
            }
            self.textures.finish_frame();
        }
        let now = Instant::now();
        let notice = self
            .notice
            .as_ref()
            .filter(|(_, at)| crate::feedback::notice_shown(*at, now))
            .map(|(text, _)| text.as_str());
        crate::feedback::overlay(&ctx, &mut self.error, notice);
        #[cfg(feature = "ai")]
        self.ai_card(&ctx);
        self.shortcut_dialog(&ctx);
        self.run_diagnostic(&ctx);
        self.run_session_probe(&ctx);
        self.schedule_repaint(&ctx, now);
    }
    /// The application sleeps between events: the worker and the preview threads wake it,
    /// and what changes on its own (glow, busy state, notice, a probe) names its deadline.
    fn schedule_repaint(&self, ctx: &egui::Context, now: Instant) {
        if let Some((_, at)) = self.flash
            && crate::feedback::glow(at, now) > 0.
        {
            ctx.request_repaint_after(crate::feedback::GLOW_FRAME);
        }
        if let Some(since) = self.busy_since.filter(|_| self.busy)
            && !crate::feedback::busy_shown(Some(since), now)
        {
            ctx.request_repaint_after(
                crate::feedback::BUSY_DELAY.saturating_sub(now.saturating_duration_since(since)),
            );
        }
        if let Some((_, at)) = self.notice
            && crate::feedback::notice_shown(at, now)
        {
            ctx.request_repaint_after(
                crate::feedback::NOTICE.saturating_sub(now.saturating_duration_since(at)),
            );
        }
        if let Some((_, at)) = self.fresh
            && crate::feedback::fresh(at, now) > 0.
        {
            ctx.request_repaint_after(crate::feedback::GLOW_FRAME);
        }
        if self.hide_due {
            ctx.request_repaint();
        }
        // The probes step once per frame and wait on their own clocks.
        if self.diagnostic.is_some() || self.session_probe.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}
impl Gallery {
    fn empty_screen(&mut self, ui: &mut egui::Ui) {
        ui.add_space(ui.available_height() * 0.2);
        ui.vertical_centered(|ui| {
            ui.heading(t("Open a photo folder"));
            ui.add_space(12.);
            ui.label(t(
                "Drop a folder of photos here, or open one to start sorting.",
            ));
            ui.add_space(20.);
            if ui.button(t("Open folder")).clicked() {
                self.choose(ui.ctx().clone());
            }
            ui.add_space(28.);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(48., 64.), egui::Sense::hover());
            crate::mouse::paint(
                ui.painter(),
                Rect::from_center_size(rect.center(), crate::mouse::visual_size(64.)),
                self.settings.swapped,
            );
            ui.add_space(8.);
            for line in crate::mouse::legend(self.settings.swapped) {
                ui.label(line);
            }
            ui.label(self.shortcut_tip(crate::shortcuts::Action::Undo));
            ui.add_space(20.);
            ui.weak(t(
                "Nothing is deleted. Keep and reject move photos into separate folders.",
            ));
        });
    }
}
impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        egui::Frame::new()
            .fill(crate::theme::BG)
            .inner_margin(egui::Margin {
                left: 8,
                right: 8,
                top: 4,
                bottom: 4,
            })
            .show(ui, |ui| {
                // The background covers the whole window, even where nothing is drawn.
                ui.set_min_size(ui.available_size());
                ui.spacing_mut().item_spacing.y = 4.;
                self.contents(ui);
            });
        self.run_benchmark(ui.ctx(), frame.info().cpu_usage);
    }
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        crate::theme::BG.to_normalized_gamma_f32()
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.viewer
            && let Some(photo) = self.photos.get(self.selected)
            && let Some(root) = &self.root
        {
            self.settings.resume = Some(sortypix_app::settings::Resume {
                folder: root.clone(),
                photo: photo.display_source(false).to_path_buf(),
                index: self.selected,
                fraction: 0.,
            });
        }
        if let Some(d) = &self.diagnostic {
            d.record_incomplete(self.photos.len(), self.undo_count, self.viewer);
        }
        let _ = self.settings.save(&self.settings_path);
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if let Some(d) = &mut self.diagnostic {
            d.inject(input);
        }
        if !self.viewer && !self.shortcut_editor.open {
            crate::grid::resize_input(
                input,
                ctx.input(|i| i.pointer.hover_pos()),
                self.grid_rect,
                &mut self.settings.thumbnail_size,
            );
        }
    }
}
/// Indexes, in display order, of the photos that were not in `before`.
fn arrivals(before: &std::collections::BTreeSet<PhotoId>, photos: &[PhysicalPhoto]) -> Vec<usize> {
    if before.is_empty() {
        return Vec::new();
    }
    (0..photos.len())
        .filter(|&i| !before.contains(&photos[i].id))
        .collect()
}
/// `photos` and their `turns` without `hidden`; the selection stays on the same photo when it
/// stays, else at the same place.
fn without(
    photos: Vec<PhysicalPhoto>,
    turns: Vec<u8>,
    hidden: &std::collections::BTreeSet<PhotoId>,
    selected: usize,
) -> (Vec<PhysicalPhoto>, Vec<u8>, usize) {
    let current = photos.get(selected).map(|p| p.id);
    let (photos, turns): (Vec<_>, Vec<_>) = photos
        .into_iter()
        .zip(turns)
        .filter(|(photo, _)| !hidden.contains(&photo.id))
        .unzip();
    let selected = current
        .and_then(|id| photos.iter().position(|p| p.id == id))
        .unwrap_or(selected)
        .min(photos.len().saturating_sub(1));
    (photos, turns, selected)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_in_flight_leave_with_their_turns_and_the_next_photo_takes_the_place() {
        let photo = |id| PhysicalPhoto {
            id: PhotoId(id),
            members: vec![PathBuf::from(format!("{id}.jpg"))].into(),
            modified: 0,
            aspect_ratio: 1.5,
            capture_time: None,
            bytes: 0,
        };
        let photos: Vec<_> = (0..4).map(photo).collect();
        let hidden = [PhotoId(1)].into_iter().collect();
        let (left, turns, selected) = without(photos.clone(), vec![0, 1, 2, 3], &hidden, 1);
        assert_eq!(left.iter().map(|p| p.id.0).collect::<Vec<_>>(), [0, 2, 3]);
        assert_eq!(turns, [0, 2, 3]);
        assert_eq!(selected, 1, "the next photo comes under the pointer");
        // A photo before the selection leaves: the selection follows its photo.
        let (_, _, selected) = without(photos.clone(), vec![0; 4], &hidden, 3);
        assert_eq!(selected, 2);
        // The last photos leave: the selection stays in range.
        let all = (0..4).map(PhotoId).collect();
        let (left, _, selected) = without(photos, vec![0; 4], &all, 3);
        assert!(left.is_empty());
        assert_eq!(selected, 0);
    }
    #[test]
    fn photos_brought_back_or_found_are_located_in_display_order() {
        let photo = |id| PhysicalPhoto {
            id: PhotoId(id),
            members: vec![PathBuf::from(format!("{id}.jpg"))].into(),
            modified: 0,
            aspect_ratio: 1.5,
            capture_time: None,
            bytes: 0,
        };
        let shown: Vec<_> = [4, 0, 7, 1, 9].into_iter().map(photo).collect();
        let before = [0, 1, 4].into_iter().map(PhotoId).collect();
        assert_eq!(arrivals(&before, &shown), [2, 4]);
        // A folder that just opened brings nothing to point at.
        assert!(arrivals(&Default::default(), &shown).is_empty());
    }
}
