//! Looking further into a command, only to ask less: its statements one by one, a variable it
//! sets to a path, and the code it hands to `python -c`. Any doubt leaves the command as it is,
//! to be judged word by word as before.

use std::ops::Range;

use super::{DELETES, climbs, is_absolute};

/// Variables that change what runs, or that a shell sets itself.
const OWN_VARIABLES: &[&str] = &[
    "_",
    "args",
    "env",
    "home",
    "path",
    "pwd",
    "ifs",
    "input",
    "true",
    "false",
    "null",
    "cdpath",
    "pythonpath",
    "pythonhome",
    "pythonstartup",
    "pathext",
    "psmodulepath",
];
/// Names in Python code that delete, move, run something else, climb out of a folder or build a
/// text the guard cannot read.
const UNREADABLE: &[&str] = &[
    "remove",
    "removedirs",
    "unlink",
    "rmtree",
    "rename",
    "renames",
    "move",
    "system",
    "popen",
    "subprocess",
    "startfile",
    "spawnl",
    "spawnv",
    "ctypes",
    "exec",
    "eval",
    "runpy",
    "importlib",
    "__import__",
    "getattr",
    "globals",
    "locals",
    "vars",
    "builtins",
    "__builtins__",
    "environ",
    "getenv",
    "expanduser",
    "expandvars",
    "home",
    "chdir",
    "parent",
    "parents",
    "dirname",
    "chr",
    "bytes",
    "bytearray",
    "fromhex",
    "decode",
    "create_subprocess_shell",
    "create_subprocess_exec",
    "execl",
    "execle",
    "execlp",
    "execv",
    "execve",
    "execvp",
    "execvpe",
    "spawnle",
    "spawnlp",
    "spawnlpe",
    "spawnve",
    "spawnvp",
    "spawnvpe",
    "posix_spawn",
    "send2trash",
    "DeleteFile",
    "DeleteFileW",
    "DeleteFolder",
    "truncate",
    "gettempdir",
    "mkstemp",
    "mkdtemp",
    "NamedTemporaryFile",
    "TemporaryFile",
    "TemporaryDirectory",
    "with_name",
];

struct Quoted {
    /// The word with its quotes.
    span: Range<usize>,
    double: bool,
}

struct Scan {
    statements: Vec<Range<usize>>,
    quoted: Vec<Quoted>,
}

/// The statements and quoted words of `text`. `None`: a block, a sub-command, a here-document,
/// a comment, an escape or an odd quote, so that the split is not certain.
fn scan(text: &str, bash: bool) -> Option<Scan> {
    let mut plain = text.to_owned();
    // Same length, so that places stay.
    for quiet in ["2>/dev/null", "2>$null", "2>&1"] {
        plain = plain.replace(quiet, &" ".repeat(quiet.len()));
    }
    if plain.contains("--%")
        || plain
            .chars()
            .any(|c| ('\u{2018}'..='\u{201f}').contains(&c))
    {
        return None;
    }
    let (mut statements, mut quoted) = (Vec::new(), Vec::new());
    let (mut start, mut at, mut last) = (0, 0, ' ');
    while let Some(c) = plain[at..].chars().next() {
        let next = at + c.len_utf8();
        let after = plain[next..].chars().next();
        match c {
            '"' | '\'' => {
                let double = c == '"';
                let mut end = next;
                loop {
                    let d = plain[end..].chars().next()?;
                    if d == c {
                        break;
                    }
                    if double && (d == '`' || plain[end..].starts_with("$(")) {
                        return None;
                    }
                    end += d.len_utf8();
                    if bash && double && d == '\\' {
                        end += plain[end..].chars().next()?.len_utf8();
                    }
                }
                quoted.push(Quoted {
                    span: at..end + 1,
                    double,
                });
                (at, last) = (end + 1, c);
                continue;
            }
            '(' | ')' | '{' | '}' | '`' | '#' => return None,
            '\\' if bash => return None,
            '<' if after == Some('<') => return None,
            '@' if !bash && matches!(after, Some('"' | '\'')) => return None,
            '&' if after != Some('&') => return None,
            _ => {}
        }
        // A pipeline or a list may go on in the next line.
        let cut = match c {
            ';' => 1,
            '\n' if !matches!(last, '|' | '&' | ',') => 1,
            '&' => 2,
            '|' if after == Some('|') => 2,
            _ => 0,
        };
        if cut > 0 {
            statements.push(start..at);
            start = at + cut;
            (at, last) = (start, ';');
            continue;
        }
        if !matches!(c, ' ' | '\t' | '\n') {
            last = c;
        }
        at = next;
    }
    statements.push(start..text.len());
    Some(Scan { statements, quoted })
}

