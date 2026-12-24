//! G14 v2 A5: search and quick-filter tags of the Orders tab (spec items 5, 10, 11). The plugin answers
//! `tab tim-goi-y`, `tab tim-nguoi` and `tab tag` (see `docs/specs/G14-v2/hop-dong.md`); this reads
//! those answers, builds what the next run sends and keeps the tags and the Filters in step.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::plugin_bang::{Filter, Query, Rel, is_orders_command, run_stdin};
use crate::plugin_tab::{Rgb, TabError, rgb_of};

/// The pause after the last key before the plugin is asked (item 5.3).
pub const DEBOUNCE_MS: u64 = 150;
/// The most hints of the search list (item 5.3).
pub const MAX_HINTS: usize = 6;
/// The tag that clears the others; it always comes first and cannot be changed.
pub const ALL_TAG: &str = "Tất cả";

/// What a hint is a value of: the four fields of the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintKind {
    Code,
    Maker,
    Checker,
    Note,
}

impl HintKind {
    fn of(s: &str) -> Option<Self> {
        Some(match s {
            "ma" => Self::Code,
            "nguoi_lam" => Self::Maker,
            "nguoi_check" => Self::Checker,
            "chu_y" => Self::Note,
            _ => return None,
        })
    }

    /// A hint of a person becomes a chip.
    pub fn is_person(self) -> bool {
        matches!(self, Self::Maker | Self::Checker)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub kind: HintKind,
    pub value: String,
    pub count: u64,
}

/// The answer of `tab tim-goi-y`; `loading` while the store is being built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggest {
    pub hints: Vec<Hint>,
    pub loading: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub count: u64,
}

/// The answer of `tab tim-nguoi`: the list of "@".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct People {
    pub list: Vec<Person>,
}

/// One tag: it filters one column. `filter` is `None` for "Tất cả".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    pub col: String,
    pub color: Option<Rgb>,
    pub built_in: bool,
    pub filter: Option<Filter>,
}

