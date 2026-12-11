//! The few things that depend on the operating system.

#[cfg(any(windows, feature = "wincheck"))]
pub use crate::win::{
    agent_running, autostart, focus_window, minute_of_day, notify_agent, open_mouse_settings, run_agent,
    set_autostart, start_agent,
};

/// Elsewhere only `--demo` is useful, so these do nothing.
#[cfg(not(any(windows, feature = "wincheck")))]
mod other {
    pub fn agent_running() -> bool {
        false
    }
    pub fn autostart() -> bool {
        false
    }
    pub fn focus_window() -> bool {
        false
    }
    /// UTC here: only the demo asks, and it changes no mouse.
    pub fn minute_of_day() -> u16 {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        (since.as_secs() / 60 % (24 * 60)) as u16
    }
    pub fn notify_agent() {}
    pub fn open_mouse_settings() -> Result<(), String> {
        Err("Mouse properties are only available on Windows.".into())
    }
    pub fn run_agent() {}
    pub fn set_autostart(_on: bool) -> Result<(), String> {
        Ok(())
    }
    pub fn start_agent() -> Result<(), String> {
        Ok(())
    }
}

#[cfg(not(any(windows, feature = "wincheck")))]
pub use other::*;
