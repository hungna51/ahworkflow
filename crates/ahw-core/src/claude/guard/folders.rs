//! The folders an order session may use besides the order's own (G19 spec 25): each one read
//! only or read and write. With no usable entry nothing here changes what the guard says.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::pycode::{self, Verdict};
use super::words::{self, Word};
use super::{Guard, check, climbs, code, is_absolute, order, parts, protected, shell, text_rules};

/// One entry of the list in Settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub path: PathBuf,
    /// "đọc và ghi"; else the session only reads it without asking.
    #[serde(default)]
    pub write: bool,
}

/// Tools that only read what they name.
pub(super) const READERS: &[&str] = &["Read", "Glob", "Grep", "LS", "NotebookRead"];
/// Folders of keys and sign-ins, wherever they are.
pub(super) const KEY_FOLDERS: &[&str] = &[
    ".ssh", ".aws", ".azure", ".gnupg", ".kube", ".docker", ".codex", ".gemini",
];

/// Where nothing of the list may reach.
#[derive(Clone)]
pub(super) struct Places {
    /// An entry may neither be one of these nor hold one.
    whole: Vec<Vec<String>>,
    /// Nothing under these, whatever entry holds it.
    closed: Vec<Vec<String>>,
    /// Open again under a closed one.
    open: Vec<Vec<String>>,
}

impl Places {
    pub(super) fn of(data_dir: &Path) -> Self {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let real_of = |p: PathBuf| real(&p.to_string_lossy(), Path::new(""));
        let home = var("USERPROFILE").or_else(|| var("HOME"));
        let roaming = var("APPDATA");
        let local = var("LOCALAPPDATA");
        let under = |root: &Option<PathBuf>, names: &[&str]| -> Vec<PathBuf> {
            names
                .iter()
                .filter_map(|n| Some(root.as_ref()?.join(n)))
                .collect()
        };
        // The data of AHW and of the Teams plugin, then the stores of passwords and cookies.
        let mut closed = vec![data_dir.to_owned()];
        closed.extend(under(&local, &["ahw-plugin-teams"]));
        closed.extend(var("AHW_TEAMS_DATA"));
        closed.extend(var("AHW_TEAMS_TOKEN_STORE"));
        closed.extend(under(&home, &[".config"]));
        closed.extend(under(
            &roaming,
            &[
                "Microsoft",
                "Mozilla",
                "gcloud",
                "GitHub CLI",
                "Claude",
                "Opera Software",
            ],
        ));
        // `Packages` holds the sign-ins of Store apps, the new Teams among them.
        closed.extend(under(
            &local,
            &[
                "Microsoft",
                "Google",
                "BraveSoftware",
                "CocCoc",
                "Vivaldi",
                "Packages",
            ],
        ));
        let mut whole: Vec<PathBuf> = closed.clone();
        whole.extend([home, roaming, local].into_iter().flatten());
        Self {
            whole: whole.into_iter().filter_map(real_of).collect(),
            closed: closed.into_iter().filter_map(real_of).collect(),
            open: Vec::new(),
        }
    }

    /// The places of keys only: the data of AHW is open to the assistant in Auto.
    pub(super) fn of_keys(data_dir: &Path) -> Self {
        let mut places = Self::of(data_dir);
        let data = real(&data_dir.to_string_lossy(), Path::new(""));
        places.closed.retain(|c| Some(c) != data.as_ref());
        places.whole.retain(|c| Some(c) != data.as_ref());
        // What the Teams plugin downloaded.
        if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            let files = local.join("ahw-plugin-teams").join("tai");
            places
                .open
                .extend(real(&files.to_string_lossy(), Path::new("")));
        }
        places
    }

    /// Whether the real path `path` is never reached through an entry.
    fn closes(&self, path: &[String]) -> bool {
        self.shuts(path, &["skills"])
    }

    /// [`Self::closes`] with the folders of `.claude` that are open.
    pub(super) fn shuts(&self, path: &[String], claude: &[&str]) -> bool {
        let names: Vec<String> = path.iter().map(|p| p.to_lowercase()).collect();
        (self.closed.iter().any(|c| path.starts_with(c))
            && !self.open.iter().any(|o| path.starts_with(o)))
            || names.iter().any(|n| KEY_FOLDERS.contains(&n.as_str()))
            // The rest of `.claude` holds sign-ins, settings and hooks.
            || (names.iter().enumerate()).any(|(i, n)| {
                n == ".claude"
                    && (names.get(i + 1)).is_none_or(|m| !claude.contains(&m.as_str()))
            })
    }

    /// Whether a search through `path` would go through a closed place.
    pub(super) fn holds(&self, path: &[String]) -> bool {
        self.whole.iter().any(|w| w.starts_with(path))
    }

    /// The real path of an entry, or why it is not taken.
    fn entry(&self, path: &Path) -> Result<Vec<String>, &'static str> {
        let text = path.to_string_lossy();
        if network(&text) {
            return Err("thư mục trên mạng không dùng được");
        }
        if !path.is_absolute() || !path.is_dir() {
            return Err("không phải một thư mục có trên máy này");
        }
        // A mapped drive or a link may lead to a share.
        if (path.canonicalize()).is_ok_and(|p| network(&p.to_string_lossy())) {
            return Err("thư mục trên mạng không dùng được");
        }
        let real = real(&text, Path::new("")).ok_or("không mở được thư mục")?;
        // A drive is `c:` on Windows and nothing elsewhere.
        if real.len() <= usize::from(cfg!(windows)) {
            return Err("không nhận cả một ổ đĩa");
        }
        if self.whole.iter().any(|w| w.starts_with(&real)) || self.closes(&real) {
            return Err(
                "thư mục này rộng quá hoặc chứa dữ liệu của AHW, của Claude hay khóa đăng nhập",
            );
        }
        Ok(real)
    }
}

