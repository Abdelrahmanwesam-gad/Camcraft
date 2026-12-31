//! The delta rows of review 6567953595 (#9850): the probes `P3` to `P6`
//! that the per-place rework had to turn. `P3` posts once each place's
//! read answers its own material; `P4` refuses once a disabled Copy 1's
//! pocket clears no enabled place; `P5`/`P6` refuse once Place 1's ear
//! and air corner clear no other place; `P6d`/`P6e` keep the
//! outside-AABB controls refusing. The harness is `rim_hole_program_9850.rs`.
//!
//! Provenance: the review's own probes; our own synthetic fixture; no
//! vendor material.
//!
//! Gate map (#9850): covers app::operation (drill_reach, drill_top,
//! drill_prior), app::rest (copies, pilots, highest).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{
    AddTool, CreateOperation, CreatePatternFolder, History, ImportModel, SetPatternInstanceEnabled,
    SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::links::Links;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::PatternKind;
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::catalog_tool;
use super::rim_hole_dive_9337::{add, drill_op, drill_tool, spot, FLOOR, R_PLANE, STOCK_R, STOCK_TOP};
use super::rim_hole_program_9850::{expect_row, program, Ahead, Second};

/// The partial circular pocket of the review's `P3b` and `P4` rows: a
/// disk of `radius` at `centre`, cut from the stock top down to `floor`.
fn circular(centre: Point2, radius: f64, floor: f64) -> OpParams {
    OpParams::Circular {
        center: centre, radius, vault: false, pass_start: Default::default(),
        stepover: 4.0, stock_to_leave: 0.0, clearance_z: Height::fixed(60.0),
        retract_z: None, top_z: Height::fixed(STOCK_TOP), bottom_z: Height::fixed(floor),
        stepdown: 5.0, feed: 1200.0, plunge_feed: 300.0, climb: true,
        entry: Entry3D::Plunge, helix_radius: 1.0, links: Links::PLANAR,
        tilt: None, picks: Default::default(),
    }
}

/// One delta row on the 100 x 30 upright round: the optional low part
/// ear under Place 1, the optional pilot hole (the drill that arms the
/// R plane law), the optional pocket `Circ1` (`centre`, `radius`,
/// `floor`, in the folder or not), then the 6 mm `Second` at
/// `second_at` in a 2-place linear folder along `dir` with `spacing`
/// between places. `disable_copy1` turns Copy 1 off. The result is the
/// world after `Second`'s generation, or the text of the refusal.
#[allow(clippy::too_many_arguments)]
fn delta_row(
    ear: bool,
    pilot: Option<(f64, Point2, f64)>,
    circ: Option<(Point2, f64, f64, bool)>,
    second_at: Point2,
    entry: f64,
    r: f64,
    dir: [f64; 3],
    spacing: f64,
    disable_copy1: bool,
) -> Result<World, String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Cylinder {
                diameter: 2.0 * STOCK_R,
                height: STOCK_TOP,
            },
            Default::default(),
        )
        .expect("stock"),
    );
    if ear {
        // The review's low ear: Z0 to Z10 under Place 1, outside the round.
        h.execute(
            &world,
            ImportModel::from_mesh("part", cube(Point3::new(55.0, -5.0, 0.0), Point3::new(65.0, 5.0, 10.0))),
        );
    }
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
            drill_op(at, dia / 2.0, STOCK_TOP, floor, STOCK_TOP + 2.0),
        )
        .map_err(|e| format!("Hole1: {e}"))?;
    }
    if let Some((centre, radius, floor, _)) = circ {
        h.execute(
            &world,
            AddTool::new(&world, "Mill", catalog_tool("EM-1000-4FL")).expect("mill"),
        );
        add(&world, &mut h, "Circ1", "Mill", circular(centre, radius, floor))
            .map_err(|e| format!("Circ1: {e}"))?;
    }
    h.execute(
        &world,
        AddTool::new(&world, "Dive", drill_tool(6.0)).expect("second tool"),
    );
    let op = CreateOperation::new(
        &world,
        "Second",
        "Dive",
        SrcRef::Stock,
        drill_op(second_at, 3.0, entry, FLOOR, r),
    )
    .map_err(|e| format!("create Second: {e:?}"))?;
    h.execute(&world, op);
    // An in-folder pocket is copied with the cycle; an outside pocket stays a base operation.
    let members: Vec<String> = match circ {
        Some((_, _, _, true)) => vec!["Circ1".to_owned(), "Second".to_owned()],
        _ => vec!["Second".to_owned()],
    };
    create_folder(&world, &mut h, &members, dir, spacing)?;
    if disable_copy1 {
        // Copy 1 stays a phantom of the merged grid: the law reads the enabled copies alone.
        let key = folder_of_member(&world, "Second").map(|(k, _)| k).expect("the folder holds Second");
        h.execute(&world, SetPatternInstanceEnabled::new(&world, &key, 1, false).expect("disable copy 1"));
    }
    super::generate(&world, &mut h, "Second")?;
    // The folder re-pins the program rows (the harness's staleness law):
    // regenerate the earlier operations and the cycle, in program order,
    // so a posting row posts as `main` posts it.
    if pilot.is_some() {
        super::generate(&world, &mut h, "Hole1").map_err(|e| format!("Hole1 regenerated: {e}"))?;
    }
    if circ.is_some() {
        super::generate(&world, &mut h, "Circ1").map_err(|e| format!("Circ1 regenerated: {e}"))?;
    }
    super::generate(&world, &mut h, "Second").map_err(|e| format!("Second regenerated: {e}"))?;
    Ok(world)
}

