//! The law, one condition after the other, and the answers of the user.
//! Provenance: our own tests.

use camcraft_app::commands::piece_material::{give_material, keep_own_stock};
use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, SetOperationSetup, SetStockMaterial};
use camcraft_app::commands::operation::ReorderSetup;
use camcraft_app::operation::{KindInfo, SrcRef, seed_params};
use camcraft_app::stock_one_piece::{Piece, pieces, problems};
use camcraft_app::tools::catalog;
use camcraft_app::{setup, stock_material};

use super::doc::*;
use super::oracle;

/// Steel in Setup1; Setup2 has brass, takes the stock over and has a Face.
fn pair() -> Doc {
    let mut d = Doc::blocks(&[STEEL, BRASS]);
    d.takes(2);
    d.face(2);
    d
}

fn held(d: &Doc) -> bool {
    let held = !problems(&d.w).is_empty();
    assert_eq!(held, !oracle::pairs(d).is_empty(), "{:?}, {:?}", problems(&d.w), oracle::pairs(d));
    held
}

fn one(d: &Doc) -> Piece {
    let mut found = pieces(&d.w);
    assert!(found.len() == 1 && found[0].is_held(), "{found:?}");
    found.remove(0)
}

#[test]
fn each_condition_of_the_law_is_needed() {
    let mut d = pair();
    assert!(held(&d));
    d.suppress(2, true);
    assert!(!held(&d), "the cut is suppressed");
    d.suppress(2, false);
    d.own(2);
    assert!(!held(&d), "Setup2 has its own stock");
    d.undo(1);
    d.material(2, STEEL);
    assert!(!held(&d), "the same material");
    d.material(2, None);
    assert!(!held(&d), "Setup2 states none, and the document none");
    d.document(BRASS);
    assert!(held(&d), "the document says brass for Setup2");
    d.document(STEEL);
    assert!(!held(&d), "the same by the stock and by the document");
    d.material(2, BRASS);
    d.document(None);
    d.material(1, None);
    assert!(!held(&d), "Setup1 states none");
    d.document(STEEL);
    assert!(held(&d), "the document says steel for Setup1");
    d.delete_stock(1);
    assert!(!held(&d), "Setup1 has no block");
    let mut d = pair();
    d.delete_setup(1);
    assert!(!held(&d), "Setup1 is gone");
}

/// The block of a chain is the one of its first setup, and it does not matter that the one between cuts.
#[test]
fn a_chain_reads_the_block_that_it_really_is() {
    for between_cuts in [false, true] {
        let mut d = Doc::blocks(&[STEEL, STEEL, BRASS]);
        d.takes(2);
        d.takes(3);
        d.face(3);
        if between_cuts {
            d.face(2);
        }
        assert!(held(&d));
        assert_eq!(one(&d).facts(), "Setup3 cuts what Setup1 leaves behind");
        // Setup2 is another piece now, and Setup3 cuts that one.
        d.block(2, 30.0);
        d.own(2);
        d.material(2, BRASS);
        assert!(!held(&d), "Setup3 cuts the brass of Setup2");
        d.material(3, STEEL);
        assert_eq!(one(&d).facts(), "Setup3 cuts what Setup2 leaves behind");
    }
    // Setup1 cuts, and Setup2 has its own stock and no cut. Setup3 takes what Setup2 leaves behind:
    // that is the brass of Setup2, as the pages say.
    let mut d = Doc::blocks(&[STEEL, BRASS, BRASS]);
    d.takes(3);
    d.face(1);
    d.face(3);
    assert!(!held(&d));
    d.material(3, STEEL);
    assert!(held(&d));
    assert_eq!(one(&d).facts(), "Setup3 cuts what Setup2 leaves behind");
}

