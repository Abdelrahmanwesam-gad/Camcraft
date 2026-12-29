//! #9143: three more jobs with an operation that the simulation leaves out. A
//! tilted operation behind a suppressed cut, a left-out setup on another
//! machine, and a first setup with only a probe before a carry that is refused.
//! Gate map: covers app::rest (across, steps, ahead), app::active_program.
//! Provenance: our own blocks, our own numbers.

use super::*;

use camcraft_app::active_program::suppressed_dependencies;
use camcraft_app::commands::{EditOperationParams, GenerateOperation, SetSetupMachine};
use camcraft_app::operation::{OpParams, PlasmaComp, PlasmaOp, Tilt};
use camcraft_app::rest;
use camcraft_app::stock_sim::CARRY_MACHINE_CHANGE_REFUSAL;

/// Setup1 with a block of 20, a part, a face mill and a probe.
fn start() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 5.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    for name in [TOOL, "PRB-0400"] {
        let tool = catalog()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| t)
            .expect("tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
    }
    h.execute(
        &world,
        CreateSetup::new(&world, None, None).expect("Setup1"),
    );
    set_stock(&world, &mut h, "Setup1", square(20.0), 0.0);
    (world, h)
}

fn next(world: &World, h: &mut History, from: &str) {
    h.execute(
        world,
        CreateSetup::new(world, None, Some(from)).expect("the next setup"),
    );
}

fn turn(world: &World, h: &mut History, setup: &str, z: f64) {
    h.execute(
        world,
        AlignPartToSetup::angles(world, setup, [0.0, 0.0, z]).expect("turn"),
    );
}

fn generate(world: &World, h: &mut History, name: &str) -> Result<(), String> {
    h.execute(
        world,
        GenerateOperation::new(world, name).map_err(|e| e.to_string())?,
    );
    Ok(())
}

fn suppress(world: &World, h: &mut History, name: &str) {
    h.execute(
        world,
        EditOperationParams::with_suppressed(world, name, true).expect("suppress"),
    );
}

/// A Face named `Last` in `setup`, with a tilt of zero degrees.
fn tilted_last(world: &World, h: &mut History, setup: &str, cut: f64, clearance: f64) {
    h.execute(
        world,
        ActivateSetup::new(world, Some(setup)).expect("activate"),
    );
    let mut params = face(cut);
    if let OpParams::Face {
        clearance_z, tilt, ..
    } = &mut params
    {
        *clearance_z = Height::fixed(clearance);
        *tilt = Some(Tilt {
            basis_version: 1,
            a_deg: 0.0,
            b_deg: 0.0,
            origin: [0.0; 3],
        });
    }
    h.execute(
        world,
        CreateOperation::new(world, "Last", TOOL, SrcRef::Stock, params).expect("create"),
    );
}

/// `Middle` is on the old copy of 20 in Setup2 and has a path on record. Setup3
/// takes what Setup2 leaves, so the tilted `Last` is judged on the 20, and 39.5
/// stand. The post was silent before.
#[test]
fn a_tilted_operation_behind_a_suppressed_cut_is_held() {
    let (world, mut h) = start();
    next(&world, &mut h, "Setup1");
    next(&world, &mut h, "Setup2");
    h.execute(
        &world,
        SetSetupStockSource::new(&world, "Setup3", StockSource::FromPrevious).expect("carry"),
    );
    set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    face_from(&world, &mut h, "Setup2", "Middle", 19.5, 80.0);
    tilted_last(&world, &mut h, "Setup3", 19.0, 24.0);
    generate(&world, &mut h, "Face1").expect("Face1");
    generate(&world, &mut h, "Middle").expect("Middle");
    suppress(&world, &mut h, "Middle");
    generate(&world, &mut h, "Last").expect("Last");
    let why = posting::post_setup_unwritten(&world).expect_err("Last counts on the cut of Middle");
    assert!(
        why.contains("Last was generated against the cut of suppressed Middle"),
        "{why}"
    );
}

/// The control: a tilted operation does not read the cuts of its own setup, so
/// a suppressed one there does not hold it, also where the stock is carried in.
#[test]
fn a_tilted_operation_is_not_held_for_a_suppressed_cut_of_its_own_setup() {
    let (world, mut h) = start();
    next(&world, &mut h, "Setup1");
    h.execute(
        &world,
        SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"),
    );
    face_from(&world, &mut h, "Setup1", "Face1", 19.5, 80.0);
    face_from(&world, &mut h, "Setup2", "Middle", 19.0, 80.0);
    tilted_last(&world, &mut h, "Setup2", 18.5, 80.0);
    for name in ["Face1", "Middle", "Last"] {
        generate(&world, &mut h, name).expect(name);
    }
    suppress(&world, &mut h, "Middle");
    assert!(
        rest::crosses_setup(&world, "Last", Some("Setup2")),
        "the stock is carried in"
    );
    assert_eq!(suppressed_dependencies(&world), Vec::new());
    suppress(&world, &mut h, "Face1");
    let gone: Vec<String> = suppressed_dependencies(&world)
        .into_iter()
        .map(|d| d.gone)
        .collect();
    assert_eq!(gone, ["Face1"], "the cut that is carried in is named");
}

