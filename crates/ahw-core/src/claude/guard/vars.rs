//! The variables of a command written out, so that a program or a folder behind one is seen.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use super::words;

/// Values that name each other may grow without end.
const LONGEST: usize = 500_000;

pub(super) struct Filled {
    /// The command without its assignments, and with the variables that hold one known text
    /// written out.
    pub text: String,
    /// A program is run that only another command names: `$(which x) …`, `& (…) …`.
    pub unknown: bool,
    /// Every text that is given to a variable.
    pub values: Vec<String>,
}

pub(super) fn filled(command: &str, bash: bool, temp: &Path) -> Filled {
    let mut values: BTreeMap<String, Vec<Option<String>>> = BTreeMap::new();
    let mut spans = Vec::new();
    for (span, name, value) in bindings(command, bash) {
        let name = if bash { name } else { name.to_lowercase() };
        let list = values.entry(name).or_default();
        if !list.contains(&value) {
            list.push(value);
        }
        // Not joined with the word before it. `x=$(a)` runs `a` and not what `a` prints.
        let runs = command[span.end..].trim_start_matches('"');
        let runs = bash && (runs.starts_with("$(") || runs.starts_with('`'));
        spans.push((span, if runs { "echo " } else { " " }.to_owned()));
    }
    for name in looped(command, bash) {
        values.entry(name).or_default().push(None);
    }
    let mut text = words::replace(command, &spans);
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let temp = temp.to_string_lossy().trim_end_matches('\\').to_owned();
    let known = [
        ("temp", Some(temp.clone())),
        ("tmp", Some(temp)),
        ("home", words::home()),
        ("userprofile", words::home()),
        ("appdata", var("APPDATA")),
        ("localappdata", var("LOCALAPPDATA")),
    ];
    let machine = |name: &str| {
        // `$tmp` of Bash is not `$TMP`.
        if bash && name.contains(|c: char| c.is_lowercase()) {
            return None;
        }
        let low = name.to_lowercase();
        (known.iter().find(|(n, _)| *n == low)).and_then(|(_, v)| v.clone())
    };
    // A value may name other variables.
    for _ in 0..5 {
        let mut changed = false;
        text = expanded(&text, bash, &mut |name, of_machine| {
            let own = if bash {
                name.to_owned()
            } else {
                name.to_lowercase()
            };
            let value = match values.get(&own).filter(|_| !of_machine).map(Vec::as_slice) {
                Some([one]) => one.clone(),
                Some(_) => None,
                None if of_machine || bash || own == "home" => machine(name),
                None => None,
            };
            let value = value.filter(|v| !v.contains('"'));
            changed |= value.is_some();
            value
        });
        if !changed || text.len() > LONGEST {
            break;
        }
    }
    let unknown = if bash {
        super::segments(&text, true)
            .iter()
            .any(|s| s.first().is_some_and(|w| w == "$"))
    } else {
        (text.match_indices('&')).any(|(at, _)| text[at + 1..].trim_start().starts_with('('))
    };
    Filled {
        text,
        unknown,
        values: values.into_values().flatten().flatten().collect(),
    }
}

/// The variables that a loop or `read` sets.
fn looped(command: &str, bash: bool) -> Vec<String> {
    let words: Vec<&str> = command
        .split(|c: char| c.is_whitespace() || matches!(c, ';' | '|' | '&' | '(' | ')' | '{'))
        .filter(|w| !w.is_empty())
        .collect();
    let mut names = Vec::new();
    for (i, word) in words.iter().enumerate() {
        match word.to_lowercase().as_str() {
            "for" if bash => names.extend(words.get(i + 1).map(|w| w.to_string())),
            "read" if bash => names.extend(
                (words[i + 1..].iter())
                    .take(6)
                    .take_while(|w| **w != "do" && !w.starts_with('<'))
                    .filter(|w| !w.starts_with('-'))
                    .map(|w| w.to_string()),
            ),
            "foreach" if !bash => names.extend(
                (words.get(i + 1).and_then(|w| w.strip_prefix('$'))).map(str::to_lowercase),
            ),
            _ => {}
        }
    }
    names
}

