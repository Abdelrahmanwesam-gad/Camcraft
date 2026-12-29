//! #9337: a 6 mm drill rapids down at the rim of a round stock into a hole
//! that was drilled there before. The first hole's centre stands outside the
//! round, so only a thin part of the hole is in the stock; the second drill's
//! R plane (Top, Z12) is under the stock top (Z30). The hole is open to the
//! width of the tool (6 to 10 mm first hole against the 6 mm drill), so every
//! row posts: the rapid down travels in air the program ahead cut.
//!
//! Provenance: the job of the issue; our own synthetic fixture (a 100 x 30
//! round); no vendor material.
//!
//! Gate map (#9337): covers app::operation (drill_reach, drill_top,
//! drill_prior), sim::verify (dive_proof), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{AddTool, CreateOperation, History, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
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

/// One row of the issue's table: the round, the first hole of `d1` at the
/// rim, then the 6 mm drill down to its R plane in the open hole. The result
/// of the second drill: its generation error's text, if any.
fn row(d1: f64, deep: f64) -> Result<(), String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Cylinder { diameter: 2.0 * STOCK_R, height: STOCK_TOP }, Default::default()).expect("stock"),
    );
    h.execute(&world, AddTool::new(&world, "First", drill_tool(d1)).expect("first tool"));
    h.execute(&world, AddTool::new(&world, "Dive", drill_tool(2.0 * TOOL_R)).expect("dive tool"));
    let p = spot(deep);
    // The first hole: from the stock top down through the rim sliver.
    add(&world, &mut h, "Hole1", "First", drill_op(p, d1 / 2.0, STOCK_TOP, 0.0, STOCK_TOP + 2.0))
        .map_err(|e| format!("Hole1 ({d1} mm at {deep} mm): {e}"))?;
    // The 6 mm drill, same place, R plane Z12 under the stock top Z30.
    add(&world, &mut h, "Dive1", "Dive", drill_op(p, TOOL_R, R_PLANE, FLOOR, R_PLANE))
}

/// Every row of the issue's table: the hole is open to the width of the
/// tool, so the dive posts. (#9337's Done means.)
#[test]
fn a_dive_into_a_hole_open_to_the_tool_width_posts() {
    let mut refused = Vec::new();
    for &d1 in &HOLES {
        for &deep in &DEEPS {
            match row(d1, deep) {
                Ok(()) => println!("row {d1} mm hole, {deep} mm deep: posts"),
                Err(e) => {
                    println!("row {d1} mm hole, {deep} mm deep: REFUSED - {e}");
                    refused.push((d1, deep, e));
                }
            }
        }
    }
    assert!(
        refused.is_empty(),
        "{} of {} rows of the table are refused, but the hole is open to the width of the tool:\n{}",
        refused.len(),
        HOLES.len() * DEEPS.len(),
        refused.iter().map(|(d1, deep, e)| format!("  {d1} mm hole, {deep} mm: {e}")).collect::<Vec<_>>().join("\n")
    );
}