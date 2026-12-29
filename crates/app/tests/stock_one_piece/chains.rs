//! All chains of up to four setups: each one with a cut or without, with steel, brass or no word, and
//! each one after the first with one of five sources. The hold, the warning and each answer are
//! compared with the rule over that table, and not with the app.
//! Provenance: our own tests.

use std::collections::BTreeSet;

use camcraft_app::commands::piece_material::{give_material, keep_own_stock};
use camcraft_app::commands::{EditOperationParams, History, SetStockMaterial};
use camcraft_app::schema::{Location, SetupDef};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock_one_piece::{Piece, pieces};
use camcraft_app::{model, setup};

use flecs_ecs::core::EntityViewGet;

use super::doc::*;

type M = Option<camcraft_app::tools::WorkMaterial>;

/// Where the stock of a setup comes from, against the setup before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum From {
    /// "Its own stock", picked, in the same hold.
    Own,
    /// The same, and the part is turned over.
    OwnTurned,
    /// "What the setup before leaves behind", picked.
    Taken,
    /// Nobody picked, in the same hold.
    Nobody,
    /// Nobody picked, and the part is turned over.
    NobodyTurned,
}

const SOURCES: [From; 5] = [From::Own, From::OwnTurned, From::Taken, From::Nobody, From::NobodyTurned];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Link {
    cuts: bool,
    says: M,
    from: From,
}

/// Each link; the first setup of a chain has only the first source.
fn links(first: bool) -> Vec<Link> {
    let mut out = Vec::new();
    for from in SOURCES.into_iter().take(if first { 1 } else { SOURCES.len() }) {
        for says in [STEEL, BRASS, None] {
            out.extend([false, true].map(|cuts| Link { cuts, says, from }));
        }
    }
    out
}

/// The setups that hold the post, and those of a warning, by the rule in words: in the piece of the
/// simulation, and in the block that the pages name. A piece that is held has no warning.
fn law(chain: &[Link]) -> (BTreeSet<usize>, BTreeSet<usize>) {
    // In the same hold, with no pick, there must be a cut in the piece before. Else the blank before is not there.
    let pieces = blocks(chain, |from, cut| matches!(from, From::Own | From::OwnTurned) || from == From::Nobody && !cut);
    let pages = blocks(chain, |from, _| matches!(from, From::Own | From::OwnTurned | From::Nobody));
    let (mut held, mut warned) = (BTreeSet::new(), BTreeSet::new());
    for part in pieces.iter().chain(&pages) {
        let Some(reference) = part.clone().find_map(|i| chain[i].says) else { continue };
        let any = part.clone().any(|i| chain[i].cuts && chain[i].says.is_some());
        held.extend(part.clone().filter(|i| chain[*i].cuts && chain[*i].says.is_some_and(|m| m != reference)));
        warned.extend(part.clone().filter(|i| chain[*i].says.is_none() && (chain[*i].cuts || (*i == part.start && any))));
    }
    for part in pieces.iter().filter(|part| held.iter().any(|i| part.contains(i))) {
        warned.retain(|i| !part.contains(i));
    }
    (held, warned)
}

/// The chain in parts: a new one at each setup where `starts` is true, for its source and whether the
/// part before it has a cut.
fn blocks(chain: &[Link], starts: impl Fn(From, bool) -> bool) -> Vec<std::ops::Range<usize>> {
    let (mut out, mut at) = (Vec::new(), 0);
    for i in 1..chain.len() {
        if starts(chain[i].from, chain[at..i].iter().any(|l| l.cuts)) {
            out.push(at..i);
            at = i;
        }
    }
    out.push(at..chain.len());
    out
}

