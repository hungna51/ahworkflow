//! G18i M3, article 4.9: the types of the store as a tree of parents and children, with the names
//! that stand below them. Choosing one says what it has from its parents and what is its own.

use ahw_core::plugin_kho::{Kho, fold};
use ahw_core::plugin_kho_du::{Row, answer, query, text};
use ahw_core::plugin_kho_mt::{ARROWS, Group, Trait, Type};
use dioxus::prelude::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

use crate::plugin_bang_filters::chevron;
use crate::plugin_kho::{BOX, BTN, MAIN, NOTE, Panel, SMALL, focus};
use crate::plugin_kho_bang::{Note, use_kept_talk};
use crate::plugin_kho_cap::{IdButton, place_of};
use crate::plugin_kho_ho_so::Go;
use crate::plugin_kho_muc::{Facts, dot, level_of, thousands, whole_table};
use crate::plugin_tab::Run;
use crate::strings::t;

/// The table the tree is drawn from, and those whose names stand under its types.
pub(crate) const TYPES: &str = "dn_loai";
const BELOW: [&str; 2] = ["be_mat", "cong_doan"];

/// One line of the tree: a type, or a name that belongs to a type.
#[derive(Debug, Clone, PartialEq, Default)]
struct Node {
    name: String,
    /// The type it is one of; empty for a type itself.
    kind: String,
    /// Empty when the store has no entry for it, as for "no group".
    ma: String,
    /// Records below it.
    count: u64,
    /// Plates made of what is below it; `None` where plates are not counted.
    plates: Option<u64>,
    kids: Vec<Node>,
}

/// The names of the nodes from the root down to one.
type Path = Vec<String>;

/// The names of a table under a type: two or three steps deep, in the order they come. A middle name
/// that only holds a name like itself is that name.
fn gather(rows: Vec<(Vec<Node>, Node)>) -> Vec<Node> {
    let mut all: Vec<Node> = vec![];
    for (steps, leaf) in rows {
        let mut list = &mut all;
        for step in steps {
            let at = match list.iter().position(|n| n.name == step.name) {
                Some(i) => i,
                None => {
                    list.push(step);
                    list.len() - 1
                }
            };
            let here = &mut list[at];
            here.count += 1;
            here.plates = here
                .plates
                .zip(leaf.plates)
                .map(|(a, b)| a + b)
                .or(leaf.plates);
            list = &mut here.kids;
        }
        list.push(leaf);
    }
    fn join(all: &mut Vec<Node>) {
        for n in all {
            if let [one] = n.kids.as_slice()
                && one.name == n.name
                && one.kids.is_empty()
            {
                *n = one.clone();
            }
            join(&mut n.kids);
        }
    }
    join(&mut all);
    all
}

