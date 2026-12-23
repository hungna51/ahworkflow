//! Loads the pictures of a question card (G19 13a). The model names a file or draws an SVG;
//! the file must lie in an allowed folder and be what its bytes say, and a copy of the picture
//! goes into the chat's `files/`. A picture that cannot be loaded says why at its place.

use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::ask::{self, Picture, Question};
use super::session::SessionLog;

/// The largest picture, as for an attachment.
const PICTURE_BYTES: u64 = 5 * 1024 * 1024;
/// The largest PDF a page is drawn from.
const PDF_BYTES: u64 = 50 * 1024 * 1024;
const SVG_BYTES: usize = 200 * 1024;
const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "pdf"];

/// Loads every picture of `questions` and leaves in each what the card shows: `file` or
/// `error`, `alt` and `source`. Returns a line for the model per picture that failed.
pub fn resolve(questions: &mut [Question], roots: &[PathBuf], log: &SessionLog) -> Vec<String> {
    let mut failed = Vec::new();
    for (n, picture) in ask::pictures_mut(questions) {
        let given = std::mem::take(picture);
        picture.alt = given.alt.clone();
        match load(&given, roots)
            .and_then(|(bytes, ext, source)| Ok((keep(log, &bytes, ext)?, source)))
        {
            Ok((file, source)) => {
                let note: Vec<&str> = [&given.label, &given.source]
                    .into_iter()
                    .filter_map(|s| s.as_deref())
                    .filter(|s| !s.trim().is_empty())
                    .collect();
                let source: Vec<&str> = std::iter::once(source.as_str()).chain(note).collect();
                picture.file = Some(file);
                picture.source = Some(source.join(" · "));
            }
            Err(why) => {
                failed.push(format!(
                    "Hình không mở được (câu {n}, {}): {why}",
                    picture.alt
                ));
                picture.error = Some(why);
            }
        }
    }
    failed
}

/// The bytes to keep, their extension and where they came from.
fn load(picture: &Picture, roots: &[PathBuf]) -> Result<(Vec<u8>, &'static str, String), String> {
    if let Some(svg) = &picture.svg {
        return Ok((drawn(svg)?, "svg", "Hình minh hoạ".to_owned()));
    }
    let path = find(picture.path.as_deref().unwrap_or_default(), roots)?;
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let ext = path
        .extension()
        .map_or_else(String::new, |e| e.to_string_lossy().to_ascii_lowercase());
    if !EXTENSIONS.contains(&ext.as_str()) {
        return Err("chỉ mở tệp png, jpg, gif, webp, bmp hoặc pdf".into());
    }
    if ext == "pdf" {
        let bytes = read(&path, PDF_BYTES)?;
        if !bytes.starts_with(b"%PDF-") {
            return Err("tệp không phải pdf".into());
        }
        let page = picture.page.unwrap_or(1);
        let png = pdf::render(&bytes, page, picture.crop)?;
        if png.len() as u64 > PICTURE_BYTES {
            return Err("hình vẽ từ trang pdf quá lớn".into());
        }
        return Ok((png, "png", format!("{name}, trang {page}")));
    }
    let bytes = read(&path, PICTURE_BYTES)?;
    let ext = kind_of(&bytes).ok_or("nội dung tệp không phải ảnh")?;
    Ok((bytes, ext, name))
}

/// The real path of `given`, when it lies in one of `roots` once links and `..` are resolved.
fn find(given: &str, roots: &[PathBuf]) -> Result<PathBuf, String> {
    let outside = || "tệp nằm ngoài các thư mục được phép".to_owned();
    let given = Path::new(given);
    // A network path is not even looked at unless it is under a folder that is allowed.
    let text = given.to_string_lossy().replace('/', "\\");
    let network = text.starts_with(r"\\");
    if network && !roots.iter().any(|r| given.starts_with(r)) {
        return Err(outside());
    }
    let missing = || "không thấy tệp".to_owned();
    let full = if given.is_absolute() {
        given.canonicalize().map_err(|_| missing())?
    } else {
        if !given
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
        {
            return Err(outside());
        }
        (roots.iter())
            .find_map(|r| r.join(given).canonicalize().ok())
            .ok_or_else(missing)?
    };
    let allowed = roots.iter().filter_map(|r| r.canonicalize().ok()).any(|r| {
        // Folders such as `.ssh` or `.env.d` under an allowed one hold keys and settings.
        full.strip_prefix(&r).is_ok_and(|rest| {
            !rest
                .components()
                .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
        })
    });
    if allowed { Ok(full) } else { Err(outside()) }
}

