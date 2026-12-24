//! Main window size, place and restore.

use ahw_core::settings::WindowState;
use dioxus::desktop::tao::dpi::{PhysicalPosition, PhysicalSize};
use dioxus::desktop::tao::monitor::MonitorHandle;
use dioxus::desktop::tao::window::{Icon, Window};
use dioxus::desktop::{LogicalSize, WindowBuilder};

use crate::strings::t;

/// Smallest inner size of the main window, in logical pixels. The single source of this value.
pub const MIN_WIDTH: f64 = 1000.0;
pub const MIN_HEIGHT: f64 = 640.0;

const APP_ICON_ICO: &[u8] = include_bytes!("../../../assets/logo/app-icon.ico");

/// `assets/logo/app-icon.ico` as RGBA pixels with its width and height.
fn app_icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory_with_format(APP_ICON_ICO, image::ImageFormat::Ico).ok()?;
    let rgba = img.into_rgba8();
    let (w, h) = rgba.dimensions();
    Some((rgba.into_raw(), w, h))
}

/// Decodes `assets/logo/app-icon.ico` into a window/taskbar icon.
pub fn app_icon() -> Option<Icon> {
    let (rgba, w, h) = app_icon_rgba()?;
    Icon::from_rgba(rgba, w, h).ok()
}

/// The same logo as the system tray icon.
pub fn tray_icon() -> Option<dioxus::desktop::trayicon::Icon> {
    let (rgba, w, h) = app_icon_rgba()?;
    dioxus::desktop::trayicon::Icon::from_rgba(rgba, w, h).ok()
}

pub fn main_window() -> WindowBuilder {
    let builder = WindowBuilder::new()
        .with_title(t("app.title"))
        .with_window_icon(app_icon())
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT));
    #[cfg(target_os = "windows")]
    let builder = {
        use dioxus::desktop::tao::platform::windows::WindowBuilderExtWindows;
        builder.with_taskbar_icon(app_icon())
    };
    builder
}

/// `--bg` of the theme in `app.css`: what a window shows where its page has not painted.
pub fn background(theme: ahw_core::settings::Theme) -> (u8, u8, u8, u8) {
    match theme {
        ahw_core::settings::Theme::Dark => (0x15, 0x15, 0x17, 0xff),
        ahw_core::settings::Theme::Light => (0xf4, 0xf6, 0xf9, 0xff),
    }
}

/// True when the two screen rectangles share at least one pixel.
fn overlaps(a: WindowState, b: WindowState) -> bool {
    let (ax, ay, bx, by) = (
        i64::from(a.x),
        i64::from(a.y),
        i64::from(b.x),
        i64::from(b.y),
    );
    ax < bx + i64::from(b.width)
        && bx < ax + i64::from(a.width)
        && ay < by + i64::from(b.height)
        && by < ay + i64::from(a.height)
}

/// The saved window, moved to the primary monitor's corner when no monitor shows any of it.
pub fn on_screen(
    saved: WindowState,
    monitors: &[WindowState],
    primary: WindowState,
) -> WindowState {
    if monitors.iter().any(|&m| overlaps(saved, m)) {
        saved
    } else {
        WindowState {
            x: primary.x,
            y: primary.y,
            ..saved
        }
    }
}

fn area(m: MonitorHandle) -> WindowState {
    let (p, s) = (m.position(), m.size());
    WindowState {
        x: p.x,
        y: p.y,
        width: s.width,
        height: s.height,
    }
}

/// Debug builds only: `AHW_WEBVIEW_DIR` gives the WebView2 profile of a capture run its own folder, so
/// `--remote-debugging-port` is honoured (it is not for the shared default profile).
pub fn with_dev_profile(cfg: dioxus::desktop::Config) -> dioxus::desktop::Config {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("AHW_WEBVIEW_DIR") {
        return cfg.with_data_directory(dir);
    }
    cfg
}

/// The primary monitor of `window`, for fitting a new window to the screen.
pub fn primary_area(window: &Window) -> Option<WindowState> {
    window.primary_monitor().map(area)
}

/// Puts the main window back where it was last closed (G2 V37).
pub fn restore(window: &Window, saved: WindowState) {
    let monitors: Vec<_> = window.available_monitors().map(area).collect();
    let primary = window
        .primary_monitor()
        .map(area)
        .or(monitors.first().copied());
    let at = primary.map_or(saved, |p| on_screen(saved, &monitors, p));
    window.set_inner_size(PhysicalSize::new(at.width, at.height));
    window.set_outer_position(PhysicalPosition::new(at.x, at.y));
}

/// Where the main window is now; `None` while minimized, when there is nothing worth keeping.
pub fn current(window: &Window) -> Option<WindowState> {
    if window.is_minimized() {
        return None;
    }
    let (p, s) = (window.outer_position().ok()?, window.inner_size());
    Some(WindowState {
        x: p.x,
        y: p.y,
        width: s.width,
        height: s.height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v15_04_min_size_is_1000_by_640_and_used_by_the_window() {
        assert_eq!((MIN_WIDTH, MIN_HEIGHT), (1000.0, 640.0));
        let w = main_window();
        assert!(app_icon().is_some(), "app-icon.ico decodes");
        assert!(w.window.window_icon.is_some(), "window uses new app icon");
        assert!(!w.window.decorations, "custom title bar replaces OS frame");
        let c = w.window.inner_size_constraints;
        assert_eq!(c.min_width.unwrap().to_logical::<f64>(1.0).0, MIN_WIDTH);
        assert_eq!(c.min_height.unwrap().to_logical::<f64>(1.0).0, MIN_HEIGHT);
    }

    fn rect(x: i32, y: i32, width: u32, height: u32) -> WindowState {
        WindowState {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn v37_02_a_window_off_every_monitor_moves_to_the_primary_one() {
        let primary = rect(0, 0, 1920, 1080);
        let left = rect(-1280, 0, 1280, 1024);
        let monitors = [primary, left];

        let here = rect(100, 50, 1200, 800);
        assert_eq!(on_screen(here, &monitors, primary), here);
        let on_left = rect(-1200, 100, 1000, 700);
        assert_eq!(on_screen(on_left, &monitors, primary), on_left);
        // Partly visible still counts as on screen.
        let edge = rect(1900, 1000, 1200, 800);
        assert_eq!(on_screen(edge, &monitors, primary), edge);

        // The left monitor was unplugged, or the window was minimized (-32000) when saved.
        for gone in [rect(-1200, 100, 1000, 700), rect(-32000, -32000, 1000, 640)] {
            let moved = on_screen(gone, &[primary], primary);
            assert_eq!(moved, rect(0, 0, gone.width, gone.height));
        }
        let secondary = rect(1920, 0, 2560, 1440);
        assert_eq!(
            on_screen(
                rect(9000, 9000, 1000, 640),
                &[secondary, primary],
                secondary
            ),
            rect(1920, 0, 1000, 640)
        );
    }
}
