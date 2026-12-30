//! #10010: the ordinary way of working behind an own stock in the same hold: fit the vise, make an operation, give it
//! its path, change it, put it off, and undo. What the seat check and the post say at each step.
//! Provenance: our own fixtures.

use super::steel::hole;
use super::*;

/// Job, the setup of the new operation and the place of the vise, then the answers of `main` (measured at af409936ce)
/// and the ones now. `off`: the vise is held for its height; `waits`: the note that a cut before it has no path; `P`: the
/// program posts, `x`: it does not.
const ROWS: [(&str, &str, &str); 24] = [
    ("Copy Setup1 right", "off+P off+x off+P off+x off+P off+P off+P off+x off+P", "P waits+x P waits+x P P P waits+x P"),
    ("Copy Setup1 wrong", "P x P x P P P x P", "off+P waits+x off+P waits+x off+P off+P off+P waits+x off+P"),
    ("Copy Setup2 right", "off+P waits+x off+P waits+x off+P off+P off+P waits+x off+P", "P waits+x P waits+x P P P waits+x P"),
    ("Copy Setup2 wrong", "P waits+x P waits+x P P P waits+x P", "off+P waits+x off+P waits+x off+P off+P off+P waits+x off+P"),
    ("Copy Setup3 right", "off+P off+x off+x off+x off+x off+P off+x off+x off+x", "P x P x P P P x P"),
    ("Copy Setup3 wrong", "P x P x P P P x P", "off+P off+x off+x off+x off+x off+P off+x off+x off+x"),
    ("Copy Setup4 right", "off+P off+x off+P off+x off+P off+P off+P off+x off+P", "P x P x P P P x P"),
    ("Copy Setup4 wrong", "P x P x P P P x P", "off+P off+x off+P off+x off+P off+P off+P off+x off+P"),
    ("Higher Setup1 right", "off+P off+x off+P off+x off+P off+P off+P off+x off+P", "P waits+x P waits+x P P P waits+x P"),
    ("Higher Setup1 wrong", "off+P off+x off+P off+x off+P off+P off+P off+x off+P", "off+P waits+x off+P waits+x off+P off+P off+P waits+x off+P"),
    ("Higher Setup2 right", "off+P waits+x off+P waits+x off+P off+P off+P waits+x off+P", "P waits+x P waits+x P P P waits+x P"),
    ("Higher Setup2 wrong", "off+P waits+x off+P waits+x off+P off+P off+P waits+x off+P", "off+P waits+x off+P waits+x off+P off+P off+P waits+x off+P"),
    ("Higher Setup3 right", "off+P off+x off+x off+x off+x off+x off+x off+x off+x", "P x x x x x x x x"),
    ("Higher Setup3 wrong", "off+P off+x off+x off+x off+x off+x off+x off+x off+x", "off+P off+x off+x off+x off+x off+x off+x off+x off+x"),
    ("Higher Setup4 right", "off+P off+x off+x off+x off+x off+P off+x off+x off+x", "P x x x x P x x x"),
    ("Higher Setup4 wrong", "off+P off+x off+x off+x off+x off+P off+x off+x off+x", "off+P off+x off+x off+x off+x off+P off+x off+x off+x"),
    ("Picked Setup1 right", "off+P off+x off+P off+x off+P off+P off+P off+x off+P", "off+P off+x off+P off+x off+P off+P off+P off+x off+P"),
    ("Picked Setup1 wrong", "P x P x P P P x P", "P x P x P P P x P"),
    ("Picked Setup2 right", "off+P waits+x off+P waits+x off+P off+P off+P waits+x off+P", "off+P waits+x off+P waits+x off+P off+P off+P waits+x off+P"),
    ("Picked Setup2 wrong", "P waits+x P waits+x P P P waits+x P", "P waits+x P waits+x P P P waits+x P"),
    ("Picked Setup3 right", "off+P off+x off+x off+x off+x off+P off+x off+x off+x", "off+P off+x off+x off+x off+x off+x off+x off+x off+x"),
    ("Picked Setup3 wrong", "P x P x P P P x P", "P x P x P P P x P"),
    ("Picked Setup4 right", "off+P off+x off+P off+x off+P off+P off+P off+x off+P", "off+P off+x off+P off+x off+P off+P off+P off+x off+P"),
    ("Picked Setup4 wrong", "P x P x P P P x P", "P x P x P P P x P"),
];

