//! What the SKILL page holds: the processes, their skills, and the diagrams being changed.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use ahw_core::quy_trinh::dieu_kien::{Book, Process};
use ahw_core::quy_trinh::skill::{Edit, Skill, SkillError};
use ahw_core::quy_trinh::so_do::{Diagram, Dir, Link, Step};
use ahw_core::quy_trinh::tro_ly;

use super::hinh::{CONFIRMS, Whole, all_links};
use super::{Env, stamp};
use crate::strings::t;

/// One skill with its diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Opened {
    pub skill: Result<Skill, String>,
    /// There is a diagram beside it.
    pub drawn: bool,
    /// As it is on disk.
    pub old: Diagram,
    /// As the user changes it.
    pub draft: Diagram,
    /// Why the diagram cannot be read.
    pub problem: Option<String>,
}

impl Opened {
    pub fn read(skills_dir: &Path, name: &str) -> Self {
        let skill = Skill::open(skills_dir, name);
        let folder = match &skill {
            Ok(s) => s.folder().to_path_buf(),
            Err(_) => skills_dir.join(name),
        };
        let (diagram, problem) = match Diagram::load(&folder) {
            Ok(d) => (d, None),
            Err(e) => (None, Some(e)),
        };
        Self {
            skill: skill.map_err(|e| e.to_string()),
            drawn: diagram.is_some(),
            old: diagram.clone().unwrap_or_default(),
            draft: diagram.unwrap_or_default(),
            problem,
        }
    }

    pub fn text(&self) -> &str {
        self.skill.as_ref().map_or("", |s| s.text.as_str())
    }

    /// The skill changed after the diagram was drawn.
    pub fn stale(&self) -> bool {
        self.drawn && self.skill.is_ok() && self.old.stale(self.text())
    }

    pub fn edited(&self) -> bool {
        self.old.steps != self.draft.steps
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub book: Result<Book, String>,
    pub skills: BTreeMap<String, Opened>,
}

impl Model {
    pub fn load(env: &Env) -> Self {
        let mut model = Self {
            book: Book::load(&env.data_dir),
            skills: BTreeMap::new(),
        };
        for name in model.names() {
            model
                .skills
                .insert(name.clone(), Opened::read(&env.skills_dir, &name));
        }
        model
    }

    /// Reads what changed on disk; a diagram being changed stays.
    pub fn refresh(&mut self, env: &Env) {
        self.book = Book::load(&env.data_dir);
        for name in self.names() {
            let now = Opened::read(&env.skills_dir, &name);
            match self.skills.get_mut(&name) {
                Some(o) if o.edited() => o.skill = now.skill,
                _ => {
                    self.skills.insert(name, now);
                }
            }
        }
    }

    fn names(&self) -> Vec<String> {
        (self.processes().iter()).map(|p| p.skill.clone()).collect()
    }

    pub fn processes(&self) -> &[Process] {
        self.book.as_ref().map_or(&[], |b| &b.processes)
    }

    pub fn process(&self, skill: &str) -> Option<&Process> {
        self.processes().iter().find(|p| p.skill == skill)
    }

    pub fn steps(&self, skill: &str) -> &[Step] {
        self.skills.get(skill).map_or(&[], |o| &o.draft.steps)
    }

    /// The steps on disk: a session was given their numbers, not those of the draft.
    pub fn told_steps(&self, skill: &str) -> &[Step] {
        self.skills.get(skill).map_or(&[], |o| &o.old.steps)
    }

    /// Changes one step of the draft.
    pub fn with_step(&mut self, skill: &str, id: &str, change: impl FnOnce(&mut Step)) {
        if let Some(s) =
            (self.skills.get_mut(skill)).and_then(|o| o.draft.steps.iter_mut().find(|s| s.id == id))
        {
            change(s);
        }
    }

