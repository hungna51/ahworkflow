//! A-05 (docs/specs/G4-phong-ai-model/tests.md): `{{in.data}}` with spaces,
//! quotes, `;`, `&` and newlines reaches the prompt whole; no extra command
//! runs; a skill name with `..` or `/` is refused.

use std::fs;

use ahw_core::ai::skill;
use ahw_core::ai::tool::{self, Grant};
use ahw_core::context::Context;
use ahw_core::plugin;
use serde_json::{Map, Value, json};

const NASTY: &str =
    "a b \"c\" 'd' ; touch pwned.txt & echo $HOME `id` | rm -rf x\nline2 && calc\r\n%PATH%";

#[test]
fn a05_01_the_prompt_receives_the_value_whole() {
    let mut inputs = Map::new();
    inputs.insert("data".to_owned(), Value::String(NASTY.to_owned()));
    let prompt = plugin::expand("Tóm tắt: {{in.data}} hết", &inputs).unwrap();
    assert_eq!(prompt, format!("Tóm tắt: {NASTY} hết"));
    // A value that is itself `{{in.x}}` is text, not expanded twice.
    inputs.insert("data".to_owned(), json!("{{in.data}}"));
    assert_eq!(
        plugin::expand("{{in.data}}", &inputs).unwrap(),
        "{{in.data}}"
    );
}

#[test]
fn a05_02_tool_arguments_reach_the_tool_whole_over_stdin_and_run_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let exe = env!("CARGO_BIN_EXE_ahw-test-plugin").replace('\\', "/");
    fs::write(
        dir.path().join("plugin.toml"),
        format!("[[tool]]\nname=\"echo\"\ndescription=\"x\"\nlevel=\"read\"\ncommand=[\"{exe}\", \"request\"]\n"),
    )
    .unwrap();
    let ctx = Context::new();
    let _r = plugin::load(&ctx, dir.path()).unwrap();
    let ws = tempfile::tempdir().unwrap();
    let tools = vec!["echo".to_owned()];
    let grant = Grant {
        tools: &tools,
        allow_irreversible: &[],
    };
    let out = tool::call(
        &ctx,
        "echo",
        &json!({ "data": NASTY }),
        &grant,
        ws.path(),
        "j",
    )
    .unwrap();
    assert_eq!(out["request"]["inputs"]["data"], NASTY);
    assert!(!ws.path().join("pwned.txt").exists());
    assert!(!std::env::current_dir().unwrap().join("pwned.txt").exists());
}

#[test]
fn a05_03_a_tool_command_may_not_take_variables_so_arguments_never_reach_the_command_line() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("plugin.toml"),
        "[[tool]]\nname=\"t\"\ndescription=\"x\"\nlevel=\"read\"\ncommand=[\"prog\", \"{{in.data}}\"]\n",
    )
    .unwrap();
    let Err(err) = plugin::load(&Context::new(), dir.path()) else {
        panic!("a tool command with a variable must be refused");
    };
    let err = err.to_string();
    assert!(err.contains("{{"), "{err}");
}

fn skills() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, body) in [
        ("one", "---\nname: one\n---\nFirst rule."),
        ("two", "Second rule."),
    ] {
        fs::create_dir_all(dir.path().join(name)).unwrap();
        fs::write(dir.path().join(name).join("SKILL.md"), body).unwrap();
    }
    dir
}

#[test]
fn a05_04_skills_join_in_the_order_given_without_front_matter() {
    let dir = skills();
    let text = skill::system_prompt(dir.path(), &["two".to_owned(), "one".to_owned()]).unwrap();
    assert_eq!(text, "Second rule.\n\nFirst rule.");
    assert_eq!(skill::system_prompt(dir.path(), &[]).unwrap(), "");
}

#[test]
fn a05_05_a_skill_name_with_dots_or_slashes_is_refused_and_nothing_outside_is_read() {
    let dir = skills();
    fs::write(dir.path().parent().unwrap().join("secret.txt"), "x").ok();
    for bad in [
        "..",
        "../one",
        "one/../two",
        "a/b",
        "a\\b",
        "",
        "One",
        "x y",
        "..\\..\\x",
        "/etc",
    ] {
        let err = skill::read(dir.path(), bad).unwrap_err();
        assert!(err.contains("skill"), "{bad}: {err}");
    }
    // A missing skill names itself.
    let err = skill::read(dir.path(), "ghost").unwrap_err();
    assert!(err.contains("ghost"), "{err}");
}

#[test]
fn a05_06_a_skill_over_20_kb_is_an_error_naming_it() {
    let dir = skills();
    fs::create_dir_all(dir.path().join("big")).unwrap();
    fs::write(
        dir.path().join("big").join("SKILL.md"),
        "x".repeat(skill::MAX_BYTES + 1),
    )
    .unwrap();
    let err = skill::read(dir.path(), "big").unwrap_err();
    assert!(err.contains("big") && err.contains("20 KB"), "{err}");
    fs::write(
        dir.path().join("big").join("SKILL.md"),
        "x".repeat(skill::MAX_BYTES),
    )
    .unwrap();
    assert!(skill::read(dir.path(), "big").is_ok());
}
