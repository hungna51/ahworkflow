//! What the assistant still asks about in Auto (G19 item 25, the PO's rule of 26/12/2026): a send
//! or a change on Teams, a delete outside the temporary folder, data that leaves the machine, and
//! the places of keys and of AHW. Any other write or program runs without a card.
// shortcut: the text of a command and of the scripts it runs is read, not what they do, so a
// path or a command put together at run time is not seen. A guard against mistakes, not a
// sandbox; a real limit needs the session to run under an account of its own.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::folders::{Places, native, network, paths_of, real};
use super::reads::{
    CLAUDE_OPEN, POWERSHELL_CONTENT, aims_at_key, closed_name, holds_key, may_be_key, wild,
};
use super::vars::{Filled, filled};
use super::{
    DELETES, DELETES_FIRST, KEYWORDS, LAUNCHERS, SEND_TOOLS, WEB, WRITERS, app_files, calls,
    climbs, discards, is_runner, is_teams, name_of, order, parts, pycode, script_run, segments,
    teams_tool_writes, words, writes_teams,
};

const TEAMS: &str = "Lệnh gửi hoặc sửa trên Teams";
const DELETE: &str = "Lệnh xóa ngoài thư mục tạm";
const CLOSED: &str = "Lệnh đụng tới chỗ chứa khóa, mật khẩu, dữ liệu của AHW hoặc thư mục mạng";

