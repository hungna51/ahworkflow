//! Port types and the rule for which ports may be wired together.

use std::collections::HashMap;

/// Built-in types and their parent (`image` is a kind of `file`).
const BUILTIN: [(&str, Option<&str>); 5] = [
    ("text", None),
    ("json", None),
    ("file", None),
    ("image", Some("file")),
    ("folder", None),
];

#[derive(Debug, PartialEq, Eq)]
pub enum TypeError {
    /// The declared parent type is not registered.
    UnknownParent { name: String, parent: String },
    /// A type with this name is already registered.
    Duplicate(String),
}

impl std::fmt::Display for TypeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownParent { name, parent } => {
                write!(f, "type `{name}` declares unknown parent `{parent}`")
            }
            Self::Duplicate(name) => write!(f, "type `{name}` is already registered"),
        }
    }
}

impl std::error::Error for TypeError {}

/// Registered port types, each with an optional parent.
#[derive(Debug, Clone)]
pub struct PortTypes {
    parents: HashMap<String, Option<String>>,
}

impl Default for PortTypes {
    fn default() -> Self {
        let parents = BUILTIN
            .iter()
            .map(|(n, p)| (n.to_string(), p.map(str::to_string)))
            .collect();
        Self { parents }
    }
}

impl PortTypes {
    /// Registers a plugin type. Its parent, if any, must already exist.
    pub fn register(&mut self, name: &str, parent: Option<&str>) -> Result<(), TypeError> {
        if self.parents.contains_key(name) {
            return Err(TypeError::Duplicate(name.to_string()));
        }
        if let Some(p) = parent
            && !self.parents.contains_key(p)
        {
            return Err(TypeError::UnknownParent {
                name: name.to_string(),
                parent: p.to_string(),
            });
        }
        self.parents
            .insert(name.to_string(), parent.map(str::to_string));
        Ok(())
    }

    /// A wire may go from `from` to `to` when they are the same type or
    /// `from` descends from `to`. Unknown types never connect.
    pub fn can_connect(&self, from: &str, to: &str) -> bool {
        let mut cur = Some(from);
        while let Some(t) = cur {
            if !self.parents.contains_key(t) {
                return false;
            }
            if t == to {
                return true;
            }
            cur = self.parents[t].as_deref();
        }
        false
    }
}
