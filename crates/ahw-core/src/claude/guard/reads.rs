//! What the assistant reads without asking in Auto (G19 item 25, the PO's rule of
//! 25/12/2026): any file or folder of this machine but the places of keys and sign-ins.
//! Whatever this file does not surely know to be a read is left to the rules of before.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::folders::{
    ACTING, KEY_FOLDERS, Places, READERS, hidden_glob, native, paths_of, printed_lines, read_only,
    real, sorting,
};
use super::{psread, words};

/// The folders of `.claude` that hold no sign-in, setting or hook.
const CLAUDE_OPEN: &[&str] = &[
    "skills", "projects", "plans", "plugins", "agents", "commands",
];
const KEY_FILES: &[&str] = &[
    ".env",
    ".git-credentials",
    ".netrc",
    "_netrc",
    ".npmrc",
    ".pypirc",
    ".pgpass",
    ".claude.json",
    ".credentials.json",
    "credentials.json",
    "credentials.toml",
    "credentials",
];
const KEY_ENDS: &[&str] = &[
    ".pem",
    ".pfx",
    ".p12",
    ".key",
    ".ppk",
    ".kdbx",
    ".jks",
    ".keystore",
];
/// Commands of PowerShell that show what stands in the files they are given.
const POWERSHELL_CONTENT: &[&str] = &[
    "get-content",
    "gc",
    "cat",
    "type",
    "select-string",
    "sls",
    "findstr",
    "rg",
];
const KEY_STARTS: &[&str] = &["id_rsa", "id_dsa", "id_ecdsa", "id_ed25519"];
/// Long options of the commands below whose value after `=` names no file.
const PLAIN_VALUES: &[&str] = &[
    "--color",
    "--format",
    "--printf",
    "--sort",
    "--time",
    "--time-style",
    "--block-size",
    "--max-depth",
    "--exclude",
    "--lines",
    "--bytes",
    "--unified",
];
/// The options of `grep` and `rg` that take a value, none of them a file.
const SEARCH_VALUES: &[&str] = &[
    "--include",
    "--exclude",
    "--exclude-dir",
    "--color",
    "--colour",
    "--context",
    "--after-context",
    "--before-context",
    "--max-count",
    "--max-depth",
    "--binary-files",
    "--glob",
    "--iglob",
    "--type",
    "--type-not",
    "--sort",
];
const SEARCH_FLAGS: &[&str] = &[
    "--line-number",
    "--ignore-case",
    "--files-with-matches",
    "--files-without-match",
    "--count",
    "--only-matching",
    "--no-messages",
    "--no-filename",
    "--with-filename",
    "--word-regexp",
    "--line-regexp",
    "--invert-match",
    "--extended-regexp",
    "--fixed-strings",
    "--perl-regexp",
    "--basic-regexp",
    "--text",
    "--quiet",
    "--silent",
    "--hidden",
    "--no-ignore",
    "--no-heading",
    "--heading",
    "--stats",
    "--multiline",
    "--smart-case",
    "--column",
];
/// The commands and rounds of loops one call may hold.
const MOST_COMMANDS: usize = 500;

/// How much of a path a command shows.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Look {
    /// The names of files.
    Names,
    /// What stands in one file.
    Content,
    /// What stands in every file under a folder.
    Deep,
}

/// Whether a call surely only reads, and only what the assistant may read.
pub(super) fn only(
    tool: &str,
    input: &Value,
    cwd: &Path,
    dirs: &[PathBuf],
    data_dir: &Path,
) -> bool {
    let own: Vec<&Path> = if dirs.is_empty() {
        vec![cwd]
    } else {
        dirs.iter().map(PathBuf::as_path).collect()
    };
    let mut shell = Shell {
        places: Places::of(data_dir),
        own: (own.iter())
            .filter_map(|d| real(&d.to_string_lossy(), cwd))
            .collect(),
        here: cwd.to_owned(),
        values: words::home()
            .map(|h| ("HOME".to_owned(), Arg::plain(h)))
            .into_iter()
            .collect(),
        left: MOST_COMMANDS,
        bash: tool != "PowerShell",
        looping: false,
    };
    let command = input["command"].as_str().unwrap_or_default();
    match tool {
        "Bash" | "Monitor" => tokens(command).is_some_and(|t| shell.run(&t).is_some()),
        "PowerShell" => shell.powershell(command) || psread::only(command, &shell),
        _ if READERS.contains(&tool) => {
            let look = match tool {
                "Glob" | "LS" => Look::Names,
                "Grep" => Look::Deep,
                _ => Look::Content,
            };
            (paths_of(tool, input).into_iter()).all(|p| shell.sees(&Arg::plain(p.to_owned()), look))
                // `Glob` in the profile folder with the pattern `.ssh/*`.
                && (tool != "Glob" || shell.lists(&input["path"], &input["pattern"]))
        }
        _ => false,
    }
}

