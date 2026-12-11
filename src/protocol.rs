//! The 90-byte reports a Razer mouse accepts as HID feature reports.
//!
//! The command numbers come from the OpenRazer project's driver, which lists the
//! DeathAdder Essential (`driver/razerchromacommon.c`, `razermouse_driver.c`).

pub const LEN: usize = 90;
pub type Report = [u8; LEN];

pub const VENDOR: u16 = 0x1532;
/// Original, White Edition and 2021 DeathAdder Essential.
pub const PRODUCTS: [u16; 3] = [0x006E, 0x0071, 0x0098];
/// The 2021 model has no light in the scroll wheel.
const LOGO_ONLY: u16 = 0x0098;

const STORE: u8 = 0x01;
const WHEEL: u8 = 0x01;
const LOGO: u8 = 0x04;
const GREEN: [u8; 3] = [0, 255, 0];

const BUSY: u8 = 0x01;
const OK: u8 = 0x02;

/// Transaction ids: one for general commands, another for lighting.
const GENERAL: u8 = 0xFF;
const LIGHT: u8 = 0x3F;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Effect {
    #[default]
    Static,
    Breathing,
}

pub fn checksum(r: &Report) -> u8 {
    r[2..88].iter().fold(0, |a, b| a ^ b)
}

/// A request. `args` also sets the data size, so reads pass zero-filled slots.
pub fn request(transaction: u8, class: u8, command: u8, args: &[u8]) -> Report {
    let mut r = [0; LEN];
    r[1] = transaction;
    r[5] = args.len() as u8;
    r[6] = class;
    r[7] = command;
    r[8..8 + args.len()].copy_from_slice(args);
    r[88] = checksum(&r);
    r
}

/// One request and its reply.
pub trait Transport {
    fn exchange(&mut self, request: &Report) -> Result<Report, String>;
}

pub struct Mouse {
    link: Box<dyn Transport>,
    pub product: u16,
}

impl Mouse {
    pub fn new(link: Box<dyn Transport>, product: u16) -> Mouse {
        Mouse { link, product }
    }

    /// Send a command and return the argument bytes of a successful reply.
    fn call(&mut self, transaction: u8, class: u8, command: u8, args: &[u8]) -> Result<[u8; 80], String> {
        let sent = request(transaction, class, command, args);
        let mut last = String::new();
        for _ in 0..3 {
            let got = self.link.exchange(&sent)?;
            if got[6] != class || got[7] != command {
                last = "the mouse answered a different command".into();
            } else if got[0] == OK {
                let mut out = [0; 80];
                out.copy_from_slice(&got[8..88]);
                return Ok(out);
            } else {
                last = match got[0] {
                    BUSY => "the mouse is busy".into(),
                    s => format!("the mouse refused the command (status {s})"),
                };
            }
        }
        Err(last)
    }

    pub fn firmware(&mut self) -> Result<String, String> {
        let a = self.call(GENERAL, 0x00, 0x81, &[0; 2])?;
        Ok(format!("{}.{}", a[0], a[1]))
    }

    pub fn dpi(&mut self) -> Result<u16, String> {
        let a = self.call(GENERAL, 0x04, 0x85, &[0; 7])?;
        Ok(u16::from_be_bytes([a[1], a[2]]))
    }

    pub fn set_dpi(&mut self, dpi: u16) -> Result<(), String> {
        let [h, l] = dpi.to_be_bytes();
        self.call(GENERAL, 0x04, 0x05, &[STORE, h, l, h, l, 0, 0]).map(drop)
    }

    pub fn polling(&mut self) -> Result<u16, String> {
        let a = self.call(GENERAL, 0x00, 0x85, &[0])?;
        Ok(match a[0] {
            0x01 => 1000,
            0x08 => 125,
            _ => 500,
        })
    }

    pub fn set_polling(&mut self, hz: u16) -> Result<(), String> {
        let code = match hz {
            1000 => 0x01,
            125 => 0x08,
            _ => 0x02,
        };
        self.call(GENERAL, 0x00, 0x05, &[code]).map(drop)
    }

