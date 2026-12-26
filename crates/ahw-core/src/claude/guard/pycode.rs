//! What an order session is asked about the code it gives `python -c` (PO, 24/12/2026): only
//! when it deletes, or names a path outside every folder the session was given. Writing a read
//! only folder from Python is not asked about.

use std::ops::Range;

use super::{climbs, is_absolute};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    /// The code may stand: nothing to ask.
    Pass,
    /// It runs other programs or text: its words are read as before.
    AsBefore,
    Delete,
    /// It names this path, which no folder of the session holds.
    Outside(String),
}

/// Names that run another program, or a text as code.
const RUNS: &[&str] = &[
    "system",
    "popen",
    "subprocess",
    "startfile",
    "spawnl",
    "spawnle",
    "spawnlp",
    "spawnlpe",
    "spawnv",
    "spawnve",
    "spawnvp",
    "spawnvpe",
    "execl",
    "execle",
    "execlp",
    "execv",
    "execve",
    "execvp",
    "execvpe",
    "posix_spawn",
    "create_subprocess_shell",
    "create_subprocess_exec",
    "exec",
    "eval",
    "compile_command",
    "runpy",
    "importlib",
    "__import__",
    "ctypes",
    "pty",
    "multiprocessing",
    "win32com",
    "win32api",
    "win32process",
    "pythoncom",
    "globals",
    "__builtins__",
    "builtins",
];
/// Names that only delete.
const DELETERS: &[&str] = &["unlink", "rmtree", "rmdir", "removedirs", "send2trash"];
/// Folders of keys and sign-ins.
const KEYS: &[&str] = &[
    ".ssh", ".aws", ".azure", ".gnupg", ".kube", ".docker", ".codex", ".gemini",
];

/// Names that write in the machine's temporary folder, which no session is given.
const TEMPORARY: &[&str] = &[
    "gettempdir",
    "mkstemp",
    "mkdtemp",
    "NamedTemporaryFile",
    "TemporaryFile",
    "TemporaryDirectory",
];

/// Variables that name the profile of the user or a folder in it.
const PROFILE: &[&str] = &[
    "USERPROFILE",
    "HOMEPATH",
    "HOME",
    "APPDATA",
    "LOCALAPPDATA",
    "TEMP",
    "TMP",
];

struct Lexed {
    /// The values of the string literals.
    strings: Vec<String>,
    /// The code outside them and the comments, with the fields of f-strings.
    bare: String,
}

enum Unread {
    /// A literal left open.
    Open,
    /// An escape Python refuses: the code does not run as written.
    Refused,
}

fn lex(code: &str) -> Result<Lexed, Unread> {
    let (mut strings, mut bare) = (Vec::new(), String::new());
    let mut at = 0;
    while let Some(c) = code[at..].chars().next() {
        let next = at + c.len_utf8();
        if c == '#' {
            at = code[at..].find('\n').map_or(code.len(), |e| at + e);
            continue;
        }
        if !matches!(c, '"' | '\'') {
            bare.push(c);
            at = next;
            continue;
        }
        let word = |d: char| d.is_ascii_alphanumeric() || d == '_';
        let kept = bare.trim_end_matches(word).len();
        let prefix = bare[kept..].to_lowercase();
        let (raw, formatted) = (prefix.contains('r'), prefix.contains('f'));
        bare.truncate(kept);
        bare.push(' ');
        let triple = code[next..].starts_with([c, c]);
        let close: String = std::iter::repeat_n(c, if triple { 3 } else { 1 }).collect();
        let mut end = if triple { next + 2 } else { next };
        let mut value = String::new();
        loop {
            if code[end..].starts_with(&close) {
                end += close.len();
                break;
            }
            let d = code[end..].chars().next().ok_or(Unread::Open)?;
            end += d.len_utf8();
            if d != '\\' {
                value.push(d);
                continue;
            }
            let e = code[end..].chars().next().ok_or(Unread::Open)?;
            end += e.len_utf8();
            let digits = match e {
                'x' => 2,
                'u' => 4,
                'U' => 8,
                _ => 0,
            };
            match e {
                _ if raw => value.extend([d, e]),
                '\\' | '\'' | '"' => value.push(e),
                'n' => value.push('\n'),
                't' => value.push('\t'),
                'r' => value.push('\r'),
                _ if digits > 0 => {
                    let number = code.get(end..end + digits).ok_or(Unread::Refused)?;
                    let spelled = u32::from_str_radix(number, 16).ok();
                    value.push(spelled.and_then(char::from_u32).ok_or(Unread::Refused)?);
                    end += digits;
                }
                _ => value.extend([d, e]),
            }
        }
        if formatted {
            for field in value.split('{').skip(1) {
                bare.push_str(field.split('}').next().unwrap_or_default());
                bare.push(' ');
            }
        }
        strings.push(value);
        at = end;
    }
    Ok(Lexed { strings, bare })
}

