//! G6 U-05: `verify` checks SHA-256 first, then the minisign signature.

#[path = "support/update_rig.rs"]
mod rig;

use ahw_core::update::{UpdateError, verify};
use rig::{Keys, manifest_for};

const URL: &str = "https://example.invalid/setup.exe";

fn file_with(bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("setup.exe");
    std::fs::write(&p, bytes).unwrap();
    (dir, p)
}

#[test]
fn u05_good_file_and_signature_pass() {
    let keys = Keys::new();
    let bytes = b"installer bytes".to_vec();
    let (_d, p) = file_with(&bytes);
    let v = verify(
        &p,
        &manifest_for("0.1.1", &bytes, URL, &keys),
        &keys.public(),
    )
    .unwrap();
    assert_eq!(v.path(), p);
}

#[test]
fn u05_one_changed_byte_is_a_hash_mismatch() {
    let keys = Keys::new();
    let m = manifest_for("0.1.1", b"installer bytes", URL, &keys);
    let (_d, p) = file_with(b"installer byteS");
    assert_eq!(
        verify(&p, &m, &keys.public()),
        Err(UpdateError::HashMismatch)
    );
}

#[test]
fn u05_signature_of_another_key_is_bad_even_if_hash_is_right() {
    let (ours, theirs) = (Keys::new(), Keys::new());
    let bytes = b"installer bytes".to_vec();
    let m = manifest_for("0.1.1", &bytes, URL, &theirs);
    let (_d, p) = file_with(&bytes);
    assert_eq!(
        verify(&p, &m, &ours.public()),
        Err(UpdateError::BadSignature)
    );
}

#[test]
fn u05_signature_made_for_another_file_is_bad() {
    let keys = Keys::new();
    let bytes = b"installer bytes".to_vec();
    let mut m = manifest_for("0.1.1", &bytes, URL, &keys);
    m.signature = keys.sign(b"some other release");
    let (_d, p) = file_with(&bytes);
    assert_eq!(
        verify(&p, &m, &keys.public()),
        Err(UpdateError::BadSignature)
    );
}

#[test]
fn u05_garbage_signature_is_bad() {
    let keys = Keys::new();
    let bytes = b"installer bytes".to_vec();
    let mut m = manifest_for("0.1.1", &bytes, URL, &keys);
    m.signature = "not a signature".into();
    let (_d, p) = file_with(&bytes);
    assert_eq!(
        verify(&p, &m, &keys.public()),
        Err(UpdateError::BadSignature)
    );
}

#[test]
fn u05_wrong_hash_in_manifest_fails_even_when_signature_is_right() {
    let keys = Keys::new();
    let bytes = b"installer bytes".to_vec();
    let mut m = manifest_for("0.1.1", &bytes, URL, &keys);
    m.sha256 = "0".repeat(64);
    let (_d, p) = file_with(&bytes);
    assert_eq!(
        verify(&p, &m, &keys.public()),
        Err(UpdateError::HashMismatch)
    );
}

#[test]
fn u05_hash_is_checked_before_signature() {
    // Wrong file AND wrong signature: the answer is the hash, which runs first.
    let (ours, theirs) = (Keys::new(), Keys::new());
    let m = manifest_for("0.1.1", b"installer bytes", URL, &theirs);
    let (_d, p) = file_with(b"something else");
    assert_eq!(
        verify(&p, &m, &ours.public()),
        Err(UpdateError::HashMismatch)
    );
}

#[test]
fn u05_missing_file_is_an_error() {
    let keys = Keys::new();
    let dir = tempfile::tempdir().unwrap();
    let m = manifest_for("0.1.1", b"x", URL, &keys);
    let r = verify(&dir.path().join("nope.exe"), &m, &keys.public());
    assert!(matches!(r, Err(UpdateError::Io(_))), "{r:?}");
}
