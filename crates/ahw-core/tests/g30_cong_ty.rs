//! G30 batch 1: several companies on one app. Each has its stores and key; a store plugin is always
//! run for one company, and never with the connection of another (spec items 14 to 22, 26, 29, 78).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ahw_core::actions::Actor;
use ahw_core::ai::tool::{self, Grant};
use ahw_core::command::replace_plugin_as;
use ahw_core::cong_ty::{self, Book, Companies, Company, Place};
use ahw_core::context::{Context, Registration};
use ahw_core::donai::order::OrderRef;
use ahw_core::plugin_settings::{save_value, secret_name};
use ahw_core::plugins::{PluginManager, StoreKeys};
use ahw_core::retention::Remover;
use ahw_core::secrets::{self, MemStore, SecretError, SecretStore};
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");
const KEY_A: &str = "ohk_khoa-cua-cong-ty-a";
const KEY_B: &str = "ohk_khoa-cua-cong-ty-b";

/// A store plugin is known by its three settings, not by its name.
fn toml(key_kind: &str) -> String {
    let set = |key: &str, kind: &str| {
        format!("[[setting]]\nkey = \"{key}\"\nlabel = \"{key}\"\nkind = \"{kind}\"\n\n")
    };
    format!(
        "[plugin]\ntitle = \"Kho giả\"\nversion = \"1.0.0\"\n\n{}{}{}{}[[tool]]\nname = \"gia_xem\"\ndescription = \"xem\"\nlevel = \"read\"\ncommand = ['{PLUGIN}', \"echo-env\"]\ninput_schema = {{ type = \"object\", properties = {{ ma = {{ type = \"string\" }} }} }}\n",
        set("may_chu", "text"),
        set("khoa_truy_cap", key_kind),
        set("chung_chi", "text"),
        set("rieng", "text"),
    )
}

struct Rig {
    data: tempfile::TempDir,
    ctx: Context,
    keys: Arc<MemStore>,
    m: PluginManager,
    _reg: Registration,
}

fn source(dir: &Path, key_kind: &str) -> PathBuf {
    let at = dir.join(key_kind).join("kho-gia");
    fs::create_dir_all(&at).unwrap();
    fs::write(at.join("plugin.toml"), toml(key_kind)).unwrap();
    at
}

fn rig() -> Rig {
    let data = tempfile::tempdir().unwrap();
    let ctx = Context::new();
    let keys = Arc::new(MemStore::default());
    let reg = secrets::provide(&ctx, keys.clone());
    let m = PluginManager::new(ctx.clone(), data.path());
    m.install_dir(&source(&data.path().join("nguon"), "text"))
        .unwrap();
    Rig {
        data,
        ctx,
        keys,
        m,
        _reg: reg,
    }
}

impl Rig {
    fn all(&self) -> Companies {
        Companies::new(self.data.path())
    }

    fn old(&self, key: &str, value: &str) {
        let decls = self.m.info("kho-gia").unwrap().settings;
        save_value(
            &self.m.plugin_dir("kho-gia"),
            &decls,
            key,
            &json!(value),
            None,
        )
        .unwrap();
    }

    fn old_connection(&self) {
        self.old("may_chu", "https://a:1");
        self.old("khoa_truy_cap", KEY_A);
        self.old("chung_chi", "C:/a.crt");
        self.old("rieng", "giu");
    }

    fn settings_file(&self) -> String {
        fs::read_to_string(self.m.plugin_dir("kho-gia").join("settings.json")).unwrap()
    }

    /// Companies A and B, both on the fake store plugin.
    fn two(&self) -> (String, String) {
        let add = |ten: &str, at: &str, key: &str| {
            let c = Company::new(ten, server(at));
            let ma = c.ma.clone();
            self.all()
                .update(|b| {
                    b.ds.push(c);
                    Ok(())
                })
                .unwrap();
            self.keys.set(&cong_ty::key_name(&ma), key).unwrap();
            ma
        };
        (
            add("Công ty A", "https://a:1", KEY_A),
            add("Công ty B", "https://b:1", KEY_B),
        )
    }

    fn call(&self, args: Value) -> Result<Value, String> {
        let names = ["gia_xem".to_owned()];
        let grant = Grant {
            tools: &names,
            allow_irreversible: &[],
        };
        tool::call(&self.ctx, "gia_xem", &args, &grant, self.data.path(), "j")
    }
}

fn server(at: &str) -> Place {
    Place::Chu {
        plugin: "kho-gia".into(),
        dia_chi: at.into(),
        chung_chi: "C:/x.crt".into(),
    }
}

