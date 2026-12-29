//! #9632: a pick is a word for the piece. No other word of a setup on it comes back at a later
//! step, whichever that is.
//! Provenance: our own tests.

use camcraft_app::commands::DeleteSetup;

use super::*;

/// The tool of the review: brass S4000 F1200, steel S1500 F120.
pub(super) fn tool() -> Doc {
    Doc::empty((4000.0, 800.0), &[(STEEL, 1500.0, 120.0), (BRASS, 4000.0, 1200.0)])
}

/// A block of brass in Setup1. Setup2 is made with its datum and takes the stock over; it has a
/// Face. Then steel is picked with `active` active.
fn job(active: usize) -> Doc {
    let mut d = tool();
    d.setup(None);
    d.on(1);
    d.stock();
    d.material(1, BRASS);
    d.setup(Some("Setup1"));
    takes(&mut d, 2);
    d.on(2);
    d.face(2);
    assert_eq!((d.reads(2), d.words(2)[0].as_str()), (BRASS, "S4000"));
    d.material(active, STEEL);
    assert_eq!((d.reads(1), d.reads(2)), (STEEL, STEEL));
    d
}

fn takes(d: &mut Doc, setup: usize) {
    if stock_material::source_setup(&d.w, Some(&name(setup))) == Some(name(setup)) {
        d.source(setup, StockSource::FromPrevious);
    }
}

/// `None`: the program of `setup` runs steel, S1500 and no feed over the F120 of its row but the
/// plunge feed. Else what it runs.
fn no_steel(d: &Doc, setup: usize, what: &str) -> Option<String> {
    let words = d.words(setup);
    let steel = d.reads(setup) == STEEL && words[0] == "S1500" && words.contains(&"F120.".to_owned()) && !words.contains(&"F1200.".to_owned());
    (!steel).then(|| format!("{what}: {:?} {words:?}", d.reads(setup)))
}

fn posts_steel(d: &Doc, setup: usize, what: &str) {
    assert_eq!(no_steel(d, setup, what), None);
}

fn new_setup_three(d: &mut Doc) {
    d.setup(Some("Setup2"));
    d.on(3);
    d.face(3);
}

