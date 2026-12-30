//! #10070, the second review: a lower ear with a drafted wall in a program
//! that the simulation does not judge, and a thread that is less than one
//! pitch deep in its own hole.
//!
//! Provenance: ISO 724 and ISO 965-1 sizes; our own fixtures.

use camcraft_app::operation::Tilt;
use camcraft_app::commands::LoadMachine;
use camcraft_app::machining2d::FaceHoles;

use super::*;

/// The upper ear (z 12 to 20) at D1 of M8, and a lower ear (z 0 to 5) with
/// the radius `foot` at z 0 and `mouth` at z 5.
fn drafted(foot: f64, mouth: f64) -> Vec<Triangle> {
    [(R_M8, R_M8, 12.0, TOP), (foot, mouth, BOTTOM, 5.0)].iter().flat_map(|&(r0, r1, lo, hi)| turned(&[(r0, lo), (18.0, lo), (18.0, hi), (r1, hi), (r0, lo)])).collect()
}

/// The closed `line` of (r, z) pairs turned about the axis, with 96 flats.
fn turned(line: &[(f64, f64)]) -> Vec<Triangle> {
    let p = |(r, z): (f64, f64), k: usize| {
        let a = std::f64::consts::TAU * (k % 96) as f64 / 96.0;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let quads = |k: usize| line.windows(2).flat_map(move |w| [Triangle::new(p(w[0], k), p(w[0], k + 1), p(w[1], k + 1)), Triangle::new(p(w[0], k), p(w[1], k + 1), p(w[1], k))]);
    (0..96).flat_map(quads).collect()
}

/// A 3+2 face of 1 mm on the +X side of the stock: with it the column
/// engine does not judge the program.
fn face_the_side(world: &World, h: &mut History) {
    h.execute(world, AddTool::new(world, "EM", catalog_tool("EM-0800-4FL")).expect("end mill"));
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: FaceHoles::CutAir,
        blend_turns: false,
        blend_radius: None,
        tilt: Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] }),
        stepover: 5.0,
        clearance_z: Height::fixed(40.0),
        cut_z: Height::fixed(19.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(world, CreateOperation::new(world, "Side", "EM", SrcRef::Stock, params).expect("Side"));
    generate(world, h, "Side");
}

/// What the post answers, on the shipped tilt head.
fn posted(world: &World, h: &mut History) -> Result<camcraft_app::posting::Posted, String> {
    let head = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/tilthead.mch");
    h.execute(world, LoadMachine::from_file(world, &head).expect("tilthead"));
    camcraft_app::posting::post_setup_unwritten(world)
}

#[test]
fn a_drafted_lower_ear_is_refused_where_the_simulation_does_not_judge() {
    let d1 = R_M8;
    // (the lower hole at its foot and at its mouth, the thread's floor, refused)
    for (foot, mouth, low, refused) in [
        (d1 - 0.05, d1, 12.0, true),
        (d1 + 0.03, d1, 12.0, true),
        (d1 + 0.07, d1, 12.0, true),
        (d1, d1 + 0.07, 12.0, true),
        // No vertex is at D1: from inside the band to the size of the drill.
        (d1 - 0.06, d1 + 0.08, 12.0, true),
        (d1 + 0.05, d1 + 0.08, 12.0, true),
        // Straight, and just inside the drill less the band of the thread.
        (3.26, 3.26, 12.0, true),
        (3.265, 3.265, 12.0, true),
        // Drawn for the drill, and a thread in each ear.
        (3.4, 3.4, 12.0, false),
        (d1, d1 + 0.03, 0.0, false),
    ] {
        // The catalog mill does not reach the lower ear, and a tap does.
        let by = if low < 5.0 { By::Tap(8.0, 1.25) } else { By::Mill(R_M8) };
        let (world, mut h) = eared(drafted(foot, mouth), by, 6.8, low);
        let what = format!("a lower hole from {foot:.3} to {mouth:.3}, the thread to {low}");
        assert_eq!(blocking(&world, "Drill1") > 0, refused, "{what}: the drill's own verdict");
        face_the_side(&world, &mut h);
        let why = simulate_document(&world).map(|_| ()).expect_err("a leaning tool is not judged");
        assert!(why.contains("posed moves"), "{why}");
        // The tilt head can refuse the feed of the tap: only the drill counts.
        match posted(&world, &mut h) {
            Ok(p) => assert!(!refused && p.not_judged.is_some_and(|l| l.contains("posed moves")), "{what}: it posts"),
            Err(why) => assert_eq!(why.contains("Drill1"), refused, "{what}: {why}"),
        }
    }
}

