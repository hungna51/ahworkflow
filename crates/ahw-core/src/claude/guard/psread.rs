//! Whether a PowerShell script surely only reads (G19 item 25): variables, loops, conditions and
//! blocks around commands that are known to read. Anything not known gives `None`, and the call
//! is left to the rules of before.
//!
//! A value that is not known (what a command gives, `$_`) stands as [`ANY`] in a text. The whole
//! script is walked until the values of its variables stay the same; a variable holds every
//! value it is given anywhere, so the order of the statements does not matter.
// shortcut: what a file read before names is trusted to be no place of keys, as is a name put
// together from pieces that hide it; this is a guard against mistakes, not a sandbox.

use std::cell::Cell;
use std::collections::BTreeMap;

use super::climbs;
use super::folders::{hidden_glob, real};
use super::reads::{Arg, Look, Shell, aims_at_key, closed_name, wild};

/// Stands for what is not known in a text.
const ANY: char = '\u{1}';
/// The most values a variable may have, and the most blocks inside each other.
const MOST: usize = 64;
/// The longest text put together, and the most paths looked at.
const LONGEST: usize = 4000;
const MOST_LOOKS: usize = 4000;

/// Commands that name files or folders and show nothing of what stands in them.
const LISTS: &[&str] = &[
    "get-childitem",
    "gci",
    "ls",
    "dir",
    "get-item",
    "gi",
    "test-path",
    "resolve-path",
    "rvpa",
    "get-filehash",
];
/// Commands that show what stands in the files they are given.
const SHOWS: &[&str] = &["get-content", "gc", "cat", "type", "import-csv", "ipcsv"];
const SEARCHES: &[&str] = &["select-string", "sls"];
/// Commands that take no file.
const PLAIN: &[&str] = &[
    "select-object",
    "select",
    "where-object",
    "where",
    "?",
    "sort-object",
    "sort",
    "measure-object",
    "measure",
    "group-object",
    "group",
    "compare-object",
    "format-table",
    "ft",
    "format-list",
    "fl",
    "format-wide",
    "fw",
    "out-string",
    "out-null",
    "out-host",
    "write-output",
    "write-host",
    "echo",
    "write",
    "get-unique",
    "get-date",
    "get-location",
    "pwd",
    "get-command",
    "gcm",
    "get-process",
    "gps",
    "ps",
    "get-psdrive",
    "get-ciminstance",
    "get-service",
    "get-nettcpconnection",
    "get-physicaldisk",
    "get-scheduledtask",
    "get-volume",
    "join-path",
    "split-path",
    "convertfrom-json",
    "convertto-json",
    "convertfrom-csv",
    "convertto-csv",
];
const EACH: &[&str] = &["foreach-object", "foreach", "%"];
const MOVES: &[&str] = &["set-location", "cd", "sl", "chdir"];
/// Parameters whose value is no file.
const NOT_PATHS: &[&str] = &[
    "pattern",
    "encoding",
    "erroraction",
    "ea",
    "first",
    "last",
    "head",
    "totalcount",
    "tail",
    "readcount",
    "depth",
    "context",
    "delimiter",
    "algorithm",
    "attributes",
    "pathtype",
    "header",
    "culture",
];
/// Parameters whose value picks among names.
const PICKS: &[&str] = &["filter", "include", "exclude"];
/// Methods that change nothing but the value they give.
const METHODS: &[&str] = &[
    "trim",
    "trimstart",
    "trimend",
    "split",
    "substring",
    "tostring",
    "tolower",
    "toupper",
    "tolowerinvariant",
    "toupperinvariant",
    "startswith",
    "endswith",
    "contains",
    "containskey",
    "indexof",
    "lastindexof",
    "padleft",
    "padright",
    "equals",
    "compareto",
    "getenumerator",
    "tochararray",
    "adddays",
    "addhours",
    "addminutes",
    "getstring",
];
/// Members that give a text, so that `.Replace(` on them is the one of a text: the one of a file
/// writes over another file.
const TEXTS: &[&str] = &[
    "name",
    "basename",
    "fullname",
    "extension",
    "directoryname",
    "line",
    "path",
    "filename",
];
/// Variables that PowerShell itself sets.
const ITS_OWN: &[&str] = &["_", "home", "pwd", "input", "args", "matches", "this"];
/// The methods of [`METHODS`] that give a text.
const TEXT_METHODS: &[&str] = &[
    "trim",
    "trimstart",
    "trimend",
    "substring",
    "tostring",
    "tolower",
    "toupper",
    "tolowerinvariant",
    "toupperinvariant",
    "padleft",
    "padright",
];
/// Commands that pass on what they are given.
const PASS_ON: &[&str] = &[
    "where-object",
    "where",
    "?",
    "sort-object",
    "sort",
    "get-unique",
    "write-output",
    "write",
    "echo",
    "select-object",
    "select",
];
/// Commands that name whole drives and profiles.
const ROOTS: &[&str] = &["get-psdrive", "get-volume", "get-ciminstance", "split-path"];
/// Switches of a search, behind which its pattern may stand.
const SEARCH_SWITCHES: &[&str] = &[
    "simplematch",
    "casesensitive",
    "quiet",
    "list",
    "allmatches",
    "notmatch",
    "raw",
    "noemphasis",
];
/// Operators whose right side is a pattern and no path.
const PATTERNS: &[&str] = &[
    "match", "notmatch", "cmatch", "imatch", "replace", "creplace", "split",
];
/// What PowerShell shows as drives besides those of files.
const STORES: &[&str] = &[
    "env:",
    "cert:",
    "hkcu:",
    "hklm:",
    "variable:",
    "function:",
    "alias:",
];
/// Members that lead up from a file that was listed.
const LEADS_UP: &[&str] = &[
    "parent",
    "root",
    "directory",
    "directoryname",
    "psparentpath",
    "psdrive",
    "linktarget",
    "resolvedtarget",
];
const TYPES: &[&str] = &[
    "int",
    "int32",
    "int64",
    "long",
    "double",
    "decimal",
    "string",
    "char",
    "bool",
    "array",
    "object[]",
    "string[]",
    "int[]",
    "byte",
    "byte[]",
    "datetime",
    "pscustomobject",
    "ordered",
    "math",
    "regex",
    "io.path",
    "io.file",
    "text.encoding",
    "console",
];
/// Members of types: all of `math`, and those that only work on what they are given.
const STATICS: &[(&str, &str)] = &[
    ("string", "join"),
    ("string", "isnullorempty"),
    ("string", "isnullorwhitespace"),
    ("string", "empty"),
    ("regex", "match"),
    ("regex", "matches"),
    ("regex", "ismatch"),
    ("regex", "replace"),
    ("regex", "split"),
    ("regex", "escape"),
    ("datetime", "now"),
    ("datetime", "today"),
    ("datetime", "parse"),
    ("io.path", "getfilename"),
    ("io.path", "getfilenamewithoutextension"),
    ("io.path", "getextension"),
    ("text.encoding", "utf8"),
    ("text.encoding", "unicode"),
    ("text.encoding", "ascii"),
    ("text.encoding", "default"),
    ("text.encoding", "getencoding"),
    ("console", "outputencoding"),
];
/// Members of `[IO.File]` that read the file they are given.
const FILE_READS: &[&str] = &["readalltext", "readalllines", "readallbytes", "exists"];
const PLACES: &[&str] = &[
    "userprofile",
    "home",
    "localappdata",
    "appdata",
    "temp",
    "tmp",
    "onedrive",
    "onedrivecommercial",
    "programfiles",
    "computername",
    "username",
];

