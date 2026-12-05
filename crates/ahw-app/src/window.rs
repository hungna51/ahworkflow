//! Main window settings.

use dioxus::desktop::{LogicalSize, WindowBuilder};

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
}
