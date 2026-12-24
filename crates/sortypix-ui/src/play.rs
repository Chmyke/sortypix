//! ROLE: A simulated person: plays a written scenario in the real window and films it.
//! OWNER: `--play <folder> <directory>` only (checks, demos, before/after films); the steps are
//! read from `<directory>/play.txt`. Input is injected into egui: the real mouse and keyboard
//! are never touched, and settings and cache stay in `<directory>`.
//! Steps, one per line: `settle`, `wait <ms>`, `key <name> [ctrl] [shift]`,
//! `click <file> [left|right|middle] [ctrl] [shift]`, `point <file>`, `at <x> <y> [button]`,
//! `size <thumbnail>`, `window <w> <h>`, `shot <name>`, `film <name>` / `cut`, `note <text>`,
//! `expect <remaining photos>`, `scenes <scenes shown>`, `sort <ms> [remaining]`: sorts the first scene again and again, one
//! gesture every <ms>, keeping the files named in `<directory>/keep.txt`. `play.log` gets one line per step with its time.
use eframe::egui;
use std::{
    collections::VecDeque,
    fmt::Write as _,
    path::PathBuf,
    time::{Duration, Instant},
};

const LIMIT: Duration = Duration::from_secs(1800);
/// A step that waits for the application gives up after this long: the scenario is wrong.
const STUCK: Duration = Duration::from_secs(60);
const FRAME: Duration = Duration::from_millis(80);

pub(crate) struct Play {
    directory: PathBuf,
    steps: VecDeque<String>,
    start: Instant,
    step_at: Instant,
    log: String,
    pending: Vec<egui::Event>,
    pointer: egui::Pos2,
    /// Draws the click for a moment, for the films.
    clicked: Option<(egui::PointerButton, Instant)>,
    film: Option<(String, usize, Instant)>,
    saving: Vec<std::thread::JoinHandle<()>>,
    /// `sort`: the files to keep, the gestures made and when the last one was.
    keep: std::collections::HashSet<String>,
    gestures: usize,
    left: usize,
    gesture_at: Instant,
    done: bool,
}

impl Play {
    pub(crate) fn new(directory: PathBuf) -> Self {
        let steps = std::fs::read_to_string(directory.join("play.txt"))
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(str::to_owned)
            .collect();
        let keep = std::fs::read_to_string(directory.join("keep.txt")).unwrap_or_default();
        Self {
            keep: keep.lines().map(|line| line.trim().to_owned()).collect(),
            gestures: 0,
            left: 0,
            gesture_at: Instant::now(),
            directory,
            steps,
            start: Instant::now(),
            step_at: Instant::now(),
            log: String::new(),
            pending: Vec::new(),
            pointer: egui::pos2(-50., -50.),
            clicked: None,
            film: None,
            saving: Vec::new(),
            done: false,
        }
    }
    pub(crate) fn inject(&mut self, input: &mut egui::RawInput) {
        // The person's real pointer must not interfere with the simulated one.
        input.events.retain(|event| {
            !matches!(
                event,
                egui::Event::PointerMoved(_)
                    | egui::Event::PointerButton { .. }
                    | egui::Event::PointerGone
                    | egui::Event::MouseWheel { .. }
                    | egui::Event::Key { .. }
                    | egui::Event::ModifiersChanged(_)
            )
        });
        input.events.push(egui::Event::PointerMoved(self.pointer));
        // The interface reads Shift and Ctrl once per frame: they are released in the next one, as
        // a hand would.
        let released = matches!(self.pending[..], [_, .., egui::Event::ModifiersChanged(_)])
            .then(|| self.pending.pop())
            .flatten();
        input.events.append(&mut self.pending);
        self.pending.extend(released);
    }
    fn save(&mut self, image: &egui::ColorImage, path: PathBuf) {
        let size = [image.width() as u32, image.height() as u32];
        let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
        self.saving.push(std::thread::spawn(move || {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = image::save_buffer(path, &bytes, size[0], size[1], image::ColorType::Rgba8);
        }));
    }
    fn press(&mut self, button: egui::PointerButton, modifiers: egui::Modifiers) {
        self.pending.push(egui::Event::ModifiersChanged(modifiers));
        for pressed in [true, false] {
            self.pending.push(egui::Event::PointerButton {
                pos: self.pointer,
                button,
                pressed,
                modifiers,
            });
        }
        self.pending
            .push(egui::Event::ModifiersChanged(Default::default()));
        self.clicked = Some((button, Instant::now()));
    }
    fn paint(&self, ctx: &egui::Context) {
        if self.film.is_none() {
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Debug,
            egui::Id::new("simulated pointer"),
        ));
        let p = self.pointer;
        if let Some((button, at)) = self.clicked
            && at.elapsed() < Duration::from_millis(350)
        {
            let color = if button == egui::PointerButton::Secondary {
                crate::theme::RED
            } else {
                crate::theme::GREEN
            };
            painter.circle_stroke(p, 18., egui::Stroke::new(4., color));
        }
        painter.add(egui::Shape::convex_polygon(
            vec![p, p + egui::vec2(0., 20.), p + egui::vec2(14., 14.)],
            egui::Color32::WHITE,
            egui::Stroke::new(1.5, egui::Color32::BLACK),
        ));
    }
}

