//! Markdown of the assistant's replies (G19 batch 2b), drawn as elements: no HTML of the model
//! reaches the page, what looks like a tag stays text. Headings, bold, italic, lists, quotes,
//! links, inline code and code blocks; anything else is shown as it was written.
// shortcut: no tables or nested emphasis of one mark inside itself; a table keeps its pipes.

use std::path::PathBuf;
use std::sync::Arc;

use ahw_core::settings::SettingsStore;
use dioxus::prelude::*;

use crate::files_dock::{DockCtx, RealFs};

/// How deep lists, quotes and emphasis may nest; more is shown as written.
const DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq)]
enum Block {
    Heading(usize, Vec<Inline>),
    Para(Vec<Inline>),
    Code(String),
    List(Option<u64>, Vec<Vec<Block>>),
    Quote(Vec<Block>),
    Rule,
}

#[derive(Debug, Clone, PartialEq)]
enum Inline {
    Text(String),
    Bold(Vec<Inline>),
    Italic(Vec<Inline>),
    Code(String),
    Link(Vec<Inline>, String),
}

/// What a link may open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Web(String),
    File(PathBuf),
}

/// `%20` and the like of a `file:` address.
fn decoded(text: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).ok()
}

/// Only `https://` pages and local `file:///` paths open; a network path does not.
pub fn target_of(url: &str) -> Option<Target> {
    if let Some(rest) = url.strip_prefix("https://") {
        return (!rest.trim().is_empty()).then(|| Target::Web(url.to_owned()));
    }
    let path = decoded(url.strip_prefix("file:///")?)?;
    let path = if cfg!(windows) {
        let b = path.as_bytes();
        let drive = b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':';
        drive.then_some(path)?
    } else {
        (!path.starts_with(['/', '\\'])).then(|| format!("/{path}"))?
    };
    Some(Target::File(path.into()))
}

/// The marker of a list line: its indent, the number of an ordered one, and where its text is.
fn marker(line: &str) -> Option<(usize, Option<u64>, usize)> {
    let body = line.trim_start_matches(' ');
    let indent = line.len() - body.len();
    let (number, len) = if body.starts_with(['-', '*', '+']) {
        (None, 1)
    } else {
        let digits = body.len() - body.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if !(1..=9).contains(&digits) || !body[digits..].starts_with(['.', ')']) {
            return None;
        }
        (body[..digits].parse().ok(), digits + 1)
    };
    body[len..]
        .starts_with(' ')
        .then_some((indent, number, indent + len + 1))
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.len() - line.trim_start_matches('#').len();
    let rest = line[level..].strip_prefix(' ')?;
    (1..=6).contains(&level).then_some((level, rest.trim()))
}

fn is_rule(line: &str) -> bool {
    let marks: Vec<char> = line.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 3 && ['-', '*', '_'].iter().any(|m| marks.iter().all(|c| c == m))
}

fn opens_code(line: &str) -> Option<&str> {
    let body = line.trim_start();
    ["```", "~~~"].into_iter().find(|f| body.starts_with(f))
}

fn starts_block(line: &str) -> bool {
    opens_code(line).is_some()
        || heading(line).is_some()
        || is_rule(line)
        || line.starts_with('>')
        || marker(line).is_some()
}

