//! #9337: a 6 mm drill rapids down at the rim of a round stock into a hole
//! that was drilled there before. The first hole's centre stands outside the
//! round, so only a thin part of the hole is in the stock; the second drill's
//! R plane (Top, Z12) is under the stock top (Z30). The hole is open to the
//! width of the tool (6 to 10 mm first hole against the 6 mm drill), so every
//! row posts: the rapid down travels in air the program ahead cut.
//!
//! #9850: every row shows the job posts - no rapid warning, the post gate
//! open, and no false R plane note. The limits of the credit stay refused: a
//! hole narrower than the tool, one that stops over the R plane, a pointed
//! drill whose full width does not reach it, a centre 0.01 mm away, and a
//! pattern folder with one copy without a first hole. The credit is not
//! wider than the job of #9337: it is the round stock's, it reads for the R
//! plane law alone, and the note about the R plane tells the true floor - it
//! fires only when the R plane truly sits on the credited floor.
//!
//! Provenance: the job of the issue; our own synthetic fixture (a 100 x 30
//! round); no vendor material.
//!
//! Gate map (#9337): covers app::operation (drill_reach, drill_top,
//! drill_prior), sim::verify (dive_proof), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{AddTool, CreateOperation, CreatePatternFolder, History, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole, R_PLANE_ON_HOLE_TOP_NOTE};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, quat_from_euler};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, PatternKind};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::catalog_tool;

/// The angle of the rim contact, as the issue names it.
const DEG: f64 = 84.375;
/// The round stock: 100 mm across, 30 mm high.
const STOCK_R: f64 = 50.0;
const STOCK_TOP: f64 = 30.0;
/// The second drill: 6 mm, its R plane at Z12 under the stock top.
const TOOL_R: f64 = 3.0;
const R_PLANE: f64 = 12.0;
const FLOOR: f64 = 8.0;
/// The first hole's diameters and the depths of the second drill in the
/// true round, as the issue's table.
const HOLES: [f64; 6] = [6.0, 6.5, 7.0, 7.5, 8.0, 10.0];
const DEEPS: [f64; 6] = [0.05, 0.1, 0.2, 0.3, 0.5, 0.7];

/// The centre of the holes: `deep` mm of the tool stands in the true round.
fn spot(deep: f64) -> Point2 {
    let at = STOCK_R + TOOL_R - deep;
    let (s, c) = DEG.to_radians().sin_cos();
    Point2::new(at * c, at * s)
}

/// A drill whose shank and holder are as thin as its cutter, so its own
/// stack stays clear of the rim (#9289's harness reads the same way).
fn drill_tool(dia: f64) -> Tool {
    Tool {
        diameter: dia,
        flute_len: 35.0,
        shank_d: dia,
        shank_len: 30.0,
        holder_d: dia,
        holder_len: 25.0,
        ..catalog_tool("DR-0600")
    }
}

fn drill_op(p: Point2, hole_r: f64, entry_z: f64, floor_z: f64, r_plane: f64) -> OpParams {
    OpParams::Drill {
        clearance_z: Height::fixed(60.0),
        retract_z: Some(Height::fixed(r_plane)),
        top_z: Height::fixed(r_plane),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 90.0,
        holes: vec![Hole { xy: p, radius: hole_r, entry_z, floor_z, through: false, stepped: false }],
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    }
}

fn add(world: &World, h: &mut History, name: &str, tool: &str, params: OpParams) -> Result<(), String> {
    let op = CreateOperation::new(world, name, tool, SrcRef::Stock, params).map_err(|e| format!("create {name}: {e:?}"))?;
    h.execute(world, op);
    super::generate(world, h, name)
}