/// What joins a command to the one before it.
#[derive(Clone, Copy, PartialEq)]
enum Link {
    Next,
    And,
    Or,
    Pipe,
}

enum Token {
    Word(Vec<Piece>),
    Link(Link),
}

/// A part of a word: text, or the name of a variable.
struct Piece {
    text: String,
    variable: bool,
    quoted: bool,
}

/// A word with its variables written out.
#[derive(Clone)]
pub(super) struct Arg {
    pub text: String,
    /// Holds a wildcard that the shell fills in.
    pub glob: bool,
}

impl Arg {
    pub fn plain(text: String) -> Self {
        Self { text, glob: false }
    }
}

impl Token {
    fn is(&self, keyword: &str) -> bool {
        matches!(self, Token::Word(pieces) if matches!(pieces.as_slice(),
            [p] if !p.quoted && !p.variable && p.text == keyword))
    }
}

pub(super) fn wild(text: &str) -> bool {
    text.contains(['*', '?', '['])
}

/// The words and links of a POSIX command. `None` for anything that could write or hide what is
/// read: a redirection to a file, a sub-command, a group, a background job, a comment.
fn tokens(command: &str) -> Option<Vec<Token>> {
    let text: Vec<char> = command.replace("\r\n", "\n").chars().collect();
    let mut out = Vec::new();
    // The word being read; `Some` as soon as a quote opens, so that `''` is a word.
    let mut word: Option<Vec<Piece>> = None;
    let mut quotes = false;
    let mut at = 0;
    let ends = |at: usize| {
        (text.get(at)).is_none_or(|c| c.is_whitespace() || matches!(c, ';' | '|' | '&'))
    };
    let follows = |at: usize, what: &str| {
        let what: Vec<char> = what.chars().collect();
        text.get(at..at + what.len()) == Some(what.as_slice()) && ends(at + what.len())
    };
    fn add(word: &mut Option<Vec<Piece>>, c: char, quoted: bool) {
        let pieces = word.get_or_insert_default();
        match pieces.last_mut() {
            Some(p) if !p.variable && p.quoted == quoted => p.text.push(c),
            _ => pieces.push(Piece {
                text: c.into(),
                variable: false,
                quoted,
            }),
        }
    }
    while let Some(&c) = text.get(at) {
        at += 1;
        let next = text.get(at).copied();
        if c == '$' {
            let braced = next == Some('{');
            let from = at + usize::from(braced);
            let len = (text.get(from..)?.iter())
                .take_while(|c| c.is_ascii_alphanumeric() || **c == '_')
                .count();
            let name: String = text.get(from..from + len)?.iter().collect();
            if name.starts_with(|c: char| c.is_ascii_digit())
                || braced && (name.is_empty() || text.get(from + len) != Some(&'}'))
                || !quotes && matches!(next, Some('\'' | '"'))
                || matches!(
                    next,
                    Some('(' | '[' | '?' | '!' | '@' | '*' | '#' | '$' | '-')
                )
            {
                return None;
            }
            if name.is_empty() {
                add(&mut word, c, quotes);
                continue;
            }
            word.get_or_insert_default().push(Piece {
                text: name,
                variable: true,
                quoted: quotes,
            });
            at = from + len + usize::from(braced);
            continue;
        }
        if c == '`' {
            return None;
        }
        if quotes {
            match (c, next) {
                ('"', _) => quotes = false,
                ('\\', Some('\n')) => at += 1,
                ('\\', Some(e @ ('"' | '\\' | '$' | '`'))) => {
                    add(&mut word, e, true);
                    at += 1;
                }
                _ => add(&mut word, c, true),
            }
            continue;
        }
        let link = match c {
            '"' => {
                quotes = true;
                word.get_or_insert_default();
                continue;
            }
            '\'' => {
                word.get_or_insert_default();
                let len = text.get(at..)?.iter().position(|c| *c == '\'')?;
                for c in text.get(at..at + len)? {
                    add(&mut word, *c, true);
                }
                at += len + 1;
                continue;
            }
            '\\' => {
                at += 1;
                if next? != '\n' {
                    add(&mut word, next?, true);
                }
                continue;
            }
            '>' | '&' if c == '>' || next == Some('>') => {
                // Only to nowhere, or one stream into the other.
                let number = matches!(word.as_deref(), Some([p])
                    if !p.quoted && !p.variable && matches!(p.text.as_str(), "1" | "2"));
                if number && c == '>' {
                    word = None;
                }
                let mut to = at + usize::from(c == '&');
                if follows(to, "&1") || follows(to, "&2") {
                    at = to + 2;
                } else {
                    while text.get(to) == Some(&' ') {
                        to += 1;
                    }
                    if !follows(to, "/dev/null") {
                        return None;
                    }
                    at = to + "/dev/null".len();
                }
                None
            }
            '<' | '(' | ')' => return None,
            '{' | '}' => {
                // `--include=*.{a,b}` makes more words that start the same.
                let choice = matches!(word.as_deref().and_then(<[_]>::first), Some(p)
                    if p.text.starts_with("--include=") || p.text.starts_with("--exclude"));
                if !choice {
                    return None;
                }
                add(&mut word, c, true);
                continue;
            }
            '#' if word.is_none() => return None,
            '~' if word.is_none() => {
                if next != Some('/') && !ends(at) {
                    return None;
                }
                word = Some(vec![Piece {
                    text: "HOME".into(),
                    variable: true,
                    quoted: true,
                }]);
                continue;
            }
            '\n' => Some(Link::Next),
            ';' if next != Some(';') => Some(Link::Next),
            '&' if next == Some('&') => Some(Link::And),
            '|' if next == Some('|') => Some(Link::Or),
            '|' if next != Some('&') => Some(Link::Pipe),
            ';' | '&' | '|' => return None,
            c if c.is_whitespace() => None,
            c => {
                add(&mut word, c, false);
                continue;
            }
        };
        out.extend(word.take().map(Token::Word));
        // A line may break after `&&`, `||` and `|`.
        let goes_on = matches!(out.last(), Some(Token::Link(l)) if *l != Link::Next);
        if let Some(link) = link.filter(|_| c != '\n' || !goes_on) {
            at += usize::from(matches!(link, Link::And | Link::Or));
            out.push(Token::Link(link));
        }
    }
    if quotes {
        return None;
    }
    out.extend(word.map(Token::Word));
    Some(out)
}

