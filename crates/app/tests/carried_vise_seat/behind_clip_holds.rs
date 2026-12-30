//! #10010: steel in the stock that a setup takes over, behind an own stock in the same hold. Each job is held,
//! by the chain of the rest, by the uncut block or by the body of the simulation.
//! Provenance: our own fixtures.

use super::*;
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;

pub(super) type Job = (World, History);

/// `n` setups on one block, one after the other, all in the first hold. The part and the block, and three tools.
pub(super) fn chain(n: usize, mesh: Mesh, block: StockShape) -> Job {
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    h.execute(&world, SetStock::new(&world, block, Location::default()).expect("stock"));
    for name in [TOOL, "DR-0400", "DR-0200"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    for i in 1..=n {
        let before = (i > 1).then(|| format!("Setup{}", i - 1));
        h.execute(&world, CreateSetup::new(&world, Some(&format!("Setup{i}")), before.as_deref()).expect("setup"));
    }
    (world, h)
}

pub(super) fn slab(half: [f64; 2], low: f64, high: f64) -> Mesh {
    cube(Point3::new(-half[0], -half[1], low), Point3::new(half[0], half[1], high))
}

pub(super) fn boxed(dx: f64, dy: f64, dz: f64) -> StockShape {
    StockShape::Box { dx, dy, dz }
}

pub(super) fn block_at(j: &mut Job, setup: &str, shape: StockShape, z: f64) {
    activate(&j.0, &mut j.1, setup);
    j.1.execute(&j.0, SetStock::new(&j.0, shape, at(0.0, 0.0, z)).expect("a block"));
}

fn turned(j: &mut Job, setup: &str) {
    j.1.execute(&j.0, AlignPartToSetup::preset(&j.0, setup, AlignPreset::FlipX).expect("turn"));
}

fn takes(j: &mut Job, setup: &str) {
    assert!(pick(&j.0, &mut j.1, setup, StockSource::FromPrevious), "{setup}");
}

pub(super) fn face_in(j: &mut Job, setup: &str, name: &str, z: f64) {
    activate(&j.0, &mut j.1, setup);
    let mut p = face(z);
    if let OpParams::Face { clearance_z, .. } = &mut p {
        *clearance_z = Height::fixed(80.0);
    }
    op(&j.0, &mut j.1, name, SrcRef::Stock, p);
}

/// One hole on the X axis.
pub(super) fn hole(radius: f64, x: f64, (top, floor): (f64, f64)) -> OpParams {
    OpParams::Drill {
        break_through: None, break_through_from: Default::default(), clearance_z: Height::fixed(80.0), retract_z: Some(Height::fixed(60.0)),
        top_z: Height::fixed(top), bottom_z: Some(Height::fixed(floor)), cycle: CycleChoice::Peck, peck: 2.0, dwell: 0.0, feed: 120.0,
        plunge_feed: 120.0, cross: Vec::new(), picks: Default::default(), deep_peck: None,
        holes: vec![Hole { xy: Point2::new(x, 0.0), radius, entry_z: top, floor_z: floor, through: false, stepped: false }],
    }
}

pub(super) fn drill_in(j: &mut Job, setup: &str, name: &str, (tool, radius): (&str, f64), x: f64, (top, floor): (f64, f64)) {
    activate(&j.0, &mut j.1, setup);
    j.1.execute(&j.0, CreateOperation::new(&j.0, name, tool, SrcRef::Stock, hole(radius, x, (top, floor))).expect(name));
    j.1.execute(&j.0, GenerateOperation::new(&j.0, name).expect(name));
}

/// A soft jaw that fills the box from `low` to `high`.
fn jaw(j: &mut Job, setup: &str, low: [f64; 3], high: [f64; 3]) {
    let a = Accessory::SoftJaw { width: high[0] - low[0], height: high[2] - low[2], thickness: high[1] - low[1], spec: Default::default() };
    let to = at((low[0] + high[0]) * 0.5, low[1], low[2]);
    j.1.execute(&j.0, InsertAccessory::new(&j.0, &a, Some(setup), AccessoryPlacement::At(to)).expect("a jaw"));
}

/// The lines of the gate that name a soft jaw.
fn of_the_jaw(j: &Job) -> Vec<String> {
    let name = fixture::tagged(&j.0, Some(&setup_name(j))).first().expect("the jaw").0.clone();
    let all = posting::verification_report(&j.0).problems;
    println!("GATE {all:?}");
    all.into_iter().filter(|line| line.contains(&format!("'{name}'"))).collect()
}

fn setup_name(j: &Job) -> String {
    camcraft_app::setup::names(&j.0).pop().expect("a setup")
}

/// The metal at a point of the last setup, by the simulation.
fn say_body(j: &Job) {
    println!("BODY {:?}", setup_stock::incoming(&j.0, &setup_name(j)));
}

fn is_held(what: &str, j: &Job) {
    say_body(j);
    let lines = of_the_jaw(j);
    println!("ROW {what}: held {} | {lines:?}", !lines.is_empty());
    assert!(!lines.is_empty(), "{what}: the jaw stands in the metal and nothing says it");
    assert!(posting::post_setup_unwritten(&j.0).is_err(), "{what}");
}

/// The new block of Setup2 is empty, and a narrower one clips it later.
#[test]
fn an_empty_new_block_before_a_narrow_clip() {
    let mut j = chain(5, slab([30.0, 24.0], 0.0, 26.0), RAW);
    for s in ["Setup2", "Setup3", "Setup4", "Setup5"] {
        turned(&mut j, s);
    }
    face_in(&mut j, "Setup1", "Top", 27.0);
    assert!(pick(&j.0, &mut j.1, "Setup2", StockSource::Own));
    block_at(&mut j, "Setup3", boxed(60.0, 53.72, 29.0), 0.0);
    drill_in(&mut j, "Setup3", "Hole", ("DR-0400", 2.0), 0.0, (29.0, 27.0));
    block_at(&mut j, "Setup4", RAW, 0.0);
    takes(&mut j, "Setup5");
    jaw(&mut j, "Setup5", [30.5, -5.0, 5.0], [40.0, -3.0, 15.0]);
    face_in(&mut j, "Setup5", "Last", 27.5);
    is_held("1", &j);
    // The fit reads the wide block of Setup2 too, and not the narrow one that is cut first.
    let held = held_stock::rough(&j.0, Some("Setup5")).expect("known").expect("taken over").whole().expect("a box");
    let body = setup_stock::incoming(&j.0, "Setup5").expect("a body");
    assert!(near(held.max.x, 32.0) && near(held.max.x, body.max[0]) && near(held.max.z, body.max[2]), "{held:?}, {body:?}");
}

/// The clip of Setup2 is cut on the grid, and the drill of Setup4 makes that grid finer.
#[test]
fn a_smaller_cutter_in_the_last_setup() {
    let mut j = chain(4, slab([24.0, 24.0], 0.0, 20.0), boxed(60.9, 53.72, 29.0));
    face_in(&mut j, "Setup1", "Top", 27.0);
    block_at(&mut j, "Setup2", boxed(60.1, 53.72, 25.0), 0.0);
    block_at(&mut j, "Setup3", boxed(60.9, 53.72, 29.0), 0.0);
    takes(&mut j, "Setup4");
    jaw(&mut j, "Setup4", [29.0, -5.0, 25.2], [39.0, 5.0, 26.2]);
    drill_in(&mut j, "Setup4", "Last", ("DR-0200", 1.0), 0.0, (29.0, 24.5));
    is_held("2", &j);
}

/// The same with no wider block after it, so only the body of the simulation has the strip beside the clip. On a
/// coarse grid the clip takes that strip off too.
#[test]
fn the_grid_of_the_body_is_the_one_of_the_simulation() {
    let mut j = chain(3, slab([24.0, 24.0], 0.0, 20.0), boxed(60.9, 53.72, 29.0));
    face_in(&mut j, "Setup1", "Top", 27.0);
    block_at(&mut j, "Setup2", boxed(60.1, 53.72, 25.0), 0.0);
    takes(&mut j, "Setup3");
    jaw(&mut j, "Setup3", [30.2, -5.0, 25.2], [39.0, 5.0, 26.2]);
    drill_in(&mut j, "Setup3", "Last", ("DR-0200", 1.0), 0.0, (29.0, 24.5));
    is_held("2, the strip alone", &j);
}

/// Back on a machine that cut before: which part lies there is not known, and the line of the jaw says so.
#[test]
fn a_body_that_the_simulation_refuses_holds_by_name() {
    let mut j = chain(4, slab([24.0, 24.0], 0.0, 20.0), RAW);
    j.1.execute(&j.0, SetSetupMachine::builtin(&j.0, "Setup2", "Tormach 770M").expect("a machine"));
    // The block of Setup3 is narrower, so it does not hold the part of Setup1.
    block_at(&mut j, "Setup3", boxed(60.0, 53.72, 29.0), 0.0);
    for (s, z) in [("Setup1", 27.0), ("Setup2", 26.0), ("Setup3", 25.0)] {
        face_in(&mut j, s, &format!("Face{s}"), z);
    }
    takes(&mut j, "Setup4");
    jaw(&mut j, "Setup4", [33.0, -5.0, 5.0], [40.0, 5.0, 15.0]);
    face_in(&mut j, "Setup4", "Last", 24.0);
    let lines = of_the_jaw(&j);
    assert!(lines.iter().any(|l| l.contains("could not be judged") && l.contains("different machines") && l.contains("give 'Setup4' its own stock")), "{lines:?}");
}

/// Two parts are cut free from one block, and the jaw stands in the frame round them.
#[test]
fn a_stock_in_pieces_that_nobody_can_tell() {
    let part = |low: f64, high: f64| cube(Point3::new(low, -20.0, 0.0), Point3::new(high, 20.0, 27.0));
    let mut j = chain(4, part(-40.0, -15.0), boxed(100.0, 100.0, 29.0));
    j.1.execute(&j.0, ImportModel::from_mesh("right", part(15.0, 40.0)));
    turned(&mut j, "Setup3");
    face_in(&mut j, "Setup1", "Top", 27.0);
    for (name, src) in [("Free", "part"), ("Free2", "right")] {
        op(&j.0, &mut j.1, name, SrcRef::Entity(src.into()), contour(27.0, 0.0));
    }
    j.1.execute(&j.0, camcraft_app::commands::RegenerateProgram::new(&j.0));
    jaw(&mut j, "Setup4", [-5.0, 40.0, 5.0], [5.0, 60.0, 6.0]);
    face_in(&mut j, "Setup4", "Last", 27.0);
    is_held("3", &j);
}

/// Setup2 is picked and empty, Setup3 drills, and Setup4 is an empty copy: the block at the jaw is whole.
#[test]
fn a_picked_block_that_was_only_drilled() {
    let mut j = chain(5, slab([30.0, 24.0], 0.0, 26.0), RAW);
    face_in(&mut j, "Setup1", "Top", 27.0);
    assert!(pick(&j.0, &mut j.1, "Setup2", StockSource::Own));
    takes(&mut j, "Setup3");
    drill_in(&mut j, "Setup3", "Hole", ("DR-0400", 2.0), -20.0, (29.0, 26.5));
    takes(&mut j, "Setup5");
    jaw(&mut j, "Setup5", [25.0, -4.0, 27.5], [45.0, 2.0, 35.5]);
    drill_in(&mut j, "Setup5", "Last", ("DR-0400", 2.0), -10.0, (29.0, 26.5));
    is_held("4", &j);
}

/// The part is tilted after a narrow block: the metal beside that block is still there.
#[test]
fn a_tilted_part_wider_than_its_clip() {
    let mut j = chain(3, slab([24.0, 24.0], 0.0, 27.0), RAW);
    face_in(&mut j, "Setup1", "Top", 27.0);
    block_at(&mut j, "Setup2", boxed(50.0, 53.72, 29.0), 0.0);
    let turn = AlignPartToSetup::turn_by(&j.0, "Setup3", [30.0, 0.0, 0.0], TurnPivot::PartCentre).expect("30 degrees");
    j.1.execute(&j.0, turn);
    takes(&mut j, "Setup3");
    jaw(&mut j, "Setup3", [30.5, -5.0, 5.0], [40.0, 5.0, 6.0]);
    face_in(&mut j, "Setup3", "Last", 37.5);
    is_held("5", &j);
}

/// The floor of the block of Setup2 is 0.019 mm over the metal, and the jaw is 0.017 mm deep in it.
#[test]
fn a_floor_that_is_a_hair_over_the_metal() {
    for up in [0.019, 0.021] {
        let mut j = chain(3, slab([30.0, 24.0], 0.5, 26.0), RAW);
        face_in(&mut j, "Setup1", "Top", 27.0);
        block_at(&mut j, "Setup2", boxed(64.0, 53.72, 29.0 - up), up);
        takes(&mut j, "Setup3");
        jaw(&mut j, "Setup3", [30.5, -5.0, -1.0], [40.0, 5.0, 0.017]);
        face_in(&mut j, "Setup3", "Last", 26.5);
        is_held(&format!("6 at {up}"), &j);
    }
}

/// Setup1 only probes, and Setup2 takes the stock over: the block is whole.
#[test]
fn a_probe_in_the_setup_before() {
    let mut j = chain(2, slab([30.0, 24.0], 0.0, 26.0), RAW);
    let tool = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("tool");
    j.1.execute(&j.0, AddTool::new(&j.0, "PRB-0400", tool).expect("tool"));
    takes(&mut j, "Setup2");
    activate(&j.0, &mut j.1, "Setup1");
    let mut p = KindInfo::ALL.iter().position(|k| k.label == "Probe").map(seed_params).expect("a probe kind");
    let OpParams::Probe { target, clearance_z, .. } = &mut p else { panic!("a probe") };
    (*target, *clearance_z) = ([0.0, 0.0, 29.0], Height::fixed(60.0));
    j.1.execute(&j.0, CreateOperation::new(&j.0, "Probe", "PRB-0400", SrcRef::Stock, p).expect("a probe"));
    j.1.execute(&j.0, GenerateOperation::new(&j.0, "Probe").expect("its path"));
    j.1.execute(&j.0, ImportModel::from_mesh("strap", cube(Point3::new(30.5, -5.0, 5.0), Point3::new(60.0, 5.0, 6.0))));
    j.1.execute(&j.0, TagFixture::new(&j.0, "strap", Some("Setup2")).expect("a strap"));
    face_in(&mut j, "Setup2", "Last", 28.0);
    is_held("10", &j);
}

/// The press of "Seat on the stock" lifts the saved vise into a strap: it is refused, and the strap is named.
#[test]
fn a_press_that_meets_a_clamp_names_it() {
    let (world, mut h) = job_with(Mid::Copy);
    let cmd = fit3(&world).expect("fits");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let was = pose(&world, &name);
    h.execute(&world, MoveFixture::new(&world, &name, at(was.x, was.y, -3.0)).expect("as it was saved"));
    let mut clamp = Accessory::default_of("strap_clamp").expect("a clamp");
    if let Accessory::StrapClamp { clamp_height, .. } = &mut clamp {
        *clamp_height = 10.0;
    }
    let cmd = InsertAccessory::new(&world, &clamp, Some("Setup3"), AccessoryPlacement::At(at(50.0, 45.0, 0.0))).expect("a clamp");
    let strap = cmd.name().to_owned();
    h.execute(&world, cmd);
    let why = SeatFixture::new(&world, &name).err().map(|e| e.to_string()).expect("refused");
    assert!(why.contains(&format!("'{strap}'")), "{why}");
}