/// One fixture: the round stock, the first hole as the row asks (`None`: no
/// first hole; the tuple is the diameter, the floor and a flat 180-degree
/// point), then the 6 mm drill at its R plane `r_plane`, its centre `off` mm
/// from the first hole's centre, in a pattern folder with `places` places
/// when that is above 1. The result: the world after the second drill's
/// generation, or the text of the refusal.
fn build(hole1: Option<(f64, f64, bool)>, deep: f64, off: Point2, r_plane: f64, places: u32) -> Result<World, String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Cylinder { diameter: 2.0 * STOCK_R, height: STOCK_TOP }, Default::default()).expect("stock"),
    );
    let p = spot(deep);
    if let Some((d1, floor, flat)) = hole1 {
        let mut first = drill_tool(d1);
        if flat {
            first.tip_angle = 180.0;
        }
        h.execute(&world, AddTool::new(&world, "First", first).expect("first tool"));
        // The first hole: from the stock top down, over the rim sliver.
        add(&world, &mut h, "Hole1", "First", drill_op(p, d1 / 2.0, STOCK_TOP, floor, STOCK_TOP + 2.0))
            .map_err(|e| format!("Hole1 ({d1} mm): {e}"))?;
    }
    h.execute(&world, AddTool::new(&world, "Dive", drill_tool(2.0 * TOOL_R)).expect("dive tool"));
    let q = Point2::new(p.x + off.x, p.y + off.y);
    // The second drill: same place, R plane `r_plane` under the stock top Z30.
    let dive = CreateOperation::new(&world, "Dive1", "Dive", SrcRef::Stock, drill_op(q, TOOL_R, r_plane, FLOOR, r_plane))
        .map_err(|e| format!("create Dive1: {e:?}"))?;
    h.execute(&world, dive);
    if places > 1 {
        let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: places, spacing: 10.0 };
        h.execute(&world, CreatePatternFolder::new(&world, &kind, Default::default(), &["Dive1".to_owned()]).expect("folder"));
    }
    super::generate(&world, &mut h, "Dive1")?;
    Ok(world)
}

/// One row of the issue's table: the round, the first hole of `d1` at the
/// rim, then the 6 mm drill down to its R plane in the open hole. The result
/// of the second drill: the world it posted in, or its refusal's text.
fn row(d1: f64, deep: f64) -> Result<World, String> {
    build(Some((d1, 0.0, false)), deep, Point2::new(0.0, 0.0), R_PLANE, 1)
}

/// Every row of the issue's table: the hole is open to the width of the
/// tool, so the dive posts. (#9337's Done means.) Each row shows the post
/// (#9850's first point): no rapid warning, the post gate open, and no false
/// R plane note - the note reads the true floor, which stands under the R
/// plane here, so it does not fire.
#[test]
fn a_dive_into_a_hole_open_to_the_tool_width_posts() {
    let mut refused = Vec::new();
    for &d1 in &HOLES {
        for &deep in &DEEPS {
            match row(d1, deep) {
                Ok(world) => {
                    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Dive1").expect("op")).expect("path");
                    let rapid = tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. }));
                    let note = tp.path.notes.iter().any(|n| n.starts_with(R_PLANE_ON_HOLE_TOP_NOTE));
                    let gate = posting::post_setup_unwritten(&world);
                    println!(
                        "row {d1} mm hole, {deep} mm deep: posts (rapid warning: {rapid}, R plane note: {note}, post gate: {})",
                        if gate.is_ok() { "open" } else { "closed" }
                    );
                    if rapid || note || gate.is_err() {
                        refused.push((d1, deep, format!("rapid warning: {rapid}, R plane note: {note}, post gate: {}", gate.err().unwrap_or_default())));
                    }
                }
                Err(e) => {
                    println!("row {d1} mm hole, {deep} mm deep: REFUSED - {e}");
                    refused.push((d1, deep, e));
                }
            }
        }
    }
    assert!(
        refused.is_empty(),
        "{} of {} rows of the table do not post, but the hole is open to the width of the tool:\n{}",
        refused.len(),
        HOLES.len() * DEEPS.len(),
        refused.iter().map(|(d1, deep, e)| format!("  {d1} mm hole, {deep} mm: {e}")).collect::<Vec<_>>().join("\n")
    );
}

