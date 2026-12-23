//! A command of bash or PowerShell split into words, only when the split is certain. It is
//! used to let through more than the word by word rules do, so any doubt gives `None` and the
//! command is judged as before.

use std::ops::Range;

use super::{LAUNCHERS, is_runner, name_of};

pub(super) struct Word {
    /// What the program gets: no quotes, the profile folder written out.
    pub text: String,
    /// Where the word stands in [`Split::text`], quotes included.
    pub span: Range<usize>,
    pub quoted: bool,
    /// It named the profile folder.
    pub home: bool,
}

/// Spans are places in the command with `\r\n` as `\n`.
pub(super) struct Split {
    pub segments: Vec<Vec<Word>>,
}

/// Besides the launchers, programs that run one of their words as a command.
const EVALUATORS: &[&str] = &["eval", "trap", "watch", "su", "source"];
/// Shells: they read their words again wherever they stand (`X=1 bash -c …`, `winpty cmd …`).
const SHELLS: &[&str] = &["cmd", "powershell", "pwsh", "bash", "sh", "wsl"];
/// Options that hand an interpreter its code as text.
const CODE_OPTIONS: &[&str] = &["-c", "-e", "--eval", "-p", "--print"];

/// `None`: an odd or nested quote, an escape, a variable other than the profile folder's, a
/// sub-command, a block, a comment, or a program that reads its words as a command again.
/// `home` is the profile folder.
pub(super) fn split(command: &str, bash: bool, home: Option<&str>) -> Option<Split> {
    let mut text = command.replace("\r\n", "\n");
    // Same length, so that places stay.
    for quiet in ["2>/dev/null", "2>$null", "2>&1"] {
        text = text.replace(quiet, &" ".repeat(quiet.len()));
    }
    if text.contains('\r')
        || text.contains(r#"\""#)
        || text.contains(r"\'")
        || text.chars().any(|c| ('\u{2018}'..='\u{201f}').contains(&c))
    {
        return None;
    }
    let home = home.filter(|h| !h.contains(['"', '\'', '$', '`', '%']) && kept(&text, bash));
    let boundary =
        |c: char| matches!(c, ' ' | '\t' | '\n' | ';' | '|' | '&' | '<' | '>') || !bash && c == ',';

    let mut segments: Vec<Vec<Word>> = vec![Vec::new()];
    let mut word: Option<Word> = None;
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let mut next = at + c.len_utf8();
        if boundary(c) {
            segments.last_mut()?.extend(word.take());
            if matches!(c, '\n' | ';' | '|' | '&') {
                segments.push(Vec::new());
            }
            at = next;
            continue;
        }
        if matches!(c, '"' | '\'') {
            if let Some(before) = word.take() {
                // Only `--out="a b"` and, in PowerShell, `-Path:"a b"`.
                if !(before.text.ends_with('=') || !bash && before.text.ends_with(':')) {
                    return None;
                }
                segments.last_mut()?.push(before);
            }
            let (mut inner, mut named) = (String::new(), false);
            loop {
                let d = text[next..].chars().next()?;
                if d == c {
                    next += 1;
                    break;
                }
                match d {
                    '\n' | '`' | '%' | '"' | '\'' => return None,
                    '$' if c == '"' && inner.is_empty() => {
                        next += reference(&text[next..], bash)?;
                        inner.push_str(home?);
                        named = true;
                        continue;
                    }
                    '$' => return None,
                    // An escape of bash inside double quotes.
                    '\\' if bash
                        && c == '"'
                        && text[next + 1..].starts_with(['\\', '"', '$', '`', '\n']) =>
                    {
                        return None;
                    }
                    _ => inner.push(d),
                }
                next += d.len_utf8();
            }
            if text[next..].chars().next().is_some_and(|d| !boundary(d)) {
                return None;
            }
            segments.last_mut()?.push(Word {
                text: inner,
                span: at..next,
                quoted: true,
                home: named,
            });
            at = next;
            continue;
        }
        let first = word.is_none();
        let w = word.get_or_insert_with(|| Word {
            text: String::new(),
            span: at..at,
            quoted: false,
            home: false,
        });
        match c {
            '$' if first => {
                next = at + reference(&text[at..], bash)?;
                let home = home?;
                // Bash splits the value of an unquoted variable at spaces.
                if bash && home.contains(char::is_whitespace) {
                    return None;
                }
                w.text.push_str(home);
                w.home = true;
            }
            '~' if first
                && text[next..]
                    .chars()
                    .next()
                    .is_none_or(|d| d == '/' || boundary(d) || !bash && d == '\\') =>
            {
                w.text.push_str(home?);
                w.home = true;
            }
            '$' | '`' | '%' | '^' | '(' | ')' | '{' | '}' => return None,
            '#' if first => return None,
            '\\' if bash => return None,
            c if c.is_whitespace() => return None,
            c => w.text.push(c),
        }
        w.span.end = next;
        at = next;
    }
    segments.last_mut()?.extend(word);
    let read_again = segments.iter().any(|segment| {
        let Some(first) = segment.first() else {
            return false;
        };
        let program = name_of(&first.text);
        LAUNCHERS.contains(&program.as_str())
            || segment
                .iter()
                .any(|w| SHELLS.contains(&name_of(&w.text).as_str()))
            || EVALUATORS.contains(&program.as_str())
            || is_runner(&program)
                && segment[1..]
                    .iter()
                    .any(|w| CODE_OPTIONS.contains(&w.text.as_str()))
    });
    (!read_again).then_some(Split { segments })
}

