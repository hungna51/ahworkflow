//! G30 batch 1: what the assistant may do with the companies, and that the session of an order asks
//! only the store of its own company (spec items 30 to 32, 59 to 62, 77, 78).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ahw_core::ai::tool::{self, Grant};
use ahw_core::assistant::Level;
use ahw_core::assistant::tools::Tools;
use ahw_core::cong_ty::{self, Companies, Company, Place};
use ahw_core::donai::board::Board;
use ahw_core::donai::order::{OrderRef, chat_of, ensure_chat};
use ahw_core::donai::teams::{PluginRun, Ran, RunError, Teams};
use ahw_core::donai::tools::{Desk, order_session, outbox_dir};
use ahw_core::plugins::PluginManager;
use ahw_core::secrets::SecretStore;
use serde_json::{Value, json};

use crate::tool_rig::{ToolRig, rig};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");
const KEY_A: &str = "ohk_khoa-cua-a-0001";
const KEY_B: &str = "ohk_khoa-cua-b-0002";

struct Two {
    r: ToolRig,
    tools: Tools,
    a: String,
    b: String,
}

/// Companies A and B on one store plugin, `ohta-kho`; A is the one the `ohta-` skills are of.
fn two() -> Two {
    let r = rig();
    let src: PathBuf = r.dir.path().join("nguon/ohta-kho");
    std::fs::create_dir_all(&src).unwrap();
    let set =
        |key: &str| format!("[[setting]]\nkey = \"{key}\"\nlabel = \"x\"\nkind = \"text\"\n\n");
    let tool = |name: &str, level: &str| {
        format!(
            "[[tool]]\nname = \"{name}\"\ndescription = \"x\"\nlevel = \"{level}\"\ncommand = ['{PLUGIN}', \"echo-env\"]\n\n"
        )
    };
    let toml = format!(
        "[plugin]\ntitle = \"Kho\"\nversion = \"1.0.0\"\n\n{}{}{}{}{}{}input_schema = {{ type = \"object\", properties = {{ cong_ty = {{ type = \"object\" }} }} }}\n",
        set("may_chu"),
        set("khoa_truy_cap"),
        set("chung_chi"),
        tool("xem_kho", "read"),
        tool("sua_kho", "irreversible"),
        // Its own `cong_ty` is a customer in the store, as in the store of OHTA.
        tool("cong_ty", "irreversible").trim_end().to_owned() + "\n",
    );
    std::fs::write(src.join("plugin.toml"), toml).unwrap();
    let m = Arc::new(PluginManager::new(r.ctx.clone(), r.dir.path()));
    m.install_dir(&src).unwrap();
    let tools = r.app_tools().with_plugins(m);
    let mut mas = Vec::new();
    for (ten, at, key, own) in [
        ("Công ty A", "https://a:1", KEY_A, Some("ohta")),
        ("Công ty B", "https://b:1", KEY_B, None),
    ] {
        let mut c = Company::new(
            ten,
            Place::Chu {
                plugin: "ohta-kho".into(),
                dia_chi: at.into(),
                chung_chi: String::new(),
            },
        );
        c.tien_to = own.map(str::to_owned);
        r.store.set(&cong_ty::key_name(&c.ma), key).unwrap();
        mas.push(c.ma.clone());
        all(&r).update(|b| b.add(c)).unwrap();
    }
    let b = mas.pop().unwrap();
    let a = mas.pop().unwrap();
    Two { r, tools, a, b }
}

fn all(r: &ToolRig) -> Companies {
    Companies::new(r.dir.path())
}

fn order(id: &str) -> OrderRef {
    OrderRef {
        plugin: "teams".into(),
        source: "Đơn B".into(),
        id: id.into(),
    }
}

struct Nothing;
impl PluginRun for Nothing {
    fn run(&self, _: &[&str], _: &Value, _: Duration) -> Result<Ran, RunError> {
        Err(RunError::Timeout)
    }
}

#[test]
fn g30_20_the_list_says_who_is_there_and_never_a_key() {
    let t = two();
    let out = t.tools.call("company_list", &json!({})).unwrap();
    let text = out.to_string();
    assert!(text.contains("Công ty A") && text.contains("Công ty B"));
    assert!(!text.contains("ohk_"), "{text}");
    assert_eq!(out["cong_ty"][0]["co_khoa"], true);
    assert_eq!(out["cong_ty"][0]["dang_xem"], true);
}