#[derive(Clone)]
pub(super) struct Shell {
    places: Places,
    own: Vec<Vec<String>>,
    /// The folder the shell stands in.
    pub here: PathBuf,
    values: BTreeMap<String, Arg>,
    left: usize,
    bash: bool,
    /// Inside `for … done`, whose rounds may be more than the ones followed here.
    looping: bool,
}

/// `PATH` and the like change what a command runs, and the shell itself sets `_`.
fn free_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && (name.len() == 1 || name == name.to_lowercase())
}

impl Shell {
    /// `x=value` as a command of its own.
    fn assigned(&self, word: &[Piece]) -> Option<(String, Arg)> {
        let (first, rest) = word.split_first()?;
        let (name, start) = first.text.split_once('=')?;
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '_';
        // The shell writes out a `~` behind the sign.
        let odd = |text: &str| wild(text) || text.contains('~');
        if first.quoted
            || first.variable
            || !free_name(name)
            || !name.chars().all(plain)
            || odd(start)
            || (rest.iter()).any(|p| !p.quoted && !p.variable && odd(&p.text))
        {
            return None;
        }
        let mut value = Arg::plain(start.to_owned());
        for p in rest {
            let text = match p.variable {
                true => self.values.get(&p.text).filter(|v| !v.glob)?.text.as_str(),
                false => p.text.as_str(),
            };
            value.text.push_str(text);
        }
        Some((name.to_owned(), value))
    }

    pub fn home(&self) -> Option<String> {
        self.values.get("HOME").map(|h| h.text.clone())
    }

    fn arg(&self, pieces: &[Piece]) -> Option<Arg> {
        let mut arg = Arg::plain(String::new());
        for p in pieces {
            let value = match p.variable {
                true => self.values.get(&p.text)?.clone(),
                false => Arg::plain(p.text.clone()),
            };
            // Without quotes the shell would split the value, or the names a wildcard stands for,
            // and an empty one is no word at all.
            if p.variable
                && !p.quoted
                && (value.glob || value.text.is_empty() || value.text.contains(char::is_whitespace))
            {
                return None;
            }
            arg.glob |= value.glob || !p.quoted && wild(&value.text);
            arg.text.push_str(&value.text);
        }
        Some(arg)
    }