/// The answer of `tab tag`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tags {
    pub tags: Vec<Tag>,
    /// Built-in tags the user hid.
    pub hidden: Vec<String>,
    pub palette: Vec<Rgb>,
    pub message: String,
    pub notes: Vec<String>,
    /// The count of each tag; `None` when the plugin could not count it.
    pub counts: BTreeMap<String, Option<u64>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotifyItem {
    pub source: String,
    pub message: String,
    pub order_id: String,
    pub order_code: String,
    pub tagged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Side {
    Tags(Tags),
    Suggest(Suggest),
    People(People),
    Auto(crate::plugin_auto::AutoReply),
    Notify(Vec<NotifyItem>),
}

/// A list of strings; an item that is not a string is a wrong answer, not a silent gap.
fn texts(v: Option<&Value>, what: &str, at: &str) -> Result<Vec<String>, TabError> {
    (v.and_then(Value::as_array).into_iter().flatten())
        .map(|s| {
            s.as_str()
                .map(str::to_owned)
                .ok_or_else(|| TabError::Shape(format!("{at}an item of `{what}` is not text")))
        })
        .collect()
}

fn color(v: Option<&Value>, at: &str) -> Result<Option<Rgb>, TabError> {
    rgb_of(v).map_err(|bad| TabError::Shape(format!("{at}`{bad}` is not a colour `#rrggbb`")))
}

fn tag_of(o: &Value, at: &str) -> Result<Tag, TabError> {
    let shape = |m: &str| TabError::Shape(format!("{at}{m}"));
    let name = o.get("ten").and_then(Value::as_str);
    let filter = match (o.get("tuong_doi").and_then(Value::as_str), o.get("gia_tri")) {
        (Some(k), _) => Some(Filter::Rel(
            Rel::ALL
                .into_iter()
                .find(|r| r.key() == k)
                .ok_or_else(|| shape("a tag has an unknown `tuong_doi`"))?,
        )),
        (None, Some(Value::Array(_))) => {
            Some(Filter::Values(texts(o.get("gia_tri"), "gia_tri", at)?))
        }
        _ => None,
    };
    Ok(Tag {
        name: name.ok_or_else(|| shape("a tag has no `ten`"))?.to_owned(),
        col: (o.get("cot").and_then(Value::as_str))
            .unwrap_or_default()
            .to_owned(),
        color: color(o.get("mau"), at)?,
        built_in: o.get("mac_dinh").and_then(Value::as_bool).unwrap_or(false),
        filter,
    })
}

/// Reads `tag_ds`, `tim_goi_y` or `tim_nguoi`.
pub(crate) fn side(view: &str, obj: &Map<String, Value>, at: &str) -> Result<Side, TabError> {
    let shape = |m: &str| TabError::Shape(format!("{at}{m}"));
    let list = |k: &str| obj.get(k).and_then(Value::as_array).into_iter().flatten();
    Ok(match view {
        "tim_goi_y" => {
            let mut hints = Vec::new();
            for h in list("goi_y") {
                if hints.len() == MAX_HINTS {
                    break;
                }
                // A kind this version does not know is left out; the rest of the answer stays.
                let Some(kind) = h.get("loai").and_then(Value::as_str).and_then(HintKind::of)
                else {
                    continue;
                };
                hints.push(Hint {
                    kind,
                    value: (h.get("gia_tri").and_then(Value::as_str))
                        .ok_or_else(|| shape("a hint has no `gia_tri`"))?
                        .to_owned(),
                    count: h.get("so_don").and_then(Value::as_u64).unwrap_or(0),
                });
            }
            Side::Suggest(Suggest {
                hints,
                loading: obj.get("dang_lap").and_then(Value::as_bool) == Some(true),
            })
        }
        "tim_nguoi" => Side::People(People {
            list: list("nguoi")
                .filter_map(|p| {
                    Some(Person {
                        name: p.get("ten")?.as_str()?.to_owned(),
                        count: p.get("so_don").and_then(Value::as_u64).unwrap_or(0),
                    })
                })
                .collect(),
        }),
        "auto_ds" => {
            let mut reply = crate::plugin_auto::AutoReply {
                rules: list("auto")
                    .filter_map(crate::plugin_auto::AutoRule::from_json)
                    .collect(),
                message: (obj.get("thong_bao").and_then(Value::as_str))
                    .unwrap_or_default()
                    .to_owned(),
                notes: texts(obj.get("ghi_chu"), "ghi_chu", at)?,
                notifications: texts(obj.get("thong_bao_app"), "thong_bao_app", at)?,
            };
            reply.notifications.extend(
                (obj.get("workflow_goi")).map_or_else(Vec::new, crate::plugin_auto::old_calls),
            );
            Side::Auto(reply)
        }
        "thong_bao" => Side::Notify(
            list("thong_bao")
                .filter_map(|o| {
                    let message = o
                        .get("message")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())?
                        .to_owned();
                    let source = o
                        .get("nguon")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    let order_id = o
                        .get("don_id")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    let order_code = o
                        .get("don_ma")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    let tagged = o.get("co_tag").and_then(Value::as_bool).unwrap_or(false);
                    Some(NotifyItem {
                        source,
                        message,
                        order_id,
                        order_code,
                        tagged,
                    })
                })
                .collect(),
        ),
        _ => {
            let mut t = Tags::default();
            for (i, o) in list("tag").enumerate() {
                t.tags.push(tag_of(o, &format!("tag[{i}]: "))?);
            }
            for c in list("bang_mau") {
                t.palette.extend(color(Some(c), at)?);
            }
            t.hidden = texts(obj.get("an"), "an", at)?;
            t.message = (obj.get("thong_bao").and_then(Value::as_str))
                .unwrap_or_default()
                .to_owned();
            t.notes = texts(obj.get("ghi_chu"), "ghi_chu", at)?;
            for (k, v) in obj
                .get("dem")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                t.counts.insert(k.clone(), v.as_u64());
            }
            Side::Tags(t)
        }
    })
}