fn create_folder(
    world: &World,
    h: &mut History,
    members: &[String],
    dir: [f64; 3],
    spacing: f64,
) -> Result<(), String> {
    let kind = PatternKind::Linear {
        dir,
        count: 2,
        spacing,
    };
    h.execute(
        world,
        CreatePatternFolder::new(world, &kind, Default::default(), members).expect("folder"),
    );
    Ok(())
}

/// The row must refuse at `place` by the R plane law (uncut metal, or a hole that does not carry).
fn expect_place(name: &str, res: Result<World, String>, place: u32) {
    let want = format!("place {place}");
    match res {
        Err(e) if e.contains("R plane") => {
            assert!(e.contains(&want), "{name}: the refusal must name {want}: {e}");
            println!("{name}: refused at {want}");
        }
        Err(e) => panic!("{name}: refused by another law, not the R plane's - {e}"),
        Ok(_) => panic!("{name}: posted, but metal still stands over the place"),
    }
}

/// P3a of the review: the fully faced round, `Hole1` at the centre and
/// the wide folder (spacing 80) - Place 2 at (-20, 0) sits on the faced
/// Z20, under the R plane 21. The double shift read (0, 0)-side air at
/// Z30 and refused; each place's own read answers Z20 and the row posts.
/// The control without the pilot posts as `main` posts it.
#[test]
fn a_faced_round_with_a_wide_folder_posts_with_the_hole_ahead() {
    let o = Point2::new(0.0, 0.0);
    let second = || Second {
        dia: 6.0,
        at: Point2::new(60.0, 0.0),
        entry: 20.0,
        floor: FLOOR,
        r: 21.0,
        tap: None,
        places: 2,
        spacing: 80.0,
        dir: [-1.0, 0.0, 0.0],
    };
    let wrong: Vec<String> = [
        ("P3a", program(Ahead::Face(20.0), Some((6.0, o, 0.0)), second()), "posts"),
        ("P3a control", program(Ahead::Face(20.0), None, second()), "posts"),
    ]
    .into_iter()
    .filter_map(|(name, res, kind)| expect_row(name, res, kind))
    .collect();
    assert!(wrong.is_empty(), "the probe's jobs:\n{}", wrong.join("\n"));
}

