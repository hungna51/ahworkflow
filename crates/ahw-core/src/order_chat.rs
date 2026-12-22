//! G16 A8 (items 21 to 23): the data of the chat column of the order window. The plugin's `chat-doc`,
//! `chat-thanh-vien` answers, the reactions, the `@` text and the files waiting to be sent. The window
//! (`ahw-app`, `order_chat.rs`) runs the commands and draws.

use std::path::PathBuf;

use chrono::{Datelike, NaiveDate, NaiveDateTime, Weekday};
use serde_json::Value;

use crate::order_window::too_big;

/// Files in one message (item 23.4).
pub const MAX_FILES: usize = 10;
/// People the `@` list shows (item 22).
pub const MAX_MEMBERS: usize = 5;
/// The reactions the picker can show as "recent" (item 21.5).
pub const RECENT: usize = 7;
/// Teams' own six (M19 is not checked: the plugin only lets these be set).
pub const DEFAULT_KINDS: [&str; 6] = ["like", "heart", "laugh", "surprised", "sad", "angry"];

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Chat {
    /// Reactions the picker offers (`bo_cam_xuc`).
    pub kinds: Vec<String>,
    /// 0, 1 or 2 threads of the order.
    pub threads: Vec<Thread>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Thread {
    pub id: String,
    /// Optional channel marker from `chat-doc` (`vung` / `ten_kenh` / `kenh`), e.g. `"VN"` / `"JP"`.
    pub channel: String,
    /// Display name of the Teams channel (`ten_kenh`), when returned by the plugin.
    pub channel_name: String,
    pub msgs: Vec<Msg>,
}

impl Chat {
    /// Adds an empty thread for each of VN / JP the order has none in, so that both tabs always show.
    pub fn with_both_tabs(mut self) -> Self {
        for code in ["VN", "JP"] {
            if !(self.threads.iter()).any(|t| channel_code(&t.channel) == Some(code)) {
                self.threads.push(Thread {
                    channel: code.to_owned(),
                    ..Thread::default()
                });
            }
        }
        sort_by_channel(&mut self.threads);
        self
    }
}

/// VN first, then JP, then the threads without a known channel in the order they came.
fn sort_by_channel(threads: &mut [Thread]) {
    threads.sort_by_key(|t| match channel_code(&t.channel) {
        Some("VN") => 0,
        Some("JP") => 1,
        _ => 2,
    });
}

/// Normalizes a raw channel label (`vung` / `ten_kenh` / `kenh`) to `"VN"` or `"JP"` when recognized.
pub fn channel_code(raw: &str) -> Option<&'static str> {
    let up = raw.trim().to_ascii_uppercase();
    if up == "JP" || up.ends_with("-JP") || raw.contains("受注") || raw.trim() == "注文書" {
        Some("JP")
    } else if up == "VN" || up.ends_with("-VN") || raw.contains("新規") || up.contains("OFT") {
        Some("VN")
    } else {
        None
    }
}

