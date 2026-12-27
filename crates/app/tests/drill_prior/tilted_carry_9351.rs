//! #9351: the holder beside a stock that went through a turn of 10 degrees. The
//! highest edge of the block stands between two columns of the grid, and a
//! holder just under that edge goes through it. The cutter is in air.
//!
//! Provenance: our own synthetic fixture (a 100 x 40 x 30 block); no vendor
//! material.
//!
//! Gate map (#9351): covers sim::stock_sim (carry_cover), app::rest (across,
//! the batch grid), app::operation (carried_stock), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{AlignPartToSetup, CreatePatternFolder};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::rest;
use camcraft_app::schema::PatternKind;

use super::declared_over_9073::{Doc, disc_at};

/// The part turns about the middle of its model, Z3.
const MIDDLE: f64 = 3.0;
const TURN: f64 = 10.0;

/// The highest edge of the block after the turn: its Y and its Z.
fn edge() -> (f64, f64) {
    let (s, c) = f64::to_radians(TURN).sin_cos();
    (20.0 * c - (30.0 - MIDDLE) * s, MIDDLE + 20.0 * s + (30.0 - MIDDLE) * c)
}

/// The disc beside the edge, with its holder `under` the edge at the last
/// level. `ahead`: an operation of Setup2 before it, away from the edge.
/// `folder`: the disc is in a pattern folder, and copy 2 is beside the edge too.
/// Setup1 has a cut then, so that each copy is read with its own stock (#9212).
fn beside(under: f64, ahead: bool, folder: bool) -> Doc {
    let (y, z) = edge();
    let mut d = Doc::new(30.0, None);
    if folder {
        d.activate("Setup1");
        let mut room = disc_at(-30.0, -8.0);
        if let OpParams::Circular { top_z, bottom_z, retract_z, .. } = &mut room {
            (*top_z, *bottom_z, *retract_z) = (Height::fixed(30.0), Height::fixed(28.0), Some(Height::fixed(40.0)));
        }
        d.add("Room", "Mill", SrcRef::Stock, room);
        d.activate("Setup2");
    }
    let w = &d.world;
    d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [TURN, 0.0, 0.0]).expect("turn"));
    // The holder starts 12 mm over the tip and reaches 10 mm from the axis, and
    // the path has a radius of 3 mm: the holder comes 2 mm over the edge.
    let tip = z - under - 12.0;
    let at = |x: f64, y: f64, tip: f64| {
        let mut p = disc_at(x, y);
        if let OpParams::Circular { clearance_z, retract_z, top_z, bottom_z, .. } = &mut p {
            (*clearance_z, *retract_z) = (Height::fixed(60.0), Some(Height::fixed(50.0)));
            (*top_z, *bottom_z) = (Height::fixed(tip + 1.0), Height::fixed(tip));
        }
        p
    };
    if ahead {
        d.add("Ahead", "Mill", SrcRef::Stock, at(0.0, y + 40.0, z));
    }
    d.add("Disc", "Short", SrcRef::Stock, at(0.0, y + 11.0, tip));
    if folder {
        let w = &d.world;
        let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 20.0 };
        d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Disc".to_owned()]).expect("folder"));
        d.generate("Disc");
    }
    d
}

fn verdict(d: &Doc) -> (bool, Result<(), String>) {
    let (feed, _, posted) = d.verdict();
    (feed, posted)
}

/// An operation ahead, and a pattern folder.
const ROWS: [(bool, bool); 3] = [(false, false), (true, false), (false, true)];

#[test]
fn a_holder_just_under_the_edge_of_a_tilted_stock_holds_the_post() {
    let mut bad = Vec::new();
    for (ahead, folder) in ROWS {
        for under in [0.01, 0.03] {
            let (feed, posted) = verdict(&beside(under, ahead, folder));
            if !feed || posted.is_ok() {
                bad.push(format!("{under} mm under the edge, an operation ahead {ahead}, a folder {folder}: named {feed}, {posted:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The control: a holder 1 mm over the edge is in air.
#[test]
fn a_holder_over_the_edge_of_a_tilted_stock_posts() {
    for (ahead, folder) in ROWS {
        let (feed, posted) = verdict(&beside(-1.0, ahead, folder));
        assert!(!feed && posted.is_ok(), "an operation ahead {ahead}, a folder {folder}: named {feed}, {posted:?}");
    }
}

/// The grid of the program ahead, for one place and for each copy of a folder,
/// holds the edge too.
#[test]
fn the_grid_of_the_program_ahead_reaches_the_edge() {
    let (_, z) = edge();
    for (ahead, folder) in ROWS {
        let d = beside(-1.0, ahead, folder);
        let plan = rest::prior_plan(&d.world, "Disc", Some("Setup2"), 3.0).expect("a plan").expect("a carried stock");
        let grid = plan.simulate().expect("a grid");
        let top = (0..grid.nx * grid.ny).map(|k| grid.top_at(k)).filter(|t| t.is_finite()).fold(f64::NEG_INFINITY, f64::max);
        assert!((z..z + 1.0).contains(&top), "an operation ahead {ahead}, a folder {folder}: the grid is {top} high, the edge {z}");
    }
}