/// The limits of the credit (#9850's third point): the credit is not wider
/// than the job of #9337. Every row stays refused, and by name - the R plane
/// law says the rapid would cross uncut stock. The credit is the round
/// stock's; a box or model stock keeps the grid's read (the law of the
/// fixture above).
#[test]
fn the_limits_of_the_credit_stay_refused() {
    let zero = Point2::new(0.0, 0.0);
    let away = Point2::new(0.01, 0.0);
    let cases: [(&str, Result<World, String>); 6] = [
        // A hole narrower than the tool: the disc does not stand in the hole.
        ("a hole narrower than the tool", build(Some((5.9, 0.0, false)), DEEPS[0], zero, R_PLANE, 1)),
        // The first hole stops over the R plane: nothing is open at Z12.
        ("the first hole stops over the R plane", build(Some((10.0, 15.0, false)), DEEPS[0], zero, R_PLANE, 1)),
        // A pointed drill whose full width does not reach the R plane: at
        // Z12 the hole is 1.66 mm wide, the disc 6 mm.
        ("a pointed drill whose full width does not reach it", build(Some((10.0, 11.0, false)), DEEPS[0], zero, R_PLANE, 1)),
        // A centre 0.01 mm away: not the same hole, and the disc overhangs.
        ("a centre 0.01 mm away", build(Some((6.0, 0.0, false)), DEEPS[0], away, R_PLANE, 1)),
        // A pattern folder with one copy without a first hole: the second
        // place stands in virgin stock (grid reads Z30 there).
        ("a pattern folder copy without a first hole", build(Some((10.0, 0.0, false)), DEEPS[0], zero, R_PLANE, 2)),
        // A rim sliver only (#9850 review): the 5.9 mm hole at 1 mm deep
        // leaves the disc's centre outside the round but the disc straddles
        // the wall, and the uncut ring over it keeps metal over R. The row
        // fails when the "whole disc outside" reading of the outside proof
        // is loosened to the centre alone.
        ("a rim sliver with uncut material over the disc", build(Some((5.9, 0.0, false)), 1.0, zero, R_PLANE, 1)),
    ];
    let mut wrong = Vec::new();
    for (name, res) in cases {
        match res {
            // The refusal is the R plane law's, by name: the rapid would
            // cross uncut stock.
            Err(e) if e.contains("R plane Z") => println!("limit {name}: refused - {e}"),
            Ok(_) => wrong.push(format!("{name}: posted, but the credit must not reach it")),
            Err(e) => wrong.push(format!("{name}: refused by another law, not the R plane's - {e}")),
        }
    }
    assert!(wrong.is_empty(), "the limits of the credit must stay refused:\n{}", wrong.join("\n"));
}

/// The note about the R plane tells the true floor (#9850's fourth point):
/// a flat-bottom first hole to Z10 ends its full width at its tip, so the
/// floor the credit reads is Z10 - and the dive's R plane stands at Z10.
/// The R plane truly sits on the floor, so the note fires, and it names
/// that floor (Z10.000) - not the stock's top (Z30.000), and not the R
/// plane value alone.
#[test]
fn the_r_plane_note_tells_the_true_floor() {
    let world = build(Some((10.0, 10.0, true)), DEEPS[0], Point2::new(0.0, 0.0), 10.0, 1)
        .expect("the dive posts: the R plane sits on the floor the credit reads");
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Dive1").expect("op")).expect("path");
    let note = tp
        .path
        .notes
        .iter()
        .find(|n| n.starts_with(R_PLANE_ON_HOLE_TOP_NOTE))
        .expect("the R plane sits on the hole top: the note fires");
    assert!(
        note.contains("top Z 10.000"),
        "the note must tell the true floor (Z10.000), not the stock's top (Z30.000): {note}"
    );
}
/// What stands ahead of the drills. `Face` and `Pocket` cut the round down
/// to that Z; `Raw` leaves the stock at Z30.
enum Ahead {
    Raw,
    Face(f64),
    Pocket(f64),
}

/// The second cycle. A tap names its catalog tool. `places` above 1 puts
/// the cycle in a linear folder along `dir` with `spacing` between places.
struct Second {
    dia: f64,
    at: Point2,
    /// The mouth the cycle starts from. A faced or pocketed hole starts
    /// on that floor; a raw hole starts on the stock top.
    entry: f64,
    floor: f64,
    r: f64,
    tap: Option<&'static str>,
    places: u32,
    /// The folder's step, used when `places` is above 1.
    spacing: f64,
    dir: [f64; 3],
}

