//! What the assistant still asks about in Auto (G19 item 25, the PO's rule of 26/12/2026): a send
//! or a change on Teams, a delete outside the temporary folder, data that leaves the machine, and
//! the places of keys and of AHW. Any other write or program runs without a card.
// shortcut: the text of a command and of the scripts it runs is read, not what they do, so a
// path or a command put together at run time is not seen. A guard against mistakes, not a
// sandbox; a real limit needs the session to run under an account of its own.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::folders::{Places, native, network, paths_of, real};
use super::reads::{
    CLAUDE_OPEN, POWERSHELL_CONTENT, aims_at_key, closed_name, holds_key, may_be_key, wild,
};
use super::vars::{Filled, filled};
use super::{
    DELETES, DELETES_FIRST, KEYWORDS, LAUNCHERS, WRITERS, app_files, climbs, discards, is_runner,
    is_teams, name_of, order, parts, pycode, script_run, segments, teams_tool_writes, words,
    writes_teams,
};

const TEAMS: &str = "Lệnh gửi hoặc sửa trên Teams";
const DELETE: &str = "Lệnh xóa ngoài thư mục tạm";
const CLOSED: &str = "Lệnh đụng tới chỗ chứa khóa, mật khẩu, dữ liệu của AHW hoặc thư mục mạng";

/// A script longer than this is not one the assistant wrote for the task.
const LONGEST_SCRIPT: u64 = 1_000_000;
/// Files that hold no command, by their ending.
const DATA_ENDS: &[&str] = &[
    ".md", ".txt", ".json", ".jsonl", ".csv", ".html", ".css", ".svg", ".xml", ".toml", ".yaml",
    ".yml", ".scr",
];
const CODE_ENDS: &[&str] = &[".py", ".pyw", ".js", ".mjs", ".cjs", ".ts"];
const SHELL_ENDS: &[&str] = &[".sh", ".ps1", ".bat", ".cmd"];
/// Programs that go through all of a folder, or run another one on what they find.
const DEEP: &[&str] = &[
    "rg",
    "tar",
    "zip",
    "7z",
    "compress-archive",
    "robocopy",
    "xcopy",
    "xargs",
    "-recurse",
    "--recursive",
    "-exec",
    "-execdir",
];

/// Places of keys by the end of their path, for one whose start is put together at run time.
const KEY_PLACES: &[&str] = &[
    "appdata/local/google",
    "appdata/local/microsoft",
    "appdata/local/packages",
    "appdata/roaming/microsoft",
    "appdata/roaming/mozilla",
    "appdata/roaming/claude",
    "chrome/user data",
    "chrome/local state",
    "/environ",
];

/// Why `tool` still needs a card; `None` when it needs none. `why` is what the rules of the
/// folders said.
pub(super) fn reason(
    why: String,
    tool: &str,
    input: &Value,
    cwd: &Path,
    dirs: &[PathBuf],
    data_dir: &Path,
) -> Option<String> {
    let own: Vec<&Path> = if dirs.is_empty() {
        vec![cwd]
    } else {
        dirs.iter().map(PathBuf::as_path).collect()
    };
    let danger = Danger {
        places: Places::of(data_dir),
        own: (own.iter())
            .filter_map(|d| real(&d.to_string_lossy(), cwd))
            .collect(),
        temp: std::env::temp_dir(),
        cwd: cwd.to_owned(),
    };
    match tool {
        "Bash" | "Monitor" | "PowerShell" => {
            let command = input["command"].as_str().unwrap_or_default();
            danger.command(command, tool != "PowerShell", true)
        }
        _ if WRITERS.contains(&tool) => (paths_of(tool, input).into_iter())
            .find(|p| danger.closed(p, false, std::slice::from_ref(&danger.cwd)))
            .map(|p| format!("{p} ở chỗ chứa khóa, mật khẩu, dữ liệu của AHW hoặc thư mục mạng")),
        _ => Some(why),
    }
}

struct Danger {
    places: Places,
    own: Vec<Vec<String>>,
    temp: PathBuf,
    cwd: PathBuf,
}