/// Why `path` cannot be an entry of the list, if it cannot.
pub fn folder_refusal(path: &Path, data_dir: &Path) -> Option<&'static str> {
    Places::of(data_dir).entry(path).err()
}

pub(super) fn network(path: &str) -> bool {
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    path.starts_with(r"\\")
        || path.starts_with("//")
        || (path.get(..4)).is_some_and(|p| p.eq_ignore_ascii_case(r"UNC\"))
}

/// Whether what is deleted at `path`, a real one, goes to a Recycle Bin: its disk has one.
// shortcut: Windows drops a file larger than the bin for good; needs a look at the size it is set to.
pub(super) fn has_bin(path: &Path) -> bool {
    !cfg!(windows)
        || !network(&path.to_string_lossy())
            && (path.ancestors().last()).is_some_and(|disk| disk.join("$Recycle.Bin").is_dir())
}

/// The parts of the file `path` names, links followed as far as it exists. `None`: not a path
/// that can be looked at (a network share is not even opened, `~`, `\x`, `C:x`).
pub(super) fn real(path: &str, cwd: &Path) -> Option<Vec<String>> {
    if path.is_empty() || network(path) {
        return None;
    }
    let given = Path::new(path);
    if is_absolute(path) && !given.is_absolute() {
        return None;
    }
    let full = cwd.join(given);
    let (at, found) = (full.ancestors()).find_map(|a| Some((a, a.canonicalize().ok()?)))?;
    let rest = full.strip_prefix(at).ok()?;
    Some(parts(&found.join(rest).to_string_lossy(), &[]))
}

/// The usable entries for one call, with the order's own folders.
#[derive(Clone)]
pub(super) struct Grants {
    own: Vec<Vec<String>>,
    list: Vec<(Vec<String>, bool)>,
    /// The ways a command may spell each entry, with its mode.
    spelled: Vec<(String, bool)>,
    places: Places,
    cwd: PathBuf,
}

impl Grants {
    /// `None` when no entry of `list` is usable: the guard is then as without a list.
    pub(super) fn of(
        list: &[Folder],
        cwd: &Path,
        dirs: &[PathBuf],
        data_dir: &Path,
    ) -> Option<Self> {
        if list.is_empty() {
            return None;
        }
        let places = Places::of(data_dir);
        let usable: Vec<_> = (list.iter())
            .filter_map(|f| Some((places.entry(&f.path).ok()?, f.write)))
            .collect();
        let spelled = (list.iter())
            .filter_map(|f| Some((f, places.entry(&f.path).ok()?)))
            .flat_map(|(f, real)| {
                let given = spelling(&f.path.to_string_lossy());
                let real = spelling(&real.join("/"));
                [given, real].map(|p| (p, f.write))
            })
            .flat_map(|(p, write)| {
                // Git Bash also writes `c:/x` as `/c/x`.
                let posix = (p.as_bytes().get(1) == Some(&b':'))
                    .then(|| format!("/{}{}", &p[..1], &p[2..]));
                [Some(p), posix]
                    .into_iter()
                    .flatten()
                    .map(move |p| (p, write))
            })
            .collect();
        let own = (dirs.iter())
            .filter_map(|d| real(&d.to_string_lossy(), cwd))
            .collect();
        (!usable.is_empty()).then(|| Self {
            own,
            list: usable,
            spelled,
            places,
            cwd: cwd.to_owned(),
        })
    }

    /// `Some(true)`: read and write; `Some(false)`: read only; `None`: outside. The deepest
    /// entry around the path decides.
    fn access(&self, path: &[String]) -> Option<bool> {
        if self.own.iter().any(|d| path.starts_with(d)) {
            return Some(true);
        }
        if self.places.closes(path) {
            return None;
        }
        (self.list.iter())
            .filter(|(entry, _)| path.starts_with(entry))
            // Named twice with two modes: the narrower one.
            .max_by_key(|(entry, write)| (entry.len(), !write))
            .map(|(_, write)| *write)
    }

    /// Whether a read only entry lies at or under `path`.
    fn holds_read_only(&self, path: &[String]) -> bool {
        (self.list.iter()).any(|(entry, write)| !write && entry.starts_with(path))
    }

    /// Whether the text of a command names a read only entry anywhere, also inside a word
    /// (`-Path:…`, `-o…`), and not one of the read and write entries under it.
    fn names_read_only(&self, command: &str) -> bool {
        let text = spelling(command);
        (self.spelled.iter())
            .filter(|(_, write)| !write)
            .any(|(entry, _)| {
                text.match_indices(entry.as_str()).any(|(at, _)| {
                    let here = &text[at..];
                    !(self.spelled.iter())
                        .any(|(e, write)| *write && e.len() > entry.len() && here.starts_with(e))
                })
            })
    }

    /// The real path of `path`, seen from the folder of the session.
    pub(super) fn real_of(&self, path: &str) -> Option<Vec<String>> {
        real(path, &self.cwd)
    }

    /// `command` with each path judged whole (a quoted path with spaces that `inside` takes,
    /// the script of [`Self::check_script`]) replaced by a short name, so that the word by
    /// word rules do not judge it. Unchanged when the split is not certain.
    fn mask(
        &self,
        command: &str,
        bash: bool,
        native: &dyn Fn(&str) -> String,
        inside: &dyn Fn(&str) -> bool,
    ) -> String {
        let Some(split) = words::split(command, bash, None) else {
            return command.to_owned();
        };
        let mut spans = Vec::new();
        for segment in &split.segments {
            let script = self.check_script(segment, native, inside);
            let teams = self.teams_job(segment, native, inside);
            for (at, word) in segment.iter().enumerate() {
                let whole = word.quoted && one_path(&word.text) && inside(&word.text);
                if whole || script && at == 2 || teams && at == 0 {
                    spans.push((word.span.clone(), short(word)));
                }
            }
        }
        words::replace(&command.replace("\r\n", "\n"), &spans)
    }

    /// Whether a command is `python -I <script> …` with a script that stands in a read only
    /// folder, so that the session cannot have written it, and every other path it names is
    /// one the session may write.
    fn check_script(
        &self,
        words: &[Word],
        native: &dyn Fn(&str) -> String,
        inside: &dyn Fn(&str) -> bool,
    ) -> bool {
        let [program, flag, script, args @ ..] = words else {
            return false;
        };
        let name = program.text.to_lowercase();
        if program.quoted
            || !matches!(name.as_str(), "python" | "python.exe" | "py" | "py.exe")
            || flag.text != "-I"
        {
            return false;
        }
        let script = native(&script.text);
        // Absolute: after a `cd` a relative one would name another file.
        Path::new(&script).is_absolute()
            && script.to_lowercase().ends_with(".py")
            && !script.contains(['*', '?', '['])
            && Path::new(&script).is_file()
            && self.real_of(&script).and_then(|p| self.access(&p)) == Some(false)
            && plain_arguments(args, inside)
    }

    /// Whether a command runs the program of Teams that stands in a read only folder, so that
    /// the session cannot have written it, on work that stays on this machine, and every other
    /// path it names is one the session may write.
    fn teams_job(
        &self,
        words: &[Word],
        native: &dyn Fn(&str) -> String,
        inside: &dyn Fn(&str) -> bool,
    ) -> bool {
        let Some((program, args)) = words.split_first() else {
            return false;
        };
        let file = native(&program.text);
        let texts: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
        Path::new(&file).is_absolute()
            && file.to_lowercase().ends_with(".exe")
            && !file.contains(['*', '?', '['])
            && Path::new(&file).is_file()
            && self.real_of(&file).and_then(|p| self.access(&p)) == Some(false)
            && order::works_here(&texts)
            && plain_arguments(args, inside)
    }

    pub(super) fn check(
        &self,
        tool: &str,
        input: &Value,
        cwd: &Path,
        dirs: &[PathBuf],
        data_dir: &Path,
    ) -> Guard {
        if matches!(tool, "Bash" | "PowerShell" | "Monitor") {
            let command = input["command"].as_str().unwrap_or_default();
            // `Monitor` runs in a POSIX shell.
            return self.shell(command, tool != "PowerShell");
        }
        let plain = check(tool, input, cwd, dirs, data_dir);
        if matches!(plain, Guard::Deny(_)) {
            return plain;
        }
        let base = parts(&cwd.to_string_lossy(), &[]);
        let own: Vec<Vec<String>> = (dirs.iter())
            .map(|d| parts(&d.to_string_lossy(), &base))
            .collect();
        for path in paths_of(tool, input) {
            let at = self.real_of(path);
            let access = at.as_deref().and_then(|p| self.access(p));
            // As without a list, unless a link of the order folder leads to a read only one.
            let lexical = own.iter().any(|d| parts(path, &base).starts_with(d));
            let ok = if READERS.contains(&tool) {
                lexical || access.is_some()
            } else {
                access == Some(true) || (lexical && access.is_none())
            };
            if !ok {
                return Guard::Ask(if access == Some(false) {
                    format!("{path} ở thư mục chỉ đọc")
                } else {
                    format!("{path} nằm ngoài các thư mục đã chọn")
                });
            }
        }
        Guard::Pass
    }

    fn shell(&self, command: &str, bash: bool) -> Guard {
        // The profile folder is written out, so that it is judged like any other path.
        let command = &words::expand(command, bash, words::home().as_deref());
        // The rules on the text also read what the variables are about to hide.
        if let Some(other) = text_rules(command) {
            return other;
        }
        // How Python writes its text changes nothing a command may reach.
        let command = &pycode::without_encoding(command, bash);
        let command = &match bash {
            true => command.clone(),
            // Only away from the read only folders: what those forms pass on is read there.
            false if self.names_read_only(command) => command.clone(),
            false => code::plain_powershell(command),
        };
        let command = &code::filled(command, bash);
        // Each statement by its own rules, from the folder the ones before it left the shell
        // in. A read of a read only folder is excused only when every command of the call
        // reads, moves there or is known to write nothing outside: any other program could be
        // given what was read.
        if let Some(statements) = code::statements(command, bash)
            && (!statements.iter().any(|s| self.names_read_only(s))
                || statements.iter().all(|s| self.known(s, bash)))
        {
            let mut here = self.clone();
            // The shell may stand where it must not write.
            let mut locked = false;
            for s in &statements {
                if let Some(folder) = here.moves(s, bash) {
                    locked |= !here.writes(&folder.to_string_lossy(), bash);
                    here.cwd = folder;
                    continue;
                }
                let answer = here.statement(s, bash);
                if answer != Guard::Pass {
                    return answer;
                }
                if locked && !here.known(s, bash) {
                    return Guard::Ask("Lệnh đụng tới thư mục chỉ đọc".into());
                }
                locked |= changes_folder(s);
            }
            return Guard::Pass;
        }
        self.statement(command, bash)
    }

    /// The folder `cd` leads to, when the session was given it.
    fn moves(&self, statement: &str, bash: bool) -> Option<PathBuf> {
        let split = words::split(statement, bash, None)?;
        let mut commands = split.segments.iter().filter(|s| !s.is_empty());
        let (command, None) = (commands.next()?, commands.next()) else {
            return None;
        };
        let target = match command.as_slice() {
            [cd, to] if changes_folder(&cd.text) => to,
            [cd, option, to]
                if changes_folder(&cd.text)
                    && ["-path", "-literalpath"].contains(&option.text.to_lowercase().as_str()) =>
            {
                to
            }
            _ => return None,
        };
        let to = native(&target.text, bash);
        let full = self.cwd.join(&to);
        let given = self.real_of(&to).and_then(|p| self.access(&p)).is_some();
        (given && !to.contains(['*', '?', '[', '-', '~']) || given && full.is_dir())
            .then_some(full)
            .filter(|f| f.is_dir())
    }

    /// Whether every command of a statement reads, or is known to write nothing outside the
    /// folders to write: it may run while the shell stands in a read only folder.
    fn known(&self, statement: &str, bash: bool) -> bool {
        if self.moves(statement, bash).is_some() || read_only(statement, bash).is_some() {
            return true;
        }
        let Some(parts) = code::pipeline(statement, bash) else {
            return false;
        };
        parts.iter().all(|part| {
            read_only(part, bash).is_some()
                || !code::redirects(part, bash)
                    && (self.python_only(part, bash) || self.runs_checked(part, bash))
        })
    }

    /// Whether a command is Python code that nothing is asked about.
    fn python_only(&self, command: &str, bash: bool) -> bool {
        matches!(self.python(command, bash), Ok(shown) if shown != command)
    }

    /// Whether a command is a script of a read only folder or a job of Teams.
    fn runs_checked(&self, command: &str, bash: bool) -> bool {
        let Some(split) = words::split(command, bash, None) else {
            return false;
        };
        let native = |word: &str| native(word, bash);
        let inside = |word: &str| self.writes(word, bash);
        let mut commands = split.segments.iter().filter(|s| !s.is_empty()).peekable();
        commands.peek().is_some()
            && commands.all(|s| {
                self.check_script(s, &native, &inside) || self.teams_job(s, &native, &inside)
            })
    }

    /// Judges the code a command gives Python and replaces what nothing is asked about by a
    /// short word.
    fn python(&self, command: &str, bash: bool) -> Result<String, Guard> {
        let text = command.replace("\r\n", "\n");
        // A path the code names is reached when any folder of the session holds it.
        let reachable = |path: &str| {
            let home = words::home().filter(|_| path.starts_with('~'));
            let path = match home {
                Some(home) => format!("{home}{}", &path[1..]),
                None => path.to_owned(),
            };
            self.real_of(&path).and_then(|p| self.access(&p)).is_some()
        };
        let mut shown = Vec::new();
        for (span, code) in pycode::codes(&text, bash) {
            let locked =
                |path: &str| self.real_of(path).and_then(|p| self.access(&p)) == Some(false);
            match pycode::judge(&code, &reachable, &locked) {
                Verdict::Delete => return Err(Guard::Ask("Lệnh xóa".into())),
                Verdict::Outside(path) => {
                    return Err(Guard::Ask(format!(
                        "Lệnh đụng tới đường dẫn ngoài các thư mục đã chọn: {path}"
                    )));
                }
                Verdict::AsBefore => {}
                Verdict::Pass => {
                    // With the `-c` before it, so that the rest is read as a plain script.
                    if let Some(option) = text[..span.start].rfind("-c") {
                        shown.push((option..span.end, "x.txt".to_owned()));
                    }
                }
            }
        }
        if shown.is_empty() {
            Ok(command.to_owned())
        } else {
            Ok(words::replace(&text, &shown))
        }
    }

    /// Whether a word of a command is a path this session may write.
    fn writes(&self, word: &str, bash: bool) -> bool {
        let word = native(word, bash);
        // A wildcard or a variable may stand for anything under the part before it.
        let fixed = match word.find(['*', '?', '[', '$', '%']) {
            Some(at) => &word[..word[..at].rfind(['/', '\\']).unwrap_or(0)],
            None => &word,
        };
        !hidden_glob(&word)
            && (self.real_of(&word)).is_some_and(|p| self.access(&p) == Some(true))
            && (self.real_of(fixed)).is_some_and(|p| !self.holds_read_only(&p))
    }

    /// Whether a command is one `ls` naming only paths a folder of the session holds. Also for
    /// a quote left open, which runs nothing: `ls "C:\dir\"{a,b}`.
    fn lists_only(&self, command: &str, bash: bool) -> bool {
        let Some(rest) = command.trim().strip_prefix("ls ").filter(|_| bash) else {
            return false;
        };
        if rest.contains([';', '|', '&', '<', '>', '$', '`', '(', ')', '\n']) || climbs(rest) {
            return false;
        }
        // Between quotes one path; outside them one for each word.
        let paths: Vec<&str> = (rest.split(['"', '\'']).enumerate())
            .flat_map(|(i, piece)| match i % 2 {
                1 => vec![piece.trim()],
                _ => piece.split_whitespace().collect(),
            })
            .filter(|p| !p.is_empty())
            .collect();
        let reachable = |p: &str| {
            let p = native(p, bash);
            self.real_of(&p).and_then(|r| self.access(&r)).is_some()
        };
        paths.iter().any(|p| p.get(1..2) == Some(":"))
            && paths.iter().all(|p| {
                let flag = p.starts_with(['-', '{']) && !p.contains(['/', '\\', ':']);
                flag || is_absolute(p) && reachable(p)
            })
    }

    fn statement(&self, command: &str, bash: bool) -> Guard {
        let native = |word: &str| native(word, bash);
        if self.lists_only(command, bash) && text_rules(command).is_none() {
            return Guard::Pass;
        }
        if let Some(words) = read_only(command, bash) {
            // Every other rule of the guard still speaks; the paths are read here, whole.
            let other = shell(command, &|_| true);
            if other != Guard::Pass {
                return other;
            }
            for word in words {
                let word = native(&word);
                if (is_absolute(&word) || climbs(&word))
                    && self.real_of(&word).and_then(|p| self.access(&p)).is_none()
                {
                    return Guard::Ask("Lệnh đụng tới đường dẫn ngoài các thư mục đã chọn".into());
                }
            }
            return Guard::Pass;
        }
        // A command that may write: only the order folder and the read and write entries.
        let shown = match self.python(command, bash) {
            Ok(shown) => code::hide_sed(&shown, bash),
            Err(answer) => return answer,
        };
        // PowerShell takes curly quotes as quotes, and the rules below do not read them.
        let curly = shown
            .chars()
            .any(|c| ('\u{2018}'..='\u{201f}').contains(&c));
        let inside = |word: &str| self.writes(word, bash);
        // The words below may drop a path, so the rules on the text read the whole command.
        if let Some(other) = text_rules(command) {
            return other;
        }
        let command = &shown;
        let masked = self.mask(command, bash, &native, &inside);
        if self.names_read_only(&masked) {
            return match shell(&masked, &|_| true) {
                Guard::Pass => Guard::Ask("Lệnh đụng tới thư mục chỉ đọc".into()),
                other => other,
            };
        }
        // The rules split at spaces: `"…/tool old/a"` would pass as inside `…/tool`.
        let spaced_outside = ['"', '\''].iter().any(|q| {
            (masked.split(*q).skip(1).step_by(2))
                .any(|s| s.contains(' ') && (is_absolute(s) || climbs(s)) && !inside(s))
        });
        match shell(&masked, &inside) {
            Guard::Pass if spaced_outside || curly || under_variable(command) => {
                Guard::Ask("Lệnh đụng tới đường dẫn ngoài các thư mục đã chọn".into())
            }
            other => other,
        }
    }
}

/// Whether a command may leave the shell in another folder.
fn changes_folder(statement: &str) -> bool {
    let first = statement.split_whitespace().next().unwrap_or_default();
    [
        "cd",
        "chdir",
        "pushd",
        "popd",
        "set-location",
        "sl",
        "push-location",
        "pop-location",
    ]
    .contains(&first.to_lowercase().as_str())
}

/// Git Bash writes `C:\x` as `/c/x`.
pub(super) fn native(word: &str, bash: bool) -> String {
    let b = word.as_bytes();
    if bash
        && cfg!(windows)
        && b.len() > 2
        && b[0] == b'/'
        && b[1].is_ascii_alphabetic()
        && b[2] == b'/'
    {
        format!("{}:{}", &word[1..2], &word[2..])
    } else {
        word.to_owned()
    }
}

/// Whether every path the arguments of a program name is one that `inside` takes.
fn plain_arguments(args: &[Word], inside: &dyn Fn(&str) -> bool) -> bool {
    args.iter().all(|arg| {
        let text = arg.text.as_str();
        let option = text.starts_with('-');
        // `-oC:/x`: a path glued to its option cannot be told apart.
        if option && !text.contains('=') {
            return !text.contains(['/', '\\']);
        }
        // A path may hold `=` itself, so what follows each one is judged, and a
        // word that is no option also as a whole.
        let after = text.match_indices('=').map(|(at, _)| &text[at + 1..]);
        (!option).then_some(text).into_iter().chain(after).all(|p| {
            // `.*` also matches `..`.
            let named = is_absolute(p) || climbs(p) || p.contains(['/', '\\']) || hidden_glob(p);
            !named || inside(p)
        })
    })
}

/// Whether a path starts at a variable: nothing says where it leads.
fn under_variable(command: &str) -> bool {
    command
        .split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '=' | '<' | '>' | ','))
        .any(|word| {
            let named = match word.as_bytes() {
                [b'$', next, ..] => next.is_ascii_alphabetic() || matches!(next, b'_' | b'{'),
                [b'%', rest @ ..] => rest.contains(&b'%'),
                _ => false,
            };
            named && word.contains(['/', '\\'])
        })
}