    /// Follows the commands from the folder the shell stands in. `None`: not all of them are
    /// known to read what may be read.
    fn run(&mut self, tokens: &[Token]) -> Option<()> {
        let mut at = 0;
        let mut before = Link::Next;
        // Whether the command surely runs: only then does its `cd` say where the next one is.
        let mut sure = true;
        let mut moved = false;
        while let Some(token) = tokens.get(at) {
            if let Token::Link(link) = token {
                sure = match link {
                    Link::Next => true,
                    Link::And => sure && moved,
                    Link::Or => false,
                    Link::Pipe => sure,
                };
                before = *link;
                at += 1;
                continue;
            }
            if token.is("for") {
                at = self.each(tokens, at)?;
                moved = false;
                continue;
            }
            let words: Vec<&[Piece]> = (tokens.get(at..)?.iter())
                .map_while(|t| match t {
                    Token::Word(pieces) => Some(pieces.as_slice()),
                    Token::Link(_) => None,
                })
                .collect();
            at += words.len();
            let piped =
                before == Link::Pipe || matches!(tokens.get(at), Some(Token::Link(Link::Pipe)));
            if let [word] = words.as_slice()
                && let Some((name, value)) = self.assigned(word)
            {
                // Only where it surely sets the variable, for all that comes after.
                (sure && !piped && !self.looping).then_some(())?;
                self.values.insert(name, value);
                moved = false;
                continue;
            }
            let args = (words.iter().map(|w| self.arg(w))).collect::<Option<Vec<_>>>()?;
            moved = args.first().is_some_and(|a| a.text == "cd");
            if moved {
                (sure && !piped).then_some(())?;
                self.moves(args.get(1..)?)?;
            } else {
                self.reads(&args).then_some(())?;
            }
        }
        Some(())
    }

    /// Runs `for x in …; do …; done` once for each value; the place after it.
    fn each(&mut self, tokens: &[Token], at: usize) -> Option<usize> {
        let Token::Word(name) = tokens.get(at + 1)? else {
            return None;
        };
        let [name] = name.as_slice() else {
            return None;
        };
        if name.quoted || name.variable || !free_name(&name.text) {
            return None;
        }
        tokens.get(at + 2)?.is("in").then_some(())?;
        let mut values = Vec::new();
        let mut at = at + 3;
        while let Token::Word(pieces) = tokens.get(at)? {
            let value = self.arg(pieces)?;
            (!value.glob || self.sees(&value, Look::Names)).then_some(())?;
            values.push(value);
            at += 1;
        }
        while matches!(tokens.get(at)?, Token::Link(Link::Next)) {
            at += 1;
        }
        tokens.get(at)?.is("do").then_some(())?;
        let from = at + 1;
        let mut depth = 0;
        let mut starts = true;
        at = from;
        loop {
            let token = tokens.get(at)?;
            if starts && token.is("done") {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            }
            depth += usize::from(starts && token.is("for"));
            starts = matches!(token, Token::Link(_)) || starts && token.is("do");
            at += 1;
        }
        let here = self.here.clone();
        let outer = std::mem::replace(&mut self.looping, true);
        for value in values {
            self.left = self.left.checked_sub(1)?;
            self.values.insert(name.text.clone(), value);
            self.run(tokens.get(from..at)?)?;
        }
        // Behind a pipe or a condition the value and the folder may be others.
        self.values.remove(&name.text);
        self.looping = outer;
        (self.here == here).then_some(())?;
        matches!(tokens.get(at + 1), None | Some(Token::Link(_))).then_some(at + 1)
    }

    pub fn moves(&mut self, args: &[Arg]) -> Option<()> {
        let [to] = args else {
            return None;
        };
        if to.glob || to.text.is_empty() || to.text.starts_with('-') || !self.sees(to, Look::Names)
        {
            return None;
        }
        let to = self.here.join(self.native(&to.text));
        // Where the shell may not go in, it stays, and the next command runs there.
        self.here = to.read_dir().is_ok().then_some(to)?;
        Some(())
    }