impl Danger {
    /// `scripts`: also read the scripts the command runs.
    fn command(&self, command: &str, bash: bool, scripts: bool) -> Option<String> {
        let mut text = command.replace("\r\n", "\n");
        for quiet in [
            "2>/dev/null",
            ">/dev/null",
            "> /dev/null",
            "2>$null",
            "2>&1",
        ] {
            text = text.replace(quiet, " ");
        }
        let text = text.replace(" \\\n", " ").replace(" `\n", " ");
        if let Some(why) = app_files(&text) {
            return Some(why.to_owned());
        }
        let (shell, mut codes) = split_codes(&text, bash);
        let Filled {
            text: shell,
            unknown,
            values,
        } = filled(&shell, bash, &self.temp);

        // Text in quotes is a command of its own where a shell reads it again.
        let mut all = segments(&shell, true);
        let again = all.iter().flatten().any(|w| {
            let name = name_of(w);
            words::SHELLS.contains(&name.as_str()) || words::EVALUATORS.contains(&name.as_str())
        });
        // `x="teams.exe chat"; $x send`.
        let again = again || values.iter().any(|v| names_teams(v) && !is_teams(v));
        let again = again || bash && shell.contains('`') || shell.contains("$(");
        if again {
            all.extend(segments(&shell, false));
        }
        let readings: &[bool] = if again { &[true, false] } else { &[true] };
        let behind =
            names_teams(&text) && (unknown || all.iter().any(|s| may_send(s, &shell, bash)));
        if behind || writes_teams(&shell, readings) {
            return Some(TEAMS.to_owned());
        }
        if let Some(why) = order::leaks(&shell, bash) {
            return Some(format!("Lệnh {why}"));
        }
        let left = self.leaves(&shell, &all, bash);
        let mut heres = self.heres(&all, bash);
        if left.is_some() {
            // Nothing runs in the folder it started in.
            heres.remove(0);
        }
        let once = all.iter().filter(|s| moves(s).is_some()).count() == 1;
        let from = left.filter(|_| once);
        for segment in &all {
            let names: Vec<String> = segment.iter().map(|w| name_of(w)).collect();
            if discards(&names) || drops(&names) {
                return Some("Lệnh git đẩy mã hoặc bỏ thay đổi".to_owned());
            }
            if self.deletes(segment, &names, from.as_deref(), bash) {
                return Some(DELETE.to_owned());
            }
            if let Some(code) = inline_code(segment, &names) {
                codes.push(code);
            }
        }
        let low = shell.to_lowercase();
        if !bash && (low.contains("::delete(") || low.contains(".delete(")) {
            return Some(DELETE.to_owned());
        }
        all.push(values);
        if tells_secret(&shell) || self.touches(&all, &heres, bash) {
            return Some(CLOSED.to_owned());
        }
        if let Some(why) = codes.iter().find_map(|c| self.code(c, &heres)) {
            return Some(why);
        }
        if !scripts {
            return None;
        }
        all.iter().find_map(|s| self.script(s, &heres, bash))
    }

