//! Looking further into a command, only to ask less: its statements one by one, a variable it
//! sets to a path, and the code it hands to `python -c`. Any doubt leaves the command as it is,
//! to be judged word by word as before.

use std::ops::Range;

use super::is_absolute;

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

/// The commands of a pipeline; `None` when the split is not certain.
pub(super) fn pipeline(statement: &str, bash: bool) -> Option<Vec<String>> {
    let found = scan(statement, bash)?;
    let (mut parts, mut start) = (Vec::new(), 0);
    for (at, _) in statement.match_indices('|') {
        if !found.quoted.iter().any(|q| q.span.contains(&at)) {
            parts.push(statement[start..at].trim().to_owned());
            start = at + 1;
        }
    }
    parts.push(statement[start..].trim().to_owned());
    Some(parts)
}

/// Whether a command writes what it prints into a file.
pub(super) fn redirects(command: &str, bash: bool) -> bool {
    let mut text = command.to_owned();
    for quiet in ["2>/dev/null", "2>$null", "2>&1"] {
        text = text.replace(quiet, &" ".repeat(quiet.len()));
    }
    scan(&text, bash).is_none_or(|found| {
        text.match_indices('>')
            .any(|(at, _)| !found.quoted.iter().any(|q| q.span.contains(&at)))
    })
}

/// Whether `script` only substitutes text: `s|a|b|g`, several joined by `;`. Such a script
/// writes no other file and runs nothing.
fn substitutes(script: &str) -> bool {
    let mut rest = script;
    loop {
        let Some(after) = rest.strip_prefix('s') else {
            return false;
        };
        let Some(mark) = after.chars().next().filter(|c| "|/#,:".contains(*c)) else {
            return false;
        };
        let (mut marks, mut escaped, mut end) = (0, false, None);
        for (at, c) in after.char_indices().skip(1) {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == mark {
                marks += 1;
                if marks == 2 {
                    end = Some(at + 1);
                    break;
                }
            } else if c == '\n' {
                return false;
            }
        }
        let Some(end) = end else {
            return false;
        };
        let flags =
            after[end..].trim_start_matches(|c: char| c.is_ascii_digit() || "gIi".contains(c));
        match flags.strip_prefix(';') {
            Some(next) => rest = next.trim_start(),
            None => return flags.is_empty(),
        }
    }
}

/// `command` with the script of each `sed -i` that only substitutes replaced by a short word,
/// so that its marks are not read as paths.
pub(super) fn hide_sed(command: &str, bash: bool) -> String {
    let text = command.replace("\r\n", "\n");
    let Some(found) = bash.then(|| scan(&text, bash)).flatten() else {
        return command.to_owned();
    };
    let spans: Vec<(Range<usize>, String)> = (found.quoted.iter())
        .filter(|q| {
            let before = &text[..q.span.start];
            let line = before
                .rsplit([';', '&', '|', '\n'])
                .next()
                .unwrap_or_default();
            let words: Vec<&str> = line.split_whitespace().collect();
            matches!(
                words.as_slice(),
                ["sed", "-i"] | ["sed", "-i", "-e"] | ["sed", "-i", "-E"]
            ) && substitutes(&text[q.span.start + 1..q.span.end - 1])
        })
        .map(|q| (q.span.clone(), "x".to_owned()))
        .collect();
    if spans.is_empty() {
        command.to_owned()
    } else {
        super::words::replace(&text, &spans)
    }
}

/// PowerShell forms that only read or hand text on, written as what they do: the text of a
/// here-string given to `Add-Content` or `Set-Content` is data, `ForEach-Object { $_ }` changes
/// nothing, and `(Get-Content …).Lines` reads what `Get-Content …` does.
pub(super) fn plain_powershell(command: &str) -> String {
    let mut text = command.replace("\r\n", "\n");
    // Data of a here-string, when a command that writes it takes it.
    let mut from = 0;
    while let Some(open) = text[from..].find("@'\n").map(|at| from + at) {
        let line = text[..open].rsplit(['\n', ';']).next().unwrap_or_default();
        let writes = line
            .split_whitespace()
            .next()
            .is_some_and(|w| ["add-content", "set-content"].contains(&w.to_lowercase().as_str()));
        let Some(end) = text[open..].find("\n'@").map(|at| open + at + 3) else {
            break;
        };
        let ends = (text[end..].chars().next()).is_none_or(|c| matches!(c, '\n' | ';'));
        // The file it writes is named in quotes before it, so the text is what is written.
        let target = line.contains('"') && !line.trim_end().to_lowercase().ends_with("path");
        if writes && target && ends && !line.contains('|') {
            text.replace_range(open..end, "x");
            from = open + 1;
        } else {
            from = end;
        }
    }
    let text = without_property_loops(&text);
    let lines: Vec<String> = text.split('\n').map(unwrapped).collect();
    lines.join("\n")
}

/// `text` without each `| ForEach-Object { $_ }` or `{ $_.Name }`, which only hands on what it
/// is given.
fn without_property_loops(text: &str) -> String {
    let mut out = String::new();
    for (i, part) in text.split('|').enumerate() {
        let rest = part.trim_start();
        let block = ["ForEach-Object", "foreach-object", "%"]
            .iter()
            .find_map(|name| rest.strip_prefix(name)?.trim_start().strip_prefix('{'));
        let after = block
            .and_then(|b| b.split_once('}'))
            .and_then(|(inside, after)| {
                let read = inside.trim().strip_prefix("$_")?;
                let property = read.strip_prefix('.').unwrap_or(read);
                (property.chars().all(|c| c.is_alphanumeric() || c == '_')).then_some(after)
            });
        match after {
            Some(after) if i > 0 => out.push_str(after),
            _ => {
                if i > 0 {
                    out.push('|');
                }
                out.push_str(part);
            }
        }
    }
    out
}

/// `(Get-Content x | Measure-Object -Line).Lines` at the start of a statement, without the
/// brackets and the property.
fn unwrapped(line: &str) -> String {
    let mut out = String::new();
    for (i, statement) in line.split("; ").enumerate() {
        if i > 0 {
            out.push_str("; ");
        }
        let trimmed = statement.trim();
        let inner = [").Lines", ").Count", ").Length"]
            .iter()
            .find_map(|end| trimmed.strip_suffix(end)?.strip_prefix('('));
        match inner {
            Some(inner) if !inner.contains(['(', ')', '{', '}', '$', '`']) => out.push_str(inner),
            _ => out.push_str(statement),
        }
    }
    out
}