fn var(env: &ahw_core::plugin_settings::ProcessEnv, key: &str) -> Option<String> {
    let name = ahw_core::plugin_settings::env_name(key);
    (env.vars.iter().find(|v| v.0 == name)).map(|v| v.1.clone())
}

fn order(source: &str, id: &str) -> OrderRef {
    OrderRef {
        plugin: "teams".into(),
        source: source.into(),
        id: id.into(),
    }
}

#[test]
fn g30_01_an_order_follows_its_list_and_its_own_choice_wins() {
    let r = rig();
    let (a, b) = r.two();
    r.all()
        .update(|book| {
            book.set_source("teams", "Đơn A", Some(&a))?;
            book.set_order(&order("Đơn A", "7"), Some(&b))
        })
        .unwrap();
    let book = r.all().read().unwrap().unwrap();
    let of = |o: &OrderRef| book.of_order(o).map(|c| c.ten.clone());
    assert_eq!(of(&order("Đơn A", "1")).as_deref(), Some("Công ty A"));
    assert_eq!(of(&order("Đơn A", "7")).as_deref(), Some("Công ty B"));
    assert_eq!(of(&order("Danh sách mới", "1")), None, "nobody guesses");
}

#[test]
fn g30_02_a_source_or_an_order_takes_only_a_company_there_is() {
    let r = rig();
    r.two();
    let all = r.all();
    assert!(
        all.update(|b| b.set_source("teams", "x", Some("khong-co")))
            .is_err()
    );
    assert!(
        all.update(|b| b.set_order(&order("x", "1"), Some("khong-co")))
            .is_err()
    );
    assert!(all.read().unwrap().unwrap().nguon.is_empty());
}

#[test]
fn g30_03_the_plugin_gets_the_connection_of_the_company_it_runs_for() {
    let r = rig();
    r.old_connection();
    let (a, b) = r.two();
    for (ma, at, key) in [(&a, "https://a:1", KEY_A), (&b, "https://b:1", KEY_B)] {
        let env = r.m.process_env_for("kho-gia", Some(ma)).unwrap();
        assert_eq!(var(&env, "may_chu").as_deref(), Some(at));
        assert_eq!(var(&env, "khoa_truy_cap").as_deref(), Some(key));
        assert_eq!(
            var(&env, "rieng").as_deref(),
            Some("giu"),
            "its own settings stay"
        );
        assert_eq!(env.secrets, [key], "hidden in what it prints");
    }
}

#[test]
fn g30_04_no_company_or_one_without_a_key_never_gets_another_connection() {
    let r = rig();
    r.old_connection();
    let (a, _) = r.two();
    let none = r.m.process_env_for("kho-gia", None).unwrap();
    for key in ["may_chu", "khoa_truy_cap", "chung_chi"] {
        assert_eq!(var(&none, key), None, "{key}");
    }
    r.keys.delete(&cong_ty::key_name(&a)).unwrap();
    let env = r.m.process_env_for("kho-gia", Some(&a)).unwrap();
    assert_eq!(var(&env, "khoa_truy_cap"), None);
    assert!(r.m.process_env_for("kho-gia", Some("khong-co")).is_err());
}

#[test]
fn g30_05_a_company_on_another_plugin_is_refused() {
    let r = rig();
    let c = Company::new(
        "Khác",
        Place::Chu {
            plugin: "plugin-khac".into(),
            dia_chi: "https://c:1".into(),
            chung_chi: String::new(),
        },
    );
    let ma = c.ma.clone();
    r.all()
        .update(|b| {
            b.ds.push(c);
            Ok(())
        })
        .unwrap();
    assert!(r.m.process_env_for("kho-gia", Some(&ma)).is_err());
}

#[test]
fn g30_06_a_tool_takes_the_only_company_and_asks_for_one_among_several() {
    let r = rig();
    let (_, b) = r.two();
    let why = r.call(json!({ "ma": "1" })).unwrap_err();
    assert!(
        why.contains("Công ty A") && why.contains("Công ty B"),
        "{why}"
    );
    assert!(!why.contains("ohk_"), "{why}");
    let out = r
        .call(json!({ "ma": "1", cong_ty::ARG: "công ty b" }))
        .unwrap();
    assert_eq!(out["cong_ty"], "Công ty B");
    assert_eq!(
        out["ket_qua"]["settings"]["AHW_SETTING_MAY_CHU"],
        "https://b:1"
    );
    assert_eq!(
        out["ket_qua"]["inputs"],
        json!({ "ma": "1" }),
        "the plugin does not see the choice"
    );
    assert!(!out.to_string().contains(KEY_B), "{out}");
    assert!(r.call(json!({ cong_ty::ARG: "Công ty C" })).is_err());
    r.all().update(|book| book.remove(&b).map(drop)).unwrap();
    assert_eq!(
        r.call(json!({ "ma": "1" })).unwrap()["cong_ty"],
        "Công ty A"
    );
}