/// Display name of the Teams source channel for a recognized `kenh` marker.
pub fn channel_title(raw: &str) -> Option<&'static str> {
    match channel_code(raw) {
        Some("VN") => Some("注文書 - 新規"),
        Some("JP") => Some("OHTA-受注"),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Msg {
    pub id: String,
    pub who: String,
    pub mine: bool,
    pub at: Option<NaiveDateTime>,
    pub text: String,
    /// Names that were `@`-ed, without the `@`.
    pub mentions: Vec<String>,
    /// Pictures already downloaded by the plugin (paths on this machine).
    pub images: Vec<PathBuf>,
    pub files: Vec<ChatFile>,
    pub reactions: Vec<Reaction>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChatFile {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reaction {
    pub kind: String,
    pub n: u32,
    pub mine: bool,
    pub who: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    pub name: String,
    pub email: String,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn strings(v: &Value, key: &str) -> Vec<String> {
    (v.get(key).and_then(Value::as_array).into_iter().flatten())
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect()
}

fn msg(m: &Value) -> Msg {
    Msg {
        id: text(m, "id").to_owned(),
        who: text(m, "nguoi").to_owned(),
        mine: m.get("la_toi").and_then(Value::as_bool).unwrap_or(false),
        at: NaiveDateTime::parse_from_str(text(m, "luc"), "%Y-%m-%dT%H:%M:%S").ok(),
        text: text(m, "noi_dung").to_owned(),
        mentions: strings(m, "nhac"),
        images: strings(m, "anh").into_iter().map(PathBuf::from).collect(),
        files: (m.get("tep").and_then(Value::as_array).into_iter().flatten())
            .map(|f| ChatFile {
                name: text(f, "ten").to_owned(),
                url: text(f, "url").to_owned(),
            })
            .filter(|f| !f.name.is_empty())
            .collect(),
        reactions: (m
            .get("cam_xuc")
            .and_then(Value::as_array)
            .into_iter()
            .flatten())
        .map(|r| Reaction {
            kind: text(r, "loai").to_owned(),
            n: r.get("so").and_then(Value::as_u64).unwrap_or(1) as u32,
            mine: r.get("cua_toi").and_then(Value::as_bool).unwrap_or(false),
            who: strings(r, "nguoi"),
        })
        .filter(|r| !r.kind.is_empty() && r.n > 0)
        .collect(),
    }
}

/// The answer of `chat-doc`. Without `chuoi` the order has no thread yet (the first message makes one).
pub fn parse_chat(v: &Value) -> Result<Chat, String> {
    let list = v
        .get("chuoi")
        .and_then(Value::as_array)
        .ok_or("chat-doc: thiếu `chuoi`")?;
    let kinds = strings(v, "bo_cam_xuc");
    let mut threads: Vec<Thread> = list
        .iter()
        .take(2)
        .map(|c| {
            let ten_kenh = text(c, "ten_kenh");
            let vung = text(c, "vung");
            let kenh = text(c, "kenh");
            let channel = [vung, ten_kenh, kenh]
                .into_iter()
                .find(|s| channel_code(s).is_some())
                .unwrap_or_default()
                .to_owned();
            Thread {
                id: text(c, "id").to_owned(),
                channel,
                channel_name: ten_kenh.to_owned(),
                msgs: (c.get("tin").and_then(Value::as_array).into_iter().flatten())
                    .map(msg)
                    .collect(),
            }
        })
        .collect();
    sort_by_channel(&mut threads);
    Ok(Chat {
        kinds: if kinds.is_empty() {
            DEFAULT_KINDS.map(str::to_owned).to_vec()
        } else {
            kinds
        },
        threads,
    })
}

/// The answer of `chat-thanh-vien`, in the order Graph gave.
pub fn parse_members(v: &Value) -> Vec<Member> {
    (v.get("thanh_vien")
        .and_then(Value::as_array)
        .into_iter()
        .flatten())
    .map(|m| Member {
        name: text(m, "ten").to_owned(),
        email: text(m, "email").to_owned(),
    })
    .filter(|m| !m.name.is_empty())
    .collect()
}

impl Msg {
    /// A click on a reaction: puts mine on or takes it off, at once on screen. Gives whether it is on now.
    pub fn toggle(&mut self, kind: &str) -> bool {
        let Some(i) = self.reactions.iter().position(|r| r.kind == kind) else {
            self.reactions.push(Reaction {
                kind: kind.to_owned(),
                n: 1,
                mine: true,
                who: Vec::new(),
            });
            return true;
        };
        let r = &mut self.reactions[i];
        if r.mine {
            r.mine = false;
            r.n = r.n.saturating_sub(1);
            if r.n == 0 {
                self.reactions.remove(i);
            }
            false
        } else {
            r.mine = true;
            r.n += 1;
            true
        }
    }
}

/// The picture of a Graph reaction name; any other name is already an emoji.
pub fn emoji(kind: &str) -> &str {
    match kind {
        "like" => "👍",
        "heart" => "❤️",
        "laugh" => "😆",
        "surprised" => "😮",
        "sad" => "😢",
        "angry" => "😡",
        other => other,
    }
}

/// What the picker's search looks at: English and Vietnamese words of a reaction.
pub fn keywords(kind: &str) -> &'static str {
    match kind {
        "like" => "like thumb thích",
        "heart" => "heart love tim yêu",
        "laugh" => "laugh haha cười",
        "surprised" => "surprised wow ngạc nhiên",
        "sad" => "sad cry buồn khóc",
        "angry" => "angry mad giận",
        _ => "",
    }
}

/// "Thứ tư, 2 tháng 12": the line between two days (item 21.2).
pub fn day_label(d: NaiveDate) -> String {
    let wd = match d.weekday() {
        Weekday::Mon => "Thứ hai",
        Weekday::Tue => "Thứ ba",
        Weekday::Wed => "Thứ tư",
        Weekday::Thu => "Thứ năm",
        Weekday::Fri => "Thứ sáu",
        Weekday::Sat => "Thứ bảy",
        Weekday::Sun => "Chủ nhật",
    };
    format!("{wd}, {} tháng {}", d.day(), d.month())
}

/// What is typed after the last `@` that starts a word: the search of the member list (item 22).
/// `None` when no `@` is open (a line break or 30 letters closes it).
pub fn mention_query(typed: &str) -> Option<&str> {
    let at = typed.rfind('@')?;
    let before = typed[..at].chars().next_back();
    let rest = &typed[at + 1..];
    (before.is_none_or(char::is_whitespace) && !rest.contains('\n') && rest.chars().count() <= 30)
        .then_some(rest)
}

/// The open `@word` becomes "@Name ".
pub fn insert_mention(typed: &str, name: &str) -> String {
    let at = typed.rfind('@').unwrap_or(typed.len());
    format!("{}@{name} ", &typed[..at])
}

/// Backspace right after an inserted name takes the whole "@Name " away.
// shortcut: assumes the caret is at the end (the webview gives no caret to the app); true while typing.
pub fn drop_mention(typed: &str, names: &[String]) -> Option<String> {
    names.iter().find_map(|n| {
        typed
            .strip_suffix(&format!("@{n} "))
            .filter(|rest| rest.chars().next_back().is_none_or(char::is_whitespace))
            .map(str::to_owned)
    })
}

/// The members whose `@Name` is in the text, each once: the `tag` of `chat-gui`. The name must end there
/// ("@Lê C" is not in "@Lê Công").
pub fn tags_in(typed: &str, members: &[Member]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in members {
        let at = format!("@{}", m.name);
        let found = typed.match_indices(&at).any(|(i, _)| {
            typed[i + at.len()..]
                .chars()
                .next()
                .is_none_or(|c| !c.is_alphanumeric())
        });
        if found && !out.contains(&m.name) {
            out.push(m.name.clone());
        }
    }
    out
}

/// The text cut into runs; the `true` ones are names that were `@`-ed (the accent colour).
pub fn split_mentions(text: &str, names: &[String]) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let hit = names
            .iter()
            .filter(|n| !n.is_empty())
            .filter_map(|n| rest.find(n.as_str()).map(|i| (i, n.len())))
            .min_by_key(|&(i, len)| (i, std::cmp::Reverse(len)));
        let Some((i, len)) = hit else {
            out.push((rest.to_owned(), false));
            break;
        };
        if i > 0 {
            out.push((rest[..i].to_owned(), false));
        }
        out.push((rest[i..i + len].to_owned(), true));
        rest = &rest[i + len..];
    }
    out
}

/// A file waiting to be sent.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub name: String,
    pub size: u64,
    pub path: PathBuf,
}

