#![windows_subsystem = "windows"]

mod app;
mod elevate;
mod enhance;
mod hotkey;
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

use gpui_kit::{Bounds, Size, WindowBounds, px, size};
use gpui_kit::component::{TitleBar, WindowExt as _};

fn main() {
    install_panic_log();
    gpui_kit::application().with_assets(BrandAssets).run(|cx| {
        gpui_kit::init(cx);
        let mut options = TitleBar::window_options();
        options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1180.), px(760.)), cx)));
        options.window_min_size = Some(size(px(960.), px(640.)));
        gpui_kit::open_window(options, cx, |window, cx| {
            window.set_window_title("Clash Verge");
            cx.new(|cx| app::VergeApp::new(window, cx))
        })
        .expect("open window");
    });
}

fn install_panic_log() {
    let path = store::app_home().join("panic.log");
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let text = format!("{info}\n\n");
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&path) {
            use std::io::Write;
            let _ = file.write_all(text.as_bytes());
        }
        previous(info);
    }));
}

#[allow(dead_code)]
fn _keep_size(size: Size<gpui_kit::Pixels>) -> Size<gpui_kit::Pixels> { size }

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
