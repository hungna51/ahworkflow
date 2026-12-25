//! Description diagrams: documents people draw or have drawn, one file each in
//! `AHWorkflow/mo-ta`. Nothing runs them, and an AI that reads them reads a reference, not
//! an instruction.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{hash, plain_name};
use crate::store::write_atomic;

const VERSION: u32 = 1;
const OLD_DIR: &str = "cu";
pub const WIDTH: i32 = 230;
const GAP_X: i32 = 80;
const GAP_Y: i32 = 120;
const MARGIN: i32 = 20;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Step,
    Choice,
    /// Data or a file.
    Data,
    Idea,
    Note,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Block {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub note: String,
    pub x: i32,
    pub y: i32,
    /// The smaller diagram it opens.
    pub child: Option<String>,
}

impl Block {
    pub fn height(&self) -> i32 {
        if self.note.trim().is_empty() { 42 } else { 62 }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Arrow {
    pub from: String,
    pub to: String,
    pub words: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFile {
    pub path: PathBuf,
    /// The text when it was read.
    pub hash: String,
}

/// Where a diagram was drawn from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    pub words: String,
    pub files: Vec<SourceFile>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Doc {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub group: String,
    /// The article beside the diagram.
    pub text: String,
    pub source: Source,
    pub blocks: Vec<Block>,
    pub arrows: Vec<Arrow>,
}

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("mo-ta")
}

/// Every diagram, by group and name, and what is wrong with the files that cannot be read.
pub fn list(data_dir: &Path) -> (Vec<Doc>, Vec<String>) {
    let (mut docs, mut bad) = (Vec::new(), Vec::new());
    let files = match fs::read_dir(dir(data_dir)) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (docs, bad),
        Err(e) => return (docs, vec![format!("{}: {e}", dir(data_dir).display())]),
    };
    for path in files.flatten().map(|f| f.path()) {
        if path.extension().is_none_or(|e| e != "json") || !path.is_file() {
            continue;
        }
        match read(&path) {
            Ok(d) => docs.push(d),
            Err(e) => bad.push(e),
        }
    }
    let key = |d: &Doc| (d.group.to_lowercase(), d.name.to_lowercase(), d.id.clone());
    docs.sort_by_key(key);
    bad.sort();
    (docs, bad)
}

/// The ids of the diagrams that were taken away and still have a kept state.
pub fn removed(data_dir: &Path) -> Vec<String> {
    let ids: BTreeSet<String> = (fs::read_dir(dir(data_dir).join(OLD_DIR)).into_iter())
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|n| Some(n.split_once('.')?.0.to_owned()))
        .filter(|id| plain_name(id) && !dir(data_dir).join(format!("{id}.json")).exists())
        .collect();
    ids.into_iter().collect()
}

fn read(path: &Path) -> Result<Doc, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let doc: Doc =
        serde_json::from_slice(&bytes).map_err(|e| format!("{} bị hỏng: {e}", path.display()))?;
    doc.check()?;
    if path.file_stem().and_then(|s| s.to_str()) != Some(doc.id.as_str())
        && path.parent().and_then(Path::file_name) != Some(OLD_DIR.as_ref())
    {
        return Err(format!("{}: mã sơ đồ không khớp tên tệp", path.display()));
    }
    Ok(doc)
}

impl Doc {
    pub fn new(id: &str, name: &str, group: &str) -> Self {
        Self {
            version: VERSION,
            id: id.into(),
            name: name.into(),
            group: group.into(),
            ..Self::default()
        }
    }

    pub fn block(&self, id: &str) -> Option<&Block> {
        self.blocks.iter().find(|b| b.id == id)
    }