/// `text` with each `$name`, `${name}`, `$env:name` and `%name%` that `value` knows written out.
/// The second argument of `value` says whether only the machine sets it.
fn expanded(text: &str, bash: bool, value: &mut dyn FnMut(&str, bool) -> Option<String>) -> String {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let (mut out, mut at, mut open) = (String::new(), 0, None);
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        if out.len() > LONGEST {
            return out + rest;
        }
        let found = if c == '$' {
            let braced = rest[1..].starts_with('{');
            let start = 1 + usize::from(braced);
            let env = !bash
                && (rest.get(start..start + 4)).is_some_and(|p| p.eq_ignore_ascii_case("env:"));
            let start = start + if env { 4 } else { 0 };
            let len: usize = (rest[start..].chars())
                .take_while(|c| word(*c))
                .map(char::len_utf8)
                .sum();
            let end = start + len;
            let closed = !braced || rest[end..].starts_with('}');
            (len > 0 && closed).then(|| {
                let end = end + usize::from(braced);
                (&rest[start..start + len], env, end)
            })
        } else if c == '%' {
            let len = rest[1..].find('%').unwrap_or(0);
            let name = &rest[1..1 + len];
            (len > 0 && name.chars().all(word)).then_some((name, true, len + 2))
        } else {
            None
        };
        if let Some((name, env, end)) = found
            && let Some(v) = value(name, env)
        {
            // Outside quotes a value with spaces must stay one word.
            match open {
                Some(_) => out.push_str(&v),
                // Bash takes it apart at its spaces: `$G push` with `G="git -C x"`.
                None if bash && !v.contains(|c| ";|&(){}<>'`\n".contains(c)) => out.push_str(&v),
                None => out.extend(["\"", &v, "\""]),
            }
            at += end;
            continue;
        }
        match open {
            Some(q) if q == c => open = None,
            None if matches!(c, '"' | '\'') => open = Some(c),
            _ => {}
        }
        out.push(c);
        at += c.len_utf8();
    }
    out
}

/// Each `name=value` of the command: where it stands, and the text it sets if that is known. Of
/// one that is not known only the name and the sign are given, so that the rest is still read.
fn bindings(text: &str, bash: bool) -> Vec<(Range<usize>, String, Option<String>)> {
    let (mut found, mut at, mut starts, mut open) = (Vec::new(), 0, true, None);
    while let Some(c) = text[at..].chars().next() {
        if open.is_none()
            && starts
            && let Some((len, name, value)) = binding(&text[at..], bash)
        {
            found.push((at..at + len, name, value));
            at += len;
            starts = false;
            continue;
        }
        match open {
            Some(q) if q == c => open = None,
            None if matches!(c, '"' | '\'') => open = Some(c),
            _ => {}
        }
        starts = c.is_whitespace() || matches!(c, ';' | '&' | '|' | '(' | '{');
        at += c.len_utf8();
    }
    found
}

fn binding(text: &str, bash: bool) -> Option<(usize, String, Option<String>)> {
    let body = if bash { text } else { text.strip_prefix('$')? };
    let name: String = (body.chars())
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let mut rest = &body[name.len()..];
    if !bash {
        rest = rest.trim_start_matches(' ');
    }
    let adds = rest.starts_with("+=");
    rest = rest.strip_prefix('+').filter(|_| adds).unwrap_or(rest);
    rest = rest.strip_prefix('=').filter(|r| !r.starts_with('='))?;
    if !bash {
        rest = rest.trim_start_matches(' ');
    }
    let sign = text.len() - rest.len();
    let known = value(rest, bash)
        .filter(|(v, _)| !adds && !v.contains(&format!("${name}")))
        .filter(|(v, _)| !v.contains(&format!("${{{name}}}")));
    Some(match known {
        Some((v, len)) => (sign + len, name, Some(v)),
        None => (sign, name, None),
    })
}

/// A new place in the temporary folder: `$(mktemp -d)`, `Join-Path $env:TEMP 'x'`.
fn in_temp(text: &str, bash: bool) -> Option<(String, usize)> {
    if bash {
        let quoted = text.starts_with('"');
        let made = text[usize::from(quoted)..].strip_prefix("$(mktemp")?;
        let end = made.find(')')?;
        let plain = !made[..end].contains(['/', '\\', '$']) && !made[..end].contains("-p");
        let len = "$(mktemp".len() + end + 1 + 2 * usize::from(quoted);
        return plain.then(|| ("/tmp/mktemp".to_owned(), len));
    }
    let start = "join-path $env:temp ";
    let rest = (text.get(..start.len()))
        .filter(|s| s.eq_ignore_ascii_case(start))
        .map(|_| &text[start.len()..])?;
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let len = rest[1..].find(quote)?;
    let name = &rest[1..1 + len];
    Some((format!("$env:TEMP\\{name}"), start.len() + len + 2))
}

/// The text that a value is, and how long it is written.
fn value(text: &str, bash: bool) -> Option<(String, usize)> {
    if let Some(found) = in_temp(text, bash) {
        return Some(found);
    }
    let (mut out, mut at, mut quoted) = (String::new(), 0, false);
    while let Some(c) = text[at..].chars().next() {
        match c {
            '"' | '\'' if bash || !quoted => {
                let len = text[at + 1..].find(c)?;
                let inner = &text[at + 1..at + 1 + len];
                if inner.contains('`') || inner.contains("$(") || bash && inner.contains("\\\"") {
                    return None;
                }
                out.push_str(inner);
                quoted = true;
                at += len + 2;
            }
            _ if c.is_whitespace() || matches!(c, ';' | '&' | '|' | ')' | '}') => break,
            // Of PowerShell only a text in quotes: anything else is a command.
            _ if !bash || matches!(c, '`' | '<' | '>' | '(') => return None,
            _ => {
                out.push(c);
                at += c.len_utf8();
            }
        }
    }
    (quoted || bash).then_some((out, at))
}