    /// Whether one command is known to only read, and reads what may be read.
    fn reads(&mut self, args: &[Arg]) -> bool {
        self.left = self.left.saturating_sub(1);
        let Some((program, args)) = args.split_first() else {
            return true;
        };
        if self.left == 0 || program.glob {
            return false;
        }
        // A name that starts with a wildcard may be filled in by one that reads as an option.
        let bare = args.iter().any(starts_wild);
        let safe = |a: &Arg| {
            let name = a.text.split('=').next().unwrap_or_default();
            !a.text.starts_with('-')
                || !a.glob
                    && !ACTING.contains(&name)
                    && !a.text.contains(['/', '\\'])
                    && !a.text.contains("..")
                    && (name == a.text || PLAIN_VALUES.contains(&name))
        };
        let files = |look: Look| {
            (args.iter()).all(|a| safe(a) && (a.text.starts_with('-') || self.sees(a, look)))
        };
        match program.text.as_str() {
            "timeout" => {
                let lasts = args.first().is_some_and(|a| {
                    let n = a.text.trim_end_matches(['s', 'm', 'h']);
                    !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
                });
                lasts && args.len() > 1 && self.reads(&args[1..])
            }
            // The shell looks into the folder of a wildcard, whatever the command does with it.
            "echo" | "true" | "pwd" | "basename" | "dirname" | "tr" => {
                args.iter().all(|a| !a.glob || self.sees(a, Look::Names))
            }
            "date" => args.iter().all(|a| a.text.starts_with('+')),
            "ls" => files(Look::Names),
            "cat" | "head" | "tail" => files(Look::Content),
            "grep" | "egrep" | "fgrep" => self.searches(false, args),
            _ if bare => false,
            "rg" => self.searches(true, args),
            "du" | "stat" | "realpath" | "readlink" | "which" => files(Look::Names),
            "find" => self.finds(args),
            "wc" | "nl" | "tac" | "cmp" | "comm" | "md5sum" | "sha1sum" | "sha256sum" => {
                files(Look::Content)
            }
            "diff" => files(Look::Deep),
            // A second file of `uniq` is written, and so is what `sort -o` names.
            "uniq" => args.iter().all(|a| a.text.starts_with('-') && safe(a)),
            "sort" => {
                args.iter()
                    .all(|a| !a.text.starts_with('-') || sorting(&a.text))
                    && files(Look::Content)
            }
            "sed" => {
                let words: Vec<_> = args.iter().map(|a| (a.text.clone(), a.glob)).collect();
                let lines = printed_lines(&words).map(<[_]>::len);
                lines.is_some_and(|n| {
                    (args[args.len() - n..].iter()).all(|a| self.sees(a, Look::Content))
                })
            }
            "cut" => {
                let mut rest = args.iter();
                while let Some(a) = rest.next() {
                    let ok = match a.text.as_str() {
                        // The separator may be a slash.
                        "-b" | "-c" | "-f" | "-d" => rest.next().is_some_and(|v| !v.glob),
                        long if long.starts_with("--") => false,
                        short if short.starts_with('-') => !a.glob,
                        _ => self.sees(a, Look::Content),
                    };
                    if !ok {
                        return false;
                    }
                }
                true
            }
            "git" => self.git(args),
            "node" => self.index_search(args),
            _ => false,
        }
    }

    /// `node …/context-mode/<version>/search.mjs <id> <words> <folder>`: how the plugin
    /// context-mode has the rest of a long result read. It looks into the index of that folder
    /// and does nothing else.
    pub fn index_search(&self, args: &[Arg]) -> bool {
        let [script, words @ ..] = args else {
            return false;
        };
        if words.len() > 3 || args.iter().any(|a| a.glob) {
            return false;
        }
        let at = |path: &str| real(&self.native(path), &self.here);
        let plugin = (self.home()).and_then(|h| {
            at(&format!(
                "{h}/.claude/plugins/cache/context-mode/context-mode"
            ))
        });
        let rest = (plugin.zip(at(&script.text)))
            .and_then(|(plugin, script)| script.strip_prefix(plugin.as_slice()).map(<[_]>::to_vec));
        let folder = words.get(2).map_or(".", |f| f.text.as_str());
        matches!(rest.as_deref(), Some([_, file]) if file == "search.mjs")
            // Another folder has the results of other sessions.
            && at(if folder.is_empty() { "." } else { folder }).is_some_and(|f| self.mine(&f))
    }

    /// The commands of `git` that only show, in a repository that names no program to run.
    pub fn git(&self, args: &[Arg]) -> bool {
        let mut folder = self.here.clone();
        let mut rest = args;
        loop {
            match rest {
                [c, to, more @ ..] if c.text == "-C" => {
                    if to.glob || !self.sees(to, Look::Names) {
                        return false;
                    }
                    folder = folder.join(self.native(&to.text));
                    rest = more;
                }
                [flag, more @ ..] if flag.text == "--no-pager" => rest = more,
                _ => break,
            }
        }
        let Some((command, args)) = rest.split_first() else {
            return false;
        };
        let texts: Vec<&str> = args.iter().map(|a| a.text.as_str()).collect();
        let shows = match command.text.as_str() {
            "status" | "log" | "diff" | "show" | "ls-files" | "ls-tree" | "rev-parse"
            | "rev-list" | "merge-base" | "blame" | "describe" | "shortlog" => true,
            "branch" => (texts.iter())
                .all(|t| matches!(*t, "-a" | "-r" | "-v" | "-vv" | "--list" | "--show-current")),
            "remote" => matches!(texts.as_slice(), [] | ["-v"]),
            "worktree" | "stash" => matches!(texts.as_slice(), ["list"]),
            _ => false,
        };
        let here = Shell {
            here: folder,
            ..self.clone()
        };
        shows
            && here.plain_repository()
            && args.iter().all(|a| {
                let text = a.text.as_str();
                if text.starts_with('-') {
                    let (name, value) = text.split_once('=').unwrap_or((text, ""));
                    // They write a file, run a program or read a file of any folder.
                    return !a.glob
                        && !text.starts_with("-O")
                        && !closed_name(value)
                        && !(text.starts_with("-S") && command.text == "blame")
                        && !(text.starts_with("-X") && command.text == "ls-files")
                        && ![
                            "--output",
                            "--ext-diff",
                            "--textconv",
                            "--no-index",
                            "--contents",
                            "--ignore-revs-file",
                            "--exclude-from",
                            "--exclude-per-directory",
                            "--pathspec-from-file",
                        ]
                        .iter()
                        // Git takes the start of a long option for the whole.
                        .any(|o| name.len() > 3 && o.starts_with(name));
                }
                // `HEAD:src/a.rs`.
                let path = match text.split_once(':') {
                    Some((commit, path)) if commit.len() > 1 => path,
                    _ => text,
                };
                let path = Arg {
                    text: path.to_owned(),
                    glob: a.glob,
                };
                // Git fills in a wildcard itself.
                let named =
                    !wild(&path.text) || !hidden_glob(&path.text) && !aims_at_key(&path.text);
                path.text.is_empty() || named && here.sees(&path, Look::Content)
            })
    }

