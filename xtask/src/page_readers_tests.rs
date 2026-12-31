//! Pins that a changed guide page selects the tests that read it (#10205).
//! Provenance: our own gate law; the red main of #10203.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::quick::{self, Diff, Quick};

fn repo() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(Path::to_path_buf).unwrap_or_default()
}

/// The suites that read one of the `changed` files.
fn readers(root: &Path, changed: &[&str]) -> BTreeSet<String> {
    let (mut libs, mut whole, mut why) = (BTreeSet::new(), BTreeSet::new(), BTreeMap::new());
    let changed: Vec<String> = changed.iter().map(|f| (*f).to_string()).collect();
    super::map(root, &changed, &mut libs, &mut whole, &mut why).expect("readers");
    whole
}

#[test]
fn a_page_change_alone_plans_the_test_that_reads_it() {
    let changed = vec!["site/content/guide/model-to-machine.md".to_string()];
    let hunks = |_: &str| -> Vec<String> { Vec::new() };
    let diff = Diff { changed: &changed, untracked: &[], hunks: &hunks, before: &|_| None };
    for wide in [false, true] {
        let Ok(Quick::Plan(p)) = quick::plan_with(&repo(), &diff, false, wide) else { panic!("no plan") };
        let steps: Vec<String> = p.steps.iter().map(|s| format!("{} {:?}", s.name, s.args)).collect();
        assert!(steps.iter().any(|s| s.contains("docs_troubleshooting")), "wide {wide}: {steps:#?}");
    }
}

/// One scan of the real repository: a scan for each page takes too long for a debug test.
#[test]
fn each_known_reader_of_a_guide_page_is_selected() {
    let pages = [
        "site/content/guide/model-to-machine.md",
        "site/content/guide/automate/ai.md",
        "site/content/guide/automate/mcp.md",
    ];
    let got = readers(&repo(), &pages);
    for suite in ["app:docs_troubleshooting", "app:ai_guide", "app:mcp_doc_drift", "app:first_router_part", "app:machine_library", "app:mcp"] {
        assert!(got.contains(suite), "{suite} missing from {got:?}");
    }
}

/// Which page selects which reader, on a throwaway workspace.
#[test]
fn a_page_selects_its_own_readers_and_a_fixture_keeps_its_reader() {
    let root = std::env::temp_dir().join(format!("xtask-page-readers-{}", std::process::id()));
    for (file, text) in [
        ("crates/app/tests/one.rs", r#"const P: &str = "site/content/guide/a.md";"#),
        ("crates/app/tests/folder.rs", r#"const P: &str = "site/content/guide";"#),
        ("crates/app/tests/data.rs", r#"const P: &str = "tests/fixtures/site/content/a.json";"#),
    ] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, text).expect("source");
    }
    let named = |changed: &str| readers(&root, &[changed]).into_iter().collect::<Vec<_>>();
    let (a, b) = (named("site/content/guide/a.md"), named("site/content/guide/b.md"));
    let data = named("crates/app/tests/fixtures/site/content/a.json");
    let outside = named("site/static/images/a.png");
    std::fs::remove_dir_all(&root).expect("cleanup");
    assert_eq!(a, ["app:folder", "app:one"]);
    assert_eq!(b, ["app:folder"]);
    assert_eq!(data, ["app:data"]);
    assert!(outside.is_empty(), "{outside:?}");
}
