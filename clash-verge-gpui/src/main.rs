#![windows_subsystem = "windows"]

mod app;
mod elevate;
mod enhance;
mod hotkey;
mod motion;
mod webdav;
mod bridge;
mod model;
mod pages;
mod store;
mod tray;
mod style;
mod widgets;

use crate::style::*;
use std::fs;
use std::panic;

use gpui_kit::{Bounds, WindowBounds, px, size};
use gpui_kit::component::TitleBar;

fn main() {
    // Runs before anything opens files in the root, so an Administrators-owned root left by an
    // elevated process can still be rebuilt; the service refuses roots it cannot attribute.
    #[cfg(windows)]
    let _ = elevate::repair_app_data_root_owner(&store::app_home(), true);
    install_panic_log();
    acquire_single_instance();
    let initial = store::Store::new().load().verge;
    let silent = initial.silent_start && initial.enable_tray_icon;
    gpui_kit::application().with_assets(BrandAssets).run(move |cx| {
        gpui_kit::init(cx);
        cx.on_app_quit(|_| async {
            crate::bridge::emergency_clear_os_proxy();
            crate::tray::shutdown();
        })
        .detach();
        let mut options = TitleBar::window_options();
        options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1220.), px(780.)), cx)));
        options.window_min_size = Some(size(px(960.), px(640.)));
        if silent {
            options.show = false;
            options.focus = false;
        }
        gpui_kit::open_window(options, cx, |window, cx| {
            window.set_window_title("Clash Verge");
            cx.new(|cx| app::VergeApp::new(window, cx))
        })
        .expect("open window");
        if silent {
            tray::enter_lightweight();
        }
    });
}

#[cfg(windows)]
static INSTANCE_MUTEX: std::sync::atomic::AtomicPtr<core::ffi::c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

#[cfg(windows)]
fn acquire_single_instance() {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class: *const u16, window: *const u16) -> *mut core::ffi::c_void;
        fn GetWindowThreadProcessId(hwnd: *mut core::ffi::c_void, pid: *mut u32) -> u32;
        fn AllowSetForegroundWindow(pid: u32) -> i32;
        fn RegisterWindowMessageW(name: *const u16) -> u32;
        fn PostMessageW(hwnd: *mut core::ffi::c_void, msg: u32, wparam: usize, lparam: isize) -> i32;
    }
    const WM_APP_SHOW_MAIN: u32 = 0x8000 + 42;

    let name: Vec<u16> = "Local\\ClashVergeGpuiSingleInstance"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // Create without initial thread ownership so CloseHandle from the backend thread on restart
    // cleanly releases the named kernel object without cross-thread ReleaseMutex failures.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return;
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe {
            let class: Vec<u16> = "ClashVergeGpuiTray"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let hwnd = FindWindowW(class.as_ptr(), std::ptr::null());
            if !hwnd.is_null() {
                let mut pid = 0_u32;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid != 0 {
                    let _ = AllowSetForegroundWindow(pid);
                }
                let wake_name: Vec<u16> = "ClashVergeGpuiWake"
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
                let wake_msg = RegisterWindowMessageW(wake_name.as_ptr());
                if wake_msg != 0 {
                    let _ = PostMessageW(hwnd, wake_msg, 0, 0);
                }
                let _ = PostMessageW(hwnd, WM_APP_SHOW_MAIN, 0, 0);
            }
            let _ = CloseHandle(handle);
        }
        std::process::exit(0);
    }
    INSTANCE_MUTEX.store(handle, Ordering::SeqCst);
}

#[cfg(not(windows))]
fn acquire_single_instance() {}

pub fn release_single_instance() {
    #[cfg(windows)]
    {
        use std::sync::atomic::Ordering;
        use windows_sys::Win32::Foundation::CloseHandle;

        let handle = INSTANCE_MUTEX.swap(std::ptr::null_mut(), Ordering::SeqCst);
        if !handle.is_null() {
            unsafe {
                let _ = CloseHandle(handle);
            }
        }
    }
}

fn install_panic_log() {
    const MAX_PANIC_LOG_BYTES: u64 = 1024 * 1024;
    let path = store::app_home().join("logs").join("panic.log");
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        crate::bridge::emergency_clear_os_proxy();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0) > MAX_PANIC_LOG_BYTES {
            let rotated = path.with_extension("log.1");
            let _ = fs::remove_file(&rotated);
            if fs::rename(&path, &rotated).is_err() {
                let _ = fs::write(&path, b"");
            }
        }
        let timestamp = chrono::Utc::now().to_rfc3339();
        let version = env!("CARGO_PKG_VERSION");
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("unnamed");
        let backtrace = std::backtrace::Backtrace::force_capture();
        let text = format!(
            "[{timestamp}] v{version} thread={thread_name}\n{info}\n{backtrace}\n\n"
        );
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&path) {
            use std::io::Write;
            let _ = file.write_all(text.as_bytes());
        }
        previous(info);
    }));
}

struct BrandAssets;

impl gpui_kit::AssetSource for BrandAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        match path {
            "brand/cat-dark.svg" => Ok(Some(std::borrow::Cow::Borrowed(include_bytes!("../../src/assets/image/icon_dark.svg")))),
            "brand/cat-light.svg" => Ok(Some(std::borrow::Cow::Borrowed(include_bytes!("../../src/assets/image/icon_light.svg")))),
            other if let Some(name) = other.strip_prefix("icon-cache/") => load_cached_icon(name),
            other => <gpui_kit::assets::AllAssets as gpui_kit::AssetSource>::load(&gpui_kit::assets::AllAssets, other),
        }
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<gpui_kit::SharedString>> {
        <gpui_kit::assets::AllAssets as gpui_kit::AssetSource>::list(&gpui_kit::assets::AllAssets, path)
    }
}

fn load_cached_icon(name: &str) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
    if name.is_empty() || name.contains("..") || name.contains('/') || name.contains('\\') {
        return Ok(None);
    }
    let path = store::app_home().join("icons").join("cache").join(name);
    match fs::read(path) {
        Ok(bytes) => Ok(Some(std::borrow::Cow::Owned(bytes))),
        Err(_) => Ok(None),
    }
}