type Values = Vec<String>;

fn unknown() -> Values {
    vec![ANY.to_string()]
}

pub(super) fn only(command: &str, shell: &Shell) -> bool {
    // PowerShell takes curly quotes as quotes and long dashes as dashes.
    let odd = |c: char| {
        matches!(c, '\u{2013}'..='\u{2015}' | '\u{2018}'..='\u{201f}' | '\u{85}' | '\u{a0}')
            || c.is_control() && !matches!(c, '\n' | '\t')
    };
    let text = command.replace("\r\n", "\n");
    if text.contains(odd) {
        return false;
    }
    let text: Vec<char> = text.chars().collect();
    let (mut vars, mut loose, mut settled) = (BTreeMap::new(), false, false);
    let mut left = MOST_LOOKS;
    for _ in 0..16 {
        let mut script = Script {
            text: &text,
            at: 0,
            shell: shell.clone(),
            vars: &vars,
            given: BTreeMap::new(),
            settled,
            loose,
            now_loose: false,
            leads_up: false,
            chained: false,
            last: String::new(),
            pattern: false,
            table: false,
            replaces: false,
            depth: 0,
            nest: 0,
            left: Cell::new(left),
        };
        if script.block(None).is_none() || script.table && script.replaces {
            return false;
        }
        left = script.left.get();
        let (given, now_loose, leads_up) = (script.given, script.now_loose, script.leads_up);
        if given == vars && now_loose == loose {
            if settled {
                return !(loose && leads_up);
            }
            settled = true;
        }
        (vars, loose) = (given, now_loose);
    }
    false
}

struct Script<'a> {
    text: &'a [char],
    at: usize,
    shell: Shell,
    /// The variables as the walk before left them.
    vars: &'a BTreeMap<String, Values>,
    given: BTreeMap<String, Values>,
    /// Until then a variable that is given nothing has no value, as one given its value only
    /// further on; from then on it may be anything.
    settled: bool,
    /// Whether some command shows files that no word of the script names: then every folder the
    /// script lists may be the one they stand in.
    loose: bool,
    now_loose: bool,
    leads_up: bool,
    /// Whether the command runs only when the one before it did, or did not.
    chained: bool,
    /// The variable read last.
    last: String,
    /// Whether the text being read is a pattern, which only looks like a path.
    pattern: bool,
    /// Whether the script makes a table or column, whose `Path` may be a file, and whether it
    /// calls `.Replace(` on a member that is a text elsewhere.
    table: bool,
    replaces: bool,
    depth: usize,
    /// Statements inside each other, `$a = $b = …` too.
    nest: usize,
    left: Cell<usize>,
}

/// What a part of an expression ended in.
#[derive(Clone, Copy, PartialEq)]
enum End {
    Text,
    Variable,
    Index,
    Other,
}

