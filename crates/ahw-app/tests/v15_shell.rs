//! V15: generated CSS and cross-window state sharing. Locked tests, see docs/specs/G2-canvas/tests.md.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn app_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn app_css() -> String {
    fs::read_to_string(app_dir().join("assets/app.css")).expect("assets/app.css")
}

/// Every token of every `class: "..."` literal in the `.rs` files under `dir`.
fn used_classes(dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            used_classes(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let src = fs::read_to_string(&path).unwrap();
            for part in src.split("class: \"").skip(1) {
                let value = part.split('"').next().unwrap();
                out.extend(value.split_whitespace().map(str::to_owned));
            }
        }
    }
}

fn css_selector(class: &str) -> String {
    let escaped: String = class
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_string()
            } else {
                format!("\\{c}")
            }
        })
        .collect();
    format!(".{escaped}")
}

#[test]
fn v15_02_regenerating_css_gives_the_committed_file_with_every_used_class() {
    let root = app_dir().join("../..");
    let status = Command::new("node")
        .args(["tools/app-css/build.mjs", "--check"])
        .current_dir(&root)
        .status()
        .expect("node must be on PATH to check assets/app.css");
    assert!(
        status.success(),
        "assets/app.css is stale or the script failed"
    );

    let css = app_css();
    let mut classes = Vec::new();
    used_classes(&app_dir().join("src"), &mut classes);
    assert!(!classes.is_empty(), "no classes found in src");
    for class in classes {
        assert!(
            css.contains(&css_selector(&class)),
            "class {class} missing from app.css"
        );
    }
}

#[test]
fn v15_03_css_has_prototype_colour_variables_for_both_themes() {
    let css = app_css();
    for theme in [".theme-dark", ".theme-light"] {
        let start = css.find(theme).unwrap_or_else(|| panic!("{theme} missing"));
        let block = &css[start..start + css[start..].find('}').unwrap()];
        for var in [
            "--bg:",
            "--surface:",
            "--text:",
            "--accent-c:",
            "--border-c:",
        ] {
            assert!(block.contains(var), "{theme} lacks {var}");
        }
    }
}

#[test]
fn v15_05_watch_delivers_to_two_listeners_on_different_threads() {
    use tokio::sync::watch;

    let (tx, rx) = watch::channel(0u32);
    let listeners: Vec<_> = (0..2)
        .map(|_| {
            let mut rx = rx.clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .build()
                    .unwrap();
                rt.block_on(async {
                    rx.wait_for(|v| *v == 7).await.unwrap();
                    (std::thread::current().id(), *rx.borrow())
                })
            })
        })
        .collect();
    tx.send(7).unwrap();
    let results: Vec<_> = listeners.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(results.iter().all(|(_, v)| *v == 7));
    assert_ne!(
        results[0].0, results[1].0,
        "listeners must run on different threads"
    );
}