    /// What the code of a Python or Node program does.
    fn code(&self, code: &str, heres: &[PathBuf]) -> Option<String> {
        let low = code.to_lowercase();
        let runs = ["subprocess", "os.system", "popen", "spawn", "exec"]
            .iter()
            .any(|r| low.contains(r));
        if runs && (names_teams(code) || low.contains("--gui-chuoi") || low.contains("--nhan-don"))
        {
            return Some(TEAMS.to_owned());
        }
        if let Some(why) = order::code_leaks(&low) {
            return Some(format!("Lệnh {why}"));
        }
        if pycode::erases(code) {
            return Some(DELETE.to_owned());
        }
        // Only what is written as a path: `x.key` is a field.
        let named = (code.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`')))
            .filter(|w| w.contains(['/', '\\']) || w.starts_with('.'))
            .any(|w| self.closed(w, false, heres));
        named.then(|| CLOSED.to_owned())
    }

    /// What the script that a command runs does. The skills are judged by what they are told to
    /// do (`writes_teams`).
    fn script(&self, segment: &[String], heres: &[PathBuf], bash: bool) -> Option<String> {
        let code = script_run(segment).map(|(script, _)| script);
        let shell = segment.iter().enumerate().find_map(|(i, w)| {
            let name = name_of(w);
            let run = i == 0 || LAUNCHERS.contains(&name_of(&segment[0]).as_str());
            (run && SHELL_ENDS.iter().any(|e| name.ends_with(e))).then_some(w.as_str())
        });
        let script = code.or(shell)?;
        let path = heres.iter().find_map(|here| {
            let path = here.join(self.written(script, bash));
            path.is_file().then_some(path)
        })?;
        let at = real(&path.to_string_lossy(), &self.cwd)?;
        if at.windows(2).any(|w| w[0] == ".claude" && w[1] == "skills")
            || path.metadata().ok()?.len() > LONGEST_SCRIPT
        {
            return None;
        }
        let text = String::from_utf8_lossy(&std::fs::read(&path).ok()?).into_owned();
        match code {
            Some(_) => self.code(&text, heres),
            None => self.command(&text, name_of(script).ends_with(".sh"), false),
        }
    }

    /// Every folder the command may stand in.
    fn heres(&self, all: &[Vec<String>], bash: bool) -> Vec<PathBuf> {
        let mut heres = vec![self.cwd.clone()];
        for to in all.iter().filter_map(|s| moves(s)) {
            for i in 0..heres.len().min(8) {
                let next = heres[i].join(self.written(to, bash));
                if !heres.contains(&next) {
                    heres.push(next);
                }
            }
        }
        heres
    }

    /// The folder a command surely goes to before anything else: its first statement names one
    /// that is there.
    fn leaves(&self, shell: &str, all: &[Vec<String>], bash: bool) -> Option<PathBuf> {
        let first = all.first().filter(|s| moves(s).is_some())?;
        let shell = shell.trim_start_matches(|c: char| c.is_whitespace() || c == ';');
        let end = shell.find([';', '\n', '|', '&'])?;
        let sure = !shell[end..].starts_with('|')
            && (!shell[end..].starts_with('&') || shell[end..].starts_with("&&"));
        let to = self.cwd.join(self.written(moves(first)?, bash));
        (sure && !shell.starts_with(['(', '{']) && to.is_dir()).then_some(to)
    }

    fn deletes(
        &self,
        segment: &[String],
        names: &[String],
        here: Option<&Path>,
        bash: bool,
    ) -> bool {
        let copies = names.first().map(String::as_str);
        let each = matches!(copies, Some("%" | "foreach-object"));
        if names
            .iter()
            .any(|n| n == "-delete" || each && n == "delete")
            || copies == Some("robocopy") && names.iter().any(|n| n == "mir" || n == "purge")
            || copies == Some("rsync") && segment.iter().any(|w| w.starts_with("--delete"))
        {
            return true;
        }
        let word = names.iter().enumerate().position(|(i, n)| {
            DELETES.contains(&n.as_str()) || i == 0 && DELETES_FIRST.contains(&n.as_str())
        });
        let Some(word) = word else {
            return false;
        };
        let mut found = false;
        let mut rest = segment[word + 1..].iter();
        while let Some(w) = rest.next() {
            if matches!(w.to_lowercase().as_str(), "-erroraction" | "-ea") {
                rest.next();
            } else if !(w.starts_with('-') || !bash && w.len() <= 3 && w.starts_with('/')) {
                found = true;
                if !self.in_temp(w, here, bash) {
                    return true;
                }
            }
        }
        // `xargs rm`, `… | Remove-Item`: what is deleted is not said.
        !found
    }

    /// Whether `word` surely names something under the temporary folder.
    fn in_temp(&self, word: &str, here: Option<&Path>, bash: bool) -> bool {
        if word.contains(['$', '%', '`', '~']) || climbs(word) {
            return false;
        }
        let path = self.written(word, bash);
        let full = match Path::new(&path).is_absolute() {
            true => PathBuf::from(path),
            false => match here {
                Some(here) if !super::is_absolute(word) => here.join(path),
                _ => return false,
            },
        };
        let under = |temp: Option<Vec<String>>, at: Option<Vec<String>>| {
            (temp.zip(at)).is_some_and(|(t, a)| a.len() > t.len() && a.starts_with(&t))
        };
        let full = full.to_string_lossy();
        under(
            real(&self.temp.to_string_lossy(), &self.cwd),
            real(&full, &self.cwd),
        )
    }

