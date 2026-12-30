//! #10010: a clip ends on the grid of the simulation, and the smallest cutter of the program sizes that grid. A strip
//! beside the clip is there on a fine grid and gone on a coarse one.
//! Provenance: our own fixtures.

use super::steel::*;
use super::*;
use camcraft_app::tools::{Tool, ToolKind};

/// The cutters: a face mill of 50, a drill of 14, and a counterbore of 20 with a pilot of 4.
fn add_tools(j: &mut Job) {
    let of = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
    let sized = |t: Tool, d: f64| Tool { diameter: d, shank_d: t.shank_d.min(d), ..t };
    let mill = sized(of(TOOL), 50.0);
    let bore = Tool { kind: ToolKind::Counterbore, tip_diameter: 4.0, tip_angle: 0.0, corner_r: 0.0, width: 6.0, ..sized(of(TOOL), 20.0) };
    for (name, tool) in [("MILL", mill), ("DRILL", sized(of("DR-0400"), 14.0)), ("BORE", bore)] {
        j.1.execute(&j.0, AddTool::new(&j.0, name, tool).expect(name));
    }
}

/// Setup1 faces 29 mm to 27, Setup2 states a block 25 high that leaves a strip on both sides, and Setup3 turns the part
/// over: the metal is down to Z -7 at a strip, and to Z -5 without one.
fn strip(wide: f64, clip: Option<StockShape>) -> Job {
    let mut j = chain(3, slab([10.0, 10.0], 0.0, 20.0), boxed(60.0, 50.0 + wide, 29.0));
    add_tools(&mut j);
    turned(&mut j, "Setup3");
    activate(&j.0, &mut j.1, "Setup1");
    let mut p = face(27.0);
    if let OpParams::Face { clearance_z, stepover, .. } = &mut p {
        (*clearance_z, *stepover) = (Height::fixed(80.0), 6.0);
    }
    j.1.execute(&j.0, CreateOperation::new(&j.0, "Top", "MILL", SrcRef::Stock, p).expect("a Face"));
    j.1.execute(&j.0, GenerateOperation::new(&j.0, "Top").expect("its path"));
    if let Some(shape) = clip {
        block_at(&mut j, "Setup2", shape, 0.0);
    }
    takes(&mut j, "Setup3");
    j
}

/// `None`: a strip on one side only, so the part tips and no vise fits.
fn floor_of_a_fit(w: &World) -> Option<f64> {
    InsertVise::new(w, &low_vise(12.0), Some("Setup3"), VisePlacement::FitStockTurned(0.0)).map(|v| v.location().pos.z).ok()
}

#[test]
fn the_pilot_of_a_counterbore_sizes_the_grid_too() {
    let mut finer = 0;
    for wide in (3..=20).map(|k| f64::from(k) * 0.1) {
        let mut j = strip(wide, Some(boxed(60.0, 50.0, 25.0)));
        drill_in(&mut j, "Setup3", "Hole", ("DRILL", 7.0), 0.0, (30.0, 21.5));
        let before = low(&j.0);
        // Its face stops at Z 28, and its pilot 6 mm lower.
        let mut p = hole(10.0, 0.0, (30.0, 21.5));
        if let OpParams::Drill { bottom_z, .. } = &mut p {
            *bottom_z = Some(Height::fixed(28.0));
        }
        j.1.execute(&j.0, CreateOperation::new(&j.0, "Bore", "BORE", SrcRef::Stock, p).expect("a counterbore"));
        j.1.execute(&j.0, GenerateOperation::new(&j.0, "Bore").expect("its path"));
        println!("GRID strip {wide} | metal {before} then {} | fit {:?}", low(&j.0), floor_of_a_fit(&j.0));
        let Some(z) = floor_of_a_fit(&j.0) else { continue };
        assert!(near(z, low(&j.0)), "{wide}: {z}");
        finer += usize::from(near(before, -5.0) && near(low(&j.0), -7.0));
    }
    assert!(finer > 0, "no strip is there on the fine grid only");
}

/// The word of the user for a seat ends when a finer grid shows a strip. With no clip on the way no grid is in the number,
/// so the one that a project has stays.
#[test]
fn the_sum_of_the_stock_has_the_grid_behind_a_clip() {
    for (clip, same) in [(Some(boxed(60.0, 50.0, 25.0)), false), (None, true)] {
        let mut j = strip(0.7, clip);
        if same {
            takes(&mut j, "Setup2");
        }
        let (before, z) = (held_stock::signature(&j.0, "Setup3").expect("a sum"), floor_of_a_fit(&j.0).expect("a fit"));
        drill_in(&mut j, "Setup3", "Hole", ("DR-0400", 2.0), 0.0, (30.0, 24.0));
        let then = floor_of_a_fit(&j.0).expect("a fit");
        assert_eq!(near(then, z), same, "{z}, then {then}");
        assert_eq!(held_stock::signature(&j.0, "Setup3") == Some(before), same);
    }
}

/// The simulation refuses a clip into a stock from a model, and into a block that stands turned off the axes: no word can
/// stand for a stock that is not known.
#[test]
fn a_refused_clip_has_no_sum() {
    let mut j = strip(0.7, None);
    assert!(held_stock::signature(&j.0, "Setup3").is_some());
    let mut askew = at(0.0, 0.0, 0.0);
    askew.rot = camcraft_app::setup_align::rotation_from_angles([0.0, 0.0, 30.0]).expect("30 degrees");
    j.1.execute(&j.0, ImportModel::from_mesh("billet", slab([30.0, 25.0], 0.0, 25.0)));
    let model = StockShape::FromModel { source: "billet".into() };
    for (shape, at, words) in [(model, Location::default(), "from-model stock"), (boxed(60.0, 50.0, 25.0), askew, "turned off the machine axes")] {
        activate(&j.0, &mut j.1, "Setup2");
        j.1.execute(&j.0, SetStock::new(&j.0, shape, at).expect("a stock"));
        let why = setup_stock::incoming(&j.0, "Setup3").expect_err("refused");
        assert!(why.contains(words), "{why}");
        assert_eq!(held_stock::signature(&j.0, "Setup3"), None, "{words}");
    }
}
