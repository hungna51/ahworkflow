//! G22, part 3: the settings, the models, the Files dock, the bell and the chats of the assistant.

use std::fs;
use std::sync::Arc;

use ahw_core::actions::{ActionLog, Actor, Filter};
use ahw_core::assistant::app::{ShellAct, UiAsk, config};
use ahw_core::assistant::session::{SessionEvent, Sessions};
use ahw_core::assistant::tools::Tools;
use ahw_core::assistant::{AssistantSettings, Level};
use ahw_core::context::Context;
use ahw_core::plugins::PluginManager;
use ahw_core::secrets::SecretStore;
use ahw_core::settings::{FileOpenRule, Theme};
use serde_json::{Value, json};

use crate::tool_rig::{ToolRig, rig};

fn setup() -> (ToolRig, Tools) {
    let r = rig();
    let dir = r.dir.path().join("plugins").join("kho");
    fs::create_dir_all(&dir).unwrap();
    let toml = "[plugin]\ntitle = \"Kho\"\nversion = \"1.0.0\"\n\n\
        [[setting]]\nkey = \"so_dong\"\nlabel = \"Số dòng\"\nkind = \"number\"\ndefault = 10\nmin = 1\nmax = 100\n\n\
        [[setting]]\nkey = \"mat_khau\"\nlabel = \"Mật khẩu\"\nkind = \"secret\"\n";
    fs::write(dir.join("plugin.toml"), toml).unwrap();
    let plugins = PluginManager::new(Context::new(), r.dir.path());
    let t = r.app_tools().with_plugins(Arc::new(plugins));
    (r, t)
}