#[test]
fn g30_07_a_fixed_company_cannot_be_talked_into_another() {
    let r = rig();
    let (a, b) = r.two();
    let call = |args: Value| cong_ty::call_fixed(&r.ctx, "gia_xem", &args, &b, r.data.path());
    let out = call(json!({ "ma": "1" })).unwrap();
    assert_eq!(
        out["ket_qua"]["settings"]["AHW_SETTING_MAY_CHU"],
        "https://b:1"
    );
    for other in [a.as_str(), "Công ty A", "Công ty B"] {
        assert!(call(json!({ cong_ty::ARG: other })).is_err());
    }
}

#[test]
fn g30_08_the_old_connection_becomes_the_first_company() {
    let r = rig();
    r.old_connection();
    let made = cong_ty::adopt(&r.m, r.data.path(), &*r.keys, "OHTA").unwrap();
    assert!(made);
    let book = r.all().read().unwrap().unwrap();
    assert_eq!(book.ds.len(), 1);
    let c = &book.ds[0];
    // `kho-gia` is the store plugin of KHO: its id says whose it is.
    assert_eq!((c.ten.as_str(), c.du_lieu.clone()), ("KHO", Place::Cung));
    assert_eq!(c.tien_to.as_deref(), Some("kho"));
    assert_eq!(
        r.keys.get(&cong_ty::key_name(&c.ma)).unwrap().as_deref(),
        Some(KEY_A)
    );
    let env = r.m.process_env("kho-gia").unwrap();
    assert_eq!(var(&env, "may_chu").as_deref(), Some("https://a:1"));
    assert_eq!(var(&env, "khoa_truy_cap").as_deref(), Some(KEY_A));
    assert!(!r.settings_file().contains(KEY_A));
    assert!(
        !fs::read_to_string(r.data.path().join("cong-ty.json"))
            .unwrap()
            .contains(KEY_A)
    );
    // Every list there is now belongs to it, also one that could not be named yet.
    assert!(book.of_order(&order("Đơn đang có", "1")).is_some());
    assert!(!cong_ty::adopt(&r.m, r.data.path(), &*r.keys, "OHTA").unwrap());
    assert_eq!(r.all().read().unwrap().unwrap().ds.len(), 1);
}

/// A key store that fails, or forgets what it was given.
struct Bad {
    inner: Arc<MemStore>,
    forgets: bool,
}

impl SecretStore for Bad {
    fn get(&self, name: &str) -> Result<Option<String>, SecretError> {
        self.inner.get(name)
    }
    fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
        if self.forgets {
            Ok(())
        } else {
            Err(SecretError("hỏng".into()))
        }
    }
    fn delete(&self, name: &str) -> Result<bool, SecretError> {
        self.inner.delete(name)
    }
}

#[test]
fn g30_09_a_key_that_was_not_kept_changes_nothing() {
    for forgets in [false, true] {
        let r = rig();
        r.old_connection();
        let bad = Bad {
            inner: r.keys.clone(),
            forgets,
        };
        let why = cong_ty::adopt(&r.m, r.data.path(), &bad, "OHTA").unwrap_err();
        assert!(!why.contains(KEY_A));
        assert!(r.settings_file().contains(KEY_A));
        assert!(r.all().read().unwrap().is_none());
        // The old way still works until the next start.
        let env = r.m.process_env("kho-gia").unwrap();
        assert_eq!(var(&env, "khoa_truy_cap").as_deref(), Some(KEY_A));
    }
}

#[test]
fn g30_10_stopped_before_the_old_key_was_wiped_it_is_wiped_at_the_next_start() {
    let r = rig();
    r.old_connection();
    cong_ty::adopt(&r.m, r.data.path(), &*r.keys, "OHTA").unwrap();
    // As if the app had died just before the wipe.
    r.old("khoa_truy_cap", KEY_A);
    cong_ty::adopt(&r.m, r.data.path(), &*r.keys, "OHTA").unwrap();
    assert!(!r.settings_file().contains(KEY_A));
    assert_eq!(
        r.all().read().unwrap().unwrap().ds.len(),
        1,
        "no second company"
    );
}

#[test]
fn g30_11_nothing_filled_in_makes_no_company() {
    let r = rig();
    assert!(!cong_ty::adopt(&r.m, r.data.path(), &*r.keys, "OHTA").unwrap());
    assert!(r.all().read().unwrap().is_none());
}

