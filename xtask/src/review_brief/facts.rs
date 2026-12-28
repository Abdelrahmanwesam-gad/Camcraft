//! The parts of `cargo xtask review-brief` that come from git and the checkout (#9750): changed functions, readers,
//! tests and saved files.
//! Provenance: parts 2 to 5 of issue #9750; the quick plan of the gate (`quick`); our own code.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::quick::{self, Quick};
use crate::review_brief::graph::Graph;
use crate::review_brief::items::{self, FileDiff, Kind, test_file};
use crate::review_brief::page::{Section, code, list, plain};
use crate::review_brief::readers::{self, Changed};
use crate::scan;

pub type Git<'a> = &'a dyn Fn(&[&str]) -> Result<String, String>;

/// The diff and the two commits that it compares.
pub struct Code<'a> {
    pub git: Git<'a>,
    pub base: String,
    pub head: String,
    pub files: Vec<FileDiff>,
    /// The texts that `git show` gave, by `commit:path`: more than one part of the page reads a file.
    texts: RefCell<HashMap<String, Option<String>>>,
}

/// An item longer than this shows the changed lines in it.
const LONG: usize = 100;

/// The first lines of the hunks in a long item: ` (changed at 88, 1179)`.
fn changed_at(i: &items::Item, hunks: &[usize]) -> String {
    let at: Vec<String> = hunks.iter().filter(|&&n| i.start <= n && n <= i.end).map(usize::to_string).collect();
    if i.end - i.start < LONG || at.is_empty() { String::new() } else { format!(" (changed at {})", list(&at, 8)) }
}

/// The step names of the quick plan, by the words before their `: `.
fn steps(names: &[&str]) -> String {
    let mut groups: Vec<(&str, Vec<String>)> = Vec::new();
    for n in names {
        let (group, one) = n.split_once(": ").unwrap_or(("", n));
        match groups.iter_mut().find(|g| g.0 == group) {
            Some(g) => g.1.push(one.to_string()),
            None => groups.push((group, vec![one.to_string()])),
        }
    }
    let text = |g: &(&str, Vec<String>)| if g.0.is_empty() { list(&g.1, 12) } else { format!("{}: {}", g.0, list(&g.1, 16)) };
    groups.iter().map(text).collect::<Vec<_>>().join("; ")
}

/// What the syntax says about one file.
struct FileItems {
    path: String,
    /// The first head line of each hunk.
    hunks: Vec<usize>,
    /// Changed items, and true for an item that is new.
    changed: Vec<(items::Item, bool)>,
    removed: Vec<items::Item>,
    in_tests: usize,
}

