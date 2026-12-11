//! Decides what the mouse should be doing right now and sends only what changed.

use std::time::Duration;

use crate::config::Profile;
use crate::protocol::{Effect, Mouse};

/// What the computer is doing.
#[derive(Clone, Copy, Default)]
pub struct Surroundings {
    /// Time since the last key press or mouse movement.
    pub idle: Duration,
    pub display_off: bool,
    /// Local time, in minutes after midnight.
    pub minute: u16,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Target {
    pub dpi: u16,
    pub polling: u16,
    pub effect: Effect,
    pub brightness: u8,
}

pub fn target(p: &Profile, now: Surroundings) -> Target {
    let dark = !p.lights_on
        || (p.off_with_display && now.display_off)
        || (p.off_when_idle && now.idle >= Duration::from_secs(p.idle_minutes as u64 * 60));
    Target {
        dpi: p.current_dpi(),
        polling: p.polling,
        effect: p.effect,
        brightness: if dark { 0 } else { (p.brightness_at(now.minute) as u16 * 255 / 100) as u8 },
    }
}

/// Remembers what the mouse was last told.
#[derive(Default)]
pub struct Engine {
    dpi: Option<u16>,
    polling: Option<u16>,
    effect: Option<Effect>,
    brightness: Option<u8>,
}

impl Engine {
    /// Forget everything, so the next `apply` sends it all again. Used after the
    /// mouse is plugged in and after the PC wakes up.
    pub fn forget(&mut self) {
        *self = Engine::default();
    }

    pub fn apply(&mut self, mouse: &mut Mouse, t: Target) -> Result<(), String> {
        if self.polling != Some(t.polling) {
            mouse.set_polling(t.polling)?;
            self.polling = Some(t.polling);
        }
        if self.dpi != Some(t.dpi) {
            mouse.set_dpi(t.dpi)?;
            self.dpi = Some(t.dpi);
        }
        if self.effect != Some(t.effect) {
            mouse.set_effect(t.effect)?;
            self.effect = Some(t.effect);
        }
        if self.brightness != Some(t.brightness) {
            mouse.set_brightness(t.brightness)?;
            self.brightness = Some(t.brightness);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::sim::Sim;

    fn idle(minutes: u64) -> Surroundings {
        Surroundings { idle: Duration::from_secs(minutes * 60), ..Default::default() }
    }

    #[test]
    fn lights_go_out_when_idle_and_come_back() {
        let p = Profile::default();
        assert_eq!(target(&p, idle(14)).brightness, 165);
        assert_eq!(target(&p, idle(15)).brightness, 0);
        assert_eq!(target(&p, idle(0)).brightness, 165);
        let never = Profile { off_when_idle: false, ..p };
        assert_eq!(target(&never, idle(600)).brightness, 165);
    }

    #[test]
    fn the_display_only_matters_when_asked() {
        let off = Surroundings { display_off: true, ..Default::default() };
        let mut p = Profile::default();
        assert_ne!(target(&p, off).brightness, 0);
        p.off_with_display = true;
        assert_eq!(target(&p, off).brightness, 0);
    }

    #[test]
    fn the_schedule_replaces_the_slider_but_not_the_off_switches() {
        let mut p = Profile { schedule_on: true, ..Profile::default() };
        let noon = Surroundings { minute: 12 * 60, ..Default::default() };
        let late = Surroundings { minute: 22 * 60, ..Default::default() };
        assert_eq!((target(&p, noon).brightness, target(&p, late).brightness), (255, 51));
        p.night.brightness = 0;
        assert_eq!(target(&p, late).brightness, 0);
        assert_eq!(target(&p, Surroundings { idle: Duration::from_secs(3600), ..noon }).brightness, 0);
        p.lights_on = false;
        assert_eq!(target(&p, noon).brightness, 0);
    }

    #[test]
    fn only_changes_are_sent() {
        let sim = Sim::default();
        let mut mouse = Mouse::new(Box::new(sim.clone()), 0x006E);
        let writes = || sim.0.lock().unwrap().writes;
        let mut engine = Engine::default();
        let mut p = Profile::default();
        engine.apply(&mut mouse, target(&p, idle(0))).unwrap();
        // Polling rate, DPI, and effect and brightness for two lights.
        assert_eq!(writes(), 6);
        engine.apply(&mut mouse, target(&p, idle(0))).unwrap();
        assert_eq!(writes(), 6);
        p.stage = 4;
        engine.apply(&mut mouse, target(&p, idle(0))).unwrap();
        assert_eq!((writes(), sim.0.lock().unwrap().dpi), (7, 6400));
        engine.forget();
        engine.apply(&mut mouse, target(&p, idle(0))).unwrap();
        assert_eq!(writes(), 13);
    }

    #[test]
    fn a_failed_send_is_tried_again() {
        let sim = Sim::default();
        let mut mouse = Mouse::new(Box::new(sim.clone()), 0x006E);
        let mut engine = Engine::default();
        let t = target(&Profile::default(), idle(0));
        sim.0.lock().unwrap().unplugged = true;
        assert!(engine.apply(&mut mouse, t).is_err());
        sim.0.lock().unwrap().unplugged = false;
        engine.apply(&mut mouse, t).unwrap();
        assert_eq!(sim.0.lock().unwrap().dpi, 1600);
    }
}