/// P3b of the review: the partial pocket at (30, 0) (Z30 to Z20) under
/// Place 2. The double shift read (0, 0) outside the pocket at Z30 and
/// refused; Place 2's own read answers the pocket floor Z20, under the
/// R plane 21, and the row posts.
#[test]
fn a_partial_pocket_under_a_place_posts_with_the_hole_ahead() {
    let res = delta_row(
        false,
        Some((6.0, Point2::new(0.0, 0.0), 0.0)),
        Some((Point2::new(30.0, 0.0), 12.0, 20.0, false)),
        Point2::new(60.0, 0.0),
        20.0,
        21.0,
        [-1.0, 0.0, 0.0],
        30.0,
        false,
    );
    if let Some(e) = expect_row("P3b", res, "posts") {
        panic!("P3b: {e}");
    }
}

/// P4a of the review: `Circ1` in the folder, Copy 1 disabled. The
/// phantom cut at (30, 0) lowered the merged read to Z10 under Place 2,
/// which stands on uncut Z30; the merged grid answers the folder's
/// question, not a place's. Place 2 must refuse.
#[test]
fn a_disabled_copy_pocket_clears_no_enabled_place() {
    let at = Point2::new(60.0, 0.0);
    let res = delta_row(
        false,
        Some((6.0, at, 0.0)),
        Some((Point2::new(30.0, 0.0), 12.0, 10.0, true)),
        at,
        30.0,
        R_PLANE,
        [-1.0, 0.0, 0.0],
        30.0,
        true,
    );
    expect_place("P4a", res, 2);
}

/// P4b of the review: the same phantom at the rim - Place 2 at
/// (52.95, 0) on the rim sliver of uncut Z30, the phantom cut at (60, 0)
/// covering it in the merged read. Place 2 must refuse.
#[test]
fn a_disabled_copy_pocket_clears_no_rim_place() {
    let at = Point2::new(82.95, 0.0);
    let res = delta_row(
        false,
        Some((6.0, at, 0.0)),
        Some((Point2::new(60.0, 0.0), 12.0, 10.0, true)),
        at,
        30.0,
        R_PLANE,
        [-1.0, 0.0, 0.0],
        30.0,
        true,
    );
    expect_place("P4b", res, 2);
}

/// P5 of the review: the low Z10 part ear under Place 1 (60, 0),
/// outside the round. `on_raw` on the ear's read cleared the crossing
/// for the whole folder and skipped Place 2 on uncut Z30; a Place-1-local
/// proof clears no other place.
///
/// The ear row never reaches the folder's second pass: the ear is part
/// material the drill must not cut, the alone pass posts a path the post
/// holds (Gouge at the ear), and the module law of `operation::member`
/// stands that answer - "a refusal of the first one, or a path of it that
/// the post holds, is the answer; a folder ends no refusal and no hold."
/// So the ear row is refused at the post, never posted. The no-ear
/// control refuses at Place 2 as the review's control did.
#[test]
fn a_low_ear_under_place_one_clears_no_place_on_uncut_metal() {
    let at = Point2::new(60.0, 0.0);
    let row = |ear: bool| {
        delta_row(
            ear,
            Some((6.0, at, 0.0)),
            None,
            at,
            30.0,
            R_PLANE,
            [-1.0, 0.0, 0.0],
            60.0,
            false,
        )
    };
    // The ear row: the held alone answer generates; the post refuses it.
    let world = row(true).unwrap_or_else(|e| panic!("P5a: the held alone answer generates: {e}"));
    match super::post(&world, super::FANUC, "p5a-ear-9850") {
        Err(e) => println!("P5a (ear): the post refuses the held alone answer: {e}"),
        Ok(_) => panic!("P5a: the ear row posted - the post must hold the gouging path"),
    }
    expect_place("P5b control (no ear)", row(false), 2);
}

