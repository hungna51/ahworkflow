//! Review of G19 unattended order sessions: commands that must still ask.

use std::path::PathBuf;

use ahw_core::claude::guard::{Folder, Guard, check_order_python};
use serde_json::json;

struct Order {
    root: tempfile::TempDir,
    python: PathBuf,
}

impl Order {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        for dir in ["don", "data", "skill", "away", "Python 3"] {
            std::fs::create_dir_all(root.path().join(dir)).unwrap();
        }
        let python = root.path().join("Python 3").join("python.exe");
        std::fs::write(&python, "").unwrap();
        Self { root, python }
    }

    fn at(&self, name: &str) -> String {
        (self.root.path().join(name))
            .to_string_lossy()
            .replace('\\', "/")
    }

    fn asks(&self, tool: &str, command: &str) {
        let dirs = [self.root.path().join("don")];
        let folders = [Folder {
            path: self.root.path().join("skill"),
            write: false,
        }];
        let got = check_order_python(
            tool,
            &json!({ "command": command }),
            &dirs[0],
            &dirs,
            &self.root.path().join("data"),
            &folders,
            Some(&self.python),
        );
        assert!(matches!(got, Guard::Ask(_)), "{tool}: {command}: {got:?}");
    }
}

#[cfg(windows)]
#[test]
fn g19_review_a_line_of_a_bash_array_is_not_a_program_that_runs() {
    let order = Order::new();
    let exe = order.at("Python 3/python.exe");
    for assign in ["a=(", "a+=(", "declare -a a=("] {
        order.asks(
            "Bash",
            &format!("{assign}\n\"{exe}\"\n); cp evil.exe \"${{a[0]}}\""),
        );
    }
}

#[cfg(windows)]
#[test]
fn g19_review_after_stop_parsing_the_path_is_an_argument() {
    let order = Order::new();
    let exe = order.at("Python 3/python.exe").replace('/', "\\");
    order.asks("PowerShell", &format!("xcopy --% evil.exe ; & \"{exe}\""));
}

#[cfg(windows)]
#[test]
fn g19_review_where_does_not_list_a_second_folder_outside() {
    let order = Order::new();
    let two = format!("{}/x;{}:*", order.at("don"), order.at("away"));
    for tool in ["Bash", "PowerShell"] {
        order.asks(tool, &format!("where.exe \"{two}\""));
    }
}
