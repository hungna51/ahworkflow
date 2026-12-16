//! Read-only access to a folder for the Files pane: a path check that never
//! leaves the root, and a directory listing. See
//! `docs/specs/G5-khung-plugin-tro-ly/g5c-plan.md` sections 2 and 3.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Most entries `list_dir` returns; the rest are only counted.
pub const MAX_ENTRIES: usize = 500;

#[derive(Debug, thiserror::Error)]
pub enum FilesError {
    /// `..`, a drive, an absolute path, or a link that resolves outside the root.
    #[error("`{0}` is outside the folder")]
    Outside(String),
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{0} is not a folder")]
    NotDir(PathBuf),
}

/// `rel` inside `root`, resolved. Refuses `..`, absolute paths and drives at once, and a
/// path that a link (symlink or junction) carries out of `root`. `rel` empty is the root.
pub fn safe_path(root: &Path, rel: &Path) -> Result<PathBuf, FilesError> {
    let outside = || FilesError::Outside(rel.display().to_string());
    if rel
        .components()
        .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err(outside());
    }
    let io = |path: &Path| {
        let path = path.to_owned();
        move |source| FilesError::Io { path, source }
    };
    let root = root.canonicalize().map_err(io(root))?;
    let full = root.join(rel);
    let full = full.canonicalize().map_err(io(&full))?;
    if full.starts_with(&root) {
        Ok(full)
    } else {
        Err(outside())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Dir,
    File,
    /// A link that resolves outside the root; it cannot be opened.
    OutsideLink,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    /// Milliseconds since the Unix epoch.
    pub modified_ms: Option<u64>,
    /// Why this entry alone could not be read; the rest of the listing is not affected.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// Entries past [`MAX_ENTRIES`] that are not in `entries`.
    pub more: usize,
}

/// The entries of the folder `rel` under `root`: folders first, then files, each group by
/// name without regard to case, at most [`MAX_ENTRIES`]. Reads that folder only, not the
/// folders inside it.
pub fn list_dir(root: &Path, rel: &Path) -> Result<Listing, FilesError> {
    let dir = safe_path(root, rel)?;
    if !dir.is_dir() {
        return Err(FilesError::NotDir(dir));
    }
    let root = root.canonicalize().map_err(|source| FilesError::Io {
        path: root.to_owned(),
        source,
    })?;
    let read = fs::read_dir(&dir).map_err(|source| FilesError::Io {
        path: dir.clone(),
        source,
    })?;
    let mut entries: Vec<Entry> = read
        .map(|e| match e {
            Ok(e) => entry(
                &root,
                &e.path(),
                e.file_name().to_string_lossy().into_owned(),
            ),
            Err(err) => Entry {
                name: String::new(),
                kind: Kind::File,
                size: 0,
                modified_ms: None,
                error: Some(err.to_string()),
            },
        })
        .collect();
    entries.sort_by_cached_key(|e| (e.kind != Kind::Dir, e.name.to_lowercase()));
    let more = entries.len().saturating_sub(MAX_ENTRIES);
    entries.truncate(MAX_ENTRIES);
    Ok(Listing { entries, more })
}

fn entry(root: &Path, path: &Path, name: String) -> Entry {
    let mut e = Entry {
        name,
        kind: Kind::File,
        size: 0,
        modified_ms: None,
        error: None,
    };
    match path.canonicalize() {
        Ok(real) if !real.starts_with(root) => e.kind = Kind::OutsideLink,
        Ok(_) => {}
        Err(err) => {
            e.error = Some(err.to_string());
            return e;
        }
    }
    if e.kind == Kind::OutsideLink {
        return e;
    }
    match fs::metadata(path) {
        Ok(m) => {
            if m.is_dir() {
                e.kind = Kind::Dir;
            } else {
                e.size = m.len();
            }
            e.modified_ms = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64);
        }
        Err(err) => e.error = Some(err.to_string()),
    }
    e
}

