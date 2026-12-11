//! The settings window.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use adder_control::config::{self, Config, Profile, DPI_MAX, DPI_MIN, IDLE_MAX};
use adder_control::protocol::{sim::Sim, Effect, Mouse};
use adder_control::service::{Service, Status};
use eframe::egui::{self, pos2, vec2, Align2, Frame, Margin, Pos2, Rect, Shape, Stroke, StrokeKind, Ui};

use crate::theme;
use crate::widgets;
use crate::platform;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Performance,
    Lighting,
}

pub struct App {
    config: Config,
    /// `None` in the demo, which saves nothing.
    path: Option<PathBuf>,
    /// The demo runs the helper's logic here, against a pretend mouse.
    demo: Option<Service>,
    page: Page,
    status: Status,
    helper_running: bool,
    autostart: bool,
    started: Instant,
    checked: Option<Instant>,
    stamp: Option<SystemTime>,
    /// There are edits that have not been written yet.
    dirty: bool,
    rename: Option<String>,
    deleting: bool,
    error: Option<String>,
    /// The DPI value being typed: which row, and its text.
    typing: Option<(usize, String)>,
    /// Local time, in minutes after midnight, for the schedule.
    minute: u16,
}

fn stamp(path: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

impl App {
    pub fn new(ctx: &egui::Context, demo: bool, page: Option<&str>) -> App {
        theme::apply(ctx);
        let path = if demo { None } else { config::file("config.json") };
        let config = path.as_deref().map(Config::load).unwrap_or_default();
        // The first run writes the file, so the helper and window agree on it.
        if let Some(p) = path.as_ref().filter(|p| !p.exists()) {
            let _ = config.save(p);
        }
        let pretend = demo.then(|| {
            let sim = Sim::default();
            Service::new(None, move || Ok(Mouse::new(Box::new(sim.clone()), 0x006E)))
        });
        App {
            stamp: path.as_ref().and_then(stamp),
            config,
            path,
            demo: pretend,
            page: if page == Some("lighting") { Page::Lighting } else { Page::Performance },
            status: Status::default(),
            helper_running: true,
            autostart: platform::autostart(),
            started: Instant::now(),
            checked: None,
            dirty: false,
            rename: None,
            deleting: false,
            error: None,
            typing: None,
            minute: platform::minute_of_day(),
        }
    }

    /// Hear from the helper: connection state, and a profile picked from its menu.
    fn refresh(&mut self) {
        self.minute = platform::minute_of_day();
        if let Some(service) = &mut self.demo {
            service.config = self.config.clone();
            service.tick(Instant::now(), Duration::ZERO, self.minute);
            self.status = service.status.clone();
            return;
        }
        if self.checked.is_some_and(|t| t.elapsed() < Duration::from_millis(500)) {
            return;
        }
        self.checked = Some(Instant::now());
        // Give a helper that was just started a moment to appear.
        self.helper_running = platform::agent_running() || self.started.elapsed() < Duration::from_secs(3);
        self.status = config::file("status.json")
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        if let Some(path) = &self.path {
            let now = stamp(path);
            if now != self.stamp && !self.dirty {
                self.stamp = now;
                self.config = Config::load(path);
            }
        }
    }

    fn save(&mut self) {
        self.dirty = false;
        if let Some(path) = &self.path {
            match self.config.save(path) {
                Ok(()) => {
                    self.stamp = stamp(path);
                    platform::notify_agent();
                }
                Err(e) => self.error = Some(format!("Could not save: {e}")),
            }
        }
    }

    /// The strip across the top: profile on the left, tabs in the middle.
    fn header(&mut self, ui: &mut Ui, bar: Rect) {
        let mid = bar.top() + 21.0;
        let left = bar.left();
        // A stack of sheets, for "profiles".
        let at = pos2(left + 19.0, mid);
        ui.painter().circle_stroke(at, 10.0, Stroke::new(1.6, theme::TEXT));
        for (dy, full) in [(-3.0, true), (0.5, false), (4.0, false)] {
            let c = at + vec2(0.0, dy);
            let mut line = vec![c + vec2(-5.0, 0.0), c + vec2(0.0, 2.6), c + vec2(5.0, 0.0)];
            if full {
                line.insert(0, c + vec2(0.0, -2.6));
                line.push(c + vec2(0.0, -2.6));
            }
            ui.painter().add(Shape::line(line, Stroke::new(1.3, theme::TEXT)));
        }

        self.profile_picker(ui, Rect::from_min_size(pos2(left + 44.0, mid - 13.5), vec2(230.0, 27.0)));
        self.profile_actions(ui, Rect::from_center_size(pos2(left + 297.0, mid), vec2(28.0, 22.0)));

        let centre = bar.center().x;
        for (page, label, x) in [(Page::Performance, "PERFORMANCE", centre - 62.0), (Page::Lighting, "LIGHTING", centre + 64.0)] {
            let on = self.page == page;
            let font = if on { theme::bold(12.0) } else { theme::heading(12.0) };
            let words = ui.painter().layout_no_wrap(label.into(), font, theme::MUTED);
            let pill = Rect::from_center_size(pos2(x, mid), vec2(words.size().x + 24.0, 28.0));
            let response = widgets::hit(ui, pill, label);
            if on {
                ui.painter().rect_filled(pill, 14, theme::ACCENT);
            }
            let ink = if on { theme::INK } else if response.hovered() { theme::TEXT } else { theme::MUTED };
            ui.painter().galley_with_override_text_color(pill.center() - words.size() / 2.0, words, ink);
            if response.clicked() {
                self.page = page;
            }
        }

        let about = concat!("Adder Control ", env!("CARGO_PKG_VERSION"), "\nAn unofficial tool. Not made or endorsed by Razer.");
        widgets::help_mark(ui, pos2(bar.right() - 15.0, mid), theme::TEXT, theme::BG, about);
        ui.painter().rect_filled(Rect::from_min_max(pos2(bar.left(), bar.bottom() - 1.0), bar.right_bottom()), 0, theme::BORDER);
    }

    fn profile_picker(&mut self, ui: &mut Ui, rect: Rect) {
        let open = widgets::hit(ui, rect, "profiles");
        ui.painter().rect(rect, theme::CORNER, theme::CARD, Stroke::new(1.0, theme::TRACK), StrokeKind::Inside);
        let clip = ui.painter().with_clip_rect(rect.with_max_x(rect.right() - 28.0));
        clip.text(pos2(rect.left() + 11.0, rect.center().y), Align2::LEFT_CENTER, &self.config.profile().name, theme::regular(14.0), theme::TEXT);
        widgets::caret(ui, pos2(rect.right() - 15.0, rect.center().y));

        let names: Vec<String> = self.config.profiles.iter().map(|p| p.name.clone()).collect();
        egui::Popup::menu(&open).width(228.0).show(|ui| {
            ui.set_width(228.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                for (i, name) in names.iter().enumerate() {
                    if widgets::menu_row(ui, name, self.config.active == i, true).clicked() {
                        self.config.active = i;
                        self.dirty = true;
                        ui.close();
                    }
                }
            });
        });
    }

    fn profile_actions(&mut self, ui: &mut Ui, rect: Rect) {
        let open = widgets::hit(ui, rect, "profile actions");
        let ink = if open.hovered() { theme::ACCENT } else { theme::TEXT };
        for dx in [-6.0, 0.0, 6.0] {
            ui.painter().circle_filled(rect.center() + vec2(dx, 0.0), 2.2, ink);
        }
        let only_one = self.config.profiles.len() < 2;
        egui::Popup::menu(&open).width(140.0).show(|ui| {
            ui.set_width(140.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            if widgets::menu_row(ui, "Add", false, true).clicked() {
                let profile = Profile { name: self.config.unused_name("Profile"), ..Profile::default() };
                self.add(profile);
                ui.close();
            }
            if widgets::menu_row(ui, "Rename", false, true).clicked() {
                self.rename = Some(self.config.profile().name.clone());
                ui.close();
            }
            if widgets::menu_row(ui, "Duplicate", false, true).clicked() {
                let mut profile = self.config.profile().clone();
                profile.name = self.config.unused_name(&profile.name);
                self.add(profile);
                ui.close();
            }
            if widgets::menu_row(ui, "Delete", false, !only_one).clicked() {
                self.deleting = true;
                ui.close();
            }
        });
    }

    fn add(&mut self, profile: Profile) {
        self.config.profiles.push(profile);
        self.config.active = self.config.profiles.len() - 1;
        self.dirty = true;
    }

    /// A line under the header, only when something needs attention.
    fn notice(&mut self, ui: &mut Ui, at: Rect) -> bool {
        let (message, start) = if let Some(error) = &self.error {
            (error.clone(), false)
        } else if self.demo.is_some() {
            return false;
        } else if !self.helper_running {
            ("The background helper is not running, so changes will not reach the mouse.".into(), true)
        } else if !self.status.connected && !self.status.note.is_empty() {
            (self.status.note.clone(), false)
        } else {
            return false;
        };
        widgets::card(ui, at);
        ui.painter().rect_filled(at.with_max_x(at.left() + 3.0), 0, theme::ACCENT);
        widgets::text(ui, pos2(at.left() + 18.0, at.center().y), Align2::LEFT_CENTER, message, theme::regular(13.5), theme::TEXT);
        if start {
            let button = Rect::from_center_size(pos2(at.right() - 52.0, at.center().y), vec2(80.0, 24.0));
            if widgets::segmented(ui, button, &["Start"], None).is_some() {
                self.error = platform::start_agent().err();
                self.started = Instant::now();
            }
        }
        true
    }

    fn performance(&mut self, ui: &mut Ui, left: Pos2, right: Pos2, width: f32) {
        let mut p = self.config.profile().clone();

        let height = if p.stages_on { 547.0 } else { 260.0 };
        let card = Rect::from_min_size(left, vec2(width, height));
        widgets::panel(ui, card, "SENSITIVITY", "DPI is how far the pointer moves for the same movement of your hand. Higher is faster.");
        let at = |x: f32, y: f32| card.min + vec2(x, y);
        let word = |ui: &Ui, p: Pos2, align, s: &str| {
            widgets::text(ui, p, align, s, theme::regular(14.0), theme::TEXT);
        };
        word(ui, at(40.0, 80.0), Align2::LEFT_CENTER, "How many dots per inch (DPI) the mouse counts as it moves.");
        word(ui, at(40.0, 122.0), Align2::LEFT_CENTER, "Sensitivity Stages");
        widgets::toggle(ui, at(160.0, 122.0), &mut p.stages_on, "stages");

        let end = 422.0f32.min(width - 40.0);
        word(ui, at(133.0, 152.0), Align2::CENTER_CENTER, "DPI");
        word(ui, at(176.0, 152.0), Align2::CENTER_CENTER, "200");
        word(ui, at(end - 4.0, 152.0), Align2::CENTER_CENTER, "6400");
        if p.stages_on {
            for i in 0..p.stages.len() {
                let y = 204.0 + 72.0 * i as f32;
                let badge = at(75.0, y);
                let on = p.stage == i;
                if widgets::hit(ui, Rect::from_center_size(badge, vec2(30.0, 30.0)), ("stage", i)).clicked() {
                    p.stage = i;
                }
                let (fill, line, ink) = if on {
                    (theme::ACCENT, theme::ACCENT, theme::INK)
                } else {
                    (theme::BG, theme::TRACK, theme::TEXT)
                };
                ui.painter().circle(badge, 14.0, fill, Stroke::new(1.0, line));
                widgets::text(ui, badge, Align2::CENTER_CENTER, i + 1, theme::medium(13.0), ink);
                self.dpi_number(ui, at(107.0, y), &mut p.stages[i], i);
                if widgets::slider(ui, at(172.0, y), card.left() + end, &mut p.stages[i], DPI_MIN, DPI_MAX, 100, true, ("dpi", i)) {
                    // Moving a stage's slider also selects it, so it can be felt.
                    p.stage = i;
                }
            }
        } else {
            self.dpi_number(ui, at(107.0, 204.0), &mut p.dpi, 5);
            widgets::slider(ui, at(172.0, 204.0), card.left() + end, &mut p.dpi, DPI_MIN, DPI_MAX, 100, true, ("dpi", 5));
        }

        let polling = Rect::from_min_size(right, vec2(width, 166.0));
        widgets::panel(ui, polling, "WIRED POLLING RATE", "A higher rate makes movement a little smoother and uses a little more of the PC.");
        word(ui, polling.min + vec2(40.0, 80.0), Align2::LEFT_CENTER, "How many times a second (Hz) the mouse reports to the PC.");
        const RATES: [u16; 3] = [125, 500, 1000];
        let strip = Rect::from_min_size(polling.min + vec2(40.0, 99.0), vec2(228.0, 28.0));
        let selected = RATES.iter().position(|&rate| rate == p.polling);
        if let Some(i) = widgets::segmented(ui, strip, &["125", "500", "1000"], selected) {
            p.polling = RATES[i];
        }

        let mouse = Rect::from_min_size(pos2(right.x, polling.bottom() + 20.0), vec2(width, 146.0));
        widgets::panel(ui, mouse, "MOUSE PROPERTIES", "Pointer speed, double-click and scrolling are Windows settings.");
        // A pointer arrow.
        let o = mouse.min + vec2(48.0, 70.0);
        let arrow = [(0.0, 0.0), (0.0, 38.0), (9.0, 29.0), (16.0, 45.0), (23.0, 42.0), (16.0, 27.0), (28.0, 27.0)];
        let points: Vec<Pos2> = arrow.iter().map(|&(x, y)| o + vec2(x, y)).collect();
        ui.painter().add(Shape::closed_line(points, Stroke::new(2.5, theme::TEXT)));
        let link = mouse.min + vec2(104.0, 93.0);
        let words = "Open Windows Mouse Properties";
        let size = ui.painter().layout_no_wrap(words.into(), theme::regular(14.0), theme::TEXT).size();
        let area = Rect::from_min_size(link - vec2(0.0, size.y / 2.0), size);
        let response = widgets::hit(ui, area, "mouse properties");
        let ink = if response.hovered() { theme::ACCENT } else { theme::TEXT };
        widgets::text(ui, link, Align2::LEFT_CENTER, words, theme::regular(14.0), ink);
        ui.painter().hline(area.x_range(), area.bottom(), Stroke::new(1.0, ink));
        if response.clicked() {
            self.error = platform::open_mouse_settings().err();
        }

        let startup = Rect::from_min_size(pos2(right.x, mouse.bottom() + 20.0), vec2(width, 140.0));
        widgets::panel(ui, startup, "STARTUP", "A small helper keeps your settings on the mouse and switches the lights off. This starts it when you sign in.");
        let mut on = self.autostart;
        if widgets::checkbox(ui, startup.min + vec2(40.0, 80.0), "Start with Windows", &mut on) {
            match platform::set_autostart(on) {
                Ok(()) => self.autostart = on,
                Err(e) => self.error = Some(format!("Could not change startup: {e}")),
            }
        }
        widgets::text(ui, startup.min + vec2(40.0, 112.0), Align2::LEFT_CENTER, "Minimize or close this window and the app stays in the tray.", theme::regular(13.0), theme::MUTED);

        self.keep(p);
    }

    /// The input box beside a slider. Click it to type an exact value.
    fn dpi_number(&mut self, ui: &mut Ui, at: Pos2, value: &mut u16, row: usize) {
        let area = Rect::from_min_size(at - vec2(0.0, 12.0), vec2(52.0, 24.0));
        if let Some((_, text)) = self.typing.as_mut().filter(|t| t.0 == row) {
            let edit = egui::TextEdit::singleline(text)
                .id(egui::Id::unique(("dpi text", row)))
                .char_limit(4)
                .align(egui::Align2::CENTER_CENTER)
                .margin(vec2(2.0, 3.0));
            let field = ui.put(area, edit);
            field.request_focus();
            let done = ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Tab)) || field.clicked_elsewhere();
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.typing = None;
            } else if done {
                if let Ok(v) = text.trim().parse::<u16>() {
                    *value = v.clamp(DPI_MIN, DPI_MAX);
                }
                self.typing = None;
            }
        } else if widgets::value_box(ui, area, ("dpi number", row), *value) {
            self.typing = Some((row, value.to_string()));
        }
    }

    /// Returns how far down the panels reach.
    fn lighting(&mut self, ui: &mut Ui, left: Pos2, right: Pos2, width: f32) -> f32 {
        let mut p = self.config.profile().clone();
        let words = |ui: &Ui, at: Pos2, align, s: &str| {
            widgets::text(ui, at, align, s, theme::regular(14.0), theme::TEXT);
        };
        let note = |ui: &Ui, at: Pos2, align, s: &str| {
            widgets::text(ui, at, align, s, theme::regular(13.0), theme::MUTED);
        };

        let bright = Rect::from_min_size(left, vec2(width, 167.0));
        let heading = widgets::panel(ui, bright, "BRIGHTNESS", "How bright the scroll wheel and logo lights are.");
        widgets::toggle(ui, pos2(heading.right() + 11.0, bright.top() + 41.0), &mut p.lights_on, "lights");
        if p.lights_on {
            // The schedule takes over the slider, which then only shows its choice.
            let manual = !p.schedule_on;
            let mut value = p.brightness_at(self.minute) as u16;
            if widgets::slider(ui, bright.min + vec2(40.0, 109.0), bright.right() - 40.0, &mut value, 0, 100, 1, manual, "brightness") {
                p.brightness = value as u8;
            }
            words(ui, bright.min + vec2(40.0, 131.0), Align2::LEFT_CENTER, "0");
            words(ui, pos2(bright.right() - 40.0, bright.top() + 131.0), Align2::RIGHT_CENTER, "100");
            if !manual {
                note(ui, pos2(bright.center().x, bright.top() + 131.0), Align2::CENTER_CENTER, "Set by Auto-Dim Schedule");
            }
        } else {
            words(ui, bright.min + vec2(40.0, 100.0), Align2::LEFT_CENTER, "Lighting is off.");
        }

        let height = if p.off_when_idle { 224.0 } else { 150.0 };
        let off = Rect::from_min_size(pos2(left.x, bright.bottom() + 20.0), vec2(width, height));
        widgets::panel(ui, off, "SWITCH OFF LIGHTING", "Turns the lights off to match. They come back as soon as you use the PC again.");
        widgets::checkbox(ui, off.min + vec2(40.0, 82.0), "When display is turned off", &mut p.off_with_display);
        widgets::checkbox(ui, off.min + vec2(40.0, 111.0), "When idle for (minutes)", &mut p.off_when_idle);
        if p.off_when_idle {
            let mut value = p.idle_minutes as u16;
            if widgets::slider(ui, off.min + vec2(70.0, 166.0), off.right() - 40.0, &mut value, 1, IDLE_MAX as u16, 1, true, "idle") {
                p.idle_minutes = value as u8;
            }
            words(ui, off.min + vec2(70.0, 188.0), Align2::LEFT_CENTER, "1");
            words(ui, pos2(off.right() - 40.0, off.top() + 188.0), Align2::RIGHT_CENTER, "15");
        }

        let effects = Rect::from_min_size(right, vec2(width, 152.0));
        widgets::panel(ui, effects, "EFFECTS", "Static stays lit. Breathing fades in and out.");
        for (i, (effect, label)) in [(Effect::Breathing, "Breathing"), (Effect::Static, "Static")].into_iter().enumerate() {
            if widgets::radio(ui, effects.min + vec2(40.0, 81.0 + 30.0 * i as f32), label, p.effect == effect) {
                p.effect = effect;
            }
        }

        let height = if p.schedule_on { 312.0 } else { 112.0 };
        let schedule = Rect::from_min_size(pos2(right.x, effects.bottom() + 20.0), vec2(width, height));
        let heading = widgets::panel(
            ui,
            schedule,
            "AUTO-DIM SCHEDULE",
            "Sets the brightness by the clock, in place of the brightness slider. 0 turns the lights off.",
        );
        widgets::toggle(ui, pos2(heading.right() + 11.0, schedule.top() + 41.0), &mut p.schedule_on, "schedule");
        if !p.schedule_on {
            words(ui, schedule.min + vec2(40.0, 76.0), Align2::LEFT_CENTER, "Different brightness for day and night.");
        } else {
            let (day_now, lit) = (p.is_day(self.minute), p.lights_on);
            for (preset, name, id, y) in [(&mut p.day, "Day, from", "day time", 82.0), (&mut p.night, "Night, from", "night time", 169.0)] {
                words(ui, schedule.min + vec2(40.0, y), Align2::LEFT_CENTER, name);
                let field = Rect::from_min_size(schedule.min + vec2(130.0, y - 13.0), vec2(84.0, 26.0));
                widgets::time_picker(ui, field, id, &mut preset.start);
                let mut value = preset.brightness as u16;
                let track = schedule.min + vec2(40.0, y + 47.0);
                if widgets::slider(ui, track, schedule.right() - 40.0, &mut value, 0, 100, 1, true, (id, "level")) {
                    preset.brightness = value as u8;
                }
            }
            note(ui, schedule.min + vec2(40.0, 238.0), Align2::LEFT_CENTER, "0 = off");
            note(ui, pos2(schedule.right() - 40.0, schedule.top() + 238.0), Align2::RIGHT_CENTER, "100");
            let now = format!("{:02}:{:02}", self.minute / 60, self.minute % 60);
            let status = match (lit, day_now) {
                (false, _) => "Lighting is switched off, so the schedule is waiting.".into(),
                (true, true) => format!("It is {now}: using Day, {}%.", p.day.brightness),
                (true, false) => format!("It is {now}: using Night, {}%.", p.night.brightness),
            };
            words(ui, schedule.min + vec2(40.0, 278.0), Align2::LEFT_CENTER, &status);
        }

        self.keep(p);
        (off.bottom().max(schedule.bottom())) - left.y
    }

    fn keep(&mut self, edited: Profile) {
        if *self.config.profile() != edited {
            *self.config.profile_mut() = edited;
            self.dirty = true;
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let frame = Frame::popup(&ctx.global_style()).inner_margin(Margin::same(22));
        if let Some(mut name) = self.rename.take() {
            let mut keep = true;
            let modal = egui::Modal::new(egui::Id::unique("rename")).frame(frame).show(ctx, |ui| {
                ui.set_width(300.0);
                ui.label(egui::RichText::new("RENAME PROFILE").font(theme::heading(14.0)).color(theme::ACCENT));
                let field = ui.add(egui::TextEdit::singleline(&mut name).char_limit(40).desired_width(f32::INFINITY));
                field.request_focus();
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.horizontal(|ui| {
                    let valid = !name.trim().is_empty();
                    if (widgets::button(ui, "Save", true) || enter) && valid {
                        if name.trim() != self.config.profile().name {
                            let unused = self.config.unused_name(name.trim());
                            self.config.profile_mut().name = unused;
                            self.dirty = true;
                        }
                        keep = false;
                    }
                    if widgets::button(ui, "Cancel", false) {
                        keep = false;
                    }
                });
            });
            if keep && !modal.should_close() {
                self.rename = Some(name);
            }
        }
        if self.deleting {
            let modal = egui::Modal::new(egui::Id::unique("delete")).frame(frame).show(ctx, |ui| {
                ui.set_width(300.0);
                ui.label(egui::RichText::new("DELETE PROFILE").font(theme::heading(14.0)).color(theme::ACCENT));
                ui.label(format!("“{}” will be removed.", self.config.profile().name));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if widgets::button(ui, "Delete", true) && self.config.profiles.len() > 1 {
                        self.config.profiles.remove(self.config.active);
                        self.config.active = 0;
                        self.dirty = true;
                        self.deleting = false;
                    }
                    if widgets::button(ui, "Cancel", false) {
                        self.deleting = false;
                    }
                });
            });
            if modal.should_close() {
                self.deleting = false;
            }
        }
    }
}

