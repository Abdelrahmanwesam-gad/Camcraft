//! #8946: the links over the carried stock do not cost a deeper cut. An
//! entry that starts higher is another entry: its helix or ramp can drop
//! more for each turn, and a longer ramp walks a pass line whose corners
//! the blended passes never reach. Where the plan over the stock cuts
//! deeper sideways at any place than the plan with the links of before,
//! or leaves a place lower, the plan is the one of before. Three programs
//! that the post holds, found by the sixth check of this change, each read
//! at the place where it cut more. And a fourth from that check: a pass
//! start whose raised arm came down an unproved column by a rapid. A fifth
//! posts: its cuts are read on the stock that the program ahead left.
//!
//! Provenance: our own outlines and settings. No vendor material.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, DxfOptions, GenerateOperation, History, ImportDxf, SetSetupStockSource, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::links::Link;
use camcraft_app::machining2d::{AdaptiveMethod, PocketStrategy};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

/// What cut the block before the operation.
enum Ahead {
    /// A Slot of the 8 mm tool from `.0` to `.1`, `.2` wide, down to `.3`.
    Slot((f64, f64), (f64, f64), f64, f64),
    /// A 2D Pocket of the same outlines with the same tool, by a ramp,
    /// down to this height.
    Pocket(f64),
    /// A Face down to this height in a first setup; the operation is in a
    /// second setup that carries the stock of the first.
    FacedSetup(f64),
    /// A Face down to this height in the same setup.
    Faced(f64),
}

/// One program: a 70 x 56 block to `stock`, what is ahead, the tool, the
/// outlines, and what the operation asks.
struct Case {
    kind: OpType,
    stock: f64,
    ahead: Ahead,
    tool: (&'static str, f64),
    /// The corner radius of a bull-nose; 0 for the flat end mill.
    corner: f64,
    center_cutting: bool,
    outlines: &'static [&'static [(f64, f64)]],
    /// Clearance, retract, Top, bottom.
    heights: [f64; 4],
    stepdown: f64,
    stepover: f64,
    links: (Link, Link),
    entry: (Entry3D, Option<Entry3D>),
    /// The plunge height.
    height: f64,
    /// A 2D Pocket: its strategy. Blended turns. The optimal load.
    cuts: (PocketStrategy, bool, f64),
}

/// The heights and the entry of a 2D operation.
fn lay(p: &mut OpParams, [clearance, top, bottom]: [f64; 3], retract: Option<f64>, (down, over, en): (f64, f64, Entry3D)) {
    let (OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, .. }
    | OpParams::Offset2D { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, .. }
    | OpParams::Adaptive2D { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, .. }
    | OpParams::Slot { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, .. }) = p
    else {
        unreachable!("a 2D Pocket, a 2D Offset, a 2D Adaptive or a Slot")
    };
    (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(clearance), retract.map(Height::fixed), Height::fixed(top), Height::fixed(bottom));
    (*stepdown, *stepover, *entry) = (down, over, en);
}

/// What was generated: the cutting moves ahead with their tool radius, the
/// moves of the operation, the tool radius, and what holds the post.
struct Made {
    ahead: (Vec<Move>, f64),
    moves: Vec<Move>,
    tool_r: f64,
    held: Vec<String>,
}