/// The whole tree: the types by "Là một loại của", and under some of them the names of the store.
fn grow(types: &[Row], kho: &Kho, facts: &Facts, rows: &Facts) -> Vec<Node> {
    let of = |r: &Row, k: &str| r.get(k).map(text).unwrap_or_default();
    let step = |kind: &str, name: Option<&str>, none: &'static str| {
        let name = name.unwrap_or_default();
        Node {
            name: if name.is_empty() {
                t(none).to_owned()
            } else {
                name.to_owned()
            },
            kind: kind.to_owned(),
            ma: facts.name_id(kind, name).unwrap_or_default(),
            ..Node::default()
        }
    };
    let materials = (kho.vat_lieu.iter()).map(|m| {
        let steps = vec![
            step("Nhóm vật liệu", m.ho.as_deref(), "kho.branch_blank"),
            step("Mác", m.mac.as_deref(), "kho.twig_blank"),
        ];
        let leaf = Node {
            name: m.ten.clone(),
            kind: "Vật liệu".into(),
            ma: m.ma_id.clone().unwrap_or_default(),
            plates: Some(u64::try_from(m.so_tam).unwrap_or(0)),
            ..Node::default()
        };
        (steps, leaf)
    });
    let named = |table: &str, kind: &str, group: Option<(&str, &str)>| -> Vec<Node> {
        let all = rows.rows(table).iter().map(|r| {
            let up = group.map(|(col, kind)| step(kind, Some(&of(r, col)), "kho.branch_blank"));
            let leaf = Node {
                name: of(r, "ten"),
                kind: kind.to_owned(),
                ma: of(r, "ma_id"),
                ..Node::default()
            };
            (up.into_iter().collect(), leaf)
        });
        gather(all.collect())
    };
    let mut below: BTreeMap<&str, Vec<Node>> = BTreeMap::from([
        ("Vật liệu", gather(materials.collect())),
        ("Bề mặt", named("be_mat", "Bề mặt", None)),
        (
            "Công đoạn",
            named("cong_doan", "Công đoạn", Some(("nhom", "Nhóm công đoạn"))),
        ),
    ]);
    fn kids_of(
        parent: &str,
        types: &[Row],
        below: &mut BTreeMap<&str, Vec<Node>>,
        depth: usize,
    ) -> Vec<Node> {
        let of = |r: &Row, k: &str| r.get(k).map(text).unwrap_or_default();
        // A type that is its own parent would never end.
        if depth > types.len() {
            return vec![];
        }
        let known = |name: &str| types.iter().any(|r| of(r, "ten") == name);
        let mut all = vec![];
        for r in types {
            let (name, up) = (of(r, "ten"), of(r, "la_loai_cua"));
            // One whose parent is not in the table stands at the top.
            if up != parent && !(parent.is_empty() && !known(&up)) {
                continue;
            }
            let mut kids = kids_of(&name, types, below, depth + 1);
            kids.extend(below.remove(name.as_str()).unwrap_or_default());
            let count = |n: &Node| if n.kids.is_empty() { 1 } else { n.count };
            let plates: Vec<u64> = kids.iter().filter_map(|n| n.plates).collect();
            all.push(Node {
                name,
                ma: of(r, "ma_id"),
                count: kids.iter().map(count).sum(),
                plates: (!plates.is_empty()).then(|| plates.iter().sum()),
                kids,
                ..Node::default()
            });
        }
        all
    }
    let mut roots = kids_of("", types, &mut below, 0);
    roots.sort_by_key(|n| n.kids.is_empty());
    roots
}

/// The lines that hold `find`, those above them and all below them.
fn sift(all: &[Node], find: &str) -> Vec<Node> {
    let find = fold(find.trim());
    if find.is_empty() {
        return all.to_vec();
    }
    fn keep(n: &Node, find: &str) -> Option<Node> {
        if fold(&n.name).contains(find) {
            return Some(n.clone());
        }
        let kids: Vec<Node> = n.kids.iter().filter_map(|k| keep(k, find)).collect();
        (!kids.is_empty()).then(|| Node { kids, ..n.clone() })
    }
    all.iter().filter_map(|n| keep(n, &find)).collect()
}

/// The way from the root to the first node that fits.
fn way(all: &[Node], fits: &dyn Fn(&Node) -> bool) -> Option<Path> {
    for n in all {
        if fits(n) {
            return Some(vec![n.name.clone()]);
        }
        if let Some(rest) = way(&n.kids, fits) {
            return Some([vec![n.name.clone()], rest].concat());
        }
    }
    None
}

/// The nodes along a way.
fn along<'a>(all: &'a [Node], path: &[String]) -> Vec<&'a Node> {
    let (mut list, mut out) = (all, vec![]);
    for name in path {
        let Some(n) = list.iter().find(|n| n.name == *name) else {
            return vec![];
        };
        out.push(n);
        list = &n.kids;
    }
    out
}

/// `Mác · 12 mục, 340 tấm`.
fn below_words(n: &Node) -> String {
    let mut parts = vec![];
    if !n.kids.is_empty() {
        parts.push(format!("{} {}", thousands(n.count), t("kho.items")));
    }
    if let Some(p) = n.plates {
        parts.push(format!("{} {}", thousands(p), t("kho.plate_count")));
    }
    let all = parts.join(", ");
    match (n.kind.as_str(), all.as_str()) {
        ("", _) => all,
        (kind, "") => kind.to_owned(),
        (kind, _) => format!("{kind} · {all}"),
    }
}

