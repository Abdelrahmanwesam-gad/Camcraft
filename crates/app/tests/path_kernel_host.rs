//! The path kernel works in CamCraft only (`camcraft_pathkernel::host`): a
//! program that is not CamCraft gets no region and no plan, and CamCraft
//! gets them when it selects the V2 planner.
//!
//! Gate map: covers app::operation (planner_choice), pathkernel::host.
//!
//! A target of its own: the flag belongs to the process, and each other
//! test that starts the V2 planner sets it. Only one test here touches it.

use camcraft_app::operation::planner_choice::Planner;
use camcraft_motion::geo2d::{Point2, Region};
use camcraft_motion::pathkernel::entry::ExactHelix;
use camcraft_motion::pathkernel::region::EMPTY_CENTER;
use camcraft_motion::pathkernel::{
    Bounds, Chain, ChainRegion, MaterialSide, PlanarRegion, PlannerEngine, Selection, ToolShape, WorkPlane, host, plan::Plan, region as area,
};

const REFUSED: Option<&str> = Some("Error 0; no_usecase - contact maintainer");

/// What each door of the kernel says: a region of chains, a region of an
/// area by its parts (an empty one, so that an open door names that), an
/// area of a picked square, an exact helix (the Helical bore), and a plan.
fn doors() -> [Option<&'static str>; 5] {
    let at = |x: f64, y: f64| Point2::new(x, y);
    let plane = || WorkPlane::planar([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).expect("a plane");
    let tool = || ToolShape::disc(3.0, 0.0, true, 10.0).expect("a tool");
    let line = Selection::new(vec![Chain::open(vec![at(0.0, 0.0), at(10.0, 0.0)]).expect("a line")]).expect("a selection");
    let square = Selection::face(vec![at(0.0, 0.0), at(40.0, 0.0), at(40.0, 40.0), at(0.0, 40.0)], Vec::new()).expect("a square");
    let bounds = Bounds::new(None, Region::default(), 0.0, -5.0).expect("the bounds");
    let none = Region::default;
    [
        ChainRegion::new(plane(), &line, none(), tool()).err().map(|r| r.reason()),
        PlanarRegion::new(plane(), none(), MaterialSide::Inside, Vec::new(), Vec::new(), none(), none(), tool()).err().map(|r| r.reason()),
        area(&square, MaterialSide::Inside, &bounds, plane(), tool(), 0.0).err().map(|r| r.reason()),
        ExactHelix::new(at(0.0, 0.0), 3.0, 3.0, 0.0, 2.0, -5.0, true).err().map(|r| r.reason()),
        Plan::new(Vec::new()).err().map(|r| r.reason()),
    ]
}

#[test]
fn a_different_program_gets_no_path() {
    if host::FOR_TESTS {
        println!("skipped: built together with the tests of the kernel, which open it");
        return;
    }
    assert_eq!(doors(), [REFUSED; 5]);
    // The old planner does not open the kernel.
    assert_eq!(Planner { env: None, v2: false }.engine(), PlannerEngine::Old);
    assert_eq!(doors(), [REFUSED; 5]);
    // CamCraft selects the V2 planner.
    assert_eq!(Planner { env: None, v2: true }.engine(), PlannerEngine::New);
    assert_eq!(doors(), [None, Some(EMPTY_CENTER), None, None, None]);
}

/// The lines of a `Cargo.toml` that turn on the feature `tests` of the
/// kernel outside `[dev-dependencies]`: with one of them each program that
/// is built from the crate has an open kernel.
fn opens_the_kernel(manifest: &str) -> Vec<&str> {
    let (mut section, mut found) = ("", Vec::new());
    for line in manifest.lines().map(|l| l.split('#').next().unwrap_or("").trim()) {
        if line.starts_with('[') && line.ends_with(']') {
            section = line;
        }
        let names = line.contains("camcraft-pathkernel") || section.contains("camcraft-pathkernel");
        let on = line.contains("\"tests\"") || line.contains("camcraft-pathkernel/tests");
        if names && on && !section.contains("dev-dependencies") {
            found.push(line);
        }
    }
    found
}

#[test]
fn no_shipped_crate_opens_the_kernel_by_its_feature() {
    let bad = "[dependencies]\ncamcraft-pathkernel = { workspace = true, features = [\"tests\"] }\n";
    assert_eq!(opens_the_kernel(bad).len(), 1);
    assert_eq!(opens_the_kernel("[dependencies.camcraft-pathkernel]\nfeatures = [\"tests\"]\n").len(), 1);
    assert_eq!(opens_the_kernel("[features]\ndefault = [\"camcraft-pathkernel/tests\"]\n").len(), 1);
    assert_eq!(opens_the_kernel(&bad.replace("[dependencies]", "[dev-dependencies]")).len(), 0);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![root.join("Cargo.toml"), root.join("xtask/Cargo.toml")];
    files.extend(std::fs::read_dir(root.join("crates")).expect("the crates").map(|e| e.expect("a crate").path().join("Cargo.toml")).filter(|p| p.is_file()));
    assert!(files.len() > 10, "the manifests of the workspace: {files:?}");
    for f in files {
        let text = std::fs::read_to_string(&f).expect("a manifest");
        assert!(opens_the_kernel(&text).is_empty(), "{}: {:?}", f.display(), opens_the_kernel(&text));
    }
}
