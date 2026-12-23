//! The question card (G19): the `ask_user` tool. It is not one of the tool table's tools;
//! only an agent made with `with_questions` offers it. A question and each of its options may
//! carry a picture (spec 13a, see [`super::picture`]).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::ai::provider::ToolSpec;

pub const ASK_USER: &str = "ask_user";

/// The picture of a question or an option. The model gives `path` or `svg`; the card carries
/// `file` (a name in the chat's `files/`) or `error` instead.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The page of a PDF, from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    /// `[x, y, width, height]` of the page or of the image file, as fractions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<[f64; 4]>,
    /// Regions to circle on a `path` picture, fractions of it after the crop; read by
    /// [`Picture::marks`], so a bad one fails the picture and not the question.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub svg: Option<String>,
    /// What the picture shows, for a screen reader.
    #[serde(default)]
    pub alt: String,
    /// A short note of the model; it goes into `source` of the card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The line under the picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

// A crop comes from JSON, so it is never NaN.
impl Eq for Picture {}

/// The most regions one picture may have circled.
const MARKS: usize = 20;

/// `[x, y, width, height]` as fractions that stay inside the picture.
fn inside([x, y, w, h]: [f64; 4]) -> bool {
    x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0 && x + w <= 1.0001 && y + h <= 1.0001
}

impl Picture {
    /// The regions to circle.
    pub fn marks(&self) -> Result<Vec<[f64; 4]>, String> {
        let Some(mark) = &self.mark else {
            return Ok(Vec::new());
        };
        Vec::<[f64; 4]>::deserialize(mark)
            .ok()
            .filter(|all| all.len() <= MARKS && all.iter().all(|r| inside(*r)))
            .ok_or_else(|| {
                format!("`mark` sai: tối đa {MARKS} vùng [x, y, rộng, cao], tỉ lệ 0..1 của hình")
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<Picture>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<Picture>,
}

/// Every picture of `questions`, with the number (from 1) of its question.
pub fn pictures_mut(questions: &mut [Question]) -> impl Iterator<Item = (usize, &mut Picture)> {
    questions.iter_mut().enumerate().flat_map(|(i, q)| {
        let options = q.options.iter_mut().filter_map(|o| o.image.as_mut());
        q.image
            .as_mut()
            .into_iter()
            .chain(options)
            .map(move |p| (i + 1, p))
    })
}

/// Why a picture the model gave is badly formed; the error is for the model. Whether it can be
/// loaded is found out later and does not fail the question.
pub fn check_pictures(questions: &mut [Question]) -> Result<(), String> {
    for (n, p) in pictures_mut(questions) {
        let bad = |why: &str| Err(format!("công cụ `{ASK_USER}`: hình ở câu {n} {why}"));
        if p.alt.trim().is_empty() {
            return bad("cần `alt` mô tả hình");
        }
        if p.path.is_some() == p.svg.is_some() {
            return bad("cần đúng một trong `path` hoặc `svg`");
        }
        let pdf = p
            .path
            .as_deref()
            .is_some_and(|s| s.to_ascii_lowercase().ends_with(".pdf"));
        if pdf && p.page.is_none_or(|n| n == 0) {
            return bad("là pdf nên cần `page`, từ 1");
        }
        if !pdf && p.page.is_some() {
            return bad("chỉ dùng `page` cho tệp pdf");
        }
        if p.svg.is_some() && p.crop.is_some() {
            return bad("chỉ dùng `crop` với `path`");
        }
        if p.crop.is_some_and(|r| !inside(r)) {
            return bad("có `crop` sai: [x, y, rộng, cao] là tỉ lệ 0..1 của hình");
        }
    }
    Ok(())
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
    let image = json!({
        "type": "object",
        "description": "Hình kèm theo: đúng một trong `path` hoặc `svg`",
        "properties": {
            "path": {"type": "string", "description": "Tệp png, jpg, gif, webp, bmp hoặc pdf trong thư mục được phép (thư mục dữ liệu, workflow đang mở, thư mục đã thêm)"},
            "page": {"type": "integer", "description": "Số trang pdf, từ 1; bắt buộc với pdf"},
            "crop": {"type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4,
                     "description": "Cắt một vùng của tệp ảnh hoặc trang pdf: [x, y, rộng, cao], tỉ lệ 0..1 tính từ góc trên trái"},
            "mark": {"type": "array", "maxItems": MARKS, "items": {"type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4},
                     "description": "Chỉ cho `path`: các vùng cần khoanh đỏ, mỗi vùng [x, y, rộng, cao], tỉ lệ 0..1 của hình sau khi cắt"},
            "svg": {"type": "string", "description": "Hình tự vẽ bằng SVG (có viewBox), không script, không tham chiếu ngoài"},
            "alt": {"type": "string", "description": "Mô tả hình cho trình đọc màn hình"},
            "label": {"type": "string", "description": "Ghi chú ngắn dưới hình"}
        },
        "required": ["alt"]
    });
    ToolSpec {
        name: ASK_USER.into(),
        description: "Hỏi người dùng bằng một thẻ câu hỏi có sẵn lựa chọn, rồi chờ trả lời. \
            Dùng khi cần người dùng chọn giữa các phương án trước khi làm tiếp. Người dùng \
            cũng có thể tự viết câu trả lời khác, nên không cần thêm lựa chọn \"Khác\". \
            Câu hỏi về bản vẽ, tấm, hình dạng hoặc giao diện PHẢI kèm hình (`image`), khoanh đúng \
            chỗ đang hỏi. Các lựa chọn khác nhau về hình dạng thì mỗi lựa chọn một hình. Câu không \
            có gì để nhìn (ví dụ đặt tên) thì chỉ có chữ. Trích từ tệp thì dùng `path`, tự vẽ \
            minh hoạ thì dùng `svg`. Bản vẽ đã có thì dùng `path` (cắt bằng `crop`) và khoanh \
            bằng `mark`, không vẽ lại."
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
                            "image": image,
                            "options": {
                                "type": "array",
                                "minItems": 2,
                                "maxItems": 6,
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "label": {"type": "string"},
                                        "description": {"type": "string"},
                                        "image": image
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
