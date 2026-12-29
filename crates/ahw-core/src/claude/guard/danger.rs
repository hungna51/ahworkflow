//! What the assistant still asks about in Auto (G25 item 5): a delete that cannot be had back,
//! keys and passwords, and a send on Teams or Lists that no skill opened in the chat lets
//! through. Any other write, program or use of the net runs without a card.
// shortcut: the text of a command and of the scripts it runs is read, not what they do, so a
// path or a command put together at run time is not seen. A guard against mistakes, not a
// sandbox; a real limit needs the session to run under an account of its own.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::folders::{Places, native, network, paths_of, real};
use super::plain::plain;
use super::reads::{
    CLAUDE_OPEN, POWERSHELL_CONTENT, aims_at_key, closed_name, holds_key, may_be_key, wild,
};
use super::vars::{Filled, filled};
use super::{
    DELETES, DELETES_FIRST, KEYWORDS, LAUNCHERS, SEND_TOOLS, Send, WEB, WRITERS, calls, climbs,
    gate, is_runner, is_teams, name_of, order, parts, pycode, script_run, segments, sends,
    teams_tool_writes, teams_writes, words,
};

const TEAMS: &str = "Lệnh gửi hoặc sửa trên Teams";
const DELETE: &str = "Lệnh xóa ngoài thư mục tạm";
const LOST: &str = "Lệnh git làm mất phần chưa lưu hoặc lịch sử đã đẩy";
const CLOSED: &str = "Lệnh đụng tới chỗ chứa khóa, mật khẩu";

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
/// Words of the program of Teams that change something there.
const CHANGES: &[&str] = &[
    "send",
    "reply",
    "edit",
    "assign",
    "pin",
    "upload",
    "delete",
    "remove",
    "react",
    "post",
    "create",
    "update",
    "mark",
    "start",
    "send-check",
    "send-done",
];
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
    may: &[Send],
) -> Option<String> {
    let danger = Danger::new(cwd, dirs, data_dir, may);
    match tool {
        "Bash" | "Monitor" | "PowerShell" => {
            let command = input["command"].as_str().unwrap_or_default();
            danger.command(command, tool != "PowerShell", true)
        }
        "Read" | "Grep" | "Glob" | "LS" => {
            let here = std::slice::from_ref(&danger.cwd);
            let base = danger.cwd.join(input["path"].as_str().unwrap_or_default());
            let found = base.join(input["pattern"].as_str().unwrap_or_default());
            let through = match tool {
                "Grep" => danger.wide(&base),
                "Glob" => {
                    danger.wide(&base) || danger.closed(&found.to_string_lossy(), false, here)
                }
                _ => false,
            };
            (through
                || paths_of(tool, input)
                    .iter()
                    .any(|p| danger.closed(p, false, here)))
            .then_some(why)
        }
        _ if WRITERS.contains(&tool) => sends::changed(tool, input, cwd).or_else(|| {
            (paths_of(tool, input).into_iter())
                .find(|p| danger.closed(p, false, std::slice::from_ref(&danger.cwd)))
                .map(|p| format!("{p} ở chỗ chứa khóa, mật khẩu"))
        }),
        _ => Some(why),
    }
}

/// [`reason`] of Python or Node code that a tool runs.
pub(super) fn code(
    code: &str,
    cwd: &Path,
    dirs: &[PathBuf],
    data_dir: &Path,
    may: &[Send],
) -> Option<String> {
    if let Some(why) = gate::named(code) {
        return Some(why.to_owned());
    }
    Danger::new(cwd, dirs, data_dir, may).code(code, &[cwd.to_owned()])
}

/// Whether `path` is, holds or lies in a place of keys, or what says how the assistant works.
pub(super) fn keeps_keys(path: &Path, data_dir: &Path) -> bool {
    let danger = Danger {
        places: Places::of_keys(data_dir),
        own: Vec::new(),
        temp: temp_dir(),
        cwd: PathBuf::new(),
        data: data_dir.to_owned(),
        may: &[],
    };
    let text = path.to_string_lossy();
    let data = real(&data_dir.to_string_lossy(), Path::new("")).unwrap_or_default();
    let within = real(&text, Path::new(""));
    let within = within.as_deref().and_then(|p| p.strip_prefix(&*data));
    if within.and_then(|p| p.first()).is_some_and(|first| {
        ["assistant", "plugins", "donai"].contains(&first.to_lowercase().as_str())
    }) {
        return true;
    }
    danger.closed(&text, false, &[PathBuf::new()])
        || gate::named(&text).is_some()
        || real(&text, Path::new("")).is_none_or(|at| danger.places.holds(&at))
}