fn names(code: &str) -> impl Iterator<Item = &str> {
    code.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
}

/// Whether the code, without its literals, calls something that deletes. `list.remove(x)` and a
/// variable named `remove` do not.
fn deletes(bare: &str) -> bool {
    let tight: String = bare.replace(" .", ".").replace(". ", ".");
    let named = names(&tight).any(|w| {
        DELETERS.contains(&w)
            || ["DeleteFile", "DeleteFolder", "RemoveDirectory"]
                .iter()
                .any(|d| w.contains(d))
    });
    if named {
        return true;
    }
    // The names `os` goes by, and what is taken out of it.
    let mut modules = vec!["os".to_owned(), "nt".to_owned()];
    let mut depth = 0i32;
    let lines: String = (tight.chars())
        .map(|c| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            if c == '\n' && depth > 0 { ' ' } else { c }
        })
        .collect();
    for line in lines.split(['\n', ';']) {
        if let Some((name, value)) = line.split_once('=')
            && matches!(value.trim(), "os" | "nt")
        {
            modules.push(name.trim().to_owned());
        }
        let words: Vec<&str> = names(line).collect();
        if words.first() == Some(&"from")
            && matches!(words.get(1), Some(&"os" | &"nt"))
            && (words.contains(&"remove") || line.contains('*'))
        {
            return true;
        }
        modules.extend(
            (words.windows(3))
                .filter(|w| matches!(w[0], "os" | "nt") && w[1] == "as")
                .map(|w| w[2].to_owned()),
        );
    }
    tight.match_indices(".remove").any(|(at, found)| {
        let before = &tight[..at];
        let after = tight[at + found.len()..].chars().next();
        if after.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            return false;
        }
        let owner = (before.rsplit(|c: char| !(c.is_alphanumeric() || c == '_')))
            .next()
            .unwrap_or_default();
        modules.iter().any(|m| m == owner) || before.ends_with(')') && before.contains("__import__")
    })
}

/// Whether the code of a Python or Node program deletes something.
pub(super) fn erases(code: &str) -> bool {
    let bare = lex(code).map_or_else(|_| code.to_owned(), |lexed| lexed.bare);
    deletes(&bare)
        || [
            "rmSync",
            "unlinkSync",
            "rmdirSync",
            ".rm(",
            "{rm}",
            "{ rm }",
        ]
        .iter()
        .any(|d| bare.contains(d))
}