    pub fn check(&self) -> Result<(), String> {
        if self.version > VERSION {
            return Err(format!(
                "Sơ đồ \"{}\" do bản AHW mới hơn ghi. Cập nhật AHW.",
                self.name
            ));
        }
        if !plain_name(&self.id) {
            return Err(format!("Sơ đồ \"{}\" có mã không hợp lệ.", self.name));
        }
        if self.name.trim().is_empty() {
            return Err("Sơ đồ chưa có tên.".into());
        }
        let mut ids = BTreeSet::new();
        if let Some(b) = (self.blocks.iter()).find(|b| b.id.is_empty() || !ids.insert(&b.id)) {
            return Err(format!("Ô \"{}\" thiếu mã hoặc trùng mã.", b.title));
        }
        if (self.arrows.iter()).any(|a| !ids.contains(&a.from) || !ids.contains(&a.to)) {
            return Err(format!(
                "Sơ đồ \"{}\" có mũi tên nối tới ô không có.",
                self.name
            ));
        }
        Ok(())
    }

    pub fn load(data_dir: &Path, id: &str) -> Result<Self, String> {
        if !plain_name(id) {
            return Err("Mã sơ đồ không hợp lệ.".into());
        }
        read(&dir(data_dir).join(format!("{id}.json")))
    }

    /// Saves this over `before`, the document as it was opened; `None` for a new one. The file
    /// of now is kept as `stamp`. One that changed since is not written over.
    pub fn save(&self, data_dir: &Path, before: Option<&Self>, stamp: &str) -> Result<(), String> {
        self.check()?;
        let path = dir(data_dir).join(format!("{}.json", self.id));
        if path.exists() {
            let now = Self::load(data_dir, &self.id)?;
            if before != Some(&now) {
                return Err("Sơ đồ vừa được sửa ở nơi khác. Chưa ghi gì.".into());
            }
            now.keep(data_dir, stamp)?;
        } else if before.is_some() {
            return Err("Sơ đồ không còn trên máy. Chưa ghi gì.".into());
        }
        self.write(&path)
    }