/// A script longer than this is not one the assistant wrote for the task.
const LONGEST_SCRIPT: u64 = 200_000;
/// A command that goes to more folders than this is asked about: it takes too long to read.
const MOST_FOLDERS: usize = 24;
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
    "ohta_tool/teams/token",
    "settings.local.json",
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
        plugins: real(&data_dir.join("plugins").to_string_lossy(), cwd),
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
    /// The plugins of AHW: programs that it runs.
    plugins: Option<Vec<String>>,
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
        let text = without_messages(&text);
        let (shell, mut codes) = split_codes(&text, bash);
        if let Some(why) = (std::iter::once(&shell).chain(&codes)).find_map(|t| app_files(t)) {
            return Some(why.to_owned());
        }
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
        if heres.len() >= MOST_FOLDERS {
            return Some(CLOSED.to_owned());
        }
        let goes =
            |s: &&Vec<String>| (s.first()).is_some_and(|w| MOVERS.contains(&name_of(w).as_str()));
        let once = all.iter().filter(goes).count() == 1;
        let from = left.filter(|_| once);
        for segment in &all {
            let names: Vec<String> = segment.iter().map(|w| name_of(w)).collect();
            if discards(&names) || drops(&names) {
                return Some("Lệnh git đẩy mã hoặc bỏ thay đổi".to_owned());
            }
            if sends_out(&names, segment) {
                return Some("Lệnh gửi dữ liệu ra ngoài".to_owned());
            }
            if renames_teams(segment, &names, &text) {
                return Some(TEAMS.to_owned());
            }
            // What comes from the net runs unread.
            if names.len() == 1
                && matches!(names[0].as_str(), "bash" | "sh" | "iex")
                && all
                    .iter()
                    .flatten()
                    .any(|w| WEB.contains(&name_of(w).as_str()))
            {
                return Some("Lệnh chạy mã tải từ mạng".to_owned());
            }
            if tells_all(&names) {
                return Some(CLOSED.to_owned());
            }
            if self.deletes(segment, &names, from.as_deref(), bash) {
                return Some(DELETE.to_owned());
            }
            if let Some(code) = inline_code(segment, &names) {
                codes.push(code);
            }
        }
        let low = shell.to_lowercase();
        let deletes = [
            "delete(",
            "deletefile(",
            "deletefolder(",
            "deletedirectory(",
        ];
        if (!bash || low.contains("powershell") || low.contains("pwsh"))
            && (deletes.iter())
                .any(|d| low.contains(&format!(".{d}")) || low.contains(&format!(":{d}")))
        {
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
        let runs = ["subprocess", "system", "popen", "spawn", "exec"]
            .iter()
            .any(|r| low.contains(r));
        let sends = ["--gui-chuoi", "--nhan-don"]
            .iter()
            .any(|f| low.contains(f))
            || (SEND_TOOLS.iter())
                .any(|t| low.contains(&format!("'{t}'")) || low.contains(&format!("\"{t}\"")));
        let lines = if runs { calls::calls(code) } else { Vec::new() };
        // Each program it runs must be plainly a read of Teams.
        let reads = !lines.is_empty() && lines.iter().all(|l| reads_teams(l));
        if sends && (runs || low.contains("ahw_teams")) || runs && names_teams(code) && !reads {
            return Some(TEAMS.to_owned());
        }
        if let Some(why) = lines.iter().find_map(|l| self.command(l, true, false)) {
            return Some(why);
        }
        // It only writes an address.
        if let Some(why) = order::code_leaks(&low.replace("urllib.parse", "")) {
            return Some(format!("Lệnh {why}"));
        }
        if ["paramiko", "ftplib", "smtplib"]
            .iter()
            .any(|m| low.contains(m))
        {
            return Some("Lệnh gửi dữ liệu ra ngoài".to_owned());
        }

        if pycode::erases(code) {
            return Some(DELETE.to_owned());
        }
        let slashes = low.replace("\\\\", "/").replace('\\', "/");
        if KEY_PLACES
            .iter()
            .any(|k| *k != "/environ" && slashes.contains(k))
            || slashes.contains("user data") && slashes.contains("chrome")
            || reads_secret(code)
        {
            return Some(CLOSED.to_owned());
        }
        // Only what is written as a path: `x.key` is a field.
        let named = (code.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`')))
            .filter(|w| w.contains(['/', '\\']) || w.starts_with('.'))
            .collect::<BTreeSet<_>>();
        let named = (named.iter()).any(|w| {
            self.closed(w, false, heres)
                || w.starts_with("\\\\\\\\") && self.closed(&w.replace("\\\\", "\\"), false, heres)
        });
        named.then(|| CLOSED.to_owned())
    }

    /// What the script that a command runs does. The skills are judged by what they are told to
    /// do (`writes_teams`).
    fn script(&self, segment: &[String], heres: &[PathBuf], bash: bool) -> Option<String> {
        let code = script_run(segment).map(|(script, _)| script);
        let shell = segment.iter().enumerate().find_map(|(i, w)| {
            let name = name_of(w);
            let first = name_of(&segment[0]);
            let run = i == 0 || LAUNCHERS.contains(&first.as_str()) || first == "source";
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
        let text = decoded(&std::fs::read(&path).ok()?);
        if let Some(why) = app_files(&text) {
            return Some(why.to_owned());
        }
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
                if heres.len() < MOST_FOLDERS && !heres.contains(&next) {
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
        if copies == Some("find") && names.iter().any(|n| n == "-delete") {
            let from: Vec<_> = (segment[1..].iter())
                .take_while(|w| !w.starts_with(['-', '!']))
                .collect();
            return from.is_empty() || !from.iter().all(|w| self.in_temp(w, here, bash));
        }
        if names
            .iter()
            .any(|n| n == "-delete" || each && n == "delete")
            || copies == Some("robocopy")
                && (names.iter()).any(|n| ["mir", "purge", "mov", "move"].contains(&n.as_str()))
            || names.iter().any(|n| {
                ["rimraf", "clear-recyclebin", "-sdel", "--remove-files"].contains(&n.as_str())
            })
            || copies == Some("truncate")
            || copies == Some("zip")
                && (segment.iter())
                    .any(|w| w.starts_with('-') && !w.starts_with("--") && w.contains('m'))
            || copies == Some("perl") && segment.iter().any(|w| w.contains("unlink"))
            || matches!(copies, Some("reg" | "schtasks")) && names.iter().any(|n| n == "delete")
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
        if word.contains(['%', '`', '~']) || climbs(word) {
            return false;
        }
        // Of `/tmp/x/a$i.png` the folder is enough.
        let word = match word.find('$') {
            Some(at) => match word[..at].rfind(['/', '\\']) {
                // `$x` alone may be empty.
                Some(slash) if slash + 1 < at || is_file(&word[slash + 1..]) => &word[..slash],
                _ => return false,
            },
            None => word,
        };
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
        let words: BTreeSet<&String> = all.iter().flatten().collect();
        words.into_iter().any(|word| {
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
        if let Some(at) = share
            .strip_prefix("//")
            .filter(|r| !r.starts_with(['?', '.']))
        {
            // `\\A\d` of a pattern and `//a/b` of a comment are no machine.
            let mut names = at.split('/');
            let host = names.next().unwrap_or_default();
            return host.len() > 1
                && (host.chars()).all(|c| c.is_ascii_alphanumeric() || "._-$".contains(c))
                && (names.next()).is_some_and(|n| n.starts_with(|c: char| c.is_alphanumeric()));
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
            if (self.plugins.as_ref()).is_some_and(|p| at.starts_with(p)) {
                return true;
            }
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
    if up.contains("GETENVIRONMENTVARIABLES(")
        || up.contains("GETENVIRONMENTVARIABLE(") && reads_secret(shell)
    {
        return true;
    }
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
        let w = &w.replace('*', "");
        let name = name_of(w);
        w.starts_with('$') && w.to_lowercase().contains("teams")
            || is_teams(w)
                && (w.to_lowercase().ends_with(".exe") || !name.contains(['.', '_']))
                && name.contains(['-', '.'])
            || w.to_lowercase().ends_with("teams.exe")
    })
}

/// The commands that change the folder a command stands in.
const MOVERS: &[&str] = &[
    "cd",
    "chdir",
    "pushd",
    "popd",
    "sl",
    "set-location",
    "push-location",
    "pop-location",
];

/// Why a tool that writes asks in a folder of its own: it would change how Claude Code or a
/// plugin of AHW runs.
pub(super) fn own_settings(
    tool: &str,
    input: &Value,
    plugin: &dyn Fn(&str) -> bool,
) -> Option<String> {
    paths_of(tool, input).into_iter().find_map(|path| {
        if plugin(path) {
            return Some(format!("{path} là plugin của AHW"));
        }
        let low = format!("/{}", path.to_lowercase().replace('\\', "/"));
        let next = low.split("/.claude/").nth(1)?.split('/').next()?;
        let open = CLAUDE_OPEN.contains(&next) && next != "plugins";
        (!open).then(|| format!("{path} là cài đặt của Claude Code"))
    })
}

/// The bytes of a script as text: Windows PowerShell writes UTF-16.
fn decoded(bytes: &[u8]) -> String {
    match bytes.strip_prefix(&[0xff, 0xfe]) {
        Some(wide) => {
            let units = wide.as_chunks().0.iter().map(|b| u16::from_le_bytes(*b));
            String::from_utf16_lossy(&units.collect::<Vec<_>>())
        }
        None => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// `text` without the messages of `git commit`, which run nothing.
fn without_messages(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find("commit") {
        let (before, after) = rest.split_at(at + "commit".len());
        out.push_str(before);
        rest = after;
        if !before.contains("git") {
            continue;
        }
        for flag in ["-m ", "-am ", "--message ", "--message="] {
            let Some(at) = rest.find(flag) else { continue };
            let from = at + flag.len();
            let Some(quote) = rest[from..]
                .chars()
                .next()
                .filter(|c| matches!(c, '"' | '\''))
            else {
                continue;
            };
            // Another command may stand before it, and a message may run one.
            let Some(len) = rest[from + 1..].find(quote) else {
                continue;
            };
            let message = &rest[from + 1..from + 1 + len];
            if rest[..at].contains([';', '|', '&', '\n'])
                || message.contains(['`', '\\'])
                || message.contains("$(")
            {
                continue;
            }
            out.push_str(&rest[..from]);
            out.push('x');
            rest = &rest[from + len + 2..];
        }
    }
    out + rest
}

/// Whether a line that code runs is a program of Teams, or one that is not known, told to read.
fn reads_teams(line: &str) -> bool {
    let all = segments(line, true);
    let [words] = all.as_slice() else {
        return false;
    };
    let mut words = words.clone();
    let program = (words.first()).is_some_and(|w| w.starts_with('$') || is_teams(w));
    program && words.len() > 1 && {
        words[0] = "teams.exe".to_owned();
        !teams_tool_writes(&words)
    }
}

/// Whether code reads a variable of the machine that holds a key.
fn reads_secret(code: &str) -> bool {
    let low = code.to_lowercase();
    ["environ", "getenv", "process.env", "getenvironmentvariable"]
        .iter()
        .any(|r| low.contains(r))
        && (code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))).any(|w| {
            ["_KEY", "_TOKEN", "_SECRET", "_PASSWORD"]
                .iter()
                .any(|e| w.ends_with(e))
        })
}

/// A command that shows the variables of the machine or a sign-in, or changes how Claude Code
/// asks.
fn tells_all(names: &[String]) -> bool {
    let has = |list: &[&str]| names.iter().any(|n| list.contains(&n.as_str()));
    match names.first().map(String::as_str) {
        Some("printenv") => true,
        Some("env") => names.len() == 1,
        Some("gh") => has(&["auth"]) && has(&["token"]),
        Some("git") => has(&["credential"]),
        Some("claude") => has(&[
            "config",
            "mcp",
            "plugin",
            "--dangerously-skip-permissions",
            "--permission-mode",
        ]),
        _ => false,
    }
}

/// A command, besides those of `order::leaks`, that sends something off this machine.
fn sends_out(names: &[String], segment: &[String]) -> bool {
    let has = |list: &[&str]| names.iter().any(|n| list.contains(&n.as_str()));
    let Some(first) = names.first() else {
        return false;
    };
    match first.as_str() {
        "gh" if names.get(1).is_some_and(|n| n == "api") => {
            has(&["-x", "--method", "-f", "--field", "--raw-field", "--input"])
        }
        "gh" => {
            names.len() > 1
                && !has(&[
                    "view",
                    "list",
                    "status",
                    "diff",
                    "checks",
                    "clone",
                    "checkout",
                    "download",
                    "watch",
                    "search",
                    "--help",
                    "--version",
                    "help",
                ])
        }
        // `host:folder`, and not the letter of a drive.
        "rsync" => segment.iter().any(|w| w.find(':').is_some_and(|at| at > 1)),
        "rclone" | "aws" | "gcloud" | "az" => true,
        "npm" | "cargo" | "pnpm" | "yarn" => has(&["publish"]),
        "docker" => has(&["push"]),
        "start-bitstransfer" => has(&["upload"]),
        "copy-item" | "cp" => has(&["-tosession"]),
        "invoke-command" | "icm" => has(&["-computername", "-session"]),
        // What it sends is in a list.
        "curl" => segment
            .iter()
            .any(|w| w.contains("[@]") || w.contains("$(")),
        _ => false,
    }
}

/// A program of Teams that gets another name, or that `find` runs.
fn renames_teams(segment: &[String], names: &[String], text: &str) -> bool {
    let renames = ["alias", "set-alias", "new-alias", "sal", "nal"];
    (names.first()).is_some_and(|n| renames.contains(&n.as_str())) && names_teams(text)
        || names.iter().any(|n| n == "-exec" || n == "-execdir")
            && segment.iter().any(|w| names_teams(w))
}

/// `a.rs`, and not `v1.2`.
fn is_file(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(stem, end)| {
        !stem.is_empty()
            && !name.starts_with('-')
            && (1..=5).contains(&end.len())
            && end.chars().all(|c| c.is_ascii_alphabetic())
    })
}

