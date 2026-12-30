//! #9727: what the machine and the post tell the law of the first rapids on a head that
//! tilts: the spindle housing, and the order that a script of the user declares.
//!
//! Provenance: the reviews of #9905, our own synthetic block; no vendor material.
//!
//! Gate map (#9727): covers app::operation (first_traverse_head, first_traverse_posed).

use camcraft_app::commands::{History, LoadMachine, SelectPost};
use camcraft_app::geometry::Point3;
use camcraft_app::posting;
use camcraft_app::schema::PostRef;
use camcraft_app::verify::Warning;

use super::head_turn_9727::{JOB, Job, held_in, world_of};

/// The turns of `job` that are held with a spindle housing of `(diameter, length)`:
/// true for one that is held for a fixture.
fn turns_held(job: &Job<'_>, housing: Option<(f64, f64)>) -> Vec<bool> {
    let world = world_of(job);
    let mut head = camcraft_app::machine::of_setup(&world, None).1.expect("machine");
    (head.spindle_d, head.spindle_len) = housing.unzip();
    History::default().execute(&world, LoadMachine::new(&world, "head.mch".into(), Some(head)).expect("machine"));
    held_in(&world).iter().filter_map(|w| if let Warning::HeadTurnHit { fixture, .. } = w { Some(*fixture) } else { None }).collect()
}

/// The tool ends 120 mm over its tip, at Y-155 on the plane of the front face. A clamp from
/// Y-180 to Y-170 is under the clearance height, and only the housing gets to it.
#[test]
fn the_spindle_housing_is_swept_on_the_turn() {
    let clamp = Some((Point3::new(-10.0, -180.0, 0.0), Point3::new(10.0, -170.0, 50.0)));
    let job = Job { origin: 40.0, clearance: 55.0, clamp, ..JOB };
    assert!(turns_held(&job, None).is_empty(), "no housing");
    assert_eq!(turns_held(&job, Some((100.0, 100.0))), [true]);
}

/// Where the turn also crosses X and Y, the low side of a wide housing is the lowest point:
/// 120 mm up the tool at 30 degrees, less the half of 500 mm across.
#[test]
fn the_low_side_of_the_spindle_housing_counts_where_x_and_y_are_not_known() {
    let job = Job { origin: 40.0, clearance: 43.0, tilt: (30.0, 0.0), at: Some((0.0, -20.0)), slot: Some((0.0, 10.0)), ..JOB };
    assert!(turns_held(&job, None).is_empty(), "no housing");
    assert_eq!(turns_held(&job, Some((500.0, 100.0))), [false]);
}

/// No shipped post that posts on this machine turns the head first. A script of the user
/// that declares it is taken at its word, and the same script without the word is read.
#[test]
fn a_script_that_declares_the_turn_first_is_not_read_by_this_law() {
    let text = posting::builtin_post_text("Fanuc").expect("fanuc.cps");
    let dir = std::env::temp_dir().join(format!("camcraft_9727_order_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let world = world_of(&Job { origin: 40.0, clearance: 43.0, ..JOB });
    let held = [("plain.cps", text.to_string()), ("declared.cps", format!("{text}\nrotariesBeforeTraverse = true;\n"))].map(|(name, script)| {
        let file = dir.join(name);
        std::fs::write(&file, script).expect("write the script");
        let post = PostRef::File(file.to_string_lossy().into_owned());
        History::default().execute(&world, SelectPost::new(&world, post).expect("post"));
        held_in(&world).iter().any(|w| matches!(w, Warning::HeadTurnHit { .. }))
    });
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(held, [true, false], "plain, declared");
}
