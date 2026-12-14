//! G5c F2: the read-only preview (FL-05 to FL-10).

use std::fs;
use std::path::Path;

use ahw_core::files::{Body, Class, PREVIEW_BYTES, classify, read_preview};

fn put(d: &Path, name: &str, bytes: &[u8]) {
    fs::write(d.join(name), bytes).unwrap();
}

fn preview(d: &Path, name: &str) -> ahw_core::files::Preview {
    read_preview(d, name.as_ref()).unwrap()
}

#[test]
fn fl05_class_follows_the_extension_then_the_first_bytes() {
    for n in ["a.txt", "a.md", "a.toml", "a.jsonl", "A.TXT"] {
        assert_eq!(classify(n, b"x"), Class::Text, "{n}");
    }
    assert_eq!(classify("noext", b"\0\x01"), Class::Binary);
    assert_eq!(classify("noext", b"plain"), Class::Text);
    // The NUL must be in the first 4 KB.
    let mut late = vec![b'a'; 5000];
    late.push(0);
    assert_eq!(classify("noext", &late), Class::Text);
    assert_eq!(classify("a.png", b""), Class::Image("image/png"));
    assert_eq!(classify("a.jpg", b""), Class::Image("image/jpeg"));
    for n in ["a.dxf", "a.pdf", "a.exe", "a.zip"] {
        assert_eq!(classify(n, b"x"), Class::Other, "{n}");
    }
}

#[test]
fn fl06_text_keeps_crlf_and_reports_broken_utf8() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "ok.txt", "một\r\nhai\r\n".as_bytes());
    let p = preview(d.path(), "ok.txt");
    assert_eq!(p.body, Body::Text("một\r\nhai\r\n".into()));
    assert!(!p.bad_utf8 && !p.truncated);
    put(d.path(), "bad.txt", b"ab\xFFcd");
    let p = preview(d.path(), "bad.txt");
    assert_eq!(p.body, Body::Text("ab\u{FFFD}cd".into()));
    assert!(p.bad_utf8);
}

#[test]
fn fl07_json_is_formatted_in_file_order_and_bad_json_shows_as_text_with_the_reason() {
    let d = tempfile::tempdir().unwrap();
    put(
        d.path(),
        "a.json",
        br#"{"b":1,"a":[1,2],"c":{"z":true,"y":[]},"s":"x,{y}\"q"}"#,
    );
    let p = preview(d.path(), "a.json");
    let Body::Json(text) = p.body else {
        panic!("{:?}", p.body)
    };
    assert_eq!(
        text,
        "{\n  \"b\": 1,\n  \"a\": [\n    1,\n    2\n  ],\n  \"c\": {\n    \"z\": true,\n    \"y\": []\n  },\n  \"s\": \"x,{y}\\\"q\"\n}"
    );
    assert!(serde_json::from_str::<serde_json::Value>(&text).is_ok());
    put(d.path(), "bad.json", b"{\"a\": }");
    let p = preview(d.path(), "bad.json");
    assert_eq!(p.body, Body::Text("{\"a\": }".into()));
    assert!(p.json_error.is_some_and(|e| !e.is_empty()));
}

#[test]
fn fl08_csv_reads_quotes_commas_and_line_breaks_and_cuts_rows_and_columns() {
    let d = tempfile::tempdir().unwrap();
    put(
        d.path(),
        "a.csv",
        "m\u{e3},ten\r\nA1,\"x, y\"\r\nA2,\"he said \"\"hi\"\"\nline 2\"\r\n".as_bytes(),
    );
    let Body::Table { rows, more_rows } = preview(d.path(), "a.csv").body else {
        panic!()
    };
    assert_eq!(more_rows, 0);
    assert_eq!(rows[0], ["m\u{e3}", "ten"]);
    assert_eq!(rows[1], ["A1", "x, y"]);
    assert_eq!(rows[2], ["A2", "he said \"hi\"\nline 2"]);
    assert_eq!(rows.len(), 3);

    let many: String = (0..250).map(|i| format!("{i}\n")).collect();
    put(d.path(), "many.csv", many.as_bytes());
    let Body::Table { rows, more_rows } = preview(d.path(), "many.csv").body else {
        panic!()
    };
    assert_eq!((rows.len(), more_rows), (200, 50));

    let wide: String = (0..80).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    put(d.path(), "wide.csv", wide.as_bytes());
    let Body::Table { rows, .. } = preview(d.path(), "wide.csv").body else {
        panic!()
    };
    assert_eq!(rows[0].len(), 50);

    // Short and long rows, an empty file, no final newline: no panic.
    put(d.path(), "rag.csv", b"a,b,c\nx\nq,w,e,r,t\n\n\"open");
    let Body::Table { rows, .. } = preview(d.path(), "rag.csv").body else {
        panic!()
    };
    assert_eq!((rows[1].len(), rows[2].len()), (1, 5));
    put(d.path(), "empty.csv", b"");
    let Body::Table { rows, more_rows } = preview(d.path(), "empty.csv").body else {
        panic!()
    };
    assert!(rows.is_empty() && more_rows == 0);
}

#[test]
fn fl09_big_text_is_cut_at_1_mb_and_images_are_data_urls_or_too_big() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "big.txt", &vec![b'a'; 3 << 20]);
    let p = preview(d.path(), "big.txt");
    let Body::Text(t) = p.body else { panic!() };
    assert_eq!(t.len(), PREVIEW_BYTES);
    assert!(p.truncated && !p.bad_utf8);
    // A cut in the middle of a multi-byte character is not reported as broken text.
    let mut text = vec![b'a'; PREVIEW_BYTES - 1];
    text.extend("é".as_bytes());
    put(d.path(), "edge.txt", &text);
    let p = preview(d.path(), "edge.txt");
    assert!(p.truncated && !p.bad_utf8);

    put(d.path(), "p.png", b"\x89PNG\r\n");
    assert_eq!(
        preview(d.path(), "p.png").body,
        Body::Image("data:image/png;base64,iVBORw0K".into())
    );
    // Padding for 1 and 2 leftover bytes.
    put(d.path(), "a.jpg", b"ab");
    assert_eq!(
        preview(d.path(), "a.jpg").body,
        Body::Image("data:image/jpeg;base64,YWI=".into())
    );
    put(d.path(), "b.gif", b"a");
    assert_eq!(
        preview(d.path(), "b.gif").body,
        Body::Image("data:image/gif;base64,YQ==".into())
    );
    put(d.path(), "huge.png", &vec![0u8; PREVIEW_BYTES + 1]);
    assert_eq!(
        preview(d.path(), "huge.png").body,
        Body::ImageTooBig {
            bytes: PREVIEW_BYTES as u64 + 1
        }
    );
}

#[test]
fn fl10_other_formats_give_only_name_size_and_date_and_a_missing_file_is_an_error() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "plan.dxf", &vec![7u8; 5000]);
    let p = preview(d.path(), "plan.dxf");
    assert_eq!(p.body, Body::Other);
    assert_eq!((p.name.as_str(), p.size), ("plan.dxf", 5000));
    assert!(p.modified_ms.is_some());
    put(d.path(), "bin", b"\0\0\0");
    assert_eq!(preview(d.path(), "bin").body, Body::Binary);
    assert!(read_preview(d.path(), "gone.txt".as_ref()).is_err());
    assert!(read_preview(d.path(), "../x".as_ref()).is_err());
    assert!(
        read_preview(d.path(), "".as_ref()).is_err(),
        "a folder has no preview"
    );
}