    /// A new step after `id`, or the first one; its id.
    pub fn add_step(&mut self, skill: &str, id: Option<&str>) -> Option<String> {
        let steps = &mut self.skills.get_mut(skill)?.draft.steps;
        let new = (1..)
            .map(|n| format!("b{n}"))
            .find(|n| steps.iter().all(|s| s.id != *n))?;
        let at = id
            .and_then(|id| steps.iter().position(|s| s.id == id))
            .map_or(0, |i| i + 1);
        steps.insert(
            at,
            Step {
                id: new.clone(),
                title: t("qt.new_step").into(),
                ..Step::default()
            },
        );
        Some(new)
    }

    pub fn drop_step(&mut self, skill: &str, id: &str) {
        let Some(o) = self.skills.get_mut(skill) else {
            return;
        };
        o.draft.steps.retain(|s| s.id != id);
        for s in &mut o.draft.steps {
            if s.back.as_deref() == Some(id) {
                s.back = None;
            }
        }
    }

    /// Moves a step one place up or down.
    pub fn move_step(&mut self, skill: &str, id: &str, up: bool) {
        let Some(o) = self.skills.get_mut(skill) else {
            return;
        };
        let steps = &mut o.draft.steps;
        let Some(i) = steps.iter().position(|s| s.id == id) else {
            return;
        };
        let to = if up { i.checked_sub(1) } else { Some(i + 1) };
        if let Some(to) = to.filter(|t| *t < steps.len()) {
            steps.swap(i, to);
            // It can only go back to a step before it.
            let order: Vec<String> = steps.iter().map(|s| s.id.clone()).collect();
            for (n, s) in steps.iter_mut().enumerate() {
                if (s.back.as_ref()).is_some_and(|b| !order[..n].contains(b)) {
                    s.back = None;
                }
            }
        }
    }

    /// The blocks of the whole picture.
    pub fn whole(&self) -> Vec<Whole> {
        let mut all = Vec::new();
        for (i, p) in self.processes().iter().enumerate() {
            let next = self.processes().get(i + 1).map(|n| n.skill.as_str());
            let check = p.skill == "ohta-check";
            all.push(Whole {
                key: p.skill.clone(),
                name: p.name.clone(),
                line: match self.skills.get(&p.skill) {
                    Some(o) if o.drawn => t("qt.runs_skill").replace("{skill}", &p.skill),
                    _ => t("qt.not_drawn").to_owned(),
                },
                links: all_links(self.steps(&p.skill)),
                // An order made is checked, and the check says what is new.
                leads: check || (p.skill == "ohta-lamdon" && next == Some("ohta-check")),
            });
            if check {
                let link = |item: &str, dir, what| Link {
                    item: item.into(),
                    dir,
                    what: t(what).into(),
                    missing: String::new(),
                };
                all.push(Whole {
                    key: CONFIRMS.into(),
                    name: t("qt.confirms").into(),
                    line: t("qt.confirms_line").into(),
                    links: vec![
                        link("Chờ xác nhận", Dir::Read, "qt.confirms_read"),
                        link("Từ ngữ", Dir::Write, "qt.confirms_words"),
                        link("Trường hợp đã gặp", Dir::Write, "qt.confirms_cases"),
                    ],
                    leads: false,
                });
            }
        }
        all
    }

    /// Every step of every process that uses an item: (process, skill, number, step, link).
    pub fn users(&self, item: &str) -> Vec<(String, String, usize, Step, Link)> {
        let mut out = Vec::new();
        for p in self.processes() {
            for (i, s) in self.steps(&p.skill).iter().enumerate() {
                for l in s.links.iter().filter(|l| l.item == item) {
                    out.push((p.name.clone(), p.skill.clone(), i + 1, s.clone(), l.clone()));
                }
            }
        }
        out
    }

