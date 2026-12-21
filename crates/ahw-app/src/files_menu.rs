//! The menu of a line of the Files tree (G6c): a list of items, so that adding one is adding
//! an element here and not a change to the view.

use std::io;
use std::path::Path;

pub const SHOW: &str = "show_in_folder";
pub const COPY: &str = "copy_path";
pub const OPEN_WITH: &str = "open_with";

/// The lines an item is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    File,
    Dir,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Folder,
    Copy,
    OpenWith,
    Check,
    Done,
    Cap,
    Csv,
    Tool,
}

impl Icon {
    pub fn from_name(name: Option<&str>) -> Self {
        match name.map(str::trim) {
            Some("folder") => Self::Folder,
            Some("copy") => Self::Copy,
            Some("open_with") => Self::OpenWith,
            Some("check") => Self::Check,
            Some("done") => Self::Done,
            Some("cap") => Self::Cap,
            Some("csv") => Self::Csv,
            _ => Self::Tool,
        }
    }
}

/// One line in the Files context menu: either a built-in item or a plugin `[[file_menu]]` item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Builtin(MenuItem),
    Plugin(ahw_core::plugin::PluginFileMenu),
}

/// All built-in and enabled-plugin items for a file or folder, in display order.
pub fn entries_for(plugins: &[ahw_core::plugin::PluginFileMenu], is_dir: bool) -> Vec<Entry> {
    use ahw_core::plugin::FileMenuTarget;
    let mut out: Vec<Entry> = for_entry(&items(), is_dir)
        .into_iter()
        .map(Entry::Builtin)
        .collect();
    let skip = if is_dir {
        FileMenuTarget::File
    } else {
        FileMenuTarget::Dir
    };
    for fm in plugins {
        if fm.on != skip {
            out.push(Entry::Plugin(fm.clone()));
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub id: &'static str,
    /// The key of its text in `strings.rs`.
    pub label: &'static str,
    pub icon: Icon,
    pub on: Target,
}

/// What the menu does outside the app; tests pass a fake.
pub trait FileShell {
    /// Shows `path` selected in the system file manager.
    fn reveal(&self, path: &Path) -> io::Result<()>;
    fn copy(&self, text: &str);
}

/// Every item, in the order of the menu: the app's own first.
pub fn items() -> Vec<MenuItem> {
    vec![
        MenuItem {
            id: SHOW,
            label: "files.menu_show",
            icon: Icon::Folder,
            on: Target::Both,
        },
        MenuItem {
            id: COPY,
            label: "files.menu_copy",
            icon: Icon::Copy,
            on: Target::Both,
        },
        MenuItem {
            id: OPEN_WITH,
            label: "files.menu_open_with",
            icon: Icon::OpenWith,
            on: Target::File,
        },
    ]
}

/// The items of `all` for a file, or for a folder.
pub fn for_entry(all: &[MenuItem], is_dir: bool) -> Vec<MenuItem> {
    let other = if is_dir { Target::File } else { Target::Dir };
    all.iter().filter(|i| i.on != other).cloned().collect()
}

/// The item a key goes to from item `at` of `count`: Up and Down step and stop at the ends,
/// Home and End jump. `None` is a key the menu does not use.
pub fn menu_step(count: usize, at: usize, key: &str) -> Option<usize> {
    let last = count.saturating_sub(1);
    Some(match key {
        "ArrowDown" => (at + 1).min(last),
        "ArrowUp" => at.saturating_sub(1),
        "Home" => 0,
        "End" => last,
        _ => return None,
    })
}

/// The system: File Explorer and the clipboard of the web view.
pub struct SystemShell;

impl FileShell for SystemShell {
    fn reveal(&self, path: &Path) -> io::Result<()> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // Explorer reads its own command line: the path goes in quotes after the comma, so a
            // space or a comma in it stays part of the path.
            std::process::Command::new("explorer")
                .raw_arg(format!("/select,\"{}\"", path.display()))
                .spawn()
                .map(|_| ())
        }
        #[cfg(not(windows))]
        {
            crate::tabs::open_folder(path.parent().unwrap_or(path));
            Ok(())
        }
    }

    fn copy(&self, text: &str) {
        // The web view refuses clipboard-write, so the system's own clip.exe takes the text.
        // shortcut: clip.exe guesses UTF-16 from the bytes and a failure is only printed; use the clipboard API of Windows if a path ever comes out wrong.
        #[cfg(windows)]
        {
            use std::io::Write;
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let done = std::process::Command::new("clip")
                .stdin(std::process::Stdio::piped())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .and_then(|mut child| {
                    child.stdin.take().expect("piped").write_all(&bytes)?;
                    child.wait()
                });
            if let Err(e) = done {
                eprintln!("clip: {e}");
            }
        }
        #[cfg(not(windows))]
        {
            let text = serde_json::Value::String(text.to_owned()).to_string();
            let _ =
                dioxus::prelude::document::eval(&format!("navigator.clipboard.writeText({text})"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(items: &[MenuItem]) -> Vec<&'static str> {
        items.iter().map(|i| i.id).collect()
    }

    #[test]
    fn g6c_c1_a_file_gets_show_copy_and_open_with_and_a_folder_gets_show_and_copy() {
        let all = items();
        assert_eq!(ids(&for_entry(&all, false)), [SHOW, COPY, OPEN_WITH]);
        assert_eq!(ids(&for_entry(&all, true)), [SHOW, COPY]);
        for item in &all {
            assert!(
                !crate::strings::t(item.label).is_empty()
                    && crate::strings::t(item.label) != item.label,
                "{} has a text",
                item.id
            );
        }
    }

    #[test]
    fn g6c_c2_an_item_added_to_the_list_shows_only_where_it_applies() {
        let mut all = items();
        all.push(MenuItem {
            id: "plugin.x",
            label: "files.menu_show",
            icon: Icon::Folder,
            on: Target::Dir,
        });
        all.push(MenuItem {
            id: "plugin.y",
            label: "files.menu_show",
            icon: Icon::Folder,
            on: Target::File,
        });
        assert_eq!(ids(&for_entry(&all, true)), [SHOW, COPY, "plugin.x"]);
        assert_eq!(
            ids(&for_entry(&all, false)),
            [SHOW, COPY, OPEN_WITH, "plugin.y"]
        );
    }

    #[test]
    fn g6c_c11_arrows_step_through_the_menu_and_stop_at_its_ends() {
        assert_eq!(menu_step(2, 0, "ArrowDown"), Some(1));
        assert_eq!(menu_step(2, 1, "ArrowDown"), Some(1));
        assert_eq!(menu_step(2, 1, "ArrowUp"), Some(0));
        assert_eq!(menu_step(2, 0, "ArrowUp"), Some(0));
        assert_eq!(menu_step(3, 0, "End"), Some(2));
        assert_eq!(menu_step(3, 2, "Home"), Some(0));
        assert_eq!(menu_step(3, 1, "a"), None);
    }

    #[test]
    fn fl_g10_19_the_list_has_three_items_in_order_and_a_folder_keeps_two() {
        let all = items();
        assert_eq!(ids(&all), [SHOW, COPY, OPEN_WITH]);
        assert_eq!(ids(&for_entry(&all, false)), [SHOW, COPY, OPEN_WITH]);
        assert_eq!(ids(&for_entry(&all, true)), [SHOW, COPY]);
        assert_eq!(OPEN_WITH, "open_with");
    }
}
