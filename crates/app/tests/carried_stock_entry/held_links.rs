//! #8946: what the links over the carried stock may not cost. An operation
//! that was made with its links on the retract plane, and held by the post
//! for a rapid in the stock, is still made: where the plan with the links
//! over the stock is refused, the plan is the one of before. And where the
//! way down from a raised link would enter solid, no link rises: the tool
//! gets no new axial feed into the stock, and the post holds the program
//! as before.
//!
//! Provenance: our own outlines and settings, from the second review of
//! this change. No vendor material.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, DxfOptions, GenerateOperation, History, ImportDxf, ImportModel, SetOperationDoNotTouch, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::links::Link;
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{DoNotTouch, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

/// One case: a 70 x 56 block to `stock` (a Face down to `faced` ahead), the
/// tool, the outlines, and what the operation asks.
struct Case {
    kind: OpType,
    stock: f64,
    faced: Option<f64>,
    tool: &'static str,
    center_cutting: bool,
    outlines: &'static [&'static [(f64, f64)]],
    /// Clearance, retract, Top, bottom.
    heights: [f64; 4],
    stepdown: f64,
    stepover: f64,
    height: f64,
    links: (Link, Link),
    entry: (Entry3D, Option<Entry3D>),
    /// A 2D Pocket: blended turns and the optimal load.
    pocket: (bool, f64),
    /// A clamp from (3, 2, 0) to (5, 6, 12) that the operation may not touch.
    clamp: bool,
    /// A Circular, of the block: its centre, its radius, a helix radius.
    circle: Option<((f64, f64), f64, Option<f64>)>,
}

/// Generate the case: the path, or the refusal; and what holds the post.
fn run(c: &Case) -> (Result<Toolpath, String>, Vec<String>) {
    const FACE_TOOL: &str = "EM-1000-4FL";
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 70.0, dy: 56.0, dz: c.stock }, Default::default()).expect("stock"));
    let find = |n: &str| catalog().into_iter().find(|(m, _)| *m == n).map(|(_, t)| t).expect("catalog");
    let mut tool = find(c.tool);
    (tool.center_cutting, tool.rpm, tool.flute_len, tool.shank_d) = (c.center_cutting, 9000.0, 25.0, tool.diameter);
    h.execute(&world, AddTool::new(&world, c.tool, tool).expect("tool"));
    h.execute(&world, AddTool::new(&world, FACE_TOOL, find(FACE_TOOL)).expect("face tool"));
    let rings: String = c
        .outlines
        .iter()
        .map(|o| format!("0\nLWPOLYLINE\n8\nu\n90\n{}\n70\n1\n{}", o.len(), o.iter().map(|(x, y)| format!("10\n{x}\n20\n{y}\n")).collect::<String>()))
        .collect();
    let dxf = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{rings}0\nENDSEC\n0\nEOF\n");
    h.execute(&world, ImportDxf::from_bytes(&world, None, "u.dxf", dxf.as_bytes(), &DxfOptions::default()).expect("dxf"));
    if let Some(z) = c.faced {
        let mut f = seed_params(OpType::Face.ordinal());
        let OpParams::Face { cut_z, clearance_z, .. } = &mut f else { unreachable!("a Face") };
        (*cut_z, *clearance_z) = (Height::fixed(z), Height::fixed(40.0));
        h.execute(&world, CreateOperation::new(&world, "F", FACE_TOOL, SrcRef::Stock, f).expect("face"));
        h.execute(&world, GenerateOperation::new(&world, "F").expect("generate the face"));
    }
    let mut p = seed_params(c.kind.ordinal());
    let (OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, links, .. }
    | OpParams::Offset2D { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, links, .. }
    | OpParams::Adaptive2D { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, links, .. }
    | OpParams::Circular { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, links, .. }) = &mut p
    else {
        unreachable!("a 2D Pocket, a 2D Offset, a 2D Adaptive or a Circular")
    };
    (*clearance_z, *retract_z) = (Height::fixed(c.heights[0]), Some(Height::fixed(c.heights[1])));
    (*top_z, *bottom_z) = (Height::fixed(c.heights[2]), Height::fixed(c.heights[3]));
    (*stepdown, *stepover, *entry) = (c.stepdown, c.stepover, c.entry.0);
    (links.level, links.pass, links.transition, links.approach.plunge_height) = (c.links.0, c.links.1, c.entry.1, c.height);
    if let OpParams::Pocket { strategy, blend_turns, optimal_load, .. } = &mut p {
        (*strategy, *blend_turns, *optimal_load) = (PocketStrategy::OffsetRings, c.pocket.0, c.pocket.1);
    }
    if let OpParams::Adaptive2D { optimal_load, .. } = &mut p {
        *optimal_load = c.pocket.1;
    }
    if let (OpParams::Circular { center, radius, helix_radius, .. }, Some((at, r, helix))) = (&mut p, c.circle) {
        (*center, *radius) = (Point2::new(at.0, at.1), r);
        *helix_radius = helix.unwrap_or(*helix_radius);
    }
    let src = if c.circle.is_some() { SrcRef::Stock } else { SrcRef::Selection(vec![GeoSel { entity: "u".into(), feature: FeatureSel::SketchLayer("u".into()) }]) };
    h.execute(&world, CreateOperation::new(&world, "P1", c.tool, src, p).expect("create"));
    if c.clamp {
        h.execute(&world, ImportModel::from_mesh("clamp", cube(Point3::new(3.0, 2.0, 0.0), Point3::new(5.0, 6.0, 12.0))));
        let e = model::find_by_name(&world, "clamp").expect("clamp");
        let picks = model::features_of(&world, &e).expect("features").faces.iter().map(|f| GeoSel { entity: "clamp".into(), feature: FeatureSel::Face(f.id) }).collect();
        h.execute(&world, SetOperationDoNotTouch::new(&world, "P1", DoNotTouch { clearance: 0.5, picks }).expect("do not touch"));
    }
    match GenerateOperation::new(&world, "P1") {
        Ok(g) => h.execute(&world, g),
        Err(e) => return (Err(e.to_string()), Vec::new()),
    }
    let e = model::find_by_name(&world, "P1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("the operation has a path");
    let mut held: Vec<String> = tp.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).map(ToString::to_string).collect();
    if let Err(why) = posting::post_setup_unwritten(&world) {
        held.push(why);
    }
    (Ok(tp.path.clone()), held)
}