/// Most bytes of a file the preview reads; more is cut and reported.
pub const PREVIEW_BYTES: usize = 1 << 20;
/// First rows and columns of a table the preview keeps.
pub const CSV_ROWS: usize = 200;
pub const CSV_COLS: usize = 50;

/// What a file is, from its extension, or (no known extension) from its first 4 KB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Text,
    Json,
    Csv,
    /// The MIME type, e.g. `image/png`.
    Image(&'static str),
    Binary,
    /// A format with no preview here (DXF, PDF, programs, archives): open it outside.
    Other,
}

/// The class an extension settles; `None` when the first bytes must decide.
fn class_by_name(name: &str) -> Option<Class> {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase())?;
    Some(match ext.as_str() {
        "txt" | "md" | "toml" | "jsonl" | "log" | "yaml" | "yml" | "xml" | "ini" | "py" | "rs" => {
            Class::Text
        }
        "json" => Class::Json,
        "csv" => Class::Csv,
        "png" => Class::Image("image/png"),
        "jpg" | "jpeg" => Class::Image("image/jpeg"),
        "gif" => Class::Image("image/gif"),
        "webp" => Class::Image("image/webp"),
        "dxf" | "dwg" | "pdf" | "exe" | "dll" | "zip" | "7z" | "rar" | "docx" | "xlsx" | "pptx" => {
            Class::Other
        }
        _ => return None,
    })
}

/// `name` decides the class by its extension; with no known extension, a NUL in the first 4 KB
/// of `head` makes it binary and anything else text.
pub fn classify(name: &str, head: &[u8]) -> Class {
    class_by_name(name).unwrap_or(if head.iter().take(4096).any(|&b| b == 0) {
        Class::Binary
    } else {
        Class::Text
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    Text(String),
    /// Formatted JSON, keys in file order.
    Json(String),
    Table {
        rows: Vec<Vec<String>>,
        /// Rows past [`CSV_ROWS`] that are not in `rows`.
        more_rows: usize,
    },
    /// A `data:image/...;base64,...` URL.
    Image(String),
    /// An image over [`PREVIEW_BYTES`]; open it outside.
    ImageTooBig {
        bytes: u64,
    },
    Binary,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub name: String,
    pub size: u64,
    pub modified_ms: Option<u64>,
    pub class: Class,
    pub body: Body,
    /// The file was longer than [`PREVIEW_BYTES`] and only the start is shown.
    pub truncated: bool,
    /// The text had bytes that are not UTF-8; they show as `�`.
    pub bad_utf8: bool,
    /// Set for JSON that does not parse: shown as text, with the reason.
    pub json_error: Option<String>,
}

/// Read-only preview of the file `rel` under `root` (never leaves the root).
pub fn read_preview(root: &Path, rel: &Path) -> Result<Preview, FilesError> {
    use std::io::Read;
    let path = safe_path(root, rel)?;
    let io = |source| FilesError::Io {
        path: path.clone(),
        source,
    };
    let meta = fs::metadata(&path).map_err(io)?;
    if meta.is_dir() {
        return Err(FilesError::NotDir(path));
    }
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let known = class_by_name(&name);
    // A format with no preview is not opened at all.
    let mut head = Vec::new();
    if known != Some(Class::Other) {
        fs::File::open(&path)
            .and_then(|f| f.take(PREVIEW_BYTES as u64 + 1).read_to_end(&mut head))
            .map_err(io)?;
    }
    let class = known.unwrap_or_else(|| classify(&name, &head));
    let mut p = Preview {
        modified_ms: meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64),
        name,
        size: meta.len(),
        class,
        body: Body::Other,
        truncated: head.len() > PREVIEW_BYTES,
        bad_utf8: false,
        json_error: None,
    };
    p.body = match class {
        Class::Other => Body::Other,
        Class::Binary => Body::Binary,
        Class::Image(_) if meta.len() > PREVIEW_BYTES as u64 => {
            p.truncated = false;
            Body::ImageTooBig { bytes: meta.len() }
        }
        Class::Image(mime) => {
            p.truncated = false;
            Body::Image(format!("data:{mime};base64,{}", base64(&head)))
        }
        Class::Text | Class::Json | Class::Csv => {
            head.truncate(PREVIEW_BYTES);
            let text = utf8(&head, p.truncated, &mut p.bad_utf8);
            match class {
                Class::Json => match json_pretty(&text) {
                    Ok(pretty) => Body::Json(pretty),
                    Err(why) => {
                        p.json_error = Some(why);
                        Body::Text(text)
                    }
                },
                Class::Csv => {
                    let (rows, more_rows) = parse_csv(&text);
                    Body::Table { rows, more_rows }
                }
                _ => Body::Text(text),
            }
        }
    };
    Ok(p)
}

/// `bytes` as text; a cut in the middle of a character is dropped, other bad bytes become `�`.
fn utf8(bytes: &[u8], cut: bool, bad: &mut bool) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(e) if cut && e.error_len().is_none() => {
            String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned()
        }
        Err(_) => {
            *bad = true;
            String::from_utf8_lossy(bytes).into_owned()
        }
    }
}

