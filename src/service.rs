//! The part that keeps the mouse matching the active profile: it notices edits to
//! the settings, reconnects after the mouse or the PC has been away, and turns
//! the lights off and on again.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::engine::{target, Engine, Surroundings};
use crate::protocol::Mouse;

/// What the settings window needs to know.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Status {
    pub connected: bool,
    pub product: u16,
    pub note: String,
}

/// Something picked from the tray menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Profile(usize),
    /// Also switches the stages on.
    Stage(usize),
    ToggleStages,
    ToggleLights,
}

type Opener = Box<dyn FnMut() -> Result<Mouse, String>>;

pub struct Service {
    pub config: Config,
    path: Option<PathBuf>,
    stamp: Option<SystemTime>,
    open: Opener,
    mouse: Option<Mouse>,
    engine: Engine,
    next_try: Instant,
    pub display_off: bool,
    pub status: Status,
}

fn stamp(path: &Option<PathBuf>) -> Option<SystemTime> {
    path.as_ref().and_then(|p| std::fs::metadata(p).ok()).and_then(|m| m.modified().ok())
}

impl Service {
    /// With no `path` the settings live only in memory.
    pub fn new(path: Option<PathBuf>, open: impl FnMut() -> Result<Mouse, String> + 'static) -> Service {
        let config = path.as_deref().map(Config::load).unwrap_or_default();
        Service {
            stamp: stamp(&path),
            config,
            path,
            open: Box::new(open),
            mouse: None,
            engine: Engine::default(),
            next_try: Instant::now(),
            display_off: false,
            status: Status::default(),
        }
    }

    /// Re-read the settings if the file changed.
    pub fn reload(&mut self) {
        let now = stamp(&self.path);
        if now.is_some() && now != self.stamp {
            self.stamp = now;
            if let Some(p) = &self.path {
                self.config = Config::load(p);
            }
        }
    }

    /// Make a change from the tray menu, and save it.
    pub fn choose(&mut self, choice: Choice) {
        // Start from the newest file, so an edit in the window is not undone.
        self.reload();
        let config = &mut self.config;
        match choice {
            Choice::Profile(i) if i < config.profiles.len() => config.active = i,
            Choice::Profile(_) => return,
            Choice::Stage(i) => {
                let p = config.profile_mut();
                (p.stages_on, p.stage) = (true, i.min(4));
            }
            Choice::ToggleStages => config.profile_mut().stages_on ^= true,
            Choice::ToggleLights => config.profile_mut().lights_on ^= true,
        }
        if let Some(p) = &self.path {
            let _ = self.config.save(p);
            self.stamp = stamp(&self.path);
        }
    }

    /// Open the mouse again and send everything, after `wait`. Used when a USB
    /// device comes or goes and when the PC wakes up.
    pub fn reconnect(&mut self, now: Instant, wait: Duration) {
        self.mouse = None;
        self.next_try = now + wait;
    }

    pub fn tick(&mut self, now: Instant, idle: Duration, minute: u16) {
        self.reload();
        if self.mouse.is_none() && now >= self.next_try {
            match (self.open)() {
                Ok(m) => {
                    self.status = Status { connected: true, product: m.product, note: String::new() };
                    self.mouse = Some(m);
                    self.engine.forget();
                }
                Err(e) => {
                    self.status = Status { connected: false, product: 0, note: e };
                    self.next_try = now + Duration::from_secs(3);
                }
            }
        }
        let Some(mouse) = &mut self.mouse else { return };
        let around = Surroundings { idle, display_off: self.display_off, minute };
        if let Err(e) = self.engine.apply(mouse, target(self.config.profile(), around)) {
            self.status = Status { connected: false, product: 0, note: e };
            self.reconnect(now, Duration::from_secs(2));
        }
    }