#[test]
fn g30_21_what_changes_where_prices_come_from_asks_first() {
    let t = two();
    let level = |name: &str| t.tools.level(name, &json!({})).unwrap();
    for name in ["company_save", "company_remove", "company_assign"] {
        assert_eq!(level(name), Level::Ask, "{name}");
    }
    assert_eq!(level("company_list"), Level::Read);
    let args = json!({ "cong_ty": "Công ty B", "dia_chi": "https://c:9" });
    let card = t.tools.describe("company_save", &args);
    assert!(
        card.contains("https://b:1") && card.contains("https://c:9"),
        "{card}"
    );
    let args = json!({ "plugin": "teams", "nguon": "Đơn B", "cong_ty": "Công ty B" });
    let card = t.tools.describe("company_assign", &args);
    assert!(
        card.contains("chưa có công ty") && card.contains("Công ty B"),
        "{card}"
    );
}

#[test]
fn g30_22_companies_are_added_changed_and_taken_off() {
    let t = two();
    let call = |name: &str, args: Value| t.tools.call(name, &args);
    call(
        "company_save",
        json!({ "ten": "Công ty C", "dia_chi": "https://c:1" }),
    )
    .unwrap();
    assert!(
        call(
            "company_save",
            json!({ "ten": "Công ty C", "dia_chi": "https://d:1" })
        )
        .is_err()
    );
    assert!(
        call(
            "company_save",
            json!({ "ten": "D", "dia_chi": "http://d:1" })
        )
        .is_err()
    );
    call(
        "company_save",
        json!({ "cong_ty": "Công ty C", "ten": "Công ty C2" }),
    )
    .unwrap();
    call("company_show", json!({ "cong_ty": "Công ty C2" })).unwrap();
    let book = all(&t.r).read().unwrap().unwrap();
    assert_eq!(book.shown().unwrap().ten, "Công ty C2");
    let args = json!({ "cong_ty": "Công ty B" });
    t.tools
        .call_with_secret("set_key", &args, Some("ohk_moi"))
        .unwrap();
    assert_eq!(
        t.r.store.get(&cong_ty::key_name(&t.b)).unwrap().as_deref(),
        Some("ohk_moi")
    );
    call("company_remove", json!({ "cong_ty": "Công ty B" })).unwrap();
    assert_eq!(t.r.store.get(&cong_ty::key_name(&t.b)).unwrap(), None);
    assert!(
        all(&t.r)
            .read()
            .unwrap()
            .unwrap()
            .find("Công ty B")
            .is_none()
    );
}

#[test]
fn g30_23_a_store_tool_offers_the_choice_and_another_tool_does_not() {
    let t = two();
    let specs = t.tools.specs();
    let schema = |name: &str| {
        let s = specs.iter().find(|s| s.spec.name == name).unwrap();
        s.spec.input_schema.clone()
    };
    assert_eq!(
        schema("xem_kho")["properties"][cong_ty::ARG]["type"],
        "string"
    );
    assert!(schema("company_show")["properties"]["cong_ty"].is_object());
    assert!(schema("open_page")["properties"][cong_ty::ARG].is_null());
}

#[test]
fn g30_33_the_choice_leaves_the_own_arguments_of_a_tool_alone() {
    let t = two();
    let specs = t.tools.specs();
    let spec = specs.iter().find(|s| s.spec.name == "cong_ty").unwrap();
    let takes = &spec.spec.input_schema["properties"];
    assert_eq!(takes["cong_ty"]["type"], "object", "{takes}");
    assert_eq!(takes[cong_ty::ARG]["type"], "string", "{takes}");
}

#[test]
fn g30_34_a_tool_is_run_with_its_own_arguments_and_the_store_of_the_choice() {
    let t = two();
    let names = ["cong_ty".to_owned()];
    let grant = Grant {
        tools: &names,
        allow_irreversible: &names,
    };
    let call =
        |args: &Value| tool::call(&t.r.ctx, "cong_ty", args, &grant, t.r.dir.path(), "j").unwrap();
    let own = json!({ "hanh_dong": "them", "cong_ty": { "ten": "Khách X" } });
    let mut args = own.clone();
    args[cong_ty::ARG] = json!("Công ty B");
    let out = call(&args);
    assert_eq!(out["ket_qua"]["inputs"], own);
    assert_eq!(
        out["ket_qua"]["settings"]["AHW_SETTING_MAY_CHU"],
        "https://b:1"
    );
    all(&t.r).update(|b| b.remove(&t.a).map(drop)).unwrap();
    assert_eq!(call(&own)["ket_qua"]["inputs"], own);
}

