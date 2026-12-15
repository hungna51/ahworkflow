//! G6 U-07: the install command only takes a verified file, and keeps odd paths intact.
//! The exact flags follow spike S2 (`spikes.md`); this test pins the parts that
//! do not depend on it: silent flag, the file, and the app to start again.

#[path = "support/update_rig.rs"]
mod rig;

use ahw_core::update::{install_command, verify};
use rig::{Keys, manifest_for};

#[test]
fn u07_command_is_silent_and_keeps_paths_verbatim() {
    let keys = Keys::new();
    let bytes = b"installer".to_vec();
    let dir = tempfile::tempdir().unwrap();
    let odd = dir.path().join("Thư mục có dấu cách");
    std::fs::create_dir_all(&odd).unwrap();
    let file = odd.join("ahw setup đẹp.exe");
    std::fs::write(&file, &bytes).unwrap();
    let verified = verify(
        &file,
        &manifest_for("0.1.1", &bytes, "https://example.invalid/s.exe", &keys),
        &keys.public(),
    )
    .unwrap();

    let exe = dir.path().join("Chương trình").join("ahw-app.exe");
    let cmd = install_command(&verified, &exe);

    assert!(!cmd.program.is_empty());
    let all = format!("{} {}", cmd.program, cmd.args.join(" "));
    assert!(all.contains("/S"), "no silent flag: {all}");
    assert!(
        all.contains(file.to_str().unwrap()),
        "installer path not intact: {all}"
    );
    assert!(
        all.contains(exe.to_str().unwrap()),
        "app to start again not intact: {all}"
    );
}