/// The paths a literal names: absolute ones, wherever in the text they stand, and ones that
/// climb.
fn paths(value: &str) -> Vec<&str> {
    let bytes = value.as_bytes();
    let mut found: Vec<&str> = (value.match_indices(':'))
        .filter_map(|(at, _)| {
            let drive = at.checked_sub(1)?;
            let letter = bytes[drive].is_ascii_alphabetic()
                && (drive == 0 || !bytes[drive - 1].is_ascii_alphanumeric());
            let rest = &value[at + 1..];
            // `C:` alone, or `C:\…`; `N: 5` is a label.
            // `C:x\y` at the start is a path from the folder of that drive.
            let relative = drive == 0 && (rest.is_empty() || rest.contains(['\\', '/']));
            (letter && (rest.starts_with(['\\', '/']) || relative))
                .then(|| value[drive..].split(['\n', '"', '\'']).next().unwrap_or(""))
        })
        .collect();
    if !found.is_empty() || value.contains('\n') {
        return found;
    }
    let parts = value.split(['/', '\\']).filter(|p| !p.is_empty()).count();
    // A rooted path without a drive, or a share; a pattern has other marks.
    let rooted = value.starts_with(['/', '\\'])
        && parts > 1
        && !value.contains([
            '*', '?', '<', '>', '|', '(', ')', '[', ']', '{', '}', '^', '$', '+',
        ]);
    let home = value == "~" || value.starts_with("~/") || value.starts_with("~\\");
    // `/Windows` is a folder here; `/Type` of a PDF is not. The session may stand on another
    // drive than the app, so the system drive is looked at too.
    let exists = |p: &str| std::path::Path::new(p).exists();
    let there = value.starts_with(['/', '\\'])
        && parts > 0
        && (exists(value) || exists(&format!("C:{value}")));
    if rooted || home || there || climbs(value) {
        found.push(value);
    }
    found
}

/// The path whose folder above the code takes (`os.path.dirname(r'…')`, `os.path.split`), when
/// no folder of the session holds that one.
fn climbed<'a>(code: &'a str, reachable: &dyn Fn(&str) -> bool) -> Option<&'a str> {
    ["dirname(", "path.split("]
        .iter()
        .flat_map(|call| {
            code.match_indices(call)
                .map(|(at, c)| &code[at + c.len()..])
        })
        .filter_map(|argument| {
            let quoted = argument
                .trim_start()
                .trim_start_matches(['r', 'R', 'b', 'f', 'u']);
            let quote = quoted.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            quoted[1..].split(quote).next()
        })
        .find(|path| {
            let above = path.trim_end_matches(['/', '\\']).rfind(['/', '\\']);
            is_absolute(path) && above.is_some_and(|at| !reachable(&path[..at]))
        })
}

/// A path cut into pieces (`r'…'[:3]`) may name any folder above it.
fn sliced(code: &str) -> bool {
    code.match_indices(['\'', '"']).any(|(at, quote)| {
        let before = &code[..at];
        let Some(open) = before.rfind(quote) else {
            return false;
        };
        code[at + 1..].starts_with('[') && is_absolute(&before[open + 1..])
    })
}

/// Whether a literal names a folder of keys, or a part of `.claude` other than the skills.
fn keys(strings: &[String]) -> Option<&String> {
    let parts =
        |s: &String| -> Vec<String> { s.split(['/', '\\']).map(str::to_lowercase).collect() };
    let skills = strings
        .iter()
        .any(|s| parts(s).iter().any(|p| p == "skills"));
    strings.iter().find(|s| {
        !s.contains(char::is_whitespace)
            && parts(s)
                .iter()
                .any(|p| KEYS.contains(&p.as_str()) || p == ".claude" && !skills)
    })
}

/// Whether the code can run nothing but itself.
pub(super) fn stays_in_python(code: &str) -> bool {
    lex(code).is_ok_and(|lexed| {
        let by_text = names(&lexed.bare).any(|w| w == "getattr")
            && lexed.strings.iter().any(|s| RUNS.contains(&s.as_str()));
        let order = (lexed.strings.iter())
            .any(|s| s.starts_with("--gui-chuoi") || s.starts_with("--nhan-don"));
        !names(&lexed.bare).any(|w| RUNS.contains(&w))
            && !lexed.bare.contains("import *")
            && !by_text
            && !order
    })
}