fn run(c: &Case) -> Made {
    const SLOT_TOOL: (&str, f64) = ("EM-0800-4FL", 8.0);
    const FACE_TOOL: (&str, f64) = ("EM-1000-4FL", 10.0);
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 70.0, dy: 56.0, dz: c.stock }, Default::default()).expect("stock"));
    let find = |name: &str| catalog().into_iter().find(|(m, _)| *m == name).map(|(_, t)| t).expect("catalog");
    let (mut tool, mut slot_tool) = (find(c.tool.0), find(SLOT_TOOL.0));
    (tool.center_cutting, tool.rpm, tool.flute_len, tool.shank_d) = (c.center_cutting, 9000.0, 28.0, tool.diameter);
    (slot_tool.center_cutting, slot_tool.rpm, slot_tool.flute_len) = (true, 9000.0, 28.0);
    if c.corner > 0.0 {
        (tool.kind, tool.corner_r) = (camcraft_app::tools::ToolKind::BullNose, c.corner);
    }
    for (name, tool) in [(c.tool.0, tool), (SLOT_TOOL.0, slot_tool), (FACE_TOOL.0, find(FACE_TOOL.0))] {
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    let rings: String = c
        .outlines
        .iter()
        .map(|o| format!("0\nLWPOLYLINE\n8\nu\n90\n{}\n70\n1\n{}", o.len(), o.iter().map(|(x, y)| format!("10\n{x}\n20\n{y}\n")).collect::<String>()))
        .collect();
    let dxf = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{rings}0\nENDSEC\n0\nEOF\n");
    let sketch = |h: &mut History| h.execute(&world, ImportDxf::from_bytes(&world, None, "u.dxf", dxf.as_bytes(), &DxfOptions::default()).expect("dxf"));
    let layer = || SrcRef::Selection(vec![GeoSel { entity: "u".into(), feature: FeatureSel::SketchLayer("u".into()) }]);
    let ahead_r = match c.ahead {
        Ahead::Slot(from, to, wide, bottom) => {
            sketch(&mut h);
            let mut p = seed_params(OpType::Slot.ordinal());
            lay(&mut p, [45.0, c.stock, bottom], None, (3.0, SLOT_TOOL.1 * 0.4, Entry3D::Plunge));
            let OpParams::Slot { a, b, width, .. } = &mut p else { unreachable!("a Slot") };
            (*a, *b, *width) = (Point2::new(from.0, from.1), Point2::new(to.0, to.1), wide);
            h.execute(&world, CreateOperation::new(&world, "F", SLOT_TOOL.0, SrcRef::Stock, p).expect("slot"));
            SLOT_TOOL.1 * 0.5
        }
        Ahead::Pocket(bottom) => {
            sketch(&mut h);
            let mut p = seed_params(OpType::Pocket.ordinal());
            lay(&mut p, [45.0, c.stock, bottom], None, (3.0, c.tool.1 * 0.4, Entry3D::Ramp));
            h.execute(&world, CreateOperation::new(&world, "F", c.tool.0, layer(), p).expect("pocket ahead"));
            c.tool.1 * 0.5
        }
        Ahead::FacedSetup(faced) | Ahead::Faced(faced) => {
            if matches!(c.ahead, Ahead::FacedSetup(_)) {
                h.execute(&world, CreateSetup::new(&world, None, None).expect("first setup"));
            } else {
                sketch(&mut h);
            }
            let mut f = seed_params(OpType::Face.ordinal());
            let OpParams::Face { cut_z, clearance_z, .. } = &mut f else { unreachable!("a Face") };
            (*cut_z, *clearance_z) = (Height::fixed(faced), Height::fixed(45.0));
            h.execute(&world, CreateOperation::new(&world, "F", FACE_TOOL.0, SrcRef::Stock, f).expect("face"));
            FACE_TOOL.1 * 0.5
        }
    };
    h.execute(&world, GenerateOperation::new(&world, "F").expect("generate what is ahead"));
    if matches!(c.ahead, Ahead::FacedSetup(_)) {
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("second setup"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carried stock"));
        sketch(&mut h);
    }
    let mut p = seed_params(c.kind.ordinal());
    lay(&mut p, [c.heights[0], c.heights[2], c.heights[3]], Some(c.heights[1]), (c.stepdown, c.stepover, c.entry.0));
    let (OpParams::Pocket { links, blend_turns, .. } | OpParams::Offset2D { links, blend_turns, .. } | OpParams::Adaptive2D { links, blend_turns, .. }) = &mut p else {
        unreachable!("a 2D Pocket, a 2D Offset or a 2D Adaptive")
    };
    (links.level, links.pass, links.transition, links.approach.plunge_height, *blend_turns) = (c.links.0, c.links.1, c.entry.1, c.height, c.cuts.1);
    if let OpParams::Pocket { strategy, optimal_load, .. } = &mut p {
        (*strategy, *optimal_load) = (c.cuts.0, c.cuts.2);
    }
    if let OpParams::Adaptive2D { optimal_load, method, .. } = &mut p {
        (*optimal_load, *method) = (c.cuts.2, AdaptiveMethod::Spiral);
    }
    h.execute(&world, CreateOperation::new(&world, "P1", c.tool.0, layer(), p).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate"));
    let path = |name: &str| model::find_by_name(&world, name).and_then(|e| model::toolpath_of(&world, &e)).expect("a path");
    let tp = path("P1");
    let mut held: Vec<String> = tp.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).map(ToString::to_string).collect();
    if let Err(why) = posting::post_setup_unwritten(&world) {
        held.push(why);
    }
    Made { ahead: (path("F").path.moves.to_vec(), ahead_r), moves: tp.path.moves.to_vec(), tool_r: c.tool.1 * 0.5, held }
}

/// The lowest height of a flat tool end of radius `r` over the place `p`
/// during the cutting move `mv`; infinite where it never stands over `p`.
fn end_over(mv: &Move, p: (f64, f64), r: f64) -> f64 {
    let over = |(a, b): &(camcraft_app::geometry::Point3, camcraft_app::geometry::Point3)| {
        let (dx, dy, ex, ey) = (b.x - a.x, b.y - a.y, a.x - p.0, a.y - p.1);
        let (run, off, along) = (dx * dx + dy * dy, ex * ex + ey * ey - r * r, ex * dx + ey * dy);
        if run < 1e-18 {
            return if off > 0.0 { f64::INFINITY } else { a.z.min(b.z) };
        }
        let root = along * along - run * off;
        let (t0, t1) = (((-along - root.max(0.0).sqrt()) / run).max(0.0), ((-along + root.max(0.0).sqrt()) / run).min(1.0));
        if root < 0.0 || t0 > t1 { f64::INFINITY } else { a.z + ((b.z - a.z) * t0).min((b.z - a.z) * t1) }
    };
    mv.segments3(0.002).iter().map(over).fold(f64::INFINITY, f64::min)
}

/// At the place `p`: the deepest cut of one sideways move of the operation
/// (the height that stood there before the move, less the tool end over
/// it), and the height the operation leaves. The block stands to `stock`,
/// less what the moves ahead cut.
fn cut_at(made: &Made, stock: f64, p: (f64, f64)) -> (f64, f64) {
    let cutting = |moves: &[Move]| moves.iter().filter(|mv| mv.kind != MoveKind::Rapid).copied().collect::<Vec<_>>();
    let mut left = cutting(&made.ahead.0).iter().map(|mv| end_over(mv, p, made.ahead.1)).fold(stock, f64::min);
    let mut deepest = 0.0f64;
    for mv in cutting(&made.moves) {
        let z = end_over(&mv, p, made.tool_r);
        if z < left {
            if mv.arc.is_some() || mv.from.x != mv.to.x || mv.from.y != mv.to.y {
                deepest = deepest.max(left - z);
            }
            left = z;
        }
    }
    (deepest, left)
}

/// The lowest rapid of the operation with a run in XY.
fn lowest_link(made: &Made) -> f64 {
    let sideways = |m: &&Move| m.kind == MoveKind::Rapid && (m.from.x != m.to.x || m.from.y != m.to.y);
    made.moves.iter().filter(sideways).map(|m| m.from.z.min(m.to.z)).fold(f64::INFINITY, f64::min)
}

/// What each of the four programs keeps: the links of before, on the
/// retract plane `retract`, and the hold of the post for its rapids in
/// the stock.
fn keeps_the_plan_of_before(made: &Made, retract: f64) {
    assert_eq!(lowest_link(made), retract, "the links of before are on the retract plane");
    assert!(made.held.iter().any(|w| w.contains("travels through stock")), "the post holds the rapid in the stock, as before: {:?}", made.held);
}

/// A 2D Pocket of offset rings with blended turns under 10 mm of stock,
/// by a ramp, where a Slot ahead cut a trough. With the links on the
/// retract plane (Z 13) the ramps are short. From over the stock a ramp
/// was longer and walked the pass line into a corner that the blended
/// passes never reach: at (-7.1, 15.3) it cut 4.562 mm of stock, from
/// Z 20, where the plan of before cuts nothing. The plan is the one of
/// before: nothing is cut there.
#[test]
fn a_longer_ramp_cuts_no_corner_that_the_blended_passes_of_before_leave() {
    let case = Case {
        kind: OpType::Pocket,
        stock: 20.0,
        ahead: Ahead::Slot((-17.415, 1.935), (11.793, 4.688), 12.453, 10.3),
        tool: ("EM-0400-2FL", 4.0),
        corner: 0.0,
        center_cutting: true,
        outlines: &[&[(6.735, -16.896), (9.286, -7.412), (2.528, -5.594), (4.993, 3.571), (11.752, 1.752), (14.303, 11.236), (-6.735, 16.896), (-9.286, 7.412), (-2.528, 5.594), (-4.993, -3.571), (-11.752, -1.752), (-14.303, -11.236)]],
        heights: [32.0, 13.0, 10.0, 7.0],
        stepdown: 3.0,
        stepover: 1.46,
        links: (Link::KeepDown, Link::KeepDown),
        entry: (Entry3D::Ramp, None),
        height: 0.0,
        cuts: (PocketStrategy::OffsetRings, true, 0.488),
    };
    let made = run(&case);
    let (deepest, left) = cut_at(&made, case.stock, (-7.1, 15.3));
    assert_eq!((deepest, left), (0.0, 20.0), "nothing is cut at (-7.1, 15.3)");
    keeps_the_plan_of_before(&made, 13.0);
}

/// A 2D Offset round an island in a second setup, the block faced to
/// Z 16.267 in the first, by a ramp. With the links on the retract plane
/// (Z 12) the deepest cut of one move at (-7.7, -5.3) is 4.455 mm. From
/// over the stock the ramps came down otherwise and one move cut 5.694 mm
/// there. The post holds the program in both plans; the plan is the one of
/// before.
#[test]
fn a_ramp_from_over_the_stock_cuts_no_deeper_at_a_place_than_the_ramp_of_before() {
    let case = Case {
        kind: OpType::Offset2D,
        stock: 20.0,
        ahead: Ahead::FacedSetup(16.267),
        tool: ("EM-0200-2FL", 2.0),
        corner: 0.0,
        center_cutting: true,
        outlines: &[&[(-13.588, -14.431), (13.588, -14.431), (13.588, 14.431), (-13.588, 14.431)], &[(-3.761, -3.268), (3.163, -3.268), (3.163, 3.656), (-3.761, 3.656)]],
        heights: [28.0, 12.0, 10.0, 2.0],
        stepdown: 3.0,
        stepover: 0.87,
        links: (Link::KeepDown, Link::Retract),
        entry: (Entry3D::Ramp, Some(Entry3D::Helix)),
        height: 0.0,
        cuts: (PocketStrategy::Zigzag, false, 0.465),
    };
    let made = run(&case);
    let (deepest, left) = cut_at(&made, case.stock, (-7.7, -5.3));
    assert!((deepest - 4.455).abs() < 2e-3, "the deepest cut of one move at (-7.7, -5.3) is {deepest} mm, down to Z {left}");
    keeps_the_plan_of_before(&made, 12.0);
}

/// A 2D Adaptive with a tool that is not centre-cutting, where a pocket
/// ahead left 0.75 mm over the Top, its stepdown 1.2 mm. With the links on
/// the retract plane (Z 11) the clean-up helix goes down 1 mm in a turn
/// and the deepest cut of one move at (-8.5, -2.7) is 0.6 mm. From over
/// the stock (Z 11.5) the helix went down 1.5 mm in a turn, more than the
/// stepdown, and cut 0.75 mm there. The plan is the one of before.
#[test]
fn a_helix_from_over_the_stock_drops_no_more_in_a_turn_than_the_helix_of_before() {
    let case = Case {
        kind: OpType::Adaptive2D,
        stock: 11.5,
        ahead: Ahead::Pocket(10.75),
        tool: ("EM-0600-4FL", 6.0),
        corner: 0.0,
        center_cutting: false,
        outlines: &[&[(-20.0, -5.225), (-3.0, -5.225), (-3.0, 5.225), (-20.0, 5.225)], &[(3.0, -12.865), (19.0, -12.865), (19.0, 12.865), (3.0, 12.865)]],
        heights: [23.5, 11.0, 10.0, 4.0],
        stepdown: 1.2,
        stepover: 1.45,
        links: (Link::KeepDown, Link::Retract),
        entry: (Entry3D::Plunge, Some(Entry3D::Arc)),
        height: 0.0,
        cuts: (PocketStrategy::Zigzag, false, 0.497),
    };
    let made = run(&case);
    let (deepest, left) = cut_at(&made, case.stock, (-8.5, -2.7));
    assert!((deepest - 0.6).abs() < 2e-3, "the deepest cut of one move at (-8.5, -2.7) is {deepest} mm, down to Z {left}");
    let turn = made.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.arc.is_some() && m.from.z > 10.0 + 1e-9).map(|m| m.from.z - m.to.z).fold(0.0, f64::max);
    assert!(turn <= 1.0 + 1e-9, "the largest drop of one arc from over Z 10 is {turn} mm");
    keeps_the_plan_of_before(&made, 11.0);
}