/// The length of the name of the profile folder that `text` starts with.
fn reference(text: &str, bash: bool) -> Option<usize> {
    let names: &[&str] = if bash {
        &["$HOME"]
    } else {
        &["$env:USERPROFILE", "$HOME"]
    };
    let name = names.iter().find(|n| {
        text.get(..n.len())
            .is_some_and(|t| t == **n || !bash && t.eq_ignore_ascii_case(n))
    })?;
    let after = &text[name.len()..];
    let ends = after.chars().next().is_none_or(|c| {
        matches!(
            c,
            '/' | '\\' | '"' | ' ' | '\t' | '\n' | ';' | '|' | '&' | '<' | '>'
        ) || !bash && c == ','
    });
    let assigned = after.trim_start().chars().take(2).any(|c| c == '=');
    (ends && !assigned).then_some(name.len())
}

/// Whether the command leaves the profile variable as it is: it names it only to read it.
fn kept(text: &str, bash: bool) -> bool {
    let (text, name, read) = if bash {
        (text.to_owned(), "HOME", "$")
    } else {
        (text.to_lowercase(), "userprofile", "$env:")
    };
    text.match_indices(name)
        .all(|(at, _)| text[..at].ends_with(read))
}

/// `command` with every naming of the profile folder written out, for the rules that read it
/// word by word. Unchanged when the split is not certain.
pub(super) fn expand(command: &str, bash: bool, home: Option<&str>) -> String {
    let Some(split) = split(command, bash, home) else {
        return command.to_owned();
    };
    let named: Vec<(Range<usize>, String)> = (split.segments.into_iter().flatten())
        .filter(|w| w.home)
        .map(|w| (w.span, format!("\"{}\"", w.text)))
        .collect();
    replace(&command.replace("\r\n", "\n"), &named)
}

/// `text` with each span (in order, not overlapping) replaced.
pub(super) fn replace(text: &str, spans: &[(Range<usize>, String)]) -> String {
    let mut out = text.to_owned();
    for (span, with) in spans.iter().rev() {
        out.replace_range(span.clone(), with);
    }
    out
}

/// The profile folder, with one kind of slash.
pub(super) fn home() -> Option<String> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .and_then(|h| h.into_string().ok())
        .filter(|h| !h.is_empty())
        .map(|h| h.replace('\\', "/"))
}
