//! Row colour rules of the Orders tab (spec `mau-dong-theo-che-do-xem`).
//! Pure data and helpers shared between `ahw-core` and `ahw-app`.

use crate::plugin_bang::ColDef;
use crate::plugin_tab::FieldKind;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const MAX_RULES: usize = 10;

pub const COND_BEFORE_TODAY: &str = "truoc_hom_nay";
pub const COND_AFTER_TODAY: &str = "sau_hom_nay";
pub const COND_EQ: &str = "bang";
pub const COND_CONTAINS: &str = "chua";

/// Eight soft preset colours offered in the panel (spec 2.3).
pub const PALETTE: &[(&str, &str)] = &[
    ("Hồng", "#F4B6B6"),
    ("Cam", "#F7C59F"),
    ("Vàng", "#F7E6A3"),
    ("Xanh lá", "#B9E3C6"),
    ("Xanh dương", "#B6D8F4"),
    ("Tím", "#D4C2F0"),
    ("Xám", "#D8DADC"),
    ("Nâu", "#DCC4B0"),
];

/// One row colour rule as exchanged with the plugin (`ds_che_do_xem[].mau`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub column: String,
    pub condition: String,
    #[serde(default)]
    pub value: String,
    pub color: String,
    /// Set by the plugin when the referenced column no longer exists in the list.
    #[serde(default)]
    pub missing: bool,
}

impl Rule {
    pub fn from_json(v: &Value) -> Option<Self> {
        let column = v.get("cot")?.as_str()?.to_owned();
        let condition = v.get("dieu_kien")?.as_str()?.to_owned();
        let value = v
            .get("gia_tri")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let color = v.get("mau")?.as_str()?.to_owned();
        let missing = v.get("khong_con").and_then(Value::as_bool).unwrap_or(false);
        Some(Self {
            column,
            condition,
            value,
            color,
            missing,
        })
    }

    pub fn to_json(&self) -> Value {
        json!({
            "cot": self.column,
            "dieu_kien": self.condition,
            "gia_tri": self.value,
            "mau": self.color,
        })
    }

    /// Vietnamese sentence summarizing the rule (spec 1.3).
    pub fn summary(&self, cols: &[ColDef]) -> String {
        let col_label = cols
            .iter()
            .find(|c| c.name == self.column)
            .map_or(self.column.as_str(), |c| c.label.as_str());
        let cond_label = condition_label(&self.condition);
        if needs_value(&self.condition) {
            format!("Nếu {col_label} {cond_label} \"{}\"", self.value)
        } else {
            format!("Nếu {col_label} {cond_label}")
        }
    }
}

/// Allowed conditions for a column kind (spec 2.2).
pub fn conditions_for(kind: &FieldKind) -> &'static [&'static str] {
    match kind {
        FieldKind::Date => &[COND_BEFORE_TODAY, COND_AFTER_TODAY],
        FieldKind::Text
        | FieldKind::Multiline
        | FieldKind::Choice
        | FieldKind::MultiChoice
        | FieldKind::Person => &[COND_EQ, COND_CONTAINS],
        _ => &[],
    }
}

pub fn needs_value(cond: &str) -> bool {
    matches!(cond, COND_EQ | COND_CONTAINS)
}

pub fn condition_label(cond: &str) -> &str {
    match cond {
        COND_BEFORE_TODAY => "trước hôm nay",
        COND_AFTER_TODAY => "sau hôm nay",
        COND_EQ => "bằng",
        COND_CONTAINS => "chứa",
        _ => cond,
    }
}

/// Validates and uppercases a `#RRGGBB` hex colour.
pub fn normalize_hex(s: &str) -> Option<String> {
    let s = s.trim();
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{}", hex.to_ascii_uppercase()))
}

