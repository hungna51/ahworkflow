//! G8 B1, TB-01 to TB-03: a tab command gets the plugin's settings, and secrets never show (spec items 1, 2, 43).

use std::fs;
use std::path::Path;
use std::time::Duration;

use ahw_core::context::Context;
use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{Screen, TabBody, TabError, run_screen};
use ahw_core::plugins::PluginManager;
use ahw_core::secrets::{self, MemStore, SecretStore};
use serde_json::{Value, json};
use std::sync::Arc;

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");
const T: Duration = Duration::from_secs(20);

fn cmd(mode: &[&str]) -> Vec<String> {
    std::iter::once(PLUGIN)
        .chain(mode.iter().copied())
        .map(str::to_owned)
        .collect()
}

/// Runs a command that prints `view` as it is.
fn show(dir: &Path, view: &Value, env: &ProcessEnv) -> Result<Screen, TabError> {
    // A button's program must be a file of the plugin folder.
    fs::write(dir.join("x.cmd"), "").unwrap();
    run_screen(dir, &cmd(&["tab", &view.to_string()]), &json!({}), env, T)
}

const SECRET: &str = "bi-mat-0123456789";

fn env(vars: &[(&str, &str)], secrets: &[&str]) -> ProcessEnv {
    ProcessEnv {
        vars: vars
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        secrets: secrets.iter().map(|s| (*s).to_owned()).collect(),
    }
}

/// What `tab-echo` saw: `{ stdin, settings, argv }`.
fn echoed(screen: &Screen) -> Value {
    let TabBody::Text(text) = &screen.view.body else {
        panic!("{:?}", screen.view.body)
    };
    serde_json::from_str(text).unwrap()
}

#[test]
fn tb_01_the_command_sees_the_settings_it_is_given() {
    let d = tempfile::tempdir().unwrap();
    let vars = [("AHW_SETTING_TEN", "abc"), ("AHW_SETTING_KHOA", SECRET)];
    // No secret is named here, so the echo shows what really arrived.
    let s = run_screen(
        d.path(),
        &cmd(&["tab-echo"]),
        &json!({}),
        &env(&vars, &[]),
        T,
    )
    .unwrap();
    assert_eq!(
        echoed(&s)["settings"],
        json!({ "AHW_SETTING_TEN": "abc", "AHW_SETTING_KHOA": SECRET })
    );
}

#[test]
fn tb_01_process_env_of_an_installed_plugin() {
    let data = tempfile::tempdir().unwrap();
    let src = data.path().join("nguon");
    let make = |name: &str, toml: &str| {
        fs::create_dir_all(src.join(name)).unwrap();
        fs::write(src.join(name).join("plugin.toml"), toml).unwrap();
        src.join(name)
    };
    let co = make(
        "co",
        "[[setting]]\nkey = \"ten\"\nlabel = \"Tên\"\nkind = \"text\"\ndefault = \"abc\"\n\n[[setting]]\nkey = \"khoa\"\nlabel = \"Khóa\"\nkind = \"secret\"\n\n[[block]]\nkind = \"tb_co\"\ncommand = [\"x\"]\n",
    );
    let khong = make(
        "khong",
        "[[block]]\nkind = \"tb_khong\"\ncommand = [\"x\"]\n",
    );
    let ctx = Context::new();
    let store = Arc::new(MemStore::default());
    store
        .set(
            &ahw_core::plugin_settings::secret_name("co", "khoa"),
            SECRET,
        )
        .unwrap();
    let _store = secrets::provide(&ctx, store);
    let m = PluginManager::new(ctx, data.path());
    m.install_dir(&co).unwrap();
    m.install_dir(&khong).unwrap();

    let e = m.process_env("co").unwrap();
    let mut vars = e.vars.clone();
    vars.sort();
    let want = [("AHW_SETTING_KHOA", SECRET), ("AHW_SETTING_TEN", "abc")];
    assert_eq!(
        vars,
        want.map(|(k, v)| (k.to_owned(), v.to_owned())),
        "a default counts too"
    );
    assert_eq!(e.secrets, [SECRET]);
    let none = m.process_env("khong").unwrap();
    assert!(none.vars.is_empty() && none.secrets.is_empty());
}

#[test]
fn tb_02_a_secret_reads_as_stars_in_the_screen_and_in_the_error() {
    let d = tempfile::tempdir().unwrap();
    let e = env(&[("AHW_SETTING_KHOA", SECRET)], &[SECRET]);
    let view = json!({ "view": "table", "columns": ["a"], "rows": [[format!("khóa là {SECRET}")]],
        "actions": [{ "label": format!("Gửi {SECRET}"), "command": ["x.cmd"] }] });
    let s = show(d.path(), &view, &e).unwrap();
    let TabBody::Table { rows, .. } = &s.view.body else {
        panic!()
    };
    assert_eq!(rows[0][0], "khóa là ***");
    assert_eq!(s.view.actions[0].label, "Gửi ***");

    // `settings fail` prints every setting on stderr and exits with an error.
    let err = run_screen(d.path(), &cmd(&["settings", "fail"]), &json!({}), &e, T).unwrap_err();
    let text = err.to_string();
    assert!(matches!(err, TabError::Exit { .. }), "{text}");
    assert!(
        text.contains("AHW_SETTING_KHOA=***") && !text.contains(SECRET),
        "{text}"
    );
}

#[test]
fn tb_03_a_secret_that_breaks_the_json_refuses_the_screen_and_an_empty_one_hides_nothing() {
    let d = tempfile::tempdir().unwrap();
    let view = json!({ "view": "text", "text": "xin chào" });
    let hong = show(d.path(), &view, &env(&[], &["\""])).unwrap_err();
    assert!(matches!(hong, TabError::NotJson(_)), "{hong}");
    let rong = show(d.path(), &view, &env(&[], &[""])).unwrap();
    assert_eq!(rong.view.body, TabBody::Text("xin chào".into()));
}
