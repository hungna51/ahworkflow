//! KH-89 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B5; N11, N12): the core and the screen have
//! no word of Teams or of orders, and no test of G12 talks to an address but its own.

use std::fs;
use std::path::Path;

use ahw_core::ai::keep_compact::SUMMARY_PROMPT;

const BANNED: [&str; 4] = ["Teams", "OHTA", "đơn hàng", "mã đơn"];

fn read(path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(root.join(path)).unwrap()
}

#[test]
fn kh89_no_word_of_teams_or_orders_in_the_core_of_g12() {
    let files = [
        "src/ai/keep.rs",
        "src/ai/keep_compact.rs",
        "src/ai/keepwarm.rs",
        "src/ai/end.rs",
    ];
    for file in files {
        let text = read(file);
        for word in BANNED {
            assert!(!text.contains(word), "{file} has `{word}`");
        }
    }
    for word in BANNED {
        assert!(!SUMMARY_PROMPT.contains(word));
    }
    // The strings of the screen that G12 added.
    let strings = read("../ahw-app/src/strings.rs");
    let mine = ["cache", "keep", "conversation", "end_conv", "ai_cli"];
    for line in strings
        .lines()
        .filter(|l| mine.iter().any(|m| l.contains(m)))
    {
        for word in BANNED {
            assert!(!line.contains(word), "{line}");
        }
    }
}

#[test]
fn kh89_no_test_of_g12_has_an_address_but_127_0_0_1() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let this = "kh89_g12_words.rs";
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("kh") || !name.ends_with(".rs") || name == this {
            continue;
        }
        let text = fs::read_to_string(entry.path()).unwrap();
        for (i, line) in text.lines().enumerate() {
            let mut rest = line;
            while let Some(at) = rest.find("http") {
                let after = &rest[at..];
                assert!(
                    after.starts_with("http://127.0.0.1")
                        || !after.starts_with("http://") && !after.starts_with("https://"),
                    "{name}:{}: {line}",
                    i + 1
                );
                rest = &rest[at + 4..];
            }
        }
    }
}
