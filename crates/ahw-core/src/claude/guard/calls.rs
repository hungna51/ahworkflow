//! The commands that the code of a Python or Node program runs, written as a shell would take
//! them, so that they are judged by the same rules.

/// What starts another program, in lower case.
const RUNS: &[&str] = &[
    "run",
    "call",
    "check_call",
    "check_output",
    "popen",
    "system",
    "getoutput",
    "getstatusoutput",
    "startfile",
    "spawn",
    "spawnsync",
    "exec",
    "execsync",
    "execfile",
    "execfilesync",
];
/// What stands for a value that the text does not tell.
const UNKNOWN: &str = "$x";

enum Token {
    Text(String),
    Name(String),
    Sign(char),
}

/// The command of each call in `code` that starts a program.
pub(super) fn calls(code: &str) -> Vec<String> {
    let tokens = tokens(code);
    (tokens.windows(2).enumerate())
        .filter(|(_, pair)| {
            matches!(pair, [Token::Name(name), Token::Sign('(')]
                if RUNS.contains(&name.to_lowercase().as_str()))
        })
        .map(|(at, _)| command(&tokens[at + 2..]))
        .filter(|line| !line.is_empty())
        .collect()
}

/// The words between the brackets of a call, without its named arguments and options.
fn command(tokens: &[Token]) -> String {
    let (mut words, mut word, mut some) = (Vec::new(), String::new(), false);
    let (mut depth, mut braces, mut listed) = (1, 0, false);
    // In a named argument: `cwd=x`.
    let mut named = false;
    for (i, token) in tokens.iter().enumerate() {
        match token {
            Token::Sign('{') => braces += 1,
            Token::Sign('}') => braces -= 1,
            _ if braces > 0 => {}
            Token::Sign('(') => depth += 1,
            Token::Sign(')') => depth -= 1,
            Token::Sign('[') => listed = true,
            Token::Sign('=') if depth == 1 => {
                named = true;
                (word, some) = (String::new(), false);
            }
            Token::Sign(',') => {
                if some && !named {
                    words.push(std::mem::take(&mut word));
                }
                some = false;
                named &= depth > 1;
            }
            Token::Sign(_) => {}
            _ if named => {}
            Token::Text(text) => {
                word.push_str(text);
                some = true;
            }
            // `sys.executable` is one value.
            Token::Name(_) if i > 0 && matches!(tokens[i - 1], Token::Sign('.')) => {}
            Token::Name(_) => {
                word.push_str(UNKNOWN);
                some = true;
            }
        }
        if depth == 0 {
            break;
        }
    }
    if some && !named {
        words.push(word);
    }
    match words.as_slice() {
        // One text is a line for the shell.
        [line] if !listed => line.clone(),
        _ => (words.iter())
            .map(|w| format!("\"{}\"", w.replace('"', " ")))
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn tokens(code: &str) -> Vec<Token> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(c) = code[at..].chars().next() {
        let rest = &code[at..];
        if c == '#' {
            at += rest.find('\n').unwrap_or(rest.len());
        } else if matches!(c, '"' | '\'' | '`') {
            let prefix = match found.last() {
                Some(Token::Name(n)) if n.len() <= 2 && code[..at].ends_with(n.as_str()) => {
                    let prefix = n.to_lowercase();
                    let known = prefix.chars().all(|c| matches!(c, 'r' | 'f' | 'b' | 'u'));
                    known.then(|| found.pop()).map(|_| prefix)
                }
                _ => None,
            }
            .unwrap_or_default();
            let quote: String = c.to_string();
            let close = match rest.starts_with(&quote.repeat(3)) {
                true => quote.repeat(3),
                false => quote,
            };
            let (text, len) = text(&rest[close.len()..], &close, prefix.contains('r'));
            let fields = c == '`' || prefix.contains('f');
            found.push(Token::Text(if fields { unfilled(&text) } else { text }));
            at += close.len() + len;
        } else if c.is_alphanumeric() || c == '_' {
            let name: String = (rest.chars())
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            at += name.len();
            found.push(Token::Name(name));
        } else {
            at += c.len_utf8();
            if !c.is_whitespace() {
                found.push(Token::Sign(c));
            }
        }
    }
    found
}

/// The text up to `close`, and how long it is written with it.
fn text(rest: &str, close: &str, raw: bool) -> (String, usize) {
    let (mut out, mut at) = (String::new(), 0);
    while let Some(c) = rest[at..].chars().next() {
        if rest[at..].starts_with(close) {
            return (out, at + close.len());
        }
        at += c.len_utf8();
        if c != '\\' {
            out.push(c);
            continue;
        }
        let Some(next) = rest[at..].chars().next() else {
            break;
        };
        at += next.len_utf8();
        match next {
            '\\' | '\'' | '"' | '`' if !raw => out.push(next),
            'n' if !raw => out.push('\n'),
            _ => out.extend([c, next]),
        }
    }
    (out, rest.len())
}

/// `text` with its fields, `{x}` or `${x}`, as values that are not known.
fn unfilled(text: &str) -> String {
    let (mut out, mut depth) = (String::new(), 0);
    for c in text.chars() {
        match c {
            '{' => {
                if depth == 0 {
                    if out.ends_with('$') {
                        out.pop();
                    }
                    out.push_str(UNKNOWN);
                }
                depth += 1;
            }
            '}' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}