fn modifiers(words: &[&str]) -> egui::Modifiers {
    egui::Modifiers {
        ctrl: words.contains(&"ctrl"),
        shift: words.contains(&"shift"),
        ..Default::default()
    }
}
fn button(words: &[&str]) -> egui::PointerButton {
    if words.contains(&"right") {
        egui::PointerButton::Secondary
    } else if words.contains(&"middle") {
        egui::PointerButton::Middle
    } else {
        egui::PointerButton::Primary
    }
}

impl crate::gallery::Gallery {
    /// Where a photo is in the window, by file name, when the grid or the comparison shows it.
    fn played_position(&self, file: &str) -> Option<egui::Pos2> {
        let index = self.photos.iter().position(|p| {
            p.members
                .iter()
                .any(|m| m.file_name().is_some_and(|n| n == file))
        })?;
        if self.viewer {
            let mut shown = self.compare.shown.iter();
            return shown
                .find(|(at, _)| *at == index)
                .map(|(_, tile)| tile.center());
        }
        let cell = self.cell_of(index)?;
        let at = cell.center() + self.grid_rect.min.to_vec2() - egui::vec2(0., self.scroll_offset);
        self.grid_rect.contains(at).then_some(at)
    }
    pub(crate) fn run_play(&mut self, ctx: &egui::Context) {
        let Some(mut play) = self.play.take() else {
            return;
        };
        self.play_step(&mut play, ctx);
        play.paint(ctx);
        ctx.request_repaint_after(Duration::from_millis(16));
        self.play = Some(play);
    }
    fn play_step(&mut self, play: &mut Play, ctx: &egui::Context) {
        for event in ctx.input(|i| i.events.clone()) {
            if let egui::Event::Screenshot {
                image, user_data, ..
            } = event
                && let Some(name) = user_data
                    .data
                    .as_ref()
                    .and_then(|d| d.downcast_ref::<String>())
            {
                let path = play.directory.join(format!("{name}.png"));
                play.save(&image, path);
            }
        }
        if let Some((name, frame, at)) = &mut play.film
            && at.elapsed() >= FRAME
        {
            *at = Instant::now();
            *frame += 1;
            screenshot(ctx, format!("{name}/{frame:05}"));
        }
        if play.done || !play.pending.is_empty() {
            return;
        }
        let ready = !self.busy
            && self.in_flight.is_empty()
            && !self.scanning
            && self.catalog_final
            && self.root.is_some();
        let settled = ready && self.textures.settled();
        let stuck = play.step_at.elapsed() > STUCK || play.start.elapsed() > LIMIT;
        let Some(step) = play.steps.front().cloned() else {
            for thread in play.saving.drain(..) {
                let _ = thread.join();
            }
            self.play_end(play, ctx, "PASS.txt", "done");
            return;
        };
        if stuck {
            let state = format!(
                "stuck at: {step}\n{} photos, selected {}, scene {:?}, viewer {}, solo {}, marked {}, pointer {:?}, scroll {}, error {:?}",
                self.photos.len(),
                self.selected,
                self.scene(),
                self.viewer,
                self.compare.solo,
                self.compare.marked.len(),
                play.pointer,
                self.scroll_offset,
                self.error
            );
            self.play_end(play, ctx, "FAIL.txt", &state);
            return;
        }
        let words: Vec<&str> = step.split_whitespace().collect();
        let rest = &words[1..];
        let number = |i: usize| rest.get(i).and_then(|w| w.parse::<f32>().ok());
        match words[0] {
            "settle" if !settled => return,
            "settle" | "note" => {}
            "wait" => {
                if play.step_at.elapsed() < Duration::from_millis(number(0).unwrap_or(0.) as u64) {
                    return;
                }
            }
            "key" => {
                let Some(key) = rest.first().and_then(|k| egui::Key::from_name(k)) else {
                    self.play_end(play, ctx, "FAIL.txt", &format!("unknown key: {step}"));
                    return;
                };
                let modifiers = modifiers(rest);
                play.pending.push(egui::Event::ModifiersChanged(modifiers));
                for pressed in [true, false] {
                    play.pending.push(egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    });
                }
                play.pending
                    .push(egui::Event::ModifiersChanged(Default::default()));
            }
            "point" | "click" => {
                let Some(at) = rest.first().and_then(|file| self.played_position(file)) else {
                    return; // Not shown yet: waits, up to STUCK.
                };
                play.pointer = at;
                if words[0] == "click" {
                    play.press(button(rest), modifiers(rest));
                }
            }
            "at" => {
                play.pointer = egui::pos2(number(0).unwrap_or(0.), number(1).unwrap_or(0.));
                if rest.len() > 2 {
                    play.press(button(rest), modifiers(rest));
                }
            }
            "sort" => {
                let until = number(1).unwrap_or(0.) as usize;
                if !ready {
                    return;
                }
                if self.photos.len() > until || self.compare.from_grid {
                    let pause = Duration::from_millis(number(0).unwrap_or(1000.) as u64);
                    if play.gesture_at.elapsed() >= pause {
                        self.play_sort(play, ctx);
                    }
                    // Clicking without sorting anything is being stuck, too.
                    if play.left != self.photos.len() {
                        play.left = self.photos.len();
                        play.step_at = Instant::now();
                    }
                    return;
                }
                let _ = writeln!(play.log, "{} gestures", play.gestures);
            }
            "size" => self.settings.thumbnail_size = number(0).unwrap_or(190.),
            "window" => ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                number(0).unwrap_or(1240.),
                number(1).unwrap_or(820.),
            ))),
            "shot" => screenshot(ctx, rest.join("-")),
            "film" => play.film = Some((rest.join("-"), 0, Instant::now())),
            "cut" => play.film = None,
            "expect" if number(0) == Some(self.photos.len() as f32) => {}
            "scenes" if number(0) == Some(self.scenes.len() as f32) => {}
            _ => {
                let message = format!("{step} ({} photos)", self.photos.len());
                self.play_end(play, ctx, "FAIL.txt", &message);
                return;
            }
        }
        let shown = self
            .photos
            .get(self.selected)
            .and_then(|p| p.members[0].file_name())
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let _ = writeln!(
            play.log,
            "{:>8}\t{:>5} photos\t{shown}\t{step}",
            play.start.elapsed().as_millis(),
            self.photos.len()
        );
        play.steps.pop_front();
        play.step_at = Instant::now();
    }
    /// One gesture on the first scene, or on the series side by side.
    fn play_sort(&mut self, play: &mut Play, ctx: &egui::Context) {
        if !self.viewer {
            self.selected = 0;
        }
        let scene = self.scene();
        // To keep several shots of a series, all but the last are marked first (Shift+click).
        let mut wanted = self.photos[scene.clone()]
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                let name = p.members[0].file_name().unwrap_or_default();
                play.keep.contains(name.to_string_lossy().as_ref())
                    && !self.compare.marked.contains(&p.id)
            });
        let kept = wanted.next().map(|(n, _)| n);
        let shift = self.viewer && wanted.next().is_some();
        // The first click on a stack opens it; the next one keeps a photo or rejects them all.
        let target = if self.viewer && !self.comparing() {
            Some(ctx.content_rect().center())
        } else if self.viewer {
            let at = scene.start + kept.unwrap_or(0);
            let mut shown = self.compare.shown.iter();
            shown.find(|(n, _)| *n == at).map(|(_, tile)| tile.center())
        } else {
            self.cell_of(scene.start).map(|cell| {
                cell.center() + self.grid_rect.min.to_vec2() - egui::vec2(0., self.scroll_offset)
            })
        };
        let Some(target) = target else {
            return;
        };
        play.pointer = target;
        let button = if kept.is_some() {
            egui::PointerButton::Primary
        } else {
            egui::PointerButton::Secondary
        };
        let modifiers = egui::Modifiers {
            shift,
            ..Default::default()
        };
        play.press(button, modifiers);
        play.gestures += 1;
        play.gesture_at = Instant::now();
    }
    fn play_end(&mut self, play: &mut Play, ctx: &egui::Context, file: &str, text: &str) {
        play.done = true;
        let _ = std::fs::write(play.directory.join("play.log"), &play.log);
        let _ = std::fs::write(play.directory.join(file), text);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

fn screenshot(ctx: &egui::Context, name: String) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(name)));
}
