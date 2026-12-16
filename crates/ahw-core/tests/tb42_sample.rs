//! G8 B5, TB-42 (docs/specs/G8-tab-plugin-nhap-va-hien-thi/tests.md): the sample plugin
//! `plugins-mau/tab-mau/` loads, and its tab shows each new part of G8: a button with inputs, a
//! table whose rows can be pressed, and a `sections` screen with a `thread`.
//!
//! The sample runs `node tab_mau.mjs`, so this test needs Node.js on `PATH`.

use std::fs;
use std::path::{Path, PathBuf};

use ahw_core::context::Context;
use ahw_core::plugin::load_info;
use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{Screen, TIMEOUT, TabBody, run_screen};
use serde_json::{Value, json};

fn sample() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins-mau/tab-mau")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten() {
        fs::copy(e.path(), to.join(e.file_name())).unwrap();
    }
}

fn run(dir: &Path, command: &[String], stdin: Value) -> Screen {
    run_screen(dir, command, &stdin, &ProcessEnv::default(), TIMEOUT)
        .unwrap_or_else(|e| panic!("{command:?}: {e}"))
}

#[test]
fn tb_42_the_sample_shows_inputs_rows_to_press_and_a_thread() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("tab-mau");
    copy(&sample(), &dir);
    let loaded = load_info(&Context::new(), &dir).unwrap();
    let info = &loaded.info;
    assert_eq!(info.tabs.len(), 1);
    assert!(info.blocks.is_empty() && info.tools.is_empty());

    // The tab: a table whose rows can be pressed, and a button with inputs.
    let home = run(&dir, &info.tabs[0].command, json!({}));
    let TabBody::Table { rows, .. } = &home.view.body else {
        panic!("not a table: {:?}", home.view.body);
    };
    let row_action = home.more.row_action.clone().expect("a row_action");
    assert_eq!(home.more.row_ids.len(), rows.len());
    assert!(rows.len() >= 2 && home.more.row_ids.iter().all(|id| !id.is_empty()));
    let search = (home.more.inputs.iter())
        .position(|i| !i.is_empty())
        .expect("a button with inputs");

    // That button filters the table by what was typed.
    let name = &home.more.inputs[search][0].name;
    let first = &rows[0][0];
    let found = run(
        &dir,
        &home.view.actions[search].command,
        json!({ "inputs": { name: first } }),
    );
    let TabBody::Table { rows: few, .. } = &found.view.body else {
        panic!("not a table: {:?}", found.view.body);
    };
    assert!(few.len() == 1 && &few[0][0] == first, "{few:?}");

    // Pressing a row: a `sections` screen with a `thread`.
    let id = &home.more.row_ids[0];
    let detail = run(&dir, &row_action, json!({ "row": id }));
    let TabBody::Sections(sections) = &detail.view.body else {
        panic!("not sections: {:?}", detail.view.body);
    };
    let talk = (sections.iter())
        .find(|s| matches!(s.body, TabBody::Thread(_)))
        .expect("a thread");
    let TabBody::Thread(messages) = &talk.body else {
        unreachable!()
    };
    assert!(!messages.is_empty());
    // The thread shows an image and a file of the plugin's own folder.
    assert!(messages.iter().any(|m| !m.images.is_empty()));
    let files = messages.iter().flat_map(|m| &m.files);
    assert!(
        files
            .clone()
            .any(|f| f.path.as_deref().is_some_and(Path::is_file))
    );

    // Its button sends what was typed, and the new screen shows it as a message.
    let send = (talk.more.inputs.iter())
        .position(|i| !i.is_empty())
        .expect("a button with inputs in the thread's section");
    let name = &talk.more.inputs[send][0].name;
    let sent = run(
        &dir,
        &talk.actions[send].command,
        json!({ "inputs": { name: "xin chào <b>" } }),
    );
    let TabBody::Sections(sections) = &sent.view.body else {
        panic!("not sections: {:?}", sent.view.body);
    };
    let texts: Vec<&str> = (sections.iter())
        .filter_map(|s| match &s.body {
            TabBody::Thread(m) => Some(m.iter().map(|m| m.text.as_str())),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(texts.contains(&"xin chào <b>"), "{texts:?}");
    // The sample folder itself has no file the runs left behind.
    let names: Vec<String> = (fs::read_dir(sample()).unwrap().flatten())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 3, "{names:?}");
}