    /// Whether the folder is in a repository whose own settings run no program: one that came
    /// with a download may.
    fn plain_repository(&self) -> bool {
        const RUNS: &[&str] = &[
            "fsmonitor",
            "external",
            "textconv",
            "pager",
            "command",
            "clean",
            "smudge",
            "process",
            "hookspath",
            "program",
            "promisor",
            "partialclone",
            "uploadpack",
        ];
        let mut root = None;
        for folder in self.here.ancestors() {
            // Git also takes a folder that looks like the inside of a repository.
            let has = |name: &str| folder.join(name).exists();
            if has("HEAD") && (has("objects") || has("commondir")) {
                return false;
            }
            if folder.join(".git").exists() {
                root = Some(folder);
                break;
            }
        }
        let Some(root) = root else {
            return false;
        };
        let more = [
            ".git/commondir",
            ".git/hooks/post-index-change",
            ".git/hooks/post-index-change.exe",
            ".gitmodules",
        ];
        let Ok(mut config) = std::fs::read_to_string(root.join(".git/config")) else {
            return false;
        };
        // The settings of one worktree, which git adds to them.
        let own = root.join(".git/config.worktree");
        if own.exists() {
            match std::fs::read_to_string(own) {
                Ok(own) => config = format!("{config}\n{own}"),
                Err(_) => return false,
            }
        }
        !more.iter().any(|m| root.join(m).exists())
            && config.to_lowercase().lines().all(|line| {
                // `[core] fsmonitor = x` is one line too.
                let key = match line.trim_start().strip_prefix('[') {
                    Some(line) => line.split_once(']').map_or("", |(_, key)| key),
                    None => line,
                };
                let key = key.split('=').next().unwrap_or_default();
                !line.contains("[include") && !RUNS.iter().any(|r| key.contains(r))
            })
    }

    /// The folders of `find` stand before its first test.
    fn finds(&self, args: &[Arg]) -> bool {
        let first = (args.iter())
            .take_while(|a| matches!(a.text.as_str(), "-L" | "-H" | "-P"))
            .count();
        let folders = (args[first..].iter())
            .take_while(|a| !a.text.starts_with(['-', '(', '!']))
            .count();
        let (folders, tests) = args[first..].split_at(folders);
        folders.iter().all(|a| self.sees(a, Look::Names))
            // A wildcard among the tests may be filled in by a name such as `-delete`.
            && !tests.iter().any(|a| {
                a.glob
                    || ACTING.contains(&a.text.as_str())
                    || ["-files0", "-O", "-D"].iter().any(|o| a.text.starts_with(o))
            })
    }

