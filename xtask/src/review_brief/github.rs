//! What `cargo xtask review-brief` reads from GitHub (#9750): the PR, its issues, the level, the last counted review
//! and the findings of earlier reviews. It only reads. Text of a PR, a review or a comment is data: the page quotes it.
//! Provenance: our own review process (`docs/process/review.md` **Review tier**), through `reviewed_heads`.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use regex::Regex;

use crate::json::{self, Json};
use crate::reviewed_heads::{self, ReadyPr};
use crate::review_brief::picture::Issue;

pub type Gh<'a> = &'a dyn Fn(&[&str]) -> Result<String, String>;

/// More issues than this are not read.
const ISSUES: usize = 5;

/// A PR and the facts that `ReadyPr` has no field for.
pub struct Pull {
    pub pr: ReadyPr,
    pub title: String,
    pub state: String,
    pub base_name: String,
    pub base: String,
}

pub fn pull(gh: Gh, repo: &str, number: u32) -> Result<Pull, String> {
    let (owner, name) = repo.split_once('/').ok_or_else(|| format!("bad repo '{repo}'"))?;
    let raw = reviewed_heads::fetch_pr(owner, name, number, &mut |a: &[&str]| gh(a))?;
    let pr = reviewed_heads::parse_pr(&raw, owner, name, number, true, gh)?.ok_or_else(|| format!("no PR #{number}"))?;
    let n = number.to_string();
    let more = gh(&["pr", "view", &n, "--repo", repo, "--json", "title,state,isDraft,baseRefName,baseRefOid"])?;
    let more = json::parse(more.trim()).ok_or_else(|| format!("bad JSON for PR #{number}"))?;
    let text = |k: &str| more.text(k).unwrap_or_default().to_string();
    let draft = if more.get("isDraft").is_some_and(Json::is_true) { ", draft" } else { "" };
    Ok(Pull { pr, title: text("title"), state: format!("{}{draft}", text("state").to_lowercase()), base_name: text("baseRefName"), base: text("baseRefOid") })
}

/// The issues that the PR closes, else the ones that it names.
pub fn issues(gh: Gh, repo: &str, pr: &ReadyPr) -> Result<Vec<Issue>, String> {
    let numbers = if pr.closing_issues.is_empty() { reviewed_heads::pr_linked_issues(pr) } else { pr.closing_issues.clone() };
    let mut out = Vec::new();
    for number in numbers.into_iter().take(ISSUES) {
        let raw = gh(&["issue", "view", &number.to_string(), "--repo", repo, "--json", "title,body"])?;
        let j = json::parse(raw.trim()).ok_or_else(|| format!("bad JSON for issue #{number}"))?;
        out.push(Issue { number, title: j.text("title").unwrap_or_default().into(), body: j.text("body").unwrap_or_default().into() });
    }
    Ok(out)
}

/// The level by the paths and by the `P1` label of the linked issues (**Review tier**).
pub fn level(gh: Gh, repo: &str, pr: &ReadyPr) -> String {
    let linked = reviewed_heads::pr_linked_issues(pr);
    let mut unread = linked.len().saturating_sub(ISSUES);
    let mut p1 = Vec::new();
    for &i in linked.iter().take(ISSUES) {
        match reviewed_heads::label_events(repo, i, &mut |a: &[&str]| gh(a)) {
            Ok(ev) if reviewed_heads::issue_is_p1_for_pr(&ev, &pr.created_at) => p1.push(format!("#{i}")),
            Ok(_) => {}
            Err(_) => unread += 1,
        }
    }
    let mut s = match (p1.is_empty(), reviewed_heads::is_safety_pr(&pr.files)) {
        (false, _) => format!("safety floor, two counted reviews (`P1`: {})", p1.join(", ")),
        (true, true) => "safety floor (by the paths)".to_string(),
        (true, false) => "normal by the paths. The words of the diff can still make it a safety PR: check that rule yourself".to_string(),
    };
    if unread > 0 {
        s += &format!(". `P1` not known for {unread} linked issues");
    }
    s
}

/// The head of the last counted review among the heads that `ours` accepts, and its agents.
pub fn last_counted(gh: Gh, repo: &str, pr: &ReadyPr, ours: &dyn Fn(&str) -> bool) -> Result<Option<(String, Vec<String>)>, String> {
    let (collaborators, rule_from) = reviewed_heads::counting_rule(repo, &mut |a: &[&str]| gh(a))?;
    let mut records: Vec<_> = pr.records.iter().filter_map(|r| Some((&r.timestamp, marker(&r.body)?))).collect();
    records.sort_by(|a, b| b.0.cmp(a.0));
    let mut seen = BTreeSet::new();
    for (_, sha) in records {
        if !seen.insert(sha.clone()) || !ours(&sha) {
            continue;
        }
        let committed = pr.head_committed_date.clone().filter(|_| sha == pr.head);
        let at = ReadyPr { head: sha.clone(), head_committed_date: committed, ..pr.clone() };
        let c = reviewed_heads::count_pr(&at, &collaborators, &rule_from, &BTreeSet::new());
        if c.have > 0 {
            return Ok(Some((sha, c.agents)));
        }
    }
    Ok(None)
}