#[test]
fn g30_12_a_new_list_belongs_to_nobody_once_the_old_ones_are_named() {
    let r = rig();
    r.old_connection();
    cong_ty::adopt(&r.m, r.data.path(), &*r.keys, "OHTA").unwrap();
    r.all()
        .update(|b| {
            b.name_sources("teams", &["Đơn đang có".to_owned()]);
            Ok(())
        })
        .unwrap();
    let book = r.all().read().unwrap().unwrap();
    assert!(book.of_order(&order("Đơn đang có", "1")).is_some());
    assert!(book.of_order(&order("Danh sách mới", "1")).is_none());
}

#[test]
fn g30_13_a_damaged_file_is_told_and_never_written_over() {
    let r = rig();
    let at = r.data.path().join("cong-ty.json");
    for text in ["{ hỏng", r#"{"ban": 99, "ds": []}"#] {
        fs::write(&at, text).unwrap();
        assert!(r.all().read().is_err());
        assert!(r.all().update(|_| Ok(())).is_err());
        assert!(
            r.m.process_env("kho-gia").is_err(),
            "no guess at whose store it is"
        );
        assert_eq!(fs::read_to_string(&at).unwrap(), text);
    }
}

#[test]
fn g30_14_removing_a_company_leaves_its_orders_without_one() {
    let r = rig();
    let (a, b) = r.two();
    r.all()
        .update(|book| {
            book.dang_xem = Some(b.clone());
            book.set_source("teams", "Đơn B", Some(&b))?;
            book.set_order(&order("Đơn A", "7"), Some(&b))
        })
        .unwrap();
    let gone = r.all().update(|book| book.remove(&b)).unwrap();
    assert_eq!((gone.sources, gone.orders), (1, 1));
    let book = r.all().read().unwrap().unwrap();
    assert!(book.of_order(&order("Đơn B", "1")).is_none());
    assert!(book.of_order(&order("Đơn A", "7")).is_none());
    assert_eq!(book.shown().map(|c| c.ma.as_str()), Some(a.as_str()));
}

#[test]
fn g30_15_two_companies_never_share_a_name() {
    let r = rig();
    let (a, b) = r.two();
    let all = r.all();
    assert!(all.update(|book| book.rename(&b, " công ty a ")).is_err());
    assert!(all.update(|book| book.rename(&a, "  ")).is_err());
    all.update(|book| book.rename(&a, "Công ty Á")).unwrap();
    let book: Book = all.read().unwrap().unwrap();
    assert_eq!(
        book.find("Công ty Á").map(|c| c.ma.as_str()),
        Some(a.as_str())
    );
}

#[test]
fn g30_16_another_store_behind_the_address_is_noticed() {
    let r = rig();
    let (a, _) = r.two();
    let all = r.all();
    let told = json!({ "ma_kho": "k1", "nganh": "Tấm kim loại" });
    all.update(|b| b.met(&a, &told)).unwrap();
    all.update(|b| b.met(&a, &told)).unwrap();
    assert!(
        all.update(|b| b.met(&a, &json!({ "ma_kho": "k2" })))
            .is_err()
    );
    // An old store does not say who it is.
    all.update(|b| b.met(&a, &json!({ "so_don": 3 }))).unwrap();
    let book = all.read().unwrap().unwrap();
    let c = book.find(&a).unwrap();
    assert_eq!(
        (c.ma_kho.as_deref(), c.nganh.as_str()),
        (Some("k1"), "Tấm kim loại")
    );
}

struct Trash;
impl Remover for Trash {
    fn remove(&self, path: &Path) -> std::io::Result<()> {
        fs::remove_dir_all(path)
    }
}

#[test]
fn g30_17_a_setting_that_becomes_secret_keeps_its_value() {
    let r = rig();
    r.old_connection();
    let src = source(&r.data.path().join("nguon"), "secret");
    let keys = StoreKeys(Some(r.keys.clone()));
    replace_plugin_as(&r.ctx, Actor::User, &r.m, &Trash, &keys, &src).unwrap();
    assert!(!r.settings_file().contains(KEY_A));
    let kept = r
        .keys
        .get(&secret_name("kho-gia", "khoa_truy_cap"))
        .unwrap();
    assert_eq!(kept.as_deref(), Some(KEY_A));
    // The company is made from it as well as from the plain one.
    assert!(cong_ty::adopt(&r.m, r.data.path(), &*r.keys, "OHTA").unwrap());
    let env = r.m.process_env("kho-gia").unwrap();
    assert_eq!(var(&env, "khoa_truy_cap").as_deref(), Some(KEY_A));
}