impl eframe::App for App {
    /// Runs even while the window is minimized. Minimizing puts the app away in
    /// the tray: the helper owns the icon, so the window can simply close.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let minimized = ctx.input(|i| i.viewport().minimized) == Some(true);
        // Without the helper there is no icon to come back from.
        if minimized && self.demo.is_none() && platform::agent_running() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.refresh();

        egui::CentralPanel::default().frame(Frame::new().fill(theme::BG)).show(ui, |ui| {
            let screen = ui.max_rect();
            self.header(ui, screen.with_max_y(screen.top() + 45.0));
            let body = screen.with_min_y(screen.top() + 45.0);
            ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    // Two columns of at most 600, centred.
                    let width = ((body.width() - 52.0 - 16.0) / 2.0).min(600.0);
                    let origin = ui.cursor().min;
                    let x = origin.x + (body.width() - width * 2.0 - 16.0) / 2.0;
                    let mut y = origin.y + 20.0;
                    let banner = Rect::from_min_size(pos2(x, y), vec2(width * 2.0 + 16.0, 36.0));
                    if self.notice(ui, banner) {
                        y = banner.bottom() + 14.0;
                    }
                    let (left, right) = (pos2(x, y), pos2(x + width + 16.0, y));
                    let height = match self.page {
                        Page::Performance => {
                            self.performance(ui, left, right, width);
                            567.0
                        }
                        Page::Lighting => self.lighting(ui, left, right, width) + 20.0,
                    };
                    // Size the scroll area from the panels alone. The text box used
                    // for typing a DPI value moves the cursor, which must not count.
                    ui.expand_to_include_rect(Rect::from_min_size(origin, vec2(body.width(), y - origin.y + height)));
                });
            });
            if self.demo.is_some() {
                let corner = screen.right_bottom() - vec2(12.0, 8.0);
                widgets::text(ui, corner, Align2::RIGHT_BOTTOM, "Demo mode: no mouse is being changed", theme::regular(12.0), theme::MUTED);
            }
        });
        self.dialogs(&ctx);

        // Written once the button is released, so a drag is saved once.
        if self.dirty && !ctx.input(|i| i.pointer.any_down()) {
            self.save();
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.dirty {
            self.save();
        }
    }
}