fn blocks(lines: &[&str], depth: usize) -> Vec<Block> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line.trim().is_empty() {
            i += 1;
        } else if let Some(fence) = opens_code(line) {
            let indent = line.len() - line.trim_start().len();
            let mut code = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with(fence) {
                let cut = lines[i].len() - lines[i].trim_start_matches(' ').len();
                code.push(&lines[i][cut.min(indent)..]);
                i += 1;
            }
            i += 1;
            out.push(Block::Code(code.join("\n")));
        } else if let Some((level, text)) = heading(line) {
            out.push(Block::Heading(level, inlines(text, 0)));
            i += 1;
        } else if is_rule(line) {
            out.push(Block::Rule);
            i += 1;
        } else if line.starts_with('>') && depth < DEPTH {
            let mut inner = Vec::new();
            while i < lines.len() && lines[i].starts_with('>') {
                let rest = &lines[i][1..];
                inner.push(rest.strip_prefix(' ').unwrap_or(rest));
                i += 1;
            }
            out.push(Block::Quote(blocks(&inner, depth + 1)));
        } else if let Some((indent, first, _)) = marker(line)
            && depth < DEPTH
        {
            let mut items = Vec::new();
            while let Some((at, number, text)) = lines.get(i).and_then(|l| marker(l))
                && at == indent
                && number.is_some() == first.is_some()
            {
                let mut inner = vec![&lines[i][text..]];
                i += 1;
                // Lines set in further than the marker belong to the item.
                while i < lines.len() {
                    let deeper = |l: &str| l.len() - l.trim_start_matches(' ').len() > indent;
                    let blank = lines[i].trim().is_empty();
                    if blank && !lines.get(i + 1).is_some_and(|l| deeper(l)) {
                        break;
                    }
                    if !blank && !deeper(lines[i]) {
                        break;
                    }
                    let cut = lines[i].len() - lines[i].trim_start_matches(' ').len();
                    inner.push(&lines[i][cut.min(text)..]);
                    i += 1;
                }
                items.push(blocks(&inner, depth + 1));
                // A blank line between two items keeps them in one list.
                if lines.get(i).is_some_and(|l| l.trim().is_empty())
                    && lines.get(i + 1).is_some_and(|l| marker(l).is_some())
                {
                    i += 1;
                }
            }
            out.push(Block::List(first, items));
        } else {
            let mut para = vec![line];
            i += 1;
            while i < lines.len() && !lines[i].trim().is_empty() && !starts_block(lines[i]) {
                para.push(lines[i]);
                i += 1;
            }
            out.push(Block::Para(inlines(&para.join("\n"), 0)));
        }
    }
    out
}

fn find(s: &[char], from: usize, what: &str) -> Option<usize> {
    let what: Vec<char> = what.chars().collect();
    (from..s.len()).find(|&i| s[i..].starts_with(&what))
}

/// Where the emphasis of `mark` that opens before `from` closes.
fn closing(s: &[char], from: usize, mark: &str) -> Option<usize> {
    let mut at = from;
    loop {
        let i = find(s, at, mark)?;
        let after = s.get(i + mark.len());
        let word_after = after.is_some_and(|c| c.is_alphanumeric());
        // `_` inside a word is part of the word; a single `*` is not a half of `**`.
        let half = mark == "*" && (after == Some(&'*') || s.get(i.wrapping_sub(1)) == Some(&'*'));
        // Of `***` the first mark closes what is inside, the last two close the bold.
        let early = mark.len() == 2 && after == mark.chars().next().as_ref();
        if i > from
            && !s[i - 1].is_whitespace()
            && !half
            && !early
            && !(mark.starts_with('_') && word_after)
        {
            return Some(i);
        }
        at = i + 1;
    }
}