/// Setup2 is on another machine and holds only a suppressed Face; `with_path`
/// says if it was generated. Setup4 is turned to `hold` degrees and takes the
/// block of Setup1, 40 faced to 39.5.
fn machine_between(
    with_path: bool,
    hold: f64,
    last: f64,
    clearance: f64,
) -> (World, Result<(), String>) {
    let (world, mut h) = start();
    for (from, setup, z) in [
        ("Setup1", "Setup2", 90.0),
        ("Setup2", "Setup3", 90.0),
        ("Setup3", "Setup4", hold),
    ] {
        next(&world, &mut h, from);
        if AlignPartToSetup::angles(&world, setup, [0.0, 0.0, z]).is_ok() {
            turn(&world, &mut h, setup, z);
        }
    }
    set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    face_from(&world, &mut h, "Setup2", "Middle", 39.0, 80.0);
    face_from(&world, &mut h, "Setup4", "Last", last, clearance);
    generate(&world, &mut h, "Face1").expect("Face1");
    if with_path {
        generate(&world, &mut h, "Middle").expect("Middle");
    }
    h.execute(
        &world,
        SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("machine"),
    );
    suppress(&world, &mut h, "Middle");
    let made = generate(&world, &mut h, "Last");
    (world, made)
}

/// #9181. A setup that cuts nothing is not a stop, so the machine of Setup2
/// refuses nothing and `Last` is judged on the block Setup1 left. A path on
/// record still refuses the carry. This is the old
/// `a_left_out_setup_on_another_machine_still_refuses_the_carry`, changed to
/// that decision.
#[test]
fn a_left_out_setup_on_another_machine_still_refuses_the_carry() {
    for (last, clearance, posts) in [(38.5, 80.0, true), (19.0, 24.0, false)] {
        let (world, made) = machine_between(false, 180.0, last, clearance);
        made.expect("Last is generated");
        let (origin, block) = rest::carried_stock_block(&world, "Last", Some("Setup4"))
            .expect("a carry")
            .expect("a block");
        assert_eq!(origin, "Setup1");
        let (body, _) = rest::carried_stock_body(
            &world,
            "Last",
            Some("Setup4"),
            25.0,
            block,
            camcraft_app::stock_sim::TiltRead::Covering,
        )
        .expect("a body")
        .expect("material");
        assert!(
            (body.1.z - 39.5).abs() < 1e-6,
            "the block that Last meets: {}",
            body.1.z
        );
        let posted = posting::post_setup_unwritten(&world);
        match &posted {
            Ok(_) => assert!(posts, "Last to Z {last} posted"),
            Err(why) => {
                assert!(!posts, "Last to Z {last} refused: {why}");
                assert!(!why.contains(CARRY_MACHINE_CHANGE_REFUSAL), "{why}");
            }
        }
    }
    for (last, clearance) in [(38.5, 80.0), (19.0, 24.0)] {
        let why = machine_between(true, 180.0, last, clearance)
            .1
            .expect_err("a cut on record still refuses");
        let named = why.contains(rest::REST_CARRY_REFUSAL)
            && why.contains(CARRY_MACHINE_CHANGE_REFUSAL)
            && why.contains("'Setup2'");
        assert!(named, "path, Last to Z {last}: {why}");
    }
}

/// Three setups. Setup2 is the other machine. When it cuts, Setup3 takes that
/// stock directly and the carry is refused. When it cuts nothing, Setup3 takes
/// the block Setup1 left and the machine is not named.
#[test]
fn a_setup_that_takes_stock_directly_from_another_machine_is_refused() {
    let (_world, made) = direct_from_other(true);
    let why = made.expect_err("the other machine still counts");
    let named = why.contains(rest::REST_CARRY_REFUSAL)
        && why.contains(CARRY_MACHINE_CHANGE_REFUSAL)
        && why.contains("'Setup2'");
    assert!(named, "{why}");

    let (world, made) = direct_from_other(false);
    made.expect("a setup that cuts nothing is not a stop");
    let (origin, block) = rest::carried_stock_block(&world, "Last", Some("Setup3"))
        .expect("a carry")
        .expect("a block");
    assert_eq!(origin, "Setup1");
    let (body, _) = rest::carried_stock_body(
        &world,
        "Last",
        Some("Setup3"),
        25.0,
        block,
        camcraft_app::stock_sim::TiltRead::Covering,
    )
    .expect("a body")
    .expect("material");
    assert!(
        (body.1.z - 39.5).abs() < 1e-6,
        "the block that Last meets: {}",
        body.1.z
    );
}