/// The lines of the seat check about the vise, and if the program posts.
fn says(world: &World, vise: &str) -> String {
    let word = |f: &Finding| match (f.level, f.kind) {
        (Level::Hold, "fixture_off_the_stock") => "off",
        (Level::Hold, "fixture_in_the_stock") => "in",
        (Level::Hold, _) => "held",
        (Level::Note, _) => "waits",
        _ => "warns",
    };
    let mut all: Vec<&str> = seat_check::findings(world).iter().filter(|f| f.fixture == vise).map(word).collect();
    all.push(if posting::post_setup_unwritten(world).is_ok() { "P" } else { "x" });
    all.join("+")
}

/// The answers at: the fit, a new operation in setup `at` with no path, its path, a change, the path again, the
/// operation off, and three times undo. `wrong`: the vise stands at the uncut block, as before.
fn steps(mid: Mid, at: &str, wrong: bool) -> Vec<String> {
    let (world, mut h) = job_with(mid);
    let cmd = fit3(&world).expect("fits");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let was = pose(&world, &name);
    let to = if wrong { -3.0 } else { low(&world) };
    h.execute(&world, MoveFixture::new(&world, &name, super::super::at(was.x, was.y, to)).expect("its place"));
    if at == "Setup4" {
        h.execute(&world, CreateSetup::new(&world, Some("Setup4"), Some("Setup3")).expect("Setup4"));
    }
    activate(&world, &mut h, at);
    let mut all = vec![says(&world, &name)];
    let before = matches!(at, "Setup1" | "Setup2");
    let top = if mid == Mid::Higher && at == "Setup2" { 35.0 } else { 29.0 };
    // Before the vise a hole that ends over the part, else an outline over the jaws.
    let cut = |deep: f64| if before { hole(2.0, 10.0, (top, 26.5 - deep)) } else { contour(26.0, 13.0 - deep) };
    let make = |h: &mut History| h.execute(&world, GenerateOperation::new(&world, "New").expect("a path"));
    h.execute(&world, CreateOperation::new(&world, "New", if before { "DR-0400" } else { TOOL }, if before { SrcRef::Stock } else { part() }, cut(0.0)).expect("an operation"));
    all.push(says(&world, &name));
    make(&mut h);
    all.push(says(&world, &name));
    h.execute(&world, EditOperationParams::new(&world, "New", cut(0.2)).expect("deeper"));
    all.push(says(&world, &name));
    make(&mut h);
    all.push(says(&world, &name));
    h.execute(&world, EditOperationParams::with_suppressed(&world, "New", true).expect("off"));
    all.push(says(&world, &name));
    for _ in 0..3 {
        assert!(h.undo(&world));
        all.push(says(&world, &name));
    }
    all
}

#[test]
fn each_step_of_the_work_has_its_answer() {
    let mut other = Vec::new();
    let mut rows = ROWS.iter();
    for mid in [Mid::Copy, Mid::Higher, Mid::Picked] {
        for at in ["Setup1", "Setup2", "Setup3", "Setup4"] {
            for wrong in [false, true] {
                let job = format!("{mid:?} {at} {}", if wrong { "wrong" } else { "right" });
                let (_, main, now) = rows.next().filter(|r| r.0 == job).expect("a row");
                let says = steps(mid, at, wrong).join(" ");
                println!("STEP {job} | {main} | {says}");
                if says != *now {
                    other.push(format!("{job}: {says}, not {now}"));
                }
                // A hold of `main` ends only for the vise that stands right, or while the seat waits for a path. Then
                // nothing posts. Under a picked block the right place is the one of that block.
                let right = !wrong && mid != Mid::Picked;
                for (was, is) in main.split(' ').zip(now.split(' ')) {
                    assert!(right || !was.contains("off") || is.contains("off") || is == "waits+x", "{job}: {was}, now {is}");
                }
            }
        }
    }
    assert!(other.is_empty(), "{other:#?}");
}

