//! #10010: random chains of two to five setups, and a vise or other steel in the last one. The oracle is the
//! metal: the body that the simulation of the whole program brings in (`stock_sim::incoming_body`), and the
//! drawn height of the jaws over the vise floor. No number comes from `held_stock`, from the fit or from the
//! check, and no rule of theirs is here: for a picked empty block the simulation and the check differ (#9854),
//! and those jobs are counted by themselves.
//!
//! A refused fit is a job too. The line of each job is compared with the one of the build before the change.
//! Provenance: our own tests.

use super::*;
use std::collections::BTreeMap;

#[path = "behind_clip_jobs.rs"]
mod jobs;
use jobs::{Dice, Does, HIGH, LAST, Link, Made, Metal, job, link};

const JAW: f64 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// The vise is fitted after all cuts.
    After,
    /// It is fitted, and then the first face goes 1 mm deeper.
    Before,
    /// It is fitted under the uncut block, as the program did, and saved.
    Old,
    /// An imported strap at any height, in the metal or not.
    Strap,
    /// The same place, a plain soft jaw.
    SoftJaw,
}

/// By the metal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Is {
    Right,
    Wrong,
    /// It is nearer to a face than the face is known, on a grid with no exact record.
    Near,
    /// The simulation refuses the program, or the fit is refused.
    NoBody,
}

struct Said {
    line: String,
    kind: String,
    is: Is,
    posts: bool,
    picked: bool,
}

fn vise(m: &mut Made) -> Option<f64> {
    let cmd = InsertVise::new(&m.w, &low_vise(JAW), Some(LAST), VisePlacement::FitStockTurned(0.0)).ok()?;
    let z = cmd.location().pos.z;
    m.h.execute(&m.w, cmd);
    Some(z)
}

/// The first face goes 1 mm deeper, and each path is made again.
fn deeper(m: &mut Made) -> Option<()> {
    let (i, was) = *m.cuts.first()?;
    let mut p = face(was - 1.0);
    if let OpParams::Face { clearance_z, .. } = &mut p {
        *clearance_z = Height::fixed(80.0);
    }
    m.h.execute(&m.w, EditOperationParams::new(&m.w, &format!("Op{}", i + 1), p).ok()?);
    for (o, _) in camcraft_app::setup::operation_order(&m.w) {
        if let Ok(g) = GenerateOperation::new(&m.w, &o) {
            m.h.execute(&m.w, g);
        }
    }
    Some(())
}

