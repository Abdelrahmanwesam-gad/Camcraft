//! #10010: random chains of two to five setups, and a vise or a strap in the last one. The oracle is the
//! metal: the body that `setup_stock::incoming` measures, in a second document that starts where the last
//! other part or the last other machine comes in. The jaws are their drawn height over the vise floor. No
//! number comes from `held_stock`, from the fit or from the check.
//! Provenance: our own tests.

use super::*;
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use std::collections::BTreeMap;

#[path = "behind_clip_jobs.rs"]
mod jobs;
use jobs::{Dice, Does, HIGH, LAST, Link, Made, job, link, metal};

const JAW: f64 = 6.0;
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// The vise is fitted after all cuts.
    After,
    /// It is fitted, and then the first face goes 1 mm deeper.
    Before,
    /// It is fitted under the uncut block, as the program did, and saved.
    Old,
    /// A strap in the air that a cut left.
    StrapInAir,
    /// A strap in the metal.
    StrapInMetal,
}

struct Said {
    line: String,
    kind: String,
    posts: bool,
    wrong: Option<String>,
    right: Option<bool>,
}

/// One job: what the post says, and what the metal says.
fn ask(seed: u64) -> Option<Said> {
    let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let n = 2 + usize::try_from(d.roll(4)).ok()?;
    let mut chain: Vec<Link> = (0..n).map(|i| link(&mut d, i == 0)).collect();
    let last = chain.last_mut()?;
    let turned = !d.one_in(4);
    *last = Link { does: Does::Nothing, picked: (!turned).then_some(false), turned, block: None, other_machine: last.other_machine };
    let way = [Way::After, Way::After, Way::Before, Way::Old, Way::StrapInAir, Way::StrapInMetal][usize::try_from(d.roll(6)).ok()?];
    let deeper = d.one_in(2);
    let mut m = job(&chain)?;
    activate(&m.w, &mut m.h, LAST);
    let mut real = metal(&chain, &m);
    let mut fitted = None;
    let vise = |m: &mut Made| -> Option<f64> {
        let cmd = InsertVise::new(&m.w, &low_vise(JAW), Some(LAST), VisePlacement::FitStockTurned(0.0)).ok()?;
        let z = cmd.location().pos.z;
        m.h.execute(&m.w, cmd);
        Some(z)
    };
    // The steel, and is it right: the vise touches the metal, the strap does not stand in it.
    let steel_is_right = match way {
        Way::After | Way::Before | Way::Old => {
            let mut z = vise(&mut m)?;
            fitted = Some((z, real));
            if way == Way::Before {
                let (i, was) = *m.cuts.first()?;
                let op_name = format!("Op{}", i + 1);
                let mut p = face(was - 1.0);
                if let OpParams::Face { clearance_z, .. } = &mut p {
                    *clearance_z = Height::fixed(80.0);
                }
                m.h.execute(&m.w, EditOperationParams::new(&m.w, &op_name, p).ok()?);
                for (o, _) in camcraft_app::setup::operation_order(&m.w) {
                    if let Ok(g) = GenerateOperation::new(&m.w, &o) {
                        m.h.execute(&m.w, g);
                    }
                }
                m.cuts[0].1 = was - 1.0;
                real = metal(&chain, &m);
            }
            if way == Way::Old {
                let low = setup_stock::carried_origin_stock(&m.w, Some(LAST))?.1.min.z;
                let name = fixture::tagged(&m.w, Some(LAST)).first()?.0.clone();
                let was = pose(&m.w, &name);
                m.h.execute(&m.w, MoveFixture::new(&m.w, &name, at(was.x, was.y, low)).ok()?);
                z = low;
            }
            fitted = fitted.map(|(_, r)| (z, r)).filter(|_| way == Way::After);
            real.map(|r| ((z - r.0).abs() < 0.01, z))
        }
        Way::StrapInAir | Way::StrapInMetal => {
            let raw = setup_stock::carried_origin_stock(&m.w, Some(LAST))?.1;
            let (low, high, _) = real?;
            // The air is under the part or over it: where the uncut block was.
            let z = match way {
                Way::StrapInMetal => low + 1.0,
                _ if low - raw.min.z > 0.9 => low - 0.8,
                _ if raw.max.z - high > 0.9 => high + 0.2,
                _ => return None,
            };
            let strap = cube(Point3::new(28.0, -5.0, z), Point3::new(60.0, 5.0, z + 0.6));
            m.h.execute(&m.w, ImportModel::from_mesh("strap", strap));
            m.h.execute(&m.w, TagFixture::new(&m.w, "strap", Some(LAST)).ok()?);
            Some((way == Way::StrapInAir, z))
        }
    };
    // The cut of the last setup: an outline to 1 mm over the real jaws or 1 mm into them; a hole beside a strap.
    let into_jaws = deeper && matches!(way, Way::After | Way::Before | Way::Old);
    let made = if matches!(way, Way::StrapInAir | Way::StrapInMetal) {
        let high = setup_stock::carried_origin_stock(&m.w, Some(LAST))?.1.max.z;
        let hole = OpParams::Drill {
            break_through: None, break_through_from: Default::default(), clearance_z: Height::fixed(80.0), retract_z: Some(Height::fixed(60.0)),
            top_z: Height::fixed(high), bottom_z: Some(Height::fixed(HIGH + 0.5)), cycle: CycleChoice::Peck, peck: 2.0, dwell: 0.0, feed: 120.0,
            plunge_feed: 120.0, cross: Vec::new(), picks: Default::default(), deep_peck: None,
            holes: vec![Hole { xy: Point2::new(-20.0, 0.0), radius: 2.0, entry_z: high, floor_z: HIGH + 0.5, through: false, stepped: false }],
        };
        CreateOperation::new(&m.w, "Cut", "DR-0400", SrcRef::Stock, hole)
    } else {
        let low = real.map_or(0.0, |r| r.0);
        let mut p = contour(HIGH, low + JAW + if into_jaws { -1.0 } else { 1.0 });
        if let OpParams::Contour { clearance_z, retract_z, .. } = &mut p {
            (*clearance_z, *retract_z) = (Height::fixed(80.0), Height::fixed(70.0));
        }
        CreateOperation::new(&m.w, "Cut", TOOL, part(), p)
    };
    m.h.execute(&m.w, made.ok()?);
    let path = GenerateOperation::new(&m.w, "Cut").map(|g| m.h.execute(&m.w, g)).err().map(|e| e.to_string());
    let post = posting::post_setup_unwritten(&m.w).err().map(|e| e.to_string());
    let posts = post.is_none();
    let right = steel_is_right.map(|(ok, _)| ok && !into_jaws);
    let mut wrong = None;
    if posts && right != Some(true) {
        wrong = Some("posts, and the metal says no".to_owned());
    }
    if let Some((z, was)) = fitted && was.is_some_and(|w| (w.0 - z).abs() > 0.01) {
        wrong = Some(format!("fitted at Z {z}, the metal starts at Z {:?}", was.map(|w| w.0)));
    }
    let kinds: Vec<String> = chain.iter().map(Link::kind).collect();
    let why = path.or(post).map(|w| w.chars().take(170).collect::<String>().replace('\n', " ")).unwrap_or_default();
    let line = format!("JOB {seed} | {way:?}{} | {} | right {right:?} | posts {posts} | steel {steel_is_right:?} metal {real:?} | {why}", if into_jaws { " into the jaws" } else { "" }, kinds.join(" > "));
    Some(Said { line, kind: format!("{way:?}{}", if into_jaws { " into the jaws" } else { "" }), posts, wrong, right })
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
    let mut count: BTreeMap<(String, Option<bool>, bool), usize> = BTreeMap::new();
    for s in &all {
        println!("{}", s.line);
        *count.entry((s.kind.clone(), s.right, s.posts)).or_default() += 1;
    }
    for ((kind, right, posts), n) in &count {
        println!("COUNT {kind}: right by the metal {right:?}, posts {posts}: {n}");
    }
    let wrong: Vec<String> = all.iter().filter_map(|s| s.wrong.as_ref().map(|w| format!("{w}: {}", s.line))).collect();
    assert!(wrong.is_empty(), "{} of {}:\n{}", wrong.len(), all.len(), wrong.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
    let posted = all.iter().filter(|s| s.posts).count();
    let held = all.iter().filter(|s| !s.posts && s.right == Some(false)).count();
    assert!(posted * 10 > all.len() && held * 10 > all.len(), "{posted} posted and {held} held of {}", all.len());
    all.len()
}

#[test]
fn a_chain_posts_only_where_the_metal_says_so() {
    assert!(judge(0..400) > 200);
}

/// Two right jobs with a lower block in the setup between. A scan of the real body alone spends its whole budget
/// there, and the post was held as "not judged". The block of the rest chain is clear, and it holds that body.
#[test]
fn a_fixture_that_is_clear_of_the_larger_body_needs_no_second_scan() {
    for seed in [5473, 4925] {
        let said = ask(seed).expect("a job");
        assert!(said.right == Some(true) && said.posts, "{}", said.line);
    }
}

#[test]
#[ignore = "minutes of processor time: run it by hand after a change of the walk"]
fn many_chains_post_only_where_the_metal_says_so() {
    assert!(judge(1_000..7_000) > 3_000);
}
