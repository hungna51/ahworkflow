//! The diff shown under a file edit of Claude Code, made before the tool runs.

use std::path::Path;

use serde_json::Value;

/// A larger file gets no diff.
const MAX_BYTES: u64 = 500 * 1024;
const MAX_LINES: usize = 400;
const MAX_LINE_CHARS: usize = 500;
const CONTEXT: usize = 3;
/// Past this many cells the changed middle is shown as all removed, then all added.
const MAX_CELLS: usize = 4_000_000;

/// The lines of the change `Edit`, `Write` or `MultiEdit` is about to make to `path`;
/// `None` when there is nothing to show.
pub(crate) fn of(tool: &str, input: &Value, path: &Path) -> Option<Vec<String>> {
    let old = match std::fs::metadata(path) {
        Ok(m) if m.len() > MAX_BYTES => return None,
        Ok(_) => std::fs::read_to_string(path).ok()?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return None,
    };
    let old = old.replace("\r\n", "\n");
    let new = match tool {
        "Write" => input["content"].as_str()?.replace("\r\n", "\n"),
        "Edit" => edit(&old, input)?,
        "MultiEdit" => input["edits"]
            .as_array()?
            .iter()
            .try_fold(old.clone(), |text, e| edit(&text, e))?,
        _ => return None,
    };
    let lines = lines(&old, &new);
    (!lines.is_empty()).then_some(lines)
}

fn edit(text: &str, input: &Value) -> Option<String> {
    let from = input["old_string"].as_str()?.replace("\r\n", "\n");
    let to = input["new_string"].as_str()?.replace("\r\n", "\n");
    if from.is_empty() {
        return text.is_empty().then_some(to);
    }
    if !text.contains(&from) {
        return None;
    }
    Some(if input["replace_all"].as_bool() == Some(true) {
        text.replace(&from, &to)
    } else {
        text.replacen(&from, &to, 1)
    })
}

/// `-`, `+` and space lines, with a little context around every change.
fn lines(old: &str, new: &str) -> Vec<String> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (x, y) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);

    let mut all: Vec<(char, &str)> = a[..head].iter().map(|l| (' ', *l)).collect();
    if x.len().saturating_mul(y.len()) > MAX_CELLS {
        all.extend(x.iter().map(|l| ('-', *l)));
        all.extend(y.iter().map(|l| ('+', *l)));
    } else {
        // Longest common subsequence: `len[i][j]` of `x[i..]` and `y[j..]`.
        let w = y.len() + 1;
        let mut len = vec![0u32; (x.len() + 1) * w];
        for i in (0..x.len()).rev() {
            for j in (0..y.len()).rev() {
                len[i * w + j] = if x[i] == y[j] {
                    len[(i + 1) * w + j + 1] + 1
                } else {
                    len[(i + 1) * w + j].max(len[i * w + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < x.len() || j < y.len() {
            if i < x.len() && j < y.len() && x[i] == y[j] {
                all.push((' ', x[i]));
                (i, j) = (i + 1, j + 1);
            } else if i < x.len() && (j == y.len() || len[(i + 1) * w + j] >= len[i * w + j + 1]) {
                all.push(('-', x[i]));
                i += 1;
            } else {
                all.push(('+', y[j]));
                j += 1;
            }
        }
    }
    all.extend(a[a.len() - tail..].iter().map(|l| (' ', *l)));

    let mut shown = vec![false; all.len()];
    for (i, (sign, _)) in all.iter().enumerate() {
        if *sign != ' ' {
            let end = (i + CONTEXT + 1).min(all.len());
            shown[i.saturating_sub(CONTEXT)..end].fill(true);
        }
    }
    let mut out = Vec::new();
    let mut last = None;
    for (i, (sign, line)) in all.iter().enumerate().filter(|(i, _)| shown[*i]) {
        if last.is_some_and(|l| l + 1 != i) {
            out.push(" ⋯".to_owned());
        }
        last = Some(i);
        let line: String = line.chars().take(MAX_LINE_CHARS).collect();
        out.push(format!("{sign}{line}"));
        if out.len() >= MAX_LINES {
            out.push(" ⋯".to_owned());
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::lines;

    #[test]
    fn a_change_keeps_a_little_context() {
        let old = "1\n2\n3\n4\n5\n6\n7\n8\n9";
        let new = "1\n2\n3\n4\nfive\n6\n7\n8\n9";
        assert_eq!(
            lines(old, new),
            [" 2", " 3", " 4", "-5", "+five", " 6", " 7", " 8"]
        );
        assert!(lines(old, old).is_empty());
    }
}