fn face_params(cut: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 6.0,
        clearance_z: Height::fixed(60.0),
        cut_z: Height::fixed(cut),
        top_z: Some(Height::fixed(STOCK_TOP)),
        stepdown: Some(2.0),
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn pocket_params(cut: f64) -> OpParams {
    OpParams::Pocket {
        floor_stock: 0.0,
        blend_radius: None,
        rest: None,
        links: camcraft_app::links::Links::PLANAR,
        stepover: 6.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(60.0),
        retract_z: None,
        top_z: Height::fixed(STOCK_TOP),
        bottom_z: Height::fixed(cut),
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: 0.4,
        blend_turns: false,
        corner_relief: Default::default(),
        tilt: None,
        pass_start: Default::default(),
        picks: Default::default(),
    }
}

/// A tap with the catalog's pitch and kind, and a shank no wider than the
/// thread, so the holder law is not what the row is asking.
fn tap_tool(name: &str) -> Tool {
    let src = catalog_tool(name);
    Tool {
        flute_len: 40.0,
        shank_d: src.diameter,
        shank_len: 30.0,
        holder_d: src.diameter,
        holder_len: 20.0,
        ..src
    }
}

/// One program on the 100 x 30 upright round: an optional Face or Pocket,
/// one pilot hole, then the second cycle. The pilot's own R plane sits 2 mm
/// over the surface it enters, so the pilot itself is not the row under
/// test. `None` for the pilot is a program with no hole ahead.
fn program(
    ahead: Ahead,
    pilot: Option<(f64, Point2, f64)>,
    second: Second,
) -> Result<World, String> {
    program_on(
        ahead,
        pilot,
        second,
        StockShape::Cylinder {
            diameter: 2.0 * STOCK_R,
            height: STOCK_TOP,
        },
        Default::default(),
    )
}

/// One program on a round bar lying on its side (#9850 review, the lying
/// rows): a `dia` x `height` cylinder laid along X, its axis at Z0 and its
/// top at Z dia/2, placed as the thread-entry fixture places one. A lying
/// bar is not an upright round: the credit and the exact proofs are the
/// upright round's, and the lying stock keeps the grid's read.
fn lying_program(
    ahead: Ahead,
    pilot: Option<(f64, Point2, f64)>,
    second: Second,
    dia: f64,
    height: f64,
) -> Result<World, String> {
    let at = Location {
        pos: Point3::new(-0.5 * height, 0.0, 0.0),
        rot: quat_from_euler(0.0, std::f64::consts::FRAC_PI_2, 0.0),
    };
    program_on(ahead, pilot, second, StockShape::Cylinder { diameter: dia, height }, at)
}

/// One program on the stock `shape` placed at `at`: an optional Face or
/// Pocket, one pilot hole, then the second cycle.
fn program_on(
    ahead: Ahead,
    pilot: Option<(f64, Point2, f64)>,
    second: Second,
    shape: StockShape,
    at: Location,
) -> Result<World, String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, shape, at).expect("stock"));
    h.execute(
        &world,
        AddTool::new(&world, "Mill", catalog_tool("EM-1000-4FL")).expect("mill"),
    );
    let surface = match ahead {
        Ahead::Raw => STOCK_TOP,
        Ahead::Face(z) => {
            add(&world, &mut h, "Face1", "Mill", face_params(z))
                .map_err(|e| format!("Face1: {e}"))?;
            z
        }
        Ahead::Pocket(z) => {
            add(&world, &mut h, "Pocket1", "Mill", pocket_params(z))
                .map_err(|e| format!("Pocket1: {e}"))?;
            z
        }
    };
    if let Some((dia, at, floor)) = pilot {
        h.execute(
            &world,
            AddTool::new(&world, "PilotBit", drill_tool(dia)).expect("pilot tool"),
        );
        add(
            &world,
            &mut h,
            "Hole1",
            "PilotBit",
            drill_op(at, dia / 2.0, surface, floor, surface + 2.0),
        )
        .map_err(|e| format!("Hole1 ({dia} mm): {e}"))?;
    }
    let (tool_name, tool) = match second.tap {
        Some(name) => ("Tap", tap_tool(name)),
        None => ("Dive", drill_tool(second.dia)),
    };
    h.execute(
        &world,
        AddTool::new(&world, tool_name, tool).expect("second tool"),
    );
    let mut params = drill_op(
        second.at,
        second.dia / 2.0,
        second.entry,
        second.floor,
        second.r,
    );
    if second.tap.is_some() {
        let OpParams::Drill {
            cycle,
            feed,
            plunge_feed,
            ..
        } = &mut params
        else {
            unreachable!("a drill")
        };
        (*cycle, *feed, *plunge_feed) = (CycleChoice::Tap, 500.0, 500.0);
    }
    let op = CreateOperation::new(&world, "Second", tool_name, SrcRef::Stock, params)
        .map_err(|e| format!("create Second: {e:?}"))?;
    h.execute(&world, op);
    if second.places > 1 {
        let kind = PatternKind::Linear {
            dir: second.dir,
            count: second.places,
            spacing: second.spacing,
        };
        h.execute(
            &world,
            CreatePatternFolder::new(&world, &kind, Default::default(), &["Second".to_owned()])
                .expect("folder"),
        );
    }
    super::generate(&world, &mut h, "Second")?;
    Ok(world)
}