#[test]
fn the_order_of_the_program_counts() {
    let mut d = Doc::blocks(&[STEEL, BRASS, BRASS]);
    d.takes(3);
    d.face(3);
    assert!(!held(&d), "Setup3 takes the brass of Setup2");
    // `main` keeps a setup beside the one whose stock it takes.
    assert!(ReorderSetup::new(&d.w, "Setup2", 0).is_err());
    let mut d = Doc::blocks(&[STEEL, BRASS, BRASS]);
    d.takes(3);
    d.face(3);
    d.takes(2);
    assert_eq!(one(&d).facts(), "Setup3 cuts what Setup1 leaves behind");
    d.delete_setup(1);
    assert!(!held(&d), "Setup2 is the first one now, and has brass");
}

/// A probe takes no material away.
#[test]
fn a_probe_is_no_cut() {
    let mut d = pair();
    let probe = catalog().into_iter().find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Probe).expect("a probe");
    d.h.execute(&d.w, AddTool::new(&d.w, "P", probe.1).expect("tool"));
    let kind = KindInfo::ALL.iter().position(|k| k.label == "Probe").expect("a probe kind");
    d.on(2);
    d.suppress(2, true);
    d.h.execute(&d.w, CreateOperation::new(&d.w, "Touch", "P", SrcRef::Stock, seed_params(kind)).expect("a probe operation"));
    assert!(!held(&d));
    d.suppress(2, false);
    assert!(held(&d));
}

/// Jobs that `main` posts right and that stay quiet.
#[test]
fn normal_jobs_are_not_held() {
    let mut d = Doc::blocks(&[BRASS]);
    d.face(1);
    d.document(STEEL);
    assert!(!held(&d) && d.posts().is_ok(), "one setup");
    let mut d = Doc::blocks(&[STEEL, BRASS]);
    d.face(1);
    d.face(2);
    assert!(!held(&d) && d.posts().is_ok(), "two setups with their own stocks");
    let mut d = Doc::blocks(&[STEEL, None]);
    d.takes(2);
    d.face(2);
    assert!(!held(&d) && d.posts().is_ok(), "it takes over and states no material: a warning, no hold");
    d.document(STEEL);
    assert!(!held(&d) && d.posts().is_ok(), "the same material by the document");
    let mut d = Doc::blocks(&[STEEL]);
    d.setup(None);
    d.takes(2);
    d.face(2);
    assert!(!held(&d) && d.posts().is_ok(), "it has no stock of its own, and no material");
}

#[test]
fn the_words_name_the_setups_the_materials_and_each_way_out() {
    let mut d = pair();
    let piece = one(&d);
    assert_eq!(piece.title(), "One piece, two materials: Setup1 says Mild steel, Setup2 says Brass");
    assert_eq!(piece.facts(), "Setup2 cuts what Setup1 leaves behind");
    assert_eq!(piece.note("Setup2").as_deref(), Some("Setup1 says Mild steel for the same piece. The post waits until the two agree."));
    assert_eq!(piece.note("Setup1").as_deref(), Some("Setup2 says Brass for the same piece. The post waits until the two agree."));
    assert_eq!(piece.note("Setup3"), None);
    assert_eq!(
        problems(&d.w),
        ["one piece, two materials: Setup1 says Mild steel, Setup2 says Brass, and Setup2 cuts what Setup1 leaves behind - \
          state Mild steel on the stock of Setup2, or state Brass on the stock of Setup1, or let Setup2 start from its own stock if it is another piece"]
    );
    // The document speaks for Setup2.
    d.material(2, None);
    d.document(BRASS);
    assert_eq!(one(&d).title(), "One piece, two materials: Setup1 says Mild steel, Setup2 says Brass (document)");
    // Three setups, two of them with brass; the third one does not cut.
    let mut d = Doc::blocks(&[STEEL, BRASS, BRASS]);
    d.takes(2);
    d.takes(3);
    d.face(2);
    let piece = one(&d);
    assert_eq!(piece.title(), "One piece, two materials: Setup1 says Mild steel, Setup2 and Setup3 say Brass");
    assert_eq!((piece.facts().as_str(), piece.note("Setup3")), ("Setup2 cuts what Setup1 leaves behind", None));
    d.material(3, Some(camcraft_app::tools::WorkMaterial::Copper));
    d.face(3);
    let piece = one(&d);
    assert_eq!(piece.title(), "One piece, three materials: Setup1 says Mild steel, Setup2 says Brass, Setup3 says Copper (C11000)");
    assert_eq!(piece.note("Setup1").as_deref(), Some("Setup2 says Brass, Setup3 says Copper (C11000) for the same piece. The post waits until they agree."));
}