    fn write(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_atomic(path, &bytes).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn keep(&self, data_dir: &Path, stamp: &str) -> Result<(), String> {
        if !plain_name(stamp) {
            return Err("Giờ lưu không hợp lệ.".into());
        }
        self.write(&(dir(data_dir).join(OLD_DIR)).join(format!("{}.{stamp}.json", self.id)))
    }

    /// Takes the document out of the list; its last state stays among the kept ones.
    pub fn remove(data_dir: &Path, id: &str, stamp: &str) -> Result<(), String> {
        Self::load(data_dir, id)?.keep(data_dir, stamp)?;
        let path = dir(data_dir).join(format!("{id}.json"));
        fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The stamps of the kept states, newest first.
    pub fn kept(data_dir: &Path, id: &str) -> Vec<String> {
        let mut all: Vec<String> = fs::read_dir(dir(data_dir).join(OLD_DIR))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter_map(|n| {
                let stamp = n.strip_prefix(id)?.strip_prefix('.')?;
                Some(stamp.strip_suffix(".json")?.to_owned())
            })
            .filter(|s| plain_name(s))
            .collect();
        all.sort_unstable_by(|a, b| b.cmp(a));
        all
    }

    pub fn load_kept(data_dir: &Path, id: &str, stamp: &str) -> Result<Self, String> {
        if !plain_name(id) || !plain_name(stamp) {
            return Err("Mã sơ đồ không hợp lệ.".into());
        }
        read(&(dir(data_dir).join(OLD_DIR)).join(format!("{id}.{stamp}.json")))
    }

    /// A file it was drawn from changed, or is gone.
    pub fn stale(&self) -> bool {
        (self.source.files.iter()).any(|f| {
            fs::read(&f.path).map_or(true, |b| hash(&String::from_utf8_lossy(&b)) != f.hash)
        })
    }

    /// Takes a block away with its arrows.
    pub fn drop_block(&mut self, id: &str) {
        self.blocks.retain(|b| b.id != id);
        self.arrows.retain(|a| a.from != id && a.to != id);
    }

    /// An id no block has.
    pub fn free_id(&self) -> String {
        (1..)
            .map(|n| format!("k{n}"))
            .find(|id| self.block(id).is_none())
            .unwrap_or_default()
    }

    /// Lays the blocks out in rows along the arrows. An arrow that goes back does not count.
    pub fn arrange(&mut self) {
        let index: BTreeMap<&str, usize> = (self.blocks.iter().enumerate())
            .map(|(i, b)| (b.id.as_str(), i))
            .collect();
        let edges: Vec<(usize, usize)> = (self.arrows.iter())
            .filter_map(|a| Some((*index.get(a.from.as_str())?, *index.get(a.to.as_str())?)))
            // In reading order: what points to an earlier block goes back.
            .filter(|(from, to)| from < to)
            .collect();
        let mut row = vec![0; self.blocks.len()];
        for i in 0..self.blocks.len() {
            for (_, to) in edges.iter().filter(|(from, _)| *from == i) {
                row[*to] = row[*to].max(row[i] + 1);
            }
        }
        let rows = row.iter().max().map_or(0, |m| m + 1);
        let widest = (0..rows)
            .map(|r| row.iter().filter(|x| **x == r).count())
            .max()
            .unwrap_or(0);
        let step = WIDTH + GAP_X;
        for r in 0..rows {
            let here: Vec<usize> = (0..row.len()).filter(|i| row[*i] == r).collect();
            let start = (widest - here.len()) as i32 * step / 2;
            for (n, i) in here.into_iter().enumerate() {
                self.blocks[i].x = MARGIN + start + n as i32 * step;
                self.blocks[i].y = MARGIN + r * GAP_Y;
            }
        }
    }

    /// The width and height that hold every block.
    pub fn size(&self) -> (i32, i32) {
        let right = self.blocks.iter().map(|b| b.x + WIDTH).max().unwrap_or(0);
        let low = self
            .blocks
            .iter()
            .map(|b| b.y + b.height())
            .max()
            .unwrap_or(0);
        (right + MARGIN, low + MARGIN)
    }

    /// The diagram as a picture of its own, on white.
    pub fn svg(&self) -> String {
        let (w, h) = self.size();
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" \
             height=\"{h}\" font-family=\"Segoe UI, sans-serif\"><defs><marker id=\"m\" \
             viewBox=\"0 0 8 8\" refX=\"7\" refY=\"4\" markerWidth=\"7\" markerHeight=\"7\" \
             orient=\"auto\"><path d=\"M0 0L8 4L0 8z\" fill=\"#64748b\"/></marker></defs>\
             <rect width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>"
        );
        for a in &self.arrows {
            let (Some(from), Some(to)) = (self.block(&a.from), self.block(&a.to)) else {
                continue;
            };
            let (d, x, y) = wire(from, to);
            out += &format!(
                "<path d=\"{d}\" fill=\"none\" stroke=\"#64748b\" stroke-width=\"1.5\" \
                 marker-end=\"url(#m)\"/>"
            );
            if !a.words.trim().is_empty() {
                out += &format!(
                    "<text x=\"{x}\" y=\"{y}\" text-anchor=\"middle\" font-size=\"12\" \
                     fill=\"#334155\" stroke=\"#ffffff\" stroke-width=\"4\" \
                     paint-order=\"stroke\">{}</text>",
                    escape(a.words.trim())
                );
            }
        }
        for b in &self.blocks {
            let (x, y, h) = (b.x, b.y, b.height());
            let dash = if b.kind == Kind::Note {
                " stroke-dasharray=\"5 4\""
            } else {
                ""
            };
            out += &format!(
                "<rect x=\"{x}\" y=\"{y}\" width=\"{WIDTH}\" height=\"{h}\" rx=\"8\" \
                 fill=\"#f8fafc\" stroke=\"#cbd5e1\"{dash}/><circle cx=\"{}\" cy=\"{}\" r=\"4\" \
                 fill=\"{}\"/><text x=\"{}\" y=\"{}\" font-size=\"13\" font-weight=\"600\" \
                 fill=\"#0f172a\">{}</text>",
                x + 16,
                y + 21,
                color(b.kind),
                x + 28,
                y + 26,
                escape(&cut(&b.title, 28)),
            );
            if !b.note.trim().is_empty() {
                out += &format!(
                    "<text x=\"{}\" y=\"{}\" font-size=\"11\" fill=\"#475569\">{}</text>",
                    x + 28,
                    y + 46,
                    escape(&cut(&b.note, 36))
                );
            }
        }
        out + "</svg>"
    }

    /// A page that opens anywhere, with no other file.
    pub fn html(&self) -> String {
        let text: String = (self.text.split("\n\n").filter(|p| !p.trim().is_empty()))
            .map(|p| format!("<p>{}</p>", escape(p.trim()).replace('\n', "<br>")))
            .collect();
        let source = match self.source.words.trim() {
            "" => String::new(),
            s => format!("<p class=\"n\">Nguồn: {}</p>", escape(s)),
        };
        let name = escape(&self.name);
        format!(
            "<!doctype html><html lang=\"vi\"><meta charset=\"utf-8\"><meta name=\"viewport\" \
             content=\"width=device-width\"><title>{name}</title><style>body{{font:15px/1.6 \
             \"Segoe UI\",sans-serif;color:#0f172a;margin:32px auto;max-width:960px;padding:0 \
             16px}}svg{{max-width:100%;height:auto}}.n{{color:#475569}}</style><h1>{name}</h1>\
             {text}{}{source}</html>\n",
            self.svg()
        )
    }
}

/// The curve between two blocks, and where its words go.
pub fn wire(from: &Block, to: &Block) -> (String, i32, i32) {
    let half = WIDTH / 2;
    if to.y >= from.y + from.height() {
        let (x1, y1) = (from.x + half, from.y + from.height());
        let (x2, y2) = (to.x + half, to.y);
        let bend = ((y2 - y1) / 2).max(20);
        let d = format!("M{x1} {y1}C{x1} {} {x2} {} {x2} {y2}", y1 + bend, y2 - bend);
        return (d, i32::midpoint(x1, x2), i32::midpoint(y1, y2) + 4);
    }
    // Beside it or back up: out of one side and into the same or the facing one.
    let right = to.x >= from.x + WIDTH || (to.x - from.x).abs() < WIDTH;
    let facing = (to.x - from.x).abs() >= WIDTH;
    let x1 = if right { from.x + WIDTH } else { from.x };
    let x2 = if right == facing { to.x } else { to.x + WIDTH };
    let (y1, y2) = (from.y + from.height() / 2, to.y + to.height() / 2);
    if facing && to.y + to.height() < from.y {
        // Round the outside, so a way back does not cross the blocks between.
        let x2 = if right { to.x + WIDTH - 30 } else { to.x + 30 };
        let d = format!("M{x1} {y1}H{x2}V{}", to.y + to.height());
        let half_words = if right { -40 } else { 40 };
        return (d, x2 + half_words, y1 - 8);
    }
    let out = if right { 60 } else { -60 };
    let back = if facing { -out } else { out };
    let d = format!("M{x1} {y1}C{} {y1} {} {y2} {x2} {y2}", x1 + out, x2 + back);
    let x = i32::midpoint(x1, x2) + if facing { 0 } else { out * 3 / 4 };
    (d, x, i32::midpoint(y1, y2) + 4)
}

fn color(kind: Kind) -> &'static str {
    match kind {
        Kind::Step => "#2563eb",
        Kind::Choice => "#ca8a04",
        Kind::Data => "#0d9488",
        Kind::Idea => "#7c3aed",
        Kind::Note => "#64748b",
    }
}

fn cut(text: &str, most: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(most - 1).collect();
    out.push('…');
    out
}

fn escape(text: &str) -> String {
    (text.replace('&', "&amp;").replace('<', "&lt;"))
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