fn second_at(
    dia: f64,
    at: Point2,
    entry: f64,
    r: f64,
    tap: Option<&'static str>,
    places: u32,
) -> Second {
    Second {
        dia,
        at,
        entry,
        floor: FLOOR,
        r,
        tap,
        places,
        spacing: 10.0,
        dir: [1.0, 0.0, 0.0],
    }
}

/// `posts`: the cycle exists, no rapid-in-stock warning, the post gate
/// open. `generates`: the cycle exists (the review's tap and folder rows
/// then asked the post to regenerate an earlier op; that is not an R
/// plane refusal). `refused`: the R plane law refuses by name.
fn expect_row(name: &str, res: Result<World, String>, kind: &str) -> Option<String> {
    match (kind, res) {
        ("posts", Ok(world)) => {
            let tp =
                model::toolpath_of(&world, &model::find_by_name(&world, "Second").expect("op"))
                    .expect("path");
            let rapid = tp
                .warnings
                .iter()
                .any(|w| matches!(w, Warning::RapidInStock { .. }));
            let gate = posting::post_setup_unwritten(&world);
            println!(
                "row {name}: posts (rapid warning: {rapid}, post gate: {})",
                if gate.is_ok() { "open" } else { "closed" }
            );
            if rapid || gate.is_err() {
                Some(format!(
                    "{name}: rapid warning: {rapid}, post gate: {}",
                    gate.err().unwrap_or_default()
                ))
            } else {
                None
            }
        }
        ("generates", Ok(_)) => {
            println!("row {name}: generates");
            None
        }
        ("refused", Err(e)) if e.contains("R plane") => {
            println!("row {name}: refused - {e}");
            None
        }
        ("posts" | "generates", Err(e)) => {
            Some(format!("{name}: refused, but the rapid is in air - {e}"))
        }
        ("refused", Ok(_)) => Some(format!("{name}: posted, but metal still stands over R")),
        ("refused", Err(e)) => Some(format!(
            "{name}: refused by another law, not the R plane's - {e}"
        )),
        _ => Some(format!("{name}: unknown expectation {kind}")),
    }
}

