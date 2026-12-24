//! ROLE: Coordinates presentation, worker snapshots and keyboard commands.
//! OWNER: eframe owns Gallery; filesystem state stays on Worker.
use crate::textures::Textures;
use eframe::egui::{self, Color32, Rect};
use sortypix_app::{
    catalog::PhysicalPhoto,
    settings::Settings,
    similar::Scout,
    worker::{Command, Worker},
};
use sortypix_core::{Choice, Decision, PhotoId, all};
use sortypix_i18n::{t, tf};
use std::{
    collections::HashSet,
    ops::Range,
    path::PathBuf,
    sync::{Arc, mpsc},
    time::Instant,
};
pub struct Gallery {
    pub(crate) worker: Worker,
    pub(crate) photos: Vec<PhysicalPhoto>,
    pub(crate) turns: Vec<u8>,
    /// What each cell of the grid holds: a photo or a series, as ranges of `photos`.
    pub(crate) scenes: Vec<Range<usize>>,
    series: Arc<crate::scenes::Series>,
    /// Finds the series in the background; `scouted`: the photos it was given.
    scout: Scout,
    scouted: HashSet<PhotoId>,
    /// Series found and not shown yet, with the photo that was selected then.
    found: Option<(sortypix_app::similar::Found, Option<PhotoId>)>,
    pub(crate) compare: crate::compare::Compare,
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
    /// Index in `photos`; the grid outlines the scene that holds it.
    pub(crate) selected: usize,
    pub(crate) viewer: bool,
    /// Full screen to enter or leave at the end of the frame.
    fullscreen: Option<bool>,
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
    /// Last sorting destinations, lit briefly on their folder icons once the move happened.
    pub(crate) flash: Option<(Vec<Decision>, Instant)>,
    /// Photos a refresh brought, outlined for a moment.
    pub(crate) fresh: Option<(std::collections::BTreeSet<PhotoId>, Instant)>,
    /// The undo command waiting for its snapshot (0: none): the photo it brings back is
    /// selected and shown.
    undo_seq: u64,
    pub(crate) notice: Option<(String, Instant)>,
    pub(crate) undo_count: usize,
    pub(crate) error: Option<String>,
    pub(crate) scanning: bool,
    chooser: Option<mpsc::Receiver<Result<Option<PathBuf>, String>>>,
    pub(crate) diagnostic: Option<crate::diagnostic::Diagnostic>,
    pub(crate) benchmark: Option<crate::benchmark::Benchmark>,
    pub(crate) session_probe: Option<crate::session_probe::Probe>,
    pub(crate) play: Option<crate::play::Play>,
    pub(crate) grid_scroll_to_focus: bool,
    pub(crate) visible_ready_sent: bool,
    pub(crate) catalog_final: bool,
    pub(crate) pending_transition: Option<sortypix_app::settings::Resume>,
    pub(crate) layout: crate::layout::Layout,
    pub(crate) shortcut_editor: crate::shortcuts::Editor,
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
        let mut settings = Settings::load(&path);
        // The probes check the gestures of single photos on pictures that all look alike;
        // `--play` turns the series back on.
        settings.group_series &= diagnostic.is_none();
        // The probes read English texts: they always run in English.
        sortypix_i18n::set(if diagnostic.is_some() {
            sortypix_i18n::Lang::En
        } else {
            settings.language()
        });
        let open = folder.or_else(|| settings.last_folder.clone());
        let wake_ctx = ctx.clone();
        let found_ctx = ctx.clone();
        let mut app = Self {
            worker: Worker::start(Arc::new(move || wake_ctx.request_repaint())),
            photos: Vec::new(),
            turns: Vec::new(),
            scenes: Vec::new(),
            series: Default::default(),
            scout: Scout::start(Arc::new(move || found_ctx.request_repaint())),
            scouted: HashSet::new(),
            found: None,
            compare: Default::default(),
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
            fullscreen: None,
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
            play: None,
            grid_scroll_to_focus: false,
            visible_ready_sent: false,
            catalog_final: true,
            pending_transition: None,
            layout: Default::default(),
            shortcut_editor: Default::default(),
            // Last: the worker and preview threads above must exist first (thread priorities).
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
        let decision = matches!(command, Command::Sort(..));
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
        self.compare = Default::default();
        self.scouted.clear();
        self.found = None;
        self.selected = 0;
        self.textures.clear();
        self.visible_ready_sent = false;
        self.catalog_final = false;
        self.pending_transition = None;
        self.anchor = None;
        self.ai.folder_opened();
        self.send(Command::Open(folder));
    }
    pub(crate) fn decide(&mut self, ids: Vec<PhotoId>, decision: Decision) {
        self.sort(all(&ids, decision));
    }
    /// Sorts photos, each its own way, in one gesture.
    pub(crate) fn sort(&mut self, choices: Vec<Choice>) {
        if !choices.is_empty() {
            let ids = choices.iter().map(|(id, _)| *id).collect();
            if self.send(Command::Sort(choices)) {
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
        self.scenes = self.shown_series().scenes(self.photos.iter().map(|p| p.id));
        self.layout.invalidate();
    }
    /// Shows these photos (display order), each series gathered where its first one is.
    pub(crate) fn show(&mut self, photos: Vec<PhysicalPhoto>, turns: Vec<u8>) {
        let ids: Vec<PhotoId> = photos.iter().map(|p| p.id).collect();
        let order = self.shown_series().gather(&ids);
        self.photos = order.iter().map(|&i| photos[i].clone()).collect();
        self.turns = order.iter().map(|&i| turns[i]).collect();
        self.hide_in_flight();
    }
    /// The series the grid shows as such (none when photos are not grouped).
    pub(crate) fn shown_series(&self) -> Arc<crate::scenes::Series> {
        if self.settings.group_series {
            self.series.clone()
        } else {
            Default::default()
        }
    }
    /// Gives the scout the photos it has not seen, once their capture times are known.
    fn look_for_series(&mut self, photos: &[PhysicalPhoto]) {
        if self.settings.group_series
            && self.catalog_final
            && photos.iter().any(|p| !self.scouted.contains(&p.id))
        {
            self.scouted = photos.iter().map(|p| p.id).collect();
            self.scout.look_at(photos.to_vec());
        }
    }
    /// Groups the shots of one scene, or shows every photo on its own.
    pub(crate) fn toggle_series(&mut self) {
        self.settings.group_series = !self.settings.group_series;
        self.scouted.clear();
        self.compare = Default::default();
        let photos = self.ai.photos().to_vec();
        self.look_for_series(&photos);
        self.anchor = self.grid_anchor();
        self.ai_arrange();
    }
    /// Opens the photo view on the selected scene, over the whole screen.
    pub(crate) fn enter_viewer(&mut self) {
        self.viewer = true;
        self.compare = Default::default();
        self.zoom = false;
        self.pan = egui::Vec2::ZERO;
        self.fullscreen = Some(true);
    }
    pub(crate) fn leave_viewer(&mut self) {
        self.viewer = false;
        self.zoom = false;
        // Opened from the grid, the comparison never left its place there.
        if !self.compare.from_grid {
            self.grid_scroll_to_focus = true;
            self.fullscreen = Some(false);
        }
        self.compare = Default::default();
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
        let scene = self.layout.rows.get(row)?.start;
        let cell = self.layout.cells.get(scene)?;
        let fraction = ((top - cell.top()) / cell.height()).clamp(0., 1.);
        let first = self.scenes.get(scene)?.start;
        Some((self.photos.get(first)?.id, fraction))
    }
    /// The cell of the grid that holds the photo at `index`.
    pub(crate) fn cell_of(&self, index: usize) -> Option<egui::Rect> {
        let scene = crate::scenes::scene_at(&self.scenes, index);
        self.layout.cells.get(scene).copied()
    }
    /// A refresh was answered: previews and analysis forget the files it read.
    fn refreshed(&mut self, found: sortypix_app::engine::Refreshed) {
        self.textures.files_changed(&found.read);
        self.scout.forget(&found.read);
        self.scouted.clear();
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
            if !state.sorted.is_empty() {
                self.flash = Some((state.sorted.clone(), Instant::now()));
            }
            if !state.changed.is_empty() {
                self.textures.files_changed(&state.changed);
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
            self.look_for_series(&state.photos);
            self.ai_snapshot(state.photos, state.turns);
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
            if self.photos.is_empty() && self.viewer {
                self.leave_viewer();
            }
            self.settings.last_folder = self.root.clone();
        }
        if let Some(found) = self.scout.poll() {
            self.found = Some((found, self.current_id()));
        }
        // The scene shown large never changes under the eyes: a photo alone that became a series
        // as it was kept would reject shots nobody has seen. The answer waits for the next one.
        let watched = self.current_id();
        if let Some((found, _)) = self.found.take_if(|(_, on)| !self.viewer || *on != watched) {
            self.series = Arc::new(crate::scenes::Series::new(&found.series));
            if self.settings.group_series {
                self.anchor = self.grid_anchor();
                self.ai_arrange();
            }
        }
        self.textures.poll(ctx);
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
        if self.comparing() && !self.busy && !self.shortcut_editor.open {
            self.compare_keys(&ctx);
        }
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
        self.ai_card(&ctx);
        self.shortcut_dialog(&ctx);
        self.run_diagnostic(&ctx);
        self.run_session_probe(&ctx);
        self.run_play(&ctx);
        if let Some(fullscreen) = self.fullscreen.take() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fullscreen));
        }
        self.schedule_repaint(&ctx, now);
    }
    /// The application sleeps between events: the worker and the preview threads wake it,
    /// and what changes on its own (glow, busy state, notice, a probe) names its deadline.
    fn schedule_repaint(&self, ctx: &egui::Context, now: Instant) {
        if let Some((_, at)) = &self.flash
            && crate::feedback::glow(*at, now) > 0.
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
        if let Some(play) = &mut self.play {
            play.inject(input);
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