/// `src` laid out with 2-space indents, keys and everything else in file order.
/// `Err` carries serde's reason when `src` is not JSON.
fn json_pretty(src: &str) -> Result<String, String> {
    serde_json::from_str::<serde::de::IgnoredAny>(src).map_err(|e| e.to_string())?;
    let chars: Vec<char> = src.chars().collect();
    let (mut out, mut depth, mut in_str, mut esc) = (String::new(), 0usize, false, false);
    let nl = |out: &mut String, depth: usize| {
        out.push('\n');
        out.push_str(&"  ".repeat(depth));
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        if in_str {
            out.push(c);
            match (esc, c) {
                (true, _) => esc = false,
                (false, '\\') => esc = true,
                (false, '"') => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                out.push(c);
            }
            '{' | '[' => {
                out.push(c);
                let next = chars[i..]
                    .iter()
                    .position(|c| !c.is_whitespace())
                    .map(|n| i + n);
                match next.map(|n| chars[n]) {
                    Some(close @ ('}' | ']')) => {
                        out.push(close);
                        i = next.unwrap_or(i) + 1;
                    }
                    _ => {
                        depth += 1;
                        nl(&mut out, depth);
                    }
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                nl(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(c);
                nl(&mut out, depth);
            }
            ':' => out.push_str(": "),
            c if c.is_whitespace() => {}
            c => out.push(c),
        }
    }
    Ok(out)
}

/// RFC 4180 rows: quoted cells may hold commas, doubled quotes and line breaks.
/// Keeps [`CSV_ROWS`] rows of at most [`CSV_COLS`] cells; the second value counts the rows left out.
/// Rows of any length are fine; none is padded or refused.
fn parse_csv(text: &str) -> (Vec<Vec<String>>, usize) {
    let (mut rows, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let (mut quoted, mut seen, mut skipped) = (false, false, 0usize);
    let mut end_row = |row: &mut Vec<String>, rows: &mut Vec<Vec<String>>| {
        let mut r = std::mem::take(row);
        if rows.len() < CSV_ROWS {
            r.truncate(CSV_COLS);
            rows.push(r);
        } else {
            skipped += 1;
        }
    };
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        seen = true;
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, c) => cell.push(c),
            (false, '"') => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut cell)),
            (false, '\r') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut cell));
                end_row(&mut row, &mut rows);
                seen = false;
            }
            (false, c) => cell.push(c),
        }
    }
    if seen || !cell.is_empty() {
        row.push(cell);
        end_row(&mut row, &mut rows);
    }
    (rows, skipped)
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

// shortcut: hand-written base64 (about 15 lines) instead of a crate; the preview uses it up to
// 1 MB and a plugin tab for the images of one screen, up to 30 MB.
pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for k in 0..4 {
            if k <= chunk.len() {
                out.push(B64[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}