/// A quoted word that is one path with spaces: nothing in it that a second reading could take
/// for another path or command.
fn one_path(text: &str) -> bool {
    text.contains(' ')
        && (is_absolute(text) || climbs(text))
        && !text.contains([';', '|', '&', '<', '>'])
        && ![" /", " \\", " ..", " ~"].iter().any(|s| text.contains(s))
        && text.rfind(':').is_none_or(|at| at == 1)
}

/// A relative word that keeps the file name, which the other rules may care about.
fn short(word: &Word) -> String {
    let name = word.text.rsplit(['/', '\\']).next().unwrap_or_default();
    if name.contains(char::is_whitespace) || matches!(name, "" | "." | "..") {
        "x".to_owned()
    } else {
        format!("x/{name}")
    }
}

/// A path or command with one kind of slash, and in lower case where Windows ignores case.
fn spelling(text: &str) -> String {
    let text = text.replace('\\', "/");
    let text = text.trim_end_matches('/');
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.to_owned()
    }
}

/// The paths a tool that is not a shell names.
pub(super) fn paths_of<'a>(tool: &str, input: &'a Value) -> Vec<&'a str> {
    let mut paths: Vec<&str> = ["file_path", "notebook_path", "path"]
        .iter()
        .filter_map(|k| input[*k].as_str())
        .collect();
    if tool == "Glob"
        && let Some(pattern) = input["pattern"].as_str()
    {
        let fixed = pattern.split(['*', '?', '{', '[']).next().unwrap_or("");
        if is_absolute(fixed) || climbs(pattern) {
            // A `..` after a wildcard cannot be followed.
            paths.push(if climbs(pattern) && !climbs(fixed) {
                ".."
            } else {
                fixed
            });
        }
    }
    paths
}

