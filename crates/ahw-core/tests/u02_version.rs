//! G6 U-02: `is_newer` compares SemVer, never text.

use ahw_core::update::{UpdateError, is_newer};

#[test]
fn u02_ten_is_newer_than_nine() {
    assert_eq!(is_newer("0.9.0", "0.10.0"), Ok(true));
    assert_eq!(is_newer("0.10.0", "0.9.0"), Ok(false));
}

#[test]
fn u02_patch_and_major_bumps_are_newer() {
    assert_eq!(is_newer("0.1.0", "0.1.1"), Ok(true));
    assert_eq!(is_newer("0.9.9", "1.0.0"), Ok(true));
}

#[test]
fn u02_equal_or_older_is_not_newer() {
    assert_eq!(is_newer("0.1.1", "0.1.1"), Ok(false));
    assert_eq!(is_newer("0.2.0", "0.1.9"), Ok(false));
}

#[test]
fn u02_v_prefix_is_accepted() {
    assert_eq!(is_newer("0.1.0", "v0.1.1"), Ok(true));
    assert_eq!(is_newer("v0.1.1", "0.1.1"), Ok(false));
}

#[test]
fn u02_prerelease_is_lower_than_release() {
    assert_eq!(is_newer("0.1.0-beta", "0.1.0"), Ok(true));
    assert_eq!(is_newer("0.1.0", "0.1.0-beta"), Ok(false));
}

#[test]
fn u02_not_semver_is_an_error_not_a_panic() {
    for bad in ["", "abc", "1.2", "1.2.3.4", "0.1.x"] {
        assert!(
            matches!(is_newer("0.1.0", bad), Err(UpdateError::BadVersion(_))),
            "latest {bad:?}"
        );
        assert!(
            matches!(is_newer(bad, "0.1.0"), Err(UpdateError::BadVersion(_))),
            "current {bad:?}"
        );
    }
}