/// The first setup whose own stock takes the hold away, or the warning: for each one that is wrong, the
/// setup where the block of its page starts, and then itself.
fn own_by_the_table(chain: &[Link], on: &[usize]) -> Option<usize> {
    let piece = &chain[on[0]..=on[on.len() - 1]];
    let (held, warned) = law(piece);
    let ends = |at: usize| {
        let mut after = piece.to_vec();
        after[at].from = From::Own;
        let (still, warns) = law(&after);
        still.is_empty() && (!held.is_empty() || warns.is_empty())
    };
    let wrong = if held.is_empty() { &warned } else { &held };
    let start = |at: usize| (1..=at).rev().find(|i| piece[*i].from == From::Nobody).unwrap_or(0);
    wrong.iter().flat_map(|at| [start(*at), *at]).find(|at| *at > 0 && ends(*at)).map(|at| at + on[0])
}

fn number(setup: &str) -> usize {
    setup.trim_start_matches("Setup").parse::<usize>().expect("a number") - 1
}

/// What the app says, in the same form.
fn found(d: &Doc) -> (Vec<Piece>, (BTreeSet<usize>, BTreeSet<usize>)) {
    let all = pieces(&d.w);
    let of = |held: bool| all.iter().filter(|p| p.is_held() == held).flat_map(|p| if held { p.differing() } else { p.silent() }).map(|s| number(&s.setup)).collect();
    let both = (of(true), of(false));
    (all, both)
}

/// Bring the document from one chain to the next one: only what differs is written.
fn write(d: &mut Doc, now: &mut [Option<Link>], chain: &[Link]) {
    let mut turned = false;
    let mut again = false;
    for (i, link) in chain.iter().enumerate() {
        turned ^= matches!(link.from, From::OwnTurned | From::NobodyTurned);
        let was = now[i];
        if !again && was == Some(*link) {
            continue;
        }
        let setup = name(i + 1);
        if was.is_none_or(|w| w.says != link.says) {
            // A pick of the word that is there is refused.
            if let Ok(pick) = SetStockMaterial::of(&d.w, Some(&setup), link.says) {
                d.h.execute(&d.w, pick);
            }
        }
        if was.is_none_or(|w| w.cuts != link.cuts) {
            d.h.execute(&d.w, EditOperationParams::with_suppressed(&d.w, &format!("Op{}", i + 1), !link.cuts).expect("on or off"));
        }
        let e = model::find_by_name(&d.w, &setup).expect("the setup");
        let view = e.entity_view(&d.w);
        let mut def = view.try_get::<&SetupDef>(|s| s.clone()).expect("a setup");
        let pick = match link.from {
            From::Own | From::OwnTurned => Some(StockSource::Own),
            From::Taken => Some(StockSource::FromPrevious),
            From::Nobody | From::NobodyTurned => None,
        };
        def.stock_source = pick.filter(|_| i > 0);
        def.part_alignment = if turned { Some(Location { rot: [1.0, 0.0, 0.0, 0.0], ..Default::default() }) } else { None };
        // A change of the hold here moves the hold of each setup after it.
        again |= was.is_none_or(|w| w.from != link.from);
        view.set(def);
        now[i] = Some(*link);
    }
    // Nothing of the way to the chain can be undone.
    d.h = History::default();
}

/// Press each answer of each piece: it takes the hold or the warning away, and an undo brings it back.
fn answers(d: &mut Doc, all: &[Piece], chain: &[Link]) -> usize {
    let mut pressed = 0;
    for piece in all {
        let on: Vec<usize> = piece.0.iter().map(|s| number(&s.setup)).collect();
        let clean = |d: &Doc, what: &str| {
            let (_, (held, warned)) = found(d);
            assert!(!on.iter().any(|i| held.contains(i)), "{what} on {chain:#?}");
            assert!(piece.is_held() || !on.iter().any(|i| warned.contains(i)), "a warning after {what} on {chain:#?}");
        };
        for m in piece.materials() {
            give_material(&d.w, &mut d.h, piece, m).expect("a material");
            clean(d, m.label());
            d.undo(1);
            pressed += 1;
        }
        assert_eq!(piece.with_own_stock().map(number), own_by_the_table(chain, &on), "{chain:#?}");
        if let Some(own) = piece.with_own_stock() {
            keep_own_stock(&d.w, &mut d.h, piece, own).unwrap_or_else(|e| panic!("{own}: {e}, {chain:#?}"));
            assert_eq!(setup_stock::stored(&d.w, own), Some(StockSource::Own));
            clean(d, "its own stock");
            d.undo(1);
            pressed += 1;
        } else if piece.problem().contains("for each setup that is another piece") {
            let steps = d.h.done_len();
            on.iter().skip(1).for_each(|i| d.own(i + 1));
            clean(d, "an own stock for each");
            d.undo(d.h.done_len() - steps);
            pressed += 1;
        }
        assert!(pieces(&d.w).contains(piece), "the undo");
    }
    pressed
}

