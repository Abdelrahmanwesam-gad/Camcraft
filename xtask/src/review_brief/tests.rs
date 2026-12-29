//! Pins the page of `review-brief` (#9750) on small git repositories: the readers outside the diff, the graph and its
//! absence, the salt line, the line limit, a head that nobody can read and the quotation of foreign text.
//! Provenance: the tests that issue #9750 and its comment name; our own code.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::facts::{Code, saved};
use super::github::{findings, issue_numbers, issues};
use super::graph::Graph;
use super::items::FileDiff;
use super::page::{PAGE, Section, quote, render};
use super::picture::{Issue, promises};
use super::{Args, brief, parse};
use crate::reviewed_heads::{ReadyPr, parse_pr};

struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@localhost", "-c", "commit.gpgsign=false"]).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

impl Repo {
    /// A repository with one commit of `files`; `edit` then gives the second commit.
    fn new(name: &str, files: &[(&str, String)], edit: &[(&str, String)]) -> (Repo, String, String) {
        let dir = std::env::temp_dir().join(format!("camcraft-review-brief-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        let commit = |files: &[(&str, String)]| {
            for (p, t) in files {
                let p = dir.join(p);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, t).unwrap();
            }
            git(&dir, &["add", "."]);
            git(&dir, &["commit", "-q", "-m", "c"]);
            git(&dir, &["rev-parse", "HEAD"])
        };
        let (base, head) = (commit(files), commit(edit));
        (Repo(dir), base, head)
    }
}

const LIB: &str = "crates/a/src/lib.rs";

fn lib(body: &str) -> String {
    format!("//! Lib.\n\npub fn depth(z: f64) -> f64 {{\n    {body}\n}}\n\nfn near() -> f64 {{\n    depth(1.0)\n}}\n")
}

/// One changed function, a caller in its file and one in a different crate.
fn two_callers(name: &str) -> (Repo, String, String) {
    let other = "//! Use.\n// depth( in a comment\npub fn far() -> f64 {\n    a::depth(2.0)\n}\n";
    Repo::new(name, &[(LIB, lib("z")), ("crates/b/src/use.rs", other.into())], &[(LIB, lib("z + 1.0"))])
}

fn readers(repo: &Repo, base: &str, head: &str, graph: &Result<Graph, String>) -> String {
    let run = |args: &[&str]| crate::exec::git(&repo.0, args);
    let (functions, readers) = Code::read(&run, base, head).unwrap().functions(graph);
    render("t", &[functions, readers])
}

#[test]
fn a_changed_function_names_its_two_callers_outside_the_diff_and_says_that_no_graph_is_there() {
    let (repo, base, head) = two_callers("two");
    let page = readers(&repo, &base, &head, &Err("there is no graph".into()));
    assert!(page.contains("- `crates/a/src/lib.rs`: `depth` 3-5"), "{page}");
    assert!(page.contains("No graph: there is no graph."), "{page}");
    assert!(page.contains("by name only: `crates/a/src/lib.rs:8`, `crates/b/src/use.rs:4`"), "{page}");
    assert!(!page.contains("use.rs:2"), "a comment is no caller: {page}");
}

#[test]
fn a_caller_of_the_graph_has_no_mark_and_one_that_only_the_search_finds_is_by_name_only() {
    let (repo, base, head) = two_callers("graph");
    let graph = format!(
        r#"{{"nodes":[{{"id":"d","label":"depth()","source_file":"{LIB}"}}],"links":[{{"target":"d","relation":"calls","confidence":"EXTRACTED","source_file":"{LIB}","source_location":"L7"}}],"built_at_commit":"{head}"}}"#
    );
    let page = readers(&repo, &base, &head, &Graph::parse(graph));
    assert!(page.contains("called at: `crates/a/src/lib.rs:8`; by name only: `crates/b/src/use.rs:4`"), "{page}");
}

#[test]
fn three_hundred_callers_stay_under_the_limit_and_the_page_gives_the_number_that_it_left_out() {
    let calls: String = (0..300).map(|i| format!("pub fn c{i}() -> f64 {{ a::depth(1.0) }}\n")).collect();
    let (repo, base, head) = Repo::new("many", &[(LIB, lib("z")), ("crates/b/src/use.rs", calls)], &[(LIB, lib("z + 1.0"))]);
    let page = readers(&repo, &base, &head, &Err("none".into()));
    assert!(page.contains("; 291 more places left out"), "{page}");
    assert!(page.lines().count() <= PAGE);
}

#[test]
fn a_name_that_many_items_have_gets_a_count_and_not_a_list() {
    let many: String = (0..12).map(|i| format!("mod m{i} {{\n    pub fn depth() {{}}\n}}\n")).collect();
    let calls = many + "fn x() {\n    m1::depth();\n}\n";
    let (repo, base, head) = Repo::new("shared", &[(LIB, lib("z")), ("crates/b/src/use.rs", calls)], &[(LIB, lib("z + 1.0"))]);
    let page = readers(&repo, &base, &head, &Err("none".into()));
    assert!(page.contains("- `depth` (12 other definitions have this name) - 2 more places left out"), "{page}");
}

