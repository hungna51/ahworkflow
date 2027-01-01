//! Loads the pictures of a question card (G19 13a). The model names a file or draws an SVG;
//! the file must lie in an allowed folder and be what its bytes say, and a copy of the picture
//! goes into the chat's `files/`. A picture that cannot be loaded says why at its place.

use std::fs;
use std::io::Read;
use std::ops::Range;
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
        let marked = given.marks().and_then(|all| {
            if given.svg.is_some() && !all.is_empty() {
                return Err("`mark` chỉ dùng với `path`".into());
            }
            Ok(all)
        });
        match marked
            .and_then(|_| load(&given, roots))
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
                picture.mark = given.mark;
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

/// The picture as PNG with a red outline drawn into it around each of `marks` (fractions).
/// What leaves the app must carry the circles the card only lays over the picture.
pub fn burn(bytes: &[u8], marks: &[[f64; 4]]) -> Result<Vec<u8>, String> {
    bitmap::burn(bytes, marks)
}

/// Page `page` (from 1) of a PDF as PNG, its longest side of `side` pixels.
pub fn page(pdf: &[u8], page: u32, side: u32) -> Result<Vec<u8>, String> {
    pdf::render(pdf, page, None, side as f32)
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
        let png = pdf::render(&bytes, page, picture.crop, pdf::SIDE)?;
        if png.len() as u64 > PICTURE_BYTES {
            return Err("hình vẽ từ trang pdf quá lớn".into());
        }
        return Ok((png, "png", format!("{name}, trang {page}")));
    }
    let bytes = read(&path, PICTURE_BYTES)?;
    let ext = kind_of(&bytes).ok_or("nội dung tệp không phải ảnh")?;
    let Some(part) = picture.crop else {
        return Ok((bytes, ext, name));
    };
    let png = bitmap::crop(&bytes, part)?;
    if png.len() as u64 > PICTURE_BYTES {
        return Err("hình cắt ra quá lớn".into());
    }
    Ok((png, "png", name))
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
    Ok(sized(&out).into_bytes())
}

/// The smallest longer side given to an SVG sized from its `viewBox`.
const SVG_SIDE: f64 = 600.0;