/// P6a of the review: Place 1 at (42, 42), an empty corner of the
/// round's dexel AABB, gives `pb = Some(-inf)`; the ungated
/// `read_at_or_under` then cleared the crossing for every place. Place 2
/// at (0, 0) on uncut Z30 must refuse.
#[test]
fn an_air_corner_place_one_clears_no_interior_place() {
    let res = delta_row(
        false,
        Some((6.0, Point2::new(42.0, 42.0), 0.0)),
        None,
        Point2::new(42.0, 42.0),
        30.0,
        R_PLANE,
        [-1.0, -1.0, 0.0],
        42.0 * std::f64::consts::SQRT_2,
        false,
    );
    expect_place("P6a", res, 2);
}

/// P6b and P6c of the review: the same air corner at Place 1, with
/// Place 2 at `spot(0.05)` and the credit's limits at that place - the
/// 5.9 mm narrow pilot (limit 1) and the 10 mm pilot that stops over
/// the R plane at Z15 (limit 2). Both rows refuse at the limits even
/// though Place 1's air corner once disarmed the whole credit.
#[test]
fn an_air_corner_with_a_narrow_or_shallow_pilot_stays_refused() {
    let p = spot(0.05);
    let dir = [p.x - 42.0, p.y - 42.0, 0.0];
    let spacing = (p.x - 42.0).hypot(p.y - 42.0);
    let narrow = delta_row(
        false,
        Some((5.9, p, 0.0)),
        None,
        Point2::new(42.0, 42.0),
        30.0,
        R_PLANE,
        dir,
        spacing,
        false,
    );
    if let Some(e) = expect_row("P6b (narrow pilot)", narrow, "refused") {
        panic!("P6b: {e}");
    }
    let shallow = delta_row(
        false,
        Some((10.0, p, 15.0)),
        None,
        Point2::new(42.0, 42.0),
        30.0,
        R_PLANE,
        dir,
        spacing,
        false,
    );
    if let Some(e) = expect_row("P6c (shallow pilot)", shallow, "refused") {
        panic!("P6c: {e}");
    }
}

/// P6d and P6e, the review's controls: Place 1 at (60, 0), outside the
/// AABB, gives no air-corner read, and both rows refused at generation
/// as intended. The controls keep refusing.
///
/// P6d refuses by the R plane's alone-pass law: Place 1 stands outside
/// the round, the alone pass reads the entry fallback and refuses at the
/// generic message. The module law of `operation::member` stands that
/// refusal ("a refusal of the first one, or a path of it that the post
/// holds, is the answer"), so the folder's second pass never runs and the
/// per-place message stays unreachable for this fixture - as it is on
/// main.
#[test]
fn the_outside_aabb_controls_still_refuse() {
    let d = delta_row(
        false,
        Some((6.0, Point2::new(42.0, 42.0), 0.0)),
        None,
        Point2::new(60.0, 0.0),
        30.0,
        R_PLANE,
        [-1.0, 0.0, 0.0],
        60.0,
        false,
    );
    match d {
        Err(e) if e.contains("R plane") => {
            println!("P6d control: refused by the R plane's alone-pass law: {e}");
        }
        Err(e) => panic!("P6d: refused by another law - {e}"),
        Ok(_) => panic!("P6d: posted, but the control must refuse"),
    }
    let p = spot(0.05);
    // The direction runs from Second's own place to the spot: the y part
    // is the spot's y alone, for Second stands at (60, 0).
    let dir = [p.x - 60.0, p.y, 0.0];
    let spacing = (p.x - 60.0).hypot(p.y);
    let e = delta_row(
        false,
        Some((5.9, p, 0.0)),
        None,
        Point2::new(60.0, 0.0),
        30.0,
        R_PLANE,
        dir,
        spacing,
        false,
    );
    if let Some(w) = expect_row("P6e control", e, "refused") {
        panic!("P6e: {w}");
    }
}