/// The five jobs the probe found clear on `main` and refused on this head,
/// plus the control in the same table. Stock 100 x 30. The faced holes
/// start on the faced top (Z20) and their R plane is Z21. The rim job has
/// no Face: R is Z32, over the stock top, so nothing stands over it.
#[test]
fn the_probe_clear_jobs_are_not_refused() {
    let o = Point2::new(0.0, 0.0);
    let faced = 20.0;
    let r = 21.0;
    let rows: Vec<(&str, Result<World, String>, &str)> = vec![
        (
            "drill 6.8 then drill 10, same centre, after a Face",
            program(
                Ahead::Face(faced),
                Some((6.8, o, 0.0)),
                second_at(10.0, o, faced, r, None, 1),
            ),
            "posts",
        ),
        (
            "drill 6.8 then tap M8, same centre, after a Face",
            program(
                Ahead::Face(faced),
                Some((6.8, o, 0.0)),
                second_at(8.0, o, faced, r, Some("TAP-M8"), 1),
            ),
            "generates",
        ),
        (
            "drill 6 at X0 then drill 6 at X5, after a Face",
            program(
                Ahead::Face(faced),
                Some((6.0, o, 0.0)),
                second_at(6.0, Point2::new(5.0, 0.0), faced, r, None, 1),
            ),
            "posts",
        ),
        (
            "drill 6 at X-20 then drill 6 at X10 in a folder of 2, after a Face",
            program(
                Ahead::Face(faced),
                Some((6.0, Point2::new(-20.0, 0.0), 0.0)),
                // The folder's two places are X-20 and X10: the cycle starts
                // at the pilot's place and steps 30 mm along +X.
                Second {
                    dia: 6.0,
                    at: Point2::new(-20.0, 0.0),
                    entry: faced,
                    floor: FLOOR,
                    r,
                    tap: None,
                    places: 2,
                    spacing: 30.0,
                    dir: [1.0, 0.0, 0.0],
                },
            ),
            "generates",
        ),
        (
            "rim, drill 5.9 then drill 6, R over the stock top",
            program(
                Ahead::Raw,
                Some((5.9, spot(DEEPS[0]), 0.0)),
                second_at(6.0, spot(DEEPS[0]), STOCK_TOP, 32.0, None, 1),
            ),
            "posts",
        ),
        (
            "control, no Face: drill 6.8 then drill 10 with R21",
            program(
                Ahead::Raw,
                Some((6.8, o, 0.0)),
                second_at(10.0, o, STOCK_TOP, r, None, 1),
            ),
            "refused",
        ),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(name, res, kind)| expect_row(name, res, kind))
        .collect();
    assert!(wrong.is_empty(), "the probe's jobs:\n{}", wrong.join("\n"));
}

/// Rows 1 to 6 of the pre-read (comment 8195349583). Round 100 x 30, holes
/// at the centre unless a row names another place. A cut ahead that leaves
/// the disc in air is credited; the two controls keep metal over R.
#[test]
fn the_pre_read_rows_credit_a_cut_ahead() {
    let o = Point2::new(0.0, 0.0);
    let face = 28.0;
    let rows: Vec<(&str, Result<World, String>, &str)> = vec![
        (
            "Face to Z28, drill 5, drill 6 with R Z29",
            program(
                Ahead::Face(face),
                Some((5.0, o, 0.0)),
                second_at(6.0, o, face, 29.0, None, 1),
            ),
            "posts",
        ),
        (
            "Face to Z28, drill 5, tap M6 with R Z29",
            program(
                Ahead::Face(face),
                Some((5.0, o, 0.0)),
                second_at(6.0, o, face, 29.0, Some("TAP-M6"), 1),
            ),
            "generates",
        ),
        (
            "Pocket to Z20, drill 5, drill 6 with R Z22",
            program(
                Ahead::Pocket(20.0),
                Some((5.0, o, 0.0)),
                second_at(6.0, o, 20.0, 22.0, None, 1),
            ),
            "posts",
        ),
        (
            "Face to Z28, a 6 mm hole 5 mm beside the centre, drill 6 at the centre with R Z29",
            program(
                Ahead::Face(face),
                Some((6.0, Point2::new(5.0, 0.0), 0.0)),
                second_at(6.0, o, face, 29.0, None, 1),
            ),
            "posts",
        ),
        (
            "control: drill 5 then drill 6 with R Z29, no Face",
            program(
                Ahead::Raw,
                Some((5.0, o, 0.0)),
                second_at(6.0, o, STOCK_TOP, 29.0, None, 1),
            ),
            "refused",
        ),
        (
            "control: Face to Z28, then the 5.9 mm rim limit",
            program(
                Ahead::Face(face),
                Some((5.9, spot(DEEPS[0]), 0.0)),
                second_at(6.0, spot(DEEPS[0]), R_PLANE, R_PLANE, None, 1),
            ),
            "refused",
        ),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(name, res, kind)| expect_row(name, res, kind))
        .collect();
    assert!(wrong.is_empty(), "the pre-read rows:\n{}", wrong.join("\n"));
}