/// The lowest rapid of `path` with a run in XY.
fn lowest_link(path: &Toolpath) -> f64 {
    let sideways = |m: &&camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.from.x != m.to.x || m.from.y != m.to.y);
    path.moves.iter().filter(sideways).map(|m| m.from.z.min(m.to.z)).fold(f64::INFINITY, f64::min)
}

/// The longest feed straight down that starts at or over `over`.
fn longest_feed_down_from(path: &Toolpath, over: f64) -> f64 {
    let down = |m: &&camcraft_app::cl::Move| m.kind != MoveKind::Rapid && m.from.x == m.to.x && m.from.y == m.to.y && m.from.z >= over;
    path.moves.iter().filter(down).map(|m| m.from.z - m.to.z).fold(0.0, f64::max)
}

const SQUARE: &[&[(f64, f64)]] = &[&[(-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)]];

/// A Circular of radius 10.152 with a 6 mm tool that is not centre-cutting,
/// under 8 mm of stock, the retract plane 4 mm under its top. With the
/// links on the retract plane it is made (the post holds it for one rapid).
/// Planned with the links over the stock, a later entry found no ramp and
/// the operation was refused, with a text that does not name the retract
/// plane. It is made, with the links of before.
#[test]
fn a_circular_that_is_refused_over_the_stock_is_made_with_the_links_of_before() {
    let case = Case {
        kind: OpType::Circular,
        stock: 33.0,
        faced: None,
        tool: "EM-0600-4FL",
        center_cutting: false,
        outlines: SQUARE,
        heights: [35.0, 29.0, 25.0, 15.0],
        stepdown: 2.0,
        stepover: 3.0,
        height: 1.0,
        links: (Link::Retract, Link::KeepDown),
        entry: (Entry3D::Ramp, None),
        clamp: false,
        pocket: (false, 0.0),
        circle: Some(((0.0, 0.0), 10.152, Some(1.5))),
    };
    let (path, held) = run(&case);
    let path = path.unwrap_or_else(|e| panic!("the operation is refused: {e}"));
    assert_eq!(path.moves.len(), 175, "the path is not the one with the links on the retract plane");
    assert_eq!(lowest_link(&path), 29.0, "the links of before are on the retract plane");
    assert_eq!(held.len(), 2, "the rapid law and the post name the one rapid in the stock, as before: {held:?}");
}

/// The same for a 2D Pocket: a C outline under 10 mm of stock, a Helix
/// entry and a tool that is not centre-cutting.
#[test]
fn a_pocket_that_is_refused_over_the_stock_is_made_with_the_links_of_before() {
    const C: &[&[(f64, f64)]] =
        &[&[(8.611, -13.739), (9.519, 13.126), (-8.611, 13.739), (-8.939, 4.041), (5.424, 3.556), (5.084, -6.506), (-9.279, -6.02), (-9.519, -13.126)]];
    let case = Case {
        kind: OpType::Pocket,
        stock: 20.0,
        faced: None,
        tool: "EM-0600-4FL",
        center_cutting: false,
        outlines: C,
        heights: [22.0, 13.5, 10.0, 7.0],
        stepdown: 3.0,
        stepover: 2.54,
        height: 2.0,
        links: (Link::KeepDown, Link::Retract),
        entry: (Entry3D::Helix, Some(Entry3D::Arc)),
        clamp: false,
        pocket: (false, 0.275),
        circle: None,
    };
    let (path, held) = run(&case);
    let path = path.unwrap_or_else(|e| panic!("the operation is refused: {e}"));
    assert_eq!(lowest_link(&path), 13.5, "the links of before are on the retract plane");
    assert!(!held.is_empty(), "the post holds the rapids in the stock, as before");
}