/// `[text](url)` at `from`: the end of the text, the url and where the link ends.
fn link(s: &[char], from: usize) -> Option<(usize, String, usize)> {
    let mut depth = 0;
    let close = (from..s.len()).find(|&i| {
        match s[i] {
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => {}
        }
        depth == 0
    })?;
    if s.get(close + 1) != Some(&'(') {
        return None;
    }
    let mut depth = 0;
    let end = (close + 1..s.len())
        .take_while(|&i| s[i] != '\n')
        .find(|&i| {
            match s[i] {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            depth == 0
        })?;
    let url: String = s[close + 2..end].iter().collect();
    let url = url.trim().trim_start_matches('<').trim_end_matches('>');
    Some((close, url.to_owned(), end + 1))
}

fn inlines(text: &str, depth: usize) -> Vec<Inline> {
    if depth >= DEPTH {
        return vec![Inline::Text(text.to_owned())];
    }
    let s: Vec<char> = text.chars().collect();
    let take = |a: usize, b: usize| s[a..b].iter().collect::<String>();
    let mut out = Vec::new();
    let mut plain = String::new();
    // Marks with no closing further on, so they are not searched for again.
    let mut open: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let mut found = None;
        match c {
            '\\' if matches!(s.get(i + 1), Some('*' | '`' | '[' | ']' | '#')) => {
                plain.push(s[i + 1]);
                i += 2;
                continue;
            }
            '`' => {
                let n = s[i..].iter().take_while(|c| **c == '`').count();
                let mark = take(i, i + n);
                if let Some(end) = find(&s, i + n, &mark) {
                    found = Some((Inline::Code(take(i + n, end).trim().to_owned()), end + n));
                } else {
                    plain.push_str(&mark);
                    i += n;
                    continue;
                }
            }
            '*' | '_' => {
                let double = s.get(i + 1) == Some(&c);
                let mark = match (c, double) {
                    ('*', true) => "**",
                    ('*', false) => "*",
                    (_, true) => "__",
                    _ => "_",
                };
                let start = i + mark.len();
                let within_word =
                    c == '_' && i > 0 && (s[i - 1].is_alphanumeric() || s[i - 1] == '_');
                if !within_word
                    && !open.contains(&mark)
                    && s.get(start).is_some_and(|c| !c.is_whitespace())
                {
                    match closing(&s, start, mark) {
                        Some(end) => {
                            let inner = inlines(&take(start, end), depth + 1);
                            let node = if double {
                                Inline::Bold(inner)
                            } else {
                                Inline::Italic(inner)
                            };
                            found = Some((node, end + mark.len()));
                        }
                        None => open.push(mark),
                    }
                }
                if found.is_none() {
                    plain.push_str(mark);
                    i = start;
                    continue;
                }
            }
            '[' => {
                if let Some((close, url, end)) = link(&s, i) {
                    let words = inlines(&take(i + 1, close), depth + 1);
                    found = Some((Inline::Link(words, url), end));
                }
            }
            _ => {}
        }
        match found {
            Some((node, end)) => {
                if !plain.is_empty() {
                    out.push(Inline::Text(std::mem::take(&mut plain)));
                }
                out.push(node);
                i = end;
            }
            None => {
                plain.push(c);
                i += 1;
            }
        }
    }
    if !plain.is_empty() {
        out.push(Inline::Text(plain));
    }
    out
}

fn spans(list: &[Inline], open: EventHandler<Target>) -> Element {
    rsx! {
        for (i, node) in list.iter().enumerate() {
            span { key: "{i}", {span_of(node, open)} }
        }
    }
}

fn span_of(node: &Inline, open: EventHandler<Target>) -> Element {
    match node {
        Inline::Text(t) => rsx! { {t.clone()} },
        Inline::Bold(inner) => rsx! { strong { class: "font-semibold", {spans(inner, open)} } },
        Inline::Italic(inner) => rsx! { em { class: "italic", {spans(inner, open)} } },
        Inline::Code(t) => rsx! {
            code { class: "break-all rounded bg-[var(--surface-2)] px-1 font-mono text-xs", {t.clone()} }
        },
        Inline::Link(words, url) => match target_of(url) {
            Some(target) => rsx! {
                button {
                    class: "inline break-all text-left text-[var(--accent-c)] underline",
                    r#type: "button",
                    "data-role": "md-link",
                    title: url.clone(),
                    onclick: move |_| open.call(target.clone()),
                    {spans(words, open)}
                }
            },
            // Not opened from here; where it points is still shown.
            None => rsx! { {spans(words, open)} " ({url})" },
        },
    }
}