/// The other commands of git that drop what was changed.
fn drops(names: &[String]) -> bool {
    let has = |n: &str| names.iter().any(|w| w == n);
    has("git")
        && (has("restore") && (!has("--staged") || has("--worktree"))
            || (has("checkout") || has("switch"))
                && (has("--")
                    || has(".")
                    || has("-f")
                    || has("--force")
                    || has("--discard-changes"))
            || has("checkout") && names.iter().any(|n| is_file(n))
            || has("worktree") && has("remove") && (has("-f") || has("--force"))
            || has("reset") && (has("--merge") || has("--keep"))
            || has("tag") && has("-d")
            || has("--abort")
            || has("stash") && (has("drop") || has("clear"))
            || has("branch") && has("-d"))
}

/// Whether a command whose program is in a variable sends, if that is the program of Teams.
fn may_send(segment: &[String], shell: &str, bash: bool) -> bool {
    segment.iter().enumerate().any(|(i, w)| {
        if !w.starts_with('$') || w.len() < 2 {
            return false;
        }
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
        runs && called && !list && {
            words[0] = "teams.exe".to_owned();
            words.len() > 1 && teams_tool_writes(&words)
        }
    })
}

/// The code after `-c` or `-e` of Python or Node.
fn inline_code(segment: &[String], names: &[String]) -> Option<String> {
    let runner = names
        .iter()
        .position(|n| is_runner(n) || n.starts_with('$'))?;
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
        let message = around.contains("git ") && around.contains("commit");
        if message {
        } else if ends(SHELL_ENDS) {
            shell.push_str(&body);
        } else if ends(CODE_ENDS) {
            codes.push(body);
        } else if !ends(DATA_ENDS) {
            // Only a shell reads what it cannot be told apart from: `bash <<E`, a variable.
            shell.push_str(&body);
            codes.push(body);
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
