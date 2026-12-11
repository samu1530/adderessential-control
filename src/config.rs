//! Profiles and where they are kept.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::protocol::Effect;

pub const DPI_MIN: u16 = 200;
pub const DPI_MAX: u16 = 6400;
pub const POLLING: [u16; 3] = [125, 500, 1000];
pub const IDLE_MAX: u8 = 15;

/// One half of the auto-dim schedule.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Preset {
    /// Minutes after midnight.
    pub start: u16,
    /// Percent. 0 is off.
    pub brightness: u8,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub stages_on: bool,
    pub stages: [u16; 5],
    /// The active stage, 0 to 4.
    pub stage: usize,
    /// Sensitivity used while stages are switched off.
    pub dpi: u16,
    pub polling: u16,
    pub lights_on: bool,
    /// Percent.
    pub brightness: u8,
    pub effect: Effect,
    pub off_with_display: bool,
    pub off_when_idle: bool,
    pub idle_minutes: u8,
    /// When on, the clock sets the brightness instead of `brightness`.
    pub schedule_on: bool,
    pub day: Preset,
    pub night: Preset,
}

impl Default for Profile {
    fn default() -> Profile {
        Profile {
            name: "Default".into(),
            stages_on: true,
            stages: [400, 800, 1600, 3200, 6400],
            stage: 2,
            dpi: 1600,
            polling: 1000,
            lights_on: true,
            brightness: 65,
            effect: Effect::Static,
            off_with_display: false,
            off_when_idle: true,
            idle_minutes: 15,
            schedule_on: false,
            day: Preset { start: 7 * 60, brightness: 100 },
            night: Preset { start: 20 * 60, brightness: 20 },
        }
    }
}

impl Profile {
    pub fn current_dpi(&self) -> u16 {
        if self.stages_on {
            self.stages[self.stage.min(4)]
        } else {
            self.dpi
        }
    }

    /// Whether the day preset applies at `minute` after midnight. Either time
    /// may be the earlier one. If both are the same, it is always day.
    pub fn is_day(&self, minute: u16) -> bool {
        let (day, night) = (self.day.start, self.night.start);
        if day <= night {
            day == night || (day..night).contains(&minute)
        } else {
            !(night..day).contains(&minute)
        }
    }

    /// The brightness wanted at `minute`, in percent.
    pub fn brightness_at(&self, minute: u16) -> u8 {
        match (self.schedule_on, self.is_day(minute)) {
            (false, _) => self.brightness,
            (true, true) => self.day.brightness,
            (true, false) => self.night.brightness,
        }
    }

    /// Pull values from an edited or damaged file back into range.
    fn sanitize(&mut self) {
        for d in self.stages.iter_mut().chain([&mut self.dpi]) {
            *d = (*d).clamp(DPI_MIN, DPI_MAX);
        }
        self.stage = self.stage.min(4);
        if !POLLING.contains(&self.polling) {
            self.polling = 1000;
        }
        self.brightness = self.brightness.min(100);
        self.idle_minutes = self.idle_minutes.clamp(1, IDLE_MAX);
        for preset in [&mut self.day, &mut self.night] {
            preset.start = preset.start.min(24 * 60 - 1);
            preset.brightness = preset.brightness.min(100);
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub profiles: Vec<Profile>,
    pub active: usize,
}

impl Default for Config {
    fn default() -> Config {
        Config { profiles: vec![Profile::default()], active: 0 }
    }
}

impl Config {
    pub fn profile(&self) -> &Profile {
        &self.profiles[self.active]
    }

    pub fn profile_mut(&mut self) -> &mut Profile {
        &mut self.profiles[self.active]
    }

    pub fn sanitize(&mut self) {
        if self.profiles.is_empty() {
            self.profiles.push(Profile::default());
        }
        self.profiles.iter_mut().for_each(Profile::sanitize);
        self.active = self.active.min(self.profiles.len() - 1);
    }

    /// `base`, or `base 2`, `base 3`… whichever is not taken yet.
    pub fn unused_name(&self, base: &str) -> String {
        let taken = |n: &str| self.profiles.iter().any(|p| p.name == n);
        if !taken(base) {
            return base.into();
        }
        (2..).map(|i| format!("{base} {i}")).find(|n| !taken(n)).unwrap()
    }

    pub fn load(path: &Path) -> Config {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let mut c: Config = match serde_json::from_str(&text) {
            Ok(c) => c,
            Err(_) => {
                // Keep an unreadable file instead of writing over it.
                if !text.is_empty() {
                    let _ = std::fs::rename(path, path.with_extension("broken"));
                }
                Config::default()
            }
        };
        c.sanitize();
        c
    }

    /// Written to a temporary file first, so a reader never sees half of it.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }
}

/// `%APPDATA%\adder-control\<name>` on Windows.
pub fn file(name: &str) -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("adder-control").join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_in_range_and_use_stage_three() {
        let mut c = Config::default();
        let before = c.clone();
        c.sanitize();
        assert_eq!(c, before);
        assert_eq!(c.profile().current_dpi(), 1600);
    }

    #[test]
    fn a_damaged_file_is_pulled_into_range() {
        let mut c: Config = serde_json::from_str(
            r#"{"active":9,"profiles":[{"stage":40,"stages":[1,800,1600,3200,60000],"polling":333,"idle_minutes":0}]}"#,
        )
        .unwrap();
        c.sanitize();
        let p = c.profile();
        assert_eq!((c.active, p.stage, p.stages[0], p.stages[4], p.polling, p.idle_minutes), (0, 4, 200, 6400, 1000, 1));
    }

    #[test]
    fn the_clock_picks_the_preset() {
        let mut p = Profile { schedule_on: true, ..Profile::default() };
        let at = |p: &Profile, h: u16, m: u16| p.brightness_at(h * 60 + m);
        assert_eq!((at(&p, 6, 59), at(&p, 7, 0), at(&p, 19, 59), at(&p, 20, 0), at(&p, 0, 0)), (20, 100, 100, 20, 20));
        // A "day" that runs through midnight, for someone who works nights.
        (p.day.start, p.night.start) = (20 * 60, 7 * 60);
        assert_eq!((at(&p, 23, 0), at(&p, 3, 0), at(&p, 12, 0)), (100, 100, 20));
        p.night.start = p.day.start;
        assert_eq!(at(&p, 12, 0), 100);
        p.schedule_on = false;
        assert_eq!(at(&p, 12, 0), 65);
    }

    #[test]
    fn names_do_not_repeat() {
        let mut c = Config::default();
        assert_eq!(c.unused_name("Default"), "Default 2");
        c.profiles.push(Profile { name: "Default 2".into(), ..Profile::default() });
        assert_eq!(c.unused_name("Default"), "Default 3");
        assert_eq!(c.unused_name("Games"), "Games");
    }
}