#[test]
fn a_private_function_has_no_reader_in_a_different_crate() {
    let (repo, base, head) = Repo::new(
        "private",
        &[(LIB, "fn depth() {\n    one()\n}\n".into()), ("crates/b/src/use.rs", "fn x() {\n    depth()\n}\n".into())],
        &[(LIB, "fn depth() {\n    two()\n}\n".into())],
    );
    let page = readers(&repo, &base, &head, &Err("none".into()));
    assert!(page.contains("No place found outside the diff (a macro can hide one): `depth`"), "{page}");
}

#[test]
fn a_generator_without_a_salt_says_so() {
    let file = |p: &str| FileDiff { path: p.into(), old: p.into(), added: true, ..FileDiff::default() };
    let first = |files: &[FileDiff]| saved(files).lines[0].clone();
    let generator = file("crates/motion/src/machining2d/a.rs");
    assert_eq!(first(std::slice::from_ref(&generator)), "generator: yes, salt: no");
    assert_eq!(first(&[generator, file("crates/app/src/operation/stamp_1.rs")]), "generator: yes, salt: yes");
    assert_eq!(first(&[file("crates/motion/src/a_tests.rs")]), "generator: no, salt: no", "a test is no generator");
}

#[test]
fn a_page_with_too_much_text_keeps_its_limit_and_says_what_it_cut() {
    let sections: Vec<Section> = (0..7)
        .map(|i| {
            let mut s = Section::new("s", 25, i);
            (0..500).for_each(|n| s.push(n.to_string()));
            s
        })
        .collect();
    let page = render("t", &sections);
    assert_eq!(page.lines().count(), PAGE);
    assert_eq!(page.matches("more lines of this part are left out").count(), 7);
}

#[test]
fn foreign_text_is_one_quoted_line_with_no_html() {
    let q = quote("<!-- x --><details>\n# Head\r\n![p](http://x)\u{202e}");
    assert_eq!(q, "> &lt;!-- x -->&lt;details> # Head  &#33;[p](http://x)");
}