/// Which of the new files can wait to be sent, given `have` already waiting, and what to tell about the rest
/// (item 23.4: at most 10 files, each at most 25 MB).
pub fn plan_files(have: usize, new: Vec<Pick>) -> (Vec<Pick>, Vec<String>) {
    let (mut keep, mut said) = (Vec::new(), Vec::new());
    let mut full = false;
    for p in new {
        if let Some(why) = too_big(&p.name, p.size) {
            said.push(why);
        } else if have + keep.len() >= MAX_FILES {
            full = true;
        } else {
            keep.push(p);
        }
    }
    if full {
        said.push(format!("Mỗi tin gửi tối đa {MAX_FILES} tệp."));
    }
    (keep, said)
}

/// A picture the thumbnail can show.
pub fn is_image(name: &str) -> bool {
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e).to_lowercase();
    matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp"
    )
}

/// The bytes of a base64 text (the web view hands over a pasted picture this way).
pub fn unbase64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tabs(v: &Value) -> Vec<(String, String)> {
        let c = parse_chat(v).unwrap().with_both_tabs();
        c.threads.into_iter().map(|t| (t.channel, t.id)).collect()
    }

    #[test]
    fn both_tabs_show_vn_first_and_the_missing_one_is_empty() {
        let tab = |c: &str, id: &str| (c.to_owned(), id.to_owned());
        assert_eq!(
            tabs(&json!({ "chuoi": [] })),
            [tab("VN", ""), tab("JP", "")]
        );
        assert_eq!(
            tabs(&json!({ "chuoi": [{ "id": "j", "vung": "JP" }] })),
            [tab("VN", ""), tab("JP", "j")]
        );
        assert_eq!(
            tabs(&json!({ "chuoi": [{ "id": "j", "vung": "JP" }, { "id": "v", "vung": "VN" }] })),
            [tab("VN", "v"), tab("JP", "j")]
        );
    }
}
