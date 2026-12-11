//! Windows: the notification-area helper that stays running, and a few system
//! calls the settings window needs.

use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::process::Command;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use adder_control::service::{Choice, Service, Status};
use adder_control::{config, hid};
use windows_sys::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, SYSTEMTIME, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Power::{RegisterPowerSettingNotification, POWERBROADCAST_SETTING};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows_sys::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::art;

const CLASS: &str = "AdderControlAgent";
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "AdderControl";
const WM_TRAY: u32 = WM_APP + 1;
const WM_RELOAD: u32 = WM_APP + 2;
// Tray menu commands. Stages and profiles count up from their base.
const OPEN: usize = 1;
const QUIT: usize = 2;
const STAGES: usize = 3;
const LIGHTS: usize = 4;
const STAGE: usize = 10;
const PROFILE: usize = 100;
/// `WM_DEVICECHANGE` code for "something was plugged in or removed".
const DEVICES_CHANGED: usize = 0x0007;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn agent_window() -> HWND {
    unsafe { FindWindowW(wide(CLASS).as_ptr(), null()) }
}

pub fn agent_running() -> bool {
    !agent_window().is_null()
}

pub fn notify_agent() {
    let window = agent_window();
    if !window.is_null() {
        unsafe { PostMessageW(window, WM_RELOAD, 0, 0) };
    }
}

fn spawn(argument: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Command::new(exe).arg(argument).spawn().map(drop).map_err(|e| e.to_string())
}

pub fn start_agent() -> Result<(), String> {
    spawn("--background")
}

/// Bring an already open settings window to the front.
pub fn focus_window() -> bool {
    unsafe {
        let window = FindWindowW(null(), wide("Adder Control").as_ptr());
        if window.is_null() {
            return false;
        }
        if IsIconic(window) != 0 {
            ShowWindow(window, SW_RESTORE);
        }
        SetForegroundWindow(window);
        true
    }
}

pub fn open_mouse_settings() -> Result<(), String> {
    Command::new("control.exe").arg("main.cpl").spawn().map(drop).map_err(|e| e.to_string())
}

pub fn autostart() -> bool {
    let mut size = 0u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            wide(RUN_VALUE).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut size,
        )
    };
    result == 0
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let (key, name) = (wide(RUN_KEY), wide(RUN_VALUE));
    let result = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let command = wide(&format!("\"{}\" --background", exe.display()));
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                command.as_ptr().cast(),
                (command.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) }
    };
    if result == 0 {
        Ok(())
    } else {
        Err(format!("Windows error {result}"))
    }
}

/// Local time, in minutes after midnight.
pub fn minute_of_day() -> u16 {
    let mut time: SYSTEMTIME = unsafe { zeroed() };
    unsafe { GetLocalTime(&mut time) };
    time.wHour * 60 + time.wMinute
}

struct Agent {
    service: Service,
    status_file: Option<PathBuf>,
    written: Option<Status>,
    icon: HICON,
    /// Message Explorer sends after it restarts, when the icon must be re-added.
    taskbar_restarted: u32,
}

thread_local! {
    static AGENT: RefCell<Option<Agent>> = const { RefCell::new(None) };
}

/// Run `f` on the agent. Does nothing if it is already borrowed, which can
/// happen while Windows runs a menu's own message loop.
fn with<R>(f: impl FnOnce(&mut Agent) -> R) -> Option<R> {
    AGENT.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

fn idle() -> Duration {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if GetLastInputInfo(&mut info) == 0 {
            return Duration::ZERO;
        }
        Duration::from_millis(GetTickCount().wrapping_sub(info.dwTime) as u64)
    }
}

impl Agent {
    fn tick(&mut self) {
        self.service.tick(Instant::now(), idle(), minute_of_day());
        if self.written.as_ref() != Some(&self.service.status) {
            if let Some(path) = &self.status_file {
                let _ = path.parent().map(std::fs::create_dir_all);
                let _ = serde_json::to_string(&self.service.status).map(|s| std::fs::write(path, s));
            }
            self.written = Some(self.service.status.clone());
        }
    }
}

fn tray(window: HWND, icon: HICON, action: u32) {
    unsafe {
        let mut data: NOTIFYICONDATAW = zeroed();
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = window;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = icon;
        for (slot, unit) in data.szTip.iter_mut().zip(wide("Adder Control")) {
            *slot = unit;
        }
        Shell_NotifyIconW(action, &data);
    }
}

fn open_window() {
    if !focus_window() {
        let _ = spawn("--window");
    }
}

/// Add one line to a menu, ticked or not.
unsafe fn item(menu: HMENU, id: usize, label: &str, ticked: bool) {
    let tick = if ticked { MF_CHECKED } else { 0 };
    // A single "&" would be taken as a shortcut key marker.
    unsafe { AppendMenuW(menu, MF_STRING | tick, id, wide(&label.replace('&', "&&")).as_ptr()) };
}