    /// Whether a command names a closed place, or goes through a folder that holds one.
    fn touches(&self, all: &[Vec<String>], heres: &[PathBuf], bash: bool) -> bool {
        let deep = all.iter().any(|segment| {
            let names: Vec<String> = segment.iter().map(|w| name_of(w)).collect();
            let some = |list: &[&str]| names.iter().any(|n| list.contains(&n.as_str()));
            some(DEEP)
                || some(&["grep", "egrep", "fgrep", "cp"])
                    && (segment.iter()).any(|w| {
                        w.starts_with('-') && !w.starts_with("--") && w.contains(['r', 'R'])
                    })
        });
        // PowerShell goes through a folder in one command and reads what it finds in the next.
        let deep = deep
            || !bash
                && (all.iter().flatten())
                    .any(|w| POWERSHELL_CONTENT.contains(&w.to_lowercase().as_str()));
        if deep && heres.iter().any(|h| *h != self.cwd && self.wide(h)) {
            return true;
        }
        all.iter().flatten().any(|word| {
            let value = word.rsplit('=').next().unwrap_or_default();
            [word.as_str(), value]
                .into_iter()
                .chain(word.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'')))
                .any(|w| {
                    let w = w.trim_start_matches('@');
                    // `\s*$` of a pattern.
                    if bash && w.starts_with('\\') && !w.starts_with("\\\\") {
                        return false;
                    }
                    self.closed(w, bash, heres)
                        // Where it climbs to after a wildcard is not known.
                        || deep && wild(w) && climbs(w)
                        // `HEAD:.env`.
                        || w.rsplit_once(':').is_some_and(|(_, name)| {
 closed_name(name) || wild(name) && name.rsplit('/').next().is_some_and(|n| n.starts_with('.'))
 })
                        || (deep || wild(w))
                            && (super::is_absolute(w) || climbs(w) || w == ".")
                            && heres
                                .iter()
                                .any(|h| self.wide(&h.join(folder_of(&self.written(w, bash)))))
                })
        })
    }

    /// Whether keys or the data of AHW stand somewhere under `folder`.
    fn wide(&self, folder: &Path) -> bool {
        real(&folder.to_string_lossy(), &self.cwd)
            .is_some_and(|p| !self.mine(&p) && self.places.holds(&p))
    }

    fn mine(&self, path: &[String]) -> bool {
        self.own.iter().any(|d| path.starts_with(d))
    }

    /// Whether `word` names a closed place, from any of the folders `heres`.
    fn closed(&self, word: &str, bash: bool, heres: &[PathBuf]) -> bool {
        let word = word.trim_end_matches([',', ':', ')', ']']);
        if matches!(word, "" | "[" | "[[") || word.contains("://") {
            return false;
        }
        let share = word.replace('\\', "/");
        let host = share.strip_prefix("//").unwrap_or_default();
        if host.starts_with(|c: char| c.is_alphanumeric()) && host.contains('/') {
            return true;
        }
        let low = share.to_lowercase();
        if KEY_PLACES.iter().any(|k| low.contains(k)) {
            return true;
        }
        if closed_name(word) || low.contains(".claude/plugins") {
            return heres.iter().any(|here| {
                let full = here.join(self.written(word, bash));
                let mine = real(&full.to_string_lossy(), &self.cwd).is_some_and(|p| self.mine(&p));
                !(mine && full.exists())
            });
        }
        let path = self.written(word, bash);
        let absolute = Path::new(&path).is_absolute();
        if !absolute && !path.contains(['/', '\\']) && !wild(&path) {
            return false;
        }
        let hidden = |p: &str| p.len() > 1 && p.starts_with('.') && wild(p);
        if wild(&path) && (aims_at_key(&path) || absolute && path.split(['/', '\\']).any(hidden)) {
            return true;
        }
        let from = heres.get(..1).filter(|_| absolute).unwrap_or(heres);
        from.iter().any(|here| {
            let full = here.join(&path).to_string_lossy().into_owned();
            let at = real(&full, &self.cwd).unwrap_or_else(|| parts(&full, &[]));
            if self.mine(&at) {
                return false;
            }
            let last = path.rsplit(['/', '\\']).next().unwrap_or_default();
            let folder = PathBuf::from(folder_of(&full));
            network(&full)
                || at.first().is_some_and(|p| p.eq_ignore_ascii_case("unc"))
                || self.places.shuts(&at, CLAUDE_OPEN)
                || wild(last)
                    && match wild(&path[..path.len() - last.len()]) {
                        // Of the many `*/ai/*.json` of the orders none is a key.
                        true => may_be_key(last) && !last.to_lowercase().ends_with(".json"),
                        false => folder.is_dir() && holds_key(&folder, last),
                    }
        })
    }

    /// `word` as Windows writes it, with the temporary folder of Git Bash and the profile folder
    /// written out.
    fn written(&self, word: &str, bash: bool) -> String {
        let after = |start: &str| {
            let rest = word.strip_prefix(start)?;
            (rest.is_empty() || rest.starts_with(['/', '\\'])).then_some(rest)
        };
        if let (Some(rest), true) = (after("/tmp"), bash) {
            return format!(
                "{}{rest}",
                self.temp.to_string_lossy().trim_end_matches('\\')
            );
        }
        if let (Some(rest), Some(home)) = (after("~"), words::home()) {
            return format!("{home}{rest}");
        }
        native(word, bash)
    }
}