/// The same for a 2D Offset that keeps clear of a clamp, under 6 mm of
/// stock that a Face left, with a 2 mm tool and a Ramp entry.
#[test]
fn an_offset_that_is_refused_over_the_stock_is_made_with_the_links_of_before() {
    const SEVEN: &[&[(f64, f64)]] = &[&[(14.042, 0.0), (6.481, 8.127), (-3.555, 15.576), (-7.654, 3.686), (-6.107, -2.941), (-1.86, -8.151), (5.36, -6.721)]];
    let case = Case {
        kind: OpType::Offset2D,
        stock: 17.0,
        faced: Some(16.0),
        tool: "EM-0200-2FL",
        center_cutting: false,
        outlines: SEVEN,
        heights: [22.0, 11.0, 10.0, 4.0],
        stepdown: 1.0,
        stepover: 0.63,
        height: 6.0,
        links: (Link::KeepDown, Link::Retract),
        entry: (Entry3D::Ramp, Some(Entry3D::Arc)),
        clamp: true,
        pocket: (false, 0.0),
        circle: None,
    };
    let (path, held) = run(&case);
    let path = path.unwrap_or_else(|e| panic!("the operation is refused: {e}"));
    assert_eq!(lowest_link(&path), 11.0, "the links of before are on the retract plane");
    assert!(!held.is_empty(), "the post holds the rapids in the stock, as before");
}

/// Two rectangles under stock that a Face left at 19.6, the Top at 10, the
/// retract plane at 11, a plunge height of 15 and a tool that is not
/// centre-cutting. On the retract plane the link from one rectangle to the
/// other is a rapid in the stock, and the post holds the program. The way
/// down from a raised link is 9.6 mm of solid. The tool is not fed down it:
/// the links stay, and the program is held as before.
#[test]
fn a_raised_link_is_not_fed_down_into_solid() {
    const TWO: &[&[(f64, f64)]] =
        &[&[(-18.664, -11.771), (-2.0, -11.771), (-2.0, 11.771), (-18.664, 11.771)], &[(2.0, -11.771), (18.664, -11.771), (18.664, 11.771), (2.0, 11.771)]];
    let case = Case {
        kind: OpType::Pocket,
        stock: 20.0,
        faced: Some(19.6),
        tool: "EM-0400-2FL",
        center_cutting: false,
        outlines: TWO,
        heights: [22.0, 11.0, 10.0, 4.0],
        stepdown: 6.0,
        stepover: 1.92,
        height: 15.0,
        links: (Link::Retract, Link::Retract),
        entry: (Entry3D::Ramp, Some(Entry3D::Plunge)),
        clamp: false,
        pocket: (false, 0.33),
        circle: None,
    };
    let (path, held) = run(&case);
    let path = path.expect("made");
    assert_eq!(longest_feed_down_from(&path, 19.6), 0.0, "a feed straight down from over the stock");
    assert_eq!(lowest_link(&path), 11.0, "the links stay on the retract plane");
    assert!(held.iter().any(|w| w.contains("travels through stock")), "the post holds the rapids in the stock, as before: {held:?}");
}

/// The same with a centre-cutting tool and a Ramp entry (a box with an
/// island, 10 mm of stock over the Top): the 10 mm plunge that the raised
/// link ended in had no note. No link rises.
#[test]
fn a_raised_link_is_not_fed_down_into_solid_with_a_centre_cutting_tool() {
    const ISLAND: &[&[(f64, f64)]] =
        &[&[(-16.398, -10.749), (16.398, -10.749), (16.398, 10.749), (-16.398, 10.749)], &[(-3.49, -3.49), (3.49, -3.49), (3.49, 3.49), (-3.49, 3.49)]];
    let case = Case {
        kind: OpType::Pocket,
        stock: 20.0,
        faced: None,
        tool: "EM-0600-4FL",
        center_cutting: true,
        outlines: ISLAND,
        heights: [22.0, 10.5, 10.0, 4.0],
        stepdown: 3.0,
        stepover: 2.67,
        height: 15.0,
        links: (Link::KeepDown, Link::Retract),
        entry: (Entry3D::Ramp, None),
        clamp: false,
        pocket: (true, 0.493),
        circle: None,
    };
    let (path, held) = run(&case);
    let path = path.expect("made");
    assert_eq!(lowest_link(&path), 10.5, "the links stay on the retract plane");
    assert!(held.iter().any(|w| w.contains("travels through stock")), "the post holds the rapids in the stock, as before: {held:?}");
}