/// The rows of the review, each one read, also after one that is wrong.
#[test]
fn the_old_word_does_not_come_back_at_the_next_step() {
    let mut wrong = Vec::new();
    for active in [1, 2] {
        let row = |what: &str| format!("steel picked in Setup{active}, {what}");
        let mut d = job(active);
        wrong.extend(no_steel(&d, 2, &row("no next step")));
        let before = project::save_text(&d.w).expect("save");
        d.h.execute(&d.w, DeleteSetup::new(&d.w, "Setup1").expect("delete"));
        wrong.extend(no_steel(&d, 2, &row("A: Setup1 is deleted")));
        d.h.undo(&d.w);
        assert_eq!(project::save_text(&d.w).expect("save"), before);
        d.source(2, StockSource::Own);
        wrong.extend(no_steel(&d, 2, &row("B: Setup2 goes to its own stock")));
        let mut d = job(active);
        new_setup_three(&mut d);
        wrong.extend(no_steel(&d, 3, &row("C or D: a new Setup3 with the datum of Setup2")));
        takes(&mut d, 3);
        wrong.extend(no_steel(&d, 3, &row("the new Setup3 takes the stock over")));
        // The undo of the pick gives each stock its own word back.
        let mut d = job(active);
        d.h.undo(&d.w);
        let own = |s: &str| setup::stock_entity(&d.w, Some(s)).and_then(|e| stock_material::of_entity(&d.w, &e));
        assert_eq!((own("Setup1"), own("Setup2")), (BRASS, BRASS));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A copy of the datum is the piece that the setup cuts, also where nobody picked after the
/// takeover: Setup2 has brass of its own and takes over steel.
#[test]
fn a_copy_of_the_datum_has_the_word_of_the_piece() {
    let mut d = tool();
    for (i, m) in [(1, STEEL), (2, BRASS)] {
        d.setup(None);
        d.on(i);
        d.stock();
        d.material(i, m);
    }
    d.source(2, StockSource::FromPrevious);
    new_setup_three(&mut d);
    posts_steel(&d, 3, "the copy");
}

/// The warning on a project of before asks for a pick. After it the brass is gone for good.
#[test]
fn a_pick_in_a_project_of_before_ends_its_second_word() {
    let mut d = tool();
    for (i, m) in [(1, STEEL), (2, BRASS)] {
        d.setup(None);
        d.on(i);
        d.stock();
        d.material(i, m);
    }
    d.face(2);
    let mut file: Value = serde_json::from_str(&project::save_text(&d.w).expect("save")).expect("json");
    let setup = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Setup2").expect("Setup2");
    setup["setup"]["stock_source"] = json!("from_previous");
    let mut d = Doc::open(&file.to_string());
    assert_eq!((d.reads(2), d.words(2)[0].as_str()), (BRASS, "S4000"));
    d.material(2, STEEL);
    posts_steel(&d, 2, "the pick");
    d.source(2, StockSource::Own);
    posts_steel(&d, 2, "F: its own stock");
}

/// Setup2 gets a new stock of its own while it takes the steel over: the word is that of the block
/// as it is then, and undo takes it away with the stock.
#[test]
fn a_new_own_stock_has_the_word_of_the_block() {
    let mut d = job(1);
    let before = project::save_text(&d.w).expect("save");
    d.delete_stock(2);
    d.on(2);
    d.stock();
    d.source(2, StockSource::Own);
    posts_steel(&d, 2, "its own new stock");
    for _ in 0..4 {
        assert!(d.h.undo(&d.w));
    }
    assert_eq!(project::save_text(&d.w).expect("save"), before);
}

/// A Face in each setup of a block that was picked, deleted and made again while Setup2 takes it
/// over. `between`: what happens before the new block.
fn made_again(document: Option<WorkMaterial>, pick: Option<WorkMaterial>, between: impl FnOnce(&mut Doc)) -> Doc {
    let mut d = tool();
    if document.is_some() {
        d.h.execute(&d.w, SetWorkMaterial::new(&d.w, document).expect("the document"));
    }
    d.setup(None);
    d.on(1);
    d.stock();
    d.material(1, pick);
    d.setup(Some("Setup1"));
    takes(&mut d, 2);
    d.delete_stock(1);
    between(&mut d);
    d.on(1);
    d.stock();
    for setup in [1, 2] {
        d.on(setup);
        d.face(setup);
    }
    d
}

/// A new block has no word, as on `main`. Setup1 reads the document. It hides no word of Setup2,
/// which keeps the one of its own stock, also as on `main`. A line names both materials, at the
/// post too, until the next pick; none where they are the same.
#[test]
fn a_block_that_is_made_again_has_no_word_and_hides_none() {
    let (steel, brass) = (["S1500", "F120."], ["S4000", "F1200."]);
    for (document, pick, want) in [(STEEL, BRASS, [steel, brass]), (BRASS, STEEL, [brass, steel]), (None, STEEL, [brass, steel]), (STEEL, STEEL, [steel, steel])] {
        let mut d = made_again(document, pick, |_| {});
        for (setup, want) in [1, 2].into_iter().zip(want) {
            let words = d.words(setup);
            assert!(want.iter().all(|w| words.iter().any(|x| x == w)), "{document:?}, {pick:?}, Setup{setup}: {words:?}");
        }
        let lines = camcraft_app::stock_material_kept::notes(&d.w);
        assert_eq!(lines.len(), usize::from(document != pick), "{lines:?}");
        if document == pick {
            continue;
        }
        let its = |m: Option<WorkMaterial>| m.map_or("no material", WorkMaterial::label);
        assert!(["Setup1", "Setup2", its(document), its(pick)].iter().all(|w| lines[0].contains(w)), "{lines:?}");
        for op in ["Op1", "Op2"] {
            d.h.execute(&d.w, GenerateOperation::new(&d.w, op).expect("generate"));
        }
        assert!(posting::verification_report(&d.w).warnings.iter().any(|w| w.message == lines[0]), "the post names them");
        d.material(1, pick);
        assert!(camcraft_app::stock_material_kept::notes(&d.w).is_empty(), "a pick writes the piece");
        assert_eq!((d.reads(1), d.reads(2)), (pick, pick));
    }
}

/// The jobs of the third review. The document says steel, and the brass of a deleted block does not
/// come back: not after a later pick, not in a new setup with the old name, not after an undo.
#[test]
fn the_word_of_a_deleted_block_never_comes_back() {
    let mut wrong = Vec::new();
    let mut read = |d: &Doc, what: &str| wrong.extend([1, 2].into_iter().filter_map(|setup| no_steel(d, setup, &format!("{what}, Setup{setup}"))));
    let picked_between = made_again(STEEL, BRASS, |d| {
        d.source(2, StockSource::Own);
        d.material(2, STEEL);
        d.source(2, StockSource::FromPrevious);
    });
    read(&picked_between, "1: steel is picked in Setup2 between");
    let new_setups = made_again(STEEL, BRASS, |d| {
        for setup in ["Setup2", "Setup1"] {
            d.h.execute(&d.w, DeleteSetup::new(&d.w, setup).expect("delete"));
        }
        d.setup(None);
        d.setup(None);
        d.source(2, StockSource::FromPrevious);
    });
    read(&new_setups, "2: two new setups with the old names");
    let undone = made_again(STEEL, STEEL, |d| {
        let deleted = project::save_text(&d.w).expect("save");
        d.on(1);
        d.stock();
        d.material(1, BRASS);
        d.delete_stock(1);
        while project::save_text(&d.w).expect("save") != deleted {
            assert!(d.h.undo(&d.w));
        }
    });
    read(&undone, "3: the brass was undone");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The jobs of the fourth review, by their numbers.
#[test]
fn a_new_block_without_a_word_runs_no_old_material() {
    let mut wrong = Vec::new();
    // 1: Setup2 takes over from Setup1, which has no stock. The brass there is undone.
    let mut d = tool();
    d.h.execute(&d.w, SetWorkMaterial::new(&d.w, STEEL).expect("the document"));
    d.setup(None);
    d.setup(None);
    d.source(2, StockSource::FromPrevious);
    d.on(1);
    let before = project::save_text(&d.w).expect("save");
    d.stock();
    d.material(1, BRASS);
    d.delete_stock(1);
    while project::save_text(&d.w).expect("save") != before {
        assert!(d.h.undo(&d.w));
    }
    d.stock();
    for setup in [1, 2] {
        d.on(setup);
        d.face(setup);
        wrong.extend(no_steel(&d, setup, &format!("1, Setup{setup}")));
    }
    // 2: Setup2 has brass, Setup3 takes it over. The stock of Setup2 is deleted, and Setup2 takes
    // over Setup1, where steel is picked. Then Setup2 has a new stock of its own.
    let mut d = tool();
    d.h.execute(&d.w, SetWorkMaterial::new(&d.w, STEEL).expect("the document"));
    for i in 1..=3 {
        d.setup(None);
        d.on(i);
        d.stock();
    }
    d.material(2, BRASS);
    d.source(3, StockSource::FromPrevious);
    d.delete_stock(2);
    d.source(2, StockSource::FromPrevious);
    d.material(1, STEEL);
    d.source(2, StockSource::Own);
    d.on(2);
    d.stock();
    for setup in [2, 3] {
        d.on(setup);
        d.face(setup);
        wrong.extend(no_steel(&d, setup, &format!("2, Setup{setup}")));
    }
    // 3 and 4: the document says brass and steel was picked. Setup2 stays steel.
    let undone = made_again(BRASS, STEEL, |d| {
        d.h.execute(&d.w, SetWorkMaterial::new(&d.w, Some(WorkMaterial::Stainless304)).expect("the document"));
        assert!(d.h.undo(&d.w));
    });
    wrong.extend(no_steel(&undone, 2, "3, Setup2"));
    let opened = made_again(BRASS, STEEL, |d| *d = Doc::open(&project::save_text(&d.w).expect("save")));
    wrong.extend(no_steel(&opened, 2, "4, Setup2"));
    let copied = made_again(BRASS, STEEL, |d| d.setup(Some("Setup2")));
    wrong.extend(no_steel(&copied, 2, "a copy of Setup2 between, Setup2"));
    // 5: the block was brass, and both setups are deleted.
    let mut d = tool();
    d.h.execute(&d.w, SetWorkMaterial::new(&d.w, STEEL).expect("the document"));
    d.setup(None);
    d.on(1);
    d.stock();
    d.material(1, BRASS);
    d.setup(Some("Setup1"));
    takes(&mut d, 2);
    d.delete_stock(1);
    for setup in ["Setup2", "Setup1"] {
        d.h.execute(&d.w, DeleteSetup::new(&d.w, setup).expect("delete"));
    }
    d.setup(None);
    d.setup(None);
    d.source(2, StockSource::FromPrevious);
    d.on(1);
    d.stock();
    d.face(1);
    wrong.extend(no_steel(&d, 1, "5, Setup1"));
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A pick for the document does not end the word of an own stock, as on `main`: the brass of
/// Setup2 was picked for that stock. The block without a word does not hide it.
#[test]
fn a_pick_for_the_document_leaves_the_word_of_an_own_stock() {
    let mut d = tool();
    for i in [1, 2] {
        d.setup(None);
        d.on(i);
        d.stock();
    }
    d.material(2, BRASS);
    d.source(2, StockSource::FromPrevious);
    d.h.execute(&d.w, SetWorkMaterial::new(&d.w, STEEL).expect("the document"));
    assert_eq!((d.reads(1), d.reads(2)), (STEEL, BRASS));
    d.source(2, StockSource::Own);
    assert_eq!(d.reads(2), BRASS);
}

/// Brass is picked last: S4000 in each setup, also where `main` still has the steel of before.
/// It is what the user picked for the piece.
#[test]
fn a_faster_material_that_is_picked_last_counts_too() {
    let mut d = job(1);
    d.material(1, BRASS);
    d.h.execute(&d.w, DeleteSetup::new(&d.w, "Setup1").expect("delete"));
    assert_eq!((d.reads(2), d.words(2)[0].as_str()), (BRASS, "S4000"));
}

/// An agent hears of the feeds that went down beside its call.
#[test]
fn an_answer_names_the_feeds_that_went_down() {
    let mut s = camcraft_app::mcp::Server::new();
    let mut call = |tool: &str, args: Value| {
        let out = s.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } })).expect("a response")["result"].clone();
        assert_ne!(out["isError"], json!(true), "{tool}: {out}");
        out["structuredContent"].clone()
    };
    call("add_tool", json!({ "catalog": "EM-1000-4FL" }));
    call("edit_tool", json!({ "name": "EM-1000-4FL", "patch": { "cutting_data": [{ "material": "mild_steel", "rpm": 1500.0, "feed": 120.0 }] } }));
    for (setup, material) in [("Setup1", "mild_steel"), ("Setup2", "aluminium_6061")] {
        call("add_setup", json!({ "name": setup }));
        call("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
        call("set_stock_material", json!({ "material": material }));
    }
    call("add_operation", json!({ "kind": "Face", "tool": "EM-1000-4FL", "name": "Op2" }));
    let active = call("activate_setup", json!({ "name": "Setup1" }));
    assert!(active["lowered_feeds"].is_null(), "{active}");
    let answer = call("set_setup_stock_source", json!({ "setup": "Setup2", "source": "from_previous" }));
    assert_eq!(answer["lowered_feeds"], json!("1 operation: lower feeds for Mild steel"), "{answer}");
    let undone = call("undo", json!({}));
    assert!(undone["lowered_feeds"].is_null(), "{undone}");
}