/// Setup2 has no stock of its own, so it reads the document, and a pick there is refused. Each answer
/// that is offered works: steel goes on the block, and brass goes to the document.
#[test]
fn a_setup_without_a_stock_gets_each_answer_that_works() {
    let job = || {
        let mut d = Doc::blocks(&[BRASS]);
        d.document(STEEL);
        d.setup(None);
        d.takes(2);
        d.face(2);
        assert!(held(&d));
        d
    };
    let (brass, steel) = (BRASS.expect("brass"), STEEL.expect("steel"));
    let mut d = job();
    let line = problems(&d.w).remove(0);
    assert!(line.contains(" - state Brass for the document (Setup2 has no stock of its own), or state Mild steel on the stock of Setup1"), "{line}");
    assert!(!line.contains("its own stock if it is"), "{line}");
    assert!(SetStockMaterial::of(&d.w, Some("Setup2"), BRASS).is_err());
    let piece = one(&d);
    assert!(piece.can_be(brass) && piece.can_be(steel) && piece.with_own_stock().is_none());
    assert!(keep_own_stock(&d.w, &mut d.h, &piece, "Setup2").is_err());
    let before = d.text();
    give_material(&d.w, &mut d.h, &piece, steel).expect("steel");
    assert_eq!((says(&d, 1), camcraft_app::cutting::material_of(&d.w)), (STEEL, STEEL));
    assert!(!held(&d) && d.posts().is_ok());
    d.undo(1);
    assert_eq!(d.text(), before);
    let by_hand = {
        let mut d = Doc::open(&before);
        d.document(BRASS);
        d.text()
    };
    let steps = d.h.done_len();
    let piece = one(&d);
    give_material(&d.w, &mut d.h, &piece, brass).expect("brass");
    assert_eq!((says(&d, 1), camcraft_app::cutting::material_of(&d.w), d.h.done_len()), (BRASS, BRASS, steps + 1));
    assert_eq!(d.text(), by_hand);
    assert!(!held(&d) && d.posts().is_ok());

    // Setup3 beside the piece cuts in the steel of the document: no answer changes that one.
    let mut d = job();
    d.setup(None);
    d.stock(3);
    d.face(3);
    let (piece, line) = (one(&d), problems(&d.w).remove(0));
    assert!(!piece.can_be(brass) && piece.can_be(steel));
    assert!(line.contains(" - set a stock for Setup2 and state Brass on it, or state Mild steel on the stock of Setup1"), "{line}");
    let text = d.text();
    assert!(give_material(&d.w, &mut d.h, &piece, brass).is_err());
    assert_eq!(d.text(), text);
    d.suppress(3, true);
    assert!(one(&d).can_be(brass), "Setup3 has no cut now");
    d.suppress(3, false);
    d.material(3, STEEL);
    assert!(one(&d).can_be(brass), "Setup3 has its own steel now");
}

fn one_or_none(d: &Doc) -> Option<Piece> {
    pieces(&d.w).into_iter().next()
}

