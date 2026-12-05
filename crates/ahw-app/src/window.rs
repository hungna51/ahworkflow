//! Main window settings and the separate Settings window.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use ahw_core::settings::SettingsStore;
use dioxus::desktop::{Config, DesktopContext, LogicalSize, WeakDesktopContext, WindowBuilder};
use dioxus::prelude::*;

use crate::strings::t;

/// Smallest inner size of the main window, in logical pixels. The single source of this value.
pub const MIN_WIDTH: f64 = 1000.0;
pub const MIN_HEIGHT: f64 = 640.0;

pub fn main_window() -> WindowBuilder {
    WindowBuilder::new()
        .with_title(t("app.title"))
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT))
}

fn settings_window() -> WindowBuilder {
    WindowBuilder::new()
        .with_title(t("settings.title"))
        .with_inner_size(LogicalSize::new(760.0, 520.0))
}

/// `Ctrl + ,` opens Settings. `key` is the DOM `KeyboardEvent.key`.
pub fn opens_settings(key: &str, ctrl: bool) -> bool {
    ctrl && key == ","
}

/// Creates, finds and closes windows. A trait so tests can use a fake.
pub trait WindowHost {
    type Handle;
    fn create(&mut self) -> Self::Handle;
    fn is_open(&self, window: &Self::Handle) -> bool;
    fn focus(&mut self, window: &Self::Handle);
    fn close(&mut self, window: &Self::Handle);
}

/// The windows the main window owns: at most one Settings window.
pub struct Windows<H: WindowHost> {
    pub host: H,
    settings: Option<H::Handle>,
}

impl<H: WindowHost> Windows<H> {
    pub fn new(host: H) -> Self {
        Self {
            host,
            settings: None,
        }
    }

    /// Brings the open Settings window to the front, or creates one.
    pub fn open_settings(&mut self) {
        match &self.settings {
            Some(w) if self.host.is_open(w) => self.host.focus(w),
            _ => self.settings = Some(self.host.create()),
        }
    }

    /// The main window is closing: Settings goes with it.
    pub fn close_all(&mut self) {
        if let Some(w) = self.settings.take()
            && self.host.is_open(&w)
        {
            self.host.close(&w);
        }
    }
}

/// A desktop window; empty until the new window has been created.
pub type Slot = Rc<RefCell<Option<WeakDesktopContext>>>;

/// Real windows through Dioxus desktop.
pub struct Desktop {
    pub main: DesktopContext,
    pub settings: Arc<SettingsStore>,
}

impl WindowHost for Desktop {
    type Handle = Slot;

    fn create(&mut self) -> Slot {
        let dom =
            VirtualDom::new(crate::settings::settings_app).with_root_context(self.settings.clone());
        let pending = self
            .main
            .new_window(dom, Config::new().with_window(settings_window()));
        let slot = Slot::default();
        let fill = slot.clone();
        spawn(async move {
            let ctx = pending.await;
            *fill.borrow_mut() = Some(Rc::downgrade(&ctx));
        });
        slot
    }

    fn is_open(&self, window: &Slot) -> bool {
        // Still being created counts as open, so a second Ctrl + , does not make a twin.
        window
            .borrow()
            .as_ref()
            .is_none_or(|w| w.strong_count() > 0)
    }

    fn focus(&mut self, window: &Slot) {
        if let Some(ctx) = window.borrow().as_ref().and_then(|w| w.upgrade()) {
            ctx.set_minimized(false);
            ctx.set_focus();
        }
    }

    fn close(&mut self, window: &Slot) {
        if let Some(ctx) = window.borrow().as_ref().and_then(|w| w.upgrade()) {
            ctx.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v15_04_min_size_is_1000_by_640_and_used_by_the_window() {
        assert_eq!((MIN_WIDTH, MIN_HEIGHT), (1000.0, 640.0));
        let c = main_window().window.inner_size_constraints;
        assert_eq!(c.min_width.unwrap().to_logical::<f64>(1.0).0, MIN_WIDTH);
        assert_eq!(c.min_height.unwrap().to_logical::<f64>(1.0).0, MIN_HEIGHT);
    }

    /// Records every call; a window is an index into `open`.
    #[derive(Default)]
    struct Fake {
        open: Vec<bool>,
        focused: Vec<usize>,
        closed: Vec<usize>,
    }

    impl WindowHost for Fake {
        type Handle = usize;
        fn create(&mut self) -> usize {
            self.open.push(true);
            self.open.len() - 1
        }
        fn is_open(&self, w: &usize) -> bool {
            self.open[*w]
        }
        fn focus(&mut self, w: &usize) {
            self.focused.push(*w);
        }
        fn close(&mut self, w: &usize) {
            self.open[*w] = false;
            self.closed.push(*w);
        }
    }

    #[test]
    fn v34_01_open_creates_once_then_brings_the_same_window_forward() {
        let mut w = Windows::new(Fake::default());
        w.open_settings();
        assert_eq!(w.host.open, [true]);
        assert!(w.host.focused.is_empty());
        w.open_settings();
        assert_eq!(w.host.open.len(), 1, "no second window");
        assert_eq!(w.host.focused, [0]);
    }

    #[test]
    fn v34_02_closing_the_main_window_closes_settings() {
        let mut w = Windows::new(Fake::default());
        w.open_settings();
        w.close_all();
        assert_eq!(w.host.closed, [0]);
        assert_eq!(w.host.open, [false]);

        // Nothing open: nothing to close.
        let mut none = Windows::new(Fake::default());
        none.close_all();
        assert!(none.host.closed.is_empty());
    }

    #[test]
    fn v34_03_reopening_after_settings_was_closed_creates_a_new_window() {
        let mut w = Windows::new(Fake::default());
        w.open_settings();
        w.host.open[0] = false; // the user closes Settings
        w.open_settings();
        assert_eq!(w.host.open, [false, true]);
        assert!(w.host.focused.is_empty());
        w.close_all();
        assert_eq!(w.host.closed, [1]);
    }

    #[test]
    fn v34_04_ctrl_comma_opens_settings() {
        assert!(opens_settings(",", true));
        assert!(!opens_settings(",", false));
        assert!(!opens_settings(".", true));

        let mut w = Windows::new(Fake::default());
        for (key, ctrl) in [("a", true), (",", false), (",", true)] {
            if opens_settings(key, ctrl) {
                w.open_settings();
            }
        }
        assert_eq!(w.host.open, [true], "only Ctrl + , opened it");
    }
}
