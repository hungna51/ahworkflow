//! Markdown of the assistant's replies (G19 batch 2b), drawn as elements: no HTML of the model
//! reaches the page, what looks like a tag stays text. Headings, bold, italic, lists, quotes,
//! links, inline code and code blocks; anything else is shown as it was written.
//! `Doc` draws a file with them, tables too, and opens nothing outside the place it is shown in.
// shortcut: no nested emphasis of one mark inside itself; a table of a reply keeps its pipes.

use std::path::PathBuf;
use std::sync::Arc;

use ahw_core::assistant::search;
use ahw_core::settings::SettingsStore;
use dioxus::prelude::*;

use super::find::OpenAt;
use crate::files_dock::{DockCtx, RealFs};
use crate::strings::t;

/// How deep lists, quotes and emphasis may nest; more is shown as written.
const DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq)]
enum Block {
    Heading(usize, Vec<Inline>),
    Para(Vec<Inline>),
    Code(String),
    List(Option<u64>, Vec<Vec<Block>>),
    Quote(Vec<Block>),
    Table(Vec<Vec<Inline>>, Vec<Vec<Vec<Inline>>>),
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
    /// A line of an old chat, as `chat_search` names it.
    Chat(String, usize),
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

/// Only `https://` pages, old chats and local `file:///` paths open; a network path does not.
pub fn target_of(url: &str) -> Option<Target> {
    if let Some(rest) = url.strip_prefix("https://") {
        return (!rest.trim().is_empty()).then(|| Target::Web(url.to_owned()));
    }
    if let Some((chat, line)) = search::read_link(url) {
        return Some(Target::Chat(chat, line));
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

/// The cells of a line of a table; `\|` is a pipe inside one.
fn cells(line: &str) -> Vec<Vec<Inline>> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let mut out = vec![String::new()];
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.next_if_eq(&'|').is_some() => out.last_mut().unwrap().push('|'),
            '|' => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    // The pipe that closes the line starts no cell.
    if out.len() > 1 && out.last().is_some_and(|c| c.trim().is_empty()) {
        out.pop();
    }
    out.iter().map(|c| inlines(c.trim(), 0)).collect()
}

/// A line with pipes and, under it, the line that makes it the head of a table.
fn starts_table(lines: &[&str]) -> bool {
    let [head, under, ..] = lines else {
        return false;
    };
    let under = under.trim();
    head.contains('|')
        && under.contains('|')
        && under.contains('-')
        && under.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

fn blocks(lines: &[&str], depth: usize) -> Vec<Block> {
    parse(lines, depth, false)
}

fn parse(lines: &[&str], depth: usize, tables: bool) -> Vec<Block> {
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
        } else if tables && starts_table(&lines[i..]) {
            let head = cells(line);
            let mut rows = Vec::new();
            i += 2;
            while i < lines.len() && lines[i].contains('|') && !starts_block(lines[i]) {
                rows.push(cells(lines[i]));
                i += 1;
            }
            out.push(Block::Table(head, rows));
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
            out.push(Block::Quote(parse(&inner, depth + 1, tables)));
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
                items.push(parse(&inner, depth + 1, tables));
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
            while i < lines.len()
                && !lines[i].trim().is_empty()
                && !starts_block(lines[i])
                && !(tables && starts_table(&lines[i..]))
            {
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

/// What the words lead to.
#[derive(Clone, Copy)]
enum Opens {
    /// Pages of the web and files, by a press.
    Reply(EventHandler<Target>),
    /// Only what `knows` knows; every other address is text.
    Page {
        knows: Callback<String, bool>,
        go: Callback<String>,
    },
    /// Nothing: these words are on a button already.
    Nothing,
}

impl Opens {
    /// The button on words that lead to `to` in the place the file is shown in.
    fn known(self, to: &str, words: impl FnOnce() -> Element) -> Option<Element> {
        let Opens::Page { knows, go } = self else {
            return None;
        };
        let to = Some(to.to_owned()).filter(|t| knows.call(t.clone()))?;
        let words = words();
        Some(rsx! {
            button { class: "kt-lien", r#type: "button", "data-role": "md-tep", onclick: move |_| go.call(to.clone()), {words} }
        })
    }
}

fn spans(list: &[Inline], open: Opens) -> Element {
    rsx! {
        for (i, node) in list.iter().enumerate() {
            span { key: "{i}", {span_of(node, open)} }
        }
    }
}

fn span_of(node: &Inline, open: Opens) -> Element {
    match node {
        Inline::Text(t) => rsx! { {t.clone()} },
        Inline::Bold(inner) => rsx! { strong { class: "font-semibold", {spans(inner, open)} } },
        Inline::Italic(inner) => rsx! { em { class: "italic", {spans(inner, open)} } },
        Inline::Code(t) => {
            let code = || {
                rsx! {
                    code { class: "break-all rounded bg-[var(--surface-2)] px-1 font-mono text-xs", {t.clone()} }
                }
            };
            open.known(t, code).unwrap_or_else(code)
        }
        Inline::Link(words, url) => match (open, target_of(url)) {
            (Opens::Reply(open), Some(target)) => rsx! {
                button {
                    class: "inline break-all text-left text-[var(--accent-c)] underline",
                    r#type: "button",
                    "data-role": "md-link",
                    title: match &target {
                        Target::Chat(..) => t("assistant.open_chat_at").to_owned(),
                        _ => url.clone(),
                    },
                    onclick: move |_| open.call(target.clone()),
                    {spans(words, Opens::Nothing)}
                }
            },
            // Not opened from here; where it points is still shown.
            _ => (open.known(url, || spans(words, Opens::Nothing)))
                .unwrap_or_else(|| rsx! { {spans(words, open)} " ({url})" }),
        },
    }
}

fn block_of(block: &Block, open: Opens) -> Element {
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
        Block::Table(head, rows) => rsx! {
            div { class: "overflow-x-auto",
                table {
                    thead {
                        tr {
                            for (i, cell) in head.iter().enumerate() {
                                th { key: "{i}", scope: "col", {spans(cell, open)} }
                            }
                        }
                    }
                    tbody {
                        for (i, row) in rows.iter().enumerate() {
                            tr { key: "{i}",
                                for (j, cell) in row.iter().enumerate() {
                                    td { key: "{j}", {spans(cell, open)} }
                                }
                            }
                        }
                    }
                }
            }
        },
        Block::Rule => rsx! { hr { class: "border-[var(--border-c)]" } },
    }
}

fn all(list: &[Block], open: Opens) -> Element {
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
    let chats = try_use_context::<OpenAt>();
    // Pages open by the rule of web links. A file opens as a double click in the Files dock
    // does: in a tab, and with the program the user set for its kind. Nothing else runs it.
    let open = use_callback(move |target: Target| match target {
        Target::Web(url) => crate::plugin_form::open_link(&url),
        Target::Chat(chat, line) => {
            if let Some(OpenAt(open)) = chats {
                open.call((chat, line));
            }
        }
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
        div { class: "min-w-0 space-y-2 break-words", {all(&parsed, Opens::Reply(open))} }
    }
}

/// The words without their marks.
fn plain(list: &[Inline]) -> String {
    let words = |node: &Inline| match node {
        Inline::Text(t) | Inline::Code(t) => t.clone(),
        Inline::Bold(inner) | Inline::Italic(inner) | Inline::Link(inner, _) => plain(inner),
    };
    list.iter().map(words).collect()
}

/// A file that is only read. Of what it names, only what `knows` knows can be pressed, and `go` gets
/// it; an address, a picture and a tag stay text.
#[component]
pub(crate) fn Doc(
    text: ReadSignal<String>,
    knows: Callback<String, bool>,
    go: Callback<String>,
) -> Element {
    let list = use_memo(move || parse(&text.read().lines().collect::<Vec<_>>(), 0, true));
    let list = list.read();
    let open = Opens::Page { knows, go };
    let heads: Vec<(usize, String)> = (list.iter().enumerate())
        .filter_map(|(i, b)| match b {
            Block::Heading(2, words) => Some((i, plain(words))),
            _ => None,
        })
        .collect();
    rsx! {
        div { class: "kt-md",
            if heads.len() > 2 {
                details { class: "kt-muc-luc",
                    summary { {t("kho.sk_contents")} " ({heads.len()})" }
                    div {
                        for (i, words) in heads {
                            button {
                                key: "{i}",
                                class: "kt-lien",
                                r#type: "button",
                                onclick: move |_| crate::plugin_kho::focus(&format!("#kho-md-{i}")),
                                {words}
                            }
                        }
                    }
                }
            }
            for (i, block) in list.iter().enumerate() {
                if let Block::Heading(2, words) = block {
                    h4 { key: "{i}", id: "kho-md-{i}", tabindex: "-1", {spans(words, open)} }
                } else {
                    div { key: "{i}", {block_of(block, open)} }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Vec<Block> {
        blocks(&text.lines().collect::<Vec<_>>(), 0)
    }

    /// A table of a file is drawn as one; what only starts like a table stays text.
    #[test]
    fn a_file_has_tables_and_a_reply_keeps_its_pipes() {
        const TEXT: &str = "Đầu\n| A | B |\n|:--|---|\n| x \\| y | **z** |\n| một ô |\n\n- mục\n  | C |\n  |---|\n  | 1 |\n\n| không phải bảng |";
        fn doc() -> Element {
            let (knows, go) = (use_callback(|_| false), use_callback(|_| {}));
            rsx! { Doc { text: TEXT, knows, go } }
        }
        let draw = |app: fn() -> Element| {
            let mut dom = VirtualDom::new(app);
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let h = draw(doc);
        assert_eq!(h.matches("<table").count(), 2, "{h}");
        assert_eq!(h.matches("<th ").count(), 3, "{h}");
        for words in ["x | y", ">z</", "một ô", "| không phải bảng |"] {
            assert!(h.contains(words), "{words}: {h}");
        }
        assert!(!h.contains(":--"), "{h}");
        let h = draw(|| rsx! { Markdown { text: TEXT } });
        assert!(!h.contains("<table") && h.contains("| A | B |"), "{h}");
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