/// A 2D Offset with a bull-nose and an arc entry under 2 mm of stock, faced
/// to Z 11.592, its retract plane at Z 10.5 and a plunge height of 0.5 mm.
/// At a pass start the arm from over the stock stands down no more than
/// the arm from the retract plane, but it comes down by a rapid, under the
/// top of the stock, in a column that the path has not opened for the full
/// disc of the tool. The plan of before has a rapid at that place, so the
/// comparison of the rapids of the two plans does not see it: the link
/// itself gives way to the link of before. Without that the program posted
/// with the rapid. Read with the corner of its bull-nose, the plan over the
/// stock also cuts deeper sideways than the plan of before; read as a flat
/// end it would not. The plan is the one of before, its links at Z 10.5,
/// and the post holds it, as before.
#[test]
fn a_pass_start_with_a_rapid_down_an_unproved_column_keeps_the_link_of_before() {
    let case = Case {
        kind: OpType::Offset2D,
        stock: 12.0,
        ahead: Ahead::Faced(11.592),
        tool: ("EM-0600-4FL", 6.0),
        corner: 1.5,
        center_cutting: true,
        outlines: &[&[(10.297, 12.679), (2.426, 16.153), (-1.682, 6.845), (-12.162, 11.469), (-16.67, 1.254), (-6.19, -3.371), (-10.297, -12.679), (-2.426, -16.153), (1.682, -6.845), (12.162, -11.469), (16.67, -1.254), (6.19, 3.371)]],
        heights: [20.0, 10.5, 10.0, 2.0],
        stepdown: 3.0,
        stepover: 2.58,
        links: (Link::Clearance, Link::Retract),
        entry: (Entry3D::Arc, None),
        height: 0.5,
        cuts: (PocketStrategy::Zigzag, false, 0.301),
    };
    let made = run(&case);
    keeps_the_plan_of_before(&made, 10.5);
    let under = |m: &&Move| m.kind == MoveKind::Rapid && (m.from.x != m.to.x || m.from.y != m.to.y) && m.from.z.min(m.to.z) < 20.0;
    let highest = made.moves.iter().filter(under).map(|m| m.from.z.min(m.to.z)).fold(f64::NEG_INFINITY, f64::max);
    assert_eq!(highest, 10.5, "no link under the clearance plane is on the plane over the stock (Z 12.092)");
}