#[test]
fn g30_24_an_order_session_reads_the_store_of_its_company_only() {
    let t = two();
    let dir = t.r.dir.path();
    std::fs::create_dir_all(outbox_dir(dir)).unwrap();
    let board = Arc::new(Board::open(&outbox_dir(dir).join("board.json")).unwrap());
    let teams = Arc::new(Teams::new(Arc::new(Nothing), order("1")));
    std::fs::create_dir_all(order("1").folder(dir)).unwrap();
    all(&t.r)
        .update(|b| b.set_source("teams", "Đơn B", Some(&t.b)))
        .unwrap();
    let company = cong_ty::for_turn(dir, &order("1")).unwrap().unwrap();
    assert_eq!(company.ma, t.b);
    let desk = Desk::new(order("1"), dir, teams, board).with_company(t.r.ctx.clone(), company);
    let s = order_session(Arc::new(desk));
    let names: Vec<_> = s.tools.iter().map(|t| t.spec.name.as_str()).collect();
    assert!(names.contains(&"xem_kho"), "{names:?}");
    assert!(
        !names.contains(&"sua_kho"),
        "it writes to no store: {names:?}"
    );
    let told = s
        .tools
        .iter()
        .map(|t| format!("{:?}", t.spec))
        .collect::<String>();
    for other in ["Công ty A", "https://", "ohk_"] {
        assert!(!told.contains(other), "{other}");
    }
    let out = (s.call)("xem_kho", &json!({ "ma": "900101" })).unwrap();
    assert_eq!(out["cong_ty"], "Công ty B");
    assert_eq!(
        out["ket_qua"]["settings"]["AHW_SETTING_MAY_CHU"],
        "https://b:1"
    );
    assert!((s.call)("xem_kho", &json!({ cong_ty::ARG: "Công ty A" })).is_err());
    assert!((s.call)("sua_kho", &json!({})).is_err());
}

#[test]
fn g30_25_an_order_of_nobody_does_not_start() {
    let t = two();
    let why = cong_ty::for_turn(t.r.dir.path(), &order("1")).unwrap_err();
    assert!(why.contains("chưa thuộc công ty nào"), "{why}");
    // An app without companies works as before.
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(cong_ty::for_turn(empty.path(), &order("1")).unwrap(), None);
}

#[test]
fn g30_26_a_chat_that_read_one_store_never_goes_on_with_another() {
    let t = two();
    let dir = t.r.dir.path();
    let to = |ma: &str| {
        all(&t.r)
            .update(|b| b.set_source("teams", "Đơn B", Some(ma)))
            .unwrap();
    };
    to(&t.b);
    cong_ty::for_turn(dir, &order("1")).unwrap();
    let first = ensure_chat(dir, &order("1")).unwrap();
    to(&t.a);
    let why = cong_ty::for_turn(dir, &order("1")).unwrap_err();
    assert!(
        why.contains("Mở phiên mới") && why.contains("Công ty A"),
        "{why}"
    );
    cong_ty::new_chat(dir, &order("1")).unwrap();
    assert_eq!(chat_of(dir, &order("1")), None);
    let now = cong_ty::for_turn(dir, &order("1")).unwrap().unwrap();
    assert_eq!(now.ma, t.a);
    assert_ne!(ensure_chat(dir, &order("1")).unwrap(), first);
}

#[test]
fn g30_27_a_skill_of_one_company_does_not_work_for_another() {
    let t = two();
    let book = all(&t.r).read().unwrap().unwrap();
    let plugins = ["ohta-kho".to_owned(), "teams".to_owned()];
    let fits = |skill: &str, ma: &str| cong_ty::skill_fits(&book, &plugins, skill, ma);
    fits("ohta-lamdon", &t.a).unwrap();
    assert!(fits("ohta-lamdon", &t.b).unwrap_err().contains("Công ty B"));
    // A skill of no company serves everyone.
    fits("ve-dxf", &t.b).unwrap();
    fits("ahw-tao-plugin", &t.b).unwrap();
}

#[test]
fn g30_28_the_connection_of_a_store_plugin_is_set_at_its_company() {
    let t = two();
    let names = || {
        let out = t
            .tools
            .call("settings_get", &json!({ "page": "plugin/ohta-kho" }));
        out.map_or_else(|e| e, |v| v.to_string())
    };
    assert!(!names().contains("may_chu"), "{}", names());
    std::fs::remove_file(t.r.dir.path().join("cong-ty.json")).unwrap();
    assert!(
        names().contains("may_chu"),
        "without companies it is where it was"
    );
}