    /// Every step that opens a description diagram: (process, skill, number, step).
    pub fn opens_document(&self, id: &str) -> Vec<(String, String, usize, Step)> {
        let mut out = Vec::new();
        for p in self.processes() {
            for (i, s) in self.steps(&p.skill).iter().enumerate() {
                if s.doc.as_deref() == Some(id) {
                    out.push((p.name.clone(), p.skill.clone(), i + 1, s.clone()));
                }
            }
        }
        out
    }
}

/// Links a step to a description diagram. It is not of the skill, so it is kept at once.
pub fn link_document(opened: &mut Opened, step: &str, doc: Option<String>) -> Result<(), String> {
    for d in [&mut opened.old, &mut opened.draft] {
        if let Some(s) = d.steps.iter_mut().find(|s| s.id == step) {
            s.doc.clone_from(&doc);
        }
    }
    match &opened.skill {
        Ok(s) => opened.old.save(s.folder()),
        // Kept when the skill is written.
        Err(_) => Ok(()),
    }
}

/// Draws the skill anew and keeps the drawing. It may take minutes.
pub fn redraw(env: &Env, name: &str, cancel: &AtomicBool) -> Result<Opened, String> {
    let before = Opened::read(&env.skills_dir, name);
    let skill = before.skill.clone()?;
    let old = before.drawn.then_some(&before.old);
    let made = tro_ly::draw(&*env.ask, &skill.text, &skill.led_to(), old, cancel)?;
    let now = Skill::open(&env.skills_dir, name).map_err(|e| e.to_string())?;
    if now.text != skill.text {
        return Err(SkillError::Changed.to_string());
    }
    made.save(skill.folder())?;
    Ok(Opened::read(&env.skills_dir, name))
}

/// What the skill would become; nothing is written.
pub fn rewrite(env: &Env, opened: &Opened, cancel: &AtomicBool) -> Result<Vec<Edit>, String> {
    let skill = opened.skill.as_ref().map_err(Clone::clone)?;
    let pieces = tro_ly::changed(&opened.old, &opened.draft)?;
    tro_ly::rewrite(&*env.ask, &skill.text, &pieces, cancel)
}

/// Writes what the user agreed to. The second is a warning.
pub fn agree(
    env: &Env,
    opened: &Opened,
    edits: &[Edit],
) -> Result<(Opened, Option<String>), String> {
    let skill = opened.skill.as_ref().map_err(Clone::clone)?;
    let saved = skill.save(edits, &stamp()).map_err(|e| e.to_string())?;
    let kept =
        tro_ly::settled(&opened.draft, edits, &saved.text).and_then(|d| d.save(skill.folder()));
    let warning = match (kept, saved.installed) {
        (Err(e), _) => Some(format!("{} {e}", t("qt.saved_not_drawn"))),
        (Ok(()), false) => Some(t("qt.saved_not_installed").to_owned()),
        (Ok(()), true) => None,
    };
    Ok((Opened::read(&env.skills_dir, &skill.name), warning))
}

/// The new skill of a process that has only steps, or only a wish; nothing is written.
pub fn write_new(
    env: &Env,
    name: &str,
    wish: &str,
    steps: &[Step],
    cancel: &AtomicBool,
) -> Result<String, String> {
    tro_ly::write_skill(&*env.ask, name, wish, steps, cancel)
}

/// Adds a process and says which skill it is of.
pub fn add_process(env: &Env, name: &str, skill: &str) -> Result<(), String> {
    let old = Book::load(&env.data_dir)?;
    if old.processes.iter().any(|p| p.skill == skill) {
        return Err(t("qt.add_twice").replace("{skill}", skill));
    }
    let mut new = old.clone();
    new.processes.push(Process {
        name: name.trim().to_owned(),
        skill: skill.to_owned(),
        per_order: true,
        rules: Vec::new(),
    });
    new.save(&env.data_dir, &old, crate::order_beat::now_ms())
}

/// Takes a process off the page; its skill stays.
pub fn drop_process(env: &Env, skill: &str) -> Result<(), String> {
    let old = Book::load(&env.data_dir)?;
    let mut new = old.clone();
    new.processes.retain(|p| p.skill != skill);
    new.save(&env.data_dir, &old, crate::order_beat::now_ms())
}

/// A skill cut at the pieces its steps come from: (text, step). Overlapping pieces keep the
/// first.
pub fn pieces(text: &str, steps: &[Step]) -> Vec<(String, Option<String>)> {
    let text = text.replace("\r\n", "\n");
    let mut at: Vec<(usize, usize, &str)> = (steps.iter())
        .filter(|s| !s.source.trim().is_empty())
        .filter_map(|s| {
            let source = s.source.replace("\r\n", "\n");
            let from = text.find(&source)?;
            Some((from, from + source.len(), s.id.as_str()))
        })
        .collect();
    at.sort_unstable();
    let (mut out, mut done) = (Vec::new(), 0);
    for (from, to, id) in at {
        if from < done {
            continue;
        }
        if from > done {
            out.push((text[done..from].to_owned(), None));
        }
        out.push((text[from..to].to_owned(), Some(id.to_owned())));
        done = to;
    }
    if done < text.len() {
        out.push((text[done..].to_owned(), None));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    use ahw_core::quy_trinh::tro_ly::Ask;

    pub struct Says(pub Mutex<Vec<String>>);

    impl Ask for Says {
        fn ask(&self, _: &str, _: &AtomicBool) -> Result<String, String> {
            self.0.lock().unwrap().pop().ok_or_else(|| "hết".to_owned())
        }
    }

    const TEXT: &str = "---\nname: ohta-lamdon\n---\n1. Đọc đơn.\n2. Vẽ tấm.\n";

    fn env(answers: &[&str]) -> (tempfile::TempDir, Env) {
        let d = tempfile::tempdir().unwrap();
        let env = Env {
            data_dir: d.path().join("data"),
            skills_dir: d.path().join("skills"),
            ask: Arc::new(Says(Mutex::new(
                answers.iter().rev().map(|s| (*s).to_owned()).collect(),
            ))),
        };
        Skill::create(&env.skills_dir, "ohta-lamdon", TEXT).unwrap();
        (d, env)
    }

    const DRAWN: &str = r#"[{"title": "Đọc", "source": "1. Đọc đơn."},
        {"title": "Vẽ", "source": "2. Vẽ tấm.", "back": 0}]"#;

    #[test]
    fn wf_50_from_skill_to_diagram_and_back() {
        let (_d, env) = env(&[DRAWN, r#"[{"so": 0, "moi": "2. Vẽ bằng mẫu."}]"#]);
        let on = AtomicBool::new(false);
        let mut o = redraw(&env, "ohta-lamdon", &on).unwrap();
        assert!(o.drawn && !o.stale() && !o.edited());
        o.draft.steps[1].work = "Vẽ bằng mẫu".into();
        assert!(o.edited());
        let edits = rewrite(&env, &o, &on).unwrap();
        assert_eq!(o.text(), TEXT, "nothing is written before the user agrees");
        let (now, warning) = agree(&env, &o, &edits).unwrap();
        assert_eq!(warning, None);
        assert_eq!(now.text(), TEXT.replace("Vẽ tấm", "Vẽ bằng mẫu"));
        assert!(!now.stale() && !now.edited());
        assert_eq!(now.draft.steps[1].work, "Vẽ bằng mẫu");
        // Agreed twice, with the old text in hand: refused.
        assert!(agree(&env, &o, &edits).is_err());
    }

    #[test]
    fn wf_51_a_refresh_keeps_what_is_being_changed_and_sees_a_new_skill() {
        let (_d, env) = env(&[DRAWN]);
        let mut m = Model::load(&env);
        assert_eq!(m.processes().len(), 3);
        assert!(m.skills["ohta-check"].skill.is_err(), "not installed");
        let o = redraw(&env, "ohta-lamdon", &AtomicBool::new(false)).unwrap();
        m.skills.insert("ohta-lamdon".into(), o);
        m.with_step("ohta-lamdon", "b1", |s| s.title = "Khác".into());
        let path = env.skills_dir.join("ohta-lamdon/SKILL.md");
        std::fs::write(path, TEXT.replace("Đọc", "Xem")).unwrap();
        m.refresh(&env);
        let o = &m.skills["ohta-lamdon"];
        assert_eq!(o.draft.steps[0].title, "Khác");
        assert!(o.stale());
    }

    #[test]
    fn wf_52_steps_are_added_moved_and_dropped_without_loose_ends() {
        let (_d, env) = env(&[DRAWN]);
        let name = "ohta-lamdon";
        let mut m = Model::load(&env);
        let o = redraw(&env, name, &AtomicBool::new(false)).unwrap();
        m.skills.insert(name.into(), o);
        let ids =
            |m: &Model| -> Vec<String> { m.steps(name).iter().map(|s| s.id.clone()).collect() };
        assert_eq!(m.add_step(name, Some("b1")).as_deref(), Some("b3"));
        assert_eq!(ids(&m), ["b1", "b3", "b2"]);
        assert_eq!(m.steps(name)[2].back.as_deref(), Some("b1"));
        m.move_step(name, "b1", true);
        assert_eq!(ids(&m), ["b1", "b3", "b2"], "it is the first");
        m.drop_step(name, "b1");
        assert_eq!(m.steps(name)[1].back, None);
    }

    #[test]
    fn wf_53_the_text_is_cut_at_its_pieces_and_loses_nothing() {
        let steps: Vec<Step> = [("a", "1. Đọc đơn."), ("b", "Đọc đơn."), ("c", "2. Vẽ tấm.")]
            .map(|(id, source)| Step {
                id: id.into(),
                source: source.into(),
                ..Step::default()
            })
            .into();
        let cut = pieces(&TEXT.replace('\n', "\r\n"), &steps);
        let all: String = cut.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(all, TEXT);
        let of: Vec<&str> = cut.iter().filter_map(|c| c.1.as_deref()).collect();
        assert_eq!(of, ["a", "c"]);
    }

    #[test]
    fn wf_54_a_process_is_added_once_and_leaves_its_skill_when_it_goes() {
        let (_d, env) = env(&[]);
        add_process(&env, "Thử", "thu-nghiem").unwrap();
        assert!(add_process(&env, "Khác", "thu-nghiem").is_err());
        assert!(
            add_process(&env, "Làm đơn", "moi").is_err(),
            "the name is taken"
        );
        drop_process(&env, "ohta-lamdon").unwrap();
        let m = Model::load(&env);
        assert_eq!(m.processes().len(), 3);
        assert!(env.skills_dir.join("ohta-lamdon/SKILL.md").is_file());
        let whole = m.whole();
        assert_eq!(whole[1].key, CONFIRMS);
    }

    #[test]
    fn wf_111_the_list_keeps_to_its_process_and_the_assistant_is_told_the_same() {
        use super::super::chay::{At, Phase, Spot, Task, Track};
        let (_d, env) = env(&[DRAWN]);
        let mut m = Model::load(&env);
        let o = redraw(&env, "ohta-lamdon", &AtomicBool::new(false)).unwrap();
        m.skills.insert("ohta-lamdon".into(), o);
        // A step put in and not saved changes no number.
        m.add_step("ohta-lamdon", None);
        let task = |name: &str, skill: &str, step, phase| {
            let track = Track {
                skill: skill.into(),
                at: At {
                    step,
                    called: Vec::new(),
                },
                begun: step.map(|n| (n, 1)).into_iter().collect(),
                ..Track::default()
            };
            Task::new(name.into(), track, Spot::Order(name.into()), phase)
        };
        let all = [
            task("1", "ohta-lamdon", None, Phase::Queued(1)),
            task("2", "ohta-lamdon", Some(2), Phase::Runs),
            task("3", "ohta-check", None, Phase::Runs),
            // Not a process of the page.
            task("4", "ohta-ve", None, Phase::Runs),
            task("5", "ohta-lamdon", Some(1), Phase::Asks("qt.wait_answer")),
        ];
        let names = |skill| -> Vec<String> {
            let rows = super::super::don::rows(&all, &m, skill);
            rows.into_iter().map(|r| r.task.live.name).collect()
        };
        assert_eq!(names(Some("ohta-lamdon")), ["5", "2", "1"]);
        assert_eq!(names(None), ["5", "2", "3", "1"]);

        let rows = super::super::don::rows(&all, &m, None);
        let told = super::super::don::told(&rows, &m);
        assert_eq!(told[1]["order"], "2");
        assert_eq!(
            (&told[1]["step"], &told[1]["steps"]),
            (&2.into(), &2.into())
        );
        assert_eq!(told[1]["step_title"], "Vẽ");
        assert!(told[1]["since"].is_string() && told[3]["since"].is_null());
        assert_eq!(told[3]["group"], "Chờ tới lượt");
    }
}