/// Whether the real path `path` is one of the files of AHW no session writes: a link of an
/// entry may lead there.
pub(super) fn books(path: &[String], data_dir: &Path) -> bool {
    real(&data_dir.to_string_lossy(), Path::new("")).is_some_and(|data| protected(path, &data))
}

const BASH_READS: &[&str] = &[
    "cat", "head", "tail", "ls", "grep", "egrep", "fgrep", "rg", "wc", "stat", "du", "pwd", "echo",
    "find",
];
const POWERSHELL_READS: &[&str] = &[
    "get-childitem",
    "gci",
    "ls",
    "dir",
    "get-content",
    "gc",
    "cat",
    "type",
    "get-item",
    "gi",
    "test-path",
    "select-string",
    "sls",
    "findstr",
    "rg",
    "select-object",
    "select",
    "measure-object",
    "measure",
    "sort-object",
    "sort",
    "format-table",
    "ft",
    "format-list",
    "fl",
    "get-command",
    "get-filehash",
    "resolve-path",
    "get-location",
    "pwd",
    "echo",
    "write-output",
];
/// Options of `rg` and `find` that run a program or write a file.
pub(super) const ACTING: &[&str] = &[
    "--pre",
    "--hostname-bin",
    "--search-zip",
    "-z",
    "-exec",
    "-execdir",
    "-ok",
    "-okdir",
    "-delete",
    "-fprint",
    "-fprint0",
    "-fprintf",
    "-fls",
];