/// An SVG with a size of its own: without one (or with a percentage) an `<img>` that may
/// shrink to its content draws it 0 wide. The size is that of the `viewBox`, scaled up when
/// it is tiny.
pub(super) fn sized(svg: &str) -> String {
    let low = svg.to_ascii_lowercase();
    let Some(start) = low.find("<svg").map(|at| at + "<svg".len()) else {
        return svg.to_owned();
    };
    let attrs = attributes(svg, start);
    let find = |name: &str| attrs.iter().find(|a| a.0.eq_ignore_ascii_case(name));
    let fixed = |name: &str| {
        find(name).is_some_and(|(_, v, _)| {
            let v = v.trim();
            !v.is_empty() && !v.ends_with('%') && v != "auto"
        })
    };
    if fixed("width") && fixed("height") {
        return svg.to_owned();
    }
    let Some((_, view, _)) = find("viewbox") else {
        return svg.to_owned();
    };
    let view: Vec<f64> = view
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter_map(|n| n.parse().ok())
        .collect();
    let [_, _, w, h] = view[..] else {
        return svg.to_owned();
    };
    if !(w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite()) {
        return svg.to_owned();
    }
    let k = (SVG_SIDE / w.max(h)).max(1.0);
    let mut out = svg.to_owned();
    for (name, _, span) in attrs.iter().rev() {
        if name.eq_ignore_ascii_case("width") || name.eq_ignore_ascii_case("height") {
            out.replace_range(span.clone(), "");
        }
    }
    out.insert_str(start, &format!(r#" width="{}" height="{}""#, w * k, h * k));
    out
}

/// The attributes of the tag whose name ends at `from`: name, value and where they stand.
fn attributes(tag: &str, from: usize) -> Vec<(&str, &str, Range<usize>)> {
    let bytes = tag.as_bytes();
    let skip = |mut i: usize, f: &dyn Fn(u8) -> bool| {
        while i < bytes.len() && f(bytes[i]) {
            i += 1;
        }
        i
    };
    let space = |b: u8| b.is_ascii_whitespace();
    let mut out = Vec::new();
    let mut i = from;
    loop {
        let name = skip(i, &|b| space(b) || b == b'/');
        let end = skip(name, &|b| !space(b) && !matches!(b, b'=' | b'>' | b'/'));
        if end == name {
            return out;
        }
        let eq = skip(end, &space);
        if bytes.get(eq) != Some(&b'=') {
            i = end;
            continue;
        }
        let value = skip(eq + 1, &space);
        let (first, last, next) = match bytes.get(value) {
            Some(&q @ (b'"' | b'\'')) => {
                let last = skip(value + 1, &|b| b != q);
                (value + 1, last, (last + 1).min(bytes.len()))
            }
            _ => {
                let last = skip(value, &|b| !space(b) && b != b'>');
                (value, last, last)
            }
        };
        out.push((&tag[name..end], &tag[first..last], name..next));
        i = next;
    }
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
mod bitmap {
    use windows::Graphics::Imaging::{
        BitmapAlphaMode, BitmapBounds, BitmapDecoder, BitmapEncoder, BitmapPixelFormat,
        BitmapTransform, ColorManagementMode, ExifOrientationMode,
    };
    use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};

    /// The longest side of the part, in pixels; a larger one is scaled down.
    const SIDE: f64 = 1600.0;
    /// A picture with more pixels than this is not opened.
    const PIXELS: u64 = 50_000_000;

    /// The pixels as a PNG.
    fn png(pixels: &[u8], width: u32, height: u32) -> windows::core::Result<Vec<u8>> {
        let picture = InMemoryRandomAccessStream::new()?;
        let encoder =
            BitmapEncoder::CreateAsync(BitmapEncoder::PngEncoderId()?, &picture)?.join()?;
        encoder.SetPixelData(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Straight,
            width,
            height,
            96.0,
            96.0,
            pixels,
        )?;
        encoder.FlushAsync()?.join()?;
        let length = u32::try_from(picture.Size()?).unwrap_or(u32::MAX);
        let reader = DataReader::CreateDataReader(&picture.GetInputStreamAt(0)?)?;
        reader.LoadAsync(length)?.join()?;
        let mut out = vec![0; length as usize];
        reader.ReadBytes(&mut out)?;
        Ok(out)
    }

    /// The whole image with a red outline around each of `marks`, as PNG.
    pub fn burn(bytes: &[u8], marks: &[[f64; 4]]) -> Result<Vec<u8>, String> {
        let drawn = || -> windows::core::Result<Option<Vec<u8>>> {
            let source = InMemoryRandomAccessStream::new()?;
            let writer = DataWriter::CreateDataWriter(&source)?;
            writer.WriteBytes(bytes)?;
            writer.StoreAsync()?.join()?;
            writer.DetachStream()?;
            source.Seek(0)?;
            let decoder = BitmapDecoder::CreateAsync(&source)?.join()?;
            let (w, h) = (
                decoder.OrientedPixelWidth()?,
                decoder.OrientedPixelHeight()?,
            );
            if u64::from(w) * u64::from(h) > PIXELS {
                return Ok(None);
            }
            let mut pixels = decoder
                .GetPixelDataTransformedAsync(
                    BitmapPixelFormat::Bgra8,
                    BitmapAlphaMode::Straight,
                    &BitmapTransform::new()?,
                    ExifOrientationMode::RespectExifOrientation,
                    ColorManagementMode::DoNotColorManage,
                )?
                .join()?
                .DetachPixelData()?
                .to_vec();
            let line = (w.max(h) / 200).max(2);
            for &[x, y, rw, rh] in marks {
                let at = |v: f64, full: u32| ((v * f64::from(full)) as u32).min(full);
                let (left, top) = (at(x, w), at(y, h));
                let (right, bottom) = (at(x + rw, w), at(y + rh, h));
                for py in top..bottom {
                    for px in left..right {
                        let edge = px < left + line
                            || px + line >= right
                            || py < top + line
                            || py + line >= bottom;
                        if edge {
                            let i = ((py * w + px) * 4) as usize;
                            pixels[i..i + 4].copy_from_slice(&[0x1e, 0x1e, 0xc8, 0xff]);
                        }
                    }
                }
            }
            png(&pixels, w, h).map(Some)
        };
        match drawn() {
            Ok(Some(out)) => Ok(out),
            Ok(None) => Err("ảnh có quá nhiều điểm ảnh để khoanh".into()),
            Err(e) => Err(format!("không khoanh được ảnh: {}", e.message())),
        }
    }

    /// The part `[x, y, width, height]` (fractions) of an image file, as PNG.
    pub fn crop(bytes: &[u8], [x, y, w, h]: [f64; 4]) -> Result<Vec<u8>, String> {
        let cut = || -> windows::core::Result<Option<Vec<u8>>> {
            let source = InMemoryRandomAccessStream::new()?;
            let writer = DataWriter::CreateDataWriter(&source)?;
            writer.WriteBytes(bytes)?;
            writer.StoreAsync()?.join()?;
            writer.DetachStream()?;
            source.Seek(0)?;
            let decoder = BitmapDecoder::CreateAsync(&source)?.join()?;
            let (full_w, full_h) = (
                decoder.OrientedPixelWidth()?,
                decoder.OrientedPixelHeight()?,
            );
            if u64::from(full_w) * u64::from(full_h) > PIXELS {
                return Ok(None);
            }
            let (full_w, full_h) = (f64::from(full_w), f64::from(full_h));
            let scale = (SIDE / (w * full_w).max(h * full_h)).min(1.0);
            let whole = |v: f64| (v * scale).round().max(1.0) as u32;
            let (all_w, all_h) = (whole(full_w), whole(full_h));
            let left = ((x * f64::from(all_w)) as u32).min(all_w - 1);
            let top = ((y * f64::from(all_h)) as u32).min(all_h - 1);
            let bounds = BitmapBounds {
                X: left,
                Y: top,
                Width: ((w * f64::from(all_w)).round() as u32).clamp(1, all_w - left),
                Height: ((h * f64::from(all_h)).round() as u32).clamp(1, all_h - top),
            };
            // The size is said in the file's own directions, before it is turned upright.
            let turned = decoder.PixelWidth()? != decoder.OrientedPixelWidth()?;
            let transform = BitmapTransform::new()?;
            transform.SetScaledWidth(if turned { all_h } else { all_w })?;
            transform.SetScaledHeight(if turned { all_w } else { all_h })?;
            transform.SetBounds(bounds)?;
            let pixels = decoder
                .GetPixelDataTransformedAsync(
                    BitmapPixelFormat::Bgra8,
                    BitmapAlphaMode::Straight,
                    &transform,
                    ExifOrientationMode::RespectExifOrientation,
                    ColorManagementMode::DoNotColorManage,
                )?
                .join()?
                .DetachPixelData()?;
            png(&pixels, bounds.Width, bounds.Height).map(Some)
        };
        match cut() {
            Ok(Some(png)) => Ok(png),
            Ok(None) => Err("ảnh có quá nhiều điểm ảnh để cắt".into()),
            Err(e) => Err(format!("không cắt được ảnh: {}", e.message())),
        }
    }
}

#[cfg(not(windows))]
mod bitmap {
    pub fn crop(_: &[u8], _: [f64; 4]) -> Result<Vec<u8>, String> {
        Err("chỉ Windows mới cắt được ảnh".into())
    }

    pub fn burn(_: &[u8], _: &[[f64; 4]]) -> Result<Vec<u8>, String> {
        Err("chỉ Windows mới khoanh được ảnh".into())
    }
}

#[cfg(windows)]
mod pdf {
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Foundation::Rect;
    use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};

    /// The longest side of the picture, in pixels.
    pub const SIDE: f32 = 1600.0;

    /// Page `page` (from 1) of the PDF, or its part `crop`, as PNG. Windows draws it.
    pub fn render(
        bytes: &[u8],
        page: u32,
        crop: Option<[f64; 4]>,
        side: f32,
    ) -> Result<Vec<u8>, String> {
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
            let scale = side / part.Width.max(part.Height);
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
    pub const SIDE: f32 = 1600.0;
    pub fn render(_: &[u8], _: u32, _: Option<[f64; 4]>, _: f32) -> Result<Vec<u8>, String> {
        Err("chỉ Windows mới mở được trang pdf".into())
    }
}

#[cfg(test)]
mod tests {
    use super::sized;

    #[test]
    fn an_svg_without_a_size_gets_the_one_of_its_view_box() {
        assert_eq!(
            sized("<svg xmlns='x' viewBox='0 0 1200 800'><rect width='5'/></svg>"),
            r#"<svg width="1200" height="800" xmlns='x' viewBox='0 0 1200 800'><rect width='5'/></svg>"#
        );
        let percent = sized(r#"<svg width="100%" height = '100%' viewBox="0,0,12,6"/>"#);
        assert!(
            percent.starts_with(r#"<svg width="600" height="300" "#),
            "{percent}"
        );
        assert!(!percent.contains('%'), "{percent}");
        let one = sized(r#"<svg width="40" viewBox="0 0 800 400"/>"#);
        assert_eq!(
            one,
            r#"<svg width="800" height="400"  viewBox="0 0 800 400"/>"#
        );
    }

    #[test]
    fn a_sized_svg_or_one_without_a_view_box_stays() {
        for svg in [
            r#"<svg width="10" height="10" viewBox="0 0 1 1"/>"#,
            r#"<svg xmlns="x"/>"#,
            r#"<svg viewBox="0 0 0 5"/>"#,
            r#"<svg data-a="> width=" viewBox="bad"/>"#,
        ] {
            assert_eq!(sized(svg), svg);
        }
    }
}