/// The command next to the tab's own (`tab tim-goi-y`, `tab tag`…), for the Orders tab only.
pub fn side_command(command: &[String], word: &str) -> Option<Vec<String>> {
    is_orders_command(command).then(|| {
        let mut c = command.to_vec();
        *c.last_mut().expect("checked above") = word.to_owned();
        c
    })
}

/// The stdin of `tab tim-goi-y` and `tab tim-nguoi`.
pub fn suggest_stdin(source: &str, text: &str) -> Value {
    json!({ "inputs": { "nguon": source }, "chuoi": text })
}

/// The first run of the tab: a `truy_van` makes the answer `bang_don`; `mo_tab` lets the plugin
/// refresh the store in the background.
pub fn open_stdin() -> Value {
    json!({ "truy_van": { "mo_tab": true } })
}

/// What the user typed in the search box and the people chosen with "@".
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Search {
    pub text: String,
    pub people: Vec<String>,
}

/// An "@" at the start of a word and what is typed after it: `(byte index of "@", query)`.
pub fn at_token(text: &str) -> Option<(usize, String)> {
    let i = text.rfind('@')?;
    let before = &text[..i];
    let rest = &text[i + 1..];
    let word_start = before.is_empty() || before.ends_with(char::is_whitespace);
    (word_start && !rest.contains(char::is_whitespace)).then(|| (i, rest.to_owned()))
}

impl Search {
    /// The words to search: the text without the "@word" being typed (a person is chosen, not searched).
    pub fn words(&self) -> &str {
        let text = match at_token(&self.text) {
            Some((i, _)) => &self.text[..i],
            None => &self.text,
        };
        text.trim()
    }

    pub fn is_empty(&self) -> bool {
        self.words().is_empty() && self.people.is_empty()
    }

    /// Both ask the plugin the same thing.
    pub fn same_query(&self, o: &Search) -> bool {
        self.words() == o.words() && self.people == o.people
    }

    /// `{chuoi, nguoi?}` of `truy_van.tim`.
    pub fn to_json(&self) -> Value {
        let mut v = json!({ "chuoi": self.words() });
        if !self.people.is_empty() {
            v["nguoi"] = json!(self.people);
        }
        v
    }

    fn chip(&mut self, name: &str) {
        if !self.people.iter().any(|p| p == name) {
            self.people.push(name.to_owned());
        }
    }

    /// A person chosen in the "@" list: the "@word" leaves the text and a chip comes.
    pub fn add_person(&mut self, name: &str) {
        if let Some((i, _)) = at_token(&self.text) {
            self.text.truncate(i);
            self.text.truncate(self.text.trim_end().len());
        }
        self.chip(name);
    }

    /// A hint chosen: a code or a note is the text, a person is a chip.
    pub fn pick(&mut self, hint: &Hint) {
        if hint.kind.is_person() {
            self.text.clear();
            self.chip(&hint.value);
        } else {
            self.text.clone_from(&hint.value);
        }
    }

    /// Backspace in an empty box takes the last chip off. `false`: it is the input's own.
    pub fn backspace(&mut self) -> bool {
        self.text.is_empty() && self.people.pop().is_some()
    }
}

/// What a run adds to the query of the view: the tags picked and the search.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Extra {
    pub tag: Vec<String>,
    pub search: Search,
}

/// [`run_stdin`] with `tag` and `tim`; each is left out when there is nothing to say.
pub fn run_stdin_with(source: &str, view: &str, over: Option<&Query>, extra: &Extra) -> Value {
    let mut v = run_stdin(source, view, over);
    let tag: Vec<&String> = extra.tag.iter().filter(|t| *t != ALL_TAG).collect();
    if !tag.is_empty() {
        v["truy_van"]["tag"] = json!(tag);
    }
    if !extra.search.is_empty() {
        v["truy_van"]["tim"] = extra.search.to_json();
    }
    v
}

/// Why a tag cannot be made from the Filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateErr {
    Empty,
    Many,
}