/// The review's upright rim rows (#9850, P1a P1f P1g P4c2): jobs `main`
/// posts or generates that the first rework head refused. Each clears the
/// crossing by an exact proof of the upright round (`r_plane`): the grid's
/// peak at or under R after the Face (P1a P1g), the disc wholly inside the
/// cylinder with the grid's read at or under R (P1f), or the disc wholly
/// outside the cylinder, in air (P4c2).
#[test]
fn the_upright_rim_holes_post_what_main_posts() {
    let o = Point2::new(0.0, 0.0);
    let (s, c) = DEG.to_radians().sin_cos();
    let inward = [-c, -s, 0.0];
    let rows: Vec<(&str, Result<World, String>, &str)> = vec![
        (
            "P1a: Face to Z10, 5.9 pilot at the rim spot, 6 mm drill at R Z12",
            program(
                Ahead::Face(10.0),
                Some((5.9, spot(DEEPS[0]), 0.0)),
                second_at(6.0, spot(DEEPS[0]), 10.0, R_PLANE, None, 1),
            ),
            "posts",
        ),
        (
            "P1f: Face to Z20, 5 mm pilot at X46.8, 6 mm drill at R Z21",
            program(
                Ahead::Face(20.0),
                Some((5.0, Point2::new(46.8, 0.0), 0.0)),
                second_at(6.0, Point2::new(46.8, 0.0), 20.0, 21.0, None, 1),
            ),
            "posts",
        ),
        (
            "P1g: Face to Z10, 6 mm pilot at the centre, 6 mm drill at the rim spot in a folder of 2 inward",
            program(
                Ahead::Face(10.0),
                Some((6.0, o, 0.0)),
                Second {
                    dia: 6.0,
                    at: spot(DEEPS[0]),
                    entry: 10.0,
                    floor: FLOOR,
                    r: R_PLANE,
                    tap: None,
                    places: 2,
                    spacing: 10.0,
                    dir: inward,
                },
            ),
            "generates",
        ),
        (
            "P4c2: raw, 10 mm pilot at the rim spot to Z8, 6 mm drill outside the round at R Z12",
            program(
                Ahead::Raw,
                Some((10.0, spot(DEEPS[0]), 8.0)),
                second_at(6.0, Point2::new(7.290, 52.695), STOCK_TOP, 12.0, None, 1),
            ),
            "posts",
        ),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(name, res, kind)| expect_row(name, res, kind))
        .collect();
    assert!(wrong.is_empty(), "the review's upright rim rows:\n{}", wrong.join("\n"));
}