/// Only one of the two states a material: the post is the one of `main`, and a warning says it.
#[test]
fn a_setup_with_no_material_is_a_warning_and_no_hold() {
    let mut d = Doc::blocks(&[STEEL, None]);
    d.takes(2);
    d.face(2);
    assert!(!held(&d));
    let piece = one_or_none(&d).expect("a piece");
    assert_eq!(piece.title(), "Setup2 states no material. Setup1 says Mild steel for the same piece");
    assert_eq!(piece.facts(), "Setup2 runs the general speeds and feeds of its tools");
    let lines = camcraft_app::stock_one_piece::texts(&d.w, None);
    assert_eq!(
        lines,
        ["Op2: Setup2 states no material. Setup1 says Mild steel for the same piece. Setup2 runs the general speeds and feeds of its tools - \
          state Mild steel on the stock of Setup2, or let Setup2 start from its own stock if it is another piece"]
    );
    let posted = camcraft_app::posting::post_setup_unwritten(&d.generated().w).expect("the post");
    assert_eq!((super::doc::words(&posted.program), posted.warnings.contains(&lines[0])), ("S4000 F300. F1200.".to_owned(), true), "{:?}", posted.warnings);
    // The two answers.
    let before = d.text();
    give_material(&d.w, &mut d.h, &piece, STEEL.expect("steel")).expect("steel");
    assert_eq!((says(&d, 2), one_or_none(&d)), (STEEL, None));
    d.undo(1);
    assert_eq!(d.text(), before);
    let piece = one_or_none(&d).expect("a piece");
    keep_own_stock(&d.w, &mut d.h, &piece, "Setup2").expect("its own stock");
    assert_eq!(one_or_none(&d), None);
    d.undo(1);
    // The other way round: the setup of the block states none, and it cuts.
    let mut d = Doc::blocks(&[None, STEEL]);
    d.takes(2);
    d.face(2);
    assert_eq!(one_or_none(&d), None, "Setup1 runs no speed");
    d.face(1);
    assert!(!held(&d));
    let piece = one_or_none(&d).expect("a piece");
    assert_eq!(piece.title(), "Setup1 states no material. Setup2 says Mild steel for the same piece");
    assert_eq!(piece.with_own_stock(), None);
    // The document speaks for each setup.
    d.document(STEEL);
    assert_eq!(one_or_none(&d), None);
    // A setup without a stock has no place for the word.
    let mut d = Doc::blocks(&[STEEL]);
    d.setup(None);
    d.takes(2);
    d.face(2);
    let piece = one_or_none(&d).expect("a piece");
    assert!(!piece.can_be(STEEL.expect("steel")) && piece.problem().contains("set a stock for Setup2 and state Mild steel on it"), "{}", piece.problem());
}

fn says(d: &Doc, setup: usize) -> Option<camcraft_app::tools::WorkMaterial> {
    stock_material::of_setup(&d.w, Some(&name(setup)))
}

/// One material for each stock of the piece, by name: one undo step, and the active setup stays.
/// The numbers are those of the pick of `main` on each stock.
#[test]
fn one_answer_is_one_step_on_each_stock_of_the_piece() {
    for (m, other) in [(STEEL, BRASS), (BRASS, STEEL)] {
        let mut d = Doc::blocks(&[STEEL, BRASS, BRASS]);
        d.takes(2);
        d.takes(3);
        for i in 1..=3 {
            d.face(i);
        }
        let by_hand = {
            let mut d = Doc::open(&d.text());
            for i in 1..=3 {
                d.material(i, m);
            }
            d.on(3);
            d.text()
        };
        d.on(3);
        let (before, steps) = (d.text(), d.h.done_len());
        let piece = one(&d);
        give_material(&d.w, &mut d.h, &piece, m.expect("one")).expect("the answer");
        assert_eq!((says(&d, 1), says(&d, 2), says(&d, 3)), (m, m, m), "not {other:?}");
        assert_eq!((d.h.done_len(), setup::active(&d.w)), (steps + 1, Some(name(3))));
        assert_eq!(d.text(), by_hand);
        assert!(!held(&d) && d.posts().is_ok());
        let after = d.text();
        d.undo(1);
        assert_eq!(d.text(), before);
        assert!(held(&d), "the undo asks again");
        assert!(d.h.redo(&d.w));
        assert_eq!(d.text(), after);
    }
}

