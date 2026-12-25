//! G18j 4.4: the skills installed on this machine, read so that a person can see what the AI is told.
//! Nothing here is written, run or sent to the store, and only files inside a skill's folder are read.

use std::fs;
use std::path::Path;

use crate::quy_trinh::plain_name;
use crate::quy_trinh::skill::{ORIGIN, SKILL_FILE, front, installed};

/// Bytes of a file that is still shown.
const MOST: u64 = 2_000_000;
/// How the line starts that an installed copy has and its source does not.
const COPIED: &str = "> Cài tự động từ OHTA_TOOL";
/// The command every skill looks things up in the store with.
const LOOKUP: &str = "tra_kho.py";

/// A skill as its page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SkillInfo {
    pub name: String,
    /// What it does, and when it is used, as its own description says.
    pub about: String,
    pub when: String,
    /// Its `.md` files, `SKILL.md` first, with `/` between folders.
    pub docs: Vec<String>,
    /// Everything else in its folder, and the `.md` files beside `SKILL.md`.
    pub files: Vec<String>,
    /// The other skills its text names.
    pub mentions: Vec<String>,
    /// It is told to look things up in the store.
    pub looks_up: bool,
    /// The same as in OHTA_TOOL; `None` when this machine has no source of it.
    pub same: Option<bool>,
}

impl SkillInfo {
    /// What a person types to call it: the quoted words of its description.
    pub fn calls(&self) -> Vec<&str> {
        self.when.split('"').skip(1).step_by(2).collect()
    }
}

/// The installed skills `wanted` names.
pub fn read_all(skills_dir: &Path, wanted: impl Fn(&str) -> bool) -> Vec<SkillInfo> {
    let names: Vec<String> = (installed(skills_dir).into_iter())
        .filter(|n| wanted(n))
        .collect();
    let texts: Vec<String> = (names.iter())
        .map(|n| read_doc(skills_dir, n, SKILL_FILE).unwrap_or_default())
        .collect();
    // Only a copy says where OHTA_TOOL is, and it says it for all of them.
    let source = (texts.iter())
        .find_map(|t| Some(t.split_once(ORIGIN)?.1.split_once('`')?.0))
        .map(|root| Path::new(root).join(".claude").join("skills"));
    (names.iter().zip(&texts))
        .map(|(name, text)| {
            let folder = skills_dir.join(name);
            let all = files_of(&folder);
            let docs = all.iter().filter(|f| is_doc(f) && *f != SKILL_FILE);
            let said = description(text);
            let at = said.find("Dùng khi").unwrap_or(said.len());
            SkillInfo {
                name: name.clone(),
                about: said[..at].trim().to_owned(),
                when: said[at..].to_owned(),
                docs: (std::iter::once(SKILL_FILE.to_owned()))
                    .chain(docs.cloned())
                    .collect(),
                files: all.iter().filter(|f| *f != SKILL_FILE).cloned().collect(),
                mentions: (names.iter())
                    .filter(|n| *n != name && names_it(text, n))
                    .cloned()
                    .collect(),
                looks_up: text.contains(LOOKUP),
                same: (source.as_ref())
                    .map(|s| s.join(name))
                    .filter(|s| s.join(SKILL_FILE).is_file())
                    .map(|s| is_same(&folder, &all, &s)),
            }
        })
        .collect()
}

fn is_doc(file: &str) -> bool {
    file.to_ascii_lowercase().ends_with(".md")
}

/// The files of a folder and of the folders in it. A link is not followed: it may lead anywhere.
fn files_of(folder: &Path) -> Vec<String> {
    fn walk(folder: &Path, before: &str, out: &mut Vec<String>) {
        for e in fs::read_dir(folder).into_iter().flatten().flatten() {
            let (Ok(name), Ok(kind)) = (e.file_name().into_string(), e.file_type()) else {
                continue;
            };
            if name.starts_with('.') || name == "__pycache__" {
                continue;
            }
            if kind.is_dir() {
                walk(&e.path(), &format!("{before}{name}/"), out);
            } else if kind.is_file() {
                out.push(format!("{before}{name}"));
            }
        }
    }
    let mut all = vec![];
    walk(folder, "", &mut all);
    all.sort_unstable();
    all
}

/// The `description` at the top of a skill, on one line.
fn description(text: &str) -> String {
    let mut lines = (front(text).lines()).skip_while(|l| !l.starts_with("description:"));
    let first = lines.next().unwrap_or_default();
    let first = first.trim_start_matches("description:").trim();
    // `>` and `|` say that the words start on the next line.
    let first = Some(first).filter(|s| !s.starts_with(['>', '|']));
    let more = lines.take_while(|l| l.starts_with(' ') || l.trim().is_empty());
    let all: Vec<&str> = (first.into_iter().chain(more))
        .flat_map(str::split_whitespace)
        .collect();
    let all = all.join(" ");
    let bare = ['"', '\'']
        .into_iter()
        .find_map(|q| all.strip_prefix(q)?.strip_suffix(q));
    bare.unwrap_or(&all).to_owned()
}