/// What the tree shares with its lines.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    /// Lines a person folded; the tree starts open.
    shut: Signal<BTreeSet<Path>>,
    pick: Signal<Option<Path>>,
    /// While something is searched no line is folded.
    all: bool,
}

#[component]
fn Line(node: Node, path: Path, look: Look) -> Element {
    let mut look = look;
    let shown = look.all || !look.shut.read().contains(&path);
    let current = look.pick.read().as_ref() == Some(&path);
    // A name of the store is on level 1, a type on level 2.
    let level = if node.kind.is_empty() {
        Some(2)
    } else {
        level_of(&node.ma)
    };
    let words = below_words(&node);
    rsx! {
        li {
            div { class: "kt-la",
                if node.kids.is_empty() {
                    span { class: "kt-nep" }
                } else {
                    button {
                        class: "kt-nep",
                        r#type: "button",
                        "aria-expanded": shown.to_string(),
                        "aria-label": t("kho.fold_x").replace("{x}", &node.name),
                        onclick: {
                            let path = path.clone();
                            move |_| {
                                let mut shut = look.shut.write();
                                if !shut.remove(&path) {
                                    shut.insert(path.clone());
                                }
                            }
                        },
                        {chevron(shown)}
                    }
                }
                button {
                    class: "kt-ten",
                    r#type: "button",
                    "data-k": node.ma.clone(),
                    "aria-current": current.to_string(),
                    onclick: {
                        let path = path.clone();
                        move |_| {
                            look.pick.set(Some(path.clone()));
                            focus("#kho-ben-ten");
                        }
                    },
                    {dot(level)}
                    {node.name.clone()}
                }
                if !words.is_empty() {
                    span { class: NOTE, {words} }
                }
            }
            if shown && !node.kids.is_empty() {
                ul {
                    for (i, k) in node.kids.iter().enumerate() {
                        Line { key: "{i}-{k.name}", node: k.clone(), path: [path.clone(), vec![k.name.clone()]].concat(), look }
                    }
                }
            }
        }
    }
}

/// A heading and its lines; nothing without lines.
fn list(title: String, lines: Vec<String>) -> Element {
    if lines.is_empty() {
        return rsx! {};
    }
    rsx! {
        section { class: "flex flex-col gap-1",
            h3 { class: "text-xs font-semibold", {title} }
            ul { class: "kt-ke",
                for (i, l) in lines.into_iter().enumerate() { li { key: "{i}", {l} } }
            }
        }
    }
}

