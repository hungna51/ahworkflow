//! G7 L1, LN-01: `[listen]`, `source`, `wait` and `config` in `plugin.toml`
//! (spec items 1, 10, 36).

use std::fs;
use std::path::{Path, PathBuf};

use ahw_core::context::Context;
use ahw_core::plugin::{self, load_info};
use ahw_core::registry;
use serde_json::json;

fn make(parent: &Path, name: &str, toml: &str) -> PathBuf {
    let d = parent.join(name);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("plugin.toml"), toml).unwrap();
    d
}

const GOOD: &str = r#"
[listen]
command = ["nghe.exe", "listen"]

[[block]]
kind = "ln-nguon"
source = true
outputs = [{ name = "don", type = "json" }]
config = { nguon = "", so = 5, bat = true }

[[block]]
kind = "ln-cho"
wait = true
inputs = [{ name = "in", type = "json" }]
outputs = [{ name = "out", type = "json" }]

[[block]]
kind = "ln-thuong"
command = ["x"]
inputs = [{ name = "in", type = "json" }]
config = { tai_khoan = "AI" }
"#;

#[test]
fn ln_01_a_listening_plugin_loads_with_its_sources_waits_and_config() {
    let tmp = tempfile::tempdir().unwrap();
    let ctx = Context::new();
    let l = load_info(&ctx, &make(tmp.path(), "nghe", GOOD)).unwrap();

    assert_eq!(
        l.info.listen.as_deref(),
        Some(&["nghe.exe".to_owned(), "listen".to_owned()][..])
    );
    assert!(
        plugin::listen_of(&ctx, "nghe").is_some(),
        "the listen command is a service of the context"
    );
    assert!(plugin::listen_of(&ctx, "khac").is_none());

    let nguon = plugin::block_meta(&ctx, "ln-nguon").unwrap();
    assert_eq!(
        (nguon.plugin.as_str(), nguon.source, nguon.wait),
        ("nghe", true, false)
    );
    assert_eq!(
        nguon.keys,
        ["bat", "nguon", "so"],
        "declared config keys, sorted"
    );
    let cho = plugin::block_meta(&ctx, "ln-cho").unwrap();
    assert_eq!((cho.source, cho.wait), (false, true));
    let thuong = plugin::block_meta(&ctx, "ln-thuong").unwrap();
    assert_eq!((thuong.source, thuong.wait), (false, false));
    assert!(
        plugin::block_meta(&ctx, "manual_input").is_none(),
        "a built-in type has no plugin meta"
    );

    // The three kinds of default: text, number, switch. They are the type's config keys,
    // so the Inspector draws one control each.
    let ty = registry::get(&ctx, "ln-nguon").unwrap();
    assert_eq!(ty.config.get("nguon"), Some(&json!("")));
    assert_eq!(ty.config.get("so"), Some(&json!(5)));
    assert_eq!(ty.config.get("bat"), Some(&json!(true)));
    assert!(ty.inputs.is_empty());
    assert_eq!(
        registry::get(&ctx, "ln-thuong")
            .unwrap()
            .config
            .get("tai_khoan"),
        Some(&json!("AI"))
    );

    // Dropping the registrations takes everything away again.
    drop(l);
    assert!(plugin::listen_of(&ctx, "nghe").is_none());
    assert!(plugin::block_meta(&ctx, "ln-nguon").is_none());
    assert!(registry::get(&ctx, "ln-nguon").is_none());
}

#[test]
fn ln_01_a_plugin_without_listen_loads_as_before() {
    let tmp = tempfile::tempdir().unwrap();
    let ctx = Context::new();
    let l = load_info(
        &ctx,
        &make(
            tmp.path(),
            "cu",
            "[[block]]\nkind = \"cu-b\"\ncommand = [\"x\"]\n",
        ),
    )
    .unwrap();
    assert_eq!(l.info.listen, None);
    assert!(plugin::listen_of(&ctx, "cu").is_none());
    assert!(
        plugin::block_meta(&ctx, "cu-b").is_none(),
        "no meta without `[listen]`"
    );
    assert_eq!(l.regs.len(), 1, "one registration per block, as before G7");
    let ty = registry::get(&ctx, "cu-b").unwrap();
    let mut keys: Vec<&str> = ty.config.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["command", "timeout_s"],
        "the type's config is what it was before G7"
    );
}

/// Each manifest must be refused, with a reason that names the block (or `listen`).
#[test]
fn ln_01_wrong_declarations_do_not_load() {
    const LISTEN: &str = "[listen]\ncommand = [\"x\"]\n";
    let cases: Vec<(&str, String, &str)> = vec![
        (
            "nguon-co-cong-vao",
            format!(
                "{LISTEN}[[block]]\nkind = \"sai-1\"\nsource = true\ninputs = [{{ name = \"in\", type = \"json\" }}]\n"
            ),
            "sai-1",
        ),
        (
            "nguon-va-cho",
            format!("{LISTEN}[[block]]\nkind = \"sai-2\"\nsource = true\nwait = true\n"),
            "sai-2",
        ),
        (
            "nguon-khong-listen",
            "[[block]]\nkind = \"sai-3\"\nsource = true\n".to_owned(),
            "sai-3",
        ),
        (
            "cho-khong-listen",
            "[[block]]\nkind = \"sai-4\"\nwait = true\n".to_owned(),
            "sai-4",
        ),
        (
            "listen-rong",
            "[listen]\ncommand = []\n[[block]]\nkind = \"sai-5\"\ncommand = [\"x\"]\n".to_owned(),
            "listen",
        ),
        (
            "thuong-khong-lenh",
            "[[block]]\nkind = \"sai-6\"\n".to_owned(),
            "sai-6",
        ),
    ];
    let reserved = [
        "command",
        "timeout_s",
        "env",
        "retry",
        "concurrency",
        "max_in_flight",
    ];
    let tmp = tempfile::tempdir().unwrap();
    for (name, toml, phai_neu) in cases
        .iter()
        .map(|(n, t, p)| (n.to_string(), t.clone(), p.to_string()))
        .chain(reserved.iter().map(|k| {
            (
                format!("khoa-{k}"),
                format!("[[block]]\nkind = \"sai-k\"\ncommand = [\"x\"]\nconfig = {{ {k} = 1 }}\n"),
                format!("`{k}`"),
            )
        }))
    {
        let ctx = Context::new();
        let loi = match load_info(&ctx, &make(tmp.path(), &name, &toml)) {
            Ok(_) => panic!("{name} must not load"),
            Err(e) => e.to_string(),
        };
        assert!(
            loi.contains(&phai_neu),
            "{name}: the reason must name {phai_neu}: {loi}"
        );
        assert!(
            registry::kinds(&ctx).is_empty(),
            "{name}: nothing stays registered"
        );
    }
}

#[test]
fn ln_01_the_install_list_names_the_listen_command() {
    let tmp = tempfile::tempdir().unwrap();
    let ctx = Context::new();
    let l = load_info(&ctx, &make(tmp.path(), "nghe", GOOD)).unwrap();
    let nghe: Vec<_> = l
        .info
        .commands
        .iter()
        .filter(|c| c.of == "listen")
        .collect();
    assert_eq!(nghe.len(), 1);
    assert_eq!(nghe[0].line, "nghe.exe listen");
    // A source or wait block runs no command of its own, so it adds no line.
    assert_eq!(
        l.info.commands.iter().filter(|c| c.of == "block").count(),
        1
    );
}
