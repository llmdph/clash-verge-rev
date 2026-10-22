use std::sync::mpsc::Sender;
use std::time::Duration;

use tokio::sync::watch;

use crate::model::{Cmd, Work};


pub fn canonical_hotkey(func: &str) -> Option<&'static str> {
    Some(match func.trim() {
        "rule" | "clash_mode_rule" => "clash_mode_rule",
        "global" | "clash_mode_global" => "clash_mode_global",
        "direct" | "clash_mode_direct" => "clash_mode_direct",
        "openOrCloseDashboard" | "open_or_close_dashboard" => "open_or_close_dashboard",
        "toggleSystemProxy" | "toggle_system_proxy" => "toggle_system_proxy",
        "toggleTunMode" | "toggle_tun_mode" => "toggle_tun_mode",
        "entryLightweightMode" | "entry_lightweight_mode" => "entry_lightweight_mode",
        "reactivateProfiles" | "reactivate_profiles" => "reactivate_profiles",
        _ => return None,
    })
}

pub fn start(cmd_tx: Sender<Work>) -> watch::Sender<Vec<String>> {
    let (tx, rx) = watch::channel(Vec::new());
    #[cfg(windows)]
    std::thread::Builder::new().name("verge-hotkey".into()).spawn(move || run(rx, cmd_tx)).ok();
    #[cfg(not(windows))]
    {
        let _ = (rx, cmd_tx);
    }
    tx
}

#[cfg(windows)]
fn run(mut rx: watch::Receiver<Vec<String>>, cmd_tx: Sender<Work>) {
    let mut current = Vec::new();
    loop {
        if rx.has_changed().unwrap_or(false) {
            current = rx.borrow_and_update().clone();
            unregister_all();
            for (index, line) in current.iter().enumerate() {
                if let Some((mods, vk)) = parse(line) {
                    unsafe { RegisterHotKey(std::ptr::null_mut(), (index + 1) as i32, mods | 0x4000, vk); }
                }
            }
        }
        let mut message = Msg::default();
        let found = unsafe { PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, 1) };
        if found != 0 && message.message == 0x0312 {
            let index = message.wparam as usize;
            if index > 0 && let Some(line) = current.get(index - 1) {
                let func = line.split(',').next().unwrap_or("").trim().to_string();
                if !func.is_empty() {
                    let _ = cmd_tx.send(Work { job: None, cmd: Cmd::RunHotkey(func) });
                }
            }
        } else {
            std::thread::sleep(Duration::from_millis(40));
        }
    }
}

#[cfg(windows)]
fn unregister_all() {
    for id in 1..64 {
        unsafe { UnregisterHotKey(std::ptr::null_mut(), id); }
    }
}

#[cfg(windows)]
fn parse(line: &str) -> Option<(u32, u32)> {
    let chord = line.split(',').nth(1)?.trim();
    if chord.is_empty() { return None; }
    let mut mods = 0u32;
    let mut vk = None;
    for part in chord.split('+') {
        match part.trim().to_ascii_uppercase().as_str() {
            "CTRL" | "CONTROL" => mods |= 0x0002,
            "ALT" | "OPTION" => mods |= 0x0001,
            "SHIFT" => mods |= 0x0004,
            "CMD" | "META" | "WIN" | "SUPER" => mods |= 0x0008,
            other => vk = key_code(other),
        }
    }
    Some((mods, vk?))
}

#[cfg(windows)]
fn key_code(token: &str) -> Option<u32> {
    let bytes = token.as_bytes();
    if bytes.len() == 1 {
        let byte = bytes[0];
        if byte.is_ascii_alphabetic() || byte.is_ascii_digit() {
            return Some(byte.to_ascii_uppercase() as u32);
        }
    }
    if let Some(rest) = token.strip_prefix('F') && let Ok(number) = rest.parse::<u32>() && (1..=24).contains(&number) {
        return Some(0x6F + number);
    }
    Some(match token.to_ascii_uppercase().as_str() {
        "SPACE" => 0x20,
        "TAB" => 0x09,
        "ESC" | "ESCAPE" => 0x1B,
        "ENTER" | "RETURN" => 0x0D,
        "UP" => 0x26,
        "DOWN" => 0x28,
        "LEFT" => 0x25,
        "RIGHT" => 0x27,
        "DELETE" | "DEL" => 0x2E,
        "BACKSPACE" => 0x08,
        "INSERT" | "INS" => 0x2D,
        "HOME" => 0x24,
        "END" => 0x23,
        "PAGEUP" | "PGUP" => 0x21,
        "PAGEDOWN" | "PGDN" => 0x22,
        "," | "COMMA" => 0xBC,
        "." | "PERIOD" => 0xBE,
        "/" | "SLASH" => 0xBF,
        ";" | "SEMICOLON" => 0xBA,
        "'" | "QUOTE" => 0xDE,
        "[" | "BRACKETLEFT" => 0xDB,
        "]" | "BRACKETRIGHT" => 0xDD,
        "\\" | "BACKSLASH" => 0xDC,
        "-" | "MINUS" => 0xBD,
        "=" | "EQUAL" | "+" => 0xBB,
        "`" | "GRAVE" | "BACKQUOTE" => 0xC0,
        _ => return None,
    })
}

#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy)]
struct Msg {
    hwnd: *mut core::ffi::c_void,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    x: i32,
    y: i32,
}

#[cfg(windows)]
impl Default for Msg {
    fn default() -> Self {
        Self { hwnd: std::ptr::null_mut(), message: 0, wparam: 0, lparam: 0, time: 0, x: 0, y: 0 }
    }
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterHotKey(hwnd: *mut core::ffi::c_void, id: i32, mods: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: *mut core::ffi::c_void, id: i32) -> i32;
    fn PeekMessageW(msg: *mut Msg, hwnd: *mut core::ffi::c_void, min: u32, max: u32, remove: u32) -> i32;
}
