use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, mpsc::Sender};
use std::time::{Duration, Instant};

use tokio::sync::watch;

use crate::model::{ProxyGroup, Snapshot, Work};

static UP: AtomicU64 = AtomicU64::new(0);
static DOWN: AtomicU64 = AtomicU64::new(0);
static LIGHT: AtomicBool = AtomicBool::new(false);
static HIDDEN_AT: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Clone, Debug, PartialEq)]
pub struct TrayProfile {
    pub uid: String,
    pub name: String,
    pub current: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrayNode {
    pub name: String,
    pub now: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrayGroup {
    pub name: String,
    pub nodes: Vec<TrayNode>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TraySnap {
    pub english: bool,
    pub mode: String,
    pub system_proxy: bool,
    pub tun: bool,
    pub tray_event: String,
    pub show_icon: bool,
    pub show_speed: bool,
    pub groups_mode: String,
    pub inline_modes: bool,
    pub custom_common: bool,
    pub custom_proxy: bool,
    pub custom_tun: bool,
    pub profiles: Vec<TrayProfile>,
    pub groups: Vec<TrayGroup>,
    pub version: String,
    pub env_text: String,
    pub profile_name: String,
    pub auto_lite: bool,
    pub lite_minutes: u64,
}

impl Default for TraySnap {
    fn default() -> Self {
        Self {
            english: false,
            mode: "rule".into(),
            system_proxy: false,
            tun: false,
            tray_event: "main_window".into(),
            show_icon: true,
            show_speed: false,
            groups_mode: "default".into(),
            inline_modes: false,
            custom_common: false,
            custom_proxy: false,
            custom_tun: false,
            profiles: Vec::new(),
            groups: Vec::new(),
            version: "2.5.9".into(),
            env_text: String::new(),
            profile_name: String::new(),
            auto_lite: false,
            lite_minutes: 10,
        }
    }
}

pub fn note_speed(up: u64, down: u64) {
    UP.store(up, Ordering::Relaxed);
    DOWN.store(down, Ordering::Relaxed);
}

pub fn lightweight() -> bool {
    LIGHT.load(Ordering::Relaxed)
}

pub fn start(cmd_tx: Sender<Work>) -> watch::Sender<TraySnap> {
    let (tx, rx) = watch::channel(TraySnap::default());
    #[cfg(windows)]
    std::thread::Builder::new().name("verge-tray".into()).spawn(move || windows::run(rx, cmd_tx)).ok();
    #[cfg(not(windows))]
    std::thread::spawn(move || {
        let mut rx = rx;
        let _keep = cmd_tx;
        while rx.changed().is_ok() {}
    });
    tx
}

pub fn from_snapshot(snap: &Snapshot) -> TraySnap {
    let verge = &snap.verge;
    let profiles = snap.profiles.iter().filter(|card| card.kind == "remote" || card.kind == "local").map(|card| TrayProfile {
        uid: card.uid.clone(),
        name: card.name.clone(),
        current: card.current,
    }).collect::<Vec<_>>();
    let profile_name = profiles.iter().find(|item| item.current).map(|item| item.name.clone()).unwrap_or_default();
    TraySnap {
        english: verge.english(),
        mode: verge.mode.clone(),
        system_proxy: verge.system_proxy,
        tun: verge.tun,
        tray_event: verge.tray_event.clone(),
        show_icon: verge.enable_tray_icon,
        show_speed: verge.enable_tray_speed,
        groups_mode: if verge.tray_groups_mode.is_empty() { "default".into() } else { verge.tray_groups_mode.clone() },
        inline_modes: verge.tray_inline_outbound,
        custom_common: verge.common_tray_icon,
        custom_proxy: verge.sysproxy_tray_icon,
        custom_tun: verge.tun_tray_icon,
        groups: snap.groups.iter().filter(|group| !group.nodes.is_empty()).cloned().map(group_of).collect(),
        profiles,
        version: if verge.version.is_empty() { "2.5.9".into() } else { verge.version.clone() },
        env_text: env_text(verge),
        profile_name,
        auto_lite: verge.auto_lightweight,
        lite_minutes: verge.lightweight_minutes.max(1),
    }
}

fn group_of(group: ProxyGroup) -> TrayGroup {
    let now = group.now;
    TrayGroup { name: group.name, nodes: group.nodes.into_iter().map(|node| TrayNode { now: node.name == now, name: node.name }).collect() }
}

fn env_text(verge: &crate::model::VergeView) -> String {
    let ip = if verge.proxy_host.trim().is_empty() { "127.0.0.1" } else { verge.proxy_host.trim() };
    let http = format!("http://{ip}:{}", verge.mixed_port);
    let socks = format!("socks5://{ip}:{}", verge.mixed_port);
    match verge.env_type.as_str() {
        "cmd" => format!("set http_proxy={http}\r\nset https_proxy={http}"),
        "powershell" => format!("$env:HTTP_PROXY=\"{http}\"; $env:HTTPS_PROXY=\"{http}\""),
        "nushell" => format!("load-env {{ http_proxy: \"{http}\", https_proxy: \"{http}\" }}"),
        "fish" => format!("set -x http_proxy {http}; set -x https_proxy {http}"),
        _ => format!("export https_proxy={http} http_proxy={http} all_proxy={socks}"),
    }
}

pub fn install_custom_icon(kind: &str, source: &str) -> Result<(), String> {
    let source = Path::new(source);
    let ext = source.extension().and_then(|ext| ext.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext != "ico" && ext != "png" {
        return Err("请选择 ico 或 png 图标".into());
    }
    if !source.is_file() {
        return Err("找不到图标文件".into());
    }
    let dir = crate::store::app_home().join("icons");
    std::fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    clear_kind(&dir, kind);
    let dest = dir.join(format!("{kind}-{}.{ext}", unix_now()));
    std::fs::copy(source, dest).map_err(|err| err.to_string())?;
    Ok(())
}

fn clear_kind(dir: &Path, kind: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let prefix = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");
        if prefix == kind || prefix.starts_with(&format!("{kind}-")) {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|item| item.as_secs()).unwrap_or(0)
}

pub fn hide_main() -> bool {
    #[cfg(windows)]
    {
        if windows::show_main_window(0) {
            let mut slot = HIDDEN_AT.lock().unwrap_or_else(|err| err.into_inner());
            if slot.is_none() {
                *slot = Some(Instant::now());
            }
            return true;
        }
        return false;
    }
    #[cfg(not(windows))]
    false
}

pub fn show_main() {
    #[cfg(windows)]
    {
        let _ = windows::show_main_window(9);
        windows::foreground_main();
    }
    *HIDDEN_AT.lock().unwrap_or_else(|err| err.into_inner()) = None;
    LIGHT.store(false, Ordering::Relaxed);
}

pub fn enter_lightweight() {
    hide_main();
    LIGHT.store(true, Ordering::Relaxed);
}

pub fn toggle_main() {
    #[cfg(windows)]
    {
        if windows::main_visible() { hide_main(); } else { show_main(); }
    }
}

fn tick_lightweight(snap: &TraySnap) {
    if !snap.auto_lite { return; }
    let start = *HIDDEN_AT.lock().unwrap_or_else(|err| err.into_inner());
    let Some(start) = start else { return };
    if LIGHT.load(Ordering::Relaxed) { return; }
    if start.elapsed() >= Duration::from_secs(snap.lite_minutes.saturating_mul(60)) {
        LIGHT.store(true, Ordering::Relaxed);
    }
}

#[cfg(windows)]
#[allow(unsafe_op_in_unsafe_fn)]
mod windows {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::Sender;
    use std::time::{Duration, Instant};

    use super::{TraySnap, enter_lightweight, lightweight, show_main, tick_lightweight, toggle_main};
    use crate::model::{Cmd, DirKind, Work};

    const NIM_ADD: u32 = 0;
    const NIM_MODIFY: u32 = 1;
    const NIM_DELETE: u32 = 2;
    const NIF_MESSAGE: u32 = 1;
    const NIF_ICON: u32 = 2;
    const NIF_TIP: u32 = 4;
    const NIF_SHOWTIP: u32 = 0x80;
    const WM_TRAY: u32 = 0x8000 + 21;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_NULL: u32 = 0;
    const MF_STRING: u32 = 0;
    const MF_GRAYED: u32 = 1;
    const MF_POPUP: u32 = 0x10;
    const MF_CHECKED: u32 = 0x8;
    const MF_SEPARATOR: u32 = 0x800;
    const IMAGE_ICON: u32 = 1;
    const LR_LOADFROMFILE: u32 = 0x10;
    const LR_DEFAULTSIZE: u32 = 0x40;
    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 2;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassW(class: *const WndClass) -> u16;
        fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: *mut core::ffi::c_void, menu: *mut core::ffi::c_void, instance: *mut core::ffi::c_void, param: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
        fn DefWindowProcW(hwnd: *mut core::ffi::c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PeekMessageW(msg: *mut Msg, hwnd: *mut core::ffi::c_void, min: u32, max: u32, remove: u32) -> i32;
        fn PostMessageW(hwnd: *mut core::ffi::c_void, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut core::ffi::c_void;
        fn EnumWindows(cb: unsafe extern "system" fn(*mut core::ffi::c_void, isize) -> i32, param: isize) -> i32;
        fn GetWindowTextW(hwnd: *mut core::ffi::c_void, text: *mut u16, max: i32) -> i32;
        fn ShowWindow(hwnd: *mut core::ffi::c_void, cmd: i32) -> i32;
        fn IsWindowVisible(hwnd: *mut core::ffi::c_void) -> i32;
        fn SetForegroundWindow(hwnd: *mut core::ffi::c_void) -> i32;
        fn CreatePopupMenu() -> *mut core::ffi::c_void;
        fn DestroyMenu(menu: *mut core::ffi::c_void) -> i32;
        fn AppendMenuW(menu: *mut core::ffi::c_void, flags: u32, id: usize, text: *const u16) -> i32;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn TrackPopupMenu(menu: *mut core::ffi::c_void, flags: u32, x: i32, y: i32, reserved: i32, hwnd: *mut core::ffi::c_void, rect: *const core::ffi::c_void) -> i32;
        fn LoadImageW(instance: *mut core::ffi::c_void, name: *const u16, kind: u32, cx: i32, cy: i32, load: u32) -> *mut core::ffi::c_void;
        fn DestroyIcon(icon: *mut core::ffi::c_void) -> i32;
        fn CreateDIBSection(dc: *mut core::ffi::c_void, info: *const BitmapInfo, usage: u32, bits: *mut *mut u8, section: *mut core::ffi::c_void, offset: u32) -> *mut core::ffi::c_void;
        fn CreateBitmap(width: i32, height: i32, planes: u32, bits: u32, bits_ptr: *const u8) -> *mut core::ffi::c_void;
        fn DeleteObject(object: *mut core::ffi::c_void) -> i32;
        fn CreateIconIndirect(info: *const IconInfo) -> *mut core::ffi::c_void;
        fn OpenClipboard(hwnd: *mut core::ffi::c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, mem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
        fn CloseClipboard() -> i32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn Shell_NotifyIconW(message: u32, data: *const NotifyIcon) -> i32;
        fn ShellExecuteW(hwnd: *mut core::ffi::c_void, operation: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut core::ffi::c_void;
        fn GlobalLock(mem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
        fn GlobalUnlock(mem: *mut core::ffi::c_void) -> i32;
    }

    #[repr(C)]
    struct WndClass {
        style: u32,
        wnd_proc: unsafe extern "system" fn(*mut core::ffi::c_void, u32, usize, isize) -> isize,
        cls_extra: i32,
        wnd_extra: i32,
        instance: *mut core::ffi::c_void,
        icon: *mut core::ffi::c_void,
        cursor: *mut core::ffi::c_void,
        background: *mut core::ffi::c_void,
        menu: *const u16,
        class: *const u16,
    }

    #[repr(C)]
    struct Msg {
        hwnd: *mut core::ffi::c_void,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Point { x: i32, y: i32 }

    #[repr(C)]
    struct NotifyIcon {
        size: u32,
        hwnd: *mut core::ffi::c_void,
        id: u32,
        flags: u32,
        callback: u32,
        icon: *mut core::ffi::c_void,
        tip: [u16; 128],
        state: u32,
        state_mask: u32,
        info: [u16; 256],
        version: u32,
        info_title: [u16; 64],
        info_flags: u32,
        guid: [u8; 16],
        balloon: *mut core::ffi::c_void,
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: u32,
        size_image: u32,
        xppm: i32,
        yppm: i32,
        clr_used: u32,
        clr_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo { header: BitmapInfoHeader }

    #[repr(C)]
    struct IconInfo {
        icon: i32,
        x_hot: u32,
        y_hot: u32,
        mask: *mut core::ffi::c_void,
        color: *mut core::ffi::c_void,
    }

    enum Act {
        Mode(&'static str),
        Profile(String),
        Node { group: String, name: String },
        Delay(String),
        Proxy,
        Tun,
        Connections,
        Dir(DirKind),
        File(PathBuf),
        RestartCore,
        RestartApp,
        CopyEnv,
        Version,
        Quit,
        Dashboard,
        Lightweight,
    }

    unsafe extern "system" fn wnd_proc(hwnd: *mut core::ffi::c_void, msg: u32, wparam: usize, lparam: isize) -> isize {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    pub fn run(mut rx: tokio::sync::watch::Receiver<TraySnap>, cmd_tx: Sender<Work>) {
        let class = wide("ClashVergeTray");
        let title = wide("Clash Verge Tray");
        unsafe {
            let info = WndClass {
                style: 0,
                wnd_proc,
                cls_extra: 0,
                wnd_extra: 0,
                instance: std::ptr::null_mut(),
                icon: std::ptr::null_mut(),
                cursor: std::ptr::null_mut(),
                background: std::ptr::null_mut(),
                menu: std::ptr::null(),
                class: class.as_ptr(),
            };
            RegisterClassW(&info);
            let hwnd = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), 0, 0, 0, 0, 0, -3isize as *mut core::ffi::c_void, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
            if hwnd.is_null() { return; }
            let mut snap = rx.borrow().clone();
            let mut icon = load_icon(&snap);
            let mut added = sync_icon(hwnd, &snap, icon, false);
            let mut icon_stamp = icon_key(&snap);
            let mut tip_at = Instant::now();
            loop {
                if rx.has_changed().unwrap_or(false) {
                    snap = rx.borrow_and_update().clone();
                    let next_key = icon_key(&snap);
                    if next_key != icon_stamp {
                        let next = load_icon(&snap);
                        added = sync_icon(hwnd, &snap, next, added);
                        if !icon.is_null() && icon != next { DestroyIcon(icon); }
                        icon = next;
                        icon_stamp = next_key;
                    } else {
                        added = sync_icon(hwnd, &snap, icon, added);
                    }
                    tip_at = Instant::now();
                } else if tip_at.elapsed() >= Duration::from_secs(1) {
                    added = sync_icon(hwnd, &snap, icon, added);
                    tip_at = Instant::now();
                }
                tick_lightweight(&snap);
                let mut message = Msg { hwnd: std::ptr::null_mut(), message: 0, wparam: 0, lparam: 0, time: 0, x: 0, y: 0 };
                while PeekMessageW(&mut message, hwnd, 0, 0, 1) != 0 {
                    if message.message == WM_TRAY {
                        let event = message.lparam as u32;
                        if event == WM_RBUTTONUP || (event == WM_LBUTTONUP && snap.tray_event == "tray_menu") {
                            if let Some(act) = popup(hwnd, &snap) { dispatch(&cmd_tx, &snap, act); }
                        } else if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                            left_click(&cmd_tx, &snap);
                        }
                    } else {
                        TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                }
                std::thread::sleep(Duration::from_millis(40));
            }
        }
    }

    fn icon_key(snap: &TraySnap) -> String {
        format!("{}:{}:{}:{}:{}", snap.tun, snap.system_proxy, snap.custom_common, snap.custom_proxy, snap.custom_tun)
    }

    fn left_click(cmd_tx: &Sender<Work>, snap: &TraySnap) {
        match snap.tray_event.as_str() {
            "tray_menu" => {}
            "system_proxy" => dispatch(cmd_tx, snap, Act::Proxy),
            "tun" | "tun_mode" => dispatch(cmd_tx, snap, Act::Tun),
            "none" | "disable" => {}
            _ => show_main(),
        }
    }

    fn dispatch(cmd_tx: &Sender<Work>, snap: &TraySnap, act: Act) {
        let cmd = match act {
            Act::Mode(mode) => Cmd::SetMode(mode.into()),
            Act::Profile(uid) => Cmd::ActivateProfile(uid),
            Act::Node { group, name } => Cmd::SelectProxy { group, name },
            Act::Delay(group) => Cmd::DelayGroup { group, url: String::new() },
            Act::Proxy => Cmd::SetSystemProxy(!snap.system_proxy),
            Act::Tun => Cmd::SetTun(!snap.tun),
            Act::Connections => Cmd::CloseAllConnections,
            Act::Dir(kind) => Cmd::OpenDir(kind),
            Act::File(path) => { open_file(&path); return; }
            Act::RestartCore => Cmd::RestartCore,
            Act::RestartApp => Cmd::RestartApp,
            Act::CopyEnv => { copy_text(&snap.env_text); return; }
            Act::Version => { copy_text(&format!("v{}", snap.version)); return; }
            Act::Quit => Cmd::Quit,
            Act::Dashboard => { toggle_main(); return; }
            Act::Lightweight => {
                if lightweight() { show_main(); } else { enter_lightweight(); }
                return;
            }
        };
        let _ = cmd_tx.send(Work { job: None, cmd });
    }

    unsafe fn popup(hwnd: *mut core::ffi::c_void, snap: &TraySnap) -> Option<Act> {
        let mut acts = Vec::new();
        let menu = CreatePopupMenu();
        if menu.is_null() { return None; }
        push(menu, &mut acts, MF_STRING, Act::Dashboard, say(snap, "仪表板", "Dashboard"));
        separate(menu);
        let mode_menu = if snap.inline_modes { menu } else { CreatePopupMenu() };
        push_mode(mode_menu, &mut acts, snap, "rule", "规则模式", "Rule Mode");
        push_mode(mode_menu, &mut acts, snap, "global", "全局模式", "Global Mode");
        push_mode(mode_menu, &mut acts, snap, "direct", "直连模式", "Direct Mode");
        if !snap.inline_modes {
            let current = match snap.mode.as_str() {
                "global" => say(snap, "全局", "Global"),
                "direct" => say(snap, "直连", "Direct"),
                _ => say(snap, "规则", "Rule"),
            };
            let title = format!("{} ({current})", say(snap, "出站模式", "Outbound Modes"));
            AppendMenuW(menu, MF_POPUP, mode_menu as usize, wide(&title).as_ptr());
        }
        separate(menu);
        let profiles = CreatePopupMenu();
        if snap.profiles.is_empty() {
            AppendMenuW(profiles, MF_STRING | MF_GRAYED, 0, wide(&say(snap, "没有订阅", "No profiles")).as_ptr());
        }
        for profile in &snap.profiles {
            let flags = MF_STRING | if profile.current { MF_CHECKED } else { 0 };
            push(profiles, &mut acts, flags, Act::Profile(profile.uid.clone()), profile.name.clone());
        }
        AppendMenuW(menu, MF_POPUP, profiles as usize, wide(&say(snap, "订阅", "Profiles")).as_ptr());
        if snap.groups_mode != "disable" {
            let inline = snap.groups_mode == "inline";
            let proxies = if inline { menu } else { CreatePopupMenu() };
            for group in &snap.groups {
                let sub = CreatePopupMenu();
                push(sub, &mut acts, MF_STRING, Act::Delay(group.name.clone()), say(snap, "测试延迟", "Test Latency"));
                separate(sub);
                for node in &group.nodes {
                    let flags = MF_STRING | if node.now { MF_CHECKED } else { 0 };
                    push(sub, &mut acts, flags, Act::Node { group: group.name.clone(), name: node.name.clone() }, node.name.clone());
                }
                AppendMenuW(proxies, MF_POPUP, sub as usize, wide(&group.name).as_ptr());
            }
            if !inline {
                AppendMenuW(menu, MF_POPUP, proxies as usize, wide(&say(snap, "代理", "Proxies")).as_ptr());
            }
        }
        separate(menu);
        push(menu, &mut acts, MF_STRING | if snap.system_proxy { MF_CHECKED } else { 0 }, Act::Proxy, say(snap, "系统代理", "System Proxy"));
        push(menu, &mut acts, MF_STRING | if snap.tun { MF_CHECKED } else { 0 }, Act::Tun, say(snap, "TUN 模式", "TUN Mode"));
        separate(menu);
        push(menu, &mut acts, MF_STRING | if lightweight() { MF_CHECKED } else { 0 }, Act::Lightweight, say(snap, "轻量模式", "Lightweight Mode"));
        let dirs = CreatePopupMenu();
        push(dirs, &mut acts, MF_STRING, Act::Dir(DirKind::App), say(snap, "配置目录", "Configuration Directory"));
        push(dirs, &mut acts, MF_STRING, Act::Dir(DirKind::Core), say(snap, "内核目录", "Core Directory"));
        push(dirs, &mut acts, MF_STRING, Act::Dir(DirKind::Logs), say(snap, "日志目录", "Log Directory"));
        if let Some(path) = newest_log(false) {
            push(dirs, &mut acts, MF_STRING, Act::File(path), say(snap, "应用日志", "Application Log"));
        }
        if let Some(path) = newest_log(true) {
            push(dirs, &mut acts, MF_STRING, Act::File(path), say(snap, "内核日志", "Core Log"));
        }
        AppendMenuW(menu, MF_POPUP, dirs as usize, wide(&say(snap, "打开目录", "Open Directory")).as_ptr());
        let more = CreatePopupMenu();
        push(more, &mut acts, MF_STRING, Act::CopyEnv, say(snap, "复制环境变量", "Copy Environment Variables"));
        push(more, &mut acts, MF_STRING, Act::Connections, say(snap, "关闭所有连接", "Close All Connections"));
        push(more, &mut acts, MF_STRING, Act::RestartCore, say(snap, "重启 Clash 内核", "Restart Clash Core"));
        push(more, &mut acts, MF_STRING, Act::RestartApp, say(snap, "重启应用", "Restart Application"));
        push(more, &mut acts, MF_STRING, Act::Version, format!("{} {}", say(snap, "Verge 版本", "Verge Version"), snap.version));
        AppendMenuW(menu, MF_POPUP, more as usize, wide(&say(snap, "更多", "More")).as_ptr());
        separate(menu);
        push(menu, &mut acts, MF_STRING, Act::Quit, say(snap, "退出", "Exit"));
        let mut cursor = Point { x: 0, y: 0 };
        GetCursorPos(&mut cursor);
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(menu, 0x0100, cursor.x, cursor.y, 0, hwnd, std::ptr::null());
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        if id <= 0 { None } else { acts.into_iter().nth(id as usize - 1) }
    }

    unsafe fn push(menu: *mut core::ffi::c_void, acts: &mut Vec<Act>, flags: u32, act: Act, text: String) {
        acts.push(act);
        AppendMenuW(menu, flags, acts.len(), wide(&text).as_ptr());
    }

    unsafe fn push_mode(menu: *mut core::ffi::c_void, acts: &mut Vec<Act>, snap: &TraySnap, mode: &'static str, zh: &str, en: &str) {
        let flags = MF_STRING | if snap.mode == mode { MF_CHECKED } else { 0 };
        push(menu, acts, flags, Act::Mode(mode), say(snap, zh, en));
    }

    unsafe fn separate(menu: *mut core::ffi::c_void) {
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
    }

    fn say(snap: &TraySnap, zh: &str, en: &str) -> String {
        if snap.english { en.into() } else { zh.into() }
    }

    unsafe fn sync_icon(hwnd: *mut core::ffi::c_void, snap: &TraySnap, icon: *mut core::ffi::c_void, added: bool) -> bool {
        if !snap.show_icon || icon.is_null() {
            if added {
                let data = notify(hwnd, std::ptr::null_mut(), "");
                Shell_NotifyIconW(NIM_DELETE, &data);
            }
            return false;
        }
        let data = notify(hwnd, icon, &tip(snap));
        let message = if added { NIM_MODIFY } else { NIM_ADD };
        if Shell_NotifyIconW(message, &data) == 0 && !added {
            Shell_NotifyIconW(NIM_ADD, &data);
        }
        true
    }

    fn tip(snap: &TraySnap) -> String {
        let mode = match snap.mode.as_str() {
            "global" => say(snap, "全局", "Global"),
            "direct" => say(snap, "直连", "Direct"),
            _ => say(snap, "规则", "Rule"),
        };
        let mut parts = vec![mode];
        if snap.system_proxy { parts.push(say(snap, "系统代理", "System Proxy")); }
        if snap.tun { parts.push("TUN".into()); }
        if !snap.profile_name.is_empty() { parts.push(snap.profile_name.clone()); }
        let mut text = format!("Clash Verge\n{}", parts.join(" · "));
        if snap.show_speed {
            text.push_str(&format!("\n↑ {}  ↓ {}", crate::widgets::speed(super::UP.load(std::sync::atomic::Ordering::Relaxed)), crate::widgets::speed(super::DOWN.load(std::sync::atomic::Ordering::Relaxed))));
        }
        text
    }

    unsafe fn notify(hwnd: *mut core::ffi::c_void, icon: *mut core::ffi::c_void, tip_text: &str) -> NotifyIcon {
        let mut data = NotifyIcon {
            size: std::mem::size_of::<NotifyIcon>() as u32,
            hwnd,
            id: 1,
            flags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            callback: WM_TRAY,
            icon,
            tip: [0; 128],
            state: 0,
            state_mask: 0,
            info: [0; 256],
            version: 4,
            info_title: [0; 64],
            info_flags: 0,
            guid: [0; 16],
            balloon: std::ptr::null_mut(),
        };
        for (slot, unit) in data.tip.iter_mut().zip(tip_text.encode_utf16().take(127)) {
            *slot = unit;
        }
        data
    }

    fn load_icon(snap: &TraySnap) -> *mut core::ffi::c_void {
        let kind = if snap.tun { "tun" } else if snap.system_proxy { "sysproxy" } else { "common" };
        let custom = match kind {
            "tun" => snap.custom_tun,
            "sysproxy" => snap.custom_proxy,
            _ => snap.custom_common,
        };
        if custom && let Some(path) = find_custom(kind) && let Some(icon) = icon_from_path(&path) {
            return icon;
        }
        let bytes: &[u8] = match kind {
            "tun" => include_bytes!("../../src-tauri/icons/tray-icon-tun.ico"),
            "sysproxy" => include_bytes!("../../src-tauri/icons/tray-icon-sys.ico"),
            _ => include_bytes!("../../src-tauri/icons/tray-icon.ico"),
        };
        let path = std::env::temp_dir().join(format!("clash-verge-tray-{kind}.ico"));
        if std::fs::read(&path).ok().as_deref() != Some(bytes) {
            let _ = std::fs::write(&path, bytes);
        }
        icon_from_path(&path).unwrap_or(std::ptr::null_mut())
    }

    fn find_custom(kind: &str) -> Option<PathBuf> {
        let dir = crate::store::app_home().join("icons");
        let mut matches = std::fs::read_dir(dir).ok()?.flatten().filter_map(|entry| {
            let path = entry.path();
            let prefix = path.file_stem()?.to_str()?;
            let ext = path.extension()?.to_str()?.to_ascii_lowercase();
            if (prefix == kind || prefix.starts_with(&format!("{kind}-"))) && (ext == "ico" || ext == "png") { Some(path) } else { None }
        }).collect::<Vec<_>>();
        matches.sort();
        matches.pop()
    }

    fn icon_from_path(path: &Path) -> Option<*mut core::ffi::c_void> {
        let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext == "png" { return icon_from_png(path); }
        let wide_path = wide(&path.display().to_string());
        let icon = unsafe { LoadImageW(std::ptr::null_mut(), wide_path.as_ptr(), IMAGE_ICON, 32, 32, LR_LOADFROMFILE) };
        if icon.is_null() { None } else { Some(icon) }
    }

    fn icon_from_png(path: &Path) -> Option<*mut core::ffi::c_void> {
        let file = std::fs::File::open(path).ok()?;
        let mut decoder = png::Decoder::new(file);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).ok()?;
        let bytes = &buf[..info.buffer_size()];
        let channels = match info.color_type {
            png::ColorType::Grayscale => 1,
            png::ColorType::GrayscaleAlpha => 2,
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            _ => return None,
        };
        let width = info.width.min(64) as i32;
        let height = info.height.min(64) as i32;
        if width <= 0 || height <= 0 { return None; }
        let mut bgra = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let sx = x as u32 * info.width / width as u32;
                let sy = y as u32 * info.height / height as u32;
                let index = ((sy * info.width + sx) * channels as u32) as usize;
                let sample = |offset: usize, fallback: u8| bytes.get(index + offset).copied().unwrap_or(fallback);
                let (r, g, b, a) = match channels {
                    1 => { let v = sample(0, 0); (v, v, v, 255) }
                    2 => { let v = sample(0, 0); (v, v, v, sample(1, 255)) }
                    3 => (sample(0, 0), sample(1, 0), sample(2, 0), 255),
                    _ => (sample(0, 0), sample(1, 0), sample(2, 0), sample(3, 255)),
                };
                bgra.extend_from_slice(&[b, g, r, a]);
            }
        }
        unsafe { hicon_bgra(width, height, &bgra) }
    }

    unsafe fn hicon_bgra(width: i32, height: i32, bgra: &[u8]) -> Option<*mut core::ffi::c_void> {
        let info = BitmapInfo { header: BitmapInfoHeader {
            size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            width,
            height: -height,
            planes: 1,
            bit_count: 32,
            compression: 0,
            size_image: 0,
            xppm: 0,
            yppm: 0,
            clr_used: 0,
            clr_important: 0,
        } };
        let mut bits = std::ptr::null_mut();
        let color = CreateDIBSection(std::ptr::null_mut(), &info, 0, &mut bits, std::ptr::null_mut(), 0);
        if color.is_null() || bits.is_null() { return None; }
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits, bgra.len().min((width * height * 4) as usize));
        let mask = CreateBitmap(width, height, 1, 1, std::ptr::null());
        let icon = CreateIconIndirect(&IconInfo { icon: 1, x_hot: 0, y_hot: 0, mask, color });
        DeleteObject(color);
        if !mask.is_null() { DeleteObject(mask); }
        if icon.is_null() { None } else { Some(icon) }
    }

    pub fn show_main_window(cmd: i32) -> bool {
        let hwnd = main_hwnd();
        if hwnd.is_null() { return false; }
        unsafe { ShowWindow(hwnd, cmd); }
        true
    }

    pub fn main_visible() -> bool {
        let hwnd = main_hwnd();
        !hwnd.is_null() && unsafe { IsWindowVisible(hwnd) != 0 }
    }

    pub fn foreground_main() {
        let hwnd = main_hwnd();
        if !hwnd.is_null() { unsafe { SetForegroundWindow(hwnd); } }
    }

    fn main_hwnd() -> *mut core::ffi::c_void {
        let title = wide("Clash Verge");
        let found = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
        if !found.is_null() { return found; }
        unsafe {
            FOUND = std::ptr::null_mut();
            EnumWindows(enum_proc, 0);
            FOUND
        }
    }

    static mut FOUND: *mut core::ffi::c_void = std::ptr::null_mut();

    unsafe extern "system" fn enum_proc(hwnd: *mut core::ffi::c_void, _: isize) -> i32 {
        let mut buf = [0u16; 80];
        let count = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if count > 0 {
            let text = String::from_utf16_lossy(&buf[..count as usize]);
            if text == "Clash Verge" || text.starts_with("Clash Verge") {
                FOUND = hwnd;
                return 0;
            }
        }
        1
    }

    fn newest_log(core: bool) -> Option<PathBuf> {
        let mut dir = crate::store::app_home().join("logs");
        if core {
            let service = dir.join("service");
            if service.is_dir() { dir = service; }
        }
        let mut files = std::fs::read_dir(dir).ok()?.flatten().filter_map(|entry| {
            let path = entry.path();
            let ext = path.extension()?.to_str()?.to_ascii_lowercase();
            if ext == "log" { Some(path) } else { None }
        }).collect::<Vec<_>>();
        files.sort();
        files.pop()
    }

    fn open_file(path: &Path) {
        let file = wide(&path.display().to_string());
        let op = wide("open");
        unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1); }
    }

    fn copy_text(text: &str) {
        let units = wide(text);
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 { return; }
            EmptyClipboard();
            let mem = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
            if !mem.is_null() {
                let locked = GlobalLock(mem) as *mut u16;
                if !locked.is_null() {
                    std::ptr::copy_nonoverlapping(units.as_ptr(), locked, units.len());
                    GlobalUnlock(mem);
                    if SetClipboardData(CF_UNICODETEXT, mem).is_null() {}
                }
            }
            CloseClipboard();
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }
}