/// Setup1 cuts. Setup2 is on the other machine and holds only `Middle`.
/// Setup3, back on the first machine, takes the stock straight from Setup2
/// when that cut counts.
fn direct_from_other(with_path: bool) -> (World, Result<(), String>) {
    let (world, mut h) = start();
    next(&world, &mut h, "Setup1");
    if AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).is_ok() {
        turn(&world, &mut h, "Setup2", 90.0);
    }
    next(&world, &mut h, "Setup2");
    if AlignPartToSetup::angles(&world, "Setup3", [0.0, 0.0, 180.0]).is_ok() {
        turn(&world, &mut h, "Setup3", 180.0);
    }
    set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    face_from(&world, &mut h, "Setup2", "Middle", 39.0, 80.0);
    face_from(&world, &mut h, "Setup3", "Last", 38.5, 80.0);
    generate(&world, &mut h, "Face1").expect("Face1");
    if with_path {
        generate(&world, &mut h, "Middle").expect("Middle");
    }
    h.execute(
        &world,
        SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("machine"),
    );
    suppress(&world, &mut h, "Middle");
    let made = generate(&world, &mut h, "Last");
    (world, made)
}

/// With the hold of Setup2, Setup4 is an old copy itself: the stock is not
/// carried out of Setup2, so its machine refuses nothing. `Last` is judged on
/// the real block, and the check of the old copies holds the post.
#[test]
fn an_old_copy_in_the_hold_of_a_left_out_setup_on_another_machine_is_held() {
    for with_path in [false, true] {
        for (last, clearance) in [(38.5, 80.0), (19.0, 24.0)] {
            let (world, made) = machine_between(with_path, 90.0, last, clearance);
            made.expect("Last is generated");
            assert!(setup_stock::same_hold(&world, "Setup2", "Setup4"));
            let (origin, block) = rest::carried_stock_block(&world, "Last", Some("Setup4"))
                .expect("a carry")
                .expect("a block");
            assert_eq!(origin, "Setup1");
            let (body, _) = rest::carried_stock_body(
                &world,
                "Last",
                Some("Setup4"),
                25.0,
                block,
                camcraft_app::stock_sim::TiltRead::Covering,
            )
            .expect("a body")
            .expect("material");
            assert!(
                (body.1.z - 39.5).abs() < 1e-6,
                "the block that Last meets: {}",
                body.1.z
            );
            posting::post_setup_unwritten(&world).expect_err("an old copy does not post");
        }
    }
}

/// Setup1 cuts nothing and Setup2 cannot take its stock. The generation says
/// why, with the names of the two setups.
#[test]
fn a_refused_carry_after_a_first_setup_that_cuts_nothing_says_why() {
    for probe in [true, false] {
        let (world, mut h) = start();
        next(&world, &mut h, "Setup1");
        turn(&world, &mut h, "Setup2", 90.0);
        if probe {
            h.execute(
                &world,
                SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("probe"),
            );
        }
        h.execute(
            &world,
            SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("machine"),
        );
        h.execute(
            &world,
            ActivateSetup::new(&world, Some("Setup2")).expect("activate"),
        );
        let last = CreateOperation::new(
            &world,
            "Last",
            TOOL,
            SrcRef::Entity("part".into()),
            face(5.0),
        )
        .expect("create");
        h.execute(&world, last);
        let why = generate(&world, &mut h, "Last").expect_err("the carry is refused");
        let named = why.contains(rest::REST_CARRY_REFUSAL)
            && why.contains("'Setup1'")
            && why.contains("'Setup2'");
        assert!(named, "probe {probe}: {why}");
    }
}

/// Setup2 is on the other machine. Setup3 is turned back onto Setup1's hold.
/// `live` leaves Middle in the program; otherwise it is suppressed and has no path.
fn back_on_first_hold(live: bool) -> (World, Result<(), String>) {
    let (world, mut h) = start();
    next(&world, &mut h, "Setup1");
    if AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).is_ok() {
        turn(&world, &mut h, "Setup2", 90.0);
    }
    next(&world, &mut h, "Setup2");
    if AlignPartToSetup::angles(&world, "Setup3", [0.0, 0.0, 0.0]).is_ok() {
        turn(&world, &mut h, "Setup3", 0.0);
    }
    set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    face_from(&world, &mut h, "Setup2", "Middle", 39.0, 80.0);
    face_from(&world, &mut h, "Setup3", "Last", 38.5, 80.0);
    generate(&world, &mut h, "Face1").expect("Face1");
    h.execute(
        &world,
        SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("machine"),
    );
    if !live {
        suppress(&world, &mut h, "Middle");
    }
    let made = generate(&world, &mut h, "Last");
    (world, made)
}

