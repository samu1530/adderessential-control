//! The real mouse, reached through the operating system's HID layer.

use std::thread::sleep;
use std::time::Duration;

use hidapi::{HidApi, HidDevice};

use crate::protocol::{Mouse, Report, Transport, LEN, PRODUCTS, VENDOR};

struct Hid(HidDevice);

impl Transport for Hid {
    fn exchange(&mut self, request: &Report) -> Result<Report, String> {
        // The first byte is the HID report id, which this mouse does not use.
        let mut buf = [0u8; LEN + 1];
        buf[1..].copy_from_slice(request);
        self.0.send_feature_report(&buf).map_err(|e| e.to_string())?;
        let mut reply = [0; LEN];
        for _ in 0..5 {
            sleep(Duration::from_millis(8));
            let mut got = [0u8; LEN + 1];
            self.0.get_feature_report(&mut got).map_err(|e| e.to_string())?;
            reply.copy_from_slice(&got[1..]);
            // Status 1 means "still working on it".
            if reply[0] != 0x01 {
                break;
            }
        }
        Ok(reply)
    }
}

/// Find a DeathAdder Essential. The mouse shows up as several HID collections,
/// so each is tried until one answers.
pub fn open() -> Result<Mouse, String> {
    let api = HidApi::new().map_err(|e| e.to_string())?;
    let mut found: Vec<_> = api
        .device_list()
        .filter(|d| d.vendor_id() == VENDOR && PRODUCTS.contains(&d.product_id()))
        .collect();
    if found.is_empty() {
        return Err("No DeathAdder Essential found.".into());
    }
    found.sort_by_key(|d| d.interface_number());
    let mut last = String::new();
    for d in found {
        match d.open_device(&api) {
            Ok(device) => {
                let mut mouse = Mouse::new(Box::new(Hid(device)), d.product_id());
                match mouse.firmware() {
                    Ok(_) => return Ok(mouse),
                    Err(e) => last = e,
                }
            }
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("The mouse was found but did not respond ({last}). Quit Razer Synapse and try again."))
}