/// A Circular with a Ramp entry under 7 mm of stock, the retract plane 6 mm
/// under its top. At each ring link the kernel has no room for the ramp and
/// plunges, named, with the links of before from the retract plane: 1 mm.
/// From a link over the stock the same plunge is 7 mm of solid. That plan is
/// not taken: the plan of before stands, and the post holds its rapids.
#[test]
fn a_plunge_that_would_be_longer_from_over_the_stock_keeps_the_links_of_before() {
    let case = Case {
        kind: OpType::Circular,
        stock: 17.0,
        faced: None,
        tool: "EM-0200-2FL",
        center_cutting: true,
        outlines: SQUARE,
        heights: [22.0, 11.0, 10.0, 7.0],
        stepdown: 1.0,
        stepover: 0.94,
        height: 4.0,
        links: (Link::Clearance, Link::KeepDown),
        entry: (Entry3D::Ramp, Some(Entry3D::Ramp)),
        clamp: false,
        pocket: (false, 0.0),
        circle: Some(((1.0, -1.0), 11.179, None)),
    };
    let (path, held) = run(&case);
    let path = path.expect("made");
    assert_eq!(longest_feed_down_from(&path, 11.0 + 1e-9), 0.0, "a feed straight down from over the retract plane");
    assert_eq!(lowest_link(&path), 11.0, "the links of before are on the retract plane");
    assert!(held.iter().any(|w| w.contains("travels through stock")), "the post holds the rapids in the stock, as before: {held:?}");
}

/// A 2D Offset with an Arc entry and a centre-cutting tool, 2.5 mm of stock
/// over the Top. With the links of before no entry is an axial dive. With
/// the links over the stock one pass start found no entry and was plunged
/// 1 mm into the material, named. A plan with a dive that the plan of
/// before does not have is not taken.
#[test]
fn a_new_dive_from_over_the_stock_keeps_the_links_of_before() {
    const EIGHT: &[&[(f64, f64)]] =
        &[&[(7.17, -8.892), (1.463, -4.356), (12.071, 8.99), (6.034, 13.789), (-4.574, 0.442), (-10.281, 4.978), (-17.778, -4.454), (-0.327, -18.325)]];
    let case = Case {
        kind: OpType::Offset2D,
        stock: 12.5,
        faced: None,
        tool: "EM-0200-2FL",
        center_cutting: true,
        outlines: EIGHT,
        heights: [22.0, 11.0, 10.0, 7.0],
        stepdown: 1.0,
        stepover: 0.41,
        height: 2.0,
        links: (Link::KeepDown, Link::KeepDown),
        entry: (Entry3D::Arc, Some(Entry3D::Arc)),
        clamp: false,
        pocket: (false, 0.0),
        circle: None,
    };
    let (path, held) = run(&case);
    let path = path.expect("made");
    assert!(!path.notes.iter().any(|n| n.contains("plunged into material")), "a new dive: {:?}", path.notes);
    assert_eq!(lowest_link(&path), 11.0, "the links of before are on the retract plane");
    assert!(held.iter().any(|w| w.contains("travels through stock")), "the post holds the rapid in the stock, as before: {held:?}");
}

/// A Circular with its links on the retract plane, 1 mm under the stock
/// top (the rapid law does not read that rapid). Its plunges into the stock
/// are 2 mm, from the retract plane. From a raised link the same plunge was
/// fed from over the stock: 3 mm of solid for a tool that is not
/// centre-cutting. The plunges are those of before. The pin reads the path
/// and not the post: the plunge law of the post is not of this change.
#[test]
fn a_circular_with_links_under_the_stock_top_keeps_its_plunges() {
    let case = Case {
        kind: OpType::Circular,
        stock: 13.0,
        faced: None,
        tool: "EM-0600-4FL",
        center_cutting: false,
        outlines: SQUARE,
        heights: [22.0, 12.0, 10.0, 4.0],
        stepdown: 2.0,
        stepover: 3.0,
        height: 6.0,
        links: (Link::Retract, Link::Retract),
        entry: (Entry3D::Plunge, Some(Entry3D::Helix)),
        clamp: false,
        pocket: (false, 0.0),
        circle: Some(((1.0, -1.0), 7.116, None)),
    };
    let (path, held) = run(&case);
    let path = path.expect("made");
    assert!(!held.iter().any(|w| w.contains("travels through stock")), "{held:?}");
    assert_eq!(longest_feed_down_from(&path, 13.0), 0.0, "a plunge is fed from over the stock");
    assert_eq!(path.moves.len(), 76, "the path is not the one with the links on the retract plane");
}

#[path = "held_links_more.rs"]
mod more;