    /// Leave the lights on when the program closes while they are timed out.
    pub fn finish(&mut self, minute: u16) {
        if let Some(mouse) = &mut self.mouse {
            let around = Surroundings { minute, ..Default::default() };
            let _ = self.engine.apply(mouse, target(self.config.profile(), around));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::sim::Sim;

    const NOON: u16 = 12 * 60;

    fn service(sim: &Sim) -> Service {
        let sim = sim.clone();
        Service::new(None, move || {
            if sim.0.lock().unwrap().unplugged {
                return Err("unplugged".into());
            }
            Ok(Mouse::new(Box::new(sim.clone()), 0x006E))
        })
    }

    #[test]
    fn settings_return_after_the_mouse_is_plugged_back_in() {
        let sim = Sim::default();
        let mut s = service(&sim);
        let start = Instant::now() + Duration::from_secs(1);
        s.tick(start, Duration::ZERO, NOON);
        assert!(s.status.connected);

        // Replugged: the mouse has forgotten what it was told.
        *sim.0.lock().unwrap() = Default::default();
        sim.0.lock().unwrap().unplugged = true;
        s.reconnect(start, Duration::ZERO);
        s.tick(start, Duration::ZERO, NOON);
        assert!(!s.status.connected);

        sim.0.lock().unwrap().unplugged = false;
        s.tick(start + Duration::from_secs(1), Duration::ZERO, NOON);
        assert!(!s.status.connected, "waits before trying again");
        s.tick(start + Duration::from_secs(4), Duration::ZERO, NOON);
        assert!(s.status.connected);
        assert_eq!(sim.0.lock().unwrap().dpi, 1600);
    }

    #[test]
    fn closing_turns_timed_out_lights_back_on() {
        let sim = Sim::default();
        let mut s = service(&sim);
        s.tick(Instant::now() + Duration::from_secs(1), Duration::from_secs(3600), NOON);
        assert_eq!(sim.0.lock().unwrap().brightness[4], 0);
        s.finish(NOON);
        assert_eq!(sim.0.lock().unwrap().brightness[4], 165);
    }

    #[test]
    fn an_edited_file_is_picked_up_and_a_chosen_profile_is_saved() {
        let dir = std::env::temp_dir().join(format!("adder-test-{}", std::process::id()));
        let path = dir.join("config.json");
        let mut c = Config::default();
        c.save(&path).unwrap();
        let sim = Sim::default();
        let open = sim.clone();
        let mut s = Service::new(Some(path.clone()), move || Ok(Mouse::new(Box::new(open.clone()), 0x006E)));
        s.tick(Instant::now() + Duration::from_secs(1), Duration::ZERO, NOON);

        std::thread::sleep(Duration::from_millis(20));
        let mut other = c.profile().clone();
        other.name = "Work".into();
        other.stage = 1;
        c.profiles.push(other);
        c.save(&path).unwrap();
        s.tick(Instant::now() + Duration::from_secs(2), Duration::ZERO, NOON);
        assert_eq!(s.config.profiles.len(), 2);

        s.choose(Choice::Profile(1));
        s.tick(Instant::now() + Duration::from_secs(3), Duration::ZERO, NOON);
        assert_eq!(sim.0.lock().unwrap().dpi, 800);
        assert_eq!(Config::load(&path).active, 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tray_choices_reach_the_mouse() {
        let sim = Sim::default();
        let mut s = service(&sim);
        let mut now = Instant::now() + Duration::from_secs(1);
        let mut pick = |s: &mut Service, c| {
            s.choose(c);
            now += Duration::from_secs(1);
            s.tick(now, Duration::ZERO, NOON);
            let state = sim.0.lock().unwrap();
            (state.dpi, state.brightness[4])
        };
        assert_eq!(pick(&mut s, Choice::Stage(0)), (400, 165));
        assert_eq!(pick(&mut s, Choice::ToggleStages), (1600, 165));
        assert!(!s.config.profile().stages_on);
        // Picking a stage turns the stages back on.
        assert_eq!(pick(&mut s, Choice::Stage(4)), (6400, 165));
        assert_eq!(pick(&mut s, Choice::ToggleLights), (6400, 0));
        assert_eq!(pick(&mut s, Choice::ToggleLights), (6400, 165));
        assert_eq!(pick(&mut s, Choice::Profile(7)), (6400, 165));
    }
}