/// One job: what the post says, and what the metal says. `None`: the job cannot be made, on each build.
fn ask(seed: u64) -> Option<Said> {
    let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let n = 2 + usize::try_from(d.roll(4)).ok()?;
    let mut chain: Vec<Link> = (0..n).map(|i| link(&mut d, i == 0)).collect();
    let last = chain.last_mut()?;
    let turned = !d.one_in(4);
    *last = Link { does: Does::Nothing, picked: (!turned).then_some(false), turned, block: None, ..*last };
    let way = [Way::After, Way::After, Way::Before, Way::Old, Way::Strap, Way::SoftJaw][usize::try_from(d.roll(6)).ok()?];
    let into_jaws = d.one_in(2) && !matches!(way, Way::Strap | Way::SoftJaw);
    let place = [f64::from(u32::try_from(d.roll(11)).ok()?), f64::from(u32::try_from(d.roll(23)).ok()?)];
    let mut m = job(&chain)?;
    activate(&m.w, &mut m.h, LAST);
    let raw = setup_stock::carried_origin_stock(&m.w, Some(LAST)).map(|o| o.1);
    let kinds: Vec<String> = chain.iter().map(Link::kind).collect();
    let said = |is: Is, posts: bool, what: String, why: String| {
        let kind = format!("{way:?}{}", if into_jaws { " into the jaws" } else { "" });
        let why: String = why.chars().take(170).collect::<String>().replace('\n', " ");
        let picked = chain.iter().any(|l| l.picked == Some(true));
        Some(Said { line: format!("JOB {seed} | {kind} | {} | {is:?} | posts {posts} | {what} | {why}", kinds.join(" > ")), kind, is, posts, picked })
    };
    // The steel: the Z of the vise, or the box of the strap.
    let mut floor = None;
    let mut steel = None;
    if matches!(way, Way::Strap | Way::SoftJaw) {
        let (x, z) = (24.5 + place[0], raw.map_or(0.0, |r| r.min.z) - 1.3 + place[1] * 1.5);
        let (low, high) = ([x, -5.0, z], [x + 30.0, 5.0, z + 0.6]);
        if way == Way::Strap {
            m.h.execute(&m.w, ImportModel::from_mesh("strap", cube(Point3::new(low[0], low[1], low[2]), Point3::new(high[0], high[1], high[2]))));
            m.h.execute(&m.w, TagFixture::new(&m.w, "strap", Some(LAST)).ok()?);
        } else {
            let a = Accessory::SoftJaw { width: 30.0, height: 0.6, thickness: 10.0, spec: Default::default() };
            m.h.execute(&m.w, InsertAccessory::new(&m.w, &a, Some(LAST), AccessoryPlacement::At(at(x + 15.0, -5.0, z))).ok()?);
        }
        steel = Some((low, high));
    } else {
        floor = vise(&mut m);
        if floor.is_none() {
            return said(Is::NoBody, false, "the fit is refused".into(), String::new());
        }
        if way == Way::Before {
            deeper(&mut m)?;
        }
        if way == Way::Old {
            let low = raw?.min.z;
            let name = fixture::tagged(&m.w, Some(LAST)).first()?.0.clone();
            let was = pose(&m.w, &name);
            m.h.execute(&m.w, MoveFixture::new(&m.w, &name, at(was.x, was.y, low)).ok()?);
            floor = Some(low);
        }
    }
    // The cut of the last setup: an outline to 1 mm over the real jaws or 1 mm into them; a hole beside a strap.
    let made = if steel.is_some() {
        let high = raw.map_or(29.0, |r| r.max.z);
        let hole = super::steel::hole(2.0, -20.0, (high, HIGH + 0.5));
        CreateOperation::new(&m.w, "Cut", "DR-0400", SrcRef::Stock, hole)
    } else {
        let low = Metal::of(&m).and_then(|r| r.z()).map_or(floor.unwrap_or(0.0), |z| z.0);
        let mut p = contour(HIGH, low + JAW + if into_jaws { -1.0 } else { 1.0 });
        if let OpParams::Contour { clearance_z, retract_z, .. } = &mut p {
            (*clearance_z, *retract_z) = (Height::fixed(80.0), Height::fixed(70.0));
        }
        CreateOperation::new(&m.w, "Cut", TOOL, part(), p)
    };
    m.h.execute(&m.w, made.ok()?);
    let path = GenerateOperation::new(&m.w, "Cut").map(|g| m.h.execute(&m.w, g)).err().map(|e| e.to_string());
    let post = posting::post_setup_unwritten(&m.w).err().map(|e| e.to_string());
    // The metal of the program as it is posted.
    let real = Metal::of(&m);
    let (is, what) = match (&real, floor, steel) {
        (None, ..) => (Is::NoBody, "no body".into()),
        (Some(r), Some(z), _) => {
            let off = r.z().map_or(f64::INFINITY, |b| (z - b.0).abs());
            let is = if into_jaws || off > r.known_to() { Is::Wrong } else { Is::Right };
            (is, format!("the vise is {off:.3} mm off"))
        }
        (Some(r), None, Some((low, high))) => {
            let deep = r.depth(low, high);
            let grown = |by: f64| r.depth([low[0] - by, low[1] - by, low[2] - by], [high[0] + by, high[1] + by, high[2] + by]);
            let is = if deep > r.known_to() { Is::Wrong } else if r.known_to() > 0.01 && grown(r.known_to()) > 0.0 { Is::Near } else { Is::Right };
            (is, format!("{deep:.3} mm deep in the metal"))
        }
        (Some(_), None, None) => return None,
    };
    said(is, post.is_none(), what, path.or(post).unwrap_or_default())
}

fn run(seeds: std::ops::Range<u64>) -> Vec<Said> {
    let next = std::sync::atomic::AtomicU64::new(seeds.start);
    let part = || {
        let mut out = Vec::new();
        while let Some(i) = Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).filter(|i| *i < seeds.end) {
            out.extend(ask(i));
        }
        out
    };
    std::thread::scope(|s| {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
        let all: Vec<_> = (0..threads).map(|_| s.spawn(part)).collect();
        all.into_iter().flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

fn judge(seeds: std::ops::Range<u64>) -> usize {
    let all = run(seeds);
    let mut count: BTreeMap<(bool, String, Is, bool), usize> = BTreeMap::new();
    for s in &all {
        println!("{}", s.line);
        *count.entry((s.picked, s.kind.clone(), s.is, s.posts)).or_default() += 1;
    }
    for ((picked, kind, is, posts), n) in &count {
        println!("COUNT {}{kind}: {is:?}, posts {posts}: {n}", if *picked { "own stock picked, " } else { "" });
    }
    // With no body there is nothing to compare: those jobs are in the count above.
    let wrong: Vec<&str> = all.iter().filter(|s| s.posts && s.is == Is::Wrong && !s.picked).map(|s| s.line.as_str()).collect();
    assert!(wrong.is_empty(), "{} of {} post and are wrong:\n{}", wrong.len(), all.len(), wrong.iter().take(12).copied().collect::<Vec<_>>().join("\n"));
    let posted = all.iter().filter(|s| s.posts).count();
    let held = all.iter().filter(|s| !s.posts && s.is == Is::Wrong).count();
    assert!(posted * 10 > all.len() && held * 10 > all.len(), "{posted} posted and {held} held of {}", all.len());
    all.len()
}

#[test]
fn a_chain_posts_only_where_the_metal_says_so() {
    assert!(judge(0..400) > 200);
}

#[test]
#[ignore = "minutes of processor time: run it by hand after a change of the walk"]
fn many_chains_post_only_where_the_metal_says_so() {
    assert!(judge(1_000..7_000) > 3_000);
}