impl Script<'_> {
    fn peek(&self) -> Option<char> {
        self.text.get(self.at).copied()
    }

    fn after(&self, by: usize) -> Option<char> {
        self.text.get(self.at + by).copied()
    }

    fn eat(&mut self, what: &str) -> bool {
        let len = what.chars().count();
        let same = what
            .chars()
            .enumerate()
            .all(|(i, c)| self.after(i).is_some_and(|d| d.eq_ignore_ascii_case(&c)));
        self.at += if same { len } else { 0 };
        same
    }

    /// Goes over blanks, and over lines too when `lines`.
    fn blanks(&mut self, lines: bool) {
        while let Some(c) = self.peek() {
            match c {
                ' ' | '\t' => self.at += 1,
                '\n' if lines => self.at += 1,
                '`' if self.after(1) == Some('\n') => self.at += 2,
                _ => break,
            }
        }
    }

    fn word(&mut self) -> String {
        let from = self.at;
        while self
            .peek()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            self.at += 1;
        }
        self.text[from..self.at].iter().collect()
    }

    /// The statements up to `end`, and the value of the one when there is just one.
    fn block(&mut self, end: Option<char>) -> Option<Values> {
        self.depth += 1;
        (self.depth < MOST).then_some(())?;
        let (mut value, mut count) = (unknown(), 0);
        loop {
            self.blanks(true);
            match self.peek() {
                None => {
                    end.is_none().then_some(())?;
                    break;
                }
                Some(c) if Some(c) == end => {
                    self.at += 1;
                    break;
                }
                Some(';') => self.at += 1,
                Some('#') => {
                    while self.peek().is_some_and(|c| c != '\n') {
                        self.at += 1;
                    }
                }
                Some(_) => {
                    value = self.statement()?;
                    count += 1;
                }
            }
        }
        self.depth -= 1;
        Some(if count == 1 { value } else { unknown() })
    }

    fn braces(&mut self) -> Option<()> {
        self.blanks(true);
        self.eat("{").then_some(())?;
        self.block(Some('}')).map(|_| ())
    }

    fn statement(&mut self) -> Option<Values> {
        self.nest += 1;
        (self.nest < MOST).then_some(())?;
        let value = self.one_statement();
        self.nest -= 1;
        value
    }

    fn one_statement(&mut self) -> Option<Values> {
        let from = self.at;
        let keyword = self.word().to_lowercase();
        let alone = (self.peek()).is_none_or(|c| c.is_whitespace() || matches!(c, '(' | '{' | ';'));
        match keyword.as_str() {
            "if" | "elseif" | "while" if alone => {
                self.blanks(true);
                self.eat("(").then_some(())?;
                self.block(Some(')'))?;
                self.braces()?;
            }
            "else" | "try" | "finally" | "catch" if alone => self.braces()?,
            // `foreach` is a command only behind `|`.
            "foreach" if alone => {
                self.blanks(true);
                self.eat("(").then_some(())?;
                self.blanks(true);
                self.eat("$").then_some(())?;
                let name = self.name()?;
                self.blanks(true);
                self.eat("in").then_some(())?;
                self.peek()
                    .is_some_and(|c| !c.is_ascii_alphanumeric())
                    .then_some(())?;
                let values = self.block(Some(')'))?;
                self.gives(&name, values)?;
                self.braces()?;
            }
            "for" if alone => {
                self.blanks(true);
                self.eat("(").then_some(())?;
                self.block(Some(')'))?;
                self.braces()?;
            }
            "return" | "exit" | "break" | "continue" if alone => {
                self.blanks(false);
                if !self.ends() {
                    return self.pipeline();
                }
            }
            _ => {
                self.at = from;
                return self.assigned().or_else(|| {
                    self.at = from;
                    self.pipeline()
                });
            }
        }
        Some(unknown())
    }

    /// `$x = …`. `None` when the statement is no such one, or its value is not sure to be read.
    fn assigned(&mut self) -> Option<Values> {
        if self.eat("[Console]::OutputEncoding") {
            self.blanks(false);
            self.eat("=").then_some(())?;
            self.blanks(true);
            return self.pipeline();
        }
        self.eat("$").then_some(())?;
        let name = self.name()?;
        self.blanks(false);
        let adds = self.eat("+=") || self.eat("-=");
        if !adds {
            self.eat("=").then_some(())?;
        }
        self.blanks(true);
        let value = self.statement()?;
        // Behind what the variable holds it would lead out of it.
        (!adds || !value.iter().any(|v| climbs(v))).then_some(())?;
        self.gives(&name, if adds { unknown() } else { value })?;
        // As `($x = 'a')` its value goes on.
        Some(unknown())
    }

    /// The name of a variable the script may set.
    fn name(&mut self) -> Option<String> {
        let name = self.word().to_lowercase();
        // Those of PowerShell change what a command does.
        let taken = name.starts_with("ps") || ITS_OWN.contains(&name.as_str());
        (!name.is_empty() && !taken && self.named()).then_some(name)
    }

    /// Whether the name of a variable is read to its end: PowerShell takes any letter.
    fn named(&self) -> bool {
        self.peek().is_none_or(|c| c != ':' && !c.is_alphanumeric())
    }

    fn gives(&mut self, name: &str, values: Values) -> Option<()> {
        let all = self.given.entry(name.to_owned()).or_default();
        for value in values {
            if !all.contains(&value) {
                all.push(value);
            }
        }
        (all.len() <= MOST).then_some(())
    }

    /// Whether a statement ends here.
    fn ends(&self) -> bool {
        matches!(self.peek(), None | Some('\n' | ';' | ')' | '}' | ']' | '#'))
    }

    fn pipeline(&mut self) -> Option<Values> {
        self.chained = false;
        let mut value = self.element(None)?;
        loop {
            self.blanks(false);
            self.redirections()?;
            if self.ends() {
                break;
            }
            let piped = if self.eat("||") || self.eat("&&") {
                self.chained = true;
                None
            } else {
                self.eat("|").then_some(())?;
                Some(value)
            };
            self.blanks(true);
            value = self.element(piped)?;
        }
        Some(value)
    }

    /// Only to nowhere, or one stream into the other.
    fn redirections(&mut self) -> Option<()> {
        loop {
            self.blanks(false);
            let from = self.at;
            if matches!(self.peek(), Some('*' | '1'..='6')) && self.after(1) == Some('>') {
                self.at += 1;
            }
            if !self.eat(">") {
                self.at = from;
                return Some(());
            }
            if self.eat("&1") {
                continue;
            }
            self.eat(">");
            self.blanks(false);
            self.eat("$null").then_some(())?;
            // `$nullx` is another variable.
            (self.ends() || matches!(self.peek(), Some(' ' | '\t' | '|'))).then_some(())?;
        }
    }

    /// `piped`: what the command before it gives it.
    fn element(&mut self, piped: Option<Values>) -> Option<Values> {
        let c = self.peek()?;
        if c.is_ascii_alphabetic() || matches!(c, '%' | '?') {
            return self.command(piped);
        }
        self.expression()
    }

    fn command(&mut self, piped: Option<Values>) -> Option<Values> {
        let mut name = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '%' | '?' | '.' | '_') {
                name.push(c.to_ascii_lowercase());
                self.at += 1;
            } else {
                break;
            }
        }
        (self.peek())
            .is_none_or(|c| {
                c.is_whitespace()
                    || matches!(c, '|' | ';' | ')' | '}')
                    || c == '{' && piped.is_some()
            })
            .then_some(())?;
        let name = match name.as_str() {
            "git.exe" => "git",
            "node.exe" => "node",
            name => name,
        };
        if matches!(name, "git" | "node" | "rg") {
            return self.program(name);
        }
        if EACH.contains(&name) {
            return self.each();
        }
        let lists = LISTS.contains(&name);
        let shows = SHOWS.contains(&name);
        let searches = SEARCHES.contains(&name);
        let moves = MOVES.contains(&name);
        (lists || shows || searches || moves || PLAIN.contains(&name)).then_some(())?;

        // The words of the command: those of a parameter with its name.
        let mut args: Vec<(Option<String>, Values)> = Vec::new();
        let mut parameter: Option<String> = None;
        let mut more = false;
        loop {
            self.blanks(false);
            self.redirections()?;
            if self.ends() || self.peek() == Some('|') || self.peek() == Some('&') {
                break;
            }
            if self.eat(",") {
                more = true;
                self.blanks(true);
                continue;
            }
            if self.peek() == Some('-') && self.after(1).is_some_and(|c| c.is_ascii_alphabetic()) {
                self.at += 1;
                let name = self.word().to_lowercase();
                (self.peek())
                    .is_none_or(|c| c.is_whitespace() || matches!(c, '|' | ';' | ')' | '}'))
                    .then_some(())?;
                // It puts what the command gives in a variable.
                (!name.starts_with("out") && !name.starts_with("pipelinev")).then_some(())?;
                parameter = Some(name);
                more = false;
                continue;
            }
            let value = if self.eat("{") {
                self.block(Some('}'))?;
                unknown()
            } else {
                // Judged as a path below, should it be one after all.
                self.pattern = match &parameter {
                    Some(p) if p == "exclude" => true,
                    Some(p) => {
                        searches && (p.starts_with("patt") || SEARCH_SWITCHES.contains(&p.as_str()))
                    }
                    None => searches && args.iter().all(|(p, _)| p.is_some()),
                };
                let value = self.argument();
                self.pattern = false;
                value?
            };
            match args.last_mut() {
                Some((_, values)) if more => values.extend(value),
                _ => args.push((parameter.take(), value)),
            }
            more = false;
        }
        if name == "join-path" {
            let mut path = vec![String::new()];
            for (i, (_, values)) in args.iter().enumerate() {
                if i > 0 {
                    path.iter_mut().for_each(|p| p.push('\\'));
                }
                path = joined(&path, values)?;
            }
            self.known(&path)?;
            return Some(path);
        }
        if PLAIN.contains(&name) {
            let mut words = args.iter().flat_map(|(_, values)| values);
            self.leads_up |= ROOTS.contains(&name)
                || words.any(|w| LEADS_UP.contains(&w.to_lowercase().as_str()));
            let whole = !args
                .iter()
                .any(|(p, _)| p.as_ref().is_some_and(|p| p.starts_with("exp")));
            // What goes on may be the names that came in.
            return Some(match piped {
                Some(names) if whole && PASS_ON.contains(&name) => names,
                _ => unknown(),
            });
        }
        let (mut paths, mut named) = (Values::new(), false);
        // The first word of a search is what it looks for.
        let mut pattern = searches
            && !(args.iter()).any(|(p, _)| p.as_ref().is_some_and(|p| p.starts_with("patt")));
        for (parameter, values) in args {
            match parameter.as_deref() {
                Some(p) if NOT_PATHS.contains(&p) => {}
                Some(p) if PICKS.contains(&p) => {
                    values
                        .iter()
                        .all(|v| {
                            !v.contains(ANY)
                                && !hidden_glob(v)
                                && (p == "exclude" || !aims_at_key(v))
                        })
                        .then_some(())?;
                }
                Some(p) if searches && p.starts_with("patt") => {}
                None if pattern => pattern = false,
                Some(p) if pattern && SEARCH_SWITCHES.contains(&p) => pattern = false,
                _ => {
                    named = true;
                    paths.extend(values);
                }
            }
        }
        if moves {
            // Only where it surely runs, and leads to one folder.
            let to = match paths.as_slice() {
                [to] => to,
                [] if named && !self.settled => return Some(unknown()),
                _ => return None,
            };
            (self.depth == 1 && piped.is_none() && !self.chained && !to.contains(ANY) && !wild(to))
                .then_some(())?;
            self.shell.moves(&[Arg::plain(to.clone())])?;
            return Some(unknown());
        }
        let content = shows || searches;
        if !named {
            paths = piped.unwrap_or_else(|| vec![".".to_owned()]);
        }
        for path in &paths {
            self.look(path, content)?;
        }
        // `(Get-Item x).Target`.
        Some(if matches!(name, "get-item" | "gi" | "resolve-path") {
            paths
        } else {
            unknown()
        })
    }

    /// `ForEach-Object { … }`, or with the member it takes of each.
    fn each(&mut self) -> Option<Values> {
        self.blanks(false);
        if self
            .peek()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '-')
        {
            for block in ["-Process", "-Begin", "-MemberName", "-ExpandProperty"] {
                if self.eat(block) {
                    self.blanks(false);
                    break;
                }
            }
        }
        if self.peek() != Some('{') {
            let member = self.word().to_lowercase();
            // Any other may be a method, which would run.
            (TEXTS.contains(&member.as_str()) || member == "length").then_some(())?;
            self.leads_up |= LEADS_UP.contains(&member.as_str());
            return Some(unknown());
        }
        loop {
            self.blanks(false);
            for block in ["-Process", "-Begin", "-End"] {
                if self.eat(block) {
                    self.blanks(false);
                    break;
                }
            }
            if !self.eat("{") {
                return Some(unknown());
            }
            self.block(Some('}'))?;
        }
    }

    /// `git`, `node` and `rg`, whose words are given to them as they are.
    fn program(&mut self, name: &str) -> Option<Values> {
        let mut args = Vec::new();
        loop {
            self.blanks(false);
            self.redirections()?;
            if self.ends() || matches!(self.peek(), Some('|' | '&')) {
                break;
            }
            let values = self.argument()?;
            let one = match values.as_slice() {
                [one] => one,
                [] if !self.settled => continue,
                _ => return None,
            };
            (!one.contains(ANY)).then_some(())?;
            args.push(Arg::plain(one.clone()));
        }
        let reads = match name {
            _ if !self.settled => true,
            "git" => self.shell.git(&args),
            "rg" => self.shell.searches(true, &args),
            _ => self.shell.index_search(&args),
        };
        reads.then(unknown)
    }

    /// One word of a command.
    fn argument(&mut self) -> Option<Values> {
        let from = self.at;
        let boundary = |c: Option<char>| {
            c.is_none_or(|c| {
                c.is_whitespace() || matches!(c, '|' | ';' | ')' | '}' | ',' | '&' | '>' | '<')
            })
        };
        let c = self.peek()?;
        if matches!(c, '"' | '\'' | '(' | '@') {
            let (value, _) = self.primary()?;
            boundary(self.peek()).then_some(())?;
            return Some(value);
        }
        let mut word = vec![String::new()];
        while !boundary(self.peek()) {
            match self.peek()? {
                '$' => {
                    let (value, _) = self.primary()?;
                    word = joined(&word, &value)?;
                }
                // `--format='%h,%s'`.
                '"' | '\'' if word[0].starts_with("--") => {
                    let (value, _) = self.primary()?;
                    word = joined(&word, &value)?;
                }
                '"' | '\'' | '(' | '{' | '@' | '`' | '#' => return None,
                c => {
                    word.iter_mut().for_each(|w| w.push(c));
                    self.at += 1;
                }
            }
        }
        // `,`, `<` or an odd blank that no command takes here.
        (self.at > from).then_some(())?;
        for w in &mut word {
            if *w == "~" || w.starts_with("~/") || w.starts_with(r"~\") {
                w.replace_range(..1, &self.shell.home()?);
            }
        }
        self.known(&word)?;
        Some(word)
    }

    fn expression(&mut self) -> Option<Values> {
        let mut value: Option<Values> = None;
        let mut before = None;
        // Once two values made another, what stands behind a comma may belong to it.
        let mut made = false;
        let outer = std::mem::replace(&mut self.pattern, false);
        loop {
            // What stands before a value: `-not`, `!`, `-`, `,`.
            loop {
                self.blanks(value.is_some() || made);
                (!self.eat("++") && !self.eat("--")).then_some(())?;
                if self.eat("-not") || self.eat("-join") || self.eat("-split") {
                } else if matches!(self.peek(), Some('!' | '-' | '+' | ',')) {
                    self.at += 1;
                } else {
                    break;
                }
                made = true;
            }
            let (next, end) = self.primary()?;
            self.known(&next)?;
            value = Some(match (value, before) {
                _ if made => unknown(),
                (None, _) => next,
                (Some(mut all), Some(',')) => {
                    all.extend(next);
                    all
                }
                (Some(all), Some('+')) => {
                    let all = joined(&all, &next)?;
                    self.known(&all)?;
                    all
                }
                _ => unknown(),
            });
            self.blanks(false);
            let c = self.peek();
            if self.ends() || matches!(c, Some('|' | '&')) {
                break;
            }
            // `$h['a'] = 1` changes a table of the script; `$file.Attributes = …` a file.
            if c == Some('=') && end == End::Index {
                self.at += 1;
                self.blanks(true);
                self.statement()?;
                break;
            }
            let list = before == Some(',');
            before = None;
            self.pattern &= c == Some(',');
            if self.eat("..") {
                made = true;
            } else if matches!(c, Some('+' | '-' | '*' | '/' | '%'))
                && self.after(1).is_none_or(|d| !d.is_ascii_alphabetic())
            {
                // `+=`, `++` and `1>`.
                if self.eat("++") || self.eat("--") {
                    (end == End::Variable).then_some(())?;
                    let name = std::mem::take(&mut self.last);
                    self.gives(&name, unknown())?;
                    break;
                }
                self.at += 1;
                (self.peek() != Some('=')).then_some(())?;
                // `'a','b' + 'c'` joins lists.
                before = c.filter(|c| *c == '+' && !list);
                made |= before.is_none();
            } else if self.eat(",") {
                before = Some(',');
            } else if self.eat("-") {
                let operator = self.word().to_lowercase();
                (!operator.is_empty()).then_some(())?;
                self.pattern = PATTERNS.contains(&operator.as_str());
                made = true;
            } else {
                let from = self.at;
                self.redirections()?;
                (self.at > from).then_some(())?;
                break;
            }
            self.blanks(true);
        }
        self.pattern = outer;
        value
    }

    /// One value with its members.
    fn primary(&mut self) -> Option<(Values, End)> {
        self.depth += 1;
        (self.depth < MOST).then_some(())?;
        let c = self.peek()?;
        let (mut value, mut end) = match c {
            '"' => (self.quoted()?, End::Text),
            '\'' => {
                self.at += 1;
                let mut text = String::new();
                loop {
                    let c = self.peek()?;
                    self.at += 1;
                    if c == '\'' && !self.eat("'") {
                        break;
                    }
                    text.push(c);
                }
                let value = vec![text];
                self.known(&value)?;
                (value, End::Text)
            }
            '$' => (self.variable()?, End::Variable),
            '(' => {
                self.at += 1;
                (self.block(Some(')'))?, End::Other)
            }
            '@' => {
                self.at += 1;
                if self.eat("(") {
                    (self.block(Some(')'))?, End::Other)
                } else {
                    self.eat("{").then_some(())?;
                    self.table()?;
                    (unknown(), End::Other)
                }
            }
            '{' => {
                self.at += 1;
                self.block(Some('}'))?;
                (unknown(), End::Other)
            }
            '[' => {
                return self
                    .of_type()
                    .map(|v| (v, End::Other))
                    .inspect(|_| self.depth -= 1);
            }
            '0'..='9' => {
                let mut number = String::new();
                while let Some(c) = self.peek() {
                    let part = c.is_ascii_alphanumeric()
                        || c == '.' && self.after(1).is_some_and(|d| d.is_ascii_digit());
                    if !part {
                        break;
                    }
                    number.push(c);
                    self.at += 1;
                }
                (vec![number], End::Other)
            }
            _ => return None,
        };
        // Whether it ends in a member that a table may have under the same name.
        let mut named = false;
        loop {
            if self.peek() == Some('[') {
                self.at += 1;
                self.block(Some(']'))?;
                (value, end) = (unknown(), End::Index);
            } else if self.peek() == Some('.')
                && self.after(1).is_some_and(|c| c.is_ascii_alphabetic())
            {
                self.at += 1;
                let member = self.word().to_lowercase();
                if self.eat("(") {
                    let text = end == End::Text;
                    (METHODS.contains(&member.as_str()) || member == "replace" && text)
                        .then_some(())?;
                    self.replaces |= member == "replace" && named;
                    self.given_to(true)?;
                    end = if member == "replace" || TEXT_METHODS.contains(&member.as_str()) {
                        End::Text
                    } else {
                        End::Other
                    };
                    named = false;
                    value = unknown();
                } else {
                    named = true;
                    self.leads_up |= LEADS_UP.contains(&member.as_str());
                    value = match member.as_str() {
                        "target" => self.targets(&value),
                        _ => unknown(),
                    };
                    end = if TEXTS.contains(&member.as_str()) {
                        End::Text
                    } else {
                        End::Other
                    };
                }
            } else {
                // `::` runs a member of the type a value holds, `.$x` one that is not known.
                let runs = self.peek() == Some(':') && self.after(1) == Some(':')
                    || self.peek() == Some('.')
                        && matches!(self.after(1), Some('$' | '"' | '\'' | '('));
                (!runs).then_some(())?;
                break;
            }
        }
        self.depth -= 1;
        Some((value, end))
    }

    /// Where the links lead that `values` name.
    fn targets(&self, values: &[String]) -> Values {
        let real = |v: &String| {
            let v = (!v.contains(ANY)).then_some(v)?;
            Some(real(v, &self.shell.here)?.join("/"))
        };
        values
            .iter()
            .map(real)
            .collect::<Option<_>>()
            .unwrap_or_else(unknown)
    }

    /// The values between the parentheses of a method.
    /// They are texts and patterns, but for the members that read a file.
    fn given_to(&mut self, texts: bool) -> Option<Values> {
        let mut all = Values::new();
        loop {
            self.blanks(true);
            if self.eat(")") {
                return Some(all);
            }
            // A sign alone, as in `.Split('\\')`, or a pattern is no path.
            if texts && matches!(self.peek(), Some('"' | '\'')) {
                self.pattern = true;
                let alone = self.primary();
                self.pattern = false;
                alone?;
                self.blanks(true);
                (self.eat(",") || self.peek() == Some(')')).then_some(())?;
                continue;
            }
            all.extend(self.expression()?);
            self.blanks(true);
        }
    }

    /// `[int]$x`, `[Math]::Min(1, 2)`; the place is at `[`.
    fn of_type(&mut self) -> Option<Values> {
        self.at += 1;
        let mut name = String::new();
        while let Some(c) = self.peek().filter(|c| *c != ']' || name.ends_with('[')) {
            (c.is_ascii_alphanumeric() || matches!(c, '.' | '[' | ']')).then_some(())?;
            name.push(c.to_ascii_lowercase());
            self.at += 1;
        }
        self.at += 1;
        let name = name.strip_prefix("system.").unwrap_or(&name);
        TYPES.contains(&name).then_some(())?;
        if !self.eat("::") {
            // As in `-is [int]`, no value may follow.
            if self.ends() || self.peek().is_some_and(char::is_whitespace) {
                return Some(unknown());
            }
            return self.primary().map(|_| unknown());
        }
        let member = self.word().to_lowercase();
        let file = name == "io.file" && FILE_READS.contains(&member.as_str());
        (file || name == "math" || STATICS.contains(&(name, member.as_str()))).then_some(())?;
        if self.eat("(") {
            let values = self.given_to(!file && member != "join")?;
            if file {
                for path in &values {
                    self.look(path, member != "exists")?;
                }
            }
        }
        // `[Text.Encoding]::UTF8.GetString(…)`.
        while self.peek() == Some('.') && self.after(1).is_some_and(|c| c.is_ascii_alphabetic()) {
            self.at += 1;
            let member = self.word().to_lowercase();
            if self.eat("(") {
                METHODS.contains(&member.as_str()).then_some(())?;
                self.given_to(true)?;
            }
        }
        Some(unknown())
    }

    /// `@{ name = value; … }`; the place is behind the brace.
    fn table(&mut self) -> Option<()> {
        self.table = true;
        loop {
            self.blanks(true);
            if self.eat("}") {
                return Some(());
            }
            if self.eat(";") {
                continue;
            }
            if matches!(self.peek(), Some('"' | '\'')) {
                self.primary()?;
            } else {
                (!self.word().is_empty()).then_some(())?;
            }
            self.blanks(false);
            self.eat("=").then_some(())?;
            self.blanks(true);
            self.statement()?;
        }
    }

    /// A text in double quotes, with its variables.
    fn quoted(&mut self) -> Option<Values> {
        self.at += 1;
        let mut text = vec![String::new()];
        loop {
            let c = self.peek()?;
            let put = match c {
                '"' if self.after(1) == Some('"') => {
                    self.at += 2;
                    '"'
                }
                '"' => {
                    self.at += 1;
                    break;
                }
                '`' => {
                    let escaped = self.after(1)?;
                    self.at += 2;
                    match escaped {
                        'n' | 'r' => '\n',
                        't' => '\t',
                        // `u{41}` and the like write a sign that is not seen here.
                        c if c.is_ascii_alphanumeric() => return None,
                        c => c,
                    }
                }
                '$' if self
                    .after(1)
                    .is_some_and(|d| d.is_ascii_alphanumeric() || matches!(d, '_' | '{' | '(')) =>
                {
                    let value = self.variable()?;
                    text = joined(&text, &value)?;
                    continue;
                }
                c => {
                    self.at += 1;
                    c
                }
            };
            text.iter_mut().for_each(|t| t.push(put));
        }
        self.known(&text)?;
        Some(text)
    }

    /// `$x`, `${x}`, `$env:X`, `$( … )`; the place is at `$`.
    fn variable(&mut self) -> Option<Values> {
        self.at += 1;
        if self.eat("(") {
            return self.block(Some(')'));
        }
        if self.eat("?") {
            return Some(unknown());
        }
        let braced = self.eat("{");
        let name = self.word().to_lowercase();
        (!name.is_empty()).then_some(())?;
        let value = if name == "env" && self.eat(":") {
            // The others may hold a key.
            let name = self.word().to_lowercase();
            PLACES.contains(&name.as_str()).then_some(())?;
            vec![std::env::var(&name).ok()?]
        } else {
            // `$PSDefaultParameterValues[…] = …` changes what the next commands do.
            let own =
                !name.starts_with("ps") || matches!(name.as_str(), "psitem" | "psversiontable");
            (own && self.named()).then_some(())?;
            self.last.clone_from(&name);
            match name.as_str() {
                "home" => vec![self.shell.home()?],
                "pwd" => vec![self.shell.here.to_string_lossy().into_owned()],
                _ => match self.vars.get(&name) {
                    Some(values) => values.clone(),
                    None if self.settled => unknown(),
                    None => Values::new(),
                },
            }
        };
        (!braced || self.eat("}")).then_some(())?;
        Some(value)
    }

    /// Whether none of `values` names a place of keys, whatever is done with it.
    fn known(&self, values: &[String]) -> Option<()> {
        values.iter().all(|v| self.harmless(v)).then_some(())
    }

    fn harmless(&self, text: &str) -> bool {
        let Some(left) = self.left.get().checked_sub(1) else {
            return false;
        };
        self.left.set(left);
        let low = text.to_lowercase();
        if closed_name(text) || STORES.iter().any(|s| low.starts_with(s)) {
            return false;
        }
        if self.pattern || text.chars().all(|c| matches!(c, '/' | '\\')) {
            return true;
        }
        if shared(text) || wild(text) && aims_at_key(text) {
            return false;
        }
        // What is known of it; the rest is judged where a command takes it.
        let text = match text.find(ANY) {
            Some(_) if self.loose && climbs(text) => return false,
            // The folder of the profile that the sign-ins of programs stand in.
            Some(first)
                if low[low.find(ANY).unwrap_or(first)..]
                    .split(['/', '\\'])
                    .any(|p| p == "appdata") =>
            {
                return false;
            }
            Some(first) => match text[..first].rfind(['/', '\\']) {
                Some(slash) => &text[..=slash],
                None => return true,
            },
            None => text,
        };
        let home = text == "~" || text.starts_with("~/") || text.starts_with(r"~\");
        let path = if home {
            format!("{}{}", self.shell.home().unwrap_or_default(), &text[1..])
        } else if text.starts_with(['/', '\\']) {
            // From the root of the drive the shell stands in.
            let here = self.shell.here.to_string_lossy();
            let drive = here.find(':').map_or("", |at| &here[..=at]);
            format!("{drive}{text}")
        } else {
            text.to_owned()
        };
        // In a loose script it may be a folder whose files are shown.
        real(&path, &self.shell.here).map_or(!self.loose, |p| {
            !self.shell.shuts(&p) && (!self.loose || self.shell.wide(&p))
        })
    }

    /// Whether a command may look at `path`: at names, or at what stands in it.
    fn look(&mut self, path: &str, content: bool) -> Option<()> {
        let deep = content || self.loose;
        let look = if deep { Look::Deep } else { Look::Names };
        self.known(&[path.to_owned()])?;
        let Some(first) = path.find(ANY) else {
            let arg = Arg {
                text: path.to_owned(),
                glob: wild(path),
            };
            return self.shell.sees(&arg, look).then_some(());
        };
        // `Env:` and `C:` with what is not known behind them.
        let store = path[..first].rfind(':');
        store
            .is_none_or(|at| at == 1 && path[2..].starts_with(['/', '\\']))
            .then_some(())?;
        // Nothing may climb, and no hidden name may be put together.
        let hidden = (path.split(['/', '\\'])).any(|p| p.starts_with('.') && p.contains(ANY));
        (!climbs(path) && !hidden && !hidden_glob(path)).then_some(())?;
        if first == 0 {
            // A letter that is not known with `:\` behind it is a whole drive.
            self.leads_up |= path[ANY.len_utf8()..].starts_with(':');
            self.now_loose |= content;
            return Some(());
        }
        let folder = path[..first].rfind(['/', '\\']);
        let folder = folder.map_or(".", |slash| &path[..=slash]);
        (!wild(folder) && self.shell.sees(&Arg::plain(folder.to_owned()), look)).then_some(())
    }
}

/// Each of `a` with each of `b` behind it.
fn joined(a: &[String], b: &[String]) -> Option<Values> {
    (a.len() * b.len() <= MOST * 4).then_some(())?;
    let all: Values = (a.iter())
        .flat_map(|a| b.iter().map(move |b| (a, b)))
        .map(|(a, b)| (a.len() + b.len() <= LONGEST).then(|| format!("{a}{b}")))
        .collect::<Option<_>>()?;
    Some(all)
}

/// `\\host\share`: a look at it opens it.
fn shared(text: &str) -> bool {
    let Some(rest) = text.strip_prefix(r"\\").or_else(|| text.strip_prefix("//")) else {
        return false;
    };
    let mut names = rest.split(['/', '\\']);
    let host = names.next().unwrap_or_default();
    let name = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '?' | '$');
    !host.is_empty() && host.chars().all(name) && names.next().is_some_and(|n| !n.is_empty())
}
