//! The question card (G19): the `ask_user` tool. It is not one of the tool table's tools;
//! only an agent made with `with_questions` offers it.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::ai::provider::ToolSpec;

pub const ASK_USER: &str = "ask_user";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub label: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    /// A few words: the card's tab.
    pub title: String,
    pub question: String,
    pub options: Vec<Choice>,
    /// More than one option may be picked.
    #[serde(default)]
    pub multi: bool,
}

/// The questions of the tool's arguments; the error is for the model.
pub fn parse(args: &Value) -> Result<Vec<Question>, String> {
    #[derive(Deserialize)]
    struct Args {
        questions: Vec<Question>,
    }
    let bad = |why: &str| format!("công cụ `{ASK_USER}`: {why}");
    let Args { questions } =
        Args::deserialize(args).map_err(|e| bad(&format!("đối số không đúng dạng: {e}")))?;
    if !(1..=8).contains(&questions.len()) {
        return Err(bad("cần từ 1 đến 8 câu hỏi"));
    }
    let blank = |s: &str| s.trim().is_empty();
    for q in &questions {
        if blank(&q.title) || blank(&q.question) {
            return Err(bad("mỗi câu cần `title` và `question`"));
        }
        if !(2..=6).contains(&q.options.len()) {
            return Err(bad("mỗi câu cần từ 2 đến 6 lựa chọn"));
        }
        if q.options.iter().any(|o| blank(&o.label)) {
            return Err(bad("mỗi lựa chọn cần `label`"));
        }
    }
    Ok(questions)
}

/// What the model is told about the tool.
pub fn spec() -> ToolSpec {
    ToolSpec {
        name: ASK_USER.into(),
        description: "Hỏi người dùng bằng một thẻ câu hỏi có sẵn lựa chọn, rồi chờ trả lời. \
            Dùng khi cần người dùng chọn giữa các phương án trước khi làm tiếp. Người dùng \
            cũng có thể tự viết câu trả lời khác, nên không cần thêm lựa chọn \"Khác\"."
            .into(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "questions": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": 8,
                    "items": {
                        "type": "object",
                        "properties": {
                            "title": {"type": "string", "description": "Tên ngắn của câu hỏi"},
                            "question": {"type": "string"},
                            "options": {
                                "type": "array",
                                "minItems": 2,
                                "maxItems": 6,
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "label": {"type": "string"},
                                        "description": {"type": "string"}
                                    },
                                    "required": ["label"]
                                }
                            },
                            "multi": {"type": "boolean", "description": "Được chọn nhiều"}
                        },
                        "required": ["title", "question", "options"]
                    }
                }
            },
            "required": ["questions"]
        }),
    }
}

/// The tool's result: one line per question, `answers` in the questions' order.
pub fn answers_text(questions: &[Question], answers: &[Vec<String>]) -> String {
    let lines: Vec<_> = (questions.iter().zip(answers))
        .map(|(q, a)| format!("{}: {}", q.title, a.join(", ")))
        .collect();
    lines.join("\n")
}
