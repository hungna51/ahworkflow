//! Automated rules (`Auto`) for the Orders tab (spec `auto-quy-tac-bang-don`).
//! Pure data types, JSON validation, `AutoOp::stdin`, presets, and the AI prompt builder.

use crate::donai::teams::PluginRun;
use crate::plugin_bang::ColDef;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoRunLog {
    pub luc: String,
    pub ok: bool,
    pub tom_tat: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AutoReply {
    pub rules: Vec<AutoRule>,
    pub message: String,
    pub notes: Vec<String>,
    pub notifications: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoRule {
    pub ten: String,
    pub chu_ky_phut: u32,
    pub bat: bool,
    pub tam_dung_loi: bool,
    pub loi_lien_tiep: u32,
    pub da_xu_ly_so: usize,
    pub lan_cuoi: Option<AutoRunLog>,
    pub lich_su: Vec<AutoRunLog>,
    pub quy_tac: Value,
}

impl AutoRule {
    pub fn from_json(v: &Value) -> Option<Self> {
        Some(Self {
            ten: v.get("ten")?.as_str()?.to_owned(),
            chu_ky_phut: v.get("chu_ky_phut").and_then(Value::as_u64).unwrap_or(5) as u32,
            bat: v.get("bat").and_then(Value::as_bool).unwrap_or(false),
            tam_dung_loi: v
                .get("tam_dung_loi")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            loi_lien_tiep: v.get("loi_lien_tiep").and_then(Value::as_u64).unwrap_or(0) as u32,
            da_xu_ly_so: v.get("da_xu_ly_so").and_then(Value::as_u64).unwrap_or(0) as usize,
            lan_cuoi: v
                .get("lan_cuoi")
                .and_then(|x| serde_json::from_value(x.clone()).ok()),
            lich_su: v
                .get("lich_su")
                .and_then(|x| serde_json::from_value(x.clone()).ok())
                .unwrap_or_default(),
            quy_tac: v.get("quy_tac").cloned().unwrap_or(Value::Null),
        })
    }

    pub fn status_line(&self) -> String {
        match &self.lan_cuoi {
            Some(log) => format!("Lần gần nhất: {} — {}", log.luc, log.tom_tat),
            None => "Chưa chạy lần nào".to_owned(),
        }
    }
}

/// Operations sent to `teams-plugin tab auto [nguon]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoOp {
    List,
    Validate { json: String },
    Add { json: String },
    Update { name: String, json: String },
    Toggle { name: String, enabled: bool },
    Delete { name: String },
    DryRun { name: String },
    Run { name: String },
}

impl AutoOp {
    pub fn stdin(&self, source: &str) -> Value {
        let mut v = json!({ "inputs": { "nguon": source } });
        match self {
            AutoOp::List => v["thao_tac"] = json!("ds"),
            AutoOp::Validate { json } => {
                v["thao_tac"] = json!("kiem");
                v["quy_tac"] = json!(json);
            }
            AutoOp::Add { json } => {
                v["thao_tac"] = json!("them");
                v["quy_tac"] = json!(json);
            }
            AutoOp::Update { name, json } => {
                v["thao_tac"] = json!("sua");
                v["ten"] = json!(name);
                v["quy_tac"] = json!(json);
            }
            AutoOp::Toggle { name, enabled } => {
                v["thao_tac"] = json!("bat");
                v["ten"] = json!(name);
                v["bat"] = json!(enabled);
            }
            AutoOp::Delete { name } => {
                v["thao_tac"] = json!("xoa");
                v["ten"] = json!(name);
            }
            AutoOp::DryRun { name } => {
                v["thao_tac"] = json!("chay_thu");
                v["ten"] = json!(name);
            }
            AutoOp::Run { name } => {
                v["thao_tac"] = json!("chay");
                v["ten"] = json!(name);
            }
        }
        v
    }
}

/// Derives the `tab auto` command from the Orders tab's `tab don` command.
pub fn auto_command(command: &[String]) -> Option<Vec<String>> {
    if let [prefix @ .., tab, don] = command
        && tab == "tab"
        && don == "don"
    {
        let mut out = prefix.to_vec();
        out.push("tab".into());
        out.push("auto".into());
        return Some(out);
    }
    None
}

/// A run that forwards files may take minutes; the plugin records each message as it goes out.
pub const RUN_TIMEOUT: Duration = Duration::from_secs(300);

/// Runs every rule that is on and due, in every source; the plugin knows which. Gives what to show
/// the user. A rule's own error stays in its history.
pub fn run_due(plugin: &dyn PluginRun) -> Result<Vec<String>, String> {
    let ran = plugin
        .run(
            &["tab", "auto"],
            &json!({ "thao_tac": "chay_den_han" }),
            RUN_TIMEOUT,
        )
        .map_err(|e| format!("{e:?}"))?;
    if ran.code != Some(0) {
        return Err(ran.stderr.trim().to_owned());
    }
    let v: Value = serde_json::from_str(&ran.stdout).map_err(|e| e.to_string())?;
    Ok((v["thong_bao_app"].as_array().into_iter().flatten())
        .filter_map(|s| s.as_str().map(str::to_owned))
        .chain(old_calls(&v["workflow_goi"]))
        .collect())
}

/// Says that the workflows some rules still call run no more (G20 spec 33).
pub(crate) fn old_calls(calls: &Value) -> Vec<String> {
    let text = |c: &Value, key: &str| c[key].as_str().unwrap_or_default().to_owned();
    (calls.as_array().into_iter().flatten())
        .map(|c| {
            format!(
                "Quy tắc Auto «{}» gọi workflow «{}» cho đơn {}: kiểu này đã bỏ, không chạy gì. \
                 Vào tab Workflow, chọn quy trình rồi thêm điều kiện chạy.",
                text(c, "ten_quy_tac"),
                text(c, "workflow"),
                text(c, "ma_don")
            )
        })
        .collect()
}

/// Quick JSON presets offered inside the Add/Edit dialog.
pub const PRESETS: &[(&str, &str)] = &[
    (
        "Tự điền ngày",
        r#"{
  "ten": "Tự điền ngày hoàn thành",
  "chu_ky_phut": 5,
  "khi": { "loai": "dinh_ky" },
  "dieu_kien": [
    { "cot": "TrangThai", "op": "bang", "gia_tri": "Đã hoàn thành" },
    { "cot": "NgayHoanThanh", "op": "trong" }
  ],
  "lam": [
    { "loai": "cap_nhat_cot", "cot": "NgayHoanThanh", "gia_tri": "@today" },
    { "loai": "thong_bao", "noi_dung": "Đã tự điền ngày cho đơn {{ma_don}}" }
  ]
}"#,
    ),
    (
        "Chuyển tiếp chat",
        r#"{
  "ten": "Chuyển tiếp chat OHTA-受注 → OHTA-日本",
  "chu_ky_phut": 5,
  "khi": { "loai": "tin_moi", "kenh_nguon": "OHTA-受注" },
  "dieu_kien": [],
  "lam": [
    { "loai": "chuyen_tiep_tin", "kenh_dich": "OHTA-日本" }
  ]
}"#,
    ),
];