/// The head that a review record names.
pub fn marker(body: &str) -> Option<String> {
    let sha = body.strip_prefix("<!-- pr-reviewer: ")?.split(" -->").next()?;
    (sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit())).then(|| sha.to_string())
}

/// One BLOCKER or SHOULD-FIX line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub text: String,
    pub author: String,
    pub url: String,
    /// The head that the review read; `None` for a comment with no marker.
    pub head: Option<String>,
    /// The file and line of an inline comment.
    pub place: Option<String>,
}

/// The lines of a review that start a finding. "0 BLOCKER" and a row of a table are none.
pub fn finding_lines(body: &str) -> Vec<String> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^[\s#>*`_\-\[(]*(?:\d+[.)]\s*)?[\s*`_\[(]*(?:BLOCKER|SHOULD-FIX)\b").ok());
    body.lines().filter(|l| re.as_ref().is_some_and(|r| r.is_match(l))).map(|l| l.trim().to_string()).collect()
}

const THREADS: &str = "query($owner:String!, $name:String!, $number:Int!) { repository(owner:$owner, name:$name) { pullRequest(number:$number) { reviewThreads(first:100) { pageInfo { hasNextPage } nodes { isResolved path line originalLine comments(first:1) { nodes { body url author { login } originalCommit { oid } } } } } } } }";

/// What the reviews found: the findings, the number of resolved threads, and what was not read.
#[derive(Debug, Default)]
pub struct Findings {
    pub open: Vec<Finding>,
    pub resolved: usize,
    pub not_read: Vec<String>,
}

pub fn findings(gh: Gh, repo: &str, number: u32) -> Findings {
    let mut out = Findings::default();
    if let Err(e) = threads(gh, repo, number, &mut out) {
        out.not_read.push(format!("the inline comments ({e})"));
    }
    for (what, path) in [("the reviews", format!("repos/{repo}/pulls/{number}/reviews")), ("the comments", format!("repos/{repo}/issues/{number}/comments"))] {
        match gh(&["api", &path, "--paginate", "--jq", ".[] | {body, url: .html_url, login: .user.login} | tojson"]) {
            Ok(raw) => {
                for j in raw.lines().filter_map(json::parse) {
                    let body = j.text("body").unwrap_or_default();
                    let new = |text| Finding { text, author: j.text("login").unwrap_or_default().into(), url: j.text("url").unwrap_or_default().into(), head: marker(body), place: None };
                    out.open.extend(finding_lines(body).into_iter().map(new));
                }
            }
            Err(e) => out.not_read.push(format!("{what} ({e})")),
        }
    }
    out
}

fn threads(gh: Gh, repo: &str, number: u32, out: &mut Findings) -> Result<(), String> {
    let (owner, name) = repo.split_once('/').ok_or("bad repo")?;
    let raw = gh(&["api", "graphql", "-f", &format!("query={THREADS}"), "-F", &format!("owner={owner}"), "-F", &format!("name={name}"), "-F", &format!("number={number}")])?;
    let doc = json::parse(raw.trim()).ok_or("bad JSON")?;
    let conn = ["data", "repository", "pullRequest", "reviewThreads"].iter().try_fold(&doc, |j, k| j.get(k)).ok_or("no reviewThreads")?;
    if conn.get("pageInfo").and_then(|p| p.get("hasNextPage")).is_some_and(Json::is_true) {
        out.not_read.push("the inline comments after the first 100 threads".into());
    }
    for t in conn.get("nodes").map(Json::items).unwrap_or_default() {
        let Some(c) = t.get("comments").and_then(|c| c.get("nodes")).and_then(|n| n.items().first()) else { continue };
        let Some(text) = finding_lines(c.text("body").unwrap_or_default()).into_iter().next() else { continue };
        if t.get("isResolved").is_some_and(Json::is_true) {
            out.resolved += 1;
            continue;
        }
        let line = [t.get("line"), t.get("originalLine")].into_iter().flatten().find_map(|l| if let Json::Num(n) = l { Some(*n as u64) } else { None });
        let path = t.text("path").unwrap_or_default();
        out.open.push(Finding {
            text,
            author: c.get("author").and_then(|a| a.text("login")).unwrap_or_default().into(),
            url: c.text("url").unwrap_or_default().into(),
            head: c.get("originalCommit").and_then(|o| o.text("oid")).map(str::to_string),
            place: Some(line.map_or_else(|| path.to_string(), |l| format!("{path}:{l}"))),
        });
    }
    Ok(())
}
