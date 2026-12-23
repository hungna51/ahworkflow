//! G19 13a: circling a region of a picture that exists, and cropping an image file.

use std::path::Path;

use ahw_core::assistant::ask::{self, Question};
use ahw_core::assistant::picture;
use ahw_core::assistant::session::SessionLog;
use serde_json::{Value, json};

fn question(image: Value) -> Vec<Question> {
    let mut questions = ask::parse(&json!({"questions": [{"title": "Lỗ", "question": "Lỗ nào?",
        "image": image, "options": [{"label": "A"}, {"label": "B"}]}]}))
    .unwrap();
    ask::check_pictures(&mut questions).unwrap();
    questions
}

#[test]
fn a_mark_is_kept_with_the_picture_and_a_bad_one_only_fails_the_picture() {
    let spec = ask::spec();
    assert!(spec.description.contains("`mark`, không vẽ lại"));
    let dir = tempfile::tempdir().unwrap();
    // A PNG signature is what makes a file an image here; nothing draws it.
    std::fs::write(dir.path().join("a.png"), [0x89, b'P', b'N', b'G', 0, 0]).unwrap();
    let log = SessionLog::open(dir.path().join("chat")).unwrap();
    let roots = [dir.path().to_owned()];
    let run = |image: Value| {
        let mut questions = question(image);
        let failed = picture::resolve(&mut questions, &roots, &log);
        (questions.remove(0).image.unwrap(), failed)
    };
    let good = json!([[0.1, 0.2, 0.3, 0.4], [0, 0, 1, 1]]);
    let (kept, failed) = run(json!({"path": "a.png", "mark": good, "alt": "x"}));
    assert!(failed.is_empty() && kept.file.is_some(), "{failed:?}");
    assert_eq!(
        kept.marks().unwrap(),
        [[0.1, 0.2, 0.3, 0.4], [0.0, 0.0, 1.0, 1.0]]
    );
    let many = vec![[0.1, 0.1, 0.1, 0.1]; 21];
    for bad in [
        json!([[0.5, 0, 0.8, 1]]),
        json!([[0, 0, 0, 1]]),
        json!([[-0.1, 0, 0.5, 0.5]]),
        json!([[0, 0, 1]]),
        json!("left"),
        json!(many),
    ] {
        let (kept, failed) = run(json!({"path": "a.png", "mark": bad, "alt": "x"}));
        assert!(kept.file.is_none() && kept.error.is_some(), "{bad}");
        assert!(failed[0].contains("`mark`"), "{failed:?}");
    }
    let (kept, _) = run(json!({"svg": "<svg/>", "mark": [[0, 0, 1, 1]], "alt": "x"}));
    assert!(kept.error.is_some());
}

#[cfg(windows)]
#[test]
fn an_image_file_is_cropped() {
    let dir = tempfile::tempdir().unwrap();
    // A 4 x 2 picture: the file header of a 24 bit BMP, then two rows of four pixels.
    let mut bmp = b"BM".to_vec();
    for n in [78u32, 0, 54, 40, 4, 2] {
        bmp.extend(n.to_le_bytes());
    }
    bmp.extend([1u8, 0, 24, 0]);
    bmp.extend([0u8; 24]);
    bmp.extend([128u8; 24]);
    std::fs::write(dir.path().join("a.bmp"), &bmp).unwrap();
    let log = SessionLog::open(dir.path().join("chat")).unwrap();
    let mut questions = question(json!({"path": "a.bmp", "crop": [0.5, 0, 0.25, 1], "alt": "x"}));
    let failed = picture::resolve(&mut questions, &[dir.path().to_owned()], &log);
    assert!(failed.is_empty(), "{failed:?}");
    let name = questions[0].image.as_ref().unwrap().file.clone().unwrap();
    let bytes = std::fs::read(log.dir().join("files").join(&name)).unwrap();
    assert_eq!(&bytes[1..4], b"PNG");
    let n = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
    assert_eq!((n(16), n(20)), (1, 2), "{}", Path::new(&name).display());
}
