//! A skill script knows only `--thu` and ignores every other flag, so nothing else makes its
//! run a trial (G19-172 to G19-175).

use std::path::{Path, PathBuf};

use ahw_core::claude::guard::{Guard, check, check_order};
use serde_json::json;

const SHELLS: [&str; 2] = ["Bash", "PowerShell"];

fn both(tool: &str, text: &str) -> (Guard, Guard) {
    let dirs = [PathBuf::from("C:/don")];
    let input = json!({ "command": text });
    let data = Path::new("C:/data");
    (
        check(tool, &input, &dirs[0], &dirs, data),
        check_order(tool, &input, &dirs[0], &dirs, data),
    )
}

/// The normal guard asks and an order session is refused.
fn stopped(commands: &[&str]) {
    let mut wrong = Vec::new();
    for text in commands {
        for tool in SHELLS {
            let (plain, order) = both(tool, text);
            if !matches!(plain, Guard::Ask(_)) || !matches!(order, Guard::Deny(_)) {
                wrong.push(format!("{tool} {text}: {plain:?} / {order:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn free(commands: &[&str]) {
    let mut wrong = Vec::new();
    for text in commands {
        for tool in SHELLS {
            let (plain, order) = both(tool, text);
            if plain != Guard::Pass || order != Guard::Pass {
                wrong.push(format!("{tool} {text}: {plain:?} / {order:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn g19_172_only_thu_makes_a_script_run_a_trial() {
    stopped(&[
        "python -I C:/don/s/ahw_teams.py gui-tin x.json --dry-run",
        "python -I C:/don/s/ahw_teams.py gui-tin x.json --help",
        "python C:/don/s/ahw_teams.py sua-don x.json --version",
        "py -3 C:/don/s/ahw_teams.py dinh-tep a.pdf --dry-run",
        "node C:/don/s/teams.js gui-tin x.json --dry-run",
        "python -I C:/don/s/ahw_teams.py gui-tin x.json",
        "python -m x_teams chat send hi --dry-run",
        "C:/don/s/ahw_teams.py gui-tin x.json --dry-run",
        "cmd /c \"python C:/don/s/ahw_teams.py gui-tin x.json --dry-run\"",
        "python C:/don/s/ahw_teams.py gui-tin x.json --dry-run -- --thu",
        "python C:/don/s/ahw_teams.py gui-tin x.json # --thu",
        "python C:/don/s/ahw_teams.py gui-tin a --thu; python C:/don/s/ahw_teams.py gui-tin a",
        "python C:/don/s/lamdon.py --nhan-don 7 --dry-run",
        "node C:/don/s/gui.js --gui-chuoi-don 7 --dry-run",
    ]);
}

#[test]
fn g19_173_interpreter_options_and_other_names_do_not_hide_a_send() {
    stopped(&[
        "python -X utf8 C:/don/s/ahw_teams.py gui-tin x.json",
        "python -W ignore C:/don/s/ahw_teams.py gui-tin x.json",
        "pythonw C:/don/s/ahw_teams.py gui-tin x.json",
        "python3.12 C:/don/s/ahw_teams.py gui-tin x.json",
        "python -I C:/don/s/send.py gui-tin x.json",
        "py C:/don/s/a.py dinh-tep a.pdf --dry-run",
        "uv run python C:/don/s/send.py sua-don x.json",
    ]);
}

#[test]
fn g19_174_a_trial_and_a_read_stay_free() {
    free(&[
        "python -I C:/don/s/ahw_teams.py gui-tin x.json --thu",
        "python -X utf8 C:/don/s/ahw_teams.py sua-don x.json --thu",
        "python C:/don/s/send.py dinh-tep a.pdf --thu",
        "python C:/don/s/ahw_teams.py --help",
        "python C:/don/s/ahw_teams.py list --dry-run",
        "python C:/don/s/lamdon.py --nhan-don 7 --thu",
        "python -m pytest tests/test_teams.py",
        "rg gui-tin C:/don/ahw_teams.py",
    ]);
}

#[test]
fn g19_175_the_teams_program_starting_or_sending_a_check() {
    for verb in ["start", "send-check"] {
        for exe in ["cli-anything-ohta-teams.exe", "cli-anything-ohta-teams"] {
            stopped(&[&format!("{exe} lamdon {verb} 7")]);
            // A known program keeps its own trial flag.
            free(&[&format!("{exe} lamdon {verb} 7 --dry-run")]);
        }
    }
}