/// The whole file, if it is a file of at most `cap` bytes.
fn read(path: &Path, cap: u64) -> Result<Vec<u8>, String> {
    let failed = |e: std::io::Error| format!("không đọc được tệp: {e}");
    if !path.is_file() {
        return Err("không phải tệp".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(failed)?
        .take(cap + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() as u64 > cap {
        return Err(format!("tệp lớn hơn {} MB", cap / 1024 / 1024));
    }
    Ok(bytes)
}

/// The picture type the first bytes say.
fn kind_of(bytes: &[u8]) -> Option<&'static str> {
    Some(match bytes {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, 0xFF, ..] => "jpg",
        [b'G', b'I', b'F', b'8', ..] => "gif",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => "webp",
        [b'B', b'M', ..] => "bmp",
        _ => return None,
    })
}

/// An SVG the model drew. It is only ever shown through `<img>`, which runs and loads nothing;
/// scripts, foreign content and references outside the drawing are refused all the same.
fn drawn(svg: &str) -> Result<Vec<u8>, String> {
    if svg.len() > SVG_BYTES {
        return Err(format!("svg lớn hơn {} KB", SVG_BYTES / 1024));
    }
    let low = svg.to_ascii_lowercase();
    let root = low.find("<svg").ok_or("không phải svg")?;
    let element = |name: &str| {
        low.split('<').skip(1).any(|t| {
            let tag = t.split(|c: char| c.is_whitespace() || c == '/' || c == '>');
            let tag = tag.into_iter().next().unwrap_or("");
            tag.rsplit(':').next() == Some(name)
        })
    };
    if element("script") || element("foreignobject") {
        return Err("svg không được có script hay foreignObject".into());
    }
    let outside = || "svg không được tham chiếu ra ngoài".to_owned();
    if low.contains("<!doctype") || low.contains("<!entity") || low.contains("@import") {
        return Err(outside());
    }
    let within = |value: &str| {
        let v = value
            .trim_start()
            .trim_start_matches(['"', '\''])
            .trim_start();
        v.starts_with('#')
            || [
                "data:image/png",
                "data:image/jpeg",
                "data:image/gif",
                "data:image/webp",
            ]
            .iter()
            .any(|p| v.starts_with(p))
    };
    for word in ["href", "src"] {
        for (at, _) in low.match_indices(word) {
            let rest = low[at + word.len()..].trim_start();
            if let Some(value) = rest.strip_prefix('=')
                && !within(value)
            {
                return Err(outside());
            }
        }
    }
    if low
        .match_indices("url(")
        .any(|(at, m)| !within(&low[at + m.len()..]))
    {
        return Err(outside());
    }
    // Without the namespace an <img> draws nothing.
    let head = low[root..].find('>').map_or(low.len(), |i| root + i);
    let mut out = svg.to_owned();
    if !low[root..head].contains("xmlns=") {
        out.insert_str(
            root + "<svg".len(),
            r#" xmlns="http://www.w3.org/2000/svg""#,
        );
    }
    Ok(out.into_bytes())
}

/// Writes the picture under the chat's `files/` and returns its name.
fn keep(log: &SessionLog, bytes: &[u8], ext: &str) -> Result<String, String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let failed = |e: std::io::Error| format!("không lưu được hình: {e}");
    let dir = log.files_dir();
    fs::create_dir_all(&dir).map_err(failed)?;
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("{ms:013}-ask-{n}.{ext}");
    fs::write(dir.join(&name), bytes).map_err(failed)?;
    Ok(name)
}

#[cfg(windows)]
mod pdf {
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Foundation::Rect;
    use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};

    /// The longest side of the picture, in pixels.
    const SIDE: f32 = 1600.0;

    /// Page `page` (from 1) of the PDF, or its part `crop`, as PNG. Windows draws it.
    pub fn render(bytes: &[u8], page: u32, crop: Option<[f64; 4]>) -> Result<Vec<u8>, String> {
        let drawn = || -> windows::core::Result<Option<Vec<u8>>> {
            let source = InMemoryRandomAccessStream::new()?;
            let writer = DataWriter::CreateDataWriter(&source)?;
            writer.WriteBytes(bytes)?;
            writer.StoreAsync()?.join()?;
            writer.DetachStream()?;
            source.Seek(0)?;
            let document = PdfDocument::LoadFromStreamAsync(&source)?.join()?;
            if page == 0 || page > document.PageCount()? {
                return Ok(None);
            }
            let sheet = document.GetPage(page - 1)?;
            let size = sheet.Size()?;
            let [x, y, w, h] = crop.unwrap_or([0.0, 0.0, 1.0, 1.0]).map(|v| v as f32);
            let part = Rect {
                X: x * size.Width,
                Y: y * size.Height,
                Width: w * size.Width,
                Height: h * size.Height,
            };
            let scale = SIDE / part.Width.max(part.Height);
            let options = PdfPageRenderOptions::new()?;
            options.SetSourceRect(part)?;
            options.SetDestinationWidth((part.Width * scale).round().max(1.0) as u32)?;
            options.SetDestinationHeight((part.Height * scale).round().max(1.0) as u32)?;
            let picture = InMemoryRandomAccessStream::new()?;
            sheet
                .RenderWithOptionsToStreamAsync(&picture, &options)?
                .join()?;
            let length = u32::try_from(picture.Size()?).unwrap_or(u32::MAX);
            let reader = DataReader::CreateDataReader(&picture.GetInputStreamAt(0)?)?;
            reader.LoadAsync(length)?.join()?;
            let mut out = vec![0; length as usize];
            reader.ReadBytes(&mut out)?;
            Ok(Some(out))
        };
        match drawn() {
            Ok(Some(png)) => Ok(png),
            Ok(None) => Err(format!("pdf không có trang {page}")),
            Err(e) => Err(format!("không vẽ được trang pdf: {}", e.message())),
        }
    }
}

#[cfg(not(windows))]
mod pdf {
    pub fn render(_: &[u8], _: u32, _: Option<[f64; 4]>) -> Result<Vec<u8>, String> {
        Err("chỉ Windows mới mở được trang pdf".into())
    }
}