/// What `tab tag` is asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagOp {
    List,
    Count {
        view: String,
    },
    Create {
        name: String,
        color: String,
        filter: Query,
    },
    Edit {
        name: String,
        new_name: Option<String>,
        color: Option<String>,
    },
    Hide {
        name: String,
    },
    Restore,
    Order(Vec<String>),
}

impl TagOp {
    pub fn stdin(&self, source: &str) -> Value {
        let mut v = json!({ "inputs": { "nguon": source } });
        match self {
            TagOp::List => v["thao_tac"] = json!("ds"),
            TagOp::Count { view } => {
                v["thao_tac"] = json!("dem");
                v["che_do_xem"] = json!(view);
            }
            TagOp::Create {
                name,
                color,
                filter,
            } => {
                v["thao_tac"] = json!("tao");
                v["ten"] = json!(name);
                v["mau"] = json!(color);
                v["loc"] = filter.to_json()["loc"].clone();
            }
            TagOp::Edit {
                name,
                new_name,
                color,
            } => {
                v["thao_tac"] = json!("sua");
                v["ten"] = json!(name);
                if let Some(n) = new_name {
                    v["ten_moi"] = json!(n);
                }
                if let Some(c) = color {
                    v["mau"] = json!(c);
                }
            }
            TagOp::Hide { name } => {
                v["thao_tac"] = json!("an");
                v["ten"] = json!(name);
            }
            TagOp::Restore => v["thao_tac"] = json!("khoi-phuc"),
            TagOp::Order(names) => {
                v["thao_tac"] = json!("thu-tu");
                v["ten"] = json!(names);
            }
        }
        v
    }
}

fn same_set(a: &[String], b: &[String]) -> bool {
    a.iter().all(|x| b.contains(x)) && b.iter().all(|x| a.contains(x))
}

impl Tags {
    pub fn get(&self, name: &str) -> Option<&Tag> {
        self.tags.iter().find(|t| t.name == name)
    }

    /// The names after a click on `name`: several tags of one column together (OR), a tag of another
    /// column or a relative date alone, "Tất cả" (or the last tag off) none.
    pub fn toggle(&self, picked: &[String], name: &str) -> Vec<String> {
        let Some(tag) = self.get(name).filter(|t| t.filter.is_some()) else {
            return vec![];
        };
        if picked.iter().any(|p| p == name) {
            return picked.iter().filter(|p| *p != name).cloned().collect();
        }
        let values = |t: &Tag| matches!(t.filter, Some(Filter::Values(_)));
        let joins = picked
            .iter()
            .filter_map(|p| self.get(p))
            .all(|p| p.col == tag.col && values(p) && values(tag));
        let mut out = if joins { picked.to_vec() } else { vec![] };
        out.push(name.to_owned());
        out
    }

    /// The column and filter the picked tags stand for: the values of all of them, or one relative date.
    pub fn filter_of(&self, picked: &[String]) -> Option<(String, Filter)> {
        let mut tags = picked.iter().filter_map(|p| self.get(p));
        let first = tags.next()?;
        let Some(Filter::Values(v)) = &first.filter else {
            return Some((first.col.clone(), first.filter.clone()?));
        };
        let mut all = v.clone();
        for t in tags.filter(|t| t.col == first.col) {
            if let Some(Filter::Values(more)) = &t.filter {
                for x in more {
                    if !all.contains(x) {
                        all.push(x.clone());
                    }
                }
            }
        }
        Some((first.col.clone(), Filter::Values(all)))
    }

    /// `q` with the ticks of the tags `old` taken off and those of `new` put in.
    pub fn apply(&self, q: &Query, old: &[String], new: &[String]) -> Query {
        let mut q = q.clone();
        if let Some((col, _)) = self.filter_of(old) {
            q.filter.remove(&col);
        }
        if let Some((col, f)) = self.filter_of(new) {
            q.filter.insert(col, f);
        }
        q
    }

    /// The Filters of `q` are what the picked tags say, no more and no less.
    pub fn still(&self, picked: &[String], q: &Query) -> bool {
        let Some((col, f)) = self.filter_of(picked) else {
            return picked.is_empty();
        };
        match (q.filter.get(&col), f) {
            (Some(Filter::Values(have)), Filter::Values(want)) => same_set(have, &want),
            (Some(have), want) => *have == want,
            (None, _) => false,
        }
    }

