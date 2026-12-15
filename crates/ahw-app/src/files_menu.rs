//! The menu of a line of the Files tree (G6c): a list of items, so that adding one is adding
//! an element here and not a change to the view.

use std::io;
use std::path::Path;

pub const SHOW: &str = "show_in_folder";
pub const COPY: &str = "copy_path";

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
    todo!("G6c M1")
}

/// The items of `all` for a file, or for a folder.
pub fn for_entry(all: &[MenuItem], is_dir: bool) -> Vec<MenuItem> {
    let _ = (all, is_dir);
    todo!("G6c M1")
}

/// The item a key goes to from item `at` of `count`: Up and Down step and stop at the ends,
/// Home and End jump. `None` is a key the menu does not use.
pub fn menu_step(count: usize, at: usize, key: &str) -> Option<usize> {
    let _ = (count, at, key);
    todo!("G6c M1")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(items: &[MenuItem]) -> Vec<&'static str> {
        items.iter().map(|i| i.id).collect()
    }

    #[test]
    fn g6c_c1_a_file_and_a_folder_both_get_show_and_copy_in_that_order() {
        let all = items();
        assert_eq!(ids(&for_entry(&all, false)), [SHOW, COPY]);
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
        assert_eq!(ids(&for_entry(&all, false)), [SHOW, COPY, "plugin.y"]);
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
}