pub(crate) fn kind_name(k: &crate::plugin_tab::FieldKind) -> &'static str {
    use crate::plugin_tab::FieldKind;
    match k {
        FieldKind::Text => "text",
        FieldKind::Multiline => "multiline",
        FieldKind::Number => "number",
        FieldKind::Date => "date",
        FieldKind::DateTime => "datetime",
        FieldKind::Choice => "choice",
        FieldKind::MultiChoice => "multichoice",
        FieldKind::Person => "person",
        FieldKind::Link => "link",
        FieldKind::Files => "files",
    }
}

/// Builds the ready-to-paste AI prompt pre-filled with the active source's real columns and workflows.
pub fn build_ai_prompt(source: &str, cols: &[ColDef], workflows: &[String]) -> String {
    let col_lines = if cols.is_empty() {
        "  (chưa có danh sách cột)".to_owned()
    } else {
        cols.iter()
            .map(|c| format!("  - {}: {} [{}]", c.name, c.label, kind_name(&c.kind)))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let wf_lines = if workflows.is_empty() {
        "  (chưa có workflow nào)".to_owned()
    } else {
        workflows
            .iter()
            .map(|w| format!("  - {w}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!(
        r#"Hãy tạo cho tôi ĐÚNG 1 đối tượng JSON hợp lệ theo schema Quy tắc Auto v1 của AHWorkflow để tôi dán vào nút Auto (⚡) trên bảng đơn.
Chỉ trả về 1 khối ```json ... ``` duy nhất, không giải thích dài dòng, không thêm trường lạ ngoài schema.

## Schema JSON v1
{{
  "ten": "Tên ngắn gọn (1-80 ký tự, không trùng trong cùng nguồn)",
  "chu_ky_phut": 5,
  "khi": {{ ... }},
  "dieu_kien": [ ... ],
  "lam": [ ... ]
}}

### 1. Sự kiện `khi` (chọn 1):
- Quét định kỳ bảng đơn: {{ "loai": "dinh_ky" }}
- Có dòng đơn mới: {{ "loai": "dong_moi" }}
- Khi một cột thay đổi: {{ "loai": "doi_cot", "cot": "<tên nội bộ cột>" }}
- Có tin nhắn mới ở kênh Teams: {{ "loai": "tin_moi", "kenh_nguon": "<tên kênh Teams>" }}

### 2. Điều kiện `dieu_kien` (mảng, có thể rỗng `[]`; nối bằng VÀ):
Mỗi phần tử: {{ "cot": "<tên nội bộ cột>", "op": "<toán tử>", "gia_tri": "<giá trị nếu cần>" }}
Toán tử hợp lệ:
- Cột chữ / chọn một / chọn nhiều / người: "bang", "khac", "chua", "trong", "khong_trong"
- Cột ngày: "truoc_hom_nay", "sau_hom_nay", "la_hom_nay", "trong", "khong_trong"
- Với `tin_moi`, lọc nội dung tin bằng: {{ "cot": "noi_dung", "op": "chua", "gia_tri": "<từ khóa>" }}

### 3. Hành động `lam` (mảng 1-5 hành động):
- Cập nhật cột đơn (hỗ trợ "@today" cho cột ngày): {{ "loai": "cap_nhat_cot", "cot": "<tên nội bộ>", "gia_tri": "<giá trị hoặc @today>" }}
- Gửi tin Teams: {{ "loai": "gui_tin", "kenh_dich": "<tên kênh>", "noi_dung": "..." }}
- Chuyển tiếp tin nguồn (chỉ khi `khi.loai = "tin_moi"`): {{ "loai": "chuyen_tiep_tin", "kenh_dich": "<tên kênh>" }}
- Hiện thông báo trong app: {{ "loai": "thong_bao", "noi_dung": "..." }}
- Gọi workflow có sẵn của AHWorkflow: {{ "loai": "chay_workflow", "workflow": "<tên workflow>" }}

Biến dùng được trong `noi_dung`: {{{{ma_don}}}}, {{{{nguon}}}}, {{{{ten_quy_tac}}}}.

## Thông tin của tôi
- Nguồn đơn: {source}
- Danh sách cột hợp lệ (<tên nội bộ>: <nhãn hiển thị> [<kiểu>]):
{col_lines}
- Danh sách workflow có sẵn:
{wf_lines}

## Yêu cầu của tôi:
<mô tả ngắn gọn việc bạn muốn tự động ở đây>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::donai::teams::{Ran, RunError};

    /// Answers with an exit code, a stdout and a stderr, after checking what was asked.
    struct Fake(i32, &'static str, &'static str);
    impl PluginRun for Fake {
        fn run(&self, args: &[&str], stdin: &Value, timeout: Duration) -> Result<Ran, RunError> {
            assert_eq!(args, ["tab", "auto"]);
            assert_eq!(stdin["thao_tac"], "chay_den_han");
            assert!(timeout >= Duration::from_secs(300), "files take minutes");
            Ok(Ran {
                code: Some(self.0),
                stdout: self.1.into(),
                stderr: self.2.into(),
            })
        }
    }

    #[test]
    fn a_background_run_gives_the_notices_or_the_reason() {
        let ok = Fake(0, r#"{"view":"auto_ds","thong_bao_app":["Đơn mới"]}"#, "");
        assert_eq!(run_due(&ok).unwrap(), ["Đơn mới"]);
        assert_eq!(run_due(&Fake(0, "{}", "")).unwrap(), Vec::<String>::new());
        let old = Fake(
            0,
            r#"{"thong_bao_app":[],"workflow_goi":[{"workflow":"lam-don","ma_don":"131","ten_quy_tac":"Q"}]}"#,
            "",
        );
        let said = run_due(&old).unwrap();
        assert_eq!(said.len(), 1);
        assert!(said[0].contains("«lam-don»") && said[0].contains("131"));
        assert_eq!(run_due(&Fake(1, "", "hỏng\n")).unwrap_err(), "hỏng");
    }
    use crate::plugin_tab::FieldKind;

    #[test]
    fn presets_command_stdin_and_ai_prompt() {
        for (name, raw) in PRESETS {
            let v: Value = serde_json::from_str(raw).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(v.get("ten").is_some() && v.get("khi").is_some() && v.get("lam").is_some());
        }
        let cmd = ["teams-plugin.exe", "tab", "don"]
            .map(str::to_owned)
            .to_vec();
        assert_eq!(
            auto_command(&cmd).unwrap(),
            ["teams-plugin.exe", "tab", "auto"]
        );
        let op = AutoOp::Toggle {
            name: "Tự điền ngày".into(),
            enabled: true,
        }
        .stdin("Đơn hàng");
        assert_eq!(op["thao_tac"], "bat");
        assert_eq!(op["bat"], true);

        let cols = vec![ColDef {
            name: "HAN".into(),
            label: "Hạn hoàn thành".into(),
            kind: FieldKind::Date,
            multi: false,
            choices: vec![],
        }];
        let prompt = build_ai_prompt("Đơn hàng", &cols, &["xu-ly-don-moi".into()]);
        assert!(prompt.contains("Đơn hàng"));
        assert!(prompt.contains("HAN: Hạn hoàn thành [date]"));
        assert!(prompt.contains("xu-ly-don-moi"));
        assert!(prompt.contains("chay_workflow"));
    }
}
