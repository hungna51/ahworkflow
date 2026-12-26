//! A Bash command as its words name files (G25 article 9): what `{a,b}` stands for, a name that is
//! partly in quotes in one piece, and without the wildcards of a pattern of `grep` or `sed`, which
//! name no file.

const PATTERN_FIRST: &[&str] = &["grep", "egrep", "fgrep", "rg", "sed"];
const LEAVES_OUT: &[&str] = &["-path", "-wholename", "-name", "-iname"];

/// One word: its text without quotes, whether part of it is quoted, whether all of it is.
#[derive(Default)]
struct Word {
    raw: String,
    bare: String,
    quoted: bool,
    open: bool,
}

/// `shell` for the search of key places only. Text whose quotes do not close comes back as it is.
pub(super) fn plain(shell: &str) -> String {
    let mut out = String::with_capacity(shell.len());
    let mut word = Word::default();
    let mut before = [String::new(), String::new()];
    let mut pattern = false;
    let mut quote = None;
    let mut chars = shell.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            word.raw.push(c);
            if c == q {
                quote = None;
            } else if c == '\\' && q == '"' {
                let next = chars.next().unwrap_or_default();
                word.raw.push(next);
                word.bare.extend([c, next]);
            } else {
                word.bare.push(c);
            }
        } else if matches!(c, '"' | '\'') {
            word.raw.push(c);
            word.quoted = true;
            quote = Some(c);
        } else if c.is_whitespace() || matches!(c, ';' | '|' | '&' | '(' | ')' | '<' | '>' | '`') {
            end(
                &mut out,
                std::mem::take(&mut word),
                &mut before,
                &mut pattern,
            );
            pattern &= c == ' ';
            out.push(c);
        } else {
            word.raw.push(c);
            word.bare.push(c);
            word.open = true;
        }
    }
    if quote.is_some() {
        return shell.to_owned();
    }
    end(&mut out, word, &mut before, &mut pattern);
    out
}

fn end(out: &mut String, word: Word, before: &mut [String; 2], pattern: &mut bool) {
    if word.raw.is_empty() {
        return;
    }
    let runs = word.bare.contains(['`']) || word.bare.contains("$(");
    let [not, test] = &*before;
    let left_out = LEAVES_OUT.contains(&test.as_str()) && ["-not", "!"].contains(&not.as_str());
    let is_pattern = *pattern && !word.raw.starts_with('-');
    if runs {
        out.push_str(&word.raw);
    } else if left_out {
        out.push('_');
    } else if is_pattern {
        out.push_str(&word.raw.replace(['*', '?', '['], "_"));
    } else if word.quoted && word.open && !word.bare.contains(['"', '\'']) {
        let all: Vec<_> = (spread(&word.bare).iter())
            .map(|w| format!("\"{w}\""))
            .collect();
        out.push_str(&all.join(" "));
    } else if !word.quoted {
        out.push_str(&spread(&word.raw).join(" "));
    } else {
        out.push_str(&word.raw);
    }
    if is_pattern {
        *pattern = false;
    }
    if !word.quoted && PATTERN_FIRST.contains(&word.raw.as_str()) {
        *pattern = true;
    }
    before.swap(0, 1);
    before[1] = word.raw;
}

/// `a{b,c}d` as `abd` and `acd`; one pair of braces is enough for what people write.
fn spread(word: &str) -> Vec<String> {
    let parts = word.split_once('{').and_then(|(head, rest)| {
        let (list, tail) = rest.split_once('}')?;
        let plain = !head.ends_with('$') && list.contains(',') && !list.contains('{');
        plain.then_some((head, list, tail))
    });
    let Some((head, list, tail)) = parts else {
        return vec![word.to_owned()];
    };
    (list.split(','))
        .map(|one| format!("{head}{one}{tail}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn words_name_what_bash_makes_of_them() {
        for (shell, wanted) in [
            ("ls ~/s/o-{a,b}/*.md", "ls ~/s/o-a/*.md ~/s/o-b/*.md"),
            ("cat ~/{.ssh,x}/id", "cat ~/.ssh/id ~/x/id"),
            ("cat \"/d/a b\"/1*/x", "cat \"/d/a b/1*/x\""),
            ("grep -rn 'a[^/]*' ~/x*", "grep -rn 'a_^/]_' ~/x*"),
            (
                "find . -not -path \"*/w/*\" -name a*",
                "find . -not -path _ -name a*",
            ),
            (
                "cat \"/d/a b\"/{.ssh,x}/c",
                "cat \"/d/a b/.ssh/c\" \"/d/a b/x/c\"",
            ),
            // These stay as they are.
            ("cat ${A,b} '/x*'", "cat ${A,b} '/x*'"),
            ("grep \"$(cat ~/.ssh/*)\" a", "grep \"$(cat ~/.ssh/*)\" a"),
            ("grep a; cat /x*", "grep a; cat /x*"),
            ("echo it's ~/{a,b}", "echo it's ~/{a,b}"),
        ] {
            assert_eq!(plain(shell), wanted, "{shell}");
        }
    }
}