fn call(t: &Tools, name: &str, args: Value) -> Value {
    t.call(name, &args)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn no(t: &Tools, name: &str, args: Value) -> String {
    match t.call(name, &args) {
        Err(e) => e,
        Ok(v) => panic!("{name} {args}: {v}"),
    }
}

fn level(t: &Tools, name: &str, args: Value) -> Level {
    t.level(name, &args).unwrap()
}

fn set(name: &str, value: Value) -> Value {
    json!({ "name": name, "value": value })
}

fn shell(r: &ToolRig) -> Vec<ShellAct> {
    let asks = r.host.asks.lock().unwrap();
    let acts = asks.iter().filter_map(|a| match a {
        UiAsk::Shell(act) => Some(act.clone()),
        _ => None,
    });
    acts.collect()
}

#[test]
fn g22_30_a_setting_is_changed_shown_logged_and_taken_back() {
    let (r, t) = setup();
    let args = set("theme", json!("light"));
    assert_eq!(level(&t, "settings_set", args.clone()), Level::Undoable);
    let done = call(&t, "settings_set", args);
    assert_eq!(r.settings.get().theme, Theme::Light);
    assert_eq!(done["before"], "dark");
    assert_eq!(*r.host.asks.lock().unwrap(), vec![UiAsk::Refresh]);
    let log = ActionLog::open(r.dir.path()).read(&Filter::default());
    assert_eq!(log.len(), 1);
    assert_eq!(
        (log[0].by, log[0].ok, log[0].target.as_str()),
        (Actor::Assistant, true, "settings/theme")
    );
    call(&t, "undo_change", json!({ "id": done["undo_id"] }));
    assert_eq!(r.settings.get().theme, Theme::Dark);
    // The same value again changes nothing, so there is nothing to take back.
    let same = call(&t, "settings_set", set("theme", json!("dark")));
    assert!(same["undo_id"].is_null());
}

#[test]
fn g22_30_what_the_user_changed_after_is_not_written_over() {
    let (r, t) = setup();
    let done = call(&t, "settings_set", set("auto_check_updates", json!(false)));
    let accent = call(&t, "settings_set", set("accent", json!("pink")));
    let mut now = r.settings.get();
    now.accent = "teal".into();
    now.keepwarm_max = 9;
    r.settings.save(now).unwrap();
    let e = no(&t, "undo_change", json!({ "id": accent["undo_id"] }));
    assert!(e.contains("đổi tiếp"), "{e}");
    call(&t, "undo_change", json!({ "id": done["undo_id"] }));
    let now = r.settings.get();
    assert_eq!(
        (
            now.auto_check_updates,
            now.accent.as_str(),
            now.keepwarm_max
        ),
        (true, "teal", 9)
    );
}

#[test]
fn g22_30_every_setting_reads_and_takes_its_own_value() {
    let (r, t) = setup();
    let all = call(&t, "settings_get", json!({}));
    let rows = all["settings"].as_array().unwrap();
    assert_eq!(
        rows.len(),
        config::APP.len() + config::ASSISTANT.len() + config::ORDERS.len() + 2,
        "{all}"
    );
    for row in rows.iter().filter(|r| r["name"] != "plugin/kho/mat_khau") {
        call(
            &t,
            "settings_set",
            json!({ "name": row["name"], "value": row["value"] }),
        );
    }
    // One of each page.
    fs::create_dir_all(r.dir.path().join("assistant/skills/tong-hop")).unwrap();
    for (name, value) in [
        ("utc_offset_min", json!(540)),
        ("date_format", json!("ymd")),
        ("retention_days", json!(30)),
        ("auto_check_updates", json!(false)),
        ("assistant.model", json!("m1")),
        ("assistant.skills", json!(["tong-hop"])),
        ("assistant.max_steps", json!(20)),
        ("plugin/kho/so_dong", json!(25)),
    ] {
        let done = call(&t, "settings_set", set(name, value.clone()));
        assert_eq!(done["value"], value);
        let read = call(&t, "settings_get", json!({}));
        let read = read["settings"].as_array().unwrap();
        let row = read.iter().find(|r| r["name"] == name).unwrap();
        assert_eq!(row["value"], value, "{name}");
        call(&t, "undo_change", json!({ "id": done["undo_id"] }));
    }
    let after = AssistantSettings::load(r.dir.path()).unwrap();
    assert_eq!(after, AssistantSettings::default());
}

#[test]
fn g22_30_a_value_no_page_can_give_is_refused() {
    let (r, t) = setup();
    let before = r.settings.get();
    for (name, value) in [
        ("theme", json!("blue")),
        ("accent", json!("red; }")),
        ("utc_offset_min", json!(5000)),
        ("retention_days", json!(1)),
        ("keepwarm_max", json!(0)),
        ("auto_check_updates", json!("true")),
        // Off the page since G29.
        ("grid", json!(false)),
        ("assistant.bubble", json!(false)),
        (
            "file_open_rules",
            json!([{ "ext": "dxf", "program": "C:\\khong-co\\x.exe" }]),
        ),
        ("assistant.model", json!("khong-co")),
        ("assistant.max_steps", json!(51)),
        ("assistant.warm_hours", json!(0)),
        ("assistant.skills", json!(["../x"])),
        ("assistant.claude_effort", json!("ultra")),
        ("plugin/kho/so_dong", json!(1000)),
        ("window", json!(null)),
        ("khong-co", json!(1)),
    ] {
        no(&t, "settings_set", set(name, value));
    }
    assert_eq!(r.settings.get(), before);
    assert!(no(&t, "settings_set", json!({ "name": "theme" })).contains("value"));
}

#[test]
fn g22_30_another_setting_gone_bad_does_not_stop_this_one() {
    let (r, t) = setup();
    let gone = AssistantSettings {
        model: Some("da-xoa".into()),
        claude_effort: Some("max+ultracode".into()),
        ..AssistantSettings::default()
    };
    gone.save(r.dir.path()).unwrap();
    let rule = FileOpenRule {
        ext: "dxf".into(),
        program: "C:\\khong-con\\x.exe".into(),
    };
    (r.settings.update(|s| s.file_open_rules.push(rule))).unwrap();
    call(&t, "settings_set", set("theme", json!("light")));
    call(&t, "settings_set", set("assistant.max_steps", json!(20)));
    let same = set("assistant.claude_effort", json!("high+ultracode"));
    call(&t, "settings_set", same);
    let kept = AssistantSettings::load(r.dir.path()).unwrap();
    assert_eq!(
        (kept.max_steps, kept.model.as_deref()),
        (20, Some("da-xoa"))
    );
    assert_eq!(kept.claude_effort.as_deref(), Some("high+ultracode"));
}

#[test]
fn g22_31_nothing_is_written_over_a_model_being_edited() {
    let (r, t) = setup();
    let models = || fs::read_to_string(r.dir.path().join("models.json")).unwrap();
    let price = json!({ "id": "m1", "price_in": 7.25 });
    let done = call(&t, "model_save", price.clone());
    let before = models();
    *r.host.editing.lock().unwrap() = true;
    let e = no(&t, "model_save", json!({ "id": "m1", "price_in": 8.5 }));
    assert!(e.contains("sửa dở"), "{e}");
    no(&t, "undo_change", json!({ "id": done["undo_id"] }));
    no(&t, "model_remove", json!({ "id": "m1" }));
    assert_eq!(models(), before);
    *r.host.editing.lock().unwrap() = false;
    call(&t, "undo_change", json!({ "id": done["undo_id"] }));
    assert!(!models().contains("7.25"));
}

#[test]
fn g22_31_taking_back_a_new_model_says_its_key_goes_too() {
    let (_r, t) = setup();
    let new =
        json!({ "id": "m2", "name": "Hai", "model_id": "y", "endpoint": "http://127.0.0.1:1/v1" });
    let done = call(&t, "model_save", new);
    let card = t.describe("undo_change", &json!({ "id": done["undo_id"] }));
    assert!(card.contains("khóa đã lưu"), "{card}");
    assert_eq!(level(&t, "model_test", json!({ "id": "m1" })), Level::Ask);
}

#[test]
fn g22_32_a_plugin_is_switched_shown_logged_and_taken_back() {
    let (r, t) = setup();
    let args = json!({ "plugin": "kho", "enabled": false });
    let done = call(&t, "set_plugin_enabled", args);
    let on = || {
        let all = t.call("list_plugins", &json!({})).unwrap();
        all.to_string()
    };
    let off = on();
    assert_eq!(*r.host.asks.lock().unwrap(), vec![UiAsk::Refresh]);
    let log = ActionLog::open(r.dir.path()).read(&Filter::default());
    assert_eq!(
        (log.len(), log[0].by, log[0].target.as_str()),
        (1, Actor::Assistant, "plugin/kho")
    );
    call(&t, "undo_change", json!({ "id": done["undo_id"] }));
    assert_ne!(on(), off);
}

#[test]
fn g22_32_how_much_a_listening_plugin_runs_at_once_is_a_setting_too() {
    let (r, t) = setup();
    let name = "plugin/kho/ahw.max_in_flight";
    assert!(no(&t, "settings_set", set(name, json!(5))).contains("không có mục"));
    let file = r.dir.path().join("plugins/kho/plugin.toml");
    let toml = fs::read_to_string(&file).unwrap() + "\n[listen]\ncommand = [\"x\"]\n";
    fs::write(&file, toml).unwrap();
    let plugins = PluginManager::new(Context::new(), r.dir.path());
    let t = r.app_tools().with_plugins(Arc::new(plugins));
    let read = || {
        let all = call(&t, "settings_get", json!({ "page": "plugin/kho" }));
        let all = all["settings"].as_array().unwrap().clone();
        all.into_iter().find(|s| s["name"] == name).unwrap()["value"].clone()
    };
    let before = read();
    assert_eq!(level(&t, "settings_set", set(name, json!(5))), Level::Ask);
    let done = call(&t, "settings_set", set(name, json!(5)));
    assert_eq!(read(), 5);
    no(&t, "settings_set", set(name, json!(0)));
    call(&t, "undo_change", json!({ "id": done["undo_id"] }));
    assert_eq!(read(), before);
    let log = ActionLog::open(r.dir.path()).read(&Filter::default());
    assert!(log.iter().any(|a| a.target.contains("max_in_flight")));
}

#[test]
fn g22_32_a_secret_of_a_plugin_is_deleted_after_a_card() {
    let (_r, t) = setup();
    let args = json!({ "plugin": "kho", "setting": "mat_khau" });
    let is_set = || {
        let all = call(&t, "settings_get", json!({ "page": "plugin/kho" }));
        let all = all["settings"].as_array().unwrap().clone();
        let row = all.into_iter().find(|s| s["name"] == "plugin/kho/mat_khau");
        row.unwrap()["set"].clone()
    };
    t.call_with_secret("set_key", &args, Some("bi-mat-9"))
        .unwrap();
    assert_eq!(is_set(), true);
    assert_eq!(level(&t, "delete_key", args.clone()), Level::Ask);
    assert!(t.describe("delete_key", &args).contains("mat_khau"));
    call(&t, "delete_key", args);
    assert_eq!(is_set(), false);
}

#[test]
fn g22_37_what_only_the_user_changes_is_refused_and_its_page_named() {
    let (r, t) = setup();
    for (name, page, _) in config::USER_ONLY {
        let e = no(&t, "settings_set", set(name, json!("x")));
        assert!(e.contains("chỉ người dùng") && e.contains(page), "{e}");
    }
    assert!(!r.dir.path().join("assistant/settings.json").exists());
    let all = call(&t, "settings_get", json!({ "page": "assistant" }));
    // G29 moves the levels to `skills` and the orders to `orders`.
    assert_eq!(all["user_only"].as_array().unwrap().len(), 2);
}

#[test]
fn g22_30_a_program_and_a_plugin_ask_first() {
    let (_r, t) = setup();
    for name in [
        "file_open_rules",
        " file_open_rules ",
        "plugin/kho/so_dong",
        " plugin/kho/so_dong",
    ] {
        assert_eq!(
            level(&t, "settings_set", set(name, json!(1))),
            Level::Ask,
            "{name}"
        );
    }
    let card = t.describe("settings_set", &set("plugin/kho/so_dong", json!(25)));
    assert!(
        card.contains("Số dòng") && card.contains("10 → 25"),
        "{card}"
    );
}

#[test]
fn g22_32_a_secret_of_a_plugin_is_typed_by_the_user_only() {
    let (r, t) = setup();
    let e = no(&t, "settings_set", set("plugin/kho/mat_khau", json!("abc")));
    assert!(e.contains("set_key"), "{e}");
    let args = json!({ "plugin": "kho", "setting": "mat_khau" });
    assert_eq!(level(&t, "set_key", args.clone()), Level::Ask);
    let specs = t.specs();
    let spec = specs.iter().find(|i| i.spec.name == "set_key").unwrap();
    assert!(spec.spec.input_schema["properties"]["setting"].is_object());
    t.call_with_secret("set_key", &args, Some("bi-mat-9"))
        .unwrap();
    let all = call(&t, "settings_get", json!({})).to_string();
    assert!(all.contains("mat_khau") && !all.contains("bi-mat-9"));
    let log = fs::read_dir(r.dir.path().join("logs"));
    for f in log.into_iter().flatten().flatten() {
        assert!(
            !fs::read_to_string(f.path())
                .unwrap_or_default()
                .contains("bi-mat-9")
        );
    }
    let not = json!({ "plugin": "kho", "setting": "so_dong" });
    assert!(t.call_with_secret("set_key", &not, Some("5")).is_err());
    assert!(t.call_with_secret("set_key", &args, Some(" ")).is_err());
}

#[test]
fn g22_31_a_model_is_added_changed_and_removed() {
    let (r, t) = setup();
    let new = json!({ "id": "m2", "name": "Hai", "model_id": "y", "endpoint": "http://127.0.0.1:1/v1",
        "options": { "max_output_tokens": 900 } });
    assert_eq!(level(&t, "model_save", new.clone()), Level::Ask);
    let card = t.describe("model_save", &new);
    assert!(
        card.contains("Thêm model `m2`") && card.contains("127.0.0.1:1"),
        "{card}"
    );
    let added = call(&t, "model_save", new);
    let price = json!({ "id": "m2", "price_in": 3.5 });
    assert_eq!(level(&t, "model_save", price.clone()), Level::Undoable);
    let priced = call(&t, "model_save", price);
    assert_eq!(priced["changed"].as_array().unwrap().len(), 1);
    // Its key would go to another address.
    for reach in [
        json!({ "id": "m1", "endpoint": "http://127.0.0.1:2/v1" }),
        json!({ "id": " m1", "key_env": "PATH" }),
    ] {
        assert_eq!(level(&t, "model_save", reach), Level::Ask);
    }
    let e = no(&t, "model_save", json!({ "id": "m2", "api_key": "sk-1" }));
    assert!(e.contains("api_key"), "{e}");
    let models = || fs::read_to_string(r.dir.path().join("models.json")).unwrap();
    assert!(models().contains("3.5"));
    call(&t, "undo_change", json!({ "id": priced["undo_id"] }));
    assert!(!models().contains("3.5"));
    call(&t, "undo_change", json!({ "id": added["undo_id"] }));
    assert!(!models().contains("m2"));

    assert_eq!(level(&t, "model_remove", json!({ "id": "m1" })), Level::Ask);
    let gone = call(&t, "model_remove", json!({ "id": "m1" }));
    assert!(!models().contains("\"m1\""));
    let key = ahw_core::secrets::key_name("m1");
    assert!(r.store.get(&key).unwrap().is_none());
    call(&t, "undo_change", json!({ "id": gone["undo_id"] }));
    assert!(models().contains("\"m1\"") && r.store.get(&key).unwrap().is_none());
}

#[test]
fn g22_33_the_files_dock_opens_nothing_that_runs() {
    let (r, t) = setup();
    let dir = r.dir.path().to_owned();
    for name in ["a.exe", "b.BAT", "c.ps1", "d.lnk", "ve.dxf", "la.xyz"] {
        fs::write(dir.join(name), "x").unwrap();
    }
    for op in ["open", "open_outside"] {
        for name in ["a.exe", "a.exe.", "a.exe:x", "b.BAT", "c.ps1", "d.lnk"] {
            let e = no(
                &t,
                "files_dock",
                json!({ "op": op, "path": dir.join(name) }),
            );
            assert!(e.contains("chạy được"), "{e}");
        }
    }
    assert!(shell(&r).is_empty());
    // A kind nobody knows leaves only by the user's own rule.
    let odd = json!({ "op": "open_outside", "path": dir.join("la.xyz") });
    no(&t, "files_dock", odd.clone());
    r.settings
        .update(|s| {
            s.file_open_rules.push(FileOpenRule {
                ext: "xyz".into(),
                program: "x.exe".into(),
            });
        })
        .unwrap();
    call(&t, "files_dock", odd);
    r.host.asks.lock().unwrap().clear();
    let path = dir.join("ve.dxf");
    call(
        &t,
        "files_dock",
        json!({ "op": "open_outside", "path": path }),
    );
    call(&t, "files_dock", json!({ "op": "add", "path": dir }));
    assert_eq!(
        shell(&r),
        vec![
            ShellAct::DockOpen {
                path,
                outside: true
            },
            ShellAct::DockAdd(dir.clone())
        ]
    );
    no(&t, "files_dock", json!({ "op": "add", "path": "ve.dxf" }));
    no(
        &t,
        "files_dock",
        json!({ "op": "add", "path": dir.join("khong-co") }),
    );
}

#[test]
fn g22_33_what_reaches_out_asks_however_it_is_spelled() {
    let (_r, t) = setup();
    for (name, args) in [
        ("files_dock", json!({ "op": "add", "path": "\\\\may\\x" })),
        (
            "files_dock",
            json!({ "op": " open ", "path": " //may/x/a.pdf" }),
        ),
        ("app_update", json!({ "op": "install" })),
        ("app_update", json!({ "op": " install " })),
        ("app_update", json!({ "op": "INSTALL" })),
        ("app_update", json!({})),
    ] {
        assert_eq!(level(&t, name, args.clone()), Level::Ask, "{name} {args}");
    }
    assert_eq!(
        level(&t, "app_update", json!({ "op": "status" })),
        Level::Read
    );
    assert_eq!(level(&t, "bell", json!({ "op": "read" })), Level::Direct);
}

#[test]
fn g22_34_a_page_is_opened_and_the_bell_read() {
    let (r, t) = setup();
    call(&t, "open_page", json!({ "page": "/settings/assistant/" }));
    call(&t, "bell", json!({ "op": "read", "ids": [7] }));
    call(&t, "bell", json!({ "op": "read" }));
    assert!(no(&t, "bell", json!({ "op": "read", "ids": [] })).contains("ids"));
    assert_eq!(
        shell(&r),
        vec![
            ShellAct::Page("settings/assistant".into()),
            ShellAct::BellRead(vec![7]),
            ShellAct::BellRead(vec![])
        ]
    );
}

#[test]
fn g22_36_an_old_chat_is_found_by_its_words() {
    let (r, t) = setup();
    let sessions = Sessions::new(r.dir.path());
    let said = |text: &str| {
        let s = sessions.create().unwrap();
        let event: SessionEvent =
            serde_json::from_value(json!({ "kind": "user", "text": text })).unwrap();
        s.append(&event).unwrap();
        s.id().to_owned()
    };
    let (one, _two) = (said("vẽ tấm ĐẾ dày 12"), said("đơn khác"));
    let found = call(&t, "chats", json!({ "op": "list", "search": "đế dày" }));
    assert_eq!(found["chats"].as_array().unwrap().len(), 1, "{found}");
    assert_eq!(found["chats"][0]["id"], one.as_str());
    call(
        &t,
        "chats",
        json!({ "op": "rename", "chat": one, "name": "Tấm đế" }),
    );
    no(&t, "chats", json!({ "op": "open", "chat": "../x" }));
    let log = ActionLog::open(r.dir.path()).read(&Filter::default());
    assert_eq!((log.len(), log[0].by), (1, Actor::Assistant));
    assert!(log[0].summary.contains("Tấm đế"));
    assert_eq!(shell(&r), vec![ShellAct::ChatRename(one, "Tấm đế".into())]);
}

#[test]
fn g22_an_order_session_has_none_of_these() {
    let r = rig();
    let names: Vec<String> = r.tools.specs().into_iter().map(|i| i.spec.name).collect();
    assert!(
        !names
            .iter()
            .any(|n| n == "settings_set" || n == "files_dock")
    );
    assert!(
        r.tools
            .call("settings_set", &set("theme", json!("light")))
            .is_err()
    );
}