/// The review's lying-bar rows (#9850, P2a P2c P2d): a bar lying on its
/// side is not an upright round, so the credit and the exact proofs are
/// not its - the lying stock keeps the grid's read, and every row behaves
/// as `main` does (the prior grid, lowered by the Face, clears the R plane).
#[test]
fn the_lying_bar_keeps_the_grid_read() {
    let rows: Vec<(&str, Result<World, String>, &str)> = vec![
        (
            "P2a: lying D40x60, Face to Z14, 5 mm pilot and 6 mm drill at (0, 8), R Z15",
            lying_program(
                Ahead::Face(14.0),
                Some((5.0, Point2::new(0.0, 8.0), 0.0)),
                second_at(6.0, Point2::new(0.0, 8.0), 14.0, 15.0, None, 1),
                40.0,
                60.0,
            ),
            "posts",
        ),
        (
            "P2c: lying D20x60, Face to Z6, 10.2 mm pilot at the centreline, 12 mm drill at R Z7",
            lying_program(
                Ahead::Face(6.0),
                Some((10.2, Point2::new(0.0, 0.0), 0.0)),
                Second {
                    dia: 12.0,
                    at: Point2::new(0.0, 0.0),
                    entry: 6.0,
                    floor: 0.0,
                    r: 7.0,
                    tap: None,
                    places: 1,
                    spacing: 10.0,
                    dir: [1.0, 0.0, 0.0],
                },
                20.0,
                60.0,
            ),
            "posts",
        ),
        (
            "P2d: lying D40x60, Face to Z14, 5 mm pilot and M6 tap at (0, 8), R Z15",
            lying_program(
                Ahead::Face(14.0),
                Some((5.0, Point2::new(0.0, 8.0), 0.0)),
                Second {
                    dia: 6.0,
                    at: Point2::new(0.0, 8.0),
                    entry: 14.0,
                    floor: FLOOR,
                    r: 15.0,
                    tap: Some("TAP-M6"),
                    places: 1,
                    spacing: 10.0,
                    dir: [1.0, 0.0, 0.0],
                },
                40.0,
                60.0,
            ),
            "generates",
        ),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(name, res, kind)| expect_row(name, res, kind))
        .collect();
    assert!(wrong.is_empty(), "the review's lying-bar rows:\n{}", wrong.join("\n"));
}

/// The review's folder-note rows (#9850, P3b P3c): the credit stands only
/// when EVERY place of the folder shows its carrying hole. One place
/// without a hole blocks the credit for the whole row, so the read stays
/// the grid's and the note names the grid's true floor - not one covered
/// place's floor credited for the whole folder.
#[test]
fn the_folder_note_names_the_true_floor_for_every_place() {
    // P3b: Face to Z10, a 10 mm hole at X10 to Z0, then a 6 mm cycle at
    // the centre in a folder of 2 along +X: one copy (at X10) stands in
    // the hole, the other (at X0) does not - the read stays Z10 and the
    // note names it.
    let world = program(
        Ahead::Face(10.0),
        Some((10.0, Point2::new(10.0, 0.0), 0.0)),
        Second {
            dia: 6.0,
            at: Point2::new(0.0, 0.0),
            entry: 10.0,
            floor: FLOOR,
            r: 10.0,
            tap: None,
            places: 2,
            spacing: 10.0,
            dir: [1.0, 0.0, 0.0],
        },
    )
    .expect("the cycle posts: the R plane sits on the grid's read");
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Second").expect("op")).expect("path");
    let note = tp
        .path
        .notes
        .iter()
        .find(|n| n.starts_with(R_PLANE_ON_HOLE_TOP_NOTE))
        .expect("the R plane sits on the hole top: the note fires");
    assert!(
        note.contains("top Z 10.000"),
        "the note must tell the grid's true floor (Z10.000), not one place's hole floor: {note}"
    );

    // P3c: Face to Z20, a 10 mm hole at X10 to Z10, then a 6 mm cycle at
    // the centre in a folder of 2 along +X at R Z20: place 1 shows the
    // hole at its Z10 floor, place 2 does not - the read stays Z20 and
    // the note names it, not Z10.
    let world = program(
        Ahead::Face(20.0),
        Some((10.0, Point2::new(10.0, 0.0), 10.0)),
        Second {
            dia: 6.0,
            at: Point2::new(0.0, 0.0),
            entry: 20.0,
            floor: FLOOR,
            r: 20.0,
            tap: None,
            places: 2,
            spacing: 10.0,
            dir: [1.0, 0.0, 0.0],
        },
    )
    .expect("the cycle posts: the R plane sits on the grid's read");
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Second").expect("op")).expect("path");
    let note = tp
        .path
        .notes
        .iter()
        .find(|n| n.starts_with(R_PLANE_ON_HOLE_TOP_NOTE))
        .expect("the R plane sits on the hole top: the note fires");
    assert!(
        note.contains("top Z 20.000"),
        "the note must tell the grid's true floor (Z20.000), not one place's hole floor (Z10.000): {note}"
    );
}