/// The folder before the first wildcard of `path`, or `path` when it has none.
fn folder_of(path: &str) -> String {
    let Some(star) = path.find(['*', '?', '[']) else {
        return path.to_owned();
    };
    match path[..star].rfind(['/', '\\']) {
        Some(slash) => path[..=slash].to_owned(),
        None => ".".to_owned(),
    }
}

/// Whether a command names a variable of the machine that holds a key, or lists them all.
fn tells_secret(shell: &str) -> bool {
    let up = shell.to_uppercase();
    ["$ENV:", "ENV:", "$"].iter().any(|sign| {
        up.match_indices(sign).any(|(at, _)| {
            let name: &str = up[at + sign.len()..]
                .trim_start_matches('{')
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .next()
                .unwrap_or_default();
            // `Env:` alone is the whole list; a variable of the command is in lower case.
            *sign == "ENV:" && name.is_empty() && !up[..at].ends_with(|c: char| c.is_alphanumeric())
                || ["_KEY", "_TOKEN", "_SECRET", "_PASSWORD"]
                    .iter()
                    .any(|e| name.ends_with(e))
        })
    })
}

/// Where `cd` goes.
fn moves(segment: &[String]) -> Option<&str> {
    let (first, rest) = segment.split_first()?;
    let known = ["cd", "pushd", "set-location", "sl", "push-location"];
    (known.contains(&name_of(first).as_str())).then_some(())?;
    (rest.iter())
        .map(String::as_str)
        .find(|w| !w.starts_with('-'))
}

/// Whether a text names a program of Teams.
fn names_teams(text: &str) -> bool {
    text.split(|c: char| {
        c.is_whitespace() || matches!(c, '"' | '\'' | '(' | ')' | ',' | ';' | '=' | '[' | ']')
    })
    .any(|w| {
        let name = name_of(w);
        is_teams(w)
            && (w.to_lowercase().ends_with(".exe") || !name.contains(['.', '_']))
            && name.contains(['-', '.'])
            || w.to_lowercase().ends_with("teams.exe")
    })
}

