//! The 2D Pocket's start and exit picks (#3325) through the application:
//! the first ring descends at the start pick, and the operation ends at
//! the exit pick. A module of the `start_exit_shared` suite.

use super::*;

const MILL: &str = "EM-0600-4FL";

/// A 10 mm square block (z 0..10) in a 40 x 40 box of stock, with a
/// 6 mm end mill: the pocket clears the stock round the block.
fn block_world() -> flecs_ecs::prelude::World {
    use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
    use camcraft_app::geometry::{cube, Point3};
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("block", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
    let shape = camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 };
    h.execute(&world, SetStock::new(&world, shape, camcraft_app::schema::Location::default()).expect("stock"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog mill");
    h.execute(&world, AddTool::new(&world, MILL, t).expect("tool"));
    world
}

type Pick = Option<(f64, f64)>;

/// Rings round the block, two levels (z 6 and z 2), plunge entry.
fn pocket(start: Pick, exit: Pick) -> camcraft_app::schema::Operation {
    let pick = |(x, y)| camcraft_app::path_picks::PathPick::xy(Point2::new(x, y));
    let mut params = camcraft_app::operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { entry, stepdown, top_z, bottom_z, clearance_z, picks, .. } = &mut params {
        *entry = camcraft_app::machining3d::Entry3D::Plunge;
        *stepdown = 4.0;
        *top_z = Height::fixed(10.0);
        *bottom_z = Height::fixed(2.0);
        *clearance_z = Height::fixed(25.0);
        *picks = camcraft_app::path_picks::PathPicks { start: start.map(pick).into_iter().collect(), exit: exit.map(pick).into_iter().collect(), tabs: Vec::new() };
    }
    camcraft_app::schema::Operation {
        tool: MILL.into(),
        src: camcraft_app::operation::SrcRef::Entity("block".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    }
}

/// Where each level's first cut starts, and where its last cut ends.
fn level_ends(t: &camcraft_app::cl::Toolpath) -> Vec<(f64, Point2, Point2)> {
    let mut out: Vec<(f64, Point2, Point2)> = Vec::new();
    for m in t.moves.iter().filter(|m| m.kind == camcraft_app::cl::MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9) {
        let (from, to) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        match out.iter_mut().find(|(z, _, _)| (z - m.from.z).abs() < 1e-6) {
            Some(level) => level.2 = to,
            None => out.push((m.from.z, from, to)),
        }
    }
    out
}

fn near(a: Point2, x: f64, y: f64) -> bool {
    (a.x - x).hypot(a.y - y) < 0.05
}

#[test]
fn pocket_starts_and_ends_at_the_picks() {
    let world = block_world();
    let generate = |op| camcraft_app::operation::generate(&world, &op, "").map(|(t, _)| t);
    // The pocket clears the stock round the block; the first ring lies
    // 3 mm off the block wall (the tool radius), at (8, 0).
    let auto = generate(pocket(None, None)).expect("the automatic pocket");
    let t = generate(pocket(Some((8.0, 0.0)), None)).expect("the picked start");
    for (z, _, _) in level_ends(&t) {
        let dive = t
            .moves
            .iter()
            .find(|m| m.kind == camcraft_app::cl::MoveKind::Plunge && (m.to.z - z).abs() < 1e-6)
            .map(|m| m.to);
        assert!(dive.is_some_and(|d| near(Point2::new(d.x, d.y), 8.0, 0.0)), "Z {z}: the level descends at the start pick: {dive:?}");
    }
    // The exit, on the last ring of the automatic plan, opposite its end.
    let end = level_ends(&auto).last().map(|l| l.2).expect("a level");
    let want = (-end.x, -end.y);
    let t = generate(pocket(None, Some(want))).expect("the picked exit");
    let got = level_ends(&t).last().map(|l| l.2).expect("a level");
    assert!((got.x - want.0).hypot(got.y - want.1) < 6.0 * 1.5, "the cut leaves beside the exit: {got:?} for {want:?}");
    assert!(got != end, "the exit moved: {got:?}");
    // Without a pick the path is the automatic one, move for move.
    assert_eq!(generate(pocket(None, None)).expect("again"), auto, "no pick is the automatic path");
}

#[test]
fn pocket_refuses_an_impossible_pick_by_name() {
    let world = block_world();
    let e = camcraft_app::operation::generate(&world, &pocket(Some((60.0, 60.0)), None), "").err().map(|e| format!("{e:?}"));
    assert!(e.as_deref().is_some_and(|m| m.contains("start point (60.000, 60.000)") && m.contains("2D Pocket")), "{e:?}");
}

#[test]
fn pocket_refuses_a_pick_with_rest_machining_by_name() {
    let world = block_world();
    let mut op = pocket(Some((8.0, 0.0)), None);
    if let OpParams::Pocket { rest, .. } = &mut op.params {
        *rest = Some(camcraft_app::machining2d::RestParams { source: camcraft_app::machining2d::RestSource::EnteredTool, previous_tool_diameter: 12.0, previous_corner_radius: 0.0, previous_stock_to_leave: 0.0, allowance: 1.0 });
    }
    let e = camcraft_app::operation::generate(&world, &op, "").err().map(|e| format!("{e:?}"));
    assert!(e.as_deref().is_some_and(|m| m.contains("2D Pocket") && m.contains("Rest machining")), "{e:?}");
    // The command door refuses the pair too, in the same words.
    let mut s = job();
    let (err, r) = call(&mut s, "add_operation", json!({ "kind": "2D Pocket", "tool": "EM-1000-4FL", "name": "Pk" }));
    assert!(!err, "{r}");
    let patch = json!({ "name": "Pk", "params": { "rest": { "previous_tool_diameter": 12.0, "previous_corner_radius": 0.0, "previous_stock_to_leave": 0.0, "allowance": 1.0 }, "picks": { "start": [[8.0, 0.0]] } } });
    let (err, r) = call(&mut s, "edit_operation", patch);
    let text = r.to_string();
    assert!(err && text.contains("2D Pocket") && text.contains("Rest machining"), "rest with a pick is refused by name: {text}");
}

#[test]
fn pocket_picks_ride_edit_operation_and_undo_restores_them() {
    let mut s = job();
    let (err, r) = call(&mut s, "add_operation", json!({ "kind": "2D Pocket", "tool": "EM-1000-4FL", "name": "Pk" }));
    assert!(!err, "{r}");
    let patch = json!({ "name": "Pk", "params": { "picks": { "start": [[12.25, 5.75]], "exit": [[-7.75, 3.25]] } } });
    let (err, r) = call(&mut s, "edit_operation", patch);
    assert!(!err, "the 2D Pocket takes both picks: {r}");
    let held = |s: &mut Server| call(s, "get_job", json!({})).1.to_string();
    let text = held(&mut s);
    assert!(text.contains("12.25") && text.contains("-7.75"), "the job carries the picks: {text:.600}");
    assert!(!call(&mut s, "undo", json!({})).0);
    assert!(!held(&mut s).contains("12.25"), "undo restores the automatic entry");
    assert!(!call(&mut s, "redo", json!({})).0);
    assert!(held(&mut s).contains("12.25"), "redo states the picks again");
    let reply = s.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} })).expect("an answer");
    let doc = reply["result"]["tools"]
        .as_array()
        .and_then(|t| t.iter().find(|t| t["name"] == "edit_operation"))
        .map(|t| t["inputSchema"]["properties"]["params"]["description"].as_str().unwrap_or_default().to_owned())
        .unwrap_or_default();
    assert!(doc.contains("2D Pocket"), "the schema names the pocket kind: {doc}");
}