//! #8946: `Approach::retract_links` gives the links of before. The
//! application asks for it where the plan with the links over the carried
//! stock is refused, so an operation that was made is still made. With it
//! after the first cut no rapid of a 2D Pocket, a Circular or a Trochoidal 2D
//! Adaptive ends between the retract plane and the clearance plane: each
//! link, and each dive's rapid stop, is where it was.
//!
//! Gate map: covers camcraft_motion::machining2d (start_plane, descent_dive,
//! adaptive_troch).
//!
//! Provenance: our own outlines; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{CircularParams, PassStart, PocketParams, PocketStrategy, adaptive_trochoidal, circular, pocket};

const TOP: f64 = 25.0;
const RETRACT: f64 = 27.0;
/// The stock stands 5 mm over the retract plane.
const CARRIED: f64 = 32.0;
const CLEARANCE: f64 = 40.0;

fn area(loops: &[&[(f64, f64)]]) -> Region {
    let ring = |p: &&[(f64, f64)]| Loop::new(p.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("ring");
    Region::new(loops.iter().map(ring).collect()).expect("area")
}

/// A 36 x 30 rectangle round a 10 x 10 island.
fn holed() -> Region {
    area(&[&[(-18.0, -15.0), (18.0, -15.0), (18.0, 15.0), (-18.0, 15.0)], &[(-5.0, -5.0), (-5.0, 5.0), (5.0, 5.0), (5.0, -5.0)]])
}

fn params(strategy: PocketStrategy, entry: Entry3D, retract_links: bool) -> PocketParams {
    let mut links = Links { level: Link::Retract, pass: Link::Retract, transition: None, ..Links::PLANAR };
    links.approach.center_cutting = true;
    links.approach.plunge_height = 1.0;
    links.approach.material_top = Some(CARRIED);
    links.approach.retract_links = retract_links;
    PocketParams {
        blend_radius: None,
        links,
        tool_diameter: 4.0,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: CLEARANCE,
        retract_z: Some(RETRACT),
        top_z: TOP,
        bottom_z: 15.0,
        stepdown: 5.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy,
        entry,
        helix_radius: 1.0,
        optimal_load: 0.4,
        blend_turns: false,
    }
}

fn circle(p: &PocketParams) -> CircularParams {
    CircularParams {
        center: Point2::new(0.0, 0.0),
        radius: 16.232,
        bottom_z: p.bottom_z,
        top_z: p.top_z,
        tool_diameter: p.tool_diameter,
        stock_to_leave: 0.0,
        stepover: p.stepover,
        stepdown: p.stepdown,
        clearance_z: p.clearance_z,
        retract_z: p.retract_z,
        feed: p.feed,
        plunge_feed: p.plunge_feed,
        climb: true,
        vault: false,
        pass_start: PassStart::Auto,
        entry: p.entry,
        helix_radius: p.helix_radius,
        links: p.links,
    }
}

/// The heights between the retract plane and the clearance plane that a
/// rapid of `path` ends on after its first cut (the first descent comes from
/// the clearance plane, down through the carried stock), and the lowest
/// rapid with a run in XY.
fn planes(path: &Toolpath) -> (Vec<f64>, f64) {
    let after = path.moves.iter().skip_while(|m| m.kind == MoveKind::Rapid).filter(|m| m.kind == MoveKind::Rapid);
    let mut between: Vec<f64> = after.map(|m| m.to.z).filter(|z| *z > RETRACT + 1e-9 && *z < CLEARANCE - 1e-9).collect();
    between.sort_by(f64::total_cmp);
    between.dedup();
    let sideways = |m: &&camcraft_motion::cl::Move| m.kind == MoveKind::Rapid && (m.from.x != m.to.x || m.from.y != m.to.y);
    (between, path.moves.iter().filter(sideways).map(|m| m.from.z.min(m.to.z)).fold(f64::INFINITY, f64::min))
}

/// Each kind: over the stock without the switch, on the retract plane
/// with it.
#[test]
fn the_links_of_before_are_on_the_retract_plane() {
    type Plan = fn(&PocketParams) -> Toolpath;
    const ALL: &[Entry3D] = &[Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix];
    let kinds: [(&str, PocketStrategy, &[Entry3D], Plan); 4] = [
        ("Zigzag", PocketStrategy::Zigzag, ALL, |p| pocket(&holed(), p).expect("pocket")),
        ("Offset rings", PocketStrategy::OffsetRings, ALL, |p| pocket(&holed(), p).expect("pocket")),
        ("Circular", PocketStrategy::Zigzag, ALL, |p| circular(&holed(), &circle(p)).expect("circular")),
        ("Trochoidal", PocketStrategy::Adaptive, &[Entry3D::Helix], |p| adaptive_trochoidal(&area(&[&[(-10.0, -6.0), (10.0, -6.0), (10.0, 6.0), (-10.0, 6.0)]]), p).expect("trochoidal")),
    ];
    for (what, strategy, entries, plan) in kinds {
        for &entry in entries {
            let (between, lowest) = planes(&plan(&params(strategy, entry, false)));
            assert!(lowest >= CARRIED, "{what}, {entry:?}: a link at Z {lowest} is under the stock");
            assert!(!between.is_empty(), "{what}, {entry:?}: no rapid over the retract plane");
            let (between, lowest) = planes(&plan(&params(strategy, entry, true)));
            assert_eq!(lowest, RETRACT, "{what}, {entry:?}: the links of before are on the retract plane");
            // A Trochoidal dive has its own rapid stop on the carried top (#1559).
            let between = if what == "Trochoidal" { Vec::new() } else { between };
            assert_eq!(between, Vec::<f64>::new(), "{what}, {entry:?}: a rapid ends over the retract plane");
        }
    }
}

/// The rapid of a dive stops at the plunge height over its material, held
/// under the hop plane. Without the switch that plane is over the stock,
/// and the first descent stops 6 mm over it. With the switch the plane is
/// the retract plane, as before, and the stop is on the stock top.
#[test]
fn with_the_switch_a_dive_stops_where_it_did() {
    for strategy in [PocketStrategy::Zigzag, PocketStrategy::OffsetRings] {
        for (retract_links, stop) in [(true, CARRIED), (false, CARRIED + 6.0)] {
            let mut p = params(strategy, Entry3D::Plunge, retract_links);
            p.links.approach.plunge_height = 6.0;
            let path = pocket(&holed(), &p).expect("pocket");
            let down = |m: &&camcraft_motion::cl::Move| m.kind == MoveKind::Rapid && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z;
            assert_eq!(path.moves.iter().find(down).map(|m| m.to.z), Some(stop), "{strategy:?}, switch {retract_links}");
        }
    }
}
