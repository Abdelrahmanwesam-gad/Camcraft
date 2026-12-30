//! The path kernel works in CamCraft only (`camcraft_pathkernel::host`): a
//! program that is not CamCraft gets no path, and the app gets its path.
//!
//! What a different program sees is read in a process of its own: in this
//! one another test can have started the V2 planner before.

use camcraft_app::operation::planner_choice::Planner;
use camcraft_motion::pathkernel::{PlannerEngine, host, plan::Plan};

#[test]
#[ignore = "runs in the process that `a_different_program_gets_no_path` starts"]
fn outside() {
    assert_eq!(Plan::new(Vec::new()).map_err(|r| r.reason()), Err("Error 0; no_usecase - contact maintainer"));
    // The old planner does not open the kernel.
    assert_eq!(Planner { env: None, v2: false }.engine(), PlannerEngine::Old);
    assert!(Plan::new(Vec::new()).is_err());
    // CamCraft selects the V2 planner.
    assert_eq!(Planner { env: None, v2: true }.engine(), PlannerEngine::New);
    assert!(Plan::new(Vec::new()).is_ok());
}

#[test]
fn a_different_program_gets_no_path() {
    if host::FOR_TESTS {
        // Built together with the tests of the kernel (`cargo test --workspace`): it is open there.
        return;
    }
    let exe = std::env::current_exe().expect("the test program");
    let name = std::thread::current().name().expect("a test has a name").replace("a_different_program_gets_no_path", "outside");
    let run = std::process::Command::new(exe).args(["--ignored", "--exact", &name]).output().expect("it starts");
    let text = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success() && text.contains("1 passed"), "{text}");
}
