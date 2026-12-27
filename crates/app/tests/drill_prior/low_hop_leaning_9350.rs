//! #9350: the low hop of #9001 along a stock that does not stand square to the tool. Its widest line is lower than its top and
//! can be between two of the slices that its outline is joined from, so a holder under that line went through metal and posted.
//! Provenance: our own synthetic fixtures; the job of the issue.

use camcraft_app::schema::Location;

use super::*;

/// Setup1 is active, with `shape` as its own stock, turned about X and moved so that its widest line is at Z26: the holder
/// starts at Z24, 2 mm under it.
fn leaning(shape: StockShape, about_x: f64, middle: Point3) -> Doc {
    let (s, c) = (about_x.to_radians() * 0.5).sin_cos();
    let mut d = Doc::carrying(None, shape, Location { pos: middle, rot: [s, 0.0, 0.0, c] });
    d.activate("Setup1");
    d
}

/// The square bar of the issue, on its edge.
fn on_edge() -> Doc {
    let half = 30.0 * std::f64::consts::SQRT_2;
    // The stock's own origin is the middle of its bottom.
    leaning(full(100.0, 60.0, 60.0), 45.0, Point3::new(0.0, half * 0.5, 26.0 - half * 0.5))
}

/// Over each stock here: a first rapid under the top has its own finding.
const OVER: f64 = 200.0;

fn refused(what: &str, mut d: Doc, holes: [Hole; 2]) {
    is_refused(what, hop_from(&mut d, holes, OVER));
}

fn posts(what: &str, mut d: Doc, holes: [Hole; 2]) {
    let (warns, _, posted) = hop_from(&mut d, holes, OVER);
    assert_eq!(warns, vec![], "{what}");
    assert!(posted.is_ok(), "{what}: {posted:?}");
}

/// Along the front of a stock that ends at Y`edge`: the holder is `deep` mm in it.
fn along(edge: f64, deep: f64) -> [Hole; 2] {
    [(-61.0, edge + 10.0 - deep), (61.0, edge + 10.0 - deep)]
}

const EDGE: f64 = 30.0 * std::f64::consts::SQRT_2;

#[test]
fn a_holder_in_a_block_on_its_edge_holds_the_post() {
    for deep in [0.1, 1.0, 2.5, 3.0] {
        refused(&format!("own stock, {deep}"), on_edge(), along(EDGE, deep));
    }
    posts("0.3 mm clear", on_edge(), along(EDGE, -0.3));
}

/// Setup2 takes the block and no operation cut it.
#[test]
fn a_leaning_block_from_an_earlier_setup_is_read_in_the_same_way() {
    let taken = || {
        let mut d = on_edge();
        d.activate("Setup2");
        d
    };
    for deep in [0.1, 2.5] {
        refused(&format!("{deep}"), taken(), along(EDGE, deep));
    }
    posts("0.3 mm clear", taken(), along(EDGE, -0.3));
}

/// A round of 100 mm length that lies along X. A corner of its mesh is at the front, so the mesh and the true round end there.
#[test]
fn a_holder_in_a_round_that_lies_holds_the_post() {
    for r in [20.0, 150.0] {
        let lying = || {
            // Its own Z is along X, and its own X is along Y.
            let at = Location { pos: Point3::new(-50.0, 0.0, 26.0), rot: [0.5; 4] };
            let mut d = Doc::carrying(None, StockShape::Cylinder { diameter: 2.0 * r, height: 100.0 }, at);
            d.activate("Setup1");
            d
        };
        for deep in [0.1, 0.5] {
            refused(&format!("radius {r}, {deep}"), lying(), along(r, deep));
        }
        posts(&format!("radius {r}, 0.3 mm clear"), lying(), along(r, -0.3));
    }
}

/// An operation ahead gives a grid of what stands: it answers in place of the outline.
#[test]
fn an_operation_ahead_hides_no_strike_in_a_leaning_block() {
    let cut = || {
        let mut d = on_edge();
        let mut far = super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, width, clearance_z, top_z, bottom_z, .. } = &mut far {
            (*a, *b, *width) = (Point2::new(-20.0, 0.0), Point2::new(20.0, 0.0), 8.0);
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(OVER), Height::fixed(69.0), Height::fixed(66.0));
        }
        d.add("Ahead", "Mill", SrcRef::Stock, far);
        d
    };
    for deep in [0.1, 2.5] {
        refused(&format!("{deep}"), cut(), along(EDGE, deep));
    }
    posts("0.3 mm clear", cut(), along(EDGE, -0.3));
}

#[test]
fn an_upright_block_reads_as_before() {
    let upright = || leaning(full(100.0, 60.0, 30.0), 0.0, Point3::ZERO);
    refused("0.1 mm in it", upright(), along(30.0, 0.1));
    posts("0.1 mm clear", upright(), along(30.0, -0.1));
}