/// A wildcard that may match a hidden name: `.*` also matches `..`.
pub(super) fn hidden_glob(path: &str) -> bool {
    path.split(['/', '\\'])
        .any(|p| p.starts_with(['.', '[']) && p.contains(['*', '?', '[']) && p.len() > 1)
}

/// The files of `sed -n '<N>p'` and `sed -n '<N>,<M>p'`, which only print lines. Any other
/// sed may write or run a program: `None`.
pub(super) fn printed_lines(args: &[(String, bool)]) -> Option<&[(String, bool)]> {
    let [(flag, _), (script, _), files @ ..] = args else {
        return None;
    };
    let number = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    let lines = script.strip_suffix('p')?;
    let numbered = match lines.split_once(',') {
        Some((from, to)) => number(from) && number(to),
        None => number(lines),
    };
    // An option may also stand after a file, and a wildcard may name a file that reads as one.
    let plain = |a: &str| !a.starts_with('-') && !a.contains(['*', '?', '[']);
    (flag == "-n" && numbered && files.iter().all(|(a, _)| plain(a))).then_some(files)
}

/// A flag of `sort` that only says how to order.
pub(super) fn sorting(flag: &str) -> bool {
    let short = flag.strip_prefix('-').unwrap_or_default();
    let key = |k: &str| k.chars().all(|c| c.is_ascii_digit() || ",.nr".contains(c));
    short.strip_prefix('k').is_some_and(key) || short.chars().all(|c| "bdfghiMnRrsuVz".contains(c))
}

