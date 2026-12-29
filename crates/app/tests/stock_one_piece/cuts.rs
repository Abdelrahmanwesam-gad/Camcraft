//! A laser, a torch, a wire and a jet take material away too, and each example project stays quiet.
//! Provenance: our own tests.

use std::path::{Path, PathBuf};

use camcraft_app::operation::export_agie_inspection;
use camcraft_app::{posting, project, script};
use serde_json::{Value, json};

use super::doc::Doc;
use super::oracle;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(name: &str) -> Value {
    let path = root().join("crates/app/tests/fixtures").join(name);
    serde_json::from_str(&std::fs::read_to_string(path).expect("a fixture")).expect("json")
}

/// A project of one operation, in a second setup that takes over the block of the first one.
fn in_a_second_setup(mut file: Value, first: &str, second: &str) -> String {
    let entities = file["entities"].as_array_mut().expect("entities");
    let mut stock = entities.iter().find(|e| e["kind"] == "stock").expect("a stock").clone();
    for e in entities.iter_mut() {
        if e["kind"] == "stock" {
            e["stock_material"] = json!(first);
        }
        if e["kind"] == "operation" {
            e["operation"]["setup"] = json!("Setup2");
        }
    }
    stock["name"] = json!("Setup2/Stock");
    stock["stock_material"] = json!(second);
    let setup = |name: &str, stock: &str, wcs: &str, order: u32| json!({ "name": name, "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0], "kind": "setup", "setup": { "stock": stock, "wcs": wcs, "datum_from": "", "order": order } });
    let one = setup("Setup1", "Stock", "G54", 0);
    let mut two = setup("Setup2", "Setup2/Stock", "Setup2/WCS", 1);
    two["setup"]["stock_source"] = json!("from_previous");
    entities.extend([stock, one, two]);
    file.to_string()
}

fn held(text: &str) -> bool {
    let d = Doc::open(text);
    let gate = posting::verification_report(&d.w);
    let held = gate.kind_names().contains(&Some("one_piece_two_materials"));
    assert_eq!(held, !oracle::pairs(&d).is_empty(), "{:?}", gate.problems);
    held
}

/// The post of the document's own machine, generated again.
fn post(text: &str) -> Result<String, String> {
    Doc::open(text).program()
}

#[test]
fn a_laser_and_a_torch_cut_too() {
    for name in ["broken_outline_6876456_laser_whole.camproj", "broken_outline_6876456_plasma_holes.camproj"] {
        let (two, one) = (in_a_second_setup(fixture(name), "mild_steel", "brass"), in_a_second_setup(fixture(name), "mild_steel", "mild_steel"));
        assert!(held(&two) && !held(&one), "{name}");
        let why = post(&two).expect_err("held");
        assert!(why.contains("one piece, two materials: Setup1 says Mild steel, Setup2 says Brass"), "{name}: {why}");
        if let Err(why) = post(&one) {
            assert!(!why.contains("one piece"), "{name}: {why}");
        }
    }
}

/// A wire job, by the script of the example; `more` runs after it.
fn wire(dir: &Path) -> Value {
    let source = include_str!("../../../../examples/agie/punch.camscript");
    let (build, _) = source.split_once("cam.generate();").expect("the script");
    let model = json!(root().join("examples/agie/punch.obj").display().to_string()).to_string();
    let file = dir.join("wire.camproj");
    let script = format!("{}\ncam.generate();\ncam.save({});", build.replace("\"examples/agie/punch.obj\"", &model), json!(file));
    let out = script::run(&script);
    assert!(out.ok, "{:?}", out.errors);
    serde_json::from_str(&std::fs::read_to_string(file).expect("the project")).expect("json")
}

const AGIE: &str = "Agie Wire EDM (AgieVision)";

/// The Agie export asks through the common gate, and writes no job.
#[test]
fn a_wire_cuts_too_and_the_agie_export_asks() {
    let dir = tempfile::tempdir().expect("a folder");
    let file = wire(dir.path());
    let two = in_a_second_setup(file.clone(), "mild_steel", "brass");
    let one = in_a_second_setup(file, "mild_steel", "mild_steel");
    assert!(held(&two) && !held(&one));
    let run = |text: &str, to: &str| {
        let d = Doc::open(text).generated();
        let options = [("separationLengthMm".to_owned(), camcraft_app::post::options::OptionValue::Float(1.0))].into_iter().collect();
        posting::post_script_with_script_options(&d.w, &dir.path().join(to), AGIE, Some(&options)).map(drop)
    };
    let why = run(&two, "TWO").expect_err("held");
    assert!(why.contains("one piece, two materials"), "{why}");
    assert!(!dir.path().join("TWO").exists());
    if let Err(why) = run(&one, "ONE") {
        assert!(!why.contains("one piece"), "{why}");
        println!("the same material: {why}");
    }
}

/// The files for the inspection are no program. `main` makes them without the gate, but only for a
/// setup with its own stock and no material, so no pair can be there.
#[test]
fn the_agie_inspection_takes_no_setup_of_a_pair() {
    let source = include_str!("../../src/operation/agie_inspection.rs");
    assert!(source.contains("Some(crate::setup_stock::StockSource::FromPrevious)") && source.contains("stock_material::in_force(world, declared).is_some()"));
    let dir = tempfile::tempdir().expect("a folder");
    let d = Doc::open(&in_a_second_setup(wire(dir.path()), "mild_steel", "brass"));
    let to = dir.path().join("inspect");
    assert!(export_agie_inspection(&d.w, "Punch1", &to).is_err() && !to.exists());
}

#[test]
fn a_jet_cuts_too() {
    // The document of the laser, with a jet: the hold reads the operation and not the machine.
    let mut file = fixture("broken_outline_6876456_laser_whole.camproj");
    for e in file["entities"].as_array_mut().expect("entities") {
        if e["kind"] == "operation" {
            let clearance = e["operation"]["params"]["laser_profile"]["clearance_z"].clone();
            e["operation"]["params"] = json!({ "waterjet_profile": { "clearance_z": clearance, "top_z": 3.0, "bottom_z": 0.0, "feed": 250.0 } });
        }
    }
    assert!(held(&in_a_second_setup(file.clone(), "mild_steel", "brass")));
    assert!(!held(&in_a_second_setup(file, "mild_steel", "mild_steel")));
}

fn projects(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("a folder") {
        let path = e.expect("an entry").path();
        if path.is_dir() {
            projects(&path, out);
        } else if path.extension().is_some_and(|x| x == "camproj") {
            out.push(path);
        }
    }
}

/// No example project of the repository has the new hold.
#[test]
fn no_example_project_is_held() {
    let mut all = Vec::new();
    projects(&root().join("examples"), &mut all);
    projects(&root().join("docs"), &mut all);
    projects(&root().join("crates/app/tests/fixtures"), &mut all);
    assert!(all.len() > 40, "{}", all.len());
    let mut several = 0;
    for path in &all {
        let text = std::fs::read_to_string(path).expect("a project");
        let world = camcraft_app::world::new_world();
        project::open(&world, &text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(camcraft_app::stock_one_piece::problems(&world), Vec::<String>::new(), "{}", path.display());
        several += usize::from(camcraft_app::setup::names(&world).len() > 1);
    }
    println!("{} projects, {several} with several setups", all.len());
}