    fn lights(&self) -> &'static [u8] {
        if self.product == LOGO_ONLY {
            &[LOGO]
        } else {
            &[LOGO, WHEEL]
        }
    }

    pub fn set_effect(&mut self, effect: Effect) -> Result<(), String> {
        let [r, g, b] = GREEN;
        for &led in self.lights() {
            let args = match effect {
                Effect::Static => [STORE, led, 0x01, 0, 0, 0x01, r, g, b],
                Effect::Breathing => [STORE, led, 0x02, 0x01, 0, 0x01, r, g, b],
            };
            self.call(LIGHT, 0x0F, 0x02, &args)?;
        }
        Ok(())
    }

    /// `level` runs from 0 (dark) to 255.
    pub fn set_brightness(&mut self, level: u8) -> Result<(), String> {
        for &led in self.lights() {
            self.call(LIGHT, 0x0F, 0x04, &[STORE, led, level])?;
        }
        Ok(())
    }
}

/// A pretend mouse for the tests and `--demo`.
pub mod sim {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Copy, Default)]
    pub struct State {
        pub dpi: u16,
        pub polling_code: u8,
        /// Indexed by LED id.
        pub brightness: [u8; 5],
        pub effect: [u8; 5],
        pub writes: usize,
        pub unplugged: bool,
    }

    #[derive(Clone, Default)]
    pub struct Sim(pub Arc<Mutex<State>>);

    impl Transport for Sim {
        fn exchange(&mut self, request: &Report) -> Result<Report, String> {
            let mut s = self.0.lock().unwrap();
            if s.unplugged {
                return Err("unplugged".into());
            }
            let mut reply = *request;
            reply[0] = if request[88] == checksum(request) { OK } else { 0x03 };
            let a = &request[8..88];
            match (request[6], request[7]) {
                (0x00, 0x81) => reply[8..10].copy_from_slice(&[1, 0]),
                (0x04, 0x05) => s.dpi = u16::from_be_bytes([a[1], a[2]]),
                (0x04, 0x85) => reply[9..11].copy_from_slice(&s.dpi.to_be_bytes()),
                (0x00, 0x05) => s.polling_code = a[0],
                (0x00, 0x85) => reply[8] = s.polling_code,
                (0x0F, 0x02) => s.effect[a[1] as usize] = a[2],
                (0x0F, 0x04) => s.brightness[a[1] as usize] = a[2],
                _ => reply[0] = 0x05,
            }
            if request[7] < 0x80 {
                s.writes += 1;
            }
            Ok(reply)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_layout_matches_the_driver() {
        let r = request(0xFF, 0x04, 0x05, &[1, 0x06, 0x40, 0x06, 0x40, 0, 0]);
        assert_eq!(&r[..8], &[0, 0xFF, 0, 0, 0, 7, 0x04, 0x05]);
        assert_eq!(&r[8..13], &[1, 0x06, 0x40, 0x06, 0x40]);
        // XOR of everything from byte 2 up to the checksum itself.
        assert_eq!(r[88], 7 ^ 0x04 ^ 0x05 ^ 1);
        assert_eq!(r[89], 0);
    }

    #[test]
    fn values_survive_a_round_trip() {
        let sim = sim::Sim::default();
        let mut m = Mouse::new(Box::new(sim.clone()), 0x006E);
        m.set_dpi(3200).unwrap();
        m.set_polling(125).unwrap();
        assert_eq!((m.dpi().unwrap(), m.polling().unwrap()), (3200, 125));
        m.set_effect(Effect::Breathing).unwrap();
        m.set_brightness(166).unwrap();
        let s = *sim.0.lock().unwrap();
        assert_eq!((s.effect[4], s.effect[1], s.brightness[4], s.brightness[1]), (2, 2, 166, 166));
    }

    #[test]
    fn the_2021_model_only_lights_its_logo() {
        let sim = sim::Sim::default();
        let mut m = Mouse::new(Box::new(sim.clone()), 0x0098);
        m.set_brightness(200).unwrap();
        let s = *sim.0.lock().unwrap();
        assert_eq!((s.brightness[4], s.brightness[1]), (200, 0));
    }
}
