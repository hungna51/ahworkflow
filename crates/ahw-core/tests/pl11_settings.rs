//! G5b P4: plugin settings saved in `plugins/<name>/settings.json` (PL-11) and checked
//! before they are saved (PL-12).

use std::fs;
use std::path::{Path, PathBuf};

use ahw_core::context::Context;
use ahw_core::plugin::{SettingDecl, load_info};
use ahw_core::plugin_settings::{FILE, load_values, save_value};
use serde_json::{Value, json};

const TOML: &str = r#"
[[setting]]
key = "ten"
label = "Tên"
kind = "text"
default = "mac-dinh"

[[setting]]
key = "so_dong"
label = "Số dòng"
kind = "number"
default = 10
min = 1
max = 100

[[setting]]
key = "bat"
label = "Bật"
kind = "bool"
default = false

[[setting]]
key = "che_do"
label = "Chế độ"
kind = "choice"
choices = ["nhanh", "day-du"]
default = "nhanh"

[[setting]]
key = "thu_muc"
label = "Thư mục"
kind = "dir"
"#;

fn plugin() -> (tempfile::TempDir, PathBuf, Vec<SettingDecl>) {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("plugins").join("don");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("plugin.toml"), TOML).unwrap();
    let decls = load_info(&Context::new(), &dir).unwrap().info.settings;
    (d, dir, decls)
}

fn saved(dir: &Path) -> Option<String> {
    fs::read_to_string(dir.join(FILE)).ok()
}

#[test]
fn pl11_unsaved_settings_read_as_their_declared_defaults() {
    let (_d, dir, decls) = plugin();
    let v = load_values(&dir, &decls);
    assert_eq!(v.get("ten"), Some(&json!("mac-dinh")));
    assert_eq!(v.get("so_dong"), Some(&json!(10)));
    assert_eq!(v.get("bat"), Some(&json!(false)));
    assert_eq!(v.get("che_do"), Some(&json!("nhanh")));
    assert_eq!(v.get("thu_muc"), None, "no default declared");
    assert_eq!(saved(&dir), None, "reading writes nothing");
}

#[test]
fn pl11_five_plain_kinds_save_and_read_back() {
    let (d, dir, decls) = plugin();
    let folder = d.path().join("ra");
    let values = [
        ("ten", json!("Đơn A")),
        ("so_dong", json!(25)),
        ("bat", json!(true)),
        ("che_do", json!("day-du")),
        ("thu_muc", json!(folder.to_string_lossy())),
    ];
    for (k, v) in &values {
        save_value(&dir, &decls, k, v, None).unwrap();
    }
    let read = load_values(&dir, &decls);
    for (k, v) in &values {
        assert_eq!(read.get(*k), Some(v), "{k}");
    }
    let file: Value = serde_json::from_str(&saved(&dir).unwrap()).unwrap();
    assert_eq!(file["so_dong"], json!(25));
    assert_eq!(file["che_do"], json!("day-du"));
    // A missing folder is a soft warning, never a refusal (plan §3).
    assert!(!folder.exists());
    assert!(!dir.join(format!("{FILE}.tmp")).exists());
}

#[test]
fn pl12_bad_values_name_the_key_and_leave_the_file_alone() {
    let (_d, dir, decls) = plugin();
    save_value(&dir, &decls, "so_dong", &json!(5), None).unwrap();
    let before = saved(&dir).unwrap();
    let bad = [
        ("so_dong", json!(0)),
        ("so_dong", json!(101)),
        ("so_dong", json!("năm")),
        ("che_do", json!("cham")),
        ("bat", json!("true")),
        ("bat", json!(1)),
        ("ten", json!(3)),
        ("khong_co", json!("x")),
    ];
    for (k, v) in bad {
        let err = save_value(&dir, &decls, k, &v, None).unwrap_err();
        assert!(
            err.contains(k),
            "error for {k}={v} must name the key: {err}"
        );
        assert_eq!(saved(&dir).unwrap(), before, "{k}={v} must not be saved");
    }
    assert_eq!(load_values(&dir, &decls).get("so_dong"), Some(&json!(5)));
}