/// Two parts of one size, steel and brass, the second one turned, and nobody picked a source: `main`
/// takes the block over. The third answer is the own stock, and each setup posts as on `main`.
#[test]
fn a_second_part_gets_its_own_stock() {
    let jobs = super::jobs::all();
    let job = |name: &str| jobs.iter().find(|(n, _)| n == name).map(|(_, d)| Doc::open(&d.text())).expect("the job");
    let mut d = job("two parts, the second one turned");
    assert!(held(&d));
    assert_eq!(camcraft_app::setup_stock::stored(&d.w, "Setup2"), None);
    // The row and the page say the same.
    assert_eq!(camcraft_app::setup_stock::describe(&d.w, "Setup2").as_deref(), Some("What Setup1 leaves behind"));
    assert_eq!(one(&d).facts(), "Setup2 cuts what Setup1 leaves behind");
    let before = d.text();
    let piece = one(&d);
    keep_own_stock(&d.w, &mut d.h, &piece, "Setup2").expect("the answer");
    assert!(!held(&d));
    let main = include_str!("jobs_on_main.txt").lines().find_map(|l| l.strip_prefix("two parts, the second one turned, its own stock | ")).expect("the line of main");
    assert_eq!(d.posts().expect("the post"), main);
    d.undo(1);
    assert_eq!(d.text(), before);
}

/// What another hand does between the drawing and the click.
type Change = (&'static str, fn(&mut Doc));

/// The user answers what he saw. When that changed, nothing is written.
#[test]
fn an_answer_to_an_older_reading_writes_nothing() {
    let changes: [Change; 7] = [
        ("another material", |d| d.material(2, Some(camcraft_app::tools::WorkMaterial::Copper))),
        ("the document speaks", |d| {
            d.document(BRASS);
            d.material(2, None);
        }),
        ("a third setup on the piece", |d| {
            d.setup(Some(2));
            d.takes(3);
        }),
        ("its own stock", |d| d.own(2)),
        ("another stock", |d| {
            d.delete_stock(1);
            d.stock(1);
            d.material(1, STEEL);
        }),
        ("no cut", |d| d.suppress(2, true)),
        ("the first setup is gone", |d| d.delete_setup(1)),
    ];
    for (what, change) in changes {
        let mut d = pair();
        let seen = one(&d);
        change(&mut d);
        let text = d.text();
        let brass = give_material(&d.w, &mut d.h, &seen, BRASS.expect("brass")).err().unwrap_or_else(|| panic!("{what}")).to_string();
        let own = keep_own_stock(&d.w, &mut d.h, &seen, "Setup2").err().unwrap_or_else(|| panic!("{what}")).to_string();
        assert!(brass.contains("changed before the click. Nothing was written") && own == brass, "{what}: {brass}");
        assert_eq!(d.text(), text, "{what}");
    }
}

/// `SetStockMaterial` by a name does what it does for the active setup.
#[test]
fn the_pick_by_name_is_the_pick_on_the_page() {
    let mut d = pair();
    d.on(2);
    let named = SetStockMaterial::of(&d.w, Some("Setup1"), BRASS).expect("by name");
    d.h.execute(&d.w, named);
    assert_eq!((says(&d, 1), setup::active(&d.w)), (BRASS, Some(name(2))));
    let by_name = d.text();
    d.undo(1);
    d.material(1, BRASS);
    d.on(2);
    assert_eq!(d.text(), by_name);
}

/// The hold is a comparison of the document as it is: the same after a save, an undo and a move of an operation.
#[test]
fn nothing_is_kept_beside_the_document() {
    let mut d = pair();
    let text = d.text();
    assert!(!text.contains("one_piece") && !text.contains("confirmed"));
    let line = problems(&d.w);
    d.reopen();
    assert_eq!((problems(&d.w), d.text()), (line.clone(), text));
    d.h.execute(&d.w, SetOperationSetup::new(&d.w, "Op2", Some("Setup1")).expect("move"));
    assert!(!held(&d), "Setup2 has no cut");
    d.undo(1);
    assert_eq!(problems(&d.w), line);
    d.h.execute(&d.w, CreateSetup::new(&d.w, Some("Copy"), Some("Setup2")).expect("a copy"));
    assert_eq!(problems(&d.w), line, "a copy without a cut");
}
