//! G5b P8: `ahw plugin list|install|remove|enable|disable` give what the command layer gives (PL-25).

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use ahw_core::context::Context;
use ahw_core::plugins::{PluginManager, Status};

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;

fn ahw(data: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ahw"))
        .env("AHW_DATA_DIR", data)
        // Never the real Credential Manager from a test.
        .env("AHW_SECRETS", "memory")
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// What `ahw plugin list` should print for the manager on `data`.
fn expected_list(data: &Path) -> String {
    let m = PluginManager::new(Context::new(), data);
    m.list()
        .iter()
        .map(|r| {
            let status = match &r.status {
                Status::Enabled => "on".to_owned(),
                Status::Disabled => "off".to_owned(),
                Status::Error(e) => format!("error: {}", e.replace('\n', " ")),
            };
            format!(
                "{}\t{}\t{}\t{status}\t{} blocks\t{} tools\t{} tabs\n",
                r.id, r.title, r.version, r.blocks, r.tools, r.tabs
            )
        })
        .collect()
}

#[test]
fn pl25_the_cli_does_what_the_command_layer_does() {
    let data = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let toml = "[plugin]\ntitle = \"Echo\"\nversion = \"1.2.3\"\n\n[[block]]\nkind = \"k_echo\"\ncommand = [\"x\"]\n\n[[tool]]\nname = \"t_echo\"\ndescription = \"d\"\ncommand = [\"y\", \"z\"]\n";
    let echo = rig::make(src.path(), "echo", toml);
    let twin = rig::make(src.path(), "twin", &rig::block("k_echo"));

    // list, with nothing installed: no output, success.
    let out = ahw(data.path(), &["plugin", "list"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "");

    // install: says the id and the programs it will run.
    let out = ahw(data.path(), &["plugin", "install", echo.to_str().unwrap()]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let said = text(&out.stdout);
    assert!(said.starts_with("installed echo\n"), "{said}");
    assert!(said.contains("runs\tblock\tk_echo\tx"), "{said}");
    assert!(said.contains("runs\ttool\tt_echo\ty z"), "{said}");
    assert!(data.path().join("plugins/echo/plugin.toml").is_file());

    // list: the same numbers as the manager.
    let out = ahw(data.path(), &["plugin", "list"]);
    assert_eq!(text(&out.stdout), expected_list(data.path()));
    assert_eq!(
        text(&out.stdout),
        "echo\tEcho\t1.2.3\ton\t1 blocks\t1 tools\t0 tabs\n"
    );

    // A plugin with the same block: the same error as the command layer, nothing added.
    let clash = PluginManager::new(Context::new(), data.path())
        .install_dir(&twin)
        .unwrap_err()
        .to_string();
    let out = ahw(data.path(), &["plugin", "install", twin.to_str().unwrap()]);
    assert!(!out.status.success());
    assert_eq!(text(&out.stderr).trim(), format!("error: {clash}"));
    assert!(clash.contains("k_echo"), "{clash}");
    assert!(!data.path().join("plugins/twin").exists());

    // disable and enable: `plugins.json` and `list` follow.
    let out = ahw(data.path(), &["plugin", "disable", "echo"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let json = fs::read_to_string(data.path().join("plugins.json")).unwrap();
    assert!(json.contains("echo"), "{json}");
    let listed = text(&ahw(data.path(), &["plugin", "list"]).stdout);
    assert!(listed.contains("\toff\t"), "{listed}");
    assert_eq!(listed, expected_list(data.path()));
    assert!(
        ahw(data.path(), &["plugin", "enable", "echo"])
            .status
            .success()
    );
    assert!(text(&ahw(data.path(), &["plugin", "list"]).stdout).contains("\ton\t"));
    let out = ahw(data.path(), &["plugin", "enable", "ghost"]);
    assert!(!out.status.success() && text(&out.stderr).contains("ghost"));

    // remove without --yes only says what is used (a Recycle Bin test would touch the real bin).
    let wf = data.path().join("workflows/wf");
    fs::create_dir_all(&wf).unwrap();
    fs::write(
        wf.join("workflow.json"),
        r#"{"schema_version":1,"blocks":[{"id":"a","kind":"k_echo"},{"id":"b","kind":"k_echo"}],"wires":[]}"#,
    )
    .unwrap();
    let usage = PluginManager::new(Context::new(), data.path()).usage("echo");
    assert_eq!(usage.blocks, 2);
    let out = ahw(data.path(), &["plugin", "remove", "echo"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let said = text(&out.stdout);
    let head = format!(
        "{} blocks in {} workflows use plugin echo\n",
        usage.blocks,
        usage.workflows.len()
    );
    assert!(said.starts_with(&head), "{said}");
    assert!(said.contains("--yes"), "{said}");
    assert!(
        data.path().join("plugins/echo").is_dir(),
        "nothing was removed"
    );

    // The action log has the commands, as the user.
    let log = text(&ahw(data.path(), &["actions", "user"]).stdout);
    for command in ["install_plugin", "set_plugin_enabled"] {
        assert!(log.contains(command), "{log}");
    }
}

#[test]
fn pl25_unknown_plugin_arguments_print_the_usage() {
    let data = tempfile::tempdir().unwrap();
    for args in [
        &["plugin"][..],
        &["plugin", "frobnicate"],
        &["plugin", "install"],
    ] {
        let out = ahw(data.path(), args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(text(&out.stderr).contains("ahw plugin install"));
    }
}