/// The temporary folder by its long name. Windows may give `C:\Users\NGUYEN~1\…`, and a word with
/// a `~` is never taken for it: a delete there would ask, and a move into it would not.
fn temp_dir() -> PathBuf {
    let given = std::env::temp_dir();
    let long = given.canonicalize().ok().and_then(|p| {
        let text = p.to_str().filter(|t| !network(t))?;
        Some(PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text)))
    });
    long.unwrap_or(given)
}

struct Danger<'a> {
    places: Places,
    own: Vec<Vec<String>>,
    temp: PathBuf,
    cwd: PathBuf,
    data: PathBuf,
    /// What the skills opened in the chat let it send.
    may: &'a [Send],
}

impl<'a> Danger<'a> {
    fn new(cwd: &Path, dirs: &[PathBuf], data_dir: &Path, may: &'a [Send]) -> Self {
        let own: Vec<&Path> = if dirs.is_empty() {
            vec![cwd]
        } else {
            dirs.iter().map(PathBuf::as_path).collect()
        };
        Self {
            places: Places::of_keys(data_dir),
            own: (own.iter())
                .filter_map(|d| real(&d.to_string_lossy(), cwd))
                .collect(),
            temp: temp_dir(),
            cwd: cwd.to_owned(),
            data: data_dir.to_owned(),
            may,
        }
    }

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
        if let Some(why) = gate::named(&text) {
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
            words::SHELLS.contains(&name.as_str())
                || words::EVALUATORS.contains(&name.as_str())
                || name == "ssh"
        });
        // `x="teams.exe chat"; $x send`.
        let again = again || values.iter().any(|v| names_teams(v) && !is_teams(v));
        let again = again || bash && shell.contains('`') || shell.contains("$(");
        if again {
            all.extend(segments(&shell, false));
        }
        let readings: &[bool] = if again { &[true, false] } else { &[true] };
        let behind = may_change(&text)
            && names_teams(&text)
            && (unknown || all.iter().any(|s| may_send(s, &shell, bash)));
        let told = |s: &Option<Send>| s.is_some_and(|s| self.may.contains(&s));
        // What is written out goes by its own words, a variable by those of the whole text.
        let writes = may_change(&text) || !shell.contains('$');
        if behind || writes && !teams_writes(&shell, readings).iter().all(told) {
            return Some(TEAMS.to_owned());
        }
        if let Some(why) = order::office(&shell) {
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
            if loses(segment, &names) {
                return Some(LOST.to_owned());
            }
            if deletes_on_net(segment, &names) {
                return Some("Lệnh xóa dữ liệu ở máy khác".to_owned());
            }
            if renames_teams(segment, &names, &text) {
                return Some(TEAMS.to_owned());
            }
            if order::hidden(segment, &names) {
                return Some("Lệnh bị giấu hoặc chạy AHWorkflow".to_owned());
            }
            if tells_all(&names) {
                return Some(CLOSED.to_owned());
            }
            if self.deletes(segment, &names, from.as_deref(), bash)
                || self.moves_to_temp(segment, &names, from.as_deref(), bash)
                || script_run(segment).is_some() && self.drops_rows(segment, &text, &heres, bash)
            {
                return Some(DELETE.to_owned());
            }
            let at = |w: &str| {
                let to = self.written(w, bash);
                heres.iter().map(|h| h.join(&to)).collect()
            };
            if gate::copies(segment, at) {
                return Some("Lệnh đụng tới việc skill được gửi không hỏi".to_owned());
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
        all.push(values.clone());
        let mut named = all.clone();
        if bash {
            let shell = plain(&shell);
            named = (readings.iter())
                .flat_map(|quotes| segments(&shell, *quotes))
                .collect();
            named.push(values);
        }
        if tells_secret(&shell) || self.touches(&named, &heres, bash) {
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
        if sends && (runs || low.contains("ahw_teams"))
            || runs && names_teams(code) && may_change(code) && !reads
        {
            return Some(TEAMS.to_owned());
        }
        if let Some(why) = lines.iter().find_map(|l| self.command(l, true, false)) {
            return Some(why);
        }
        if let Some(why) = order::office(code) {
            return Some(format!("Lệnh {why}"));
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
            || prints_all(code)
        {
            return Some(CLOSED.to_owned());
        }
        // Only what is written as a path: `x.key` is a field.
        let named = (code.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`')))
            .filter(|w| w.contains(['/', '\\']) || w.starts_with('.'))
            // The `\**\*` that is put behind a folder names nothing by itself.
            .filter(|w| !w.starts_with('\\') || !w.trim_matches(['\\', '*']).is_empty())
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
        if let Some(why) = gate::named(&text) {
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

    /// A move to the temporary folder: from there it would go without a card.
    fn moves_to_temp(
        &self,
        segment: &[String],
        names: &[String],
        here: Option<&Path>,
        bash: bool,
    ) -> bool {
        let moves = ["mv", "move", "move-item", "mi"];
        let words: Vec<_> = (segment.iter().skip(1))
            .filter(|w| !w.starts_with('-'))
            .collect();
        let (true, Some((to, from))) = (
            names.first().is_some_and(|n| moves.contains(&n.as_str())),
            words.split_last(),
        ) else {
            return false;
        };
        let inside = |w: &str| self.in_temp(&format!("{}/x", w.trim_end_matches('/')), here, bash);
        inside(to) && !from.iter().all(|w| self.in_temp(w, here, bash))
    }

    /// Whether a script is told to drop or merge rows of the store of knowledge: in the command,
    /// or in a file of JSON that it is given.
    fn drops_rows(&self, segment: &[String], text: &str, heres: &[PathBuf], bash: bool) -> bool {
        let told = |text: &str| {
            let text: String = (text.chars())
                .filter(|c| !c.is_whitespace() && !matches!(c, '"' | '\'' | '\\'))
                .collect();
            (text.match_indices("hanh_dong:")).any(|(at, k)| {
                let value = text[at + k.len()..].split([',', '}']).next();
                value.is_some_and(|v| ["bo", "gop", "xoa"].contains(&v))
            })
        };
        told(text)
            || (segment.iter().filter(|w| w.ends_with(".json"))).any(|w| {
                let file = self.written(w, bash);
                (heres.iter())
                    .any(|h| std::fs::read_to_string(h.join(&file)).is_ok_and(|t| told(&t)))
            })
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
                    // No file has a name of two lines; `\s*$` of a pattern.
                    if w.contains('\n') {
                        return false;
                    }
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
        let last = word.rsplit(['/', '\\']).next().unwrap_or_default();
        if last.to_lowercase().ends_with("json") || wild(last) {
            let file = self.written(word, bash);
            if (heres.iter()).any(|h| gate::plugin_key(&h.join(&file), &self.data)) {
                return true;
            }
        }
        let share = word.replace('\\', "/");
        if share.starts_with("//") && !share[2..].starts_with(['?', '.']) {
            // Of a folder on the net only the names are looked at; `//localhost/c$` is this disk.
            let low = share.to_lowercase();
            return closed_name(word) || KEY_PLACES.iter().any(|k| low.contains(k));
        }
        let low = share.to_lowercase();
        if KEY_PLACES.iter().any(|k| low.contains(k)) {
            return true;
        }
        if closed_name(word) {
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
            self.places.shuts(&at, CLAUDE_OPEN)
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
        || up.contains("SETENVIRONMENTVARIABLE(") && names_secret(&up)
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

/// Why a tool that writes asks in a folder of its own: it would change how Claude Code runs, or
/// what a skill may send.
pub(super) fn own_settings(tool: &str, input: &Value, cwd: &Path) -> Option<String> {
    sends::changed(tool, input, cwd).or_else(|| {
        paths_of(tool, input).into_iter().find_map(|path| {
            let low = format!("/{}", path.to_lowercase().replace('\\', "/"));
            let next = low.split("/.claude/").nth(1)?.split('/').next()?;
            (!CLAUDE_OPEN.contains(&next)).then(|| format!("{path} là cài đặt của Claude Code"))
        })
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

/// Whether a text that calls Teams in a way that cannot be followed has a word that changes
/// something there. Without one it only reads.
fn may_change(text: &str) -> bool {
    let low = text.to_lowercase();
    low.contains("--gui")
        || low.contains("--nhan-don")
        || (low.split(|c: char| !(c.is_alphanumeric() || c == '-')))
            .any(|w| SEND_TOOLS.contains(&w) || CHANGES.contains(&w))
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
        && names_secret(code)
}

/// Whether a word is the name of a variable with a key.
fn names_secret(text: &str) -> bool {
    (text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))).any(|w| {
        ["_KEY", "_TOKEN", "_SECRET", "_PASSWORD"]
            .iter()
            .any(|e| w.ends_with(e))
    })
}

/// Whether a line of code writes out every variable of the machine, not one of them.
fn prints_all(code: &str) -> bool {
    code.to_lowercase().split(['\n', ';']).any(|line| {
        ["print", "dump", "write", "console.log"]
            .iter()
            .any(|p| line.contains(p))
            && ["os.environ", "process.env"].iter().any(|e| {
                (line.match_indices(e)).any(|(at, _)| !line[at + e.len()..].starts_with(['.', '[']))
            })
    })
}

/// A command that shows the variables of the machine or a sign-in, or changes how Claude Code
/// asks.
fn tells_all(names: &[String]) -> bool {
    let has = |list: &[&str]| names.iter().any(|n| list.contains(&n.as_str()));
    match names.first().map(String::as_str) {
        Some("printenv") => true,
        Some("env" | "set") => names.len() == 1,
        Some("cmd") => names.last().is_some_and(|n| n == "set"),
        Some("setx") => names
            .get(1)
            .is_some_and(|n| names_secret(&n.to_uppercase())),
        Some("gh") => has(&["auth"]) && has(&["token", "--show-token", "-t"]),
        Some("az" | "gcloud") => has(&[
            "get-access-token",
            "print-access-token",
            "print-identity-token",
        ]),
        Some("git") => has(&["credential"]),
        Some("claude") => has(&[
            "config",
            "--dangerously-skip-permissions",
            "--permission-mode",
        ]),
        _ => false,
    }
}

/// A command of git or gh that loses what cannot be had back.
fn loses(segment: &[String], names: &[String]) -> bool {
    let has = |n: &str| names.iter().any(|w| w == n);
    let short = |c: char| {
        (segment.iter()).any(|w| w.starts_with('-') && !w.starts_with("--") && w.contains(c))
    };
    if names.first().is_some_and(|n| n == "gh") {
        return has("delete");
    }
    if !has("git") {
        return false;
    }
    let pushed = names.iter().position(|n| n == "push");
    let over = !has("--dry-run")
        && pushed.is_some_and(|at| {
            segment[at + 1..].iter().any(|w| {
                w.starts_with(['+', ':'])
                    || ["--force", "--delete", "--mirror", "--prune"]
                        .iter()
                        .any(|f| w.starts_with(f))
                    || w.starts_with('-') && !w.starts_with("--") && w.contains(['f', 'd'])
            })
        });
    over || has("clean") && !has("--dry-run") && !short('n')
        || has("reset") && has("--hard")
        || has("branch") && (short('D') || has("--delete") && has("--force"))
        || drops(segment, names)
}

/// A call over the net that asks the other end to delete.
fn deletes_on_net(segment: &[String], names: &[String]) -> bool {
    let calls = names.iter().any(|n| WEB.contains(&n.as_str()) || n == "gh");
    calls
        && segment.iter().any(|w| {
            let w = w.to_lowercase();
            w == "delete" || w.ends_with("xdelete") || w.ends_with("=delete")
        })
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

/// `git checkout src/`, `git checkout HEAD src`: files, and not another branch.
fn takes_paths(segment: &[String]) -> bool {
    let after = segment.iter().skip_while(|w| *w != "checkout").skip(1);
    let words: Vec<_> = after.filter(|w| !w.starts_with('-')).collect();
    let new = segment
        .iter()
        .any(|w| matches!(w.as_str(), "-b" | "-B" | "--orphan"));
    !new && (words.len() > 1 || words.iter().any(|w| w.ends_with('/')))
}

/// The other commands of git that drop what was changed.
fn drops(segment: &[String], names: &[String]) -> bool {
    let has = |n: &str| names.iter().any(|w| w == n);
    has("git")
        && (has("restore") && (!has("--staged") || has("--worktree"))
            || (has("checkout") || has("switch"))
                && (has("--")
                    || has(".")
                    || has("-f")
                    || has("--force")
                    || has("--discard-changes"))
            || has("checkout") && (names.iter().any(|n| is_file(n)) || takes_paths(segment))
            || has("worktree") && has("remove") && (has("-f") || has("--force"))
            || has("reset") && (has("--merge") || has("--keep"))
            || has("tag") && has("-d")
            || has("--abort")
            || has("stash") && (has("drop") || has("clear")))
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
        // `ssh x 'cat > a.md' <<E` only writes a file there.
        let shells = (around
            .split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ';' | '|')))
        .map(name_of)
        .any(|n| words::SHELLS.contains(&n.as_str()) || n == "ssh" && !around.contains("cat >"));
        if message {
        } else if shells || ends(SHELL_ENDS) {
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
    // `$((1<<20))` is a number.
    (!word.is_empty() && !word.starts_with(|c: char| c.is_ascii_digit())).then_some(word)
}

/// What ends the here-string a line of PowerShell opens.
fn opening(line: &str) -> Option<String> {
    let line = line.trim_end();
    ["'", "\""]
        .iter()
        .find(|q| line.ends_with(&format!("@{q}")))
        .map(|q| format!("{q}@"))
}
