//! An order is over, or marked complete on Lists (G24 items 12 to 16).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ahw_core::donai::order::OrderRef;
use ahw_core::donai::teams::{PluginRun, Ran, RunError, Teams};
use ahw_core::order_sync::{completed, is_done};
use serde_json::{Value, json};

fn all(status: &[&str]) -> Vec<String> {
    status.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn g24_01_an_order_is_over_only_with_nothing_left_to_do() {
    for over in [
        &["Đã hoàn thành"][..],
        &["Đã nhập giá"],
        &["STOP"],
        &["Đã hoàn thành", "Đã nhập giá"],
    ] {
        assert!(is_done(&all(over)), "{over:?}");
    }
    for open in [
        &[][..],
        &["Đang triển khai"],
        &["Đã hoàn thành", "Dữ liệu sửa đổi"],
        &["STOP", "Liên lạc"],
        &["Một trạng thái mới"],
    ] {
        assert!(!is_done(&all(open)), "{open:?}");
    }
    let made = |s: &[&str]| completed(&all(s));
    assert_eq!(made(&["Đang triển khai"]), all(&["Đã hoàn thành"]));
    assert_eq!(made(&[]), all(&["Đã hoàn thành"]));
    assert_eq!(
        made(&["Đã nhập giá", "Đang sửa", "Liên lạc"]),
        all(&["Đã nhập giá", "Đã hoàn thành"])
    );
    assert_eq!(
        made(&["Đã hoàn thành", "Đã nhập giá"]),
        all(&["Đã hoàn thành", "Đã nhập giá"])
    );
}

/// A row with this status; `fails` is what a write answers.
struct Lists {
    status: &'static str,
    fails: Option<&'static str>,
    account: Value,
    wrote: Mutex<Vec<Value>>,
}

impl Lists {
    fn new(status: &'static str) -> Self {
        Self {
            status,
            fails: None,
            account: json!("Main"),
            wrote: Mutex::default(),
        }
    }

    fn complete(self, shown: &[&str]) -> (Result<(), String>, Vec<Value>) {
        let order = OrderRef {
            plugin: "teams".into(),
            source: "Đơn hàng".into(),
            id: "7".into(),
        };
        let lists = Arc::new(self);
        let done = Teams::new(Arc::clone(&lists) as _, order).complete(&all(shown));
        let wrote = lists.wrote.lock().unwrap().clone();
        (done, wrote)
    }
}

impl PluginRun for Lists {
    fn run(&self, args: &[&str], stdin: &Value, _: Duration) -> Result<Ran, RunError> {
        let out = match args.last().copied().unwrap_or_default() {
            "doc-don" => json!({ "result": { "trang_thai": self.status } }),
            "dang-dung" => json!({ "tai_khoan": self.account }),
            "sua-don" => {
                self.wrote.lock().unwrap().push(stdin.clone());
                match self.fails {
                    Some(why) => json!({ "error": why }),
                    None => json!({ "result": {} }),
                }
            }
            other => panic!("{other}"),
        };
        Ok(Ran {
            code: Some(0),
            stdout: out.to_string(),
            stderr: String::new(),
        })
    }
}

#[test]
fn g24_02_complete_writes_what_the_user_agreed_to_and_nothing_else() {
    let (done, wrote) = Lists::new("Đã nhập giá, Đang sửa").complete(&["Đã nhập giá", "Đang sửa"]);
    assert_eq!(done, Ok(()));
    let ask = json!({ "nguon": "Đơn hàng", "don": "7", "tai_khoan": "Main",
        "sua": { "trang_thai": ["Đã nhập giá", "Đã hoàn thành"] } });
    assert_eq!(wrote, [ask]);

    // Someone changed it after the user was asked.
    let (done, wrote) = Lists::new("Dữ liệu sửa đổi").complete(&["Đang check"]);
    assert!(done.unwrap_err().contains("Dữ liệu sửa đổi") && wrote.is_empty());

    // Someone completed it meanwhile: that is what the user wants.
    let (done, wrote) = Lists::new("Đã hoàn thành").complete(&["Đang check"]);
    assert!(done.is_ok() && wrote.is_empty());

    let mut lists = Lists::new("Đang check");
    lists.fails = Some("Graph 403: không có quyền");
    let (done, _) = lists.complete(&["Đang check"]);
    assert_eq!(done.unwrap_err(), "Graph 403: không có quyền");

    let mut lists = Lists::new("Đang check");
    lists.account = Value::Null;
    let (done, wrote) = lists.complete(&["Đang check"]);
    assert!(done.is_err() && wrote.is_empty());
}