/// The other commands of git that drop what was changed.
fn drops(names: &[String]) -> bool {
    let has = |n: &str| names.iter().any(|w| w == n);
    has("git")
        && (has("restore")
            || has("checkout") && (has("--") || has("."))
            || has("stash") && (has("drop") || has("clear"))
            || has("branch") && has("-d"))
}

/// Whether a command whose program is in a variable sends, if that is the program of Teams.
fn may_send(segment: &[String], shell: &str, bash: bool) -> bool {
    segment.iter().enumerate().any(|(i, w)| {
        let runs = segment[..i].iter().all(|b| {
            LAUNCHERS.contains(&name_of(b).as_str())
                || b.starts_with(|c: char| c == '-' || c.is_ascii_digit())
                || KEYWORDS.contains(&b.as_str())
        });
        let mut words = segment[i..].to_vec();
        // PowerShell runs what a variable names only after `&` or a dot.
        let called = bash
            || ["& ", "&", ". "]
                .iter()
                .any(|c| shell.contains(&format!("{c}{w}")));
        let list = segment.get(i + 1).is_some_and(|n| n == "in");
        runs && called && !list && w.starts_with('$') && w.len() > 1 && {
            words[0] = "teams.exe".to_owned();
            words.len() > 1 && teams_tool_writes(&words)
        }
    })
}

/// The code after `-c` or `-e` of Python or Node.
fn inline_code(segment: &[String], names: &[String]) -> Option<String> {
    let runner = names.iter().position(|n| is_runner(n))?;
    let option =
        (segment[runner..].iter()).position(|w| words::CODE_OPTIONS.contains(&w.as_str()))?;
    segment.get(runner + option + 1).cloned()
}

/// `command` without the texts it hands to a program or writes to a file, and those that are
/// code. A text that a shell may run stays in the command.
fn split_codes(command: &str, bash: bool) -> (String, Vec<String>) {
    let (mut shell, mut codes) = (String::new(), Vec::new());
    let mut lines = command.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        shell.push_str(line);
        let Some(end) = (if bash { marker(line) } else { opening(line) }) else {
            continue;
        };
        let mut body = String::new();
        let mut after = "";
        for next in lines.by_ref() {
            if bash && next.trim_end_matches('\n').trim_start_matches('\t') == end {
                break;
            }
            if !bash && next.starts_with(end.as_str()) {
                after = next;
                break;
            }
            body.push_str(next);
        }
        let around = format!("{line} {after}").to_lowercase();
        let ends = |list: &[&str]| {
            (around.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ';' | '|'))).any(
                |w| {
                    list.iter().any(|e| w.ends_with(e))
                        || list == CODE_ENDS && is_runner(&name_of(w))
                },
            )
        };
        if ends(SHELL_ENDS) {
            shell.push_str(&body);
        } else if ends(CODE_ENDS) {
            codes.push(body);
        } else if !ends(DATA_ENDS) {
            // Only a shell reads what it cannot be told apart from: `bash <<E`, a variable.
            shell.push_str(&body);
        }
        shell.push_str(after);
    }
    if let Some(cut) = (!codes.is_empty() && !bash).then_some("@'") {
        shell = shell.replace(cut, " ").replace("'@", " ");
    }
    let mut spans = Vec::new();
    for (span, code) in pycode::codes(&shell, bash) {
        spans.push((span, "x".to_owned()));
        codes.push(code);
    }
    (words::replace(&shell, &spans), codes)
}

/// The word that ends the here-document a line opens.
fn marker(line: &str) -> Option<String> {
    let at = line.find("<<")?;
    let rest = line[at + 2..].trim_start_matches('-').trim_start();
    if rest.starts_with('<') {
        return None;
    }
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''));
    let rest = quote.map_or(rest, |q| rest.trim_start_matches(q));
    let word: String = (rest.chars())
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!word.is_empty()).then_some(word)
}

/// What ends the here-string a line of PowerShell opens.
fn opening(line: &str) -> Option<String> {
    let line = line.trim_end();
    ["'", "\""]
        .iter()
        .find(|q| line.ends_with(&format!("@{q}")))
        .map(|q| format!("{q}@"))
}