/// The simulation does not bring the stock to another machine. The kept answer and the word of the user for the old
/// stock both end there, and the word is there again with the machine.
#[test]
fn another_machine_of_the_document_asks_again() {
    let (world, mut h) = job_with(Mid::Two);
    let document = |name: &str| camcraft_app::commands::LoadMachine::builtin(&world, name).expect("a machine");
    h.execute(&world, document("Tormach 770M"));
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "Tormach 770M").expect("a machine"));
    let cmd = fit3(&world).expect("fits");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    h.execute(&world, ImportModel::from_mesh("My vise", cube(Point3::new(-40.0, 90.0, -60.0), Point3::new(40.0, 99.0, 0.0))));
    h.execute(&world, TagFixture::new(&world, "My vise", Some("Setup3")).expect("a fixture"));
    let of = |name: &str| seat_check::findings(&world).into_iter().filter(|f| f.fixture == name).collect::<Vec<_>>();
    assert!(of(&vise).is_empty() && of("My vise").len() == 1);
    h.execute(&world, camcraft_app::commands::ConfirmHang::new(&world, "My vise").expect("a look"));
    let word = held_stock::signature(&world, "Setup3");
    assert!(of("My vise").is_empty() && word.is_some());
    h.execute(&world, document("VMC 3-axis"));
    assert!(held_stock::rough(&world, Some("Setup3")).is_err_and(|why| why.contains("different machines")));
    assert!(of(&vise).iter().any(|f| f.level == Level::Hold && f.what.contains("cannot be judged")), "{:?}", of(&vise));
    assert_eq!(of("My vise").len(), 1);
    assert_eq!(held_stock::signature(&world, "Setup3"), None);
    assert!(h.undo(&world));
    assert!(of(&vise).is_empty() && of("My vise").is_empty() && held_stock::signature(&world, "Setup3") == word);
}

/// A tool that is gone from the library sizes no grid in the seat check. No program is written without it: the post
/// names the operation.
#[test]
fn a_tool_that_is_gone_is_named_by_the_post() {
    for (at, expect) in [("Setup1", "waits+x"), ("Setup3", "x")] {
        let (world, mut h) = job_with(Mid::Higher);
        let cmd = fit3(&world).expect("fits");
        let name = cmd.name().to_owned();
        h.execute(&world, cmd);
        activate(&world, &mut h, at);
        h.execute(&world, CreateOperation::new(&world, "New", "DR-0400", SrcRef::Stock, hole(2.0, 10.0, (29.0, 26.5))).expect("a hole"));
        h.execute(&world, GenerateOperation::new(&world, "New").expect("a path"));
        h.execute(&world, camcraft_app::commands::DeleteEntity::new(&world, "DR-0400").expect("the tool goes"));
        assert_eq!(says(&world, &name), expect, "{at}");
        assert!(posting::post_setup_unwritten(&world).is_err_and(|e| e.to_string().contains("New's tool 'DR-0400' is gone")), "{at}");
    }
}

/// The own stock of Setup2 is picked, and an empty Setup2b has a higher block after it. The vise stands at the picked
/// block, so it is in the uncut one of Setup2b by right, also while an operation has no path.
#[test]
fn a_vise_at_a_picked_block_is_right_while_a_path_is_missing() {
    for at in ["Setup1", "Setup3"] {
        let (world, mut h) = job_with(Mid::Two);
        assert!(pick(&world, &mut h, "Setup2", StockSource::Own));
        activate(&world, &mut h, "Setup2b");
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 64.0, dy: 53.72, dz: 35.0 }, Location::default()).expect("a block"));
        activate(&world, &mut h, "Setup3");
        let cmd = fit3(&world).expect("fits");
        assert!(near(seat(&cmd).0, -3.0), "{:?}", seat(&cmd));
        let name = cmd.name().to_owned();
        h.execute(&world, cmd);
        assert_eq!(says(&world, &name), "P");
        activate(&world, &mut h, at);
        let (tool, src, cut) = if at == "Setup1" { ("DR-0400", SrcRef::Stock, hole(2.0, 10.0, (29.0, 26.5))) } else { (TOOL, part(), contour(26.0, 13.0)) };
        h.execute(&world, CreateOperation::new(&world, "New", tool, src, cut).expect("an operation"));
        assert_eq!(says(&world, &name), "x", "{at}");
    }
}

/// The Face of Setup1 is edited and has no new path yet. The vise waits for it with the note alone, as it does for a cut
/// in the setup before. `main` holds this vise at each step: it reads the uncut block of Setup2.
#[test]
fn an_edited_face_of_the_first_setup_is_a_note_alone() {
    for mid in [Mid::Copy, Mid::Equal, Mid::Higher, Mid::Two] {
        let (world, mut h) = job_with(mid);
        let cmd = fit3(&world).expect("fits");
        let name = cmd.name().to_owned();
        h.execute(&world, cmd);
        let was = pose(&world, &name);
        h.execute(&world, MoveFixture::new(&world, &name, super::super::at(was.x, was.y, low(&world))).expect("its place"));
        let mut all = vec![says(&world, &name)];
        h.execute(&world, EditOperationParams::new(&world, "Top", face(27.2)).expect("less deep"));
        all.push(says(&world, &name));
        assert!(h.undo(&world));
        all.push(says(&world, &name));
        println!("EDITED {mid:?} {}", all.join(" "));
        assert_eq!(all, ["P", "waits+x", "P"], "{mid:?}");
    }
}