#[test]
fn a_thread_of_less_than_one_pitch_is_a_thread_of_its_own_hole() {
    // M8 x 1.25, as `mcp::thread_shallow`: a thread 1 mm deep is cut.
    let chamfer = [(R_M8 + 0.5, TOP), (R_M8, TOP - 0.5), (R_M8, DRILL_FLOOR)];
    for by in [By::Tap(8.0, 1.25), By::Mill(R_M8)] {
        for (what, profile) in [("a straight hole", &straight(R_M8)[..]), ("a chamfered hole", &chamfer[..])] {
            let (world, mut h) = job(block([0.0, 0.0], 18.0, profile, 96), &[Threaded { at: [0.0, 0.0], by }], 6.8, DRILL_FLOOR);
            set_floor(&world, &mut h, TOP - 1.0);
            generate(&world, &mut h, "Drill1");
            generate(&world, &mut h, "Thread0");
            assert_posts(&world, &format!("{what}, {by:?} 1 mm deep"));
        }
        // It is no thread of the ear under it.
        let (world, _) = eared(ears(R_M8, R_M8), by, 6.8, TOP - 1.0);
        assert_refused(&world, &format!("two ears, {by:?} 1 mm deep"));
        assert!(blocking(&world, "Drill1") > 0, "{by:?}: the drill's own verdict");
    }
}

#[test]
fn a_short_thread_of_a_thin_ear_is_no_thread_of_the_ear_under_it() {
    let d1 = R_M8;
    // The upper ear is 1 mm thick (z 19 to 20), the lower one ends at z 18.8.
    // (the upper hole at its foot and at its mouth, the lower one the same)
    for (upper, lower) in [((d1, d1), (d1, d1)), ((d1, d1 + 0.03), (d1, d1)), ((d1, d1), (d1 - 0.05, d1))] {
        for low in [18.7, 17.8] {
            let part = [(upper, 19.0, TOP), (lower, BOTTOM, 18.8)]
                .iter()
                .flat_map(|&((r0, r1), lo, hi)| turned(&[(r0, lo), (18.0, lo), (18.0, hi), (r1, hi), (r0, lo)]))
                .collect();
            let (world, _) = eared(part, By::Tap(8.0, 1.25), 6.8, low);
            let what = format!("upper {upper:?}, lower {lower:?}, the thread to {low}");
            assert_refused(&world, &what);
            assert!(blocking(&world, "Drill1") > 0, "{what}: the drill's own verdict");
        }
    }
}

#[test]
fn a_steep_relief_under_the_thread_posts() {
    // D1 down to 10, then a wall that gets 0.5 mm wider down to the floor.
    let profile = [(R_M8, TOP), (R_M8, 10.0), (R_M8 + 0.5, DRILL_FLOOR)];
    for by in [By::Tap(8.0, 1.25), By::Mill(R_M8)] {
        let (world, mut h) = job(block([0.0, 0.0], 18.0, &profile, 96), &[Threaded { at: [0.0, 0.0], by }], 6.8, DRILL_FLOOR);
        set_floor(&world, &mut h, 12.0);
        generate(&world, &mut h, "Drill1");
        generate(&world, &mut h, "Thread0");
        assert_posts(&world, &format!("{by:?}"));
    }
}