unsafe fn line(menu: HMENU) {
    unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, null()) };
}

fn menu(window: HWND) {
    let Some(config) = with(|a| {
        a.service.reload();
        a.service.config.clone()
    }) else {
        return;
    };
    let current = config.profile();
    // The menu runs its own message loop, so the agent is not borrowed here.
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        item(menu, OPEN, "Open Adder Control", false);
        line(menu);
        for (i, profile) in config.profiles.iter().enumerate() {
            item(menu, PROFILE + i, &profile.name, i == config.active);
        }
        line(menu);
        let stages = CreatePopupMenu();
        for (i, dpi) in current.stages.iter().enumerate() {
            let label = format!("Stage {}  ({dpi} DPI)", i + 1);
            item(stages, STAGE + i, &label, current.stages_on && current.stage == i);
        }
        // Destroying the main menu also destroys this one.
        AppendMenuW(menu, MF_POPUP, stages as usize, wide("DPI stage").as_ptr());
        item(menu, STAGES, "Sensitivity stages", current.stages_on);
        item(menu, LIGHTS, "Turn off lighting", !current.lights_on);
        line(menu);
        item(menu, QUIT, "Quit", false);
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        SetForegroundWindow(window);
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, window, null());
        DestroyMenu(menu);
        chosen as usize
    };
    let choice = match chosen {
        OPEN => return open_window(),
        QUIT => {
            unsafe { DestroyWindow(window) };
            return;
        }
        STAGES => Choice::ToggleStages,
        LIGHTS => Choice::ToggleLights,
        n if n >= PROFILE => Choice::Profile(n - PROFILE),
        n if n >= STAGE => Choice::Stage(n - STAGE),
        _ => return,
    };
    with(|a| {
        a.service.choose(choice);
        a.tick();
    });
}

unsafe extern "system" fn handle(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_TIMER | WM_RELOAD => {
            with(Agent::tick);
            0
        }
        WM_TRAY => {
            match (lparam as u32) & 0xFFFF {
                WM_LBUTTONUP => open_window(),
                WM_RBUTTONUP => menu(window),
                _ => {}
            }
            0
        }
        WM_POWERBROADCAST => {
            if wparam as u32 == PBT_POWERSETTINGCHANGE {
                // Only the display state was registered. 0 means off.
                let setting = unsafe { &*(lparam as *const POWERBROADCAST_SETTING) };
                let off = setting.Data[0] == 0;
                with(|a| {
                    a.service.display_off = off;
                    a.tick();
                });
            } else if wparam as u32 == PBT_APMRESUMEAUTOMATIC {
                with(|a| a.service.reconnect(Instant::now(), Duration::from_secs(2)));
            }
            1
        }
        WM_DEVICECHANGE => {
            if wparam == DEVICES_CHANGED {
                with(|a| a.service.reconnect(Instant::now(), Duration::from_millis(1500)));
            }
            1
        }
        WM_DESTROY => {
            with(|a| {
                a.service.finish(minute_of_day());
                tray(window, a.icon, NIM_DELETE);
            });
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => {
            if with(|a| a.taskbar_restarted) == Some(message) {
                with(|a| tray(window, a.icon, NIM_ADD));
            }
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
    }
}

/// The part that stays running. Returns when "Quit" is chosen.
pub fn run_agent() {
    unsafe {
        let mutex = CreateMutexW(null(), 0, wide("Local\\AdderControlAgent").as_ptr());
        if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let instance = GetModuleHandleW(null());
        let class = wide(CLASS);
        let mut info: WNDCLASSW = zeroed();
        info.lpfnWndProc = Some(handle);
        info.hInstance = instance;
        info.lpszClassName = class.as_ptr();
        RegisterClassW(&info);
        // A hidden ordinary window: message-only windows miss broadcasts.
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Adder Control helper").as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            return;
        }

        let mut pixels = art::icon_rgba(32);
        pixels.chunks_mut(4).for_each(|p| p.swap(0, 2));
        let mask = [0u8; 32 * 32 / 8];
        let icon = CreateIcon(instance, 32, 32, 1, 32, mask.as_ptr(), pixels.as_ptr());

        let service = Service::new(config::file("config.json"), hid::open);
        AGENT.with(|a| {
            *a.borrow_mut() = Some(Agent {
                service,
                status_file: config::file("status.json"),
                written: None,
                icon,
                taskbar_restarted: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            })
        });
        tray(window, icon, NIM_ADD);
        RegisterPowerSettingNotification(window, &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        SetTimer(window, 1, 500, None);

        let mut message: MSG = zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}