/// #9181. Setup3 is back in Setup1's hold. Setup2 cuts nothing, so the walk
/// stops at Setup1 and Last meets that block. The old walk asked the implicit
/// rule between Setup1 and Setup3, called it own stock, and said there was none.
#[test]
fn a_return_to_the_first_hold_takes_the_block_the_walk_stops_at() {
    let (world, made) = back_on_first_hold(false);
    made.expect("a setup that cuts nothing is not a stop");
    assert!(setup_stock::same_hold(&world, "Setup1", "Setup3"));
    assert!(setup_stock::carry_refusal(&world, "Setup3").is_none());
    let (origin, block) = rest::carried_stock_block(&world, "Last", Some("Setup3"))
        .expect("a carry")
        .expect("a block");
    assert_eq!(origin, "Setup1");
    let (body, _) = rest::carried_stock_body(
        &world,
        "Last",
        Some("Setup3"),
        25.0,
        block,
        camcraft_app::stock_sim::TiltRead::Covering,
    )
    .expect("a body")
    .expect("material");
    assert!(
        (body.1.z - 39.5).abs() < 1e-6,
        "the block that Last meets: {}",
        body.1.z
    );
}

/// The same return, with a live Face in Setup2. The refusal names the two
/// machines, and the carried block is none.
#[test]
fn a_live_cut_on_the_other_machine_is_named_when_the_hold_returns() {
    let (world, made) = back_on_first_hold(true);
    let why = setup_stock::carry_refusal(&world, "Setup3").expect("the live cut stops the walk");
    let named = why.contains(CARRY_MACHINE_CHANGE_REFUSAL)
        && why.contains("'Setup2'")
        && why.contains("'Setup3'");
    assert!(named, "{why}");
    assert!(setup_stock::carried_origin_stock(&world, Some("Setup3")).is_none());
    let err = made.expect_err("generation names the two machines");
    assert!(
        err.contains(CARRY_MACHINE_CHANGE_REFUSAL) && err.contains("'Setup2'"),
        "{err}"
    );
    assert!(
        !err.contains("no stock") && !err.contains("vanished"),
        "{err}"
    );
}

/// A live torch is a cut the simulation leaves out. On the other machine it
/// stops the walk, the same as a live Face. It is not generated: no path.
#[test]
fn a_live_torch_on_another_machine_stops_the_walk() {
    let (world, mut h) = start();
    let torch = catalog()
        .into_iter()
        .find(|(n, _)| *n == "PT-KERF-150")
        .map(|(_, t)| t)
        .expect("torch");
    h.execute(
        &world,
        AddTool::new(&world, "PT-KERF-150", torch).expect("add torch"),
    );
    next(&world, &mut h, "Setup1");
    if AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).is_ok() {
        turn(&world, &mut h, "Setup2", 90.0);
    }
    next(&world, &mut h, "Setup2");
    if AlignPartToSetup::angles(&world, "Setup3", [0.0, 0.0, 0.0]).is_ok() {
        turn(&world, &mut h, "Setup3", 0.0);
    }
    set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    face_from(&world, &mut h, "Setup3", "Last", 38.5, 80.0);
    h.execute(
        &world,
        SetSetupMachine::builtin(&world, "Setup2", "Tormach 1300PL").expect("plasma"),
    );
    h.execute(
        &world,
        ActivateSetup::new(&world, Some("Setup2")).expect("activate"),
    );
    let plasma = OpParams::PlasmaProfile(PlasmaOp {
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        kerf: None,
        comp: PlasmaComp::Computer,
        reversed: false,
        lead_in: 4.0,
        lead_out: 3.0,
        small_hole_dia: 32.0,
        small_hole_feed: 0.65,
        overburn: 1.0,
        feed: Some(2500.0),
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        picks: Default::default(),
        rules: Default::default(),
        tabs: None,
        leads: Default::default(),
        chain_overrides: Vec::new(),
        finish: Default::default(),
    });
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Kerf",
            "PT-KERF-150",
            SrcRef::Entity("part".into()),
            plasma,
        )
        .expect("torch op"),
    );
    generate(&world, &mut h, "Face1").expect("Face1");
    let why = setup_stock::carry_refusal(&world, "Setup3").expect("the torch stops the walk");
    let named = why.contains(CARRY_MACHINE_CHANGE_REFUSAL)
        && why.contains("'Setup2'")
        && why.contains("'Setup3'");
    assert!(named, "{why}");
    assert!(setup_stock::carried_origin_stock(&world, Some("Setup3")).is_none());
    let err = generate(&world, &mut h, "Last").expect_err("generation names the two machines");
    assert!(
        err.contains(CARRY_MACHINE_CHANGE_REFUSAL) && err.contains("'Setup2'"),
        "{err}"
    );
    assert!(
        !err.contains("no stock") && !err.contains("vanished"),
        "{err}"
    );
}
