//! G9 B2: CLI `ahw plugin install --replace [--yes]` and assistant `install_plugin` tool
//! (`PL28-21` through `PL28-28` from `docs/specs/G9-cai-de-plugin/tests.md`).

use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use std::sync::Arc;

use ahw_core::assistant::Level;
use ahw_core::assistant::tools::{Host, Tools};
use ahw_core::host;
use ahw_core::plugin_settings::{load_values, save_value, secret_name};
use ahw_core::plugins::PluginManager;
use ahw_core::secrets::SecretStore;
use serde_json::json;

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
#[path = "support/tool_rig.rs"]
mod tool_rig;

fn ahw(data: &Path, trash: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ahw"))
        .env("AHW_DATA_DIR", data)
        .env("AHW_SECRETS", "memory")
        .env("AHW_TRASH_DIR", trash)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn manifest(title: &str, version: &str, body: &str) -> String {
    format!("[plugin]\ntitle = \"{title}\"\nversion = \"{version}\"\n\n{body}\n")
}

#[test]
fn pl28_21_cli_install_without_replace_refuses_duplicate_name() {
    let data = tempfile::tempdir().unwrap();
    let trash = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let v1 = rig::make(
        src.path(),
        "echo",
        &manifest("Echo", "1.0.0", &rig::block("k_echo")),
    );
    let v2 = rig::make(
        &src.path().join("v2"),
        "echo",
        &manifest("Echo", "2.0.0", &rig::block("k_echo")),
    );
    assert!(
        ahw(
            data.path(),
            trash.path(),
            &["plugin", "install", v1.to_str().unwrap()]
        )
        .status
        .success()
    );
    let out = ahw(
        data.path(),
        trash.path(),
        &["plugin", "install", v2.to_str().unwrap()],
    );
    assert!(!out.status.success());
    let err = text(&out.stderr);
    assert!(
        err.contains("already installed") && err.contains("`echo`"),
        "{err}"
    );
    let listed = text(&ahw(data.path(), trash.path(), &["plugin", "list"]).stdout);
    assert!(listed.contains("1.0.0"), "{listed}");
}

#[test]
fn pl28_22_cli_replace_when_absent_and_flag_order_and_yes_without_replace() {
    let data = tempfile::tempdir().unwrap();
    let trash = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let p1 = rig::make(
        src.path(),
        "one",
        &manifest("One", "1.0.0", &rig::block("k1")),
    );
    let p2 = rig::make(
        src.path(),
        "two",
        &manifest("Two", "1.0.0", &rig::block("k2")),
    );

    let out = ahw(
        data.path(),
        trash.path(),
        &["plugin", "install", p1.to_str().unwrap(), "--replace"],
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
    let said = text(&out.stdout);
    assert!(said.starts_with("installed one\n"), "{said}");
    assert!(said.contains("runs\tblock\tk1"), "{said}");

    // Flag before path works too.
    let out = ahw(
        data.path(),
        trash.path(),
        &["plugin", "install", "--replace", p2.to_str().unwrap()],
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(text(&out.stdout).starts_with("installed two\n"));

    // `--yes` without `--replace` is refused with usage exit code 2.
    let p3 = rig::make(
        src.path(),
        "three",
        &manifest("Three", "1.0.0", &rig::block("k3")),
    );
    let out = ahw(
        data.path(),
        trash.path(),
        &["plugin", "install", p3.to_str().unwrap(), "--yes"],
    );
    assert_eq!(out.status.code(), Some(2), "{}", text(&out.stderr));
    assert!(!data.path().join("plugins/three").exists());
}

#[test]
fn pl28_23_cli_replace_prints_summary_and_logs_replace_plugin() {
    let data = tempfile::tempdir().unwrap();
    let trash = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let s1 = "[[setting]]\nkey = \"n\"\nlabel = \"N\"\nkind = \"number\"\nmin = 1\nmax = 100\n";
    let v1 = rig::make(
        src.path(),
        "echo",
        &manifest("Echo", "1.0.0", &format!("{}\n{s1}", rig::block("k_echo"))),
    );
    assert!(
        ahw(
            data.path(),
            trash.path(),
            &["plugin", "install", v1.to_str().unwrap()]
        )
        .status
        .success()
    );
    fs::write(
        data.path().join("plugins/echo/settings.json"),
        r#"{"n":80}"#,
    )
    .unwrap();

    let s2 = "[[setting]]\nkey = \"n\"\nlabel = \"N\"\nkind = \"number\"\nmin = 1\nmax = 50\ndefault = 10\n";
    let v2 = rig::make(
        &src.path().join("v2"),
        "echo",
        &manifest(
            "Echo",
            "2.0.0",
            &format!("{}\n{}\n{s2}", rig::block("k_echo"), rig::tool("t_echo")),
        ),
    );
    let out = ahw(
        data.path(),
        trash.path(),
        &["plugin", "install", v2.to_str().unwrap(), "--replace"],
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
    let said = text(&out.stdout);
    assert!(said.contains("replaced echo"), "{said}");
    assert!(said.contains("1.0.0") && said.contains("2.0.0"), "{said}");
    assert!(said.contains("runs\tblock\tk_echo"), "{said}");
    assert!(said.contains("runs\ttool\tt_echo"), "{said}");
    assert!(said.contains("reset settings\tn"), "{said}");
    assert!(trash.path().join("echo").is_dir());

    let log = text(&ahw(data.path(), trash.path(), &["actions", "user"]).stdout);
    assert!(log.contains("replace_plugin"), "{log}");
}

#[test]
fn pl28_24_cli_replace_requires_yes_when_dropping_used_block_kinds() {
    let data = tempfile::tempdir().unwrap();
    let trash = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let v1 = rig::make(
        src.path(),
        "echo",
        &manifest(
            "Echo",
            "1.0.0",
            &format!("{}\n{}", rig::block("k_old"), rig::block("k_keep")),
        ),
    );
    assert!(
        ahw(
            data.path(),
            trash.path(),
            &["plugin", "install", v1.to_str().unwrap()]
        )
        .status
        .success()
    );
    let wf = data.path().join("workflows/wf_drop");
    fs::create_dir_all(&wf).unwrap();
    fs::write(
        wf.join("workflow.json"),
        r#"{"schema_version":1,"blocks":[{"id":"b1","kind":"k_old"}],"wires":[]}"#,
    )
    .unwrap();

    let v2 = rig::make(
        &src.path().join("v2"),
        "echo",
        &manifest("Echo", "2.0.0", &rig::block("k_keep")),
    );
    let out = ahw(
        data.path(),
        trash.path(),
        &["plugin", "install", v2.to_str().unwrap(), "--replace"],
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
    let said = text(&out.stdout);
    assert!(said.contains("wf_drop") && said.contains("--yes"), "{said}");
    // First run did not replace yet.
    let listed = text(&ahw(data.path(), trash.path(), &["plugin", "list"]).stdout);
    assert!(listed.contains("1.0.0"), "{listed}");

    let out = ahw(
        data.path(),
        trash.path(),
        &[
            "plugin",
            "install",
            v2.to_str().unwrap(),
            "--replace",
            "--yes",
        ],
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(text(&out.stdout).contains("replaced echo"));
    let listed = text(&ahw(data.path(), trash.path(), &["plugin", "list"]).stdout);
    assert!(listed.contains("2.0.0"), "{listed}");
}

#[test]
fn pl28_25_cli_replace_refuses_when_workflow_is_running() {
    let data = tempfile::tempdir().unwrap();
    let trash = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let v1 = rig::make(
        src.path(),
        "echo",
        &manifest("Echo", "1.0.0", &rig::block("k_echo")),
    );
    assert!(
        ahw(
            data.path(),
            trash.path(),
            &["plugin", "install", v1.to_str().unwrap()]
        )
        .status
        .success()
    );
    let wf = data.path().join("workflows/wf_busy");
    fs::create_dir_all(&wf).unwrap();
    fs::write(
        wf.join("workflow.json"),
        r#"{"schema_version":1,"blocks":[{"id":"b1","kind":"k_echo"}],"wires":[]}"#,
    )
    .unwrap();

    let host = host::Host::open(&wf).unwrap();
    host.start().unwrap();
    let v2 = rig::make(
        &src.path().join("v2"),
        "echo",
        &manifest("Echo", "2.0.0", &rig::block("k_echo")),
    );
    let out = ahw(
        data.path(),
        trash.path(),
        &["plugin", "install", v2.to_str().unwrap(), "--replace"],
    );
    host.stop().unwrap();
    assert!(!out.status.success());
    let err = text(&out.stderr);
    assert!(err.contains("wf_busy"), "{err}");
    let listed = text(&ahw(data.path(), trash.path(), &["plugin", "list"]).stdout);
    assert!(listed.contains("1.0.0"), "{listed}");
}

fn setup_tools() -> (
    tool_rig::ToolRig,
    tempfile::TempDir,
    Arc<PluginManager>,
    Tools,
) {
    let r = tool_rig::rig();
    let data = r.dir.path().to_owned();
    let src = tempfile::tempdir().unwrap();
    let decl = "[[setting]]\nkey = \"ten\"\nlabel = \"Tên\"\nkind = \"text\"\n\n[[setting]]\nkey = \"sec\"\nlabel = \"Sec\"\nkind = \"secret\"\n";
    let v1 = rig::make(
        src.path(),
        "demo",
        &manifest(
            "Demo",
            "1.0.0",
            &format!("{}\n{decl}", rig::block("k_demo")),
        ),
    );
    let plugins = Arc::new(PluginManager::new(r.ctx.clone(), &data));
    plugins.install_dir(&v1).unwrap();
    save_value(
        &plugins.plugin_dir("demo"),
        &plugins.info("demo").unwrap().settings,
        "ten",
        &json!("giữ nguyên"),
        None,
    )
    .unwrap();
    r.store
        .set(&secret_name("demo", "sec"), "TOOL-SECRET-777")
        .unwrap();

    let tools = Tools::new(r.ctx.clone(), &data, Arc::clone(&r.host) as Arc<dyn Host>)
        .with_env(|_| None)
        .with_remover(r.removed.clone())
        .with_plugins(Arc::clone(&plugins));
    (r, src, plugins, tools)
}

#[test]
fn pl28_26_assistant_install_plugin_defaults_to_ask_and_no_replace() {
    let (_r, src, _plugins, tools) = setup_tools();
    assert_eq!(
        tools.level("install_plugin", &json!({"path": "x"})),
        Ok(Level::Ask)
    );
    let v2 = rig::make(
        &src.path().join("v2"),
        "demo",
        &manifest("Demo", "2.0.0", &rig::block("k_demo")),
    );
    let err = tools
        .call("install_plugin", &json!({"path": v2.to_str().unwrap()}))
        .unwrap_err();
    assert!(
        err.contains("already installed") && err.contains("`demo`"),
        "{err}"
    );
    let err2 = tools
        .call(
            "install_plugin",
            &json!({"path": v2.to_str().unwrap(), "replace": false}),
        )
        .unwrap_err();
    assert!(
        err2.contains("already installed") && err2.contains("`demo`"),
        "{err2}"
    );
}

#[test]
fn pl28_27_assistant_install_plugin_replace_asks_and_keeps_settings_and_secrets() {
    let (r, src, plugins, tools) = setup_tools();
    let v2 = rig::make(
        &src.path().join("v2"),
        "demo",
        &manifest(
            "Demo",
            "2.0.0",
            &format!(
                "{}\n[[setting]]\nkey = \"ten\"\nlabel = \"Tên\"\nkind = \"text\"\n\n[[setting]]\nkey = \"sec\"\nlabel = \"Sec\"\nkind = \"secret\"\n",
                rig::block("k_demo_2")
            ),
        ),
    );
    let args = json!({"path": v2.to_str().unwrap(), "replace": true});
    assert_eq!(tools.level("install_plugin", &args), Ok(Level::Ask));
    let card = tools.describe("install_plugin", &args);
    assert!(
        card.contains("Cài đè") && card.contains("1.0.0") && card.contains("2.0.0"),
        "{card}"
    );
    assert!(!card.contains("TOOL-SECRET-777"));

    let res = tools.call("install_plugin", &args).unwrap();
    assert_eq!(res["replaced"], json!(true));
    assert_eq!(res["plugin"], json!("demo"));
    assert_eq!(res["version"], json!("2.0.0"));
    assert_eq!(
        load_values(
            &plugins.plugin_dir("demo"),
            &plugins.info("demo").unwrap().settings
        )
        .get("ten"),
        Some(&json!("giữ nguyên"))
    );
    assert_eq!(
        r.store.get(&secret_name("demo", "sec")).unwrap().as_deref(),
        Some("TOOL-SECRET-777")
    );
    let log = fs::read_to_string(r.dir.path().join("actions.jsonl")).unwrap();
    assert!(
        log.contains("\"replace_plugin\"") && log.contains("\"assistant\""),
        "{log}"
    );
}

#[test]
fn pl28_28_assistant_install_plugin_replace_reports_broken_or_busy_and_keeps_old() {
    let (r, src, plugins, tools) = setup_tools();
    let broken = rig::make(&src.path().join("bad"), "demo", "[[block]]\nkind =\n");
    let args_bad = json!({"path": broken.to_str().unwrap(), "replace": true});
    let card = tools.describe("install_plugin", &args_bad);
    assert!(card.contains("không dùng được"), "{card}");
    assert!(tools.call("install_plugin", &args_bad).is_err());
    assert_eq!(plugins.info("demo").unwrap().version, "1.0.0");

    // Busy workflow using `demo`.
    let wf = r.dir.path().join("workflows/wf_a");
    fs::create_dir_all(&wf).unwrap();
    fs::write(
        wf.join("workflow.json"),
        r#"{"schema_version":1,"blocks":[{"id":"b1","kind":"k_demo"}],"wires":[]}"#,
    )
    .unwrap();
    let host = r.host.engine_of("wf_a");
    host.start().unwrap();
    let v2 = rig::make(
        &src.path().join("v2"),
        "demo",
        &manifest("Demo", "2.0.0", &rig::block("k_demo")),
    );
    let args_busy = json!({"path": v2.to_str().unwrap(), "replace": true});
    let err = tools.call("install_plugin", &args_busy).unwrap_err();
    host.stop().unwrap();
    assert!(err.contains("wf_a"), "{err}");
    assert_eq!(plugins.info("demo").unwrap().version, "1.0.0");
}

#[test]
fn b3_cli_remover_never_deletes_when_move_to_trash_dir_fails() {
    let data = tempfile::tempdir().unwrap();
    let trash = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let v1 = rig::make(
        src.path(),
        "echo",
        &manifest("Echo", "1.0.0", &rig::block("k_echo")),
    );
    let v2 = rig::make(
        &src.path().join("v2"),
        "echo",
        &manifest("Echo", "2.0.0", &rig::block("k_echo")),
    );
    assert!(
        ahw(
            data.path(),
            trash.path(),
            &["plugin", "install", v1.to_str().unwrap()]
        )
        .status
        .success()
    );
    // Point `AHW_TRASH_DIR` at an existing regular file so `DirRemover` fails (never silently deletes!).
    let trash_blocker = data.path().join("trash-blocker");
    fs::write(&trash_blocker, b"blocker").unwrap();

    let out = ahw(
        data.path(),
        &trash_blocker,
        &["plugin", "install", v2.to_str().unwrap(), "--replace"],
    );
    assert!(!out.status.success(), "{}", text(&out.stdout));
    let listed = text(&ahw(data.path(), trash.path(), &["plugin", "list"]).stdout);
    assert!(listed.contains("1.0.0"), "{listed}");
}

#[test]
fn b4_cli_preview_failure_logs_replace_plugin_with_target() {
    let data = tempfile::tempdir().unwrap();
    let trash = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let v1 = rig::make(
        src.path(),
        "echo",
        &manifest("Echo", "1.0.0", &rig::block("k_echo")),
    );
    let broken = rig::make(&src.path().join("bad"), "echo", "[[block]]\nkind =\n");
    assert!(
        ahw(
            data.path(),
            trash.path(),
            &["plugin", "install", v1.to_str().unwrap()]
        )
        .status
        .success()
    );

    let out = ahw(
        data.path(),
        trash.path(),
        &["plugin", "install", broken.to_str().unwrap(), "--replace"],
    );
    assert!(!out.status.success());

    let log_lines: Vec<serde_json::Value> = fs::read_to_string(data.path().join("actions.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let last = log_lines.last().unwrap();
    assert_eq!(last["command"], "replace_plugin", "{last}");
    assert_eq!(last["ok"], false, "{last}");
    assert_eq!(last["target"], "plugin/echo", "{last}");
}
