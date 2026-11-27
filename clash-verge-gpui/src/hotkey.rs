use std::sync::mpsc::Sender;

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
    std::thread::Builder::new()
        .name("verge-hotkey".into())
        .spawn(move || run(rx, cmd_tx))
        .ok();
    #[cfg(not(windows))]
    {
        let _ = (rx, cmd_tx);
    }
    tx
}

#[cfg(windows)]
const WM_QUIT: u32 = 0x0012;
#[cfg(windows)]
const WM_HOTKEY: u32 = 0x0312;
#[cfg(windows)]
const WM_APP_RELOAD: u32 = 0x8000 + 1;
#[cfg(windows)]
const PM_NOREMOVE: u32 = 0x0000;
#[cfg(windows)]
const MOD_NOREPEAT: u32 = 0x4000;

#[cfg(windows)]
fn run(mut rx: watch::Receiver<Vec<String>>, cmd_tx: Sender<Work>) {
    // Force Win32 message queue creation before spawning the watch bridge so
    // PostThreadMessageW cannot race with queue initialization.
    let mut init_msg = Msg::default();
    unsafe {
        PeekMessageW(&mut init_msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
    }
    let tid = unsafe { GetCurrentThreadId() };

    let mut registered_ids: Vec<i32> = Vec::new();
    let mut current = rx.borrow_and_update().clone();
    apply_hotkeys(&current, &mut registered_ids);
    let mut bridge_rx = rx.clone();

    if std::thread::Builder::new()
        .name("verge-hotkey-watch".into())
        .spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread().build() {
                rt.block_on(async move {
                    while bridge_rx.changed().await.is_ok() {
                        unsafe {
                            PostThreadMessageW(tid, WM_APP_RELOAD, 0, 0);
                        }
                    }
                });
            }
            unsafe {
                PostThreadMessageW(tid, WM_QUIT, 0, 0);
            }
        })
        .is_err()
    {
        unregister_all(&mut registered_ids);
        return;
    }

    let mut message = Msg::default();
    while unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) } > 0 {
        match message.message {
            WM_APP_RELOAD => {
                if rx.has_changed().unwrap_or(false) {
                    current = rx.borrow_and_update().clone();
                    apply_hotkeys(&current, &mut registered_ids);
                }
            }
            WM_HOTKEY => {
                let id = message.wparam as i32;
                if id > 0
                    && registered_ids.contains(&id)
                    && let Some(line) = current.get((id - 1) as usize)
                    && let Some((func, _, _)) = parse(line)
                {
                    let _ = cmd_tx.send(Work {
                        job: None,
                        cmd: Cmd::RunHotkey(func),
                    });
                }
            }
            _ => {}
        }
    }

    unregister_all(&mut registered_ids);
}

#[cfg(windows)]
fn apply_hotkeys(lines: &[String], registered_ids: &mut Vec<i32>) {
    unregister_all(registered_ids);
    // Win32 application hotkey IDs must remain in 0x0000..=0xBFFF.
    for (index, line) in lines.iter().enumerate() {
        let Ok(id) = i32::try_from(index + 1) else {
            break;
        };
        if id > 0xBFFF {
            break;
        }
        let Some((_, mods, vk)) = parse(line) else {
            continue;
        };
        if unsafe { RegisterHotKey(std::ptr::null_mut(), id, mods | MOD_NOREPEAT, vk) } != 0 {
            registered_ids.push(id);
        }
    }
}

#[cfg(windows)]
fn unregister_all(registered_ids: &mut Vec<i32>) {
    for id in registered_ids.drain(..) {
        unsafe {
            UnregisterHotKey(std::ptr::null_mut(), id);
        }
    }
}

#[cfg(windows)]
fn parse(line: &str) -> Option<(String, u32, u32)> {
    let (func, raw_chord) = line.split_once(',')?;
    let func = func.trim();
    let chord = raw_chord.trim();
    if func.is_empty() || chord.is_empty() {
        return None;
    }

    let mut mods = 0u32;
    let mut vk = None;

    // Handle trailing '+' when '+' itself is the key (e.g. "Ctrl++" or "Ctrl+Shift++").
    if let Some(before_plus) = chord.strip_suffix('+')
        && let Some(mods_part) = before_plus.trim_end().strip_suffix('+')
    {
        for part in mods_part.split('+') {
            let token = part.trim();
            if token.is_empty() {
                return None;
            }
            mods |= modifier_bit(token)?;
        }
        vk = key_code("+");
    } else {
        for part in chord.split('+') {
            let token = part.trim();
            if token.is_empty() {
                return None;
            }
            if let Some(bit) = modifier_bit(token) {
                mods |= bit;
            } else {
                if vk.is_some() {
                    return None;
                }
                vk = Some(key_code(token)?);
            }
        }
    }

    let vk = vk?;
    // Reject bare modifier-less keys except F1..=F12 (0x70..=0x7B) so single keys cannot hijack OS input.
    if mods == 0 && !(0x70..=0x7B).contains(&vk) {
        return None;
    }
    Some((func.to_string(), mods, vk))
}

#[cfg(windows)]
fn modifier_bit(token: &str) -> Option<u32> {
    Some(match token.to_ascii_uppercase().as_str() {
        "CTRL" | "CONTROL" => 0x0002,
        "ALT" | "OPTION" => 0x0001,
        "SHIFT" => 0x0004,
        "CMD" | "META" | "WIN" | "SUPER" => 0x0008,
        _ => return None,
    })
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
    if let Some(rest) = token.strip_prefix('F').or_else(|| token.strip_prefix('f'))
        && let Ok(number) = rest.parse::<u32>()
        && (1..=24).contains(&number)
    {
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
        "=" | "EQUAL" | "+" | "PLUS" => 0xBB,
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
        Self {
            hwnd: std::ptr::null_mut(),
            message: 0,
            wparam: 0,
            lparam: 0,
            time: 0,
            x: 0,
            y: 0,
        }
    }
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterHotKey(hwnd: *mut core::ffi::c_void, id: i32, mods: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: *mut core::ffi::c_void, id: i32) -> i32;
    fn PeekMessageW(
        msg: *mut Msg,
        hwnd: *mut core::ffi::c_void,
        min: u32,
        max: u32,
        remove: u32,
    ) -> i32;
    fn GetMessageW(
        msg: *mut Msg,
        hwnd: *mut core::ffi::c_void,
        min: u32,
        max: u32,
    ) -> i32;
    fn PostThreadMessageW(
        thread_id: u32,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> i32;
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
}