/// `reachable` says whether some folder of the session holds a path.
pub(super) fn judge(
    code: &str,
    reachable: &dyn Fn(&str) -> bool,
    read_only: &dyn Fn(&str) -> bool,
) -> Verdict {
    // A path alone is not Python: the word may be a script or something else.
    if is_absolute(code.trim_start()) || !code.contains(['(', '=']) && !code.contains("import") {
        return Verdict::AsBefore;
    }
    let lexed = match lex(code) {
        Ok(lexed) => lexed,
        Err(Unread::Refused) => return Verdict::AsBefore,
        Err(Unread::Open) => return unsplit(code, reachable),
    };
    let runs = !stays_in_python(code);
    let by_name = names(&lexed.bare).any(|w| w == "getattr")
        && (lexed.strings.iter()).any(|s| s == "remove" || DELETERS.contains(&s.as_str()));
    // Text that is run as code is read as code.
    let inner = names(&lexed.bare).any(|w| matches!(w, "exec" | "eval"))
        && (lexed.strings.iter()).any(|s| lex(s).is_ok_and(|l| deletes(&l.bare)));
    if deletes(&lexed.bare) || by_name || inner || moves(&lexed.bare, &lexed.strings, read_only) {
        return Verdict::Delete;
    }
    // A command for another program is read word by word, not as a path.
    if !runs && let Some(key) = keys(&lexed.strings) {
        return Verdict::Outside(key.clone());
    }
    if names(&lexed.bare).any(|w| TEMPORARY.contains(&w)) {
        return Verdict::Outside("thư mục tạm".into());
    }
    if profile(&lexed) {
        return Verdict::Outside("thư mục người dùng".into());
    }
    if sliced(code) {
        return Verdict::Outside("một phần của đường dẫn".into());
    }
    let outside = (lexed.strings.iter())
        .flat_map(|s| paths(s))
        .find(|p| !reachable(p))
        .or_else(|| climbed(code, reachable));
    match outside {
        Some(path) => Verdict::Outside(path.to_owned()),
        None if runs => Verdict::AsBefore,
        None => Verdict::Pass,
    }
}

/// Whether the code asks the system where the profile of the user is (`Path.home()`,
/// `os.environ['APPDATA']`). A variable or an attribute named `home` does not.
fn profile(lexed: &Lexed) -> bool {
    let tight: String = (lexed.bare.chars())
        .filter(|c| !c.is_whitespace())
        .collect();
    let reads = |w: &str| {
        matches!(
            w,
            "environ" | "environb" | "getenv" | "getenvb" | "expandvars"
        )
    };
    tight.contains("Path.home")
        || names(&lexed.bare).any(reads)
            && (lexed.strings.iter())
                .any(|s| names(&s.to_uppercase()).any(|w| PROFILE.contains(&w)))
}

/// Whether the code moves a file: what leaves a read only folder is gone from it.
fn moves(bare: &str, strings: &[String], read_only: &dyn Fn(&str) -> bool) -> bool {
    let tight = bare.replace(" .", ".").replace(". ", ".");
    let moving = ["shutil.move", "os.rename", "os.replace", ".rename("]
        .iter()
        .any(|m| tight.contains(m))
        || names(&tight).any(|w| w == "renames")
        // `Path.replace` takes a path; the text method takes two texts.
        || tight.contains("Path") && tight.contains(".replace(");
    moving && strings.iter().flat_map(|s| paths(s)).any(read_only)
}

/// Code whose literals cannot be told apart: asked about only when its text shows a delete or
/// a path no folder holds.
fn unsplit(code: &str, reachable: &dyn Fn(&str) -> bool) -> Verdict {
    if names(code).any(|w| RUNS.contains(&w)) {
        return Verdict::AsBefore;
    }
    if deletes(code) {
        return Verdict::Delete;
    }
    match code.lines().flat_map(paths_in_line).find(|p| !reachable(p)) {
        Some(path) => Verdict::Outside(path.to_owned()),
        None => Verdict::Pass,
    }
}

/// The paths with a drive a line of code shows.
fn paths_in_line(line: &str) -> Vec<&str> {
    let mut found = paths(line);
    found.retain(|p| p.get(1..2) == Some(":"));
    found
}