    /// `grep` and `rg`: each word is an option, the value of one, the pattern or a place that
    /// is searched. An option that is not known asks.
    pub fn searches(&self, rg: bool, args: &[Arg]) -> bool {
        let (valued, flags) = match rg {
            true => ("ABCegjmMrtTE", "abciIlLnNopPqsSuUvwxFH0."),
            false => ("ABCemdD", "EFGPiywxvcnHhoqsLlrRaITUbzZ0123456789"),
        };
        let (mut deep, mut given, mut options) = (rg, false, true);
        let mut words = Vec::new();
        let mut rest = args.iter();
        while let Some(a) = rest.next() {
            let text = a.text.as_str();
            if !options || !text.starts_with('-') || text == "-" {
                words.push(a);
                continue;
            }
            if text == "--" {
                options = false;
                continue;
            }
            let mut value_follows = false;
            if text.starts_with("--") {
                let (name, value) = match text.split_once('=') {
                    Some((name, value)) => (name, Some(value)),
                    None => (text, None),
                };
                match name {
                    "--recursive" | "--dereference-recursive" if value.is_none() => deep = true,
                    // It takes no pattern.
                    "--files" if rg && value.is_none() => given = true,
                    "--regexp" => {
                        given = true;
                        value_follows = value.is_none();
                    }
                    // `--color` alone takes no value.
                    "--color" | "--colour" if !rg => {}
                    _ if value.is_none() && SEARCH_FLAGS.contains(&name) => {}
                    _ if SEARCH_VALUES.contains(&name) => value_follows = value.is_none(),
                    _ => return false,
                }
                // `--include=*.rs` may only stand for words that start the same.
                if a.glob && !name.starts_with("--include") && !name.starts_with("--exclude") {
                    return false;
                }
            } else {
                if a.glob {
                    return false;
                }
                for (i, letter) in text.char_indices().skip(1) {
                    if valued.contains(letter) {
                        given |= letter == 'e';
                        deep |= matches!(letter, 'd' | 'D');
                        value_follows = i + letter.len_utf8() == text.len();
                        break;
                    }
                    if !flags.contains(letter) {
                        return false;
                    }
                    deep |= !rg && matches!(letter, 'r' | 'R');
                }
            }
            if value_follows && rest.next().is_none_or(|v| v.glob) {
                return false;
            }
        }
        // The shell fills in a pattern with a wildcard too: then it is files. When just one fits,
        // it is the pattern, and the search goes through the folder the shell stands in.
        if deep && !given && words.first().is_some_and(|w| w.glob) {
            return false;
        }
        let skip = usize::from(!given && words.first().is_some_and(|w| !w.glob));
        let places = words.get(skip..).unwrap_or_default();
        let look = if deep { Look::Deep } else { Look::Content };
        places.iter().all(|a| self.sees(a, look))
            // With no place named, `-r` goes through the folder the shell stands in.
            && (!deep || !places.is_empty() || self.sees(&Arg::plain(".".into()), look))
    }

    fn native(&self, word: &str) -> String {
        let drive = word.len() == 2 && word.starts_with('/');
        native(
            &if drive {
                format!("{word}/")
            } else {
                word.to_owned()
            },
            self.bash,
        )
    }

    /// Whether the assistant may look at `path` that much.
    pub fn sees(&self, path: &Arg, look: Look) -> bool {
        let text = self.native(&path.text);
        // `env:x`, `a.txt:stream`.
        if text.rfind(':').is_some_and(|at| at != 1) || path.glob && hidden_glob(&text) {
            return false;
        }
        // Git Bash does not go up the way the path is written (`/d/..` is `/`), and Windows
        // drops the dots and spaces at the end of a name.
        if (text.split(['/', '\\'])).any(|p| p != "." && p.ends_with(['.', ' '])) {
            return false;
        }
        let Some(real_path) = real(&text, &self.here) else {
            return false;
        };
        if !self.open(&real_path, look) {
            return false;
        }
        let Some(star) = text.find(['*', '?', '[']).filter(|_| path.glob) else {
            return look != Look::Deep || self.wide(&real_path);
        };
        // What the wildcard may stand for is judged by the folder before it.
        let (folder, names) = match text[..star].rfind(['/', '\\']) {
            Some(slash) => (&text[..=slash], &text[slash + 1..]),
            None => (".", text.as_str()),
        };
        let names = names.trim_end_matches(['/', '\\']);
        let inner = names.contains(['/', '\\']);
        let Some(real_folder) = real(folder, &self.here) else {
            return false;
        };
        if !self.open(&real_folder, look) {
            return false;
        }
        if look == Look::Names && !inner || self.mine(&real_folder) {
            return true;
        }
        let last = names.rsplit(['/', '\\']).next().unwrap_or_default();
        self.wide(&real_folder)
            && match inner {
                _ if look == Look::Names => true,
                // In PowerShell `*` stands for hidden names too.
                true => self.bash && !may_be_key(last),
                false => !holds_key(&self.here.join(folder), last),
            }
    }

    fn open(&self, path: &[String], look: Look) -> bool {
        // A mapped drive or a link may lead to a share.
        let network = path.first().is_some_and(|p| p.eq_ignore_ascii_case("unc"));
        self.mine(path)
            || !network
                && !self.places.shuts(path, CLAUDE_OPEN)
                && (look == Look::Names || !path.last().is_some_and(|name| key_file(name)))
    }

    /// Whether `Glob` lists no closed place: the folder its pattern starts in is judged too.
    fn lists(&self, path: &Value, pattern: &Value) -> bool {
        let pattern = pattern.as_str().unwrap_or_default();
        let fixed = &pattern[..pattern.find(['*', '?', '[', '{']).unwrap_or(pattern.len())];
        let folder = &fixed[..fixed.rfind(['/', '\\']).map_or(0, |slash| slash + 1)];
        let absolute = folder.starts_with(['/', '\\', '~']) || folder.contains(':');
        let from = match path.as_str() {
            Some(path) if !absolute && !path.is_empty() => format!("{path}/{folder}"),
            _ if folder.is_empty() => ".".to_owned(),
            _ => folder.to_owned(),
        };
        let parts: Vec<String> = pattern.split(['/', '\\']).map(str::to_owned).collect();
        !hidden_glob(pattern)
            && !["{.", ",."].iter().any(|hidden| pattern.contains(hidden))
            && !parts.iter().any(|p| p.starts_with('.') && p.contains('{'))
            && !self.places.shuts(&parts, CLAUDE_OPEN)
            && self.sees(&Arg::plain(from), Look::Names)
    }

