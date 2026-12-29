//! The answers of the user to a piece whose setups do not say one material.
//! Provenance: our own tests.

use camcraft_app::commands::SetStockMaterial;
use camcraft_app::commands::piece_material::{give_material, keep_own_stock};
use camcraft_app::stock_one_piece::{Piece, pieces, problems};
use camcraft_app::{setup, stock_material};

use super::doc::*;
use super::held::{held, one, pair};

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