/// `name` stands in `text` as a word of its own.
fn names_it(text: &str, name: &str) -> bool {
    let inside = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    text.match_indices(name)
        .any(|(i, _)| !text[..i].ends_with(inside) && !text[i + name.len()..].starts_with(inside))
}

/// The same files with the same words. Line ends and the note about the copy do not count.
fn is_same(copy: &Path, files: &[String], source: &Path) -> bool {
    let words = |bytes: Vec<u8>| match String::from_utf8(bytes) {
        Ok(text) => (text.lines().map(str::trim_end))
            .filter(|l| !l.is_empty() && !l.starts_with(COPIED))
            .map(|l| format!("{l}\n"))
            .collect::<String>()
            .into_bytes(),
        Err(e) => e.into_bytes(),
    };
    let read = |folder: &Path, f: &str| fs::read(folder.join(f)).map(words).ok();
    files_of(source) == files && files.iter().all(|f| read(copy, f) == read(source, f))
}

/// The text of one of the `.md` files of a skill.
pub fn read_doc(skills_dir: &Path, skill: &str, file: &str) -> Option<String> {
    let folder = skills_dir.join(skill);
    if !plain_name(skill) || !is_doc(file) || !files_of(&folder).iter().any(|f| f == file) {
        return None;
    }
    let path = folder.join(file);
    let small = fs::metadata(&path).is_ok_and(|m| m.len() <= MOST);
    let bytes = small.then(|| fs::read(&path).ok())??;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The skill and the file `words` lead to from `file` of `skill`: a path beside it or in the folder of
/// the skill, or the name of another skill. Only files that are listed; an address of the web, a path
/// from a drive or one that leaves the skills leads nowhere.
pub fn leads_to(
    all: &[SkillInfo],
    skill: &str,
    file: &str,
    words: &str,
) -> Option<(String, String)> {
    let words = words.split('#').next()?.trim().replace('\\', "/");
    if words.is_empty() || words.starts_with('/') || words.contains(':') {
        return None;
    }
    let beside = file.rsplit_once('/').map_or("", |(folder, _)| folder);
    [format!("{skill}/{beside}"), skill.to_owned(), String::new()]
        .iter()
        .find_map(|from| {
            let mut path: Vec<&str> = vec![];
            for step in from.split('/').chain(words.split('/')) {
                match step {
                    "" | "." => {}
                    ".." => {
                        path.pop()?;
                    }
                    step => path.push(step),
                }
            }
            let (first, rest) = path.split_first()?;
            let s = all.iter().find(|s| s.name == *first)?;
            let f = if rest.is_empty() {
                SKILL_FILE.to_owned()
            } else {
                rest.join("/")
            };
            (s.docs.contains(&f)).then(|| (s.name.clone(), f))
        })
        .filter(|(s, f)| (s.as_str(), f.as_str()) != (skill, file))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn put(path: PathBuf, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Two invented skills, a file beside them, and the source of one of them.
    fn folder() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let skills = d.path().join("skills");
        let source = d.path().join("OHTA_TOOL");
        let text = "---\r\nname: ohta-thu\r\ndescription: >\r\n  Làm thử một việc,\r\n  không làm gì khác. Dùng khi người dùng bảo \"thử đơn <mã>\",\r\n  \"chạy thử\", hoặc sau ohta-hai.\r\n---\r\n\r\n";
        let body = "# Thử\r\nXem `ohta-hai`, không phải ohta-hai-ba.\r\n";
        put(
            skills.join("ohta-thu/SKILL.md"),
            &format!(
                "{text}{COPIED}. {ORIGIN}{}` — tính từ đây.\r\n\r\n{body}",
                source.display()
            ),
        );
        put(skills.join("ohta-thu/con/them.md"), "# Thêm");
        put(skills.join("ohta-thu/chay.py"), "print(1)");
        put(skills.join("ohta-thu/.tu_ohta_tool"), "x");
        put(skills.join("ohta-thu/__pycache__/chay.pyc"), "x");
        let of = |name: &str| source.join(".claude/skills").join(name);
        put(
            of("ohta-thu/SKILL.md"),
            &format!("{text}{body}").replace('\r', ""),
        );
        put(of("ohta-thu/con/them.md"), "# Thêm\n");
        put(of("ohta-thu/chay.py"), "print(1)");
        put(
            skills.join("ohta-hai/SKILL.md"),
            "---\ndescription: 'Việc thứ hai.'\n---\nChạy tra_kho.py.",
        );
        put(skills.join("khac/SKILL.md"), "Không phải của OHTA");
        put(skills.join("bi-mat.md"), "bí mật");
        put(d.path().join("bi-mat.md"), "bí mật");
        d
    }

    fn all(d: &tempfile::TempDir) -> Vec<SkillInfo> {
        read_all(&d.path().join("skills"), |n| n.starts_with("ohta-"))
    }

    #[test]
    fn a_skill_says_what_it_does_what_to_type_and_what_is_in_its_folder() {
        let d = folder();
        let got = all(&d);
        let [two, one] = &got[..] else {
            panic!("{got:?}");
        };
        assert_eq!(one.name, "ohta-thu");
        assert_eq!(one.about, "Làm thử một việc, không làm gì khác.");
        assert_eq!(one.calls(), ["thử đơn <mã>", "chạy thử"]);
        assert_eq!(one.docs, ["SKILL.md", "con/them.md"]);
        assert_eq!(one.files, ["chay.py", "con/them.md"]);
        assert_eq!(one.mentions, ["ohta-hai"]);
        assert_eq!((one.same, one.looks_up), (Some(true), false));
        assert_eq!((&*two.about, &*two.when), ("Việc thứ hai.", ""));
        // Its source is not on this machine.
        assert_eq!((two.same, two.looks_up), (None, true));
        assert!(read_all(&d.path().join("khong-co"), |_| true).is_empty());
    }

    #[test]
    fn a_skill_changed_on_either_side_is_not_the_same() {
        let d = folder();
        put(d.path().join("skills/ohta-thu/con/them.md"), "# Khác");
        assert_eq!(all(&d)[1].same, Some(false));
        let d = folder();
        put(
            d.path()
                .join("OHTA_TOOL/.claude/skills/ohta-thu/moi/them.md"),
            "x",
        );
        assert_eq!(all(&d)[1].same, Some(false));
    }

    /// Check 28: nothing outside the folder of a skill is read, whatever the name says.
    #[test]
    fn only_the_md_files_inside_a_skill_are_read() {
        let d = folder();
        let skills = d.path().join("skills");
        let read = |skill: &str, file: &str| read_doc(&skills, skill, file);
        assert_eq!(read("ohta-thu", "con/them.md").as_deref(), Some("# Thêm"));
        for (skill, file) in [
            ("ohta-thu", "../bi-mat.md"),
            ("ohta-thu", "../../bi-mat.md"),
            ("ohta-thu", "con/../../bi-mat.md"),
            ("ohta-thu", "chay.py"),
            ("ohta-thu", "khong-co.md"),
            ("..", "bi-mat.md"),
            ("", "bi-mat.md"),
        ] {
            assert_eq!(read(skill, file), None, "{skill} {file}");
        }
        let far = d.path().join("bi-mat.md").display().to_string();
        assert_eq!(read("ohta-thu", &far), None);
    }

    /// A folder of the skill that is a link to somewhere else is not looked into.
    #[cfg(windows)]
    #[test]
    fn a_link_out_of_the_skill_is_not_followed() {
        let d = folder();
        put(d.path().join("ngoai/xa.md"), "bí mật");
        let link = d.path().join("skills").join("ohta-hai").join("noi");
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&link)
            .arg(d.path().join("ngoai"))
            .output()
            .unwrap();
        assert!(made.status.success() && link.join("xa.md").is_file());
        assert_eq!(all(&d)[0].docs, ["SKILL.md"]);
        let skills = d.path().join("skills");
        assert_eq!(read_doc(&skills, "ohta-hai", "noi/xa.md"), None);
    }

    #[test]
    fn words_lead_only_to_the_files_of_the_skills() {
        let d = folder();
        let all = all(&d);
        let to = |file: &str, words: &str| leads_to(&all, "ohta-thu", file, words);
        let it = |skill: &str, file: &str| Some((skill.to_owned(), file.to_owned()));
        assert_eq!(
            to("SKILL.md", "con/them.md#dau"),
            it("ohta-thu", "con/them.md")
        );
        assert_eq!(
            to("SKILL.md", r"con\them.md"),
            it("ohta-thu", "con/them.md")
        );
        // As the file beside it is named, and as it is from the folder of the skill.
        assert_eq!(to("con/them.md", "../SKILL.md"), it("ohta-thu", "SKILL.md"));
        assert_eq!(to("con/them.md", "SKILL.md"), it("ohta-thu", "SKILL.md"));
        assert_eq!(to("SKILL.md", "ohta-hai"), it("ohta-hai", "SKILL.md"));
        assert_eq!(
            to("SKILL.md", "../ohta-hai/SKILL.md"),
            it("ohta-hai", "SKILL.md")
        );
        for words in [
            "../bi-mat.md",
            "../../bi-mat.md",
            "../khac/SKILL.md",
            "https://vi-du.test/SKILL.md",
            "file:///C:/bi-mat.md",
            "C:/bi-mat.md",
            "/SKILL.md",
            "chay.py",
            "",
            "#dau",
            // The file that is open.
            "SKILL.md",
            "ohta-thu",
        ] {
            assert_eq!(to("SKILL.md", words), None, "{words}");
        }
    }
}