impl<'a> Code<'a> {
    pub fn read(git: Git<'a>, base: &str, head: &str) -> Result<Code<'a>, String> {
        let text = git(&["-c", "core.quotePath=false", "diff", "--no-color", "--no-ext-diff", "--no-textconv", "-U0", "-M", base, head])?;
        Ok(Code { git, base: base.into(), head: head.into(), files: items::parse_diff(&text), texts: RefCell::default() })
    }

    pub fn at_head(&self, path: &str) -> Option<String> {
        self.show(&self.head, path)
    }

    fn at_base(&self, path: &str) -> Option<String> {
        self.show(&self.base, path)
    }

    fn show(&self, commit: &str, path: &str) -> Option<String> {
        let key = format!("{commit}:{path}");
        if let Some(t) = self.texts.borrow().get(&key) {
            return t.clone();
        }
        let text = (self.git)(&["show", &key]).ok();
        self.texts.borrow_mut().insert(key, text.clone());
        text
    }

    fn items(&self) -> Vec<FileItems> {
        self.files.iter().filter(|f| f.path.ends_with(".rs") && !f.hunks.is_empty()).map(|f| self.of_file(f)).collect()
    }

    fn of_file(&self, f: &FileDiff) -> FileItems {
        let new = if f.deleted { String::new() } else { self.at_head(&f.path).unwrap_or_default() };
        let old = if f.added { String::new() } else { self.at_base(&f.old).unwrap_or_default() };
        let (now, before) = (items::items(&new), items::items(&old));
        let ranges = |pick: fn(&items::Hunk) -> (usize, usize)| f.hunks.iter().map(pick).collect::<Vec<_>>();
        let same = |a: &items::Item, b: &items::Item| a.kind == b.kind && a.name == b.name && a.owner == b.owner;
        let mut at = items::touched(&new, &now, &ranges(|h| h.new));
        let mut out = FileItems { path: f.path.clone(), hunks: f.hunks.iter().map(|h| h.new.0).collect(), changed: Vec::new(), removed: Vec::new(), in_tests: 0 };
        for i in items::touched(&old, &before, &ranges(|h| h.old)) {
            match now.iter().position(|n| same(n, &before[i])) {
                Some(n) if !at.contains(&n) => at.push(n),
                Some(_) => {}
                None if test_file(&f.path) || items::in_test_mod(&before, i) => {}
                None => out.removed.push(before[i].clone()),
            }
        }
        at.sort_unstable();
        for i in at {
            if test_file(&f.path) || items::in_test_mod(&now, i) {
                out.in_tests += 1;
            } else {
                out.changed.push((now[i].clone(), !before.iter().any(|b| same(b, &now[i]))));
            }
        }
        out
    }

    /// The parts "Changed functions" and "Readers outside the diff". `graph` is the graph, or why there is none.
    pub fn functions(&self, graph: &Result<Graph, String>) -> (Section, Section) {
        let all = self.items();
        let mut s = Section::new("Changed functions", 30, 2);
        for f in &all {
            let mut names: Vec<String> = f
                .changed
                .iter()
                .map(|(i, new)| {
                    let kind = match i.kind {
                        Kind::Field => " field",
                        Kind::Type => " type",
                        Kind::Const => " const",
                        _ => "",
                    };
                    format!("{} {}-{}{kind}{}", code(&i.title()), i.start, i.end, if *new { " NEW".to_string() } else { changed_at(i, &f.hunks) })
                })
                .collect();
            names.extend(f.removed.iter().map(|i| format!("{} REMOVED", code(&i.title()))));
            if !names.is_empty() {
                s.push(format!("- {}: {}", code(&f.path), list(&names, 14)));
            }
        }
        let in_tests: usize = all.iter().map(|f| f.in_tests).sum();
        if in_tests > 0 {
            s.push(format!("{in_tests} changed items are in test code: see the part Tests."));
        }
        self.other_files(&mut s);
        (s, self.readers(&all, graph))
    }

    /// One line for each kind of file that has no functions to name.
    fn other_files(&self, s: &mut Section) {
        let generated = |p: &str| {
            p.contains("/golden/") || p.contains("/snapshots/") || p.contains("/recorded/") || p.ends_with(".lock") || p.starts_with("assets/i18n/")
        };
        let kind = |f: &FileDiff| {
            if f.only_moved() {
                Some("only moved")
            } else if f.binary || generated(&f.path) {
                Some("generated, recorded or binary")
            } else if !f.path.ends_with(".rs") {
                Some("not Rust, the brief names no function in them")
            } else {
                None
            }
        };
        for k in ["only moved", "generated, recorded or binary", "not Rust, the brief names no function in them"] {
            let of: Vec<String> = self.files.iter().filter(|f| kind(f) == Some(k)).map(|f| code(&f.path)).collect();
            if !of.is_empty() {
                s.push(format!("{} files {k}: {}", of.len(), list(&of, 6)));
            }
        }
        if s.lines.is_empty() {
            s.push("Not known: the brief finds no Rust item around the changed lines.");
        }
    }

    fn readers(&self, all: &[FileItems], graph: &Result<Graph, String>) -> Section {
        let mut s = Section::new("Readers outside the diff", 50, 1);
        let old = |i: &items::Item, new: bool| !new && (i.kind != Kind::Field || i.public);
        let mut wanted: Vec<Changed> = Vec::new();
        for f in all {
            wanted.extend(f.changed.iter().filter(|(i, new)| old(i, *new)).map(|(i, _)| Changed { path: f.path.clone(), item: i.clone() }));
        }
        let new = all.iter().flat_map(|f| &f.changed).filter(|(_, new)| *new).count();
        let names: HashSet<String> = wanted.iter().map(|c| c.item.name.clone()).collect();
        let edges = match graph {
            Ok(g) => {
                let commit: String = g.commit.chars().take(9).collect();
                s.push(format!("Source: the graph of {commit} and a word search in the head. The lines are those of the head."));
                g.callers(&wanted.iter().map(|c| (c.path.clone(), c.item.name.clone())).collect())
            }
            Err(e) => {
                s.push(format!("Source: only a word search in the head. No graph: {}.", plain(e)));
                HashMap::new()
            }
        };
        let hits = match readers::search(self.git, &self.head, &names) {
            Ok(h) => h,
            Err(e) => {
                s.push(format!("Not known: the search failed ({}).", plain(&e)));
                return s;
            }
        };
        let files: HashMap<&str, &FileDiff> = self.files.iter().map(|f| (f.path.as_str(), f)).collect();
        let (mut lines, mut silent) = (Vec::new(), Vec::new());
        for c in &wanted {
            let key = (c.path.clone(), c.item.name.clone());
            let of_name = hits.get(&c.item.name).map_or(&[][..], Vec::as_slice);
            let (places, others) = readers::places(c, of_name, edges.get(&key).map_or(&[][..], Vec::as_slice), &files);
            if places.is_empty() {
                silent.push(code(&c.item.title()));
            } else {
                // A name that many items have says little: it goes last.
                lines.push((others, readers::line(c, &places, others)));
            }
        }
        lines.sort_by_key(|l| l.0);
        s.lines.extend(lines.into_iter().map(|l| l.1));
        if !silent.is_empty() {
            s.lines.insert(1, format!("No place found outside the diff (a macro can hide one): {}", list(&silent, 20)));
        }
        if new > 0 {
            s.lines.insert(1, format!("{new} new items have no line here: only the diff can use them."));
        }
        s
    }

    /// The part "Tests": the tests that the diff adds, changes or removes, and the binaries of the quick plan.
    pub fn tests(&self, root: &Path) -> Section {
        let mut s = Section::new("Tests", 18, 3);
        let mut gone: Vec<(String, String)> = Vec::new();
        let mut kept: HashSet<String> = HashSet::new();
        for f in self.files.iter().filter(|f| f.path.ends_with(".rs") && !f.hunks.is_empty()) {
            let of = |t: Option<String>| t.filter(|t| t.contains("#[test]")).and_then(|t| scan::test_fns(&t).ok()).unwrap_or_default();
            let now = if f.deleted { Vec::new() } else { of(self.at_head(&f.path)) };
            let before = if f.added { Vec::new() } else { of(self.at_base(&f.old)) };
            kept.extend(now.iter().map(|t| t.name.clone()));
            gone.extend(before.iter().filter(|b| !now.iter().any(|n| n.name == b.name)).map(|b| (f.path.clone(), b.name.clone())));
            let mut names = Vec::new();
            for t in &now {
                let was = before.iter().find(|b| b.name == t.name);
                let ignored = match was {
                    Some(b) if t.ignored && !b.ignored => " NOW IGNORED",
                    _ if t.ignored => " ignored",
                    _ => "",
                };
                if was.is_none() {
                    names.push(format!("{} new{ignored}", code(&t.name)));
                } else if (t.start..=t.end).any(|n| f.writes(n)) || f.hunks.iter().any(|h| h.new.1 == 0 && (t.start..t.end).contains(&h.new.0)) {
                    names.push(format!("{} changed{ignored}", code(&t.name)));
                }
            }
            if !names.is_empty() {
                s.push(format!("- {}: {}", code(&f.path), list(&names, 5)));
            }
        }
        let gone: Vec<String> = gone.iter().filter(|g| !kept.contains(&g.1)).map(|(p, n)| format!("{} in {}", code(n), code(p))).collect();
        if !gone.is_empty() {
            s.lines.insert(0, format!("REMOVED tests: {}", list(&gone, 8)));
        }
        if s.lines.is_empty() {
            s.push("The diff adds, changes and removes no `#[test]` function that the brief can see.");
        }
        let plan = self.plan(root).unwrap_or_else(|e| vec![format!("Quick plan: not known ({}).", plain(&e))]);
        // The plan stands before the names: a long list of tests must not push it off the page.
        s.lines.splice(0..0, plan);
        s
    }

    fn plan(&self, root: &Path) -> Result<Vec<String>, String> {
        let changed: Vec<String> = crate::plan::ps_sorted(self.files.iter().map(|f| f.path.clone()));
        let hunks = |p: &str| self.files.iter().find(|f| f.path == p).map(|f| f.hunks.iter().map(|h| h.header.clone()).collect()).unwrap_or_default();
        let before = |p: &str| self.at_base(p);
        let diff = quick::Diff { changed: &changed, untracked: &[], hunks: &hunks, before: &before };
        let mut out = match quick::plan_with(root, &diff, false, false)? {
            Quick::Plan(p) => {
                let names: Vec<&str> = p.steps.iter().map(|s| s.name.as_str()).collect();
                vec![format!("Quick plan, {} steps: {}", names.len(), steps(&names))]
            }
            Quick::Batch(f) => vec![format!("Quick plan: the full batch, because of {}", code(&f))],
        };
        // The plan reads the tree of the tool, which has no file that the PR adds.
        let new: Vec<String> = self.files.iter().filter(|f| f.added && f.path.contains("/tests/") && f.path.ends_with(".rs")).map(|f| code(&f.path)).collect();
        out.push("The plan reads the tree of the tool, not the head: run `gate quick --dry-run` in your worktree before you rely on it.".into());
        if !new.is_empty() {
            out.push(format!("New test files that the plan cannot know: {}", list(&new, 6)));
        }
        Ok(out)
    }
}

/// The part "Saved files": yes or no for each question.
pub fn saved(files: &[FileDiff]) -> Section {
    let mut s = Section::new("Saved files", 6, 0);
    let code_of = |f: &&FileDiff| !test_file(&f.path) && !f.only_moved();
    let is_stamp = |p: &str| p.starts_with("crates/app/src/operation/stamp");
    let paths = |ok: &dyn Fn(&str) -> bool| -> Vec<String> { files.iter().filter(code_of).filter(|f| ok(&f.path)).map(|f| code(&f.path)).collect() };
    let generator = paths(&|p| ["crates/motion/src/", "crates/pathkernel/src/", "crates/app/src/operation/"].iter().any(|d| p.starts_with(d)) && !is_stamp(p));
    let post = paths(&|p| p.starts_with("assets/posts/") || p.starts_with("crates/post/src/"));
    let salt = paths(&is_stamp);
    let version = files.iter().any(|f| f.version_line);
    let yes = |b: bool| if b { "yes" } else { "no" };
    s.push(format!("generator: {}, salt: {}", yes(!generator.is_empty()), yes(!salt.is_empty() || version)));
    s.push(format!("post: {}, `GENERATOR_OUTPUT_VERSION`: {}, `stamp_salts.rs`: {}", yes(!post.is_empty()), yes(version), yes(files.iter().any(|f| f.path.ends_with("/stamp_salts.rs")))));
    for (what, of) in [("Generator", &generator), ("Post", &post), ("Stamp", &salt)] {
        if !of.is_empty() {
            s.push(format!("{what} files: {}", list(of, 6)));
        }
    }
    if !generator.is_empty() && salt.is_empty() && !version {
        s.push("Ask: does a path that a user saved before this change still post? A fix of the output needs a salt or a new version (`stamp.rs`).");
    }
    s
}