    /// Whether `path` is a place of keys, or under one.
    pub fn shuts(&self, path: &[String]) -> bool {
        !self.mine(path) && self.places.shuts(path, CLAUDE_OPEN)
    }

    fn mine(&self, path: &[String]) -> bool {
        self.own.iter().any(|d| path.starts_with(d))
    }

    /// Whether going through all of `path` meets no closed place.
    pub fn wide(&self, path: &[String]) -> bool {
        self.mine(path) || !self.places.holds(path)
    }

    fn powershell(&self, command: &str) -> bool {
        let Some(args) = read_only(command, false) else {
            return false;
        };
        let content = (command.to_lowercase())
            .split(|c: char| c.is_whitespace() || matches!(c, ';' | '|' | '&'))
            .any(|w| POWERSHELL_CONTENT.contains(&w));
        let look = if content { Look::Deep } else { Look::Names };
        args.into_iter().all(|text| {
            let glob = wild(&text);
            self.sees(&Arg { text, glob }, look)
        })
    }
}

fn starts_wild(arg: &Arg) -> bool {
    arg.glob && arg.text.starts_with(['*', '?', '['])
}

/// Whether a text names a file or folder of keys, wherever that is.
pub(super) fn closed_name(text: &str) -> bool {
    let names: Vec<String> = (text.split(['/', '\\']))
        .map(|n| n.trim_end_matches(['.', ' ']).to_lowercase())
        .filter(|n| !n.is_empty())
        .collect();
    (names.iter().enumerate()).any(|(i, n)| {
        KEY_FOLDERS.contains(&n.as_str())
            || key_file(n)
            || n == ".claude"
                && (names.get(i + 1)).is_some_and(|m| !CLAUDE_OPEN.contains(&m.as_str()))
    })
}

/// Whether a name with a wildcard is meant for files of keys: `*.env`, `id_*`, `*.pe*`.
pub(super) fn aims_at_key(text: &str) -> bool {
    let name = text.rsplit(['/', '\\']).next().unwrap_or_default();
    let name = name.to_lowercase().replace(['*', '?'], "");
    let starts = |keys: &[&str]| keys.iter().any(|k| k.starts_with(&name));
    wild(text)
        && (key_file(&name)
            || name.len() > 2 && (starts(KEY_STARTS) || starts(KEY_ENDS) || starts(KEY_FILES)))
}

fn key_file(name: &str) -> bool {
    let name = name.to_lowercase();
    KEY_FILES.contains(&name.as_str())
        || name.starts_with(".env.")
        || KEY_ENDS.iter().any(|e| name.ends_with(e))
        || (KEY_STARTS.iter()).any(|k| name.starts_with(k) && !name.ends_with(".pub"))
}

/// What stands before the first wildcard of a name and after the last one, in lower case.
fn around(name: &str) -> (String, String) {
    let signs = ['*', '?', '[', ']'];
    let name = name.to_lowercase();
    match (name.find(signs), name.rfind(signs)) {
        (Some(from), Some(to)) => (name[..from].to_owned(), name[to + 1..].to_owned()),
        _ => (name.clone(), name),
    }
}

/// Whether a name with a wildcard may stand for a file of keys, in folders that are not looked
/// into. Bash leaves out hidden names.
fn may_be_key(name: &str) -> bool {
    if !wild(name) {
        return key_file(name);
    }
    let (start, end) = around(name);
    // `*` and `*_work` may be anything; `*.md` is a page.
    !end.contains('.')
        || start.starts_with('.')
        || (KEY_ENDS.iter()).any(|e| e.ends_with(&end) || end.ends_with(e))
        || (KEY_FILES.iter()).any(|k| k.starts_with(&start) && k.ends_with(&end))
        || !start.is_empty()
            && (KEY_STARTS.iter()).any(|k| k.starts_with(&start) || start.starts_with(k))
}

/// Whether `folder` has a file of keys that `name` may stand for.
fn holds_key(folder: &Path, name: &str) -> bool {
    let (start, end) = around(name);
    let Ok(files) = folder.read_dir() else {
        return true;
    };
    files.flatten().any(|f| {
        let file = f.file_name().to_string_lossy().to_lowercase();
        key_file(&file) && file.starts_with(&start) && file.ends_with(&end)
    })
}
