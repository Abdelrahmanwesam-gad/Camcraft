//! #9914: the first turn at the post, for each combination of rapid rates
//! that the machine file states and does not state, and the words of the
//! finding: the zero of its numbers, and the post that it is about.
//!
//! Provenance: our own fixtures, the jobs of the two reviews of PR #9977. The
//! rates are inputs, not those of a machine.

use super::first_turn::{b_outside, contour, first_turns, parallel, round_bar};
use super::*;
use camcraft_app::commands::SelectPost;
use camcraft_app::schema::PostRef;
use serde_json::{json, Value};

const LETTERS: [&str; 3] = ["Z", "A", "B"];
/// The rates of the second review: Z in mm/min, A and B in deg/min.
const RATES: [f64; 3] = [10000.0, 1800.0, 10800.0];

/// The file of the tilt head with B outside A, with the rapid rates of Z, A
/// and B of `mask` (bits Z, A, B), and with no rate for the others.
fn stating(rates: [f64; 3], mask: u8) -> String {
    let mut m: Value = serde_json::from_str(&b_outside(720.0, None)).expect("mch");
    for (k, letter) in LETTERS.iter().enumerate() {
        let rate = if mask >> k & 1 == 1 { json!(rates[k]) } else { Value::Null };
        m["controller"]["synced_configuration"]["parts"][letter]["max_rapid_speed"] = rate;
    }
    m.to_string()
}

/// Mounts the machine file. The post of the document is Fanuc by default.
fn mount(world: &World, h: &mut History, mch: &str) {
    let file = tempfile::Builder::new().suffix(".mch").tempfile().expect("temp file");
    std::fs::write(file.path(), mch).expect("write mch");
    h.execute(world, LoadMachine::from_file(world, file.path()).expect("mount"));
}

/// The round bar of radius 7.5 and 120 mm long with a flat 6 mm from its
/// axis, turned `deg` about X.
fn flat_bar(deg: f64) -> Vec<Triangle> {
    let (s, c) = deg.to_radians().sin_cos();
    let at = |p: Point3| {
        let z = p.z.min(6.0);
        Point3::new(p.x, p.y * c - z * s, p.y * s + z * c)
    };
    round_bar(7.5, 60.0).iter().map(|t| Triangle::new(at(t.a), at(t.b), at(t.c))).collect()
}

/// `op` on `part`, a bar of radius 7.5 along X from -`half` to `half` at the
/// height `up`, with the work zero there and no machine yet.
fn unmounted(part: &[Triangle], half: f64, up: f64, op: OpParams) -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, SetWcsOrigin::new(&world, Location { pos: Point3::new(0.0, 0.0, up), rot: IDENTITY_Q }).expect("G54"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BALL", tool).expect("tool"));
    let lying = Location { pos: Point3::new(-half, 0.0, up), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 15.4, height: 2.0 * half }, lying).expect("stock"));
    let raised = |p: Point3| Point3::new(p.x, p.y, p.z + up);
    let part = part.iter().map(|t| Triangle::new(raised(t.a), raised(t.b), raised(t.c))).collect();
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(part)));
    h.execute(&world, CreateOperation::new(&world, "OP", "BALL", SrcRef::Entity("bar".into()), op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    assert_eq!(status(&world), OpStatus::Ok);
    (world, h)
}

/// At the stated rates the tool goes 4.3 mm into the bar. A user who takes one
/// number, or each one, out of the file gets no program.
#[test]
fn a_strike_is_held_with_each_rate_taken_out_of_the_machine_file() {
    let (world, mut h) = unmounted(&flat_bar(120.0), 60.0, 0.0, contour(7.5, 17.7));
    let words = ["", " Z", " A", " Z and A", " B", " Z and B", " A and B", " Z and A and B"];
    for mask in 0..8 {
        mount(&world, &mut h, &stating(RATES, mask));
        let found = first_turns(&world);
        assert!(matches!(found.as_slice(), [w] if w.contains("B180") && w.contains("through the part")), "stated {mask:03b}: {found:?}");
        // The way in proportion strikes nothing here, so the rate is the cure.
        let missing = words[usize::from(!mask & 7)];
        assert_eq!(found[0].contains(&format!("states no rapid rate for{missing}, ")), mask != 7, "stated {mask:03b}: {found:?}");
        blocks(&world, "ftr-far");
    }
}

/// Passes that open on the near side post at each combination, with slow and
/// with fast rotaries.
#[test]
fn a_right_job_posts_with_each_rate_taken_out_of_the_machine_file() {
    let (world, mut h) = unmounted(&round_bar(7.5, 16.0), 16.0, 0.0, parallel());
    for (rates, mask) in [[60000.0, 100.0, 1000.0], [100.0, 60000.0, 6000.0]].into_iter().flat_map(|r| (0..8).map(move |m| (r, m))) {
        mount(&world, &mut h, &stating(rates, mask));
        assert_eq!(posting::verification_report(&world).problems, Vec::<String>::new(), "rates {rates:?}, stated {mask:03b}");
        let path = tmp_nc("ftr-near");
        let program = posting::post_setup(&world, &path).expect("posts").program;
        let _ = std::fs::remove_file(&path);
        assert!(program.contains(" A44.175"), "{program:.900}");
    }
}

/// The numbers are those of the program: with the bar and the work zero 50 mm
/// up, the clearance and the target are 50 mm less than in the document.
#[test]
fn the_words_are_those_of_the_program() {
    for up in [0.0, 50.0] {
        let (world, mut h) = unmounted(&round_bar(7.5, 16.0), 16.0, up, contour(7.5, up + 17.5));
        mount(&world, &mut h, &stating(RATES, 7));
        let (found, first) = (first_turns(&world), cache(&world).path.moves[0].to);
        let target = format!("then one rapid goes to Z{:.3} and turns", first.z - up);
        assert!(matches!(found.as_slice(), [w] if w.contains(" Z17.500 with the tool at A0 B0") && w.contains(&target)), "{up} up, {target}: {found:?}");
    }
}

/// The post of the document is read where a different one is given at the
/// post. The finding is then about the selected post, and it says so.
#[test]
fn a_finding_names_the_post_that_writes_the_turn() {
    let (world, mut h) = unmounted(&round_bar(7.5, 16.0), 16.0, 0.0, contour(7.5, 17.5));
    mount(&world, &mut h, &stating(RATES, 7));
    let given = |script: &str| {
        let path = tmp_nc("ftr-given");
        let why = posting::post_script(&world, &path, posting::builtin_post_text(script).expect("script")).expect_err("held");
        assert!(!path.exists());
        why
    };
    let why = given("Haas");
    assert!(why.contains("the selected post, Fanuc (built-in), goes to X7.500") && why.contains("If a different post writes the program, select that post first"), "{why}");
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Haas".into())).expect("post"));
    assert_eq!(first_turns(&world), Vec::<String>::new(), "the cure of the text");
    let why = given("Fanuc");
    assert!(why.contains("the given post goes to X7.500") && !why.contains("select that post"), "{why}");
}