/// The stock that the two plans are read on is the block lowered by the
/// program ahead. A 2D Pocket with a bull-nose under 2 mm of stock, faced
/// to Z 11.105: read on the faced stock the plan over the stock cuts no
/// more than the plan of before, and the program posts. Read on the uncut
/// block it would be given up, and the program held for its rapids.
#[test]
fn the_cuts_of_the_two_plans_are_read_on_the_stock_that_the_program_ahead_left() {
    let case = Case {
        kind: OpType::Pocket,
        stock: 12.0,
        ahead: Ahead::Faced(11.105),
        tool: ("EM-0600-4FL", 6.0),
        corner: 1.5,
        center_cutting: false,
        outlines: &[&[(-5.111, -16.131), (16.911, 0.609), (10.042, 9.645), (1.09, 2.84), (-3.841, 9.326), (-16.911, -0.609)]],
        heights: [20.0, 11.0, 10.0, 2.0],
        stepdown: 1.5,
        stepover: 1.28,
        links: (Link::KeepDown, Link::Retract),
        entry: (Entry3D::Plunge, None),
        height: 2.0,
        cuts: (PocketStrategy::Waterline, false, 0.319),
    };
    let made = run(&case);
    assert!(lowest_link(&made) > case.stock, "the links are over the stock");
    assert!(made.held.is_empty(), "the program posts: {:?}", made.held);
}
