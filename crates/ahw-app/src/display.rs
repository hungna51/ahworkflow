//! How times are shown: one `Display` (time zone and date order) for the whole
//! window, so a change on the Language page reaches every clock at once.

use ahw_core::format::{DateFormat, Display};
use dioxus::prelude::*;

/// Used where no window has provided a [`DisplayCtx`] (tests, previews).
pub const UTC: Display = Display {
    offset_min: 0,
    date: DateFormat::Dmy,
};

#[derive(Clone, Copy)]
pub struct DisplayCtx(pub Signal<Display>);

/// The current `Display`; reading it in a component re-renders that component when it changes.
pub fn use_display() -> Display {
    try_use_context::<DisplayCtx>().map_or(UTC, |c| (c.0)())
}

/// Renders `children` with the display time zone set to `offset_min`.
#[cfg(test)]
#[component]
pub fn At(offset_min: i32, children: Element) -> Element {
    use_context_provider(|| {
        DisplayCtx(Signal::new(Display {
            offset_min,
            date: DateFormat::Dmy,
        }))
    });
    rsx! { {children} }
}