/// The code a command gives Python, where it stands (quotes included), in the order given.
/// Code a shell would expand first is not listed.
pub(super) fn codes(command: &str, bash: bool) -> Vec<(Range<usize>, String)> {
    let mut found = Vec::new();
    let (mut at, mut start) = (0, 0);
    let escape = if bash { '\\' } else { '`' };
    while let Some(c) = command[at..].chars().next() {
        let next = at + c.len_utf8();
        let after = command[next..].chars().next();
        // Text of a here-document or here-string is data.
        if c == '<' && after == Some('<') || !bash && c == '@' && matches!(after, Some('"' | '\''))
        {
            break;
        }
        if c == escape {
            at = next + after.map_or(0, char::len_utf8);
            continue;
        }
        if matches!(c, ';' | '|' | '\n') || c == '&' && !command[..at].ends_with('>') {
            start = next;
        }
        if !matches!(c, '"' | '\'') {
            at = next;
            continue;
        }
        let (mut end, mut code, mut expands) = (next, String::new(), false);
        loop {
            let Some(d) = command[end..].chars().next() else {
                return found;
            };
            end += d.len_utf8();
            let following = command[end..].chars().next();
            if d == c {
                break;
            }
            if c == '"' && d == escape {
                let Some(e) = following else {
                    return found;
                };
                end += e.len_utf8();
                if !bash || matches!(e, '\\' | '"' | '$' | '`') {
                    code.push(e);
                } else if e != '\n' {
                    code.extend([d, e]);
                }
                continue;
            }
            let variable =
                following.is_some_and(|e| e.is_ascii_alphanumeric() || "_{(?!#*@$".contains(e));
            expands |= c == '"' && (d == '$' && variable || bash && d == '`');
            code.push(d);
        }
        let ends = command[end..]
            .chars()
            .next()
            .is_none_or(|d| d.is_whitespace() || matches!(d, '|' | ';' | '>' | '<' | '&'));
        if ends && !expands && runs_code(&command[start..at]) {
            found.push((at..end, code));
        }
        at = end;
    }
    found
}

/// Whether `before` is a command line of Python that takes its code next.
fn runs_code(before: &str) -> bool {
    if !before.ends_with(char::is_whitespace) {
        return false;
    }
    let mut words = before
        .split_whitespace()
        .skip_while(|w| *w == "&" || encoding(w));
    let python = words.next().is_some_and(|w| {
        matches!(
            w.to_lowercase().as_str(),
            "python" | "python.exe" | "python3" | "py" | "py.exe"
        )
    });
    if !python {
        return false;
    }
    while let Some(word) = words.next() {
        match word {
            "-c" => return words.next().is_none(),
            "-I" | "-B" | "-E" | "-s" | "-u" | "-Xutf8" | "-3" => {}
            "-X" if words.next() == Some("utf8") => {}
            _ => return false,
        }
    }
    false
}

/// `PYTHONIOENCODING=utf-8`: how Python writes its text, and nothing else.
fn encoding(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, value)| {
        matches!(name, "PYTHONIOENCODING" | "PYTHONUTF8")
            && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    })
}

/// `command` without the settings of Python's encoding in front of it or of a statement.
pub(super) fn without_encoding(command: &str, bash: bool) -> String {
    let mut out = String::new();
    for line in command.split_inclusive([';', '\n']) {
        let body = line.trim_start();
        let lead = &line[..line.len() - body.len()];
        let kept = if bash {
            match body.split_once(' ') {
                Some((first, rest)) if encoding(first) => rest,
                _ => body,
            }
        } else {
            let set = body.trim_end_matches([';', '\n']).trim_end();
            let set = set.strip_prefix("$env:").and_then(|s| s.split_once('='));
            let harmless = set.is_some_and(|(name, value)| {
                let value = value.trim().trim_matches(['"', '\'']);
                encoding(&format!("{}={value}", name.trim()))
            });
            if harmless { "" } else { body }
        };
        out.push_str(lead);
        out.push_str(kept);
    }
    out
}