/// Validates a draft rule before saving; returns a Vietnamese error message on failure.
pub fn validate_draft(
    column: &str,
    condition: &str,
    value: &str,
    color: &str,
    cols: &[ColDef],
) -> Result<Rule, String> {
    let column = column.trim();
    if column.is_empty() {
        return Err("Hãy chọn cột.".into());
    }
    let Some(col) = cols.iter().find(|c| c.name == column) else {
        return Err("Cột đã chọn không còn trong danh sách.".into());
    };
    let allowed = conditions_for(&col.kind);
    if allowed.is_empty() || !allowed.contains(&condition) {
        return Err("Hãy chọn điều kiện hợp lệ cho cột này.".into());
    }
    let val = value.trim();
    if needs_value(condition) && val.is_empty() {
        return Err("Hãy nhập giá trị cần so sánh.".into());
    }
    let Some(hex) = normalize_hex(color) else {
        return Err("Mã màu không hợp lệ (dùng dạng #RRGGBB).".into());
    };
    Ok(Rule {
        column: col.name.clone(),
        condition: condition.to_owned(),
        value: if needs_value(condition) {
            val.to_owned()
        } else {
            String::new()
        },
        color: hex,
        missing: false,
    })
}

/// Moves rule at `from` to index `to`, clamping bounds.
pub fn move_rule(rules: &[Rule], from: usize, to: usize) -> Vec<Rule> {
    if from >= rules.len() || rules.is_empty() {
        return rules.to_vec();
    }
    let mut out = rules.to_vec();
    let item = out.remove(from);
    let idx = to.min(out.len());
    out.insert(idx, item);
    out
}

/// Moves rule at `index` to the top of the list.
pub fn move_to_top(rules: &[Rule], index: usize) -> Vec<Rule> {
    move_rule(rules, index, 0)
}

pub fn rules_from_json(v: Option<&Value>) -> Vec<Rule> {
    v.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Rule::from_json)
        .collect()
}

pub fn rules_to_json(rules: &[Rule]) -> Value {
    Value::Array(rules.iter().map(Rule::to_json).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn col(name: &str, label: &str, kind: FieldKind) -> ColDef {
        ColDef {
            name: name.into(),
            label: label.into(),
            kind,
            multi: false,
            choices: vec![],
        }
    }

    #[test]
    fn conditions_hex_validation_order_and_summary() {
        let cols = vec![
            col("HAN", "Hạn", FieldKind::Date),
            col("TT", "Trạng thái", FieldKind::Choice),
            col("SL", "Số lượng", FieldKind::Number),
        ];
        assert_eq!(
            conditions_for(&FieldKind::Date),
            [COND_BEFORE_TODAY, COND_AFTER_TODAY]
        );
        assert_eq!(conditions_for(&FieldKind::Choice), [COND_EQ, COND_CONTAINS]);
        assert!(conditions_for(&FieldKind::Number).is_empty());

        assert_eq!(normalize_hex("#f4b6b6").as_deref(), Some("#F4B6B6"));
        assert!(normalize_hex("#123").is_none());
        assert!(normalize_hex("red").is_none());

        let r = validate_draft("HAN", COND_BEFORE_TODAY, "", "#f4b6b6", &cols).unwrap();
        assert_eq!(r.color, "#F4B6B6");
        assert_eq!(r.summary(&cols), "Nếu Hạn trước hôm nay");

        assert!(validate_draft("", COND_EQ, "A", "#112233", &cols).is_err());
        assert!(validate_draft("TT", COND_EQ, "  ", "#112233", &cols).is_err());
        assert!(validate_draft("TT", COND_EQ, "A", "bad", &cols).is_err());

        let r2 = validate_draft("TT", COND_CONTAINS, "triển khai", "#b6d8f4", &cols).unwrap();
        assert_eq!(r2.summary(&cols), "Nếu Trạng thái chứa \"triển khai\"");

        let moved = move_to_top(&[r.clone(), r2.clone()], 1);
        assert_eq!(moved[0].column, "TT");
        assert_eq!(moved[1].column, "HAN");

        let j = rules_to_json(&moved);
        let back = rules_from_json(Some(&j));
        assert_eq!(back, moved);
    }
}