/// Setups with a block and a Face each.
fn document(setups: usize) -> Doc {
    let mut d = Doc::blocks(&vec![STEEL; setups]);
    d.part();
    (1..=setups).for_each(|i| d.face(i));
    d
}

/// All chains of two and three setups with the five sources, and each answer. All chains of four setups
/// without the own stock that is turned, and the answers on each 16th of them.
#[test]
fn all_chains_of_up_to_four_setups() {
    let sum = walk(false);
    assert_eq!(sum[0], 6 * (30 + 30 * 30 + 24 * 24 * 24));
    assert!(sum[1] > 1000 && sum[2] > 1000 && sum[3] > 1000, "{sum:?}");
}

/// All chains with all five sources, and each answer pressed on each one.
#[test]
#[ignore = "ten minutes of processor time: run it by hand after a change of the rule"]
fn all_chains_and_all_answers() {
    let sum = walk(true);
    assert_eq!(sum[0], 6 * (30 + 30 * 30 + 30 * 30 * 30));
    assert!(sum[1] > 30_000 && sum[2] > 50_000 && sum[3] > 100_000, "{sum:?}");
}

/// How many chains, how many of them are held, have a warning, and how many answers were pressed.
fn walk(whole: bool) -> [usize; 4] {
    let (first, later) = (links(true), links(false));
    // The first setup and its next one, by thread.
    let heads: Vec<(Link, Link)> = first.iter().flat_map(|a| later.iter().map(move |b| (*a, *b))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
    let run = || {
        let (mut chains, mut held, mut warned, mut pressed) = (0_usize, 0, 0, 0);
        let mut docs: Vec<(Doc, Vec<Option<Link>>)> = (2..=4).map(|n| (document(n), vec![None; n])).collect();
        while let Some((a, b)) = heads.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let mut one = |chain: &[Link]| {
                let (d, now) = &mut docs[chain.len() - 2];
                write(d, now, chain);
                assert_eq!(setup::names(&d.w).len(), chain.len());
                let (all, says) = found(d);
                assert_eq!(says, law(chain), "{chain:#?}");
                chains += 1;
                held += usize::from(!says.0.is_empty());
                warned += usize::from(!says.1.is_empty());
                if whole || chain.len() < 4 || chains.is_multiple_of(16) {
                    pressed += answers(d, &all, chain);
                }
            };
            one(&[*a, *b]);
            for c in &later {
                one(&[*a, *b, *c]);
                if whole || ![b, c].iter().any(|l| l.from == From::OwnTurned) {
                    later.iter().filter(|e| whole || e.from != From::OwnTurned).for_each(|e| one(&[*a, *b, *c, *e]));
                }
            }
        }
        [chains, held, warned, pressed]
    };
    let mut sum = [0; 4];
    std::thread::scope(|s| {
        let all: Vec<_> = (0..threads).map(|_| s.spawn(run)).collect();
        for part in all {
            let part = part.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
            sum.iter_mut().zip(part).for_each(|(a, b)| *a += b);
        }
    });
    println!("chains, held, with a warning, answers: {sum:?}");
    sum
}
