//! "Làm tới khi đạt" as tools (G31 part 3): the assistant shows the card and may end the goal; only
//! the user starts it.

use serde_json::{Value, json};

use super::{Row, row};
use crate::assistant::muc_tieu::{self, End, MAX_TURNS};
use crate::assistant::session::{SessionEvent, Sessions};
use crate::assistant::tools::Tools;
use crate::assistant::{AssistantSettings, Level};

pub(super) fn rows() -> Vec<Row> {
    let text = |words: &str| json!({ "type": "string", "description": words });
    vec![
        row(
            "goal_set",
            "Hiện thẻ mục tiêu khi người dùng bảo \"làm tới khi…\", \"làm cho xong…\" kèm điều kiện: họ \
             sửa thẻ rồi bấm Bắt đầu, sau đó AHW tự kiểm sau mỗi lượt và gửi lượt tiếp tới khi đạt. Gọi \
             xong thì dừng lượt, đừng làm trước. Chọn cách kiểm chắc nhất có được: `command` là lệnh \
             PowerShell chỉ đọc, trả mã 0 khi đạt; `file` là tệp phải có; `read` là điều kiện đọc được \
             trong lượt, chỉ dùng khi hai cách kia không được.",
            Level::Direct,
            &["want", "check_kind", "check"],
            json!({ "want": text("Kết quả cần có"),
                "check_kind": { "type": "string", "enum": ["command", "file", "read"] },
                "check": text("Lệnh, đường dẫn tệp, hoặc điều kiện"),
                "files": { "type": "array", "items": { "type": "string" },
                    "description": "Tệp khác dùng để kiểm (script, dữ liệu mẫu): không ai sửa được trong lúc làm" },
                "never": text("Việc bị cấm, ghi chính việc đó: \"sửa giá cũ\", không ghi \"không sửa giá cũ\""),
                "most": { "type": "integer", "description": format!("Số lượt tối đa, 1 đến {MAX_TURNS}; không có thì theo Cài đặt") } }),
        ),
        row(
            "goal_stop",
            "Dừng mục tiêu của chat này: khi người dùng bảo dừng, hoặc khi cần họ quyết mới làm tiếp được. \
             `why` là điều cần họ biết.",
            Level::Direct,
            &["why"],
            json!({ "why": text("Vì sao dừng") }),
        ),
    ]
}

pub(super) fn call(t: &Tools, name: &str, args: &Value) -> Result<Value, String> {
    let chat = t.chat.as_deref().ok_or("chỉ dùng được trong một chat")?;
    if name == "goal_set" {
        let settings = AssistantSettings::load(&t.data_dir).map_err(|e| e.to_string())?;
        muc_tieu::offer(&t.data_dir, chat, args, settings.goal_turns)?;
        return Ok(json!({ "shown": true,
            "note": "Thẻ đã hiện, chờ người dùng sửa và bấm Bắt đầu. Dừng lượt ở đây." }));
    }
    let goal = muc_tieu::drop_goal(&t.data_dir, chat)?.ok_or("chat này không có mục tiêu nào")?;
    let why = args["why"].as_str().map_or("", str::trim);
    let end = End::NeedsUser(
        if why.is_empty() {
            "không rõ lý do"
        } else {
            why
        }
        .into(),
    );
    let log = Sessions::new(&t.data_dir)
        .open(chat)
        .map_err(|e| e.to_string())?;
    log.append(&SessionEvent::SystemNote {
        text: end.words(&goal),
    })
    .map_err(|e| e.to_string())?;
    Ok(json!({ "stopped": true }))
}