/// The commands that are read only in some forms alone: what is left of their arguments to be
/// judged as paths that are read.
fn looks_up<'a>(
    program: &str,
    args: &'a [(String, bool)],
    bash: bool,
) -> Option<&'a [(String, bool)]> {
    let program = if bash {
        program.to_owned()
    } else {
        program.to_lowercase()
    };
    let only = |flag: &str| matches!(args, [(a, _)] if a == flag);
    match program.as_str() {
        "which" => Some(args),
        // A second file of `uniq` is written, and so is what `sort -o` names.
        "uniq" if bash => args.iter().all(|(a, _)| a.starts_with('-')).then_some(&[]),
        "sort" if bash => (args.iter())
            .all(|(a, _)| !a.starts_with('-') || sorting(a))
            .then_some(args),
        "sed" if bash => printed_lines(args),
        // Without `-v` it runs the program.
        "command" => match args {
            [(v, _), names @ ..] if bash && matches!(v.as_str(), "-v" | "-V") => Some(names),
            _ => None,
        },
        // `where /r <folder>` reads that folder.
        "where" | "where.exe" => {
            let rest = match args {
                [(r, _), rest @ ..] if r.eq_ignore_ascii_case("/r") => rest,
                _ => args,
            };
            // `/q`, `/f`, `/t`: left to the rules that know a switch from a path.
            let switch = |a: &str| a.len() == 2 && a.starts_with('/');
            // `a;b:pattern` lists several folders, which cannot be judged as one path.
            (!rest.iter().any(|(a, _)| switch(a) || a.contains(';'))).then_some(rest)
        }
        "py" | "py.exe" if only("-0p") => Some(&[]),
        "python" | "python.exe" | "python3" if only("--version") => Some(&[]),
        _ => None,
    }
}