fn block_of(block: &Block, open: EventHandler<Target>) -> Element {
    match block {
        Block::Heading(1, words) => {
            rsx! { h3 { class: "text-base font-semibold", {spans(words, open)} } }
        }
        Block::Heading(2, words) => {
            rsx! { h4 { class: "text-sm font-semibold", {spans(words, open)} } }
        }
        Block::Heading(_, words) => rsx! { h5 { class: "font-semibold", {spans(words, open)} } },
        Block::Para(words) => rsx! { p { class: "whitespace-pre-wrap", {spans(words, open)} } },
        Block::Code(code) => rsx! {
            pre { class: "overflow-x-auto rounded-lg border border-[var(--border-c)] bg-[var(--surface-2)] p-2 font-mono text-xs",
                code { {code.clone()} }
            }
        },
        Block::List(None, items) => rsx! {
            ul { class: "list-disc space-y-1 pl-5",
                for (i, item) in items.iter().enumerate() {
                    li { key: "{i}", {all(item, open)} }
                }
            }
        },
        Block::List(Some(start), items) => rsx! {
            ol { class: "list-decimal space-y-1 pl-5", start: "{start}",
                for (i, item) in items.iter().enumerate() {
                    li { key: "{i}", {all(item, open)} }
                }
            }
        },
        Block::Quote(inner) => rsx! {
            blockquote { class: "space-y-2 border-l-2 border-[var(--border-c)] pl-3 text-[var(--text-muted)]", {all(inner, open)} }
        },
        Block::Rule => rsx! { hr { class: "border-[var(--border-c)]" } },
    }
}

fn all(list: &[Block], open: EventHandler<Target>) -> Element {
    rsx! {
        for (i, block) in list.iter().enumerate() {
            div { key: "{i}", {block_of(block, open)} }
        }
    }
}

/// A reply of the assistant.
#[component]
pub fn Markdown(text: String) -> Element {
    let dock = try_use_context::<DockCtx>();
    let settings = try_use_context::<Arc<SettingsStore>>();
    // Pages open by the rule of web links. A file opens as a double click in the Files dock
    // does: in a tab, and with the program the user set for its kind. Nothing else runs it.
    let open = use_callback(move |target: Target| match target {
        Target::Web(url) => crate::plugin_form::open_link(&url),
        Target::File(path) => {
            let Some(DockCtx(mut dock)) = dock else {
                return;
            };
            let rules = settings
                .as_ref()
                .map(|s| s.get().file_open_rules)
                .unwrap_or_default();
            let mut dock = dock.write();
            if dock.open_path(&path, &RealFs)
                && let Some(tab) = dock.active
            {
                dock.run_tab_rule(tab, &rules, &crate::files_open::SystemRunner);
            }
        }
    });
    let lines: Vec<&str> = text.lines().collect();
    let parsed = blocks(&lines, 0);
    rsx! {
        div { class: "min-w-0 space-y-2 break-words", {all(&parsed, open)} }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Vec<Block> {
        blocks(&text.lines().collect::<Vec<_>>(), 0)
    }

    #[test]
    fn names_and_lone_marks_stay_text() {
        for text in [
            "ve_tam_moi.py",
            "2 * 3 * 4",
            "a ** b",
            "snake_case_",
            "[x] y",
        ] {
            assert_eq!(
                read(text),
                [Block::Para(vec![Inline::Text(text.to_owned())])],
                "{text}"
            );
        }
    }

    #[test]
    fn bold_and_italic_together() {
        let text = |t: &str| Inline::Text(t.to_owned());
        assert_eq!(
            read("***x***"),
            [Block::Para(vec![Inline::Bold(vec![Inline::Italic(vec![
                text("x")
            ])])])]
        );
    }

    #[test]
    fn nested_lists_and_deep_quotes_end() {
        let Block::List(None, items) = &read("- a\n  - b\n\n- c")[0] else {
            panic!("a list");
        };
        assert_eq!(items.len(), 2);
        assert!(matches!(items[0][1], Block::List(None, _)));
        read(&">".repeat(10_000));
        read(&"[".repeat(2_000));
        read(&"*a ".repeat(2_000));
    }
}