    /// The tags whose values the Filters of `q` tick, all in one column.
    pub fn spelled(&self, q: &Query) -> Vec<String> {
        let inside = |t: &Tag| match (&t.filter, q.filter.get(&t.col)) {
            (Some(Filter::Values(v)), Some(Filter::Values(have))) => {
                !v.is_empty() && v.iter().all(|x| have.contains(x))
            }
            (Some(f), Some(have)) => f == have,
            _ => false,
        };
        let found: Vec<&Tag> = self.tags.iter().filter(|t| inside(t)).collect();
        let Some(first) = found.first() else {
            return vec![];
        };
        let rel = matches!(first.filter, Some(Filter::Rel(_)));
        (found.iter())
            .filter(|t| t.col == first.col && (!rel || t.name == first.name))
            .filter(|t| rel || matches!(t.filter, Some(Filter::Values(_))))
            .map(|t| t.name.clone())
            .collect()
    }

    /// The tags the row shows as picked: those the Filters spell out exactly.
    pub fn selected(&self, q: &Query) -> Vec<String> {
        let s = self.spelled(q);
        if self.still(&s, q) { s } else { vec![] }
    }

    /// A new tag takes the ticks of one column of Filters (item 10.7).
    pub fn createable(&self, q: &Query) -> Result<(), CreateErr> {
        match q.filter.len() {
            0 => Err(CreateErr::Empty),
            1 => Ok(()),
            _ => Err(CreateErr::Many),
        }
    }
}

/// `names` after `moved` is dropped on `onto`: in front of it when it came from the right, behind it when it
/// came from the left (so a step right works). "Tất cả" stays first (a drop on it lands after it).
pub fn reorder(names: &[String], moved: &str, onto: &str) -> Vec<String> {
    let from = names.iter().position(|n| n == moved);
    let to = names.iter().position(|n| n == onto);
    let (Some(from), Some(to)) = (from, to) else {
        return names.to_vec();
    };
    if moved == ALL_TAG || moved == onto {
        return names.to_vec();
    }
    let mut out: Vec<String> = names.iter().filter(|n| *n != moved).cloned().collect();
    let at = out.iter().position(|n| n == onto).unwrap_or(0);
    out.insert(
        if from < to || onto == ALL_TAG {
            at + 1
        } else {
            at
        },
        moved.to_owned(),
    );
    out
}

/// What the plugin said about a search (`tim` of the answer of the tab).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TimInfo {
    /// Orders that match.
    pub total: u64,
    /// More than the 500 first ranked orders match; only those are shown.
    pub cut: bool,
    /// The store is not there yet: a temporary search by SharePoint (codes and notes only).
    pub temp: bool,
    /// The store is being built.
    pub loading: bool,
}

/// A line to show under the search box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimNote {
    /// "Có N đơn khớp, chỉ hiện 500…"
    Cut(u64),
    /// "Đang lập chỉ mục: chưa tìm được theo tên người"
    Indexing,
    /// A temporary search finds no person: a search by chips alone shows nothing.
    TempPeople,
}

impl TimInfo {
    pub fn from_json(v: &Value) -> Option<Self> {
        let o = v.as_object()?;
        let flag = |k: &str| o.get(k).and_then(Value::as_bool) == Some(true);
        Some(Self {
            total: o.get("tong").and_then(Value::as_u64).unwrap_or(0),
            cut: flag("bi_cat"),
            temp: flag("tam"),
            loading: flag("dang_lap"),
        })
    }

    /// The notes for this answer; `people` says the search has chips.
    pub fn notes(&self, people: bool) -> Vec<TimNote> {
        let mut v = Vec::new();
        if self.cut {
            v.push(TimNote::Cut(self.total));
        }
        if self.loading {
            v.push(TimNote::Indexing);
        }
        if self.temp && people {
            v.push(TimNote::TempPeople);
        }
        v
    }
}
