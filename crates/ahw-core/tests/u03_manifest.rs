//! G6 U-03: `Manifest::parse` reads `latest.json` and rejects what is broken.

use ahw_core::update::{Manifest, UpdateError};
use serde_json::{Value, json};

const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn full() -> Value {
    json!({
        "version": "0.1.1",
        "pub_date": "2026-12-20T09:00:00Z",
        "notes": "- Thêm cập nhật tự động",
        "url": "https://example.invalid/setup.exe",
        "sha256": HASH,
        "signature": "untrusted comment: x\nAAAA\ntrusted comment: y\nBBBB",
    })
}

fn parse(v: &Value) -> Result<Manifest, UpdateError> {
    Manifest::parse(&v.to_string())
}

#[test]
fn u03_full_file_reads_every_field() {
    let m = parse(&full()).unwrap();
    assert_eq!(m.version, "0.1.1");
    assert_eq!(m.pub_date.as_deref(), Some("2026-12-20T09:00:00Z"));
    assert_eq!(m.notes, "- Thêm cập nhật tự động");
    assert_eq!(m.url, "https://example.invalid/setup.exe");
    assert_eq!(m.sha256, HASH);
    assert!(m.signature.contains("trusted comment: y"));
}

#[test]
fn u03_each_required_field_missing_names_that_field() {
    for field in ["version", "url", "sha256", "signature"] {
        let mut v = full();
        v.as_object_mut().unwrap().remove(field);
        match parse(&v) {
            Err(UpdateError::BadManifest(msg)) => {
                assert!(msg.contains(field), "{field}: message was {msg:?}")
            }
            other => panic!("{field}: expected BadManifest, got {other:?}"),
        }
    }
}

#[test]
fn u03_broken_json_is_an_error() {
    for bad in ["", "{ not json", "[]", "\"text\"", "null", "42"] {
        assert!(
            matches!(Manifest::parse(bad), Err(UpdateError::BadManifest(_))),
            "{bad:?}"
        );
    }
}

#[test]
fn u03_unknown_fields_are_ignored() {
    let mut v = full();
    v["future"] = json!({"anything": [1, 2, 3]});
    assert!(parse(&v).is_ok());
}

#[test]
fn u03_notes_and_pub_date_are_optional() {
    let mut v = full();
    v.as_object_mut().unwrap().remove("notes");
    v.as_object_mut().unwrap().remove("pub_date");
    let m = parse(&v).unwrap();
    assert_eq!(m.notes, "");
    assert_eq!(m.pub_date, None);
    v["notes"] = json!("");
    assert_eq!(parse(&v).unwrap().notes, "");
}

#[test]
fn u03_sha256_must_be_64_hex_characters() {
    for bad in ["", "abc", &"g".repeat(64), &"a".repeat(63), &"a".repeat(65)] {
        let mut v = full();
        v["sha256"] = json!(bad);
        assert!(
            matches!(parse(&v), Err(UpdateError::BadManifest(_))),
            "sha256 {bad:?}"
        );
    }
}

/// The release tool writes this shape (`tools/release/fixtures/latest.json`, U-21).
#[test]
fn u03_fixture_written_by_the_release_tool_parses() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/release/fixtures/latest.json");
    let m = Manifest::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(m.version, "0.1.1");
    assert!(m.notes.starts_with("- Thêm"));
    assert_eq!(m.sha256.len(), 64);
}