/// `Phải có: Tên`, for each kind of thing a type has.
fn traits(ty: &Type, taken: bool, from: Option<&str>) -> Vec<String> {
    let of = |label: &'static str, all: &[Trait]| {
        let names: Vec<&str> = (all.iter())
            .filter(|x| x.suy_ra == taken && from.is_none_or(|f| x.tu == f))
            .map(|x| x.gia_tri.as_str())
            .collect();
        (!names.is_empty()).then(|| format!("{}: {}", t(label), names.join(", ")))
    };
    [
        of("kho.must_have", &ty.phai_co),
        of("kho.may_have", &ty.co_the_co),
        of("kho.cannot_be", &ty.khong_the_la),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// What a type has: from each parent, and on its own. A name of the store has all of it from its type.
fn has(ty: &Type, name_of_type: bool) -> Element {
    let mut parents: Vec<&str> = vec![];
    let all = [&ty.phai_co, &ty.co_the_co, &ty.khong_the_la];
    for x in all.into_iter().flatten().filter(|x| x.suy_ra) {
        if !parents.contains(&x.tu.as_str()) {
            parents.push(&x.tu);
        }
    }
    let links = |taken: bool| -> Vec<String> {
        (ty.quan_he.iter())
            .filter(|q| q.suy_ra == taken)
            .map(|q| q.gia_tri.clone())
            .collect()
    };
    let rules = |taken: bool| {
        (ty.luat.iter())
            .filter(move |r| r.suy_ra == taken)
            .map(|r| format!("{}: {}. {}", r.ma, r.khi, r.thi))
    };
    let from = |x: &str| t("kho.taken_from_x").replace("{x}", x);
    let own = traits(ty, false, None);
    let own: Vec<String> = own
        .into_iter()
        .chain(links(false))
        .chain(rules(false))
        .collect();
    let none = own.is_empty() && parents.is_empty() && links(true).is_empty();
    rsx! {
        for p in parents.iter() {
            {list(from(p), traits(ty, true, Some(p)))}
        }
        {list(t("kho.links_taken").to_owned(), links(true).into_iter().chain(rules(true)).collect())}
        {list(if name_of_type { from(&ty.ten) } else { t("kho.own_things").to_owned() }, own)}
        if none {
            p { class: NOTE, {t("kho.type_bare")} }
        }
        if !ty.bang_chung.is_empty() {
            {list(t("kho.origin_of").to_owned(), vec![ty.bang_chung.clone()])}
        }
    }
}

/// The tree and, beside it, the chosen line.
#[component]
pub(crate) fn Tree(
    kho: Option<Kho>,
    facts: Facts,
    rev: u32,
    disabled: bool,
    run: EventHandler<Run>,
    /// The ID of the line to open first.
    #[props(default)]
    start: String,
    on_go: Callback<Go>,
    /// To the rows of the table.
    on_table: Callback<()>,
    children: Element,
) -> Element {
    let mut find = use_signal(String::new);
    let mut shut: Signal<BTreeSet<Path>> = use_signal(BTreeSet::new);
    let mut pick: Signal<Option<Path>> = use_signal(|| None);
    let mut seek = use_signal(|| Some(start).filter(|s| !s.is_empty()));
    // What the chosen line asks, known from the answers before it.
    let mut about: Signal<(String, String)> = use_signal(Default::default);
    let mut wanted: Vec<Value> = vec![];
    for table in [TYPES].iter().chain(&BELOW) {
        if let Some(b) = facts.table(table) {
            wanted.extend(whole_table(table, b.so_dong));
        }
    }
    {
        let about = about.read();
        if !about.0.is_empty() {
            let a = json!({ "hanh_dong": "loai", "ten": about.0 });
            wanted.push(query(&format!("loai:{}", about.0), ARROWS, a));
        }
        if !about.1.is_empty() {
            let a = json!({ "hanh_dong": "gom", "ten": about.1 });
            wanted.push(query(&format!("gom:{}", about.1), ARROWS, a));
        }
    }
    let talk = use_kept_talk(
        wanted,
        kho.as_ref(),
        rev,
        disabled,
        run,
        use_callback(|()| {}),
    );
    let data = talk.data.read();
    let rows = Facts::read(&data);
    let loaded = !rows.rows(TYPES).is_empty();
    let of = (kho.clone().unwrap_or_default(), facts.clone(), rows);
    let tree = use_memo(use_reactive!(|of| {
        let (kho, facts, rows) = of;
        grow(rows.rows(TYPES), &kho, &facts, &rows)
    }));
    let tree = tree.read();
    let shown = sift(&tree, &find.read());
    // An entry named by a link is opened once the tree is there.
    let sought = (seek.read().as_ref()).and_then(|ma| way(&tree, &|n| n.ma == *ma));
    use_effect(use_reactive!(|sought| {
        let Some(path) = sought else { return };
        for i in 1..path.len() {
            shut.write().remove(&path[..i]);
        }
        pick.set(Some(path));
        seek.set(None);
        focus("#kho-ben-ten");
    }));
    let line: Vec<Node> = (pick.read().as_ref())
        .map(|p| along(&tree, p).into_iter().cloned().collect())
        .unwrap_or_default();
    let this = line.last().cloned();
    let next = match &this {
        Some(n) if n.kind.is_empty() => (n.name.clone(), String::new()),
        Some(n) => (n.kind.clone(), n.ma.clone()),
        None => Default::default(),
    };
    use_effect(use_reactive!(|next| {
        if *about.peek() != next {
            about.set(next);
        }
    }));
    let look = Look {
        shut,
        pick,
        all: !find.read().trim().is_empty(),
    };
    let is_type = this.as_ref().is_some_and(|n| n.kind.is_empty());
    let home = (this.as_ref().zip(kho.as_ref())).and_then(|(n, k)| place_of(&n.ma, k, &facts));
    let close = use_callback(move |()| {
        pick.set(None);
        focus("#kho-khung");
    });
    rsx! {
        section { class: "flex min-w-0 flex-1 flex-col gap-2.5", "data-role": "kho-cay",
            {children}
            div { class: "flex flex-wrap items-center gap-2",
                input {
                    class: format!("{BOX} [@container(min-width:860px)]:w-[260px]"),
                    r#type: "search",
                    "data-role": "kho-tim",
                    "aria-label": t("kho.find_tree"),
                    placeholder: t("kho.find_tree"),
                    value: find(),
                    oninput: move |e| find.set(e.value()),
                }
                button { class: format!("{BTN} [@container(min-width:860px)]:ml-auto"), r#type: "button", "data-role": "kho-dang-bang", onclick: move |_| on_table.call(()), {t("kho.as_table")} }
            }
            div {
                id: "kho-khung",
                class: "min-h-0 flex-1 overflow-auto rounded-lg border border-[var(--border-c)] bg-[var(--surface)]",
                tabindex: "0",
                "aria-label": t("kho.tree"),
                "aria-busy": (!talk.settled).to_string(),
                if !loaded && !talk.settled {
                    Note { words: t("plugintab.loading"), loading: true }
                } else if !loaded {
                    Note { words: t("kho.ask_failed"), on_retry: talk.again }
                } else if shown.is_empty() {
                    Note { words: t("kho.tree_no_match") }
                } else {
                    ul { class: "kt-goc",
                        for n in shown.iter() {
                            Line { key: "{n.name}", node: n.clone(), path: vec![n.name.clone()], look }
                        }
                    }
                    p { class: format!("px-4 pb-3 {NOTE}"), {t("kho.no_price_types")} }
                }
            }
        }
        if let Some(n) = this {
            Panel {
                title: n.name.clone(),
                refused: (talk.refused)(),
                close,
                foot: rsx! {
                    button { class: BTN, r#type: "button", onclick: move |_| close.call(()), {t("kho.close")} }
                    if let Some((mut place, id)) = home {
                        button { class: MAIN, r#type: "button", "data-role": "kho-mo-dong", onclick: move |_| {
                            // The table of the types opens as this tree.
                            place.as_table = is_type;
                            on_go.call((place.clone(), id.clone()));
                        }, {t(if is_type { "kho.edit_in_table" } else { "kho.open_row" })} }
                    }
                },
                if line.len() > 1 {
                    p { class: "flex flex-wrap items-center gap-1",
                        for (i, up) in line[..line.len() - 1].iter().enumerate() {
                            button { key: "{i}", class: SMALL, r#type: "button", onclick: {
                                let path: Path = line[..=i].iter().map(|n| n.name.clone()).collect();
                                move |_| pick.set(Some(path.clone()))
                            }, {up.name.clone()} }
                            span { "aria-hidden": "true", "›" }
                        }
                        b { {n.name.clone()} }
                    }
                }
                IdButton { ma: n.ma.clone() }
                {about_group(answer::<Group>(&data, &format!("gom:{}", n.ma)), &n)}
                match answer::<Type>(&data, &format!("loai:{}", if is_type { &n.name } else { &n.kind })) {
                    Some(ty) => has(&ty, !is_type),
                    None if talk.settled => rsx! {},
                    None => rsx! { p { class: NOTE, role: "status", {t("plugintab.loading")} } },
                }
                {list(t("kho.below").to_owned(), n.kids.iter().map(|k| match below_words(k).as_str() { "" => k.name.clone(), w => format!("{}: {w}", k.name) }).collect())}
            }
        }
    }
}

/// How much the store takes when it is asked for this name.
fn about_group(group: Option<Group>, n: &Node) -> Element {
    let whole = |items: u64, plates: Option<u64>| {
        let plates = plates.map(|p| {
            let words = t("kho.and_plates");
            words.replace("{n}", &thousands(p))
        });
        t("kho.asks_whole")
            .replace("{x}", &n.name)
            .replace("{n}", &thousands(items))
            .replace("{plates}", &plates.unwrap_or_default())
    };
    match group {
        Some(g) => {
            let counts = n.plates.is_some();
            rsx! {
                p { {whole(g.gom.len() as u64, counts.then_some(g.so_tam))} }
                if counts && g.tam_chua_noi > 0 {
                    p { class: NOTE, {t("kho.plates_unjoined").replace("{n}", &thousands(g.tam_chua_noi))} }
                }
            }
        }
        None if !n.kids.is_empty() => rsx! { p { {whole(n.count, n.plates)} } },
        None => rsx! {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::a11y::assert_controls_named;
    use crate::plugin_kho_cap::tests::{coded, firms};
    use serde_json::Map;

    fn types() -> Map<String, Value> {
        let ty = |id: u32, ten: &str, up: Option<&str>| json!({ "id": id, "ma_id": format!("Q-LO-{id:04}"), "ten": ten, "la_loai_cua": up });
        let mut all = coded();
        all.insert(
            "rows:dn_loai:0".into(),
            json!({ "dong": [
                ty(1, "Thuật ngữ", None), ty(2, "Vật liệu", None), ty(3, "Khuôn nhấn", None), ty(4, "Khuôn V", Some("Khuôn nhấn")),
                ty(5, "Khuôn U", Some("Khuôn nhấn")), ty(6, "Bề mặt", Some("Không có trong bảng")), ty(7, "Công đoạn", None)] }),
        );
        all.insert(
            "rows:be_mat:0".into(),
            json!({ "dong": [{ "id": 1, "ma_id": "T-BM-0001", "ten": "2B" }] }),
        );
        all
    }

    fn store() -> Kho {
        let mut kho = firms();
        let mut more = kho.vat_lieu[0].clone();
        (more.ten, more.ma_id, more.so_tam) = ("SUS304 HL".into(), Some("T-VL-0003".into()), 4);
        kho.vat_lieu.push(more);
        kho
    }

    fn tree() -> Vec<Node> {
        let rows = Facts::read(&types());
        grow(rows.rows(TYPES), &store(), &rows, &rows)
    }

    fn names(all: &[Node]) -> Vec<&str> {
        all.iter().map(|n| n.name.as_str()).collect()
    }

    /// Article 4.9: every type once, by its parent; the materials by group and grade with their
    /// plates; each line says how many are below it.
    #[test]
    fn the_tree_holds_every_type_and_every_name_once() {
        let all = tree();
        // Those with something below come first.
        assert_eq!(
            names(&all),
            ["Vật liệu", "Khuôn nhấn", "Bề mặt", "Công đoạn", "Thuật ngữ"]
        );
        let metal = &all[0];
        assert_eq!((metal.count, metal.plates), (3, Some(16)));
        assert_eq!(
            names(&metal.kids),
            ["Inox", "SPHC"].map(|s| if s == "SPHC" { "Thép" } else { s })
        );
        let inox = &metal.kids[0];
        assert_eq!((inox.count, inox.plates), (2, Some(13)));
        assert_eq!(inox.ma, "T-TP-0003");
        assert_eq!(names(&inox.kids[0].kids), ["SUS304 2B", "SUS304 HL"]);
        // A grade that only holds a material of the same name is that material.
        let steel = &metal.kids[1].kids[0];
        assert_eq!(
            (steel.name.as_str(), steel.ma.as_str()),
            ("SPHC", "T-VL-0002")
        );
        assert!(steel.kids.is_empty());
        assert_eq!(names(&all[1].kids), ["Khuôn V", "Khuôn U"]);
        assert_eq!((all[1].count, all[1].plates), (2, None));
        let steps = &all[3];
        assert_eq!(names(&steps.kids), ["Bẻ", "Lỗ"]);
        assert_eq!((steps.count, steps.kids[1].count), (3, 2));
        assert_eq!(below_words(inox), "Nhóm vật liệu · 2 mục, 13 tấm");
        assert_eq!(below_words(&all[4]), "");
    }

    #[test]
    fn a_type_that_is_its_own_parent_ends() {
        let r = |ten: &str, up: &str| {
            let v = json!({ "ten": ten, "la_loai_cua": up });
            v.as_object().unwrap().clone()
        };
        let none = Facts::default();
        let all = grow(
            &[r("A", "B"), r("B", "A"), r("C", "")],
            &Kho::default(),
            &none,
            &none,
        );
        assert_eq!(names(&all), ["C"]);
    }

    #[test]
    fn a_search_keeps_the_lines_above_and_below_what_it_finds() {
        let all = tree();
        let found = sift(&all, "sus304 h");
        assert_eq!(names(&found), ["Vật liệu"]);
        let grade = &found[0].kids[0].kids[0];
        assert_eq!(names(&grade.kids), ["SUS304 HL"]);
        // A whole branch stays under its own name.
        let found = sift(&all, "inox");
        assert_eq!(found[0].kids[0].kids[0].kids.len(), 2);
        assert!(sift(&all, "không có").is_empty());
        let path = way(&all, &|n| n.ma == "T-VL-0003").unwrap();
        assert_eq!(path, ["Vật liệu", "Inox", "SUS304", "SUS304 HL"]);
        assert_eq!(along(&all, &path).len(), 4);
        assert!(along(&all, &["Vật liệu".into(), "Mất".into()]).is_empty());
    }

    #[test]
    fn a_type_says_what_it_has_from_each_parent_and_what_is_its_own() {
        fn draw() -> Element {
            let ty: Type = serde_json::from_value(json!({
                "ma": "Q-LO-0005", "ten": "Khuôn U", "cha": ["Khuôn nhấn"], "bang_chung": "Người xác nhận: Thử",
                "phai_co": [{ "gia_tri": "Tên", "tu": "Khuôn nhấn", "suy_ra": true }, { "gia_tri": "Kiểu", "tu": "Khuôn nhấn", "suy_ra": true }],
                "co_the_co": [{ "gia_tri": "Tấm dày", "tu": "Khuôn", "suy_ra": true }],
                "khong_the_la": [{ "gia_tri": "Khuôn V", "tu": "Khuôn U", "suy_ra": false }],
                "quan_he": [{ "ma": "Q-QH-0012", "ten": "Số bẻ bẻ bằng Khuôn nhấn", "tu": "Khuôn nhấn", "suy_ra": true }]
            }))
            .unwrap();
            has(&ty, false)
        }
        let mut dom = VirtualDom::new(draw);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        for words in [
            "Nhận từ Khuôn nhấn",
            "Phải có: Tên, Kiểu",
            "Nhận từ Khuôn<",
            "Có thể có: Tấm dày",
            t("kho.links_taken"),
            "Số bẻ bẻ bằng Khuôn nhấn",
            t("kho.own_things"),
            "Không thể vừa là: Khuôn V",
            "Người xác nhận: Thử",
        ] {
            assert!(h.contains(words), "{words}: {h}");
        }
        assert!(!h.contains(t("kho.type_bare")), "{h}");
    }

    #[test]
    fn a_line_can_be_folded_and_chosen_by_name() {
        fn draw() -> Element {
            let path = vec!["Vật liệu".to_owned()];
            let look = Look {
                shut: use_signal(|| {
                    BTreeSet::from([vec!["Vật liệu".to_owned(), "Inox".to_owned()]])
                }),
                pick: use_signal(|| Some(vec!["Vật liệu".to_owned()])),
                all: false,
            };
            rsx! { ul { Line { node: tree().remove(0), path, look } } }
        }
        let mut dom = VirtualDom::new(draw);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        assert_eq!(h.matches("aria-expanded=\"true\"").count(), 2, "{h}");
        assert_eq!(h.matches("aria-expanded=\"false\"").count(), 1, "{h}");
        assert_eq!(h.matches("aria-current=\"true\"").count(), 1, "{h}");
        assert!(h.contains("Inox") && !h.contains("SUS304"), "{h}");
        assert!(h.contains("Nhóm vật liệu · 2 mục, 13 tấm"), "{h}");
    }
}
