//! G8 B2, TB-16 to TB-19: the `thread` view, its images and attached files (spec items 15 to 19, 25, 38, 40).

use std::fs;
use std::path::Path;
use std::time::Duration;

use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{MAX_ROWS, MAX_TEXT, Screen, TabBody, TabError, run_screen};
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");
const T: Duration = Duration::from_secs(20);

fn cmd(mode: &[&str]) -> Vec<String> {
    std::iter::once(PLUGIN)
        .chain(mode.iter().copied())
        .map(str::to_owned)
        .collect()
}

/// Runs a command that prints `view` as it is, in plugin folder `dir`.
fn show(dir: &Path, view: &Value) -> Result<Screen, TabError> {
    // A button's program must be a file of the plugin folder.
    fs::write(dir.join("x.cmd"), "").unwrap();
    // The view goes through a file: a long one does not fit on a command line.
    fs::write(dir.join("view.json"), view.to_string()).unwrap();
    run_screen(
        dir,
        &cmd(&["tab-file", "view.json"]),
        &json!({}),
        &ProcessEnv::default(),
        T,
    )
}

/// The reason the screen is refused.
fn refused(dir: &Path, view: &Value) -> String {
    match show(dir, view) {
        Err(TabError::Shape(why)) => why,
        other => panic!("not refused: {other:?}"),
    }
}

fn thread(messages: Value) -> Value {
    json!({ "view": "thread", "messages": messages })
}

/// A file of `size` bytes named `name`, outside the plugin folder; its full path as text.
fn file(dir: &Path, name: &str, size: usize) -> String {
    let p = dir.join(name);
    fs::write(&p, vec![0u8; size]).unwrap();
    p.to_string_lossy().into_owned()
}

#[test]
fn tb_16_messages_keep_their_order_and_their_text_as_it_is() {
    let (d, ngoai) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let anh = file(ngoai.path(), "a.png", 10);
    let tin = json!([
        { "author": "Nguyễn Văn A", "time": "2026-12-15 09:30", "text": "một <b>x</b>\ndòng hai" },
        { "author": "B", "time": "09:31", "text": "hai" },
        { "images": [anh] },
    ]);
    let s = show(d.path(), &thread(tin)).unwrap();
    let TabBody::Thread(m) = &s.view.body else {
        panic!("{:?}", s.view.body)
    };
    assert_eq!(m.len(), 3);
    assert_eq!(
        (m[0].author.as_str(), m[0].time.as_str()),
        ("Nguyễn Văn A", "2026-12-15 09:30")
    );
    assert_eq!(
        m[0].text, "một <b>x</b>\ndòng hai",
        "no markup is read out of the text"
    );
    assert_eq!(m[1].text, "hai");
    assert!(
        m[2].author.is_empty() && m[2].text.is_empty() && m[2].images.len() == 1,
        "only an image"
    );
    assert!(!s.view.truncated);

    let sai = refused(d.path(), &json!({ "view": "thread", "messages": "x" }));
    assert!(sai.contains("messages"), "{sai}");
}

#[test]
fn tb_17_a_thread_is_cut_at_500_messages_and_at_1_mb_of_text() {
    let d = tempfile::tempdir().unwrap();
    let nhieu: Vec<Value> = (0..=MAX_ROWS)
        .map(|i| json!({ "text": i.to_string() }))
        .collect();
    let s = show(d.path(), &thread(json!(nhieu))).unwrap();
    let TabBody::Thread(m) = &s.view.body else {
        panic!()
    };
    assert_eq!((m.len(), s.view.truncated), (MAX_ROWS, true));

    // Three messages of half a megabyte: the third passes the limit.
    let dai = "a".repeat(MAX_TEXT / 2);
    let s = show(
        d.path(),
        &thread(json!([{ "text": dai }, { "text": dai }, { "text": dai }])),
    )
    .unwrap();
    let TabBody::Thread(m) = &s.view.body else {
        panic!()
    };
    assert_eq!((m.len(), s.view.truncated), (2, true));
}

#[test]
fn tb_18_an_image_is_a_local_image_file_of_10_mb_at_most() {
    let (d, ngoai) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let tot: Vec<String> = ["a.png", "b.jpg", "c.jpeg", "d.gif", "e.webp", "F.PNG"]
        .iter()
        .map(|n| file(ngoai.path(), n, 10))
        .collect();
    let s = show(d.path(), &thread(json!([{ "images": tot }]))).unwrap();
    let TabBody::Thread(m) = &s.view.body else {
        panic!()
    };
    assert_eq!(
        m[0].images.len(),
        6,
        "anywhere on this computer, any case of the extension"
    );

    let dung_10mb = file(ngoai.path(), "vua.png", 10 << 20);
    assert!(show(d.path(), &thread(json!([{ "images": [dung_10mb] }]))).is_ok());

    fs::create_dir(ngoai.path().join("thu-muc.png")).unwrap();
    let sai = [
        "tuong-doi.png".to_owned(),
        ngoai
            .path()
            .join("khong-co.png")
            .to_string_lossy()
            .into_owned(),
        ngoai
            .path()
            .join("thu-muc.png")
            .to_string_lossy()
            .into_owned(),
        file(ngoai.path(), "chay.exe", 10),
        file(ngoai.path(), "ve.svg", 10),
        file(ngoai.path(), "to.png", (10 << 20) + 1),
        "http://example.com/a.png".to_owned(),
    ];
    for anh in sai {
        let why = refused(
            d.path(),
            &thread(json!([{ "text": "ok" }, { "images": [anh] }])),
        );
        assert!(why.contains("messages[1].images[0]"), "{anh}: {why}");
    }
}

#[test]
fn tb_19_an_attached_file_has_a_name_and_maybe_a_full_path() {
    let (d, ngoai) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mat = ngoai.path().join("da-xoa.dxf");
    let tep = json!([{ "name": "bv.dxf", "path": mat }, { "name": "chi-ten.pdf" }]);
    let s = show(d.path(), &thread(json!([{ "files": tep }]))).unwrap();
    let TabBody::Thread(m) = &s.view.body else {
        panic!()
    };
    assert_eq!(
        (m[0].files[0].name.as_str(), m[0].files[0].path.as_deref()),
        ("bv.dxf", Some(mat.as_path())),
        "a file that is gone is still listed"
    );
    assert_eq!(
        (m[0].files[1].name.as_str(), &m[0].files[1].path),
        ("chi-ten.pdf", &None)
    );

    let why = refused(
        d.path(),
        &thread(json!([{ "files": [{ "name": "a", "path": "tuong-doi/a.dxf" }] }])),
    );
    assert!(
        why.contains("messages[0].files[0]") && why.contains("path"),
        "{why}"
    );
}