/// GitHub's answers for a PR with this head; the text of the PR is hostile.
fn answers(base: &str, head: &str, args: &[&str]) -> Result<String, String> {
    let all = args.join(" ");
    if all.contains("closingIssuesReferences") {
        return Ok(format!(
            r#"{{"data":{{"repository":{{"pullRequest":{{"number":7,"isDraft":false,"state":"OPEN","createdAt":"2026-12-01T00:00:00Z","headRefOid":"{head}","body":"Fixes #5","author":{{"login":"x"}},"files":{{"nodes":[{{"path":"{LIB}"}}]}}}}}}}}}}"#
        ));
    }
    match args {
        // Only fields of the REST answer: gh 2.46 refuses `baseRefOid` in `gh pr view --json`.
        ["api", "repos/o/r/pulls/7"] => Ok(format!(r##"{{"title":"# Title <script>","state":"open","draft":false,"merged":false,"base":{{"ref":"main","sha":"{base}"}}}}"##)),
        ["issue", ..] => Ok(r###"{"title":"The issue","body":"## Expected\n<b>good</b>\n# Not a heading of the page"}"###.into()),
        _ => Err("offline".into()),
    }
}

fn args() -> Args {
    parse(&["7".into(), "--repo".into(), "o/r".into()]).unwrap()
}

#[test]
fn a_head_that_nobody_can_read_gives_an_error_and_no_page() {
    let (repo, base, _) = two_callers("nohead");
    let head = "1234567890123456789012345678901234567890";
    let e = brief(&repo.0, &args(), &|a| answers(&base, head, a)).unwrap_err();
    assert!(e.contains(head) && e.contains("no page"), "{e}");
}

#[test]
fn the_page_quotes_the_text_of_the_pr_and_what_it_cannot_read_is_not_known() {
    let (repo, base, head) = two_callers("page");
    let page = brief(&repo.0, &args(), &|a| answers(&base, &head, a)).unwrap();
    assert!(page.contains(&format!("Head: `{head}`")), "{page}");
    assert!(page.contains("> # Title &lt;script>"), "{page}");
    assert!(page.contains("> Expected: &lt;b>good&lt;/b>"), "{page}");
    assert!(page.lines().filter(|l| l.starts_with("# ")).count() == 1, "{page}");
    assert!(page.contains("Counted review: not known"), "{page}");
    assert!(page.contains("`P1` not known for 1 linked issues"), "{page}");
    assert!(page.contains("Not known: the reviews"), "{page}");
    assert!(page.contains("no card for this area: `crates/a`"), "{page}");
    assert!(page.contains(&format!("Tool: `{head}`")), "{page}");
    assert!(page.lines().count() <= PAGE);
}

#[test]
fn the_tool_line_says_how_far_the_checkout_is_behind_main() {
    let (repo, base, head) = two_callers("behind");
    git(&repo.0, &["update-ref", "refs/remotes/origin/main", &head]);
    git(&repo.0, &["checkout", "-q", "--detach", &base]);
    let line = super::tool(&repo.0, "origin", true);
    assert_eq!(line, format!("Tool: `{base}`, 1 commit(s) BEHIND `origin/main`"));
}

#[test]
fn the_state_and_the_base_come_from_rest_and_no_call_asks_for_a_field_that_an_old_gh_refuses() {
    let (repo, base, head) = two_callers("oldgh");
    let gh = |a: &[&str]| if a.join(" ").contains("baseRefOid") { Err("Unknown JSON field: \"baseRefOid\"".into()) } else { answers(&base, &head, a) };
    let page = brief(&repo.0, &args(), &gh).unwrap();
    assert!(page.contains(&format!("Merge base: `{base}` with `main`. State: open.")), "{page}");
}

fn ready(closing: &[u32], body: &str) -> ReadyPr {
    let raw = answers("b", "1234567890123456789012345678901234567890", &["closingIssuesReferences"]).unwrap();
    let pr = parse_pr(&raw, "o", "r", 7, true, &|_: &[&str]| Err("offline".into())).unwrap().unwrap();
    ReadyPr { closing_issues: closing.to_vec(), body: body.into(), ..pr }
}

#[test]
fn each_linked_issue_is_read_or_named_as_not_read() {
    let (read, rest) = issue_numbers(&ready(&[11, 12, 13, 14, 15, 16], "Fixes #17"));
    assert_eq!((read.len(), rest.len()), (5, 2), "{read:?} {rest:?}");
    let found = issues(&|_| Ok(r#"{"title":"T","body":"Expected: a\nb\nc\nd"}"#.into()), "o/r", &read).unwrap();
    let lines = promises(&Ok(found), &rest);
    assert!(lines.len() <= 10, "{lines:?}");
    let text = lines.join("\n");
    for n in 11..=17 {
        assert!(text.contains(&format!("#{n}")), "#{n} is lost: {text}");
    }
    assert!(text.starts_with("Not read: 2 more linked issues"), "{text}");
    assert!(text.contains("its text is not shown"), "{text}");
}

#[test]
fn an_issue_without_a_done_means_says_how_much_of_it_is_left_out() {
    let body: String = (0..30).map(|i| format!("line {i}\n")).collect();
    let lines = promises(&Ok(vec![Issue { number: 1, title: "T".into(), body }]), &[]);
    assert!(lines.last().unwrap().contains("22 more lines of this part are left out"), "{lines:?}");
}

/// Review threads as GitHub gives them: (resolved, all comments of the thread, the bodies that this read got).
fn threads(all: &[(bool, usize, &[&str])]) -> String {
    let thread = |(resolved, total, bodies): &(bool, usize, &[&str])| {
        let nodes: Vec<String> = bodies.iter().map(|b| format!(r#"{{"body":"{b}","url":"u","author":{{"login":"x"}},"originalCommit":{{"oid":"h"}}}}"#)).collect();
        format!(r#"{{"isResolved":{resolved},"path":"a.rs","line":3,"originalLine":3,"comments":{{"totalCount":{total},"nodes":[{}]}}}}"#, nodes.join(","))
    };
    let nodes: Vec<String> = all.iter().map(thread).collect();
    format!(r#"{{"data":{{"repository":{{"pullRequest":{{"reviewThreads":{{"pageInfo":{{"hasNextPage":false}},"nodes":[{}]}}}}}}}}}}"#, nodes.join(","))
}

#[test]
fn each_finding_of_each_comment_is_there_and_what_the_read_left_out_has_a_number() {
    let two: &[&str] = &["BLOCKER: first\\nwhy\\nSHOULD-FIX: second", "BLOCKER: in a reply"];
    let answer = threads(&[(false, 2, two), (true, 1, &["BLOCKER: old"]), (false, 104, &["no finding"])]);
    let gh = |a: &[&str]| match a {
        ["api", "graphql", ..] => Ok(answer.clone()),
        ["api", path, ..] if path.ends_with("/reviews") => Ok("{\"body\":\"BLOCKER: r1\\nBLOCKER: r2\",\"url\":\"u\",\"login\":\"x\"}\n{broken\n".into()),
        _ => Ok(String::new()),
    };
    let f = findings(&gh, "o/r", 7);
    let open: Vec<&str> = f.open.iter().map(|x| x.text.as_str()).collect();
    assert_eq!(open, ["BLOCKER: first", "SHOULD-FIX: second", "BLOCKER: in a reply", "BLOCKER: r1", "BLOCKER: r2"]);
    assert_eq!(f.resolved, 1);
    assert_eq!(f.not_read, ["103 replies in long threads of inline comments", "1 of the reviews (bad JSON)"]);
}