/// Whether a statement gives a variable a value that a later one may use as a path: an
/// assignment, or a loop over paths.
fn binds(statement: &str) -> bool {
    const BEFORE: &[&str] = &[
        "do", "then", "else", "export", "declare", "local", "readonly",
    ];
    let mut words = statement
        .split_whitespace()
        .skip_while(|w| BEFORE.contains(w));
    let Some(first) = words.next() else {
        return false;
    };
    if matches!(first, "for" | "foreach" | "select") {
        return statement.contains(['/', '\\', '"', '\'', '$', '*', '~']);
    }
    let name = |n: &str| {
        let n = n.strip_prefix('$').unwrap_or(n).trim_end_matches('+');
        !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || "_:,$".contains(c))
    };
    first.split_once('=').is_some_and(|(n, _)| name(n))
        || first.starts_with('$') && words.next().is_some_and(|w| w.starts_with(['=', '+']))
}

/// The statements of a command, each a pipeline; `None` when there is one only, the split is
/// not certain or one of them binds a variable, so that the command is judged whole.
pub(super) fn statements(command: &str, bash: bool) -> Option<Vec<String>> {
    let text = command.replace("\r\n", "\n");
    let found = scan(&text, bash)?.statements;
    let all: Vec<String> = (found.into_iter())
        .map(|s| text[s].trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    (all.len() > 1 && !all.iter().any(|s| binds(s))).then_some(all)
}

/// `name="C:\…"` or `$name = '…'`: the name and the path.
fn assignment(statement: &str, bash: bool) -> Option<(&str, &str)> {
    let rest = if bash {
        statement
    } else {
        statement.strip_prefix('$')?
    };
    let (name, value) = rest.split_once('=')?;
    let (name, value) = if bash {
        (name, value)
    } else {
        (name.trim_end(), value.trim_start())
    };
    let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let value = value.strip_prefix(quote)?.strip_suffix(quote)?;
    let named = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !OWN_VARIABLES.contains(&name.to_lowercase().as_str());
    let path = is_absolute(value)
        && !value.contains(['"', '\'', '$', '`', '%', '\n'])
        && !(bash && value.contains(r"\\"));
    (named && path).then_some((name, value))
}

/// The places where the word `name` stands, each with whether it reads the variable (`$name`,
/// `${name}`) and nothing more.
fn uses(text: &str, name: &str, bash: bool) -> Vec<(Range<usize>, bool)> {
    let fold = |s: &str| {
        if bash {
            s.to_owned()
        } else {
            s.to_ascii_lowercase()
        }
    };
    let (low, name) = (fold(text), fold(name));
    let word = |c: char| c.is_alphanumeric() || c == '_';
    low.match_indices(&name)
        .filter_map(|(at, _)| {
            let (before, after) = (&low[..at], &low[at + name.len()..]);
            if before.ends_with(word) && !before.ends_with("${") || after.starts_with(word) {
                return None;
            }
            let braced = before.ends_with("${") && after.starts_with('}');
            let span = if braced {
                at - 2..at + name.len() + 1
            } else {
                at.saturating_sub(1)..at + name.len()
            };
            let rest = low[span.end.min(low.len())..].trim_start();
            let changed = ["=", "+=", "-=", "++", "--", "[", "."]
                .iter()
                .any(|s| rest.starts_with(s));
            Some((span, (braced || before.ends_with('$')) && !changed))
        })
        .collect()
}

/// `command` with the variables its first statements set to a path written out. Unchanged when
/// anything else could set or read them.
pub(super) fn filled(command: &str, bash: bool) -> String {
    try_filled(command, bash).unwrap_or_else(|| command.to_owned())
}

fn try_filled(command: &str, bash: bool) -> Option<String> {
    let mut text = command.replace("\r\n", "\n");
    loop {
        let found = scan(&text, bash)?;
        let first = found.statements.first()?.clone();
        let Some((name, value)) = assignment(text[first.clone()].trim(), bash) else {
            break;
        };
        let (name, value) = (name.to_owned(), value.to_owned());
        let next = found.statements.get(1)?.start;
        let rest = text[next..].to_owned();
        let quoted = scan(&rest, bash)?.quoted;
        let mut spans = Vec::new();
        for (span, reads) in uses(&rest, &name, bash) {
            if !reads {
                return None;
            }
            let inside = quoted.iter().find(|q| q.span.contains(&span.start));
            let with = match inside {
                // Single quotes keep the `$`.
                Some(q) if !q.double => continue,
                Some(_) => value.clone(),
                // Bash splits an unquoted value at its spaces.
                None if bash && value.contains(char::is_whitespace) => return None,
                None => format!("\"{value}\""),
            };
            spans.push((span, with));
        }
        if spans.is_empty() {
            return None;
        }
        text = super::words::replace(&rest, &spans);
    }
    Some(text)
}

/// The text between the quotes as the program gets it.
fn argument(text: &str, q: &Quoted, bash: bool) -> Option<String> {
    let inner = &text[q.span.start + 1..q.span.end - 1];
    if !bash {
        // Windows PowerShell drops or splits at a quote it hands to a program.
        let odd = if q.double {
            inner.contains(['$', '`'])
        } else {
            inner.contains('"')
        };
        return (!odd).then(|| inner.to_owned());
    }
    if !q.double {
        return Some(inner.to_owned());
    }
    if inner.contains(['$', '`']) || inner.contains("\\\"") || inner.contains("\\\n") {
        return None;
    }
    Some(inner.replace(r"\\", r"\"))
}

struct Literal {
    value: String,
    /// From the prefix to the closing quote.
    span: Range<usize>,
    formatted: bool,
}

/// The string literals of Python `code` and the code outside them (comments dropped). `None`:
/// three quotes, an escape that spells a character by its number, or a text left open.
fn literals(code: &str) -> Option<(Vec<Literal>, String)> {
    let (mut found, mut bare) = (Vec::new(), String::new());
    let mut at = 0;
    while let Some(c) = code[at..].chars().next() {
        let next = at + c.len_utf8();
        if c == '#' {
            at = code[at..].find('\n').map_or(code.len(), |e| at + e);
            continue;
        }
        if !matches!(c, '"' | '\'') {
            // Python reads some letters outside ASCII as ASCII ones.
            if !c.is_ascii() {
                return None;
            }
            bare.push(c);
            at = next;
            continue;
        }
        if code[next..].starts_with([c, c]) {
            return None;
        }
        let word = |d: char| d.is_ascii_alphanumeric() || d == '_';
        let kept = bare.trim_end_matches(word).len();
        let prefix = bare[kept..].to_lowercase();
        if !matches!(
            prefix.as_str(),
            "" | "r" | "u" | "b" | "f" | "rb" | "br" | "rf" | "fr"
        ) {
            return None;
        }
        bare.truncate(kept);
        bare.push('"');
        let raw = prefix.contains('r');
        let mut value = String::new();
        let mut end = next;
        loop {
            let d = code[end..].chars().next()?;
            end += d.len_utf8();
            if d == c {
                break;
            }
            if d == '\n' {
                return None;
            }
            if d != '\\' {
                value.push(d);
                continue;
            }
            let e = code[end..].chars().next()?;
            end += e.len_utf8();
            match e {
                _ if raw => value.extend([d, e]),
                '\\' | '\'' | '"' => value.push(e),
                'n' => value.push('\n'),
                't' => value.push('\t'),
                'r' => value.push('\r'),
                'x' | 'u' | 'U' | 'N' | '0'..='7' | 'a' | 'b' | 'f' | 'v' | '\n' => return None,
                _ => value.extend([d, e]),
            }
        }
        found.push(Literal {
            value,
            span: at - prefix.len()..end,
            formatted: prefix.contains('f'),
        });
        at = end;
    }
    Some((found, bare))
}

fn unreadable(code: &str) -> bool {
    code.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|w| UNREADABLE.contains(&w) || DELETES.contains(&w))
}

/// Whether every path `code` names is written whole and `writable` takes it.
fn readable(code: &str, writable: &dyn Fn(&str) -> bool) -> bool {
    let Some((found, bare)) = literals(code) else {
        return false;
    };
    // A path alone is not Python: the word may be a script or something else.
    if is_absolute(code.trim_start()) || !bare.contains('(') {
        return false;
    }
    // `path.split` gives the folder above.
    if unreadable(&bare) || bare.contains("os.replace") || bare.contains("path.split") {
        return false;
    }
    found.iter().enumerate().all(|(i, literal)| {
        let value = literal.value.as_str();
        let before = code[..literal.span.start].trim_end();
        let after = code[literal.span.end..].trim_start_matches([' ', '\t']);
        // Two literals side by side are one text.
        let joined = (found.get(i + 1)).is_some_and(|next| {
            code[literal.span.end..next.span.start.max(literal.span.end)]
                .trim()
                .is_empty()
        });
        if joined {
            return false;
        }
        // A replaced field of an f-string is code.
        if literal.formatted
            && value.contains('{')
            && (unreadable(value) || value.contains(['(', '/', '\\']) || value.contains(".."))
        {
            return false;
        }
        // Text with a line break or tab is not a path.
        if value.contains(['\n', '\r', '\t']) {
            return true;
        }
        // A drive in the middle: a second path inside a longer text.
        if [":/", ":\\"]
            .iter()
            .any(|d| value.match_indices(d).any(|(at, _)| at != 1))
        {
            return false;
        }
        let pathlike = value.contains(['/', '\\']) || climbs(value);
        let glued = before.ends_with(['+', '*', '%']) || after.starts_with(['+', '*', '[', '%']);
        if pathlike && glued || climbs(value) && value.contains(['%', '{']) {
            return false;
        }
        if !is_absolute(value) && !climbs(value) {
            return true;
        }
        // `Path.replace` moves a file over another; the text method takes no path.
        if before.ends_with(".replace(") {
            return false;
        }
        // Whole, and handed on as it is: no slice and no method changes it.
        let alone = before.is_empty() || before.ends_with(['(', '=', ',', '[', '{', ':']);
        let whole = after.is_empty() || after.starts_with([')', ',', ']', '}', ':', ';', '\n']);
        alone && whole && !value.contains('{') && writable(value)
    })
}

/// `statement` with the code of each `python -c` replaced by a short word, when every path the
/// code names is one that `writable` takes.
pub(super) fn hide_code(statement: &str, bash: bool, writable: &dyn Fn(&str) -> bool) -> String {
    let text = statement.replace("\r\n", "\n");
    let Some(found) = scan(&text, bash) else {
        return statement.to_owned();
    };
    let spans: Vec<(Range<usize>, String)> = (found.quoted.iter())
        .filter(|q| {
            runs_code(&text[..q.span.start])
                && (text[q.span.end..].chars().next())
                    .is_none_or(|c| c.is_whitespace() || matches!(c, '|' | ';' | '>' | '<'))
                && argument(&text, q, bash).is_some_and(|code| readable(&code, writable))
        })
        .map(|q| (q.span.clone(), "x".to_owned()))
        .collect();
    if spans.is_empty() {
        statement.to_owned()
    } else {
        super::words::replace(&text, &spans)
    }
}

/// Whether `before` ends a command line of Python that takes its code next.
fn runs_code(before: &str) -> bool {
    let command = before
        .rsplit(['|', ';', '\n', '&'])
        .next()
        .unwrap_or_default();
    // A redirection of errors stands before nothing here.
    let mut words = command.split_whitespace();
    let python = (words.next()).is_some_and(|w| {
        matches!(
            w.to_lowercase().as_str(),
            "python" | "python.exe" | "python3" | "py" | "py.exe"
        )
    });
    if !python || !before.ends_with(char::is_whitespace) {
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
