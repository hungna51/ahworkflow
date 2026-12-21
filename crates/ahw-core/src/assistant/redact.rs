use serde_json::Value;

use crate::ai::models::ModelDef;
use crate::secrets::{SecretStore, key_name};

/// Replaces every known API key with `***` (plan.md H8). It holds key values, so it has no
/// `Debug`.
#[derive(Clone, Default)]
pub struct Redactor {
    keys: Vec<Vec<char>>,
}

impl Redactor {
    pub fn new<S: AsRef<str>>(keys: impl IntoIterator<Item = S>) -> Self {
        let mut r = Self::default();
        for k in keys {
            r.add(k.as_ref());
        }
        r
    }

    /// The keys that exist now: each model's variable, `model:<id>` in the store, and the
    /// store names in `extra` (plugin keys).
    pub fn collect(
        models: &[ModelDef],
        env: impl Fn(&str) -> Option<String>,
        store: Option<&dyn SecretStore>,
        extra: &[String],
    ) -> Self {
        let mut r = Self::default();
        let mut stored = |name: &str| {
            if let Some(Ok(Some(v))) = store.map(|s| s.get(name)) {
                r.add(&v);
            }
        };
        for m in models {
            stored(&key_name(&m.id));
        }
        for name in extra {
            stored(name);
        }
        for m in models.iter().filter(|m| !m.key_env.is_empty()) {
            if let Some(v) = env(&m.key_env) {
                r.add(&v);
            }
        }
        r
    }

    /// The keys this holds, as text.
    pub fn secrets(&self) -> Vec<String> {
        self.keys.iter().map(|k| k.iter().collect()).collect()
    }

    /// An empty key is ignored; longer keys are tried first.
    pub fn add(&mut self, key: &str) {
        if key.is_empty() {
            return;
        }
        self.keys.push(key.chars().collect());
        self.keys.sort_by_key(|k| std::cmp::Reverse(k.len()));
    }

    /// `text` with every key replaced, also a key that a line break splits.
    pub fn redact(&self, text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        'scan: while i < chars.len() {
            for key in &self.keys {
                if let Some(end) = match_at(&chars, i, key) {
                    out.push_str("***");
                    i = end;
                    continue 'scan;
                }
            }
            out.push(chars[i]);
            i += 1;
        }
        out
    }

    /// `value` with every key replaced in each string, in objects and arrays too.
    pub fn redact_value(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => Value::String(self.redact(s)),
            Value::Array(a) => Value::Array(a.iter().map(|v| self.redact_value(v)).collect()),
            Value::Object(o) => Value::Object(
                o.iter()
                    .map(|(k, v)| (k.clone(), self.redact_value(v)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

/// Where the match of `key` at `at` ends, ignoring line breaks inside it.
fn match_at(text: &[char], at: usize, key: &[char]) -> Option<usize> {
    let mut i = at;
    for (n, c) in key.iter().enumerate() {
        if n > 0 {
            while matches!(text.get(i), Some('\n' | '\r')) {
                i += 1;
            }
        }
        if text.get(i) != Some(c) {
            return None;
        }
        i += 1;
    }
    Some(i)
}