/// The arguments of a command that surely only reads: known programs joined by `|`, `;`,
/// `&&` or lines, with no redirection, variable, sub-command or block. `None`: not sure.
pub(super) fn read_only(command: &str, bash: bool) -> Option<Vec<String>> {
    let mut text = command.replace("\r\n", "\n");
    for quiet in ["2>/dev/null", "2>$null", "2>&1"] {
        text = text.replace(quiet, " ");
    }
    // Variables and escapes hide what is read; PowerShell also takes curly quotes as quotes.
    if text.contains(['$', '`', '%', '\r'])
        || !bash && text.contains(r#"\""#)
        || text.chars().any(|c| ('\u{2018}'..='\u{201f}').contains(&c))
    {
        return None;
    }
    // (word, whether any of it was quoted), by command.
    let mut segments: Vec<Vec<(String, bool)>> = vec![Vec::new()];
    let (mut word, mut quoted, mut quote) = (String::new(), false, None);
    let mut chars = text.chars().chain(['\n']).peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            match c {
                '\n' => return None,
                '\\' if bash && q == '"' && matches!(chars.peek(), Some('"' | '\\')) => {
                    word.extend(chars.next());
                }
                _ if c == q => quote = None,
                _ => word.push(c),
            }
            continue;
        }
        let end = match c {
            '"' | '\'' => {
                quote = Some(c);
                quoted = true;
                continue;
            }
            ';' | '|' | '\n' => true,
            '&' => {
                chars.next_if_eq(&'&')?;
                true
            }
            '<' | '>' | '(' | ')' | '{' | '}' | '#' | '^' => return None,
            // An escape in bash: `.\./x` climbs.
            '\\' if bash => return None,
            ',' if !bash => false,
            c if c.is_whitespace() => false,
            c => {
                word.push(c);
                continue;
            }
        };
        if !word.is_empty() || quoted {
            segments
                .last_mut()?
                .push((std::mem::take(&mut word), std::mem::take(&mut quoted)));
        }
        if end {
            segments.push(Vec::new());
        }
    }
    let mut args = Vec::new();
    for segment in segments {
        let Some(((program, quoted), rest)) = segment.split_first() else {
            continue;
        };
        let known = if bash {
            BASH_READS.contains(&program.as_str())
        } else {
            POWERSHELL_READS.contains(&program.to_lowercase().as_str())
        };
        if *quoted {
            return None;
        }
        let looked = looks_up(program, rest, bash);
        if !known && looked.is_none() {
            return None;
        }
        for (arg, _) in looked.unwrap_or(rest) {
            if arg.starts_with('-') {
                let name = arg.split('=').next().unwrap_or(arg);
                if ACTING.contains(&name) || arg.contains(['/', '\\']) || arg.contains("..") {
                    return None;
                }
                continue;
            }
            if hidden_glob(arg) {
                return None;
            }
            args.push(arg.clone());
        }
    }
    Some(args)
}
