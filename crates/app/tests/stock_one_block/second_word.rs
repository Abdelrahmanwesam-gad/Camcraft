//! #9632: a pick is a word for the piece. No other word of a setup on it comes back at a later
//! step, whichever that is.
//! Provenance: our own tests.

use std::collections::BTreeSet;

use camcraft_app::commands::DeleteSetup;
use camcraft_app::commands::operation::ReorderSetup;

use super::random_commands::Dice;
use super::*;

/// The tool of the review: brass S4000 F1200, steel S1500 F120.
fn tool() -> Doc {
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

/// The block is deleted and made again, and so is the own stock of the setup that takes it over.
/// The document says brass.
#[test]
fn a_stock_that_is_made_again_keeps_the_word_of_the_piece() {
    let mut d = job(1);
    d.on(1);
    d.face(1);
    d.h.execute(&d.w, SetWorkMaterial::new(&d.w, BRASS).expect("the document"));
    for setup in [1, 2] {
        d.delete_stock(setup);
        assert_eq!(d.reads(2), STEEL, "Setup{setup} without a stock");
        d.on(setup);
        d.stock();
        for each in [1, 2] {
            assert_eq!(d.reads(each), STEEL, "Setup{each} after a new stock in Setup{setup}");
        }
    }
    d.source(2, StockSource::Own);
    posts_steel(&d, 2, "its own new stock");
    // Nobody takes it over now: a new block, as on `main`.
    d.delete_stock(1);
    d.on(1);
    d.stock();
    assert_eq!(d.reads(1), BRASS);
    // Another material for the document is a later pick for a stock without a word.
    let mut d = job(1);
    d.delete_stock(1);
    d.h.execute(&d.w, SetWorkMaterial::new(&d.w, BRASS).expect("the document"));
    d.on(1);
    d.stock();
    assert_eq!((d.reads(1), d.reads(2)), (BRASS, BRASS));
}

/// A delete that was undone does not count: the word is the last pick for the piece. Undo through
/// all of it gives the first project, byte for byte.
#[test]
fn a_delete_that_was_undone_does_not_give_an_old_word() {
    let mut d = job(1);
    d.on(1);
    let first = project::save_text(&d.w).expect("save");
    let make = |d: &mut Doc| {
        d.delete_stock(1);
        d.stock();
    };
    d.delete_stock(1);
    assert!(d.h.undo(&d.w));
    let mut steps = 0;
    for m in [BRASS, Some(WorkMaterial::Stainless304), STEEL] {
        d.h.execute(&d.w, SetStockMaterial::new(&d.w, m).expect("another material"));
        make(&mut d);
        assert_eq!((d.reads(1), d.reads(2)), (m, m));
        steps += 3;
        // Again, and the pick between is taken back.
        d.delete_stock(1);
        assert!(d.h.undo(&d.w));
    }
    // The pick says "none": the new block has none either.
    d.h.execute(&d.w, SetStockMaterial::new(&d.w, None).expect("no material"));
    make(&mut d);
    assert_eq!((d.reads(1), d.reads(2)), (None, None));
    let last = project::save_text(&d.w).expect("save");
    for _ in 0..steps + 3 {
        assert!(d.h.undo(&d.w));
    }
    assert_eq!(project::save_text(&d.w).expect("save"), first);
    for _ in 0..steps + 3 {
        assert!(d.h.redo(&d.w));
    }
    assert_eq!(project::save_text(&d.w).expect("save"), last);
}

/// The document says one material and the block was picked another one. The block is deleted and
/// made again while Setup2 takes it over: the pick counts, in both directions.
#[test]
fn a_block_that_is_made_again_has_the_pick_and_not_the_document() {
    for (document, pick, words) in [(STEEL, BRASS, ["S4000", "F1200."]), (BRASS, STEEL, ["S1500", "F120."])] {
        let mut d = tool();
        d.h.execute(&d.w, SetWorkMaterial::new(&d.w, document).expect("the document"));
        d.setup(None);
        d.on(1);
        d.stock();
        d.material(1, pick);
        d.setup(Some("Setup1"));
        takes(&mut d, 2);
        d.on(1);
        d.delete_stock(1);
        d.stock();
        for setup in [1, 2] {
            d.on(setup);
            d.face(setup);
            let posted = d.words(setup);
            assert!(d.reads(setup) == pick && words.iter().all(|w| posted.iter().any(|p| p == w)), "Setup{setup}, {pick:?}: {posted:?}");
        }
    }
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

/// A Face in the active setup, where there is stock for one.
fn try_face(d: &mut Doc, setup: usize) -> bool {
    let face = seed_params(KindInfo::ALL.iter().position(|k| k.label == "Face").expect("kind"));
    let Ok(new) = CreateOperation::new(&d.w, &format!("Op{setup}"), "T", SrcRef::Stock, face) else { return false };
    d.h.execute(&d.w, new);
    true
}

/// The law, on random chains: a pick, and then one to four steps. Each setup that was on the piece
/// at the pick, and each copy of one, reads the pick while it stands on that piece.
#[test]
fn after_a_pick_no_step_brings_another_word() {
    let (mut checked, mut gone) = (0, [0; 9]);
    for seed in 0..600 {
        let mut dice = Dice(4096 + seed);
        let mut d = tool();
        let words = [STEEL, BRASS, None, Some(WorkMaterial::Stainless304)];
        for i in 1..=4 {
            d.setup((i > 1 && dice.roll(3) == 0).then(|| name(i - 1)).as_deref());
            d.on(i);
            if setup::stock_entity(&d.w, Some(&name(i))).is_none() && dice.roll(8) > 0 {
                d.stock();
            }
            let word = words[dice.roll(4)];
            if let Ok(pick) = SetStockMaterial::new(&d.w, word) {
                d.h.execute(&d.w, pick);
            }
            if i > 1 && dice.roll(3) > 0 && let Ok(source) = SetSetupStockSource::new(&d.w, &name(i), StockSource::FromPrevious) {
                d.h.execute(&d.w, source);
            }
            if dice.roll(2) == 0 {
                try_face(&mut d, i);
            }
        }
        d.on(1 + dice.roll(4));
        let next = words[dice.roll(2)];
        let Ok(pick) = SetStockMaterial::new(&d.w, next) else { continue };
        let stock = pick.stock_name().to_owned();
        d.h.execute(&d.w, pick);
        let of = |d: &Doc, s: &str| stock_material::source_setup(&d.w, Some(s)).expect("a setup");
        let mut piece: BTreeSet<String> = setup::names(&d.w).into_iter().filter(|s| stock_material::block_of(&d.w, Some(s)) == stock).collect();
        let (mut said, start, mut steps) = (vec![format!("{next:?} for {piece:?}")], project::save_text(&d.w).expect("save"), 0);
        for _ in 0..=dice.roll(4) {
            let all = setup::names(&d.w);
            let at = all[dice.roll(all.len())].clone();
            let number: usize = at[5..].parse().expect("a number");
            let door = dice.roll(9);
            let has = setup::stock_entity(&d.w, Some(&at)).is_some();
            match door {
                0 if has => d.delete_stock(number),
                1 | 2 => {
                    d.on(number);
                    d.stock();
                    steps += 1;
                }
                3 => {
                    let to = [StockSource::Own, StockSource::FromPrevious][dice.roll(2)];
                    let Ok(source) = SetSetupStockSource::new(&d.w, &at, to) else { continue };
                    d.h.execute(&d.w, source);
                }
                4 => {
                    let op = format!("Op{number}");
                    if model::find_by_name(&d.w, &op).is_some() {
                        d.h.execute(&d.w, DeleteOperation::new(&d.w, &op).expect("delete"));
                        steps += 1;
                    }
                    let Ok(delete) = DeleteSetup::new(&d.w, &at) else { continue };
                    d.h.execute(&d.w, delete);
                }
                5 => {
                    let copy = has && piece.contains(&at);
                    d.setup(Some(&at));
                    let made = setup::active(&d.w).expect("the new setup");
                    if copy {
                        piece.insert(made);
                    }
                }
                6 => {
                    // Many orders are refused, so the first one that is not.
                    let ways = all.len() * all.len();
                    let from = dice.roll(ways);
                    let order = (0..ways).map(|i| (from + i) % ways).find_map(|i| ReorderSetup::new(&d.w, &all[i / all.len()], i % all.len()).ok());
                    let Some(order) = order else { continue };
                    d.h.execute(&d.w, order);
                }
                7 => {
                    let op = format!("Op{number}");
                    if model::find_by_name(&d.w, &op).is_some() {
                        d.h.execute(&d.w, DeleteOperation::new(&d.w, &op).expect("delete"));
                    } else {
                        d.on(number);
                        steps += 1;
                        if !try_face(&mut d, number) {
                            continue;
                        }
                    }
                }
                8 if piece.iter().all(|s| setup::stock_entity(&d.w, Some(&of(&d, s))).is_some()) => {
                    let Ok(document) = SetWorkMaterial::new(&d.w, words[dice.roll(4)]) else { continue };
                    d.h.execute(&d.w, document);
                }
                _ => continue,
            }
            (steps, gone[door]) = (steps + 1, gone[door] + 1);
            said.push(format!("door {door} at {at}"));
            let there = setup::names(&d.w);
            // A setup leaves the piece when it is deleted, when it stands on the stock of another one,
            // and when its stock is deleted and no other setup has it.
            let alone = |s: &str| setup::stock_entity(&d.w, Some(s)).is_none() && there.iter().all(|t| t == s || of(&d, t) != s);
            let stays: BTreeSet<String> = piece.iter().filter(|s| there.contains(s) && piece.contains(&of(&d, s)) && !(of(&d, s) == **s && alone(s))).cloned().collect();
            piece = stays;
            for s in &piece {
                let stock = |s: &str| setup::stock_entity(&d.w, Some(s)).is_some();
                if stock(&of(&d, s)) || of(&d, s) != *s && stock(s) {
                    assert_eq!(stock_material::in_force(&d.w, Some(s)), next, "seed {seed}, {s} on the stock of {} after {said:#?}", of(&d, s));
                    checked += 1;
                }
            }
        }
        for _ in 0..steps {
            assert!(d.h.undo(&d.w));
        }
        assert_eq!(project::save_text(&d.w).expect("save"), start, "seed {seed}: undo after {said:#?}");
    }
    println!("{checked} words, doors {gone:?}");
    assert!(checked > 1500 && gone.iter().all(|n| *n > 20), "{checked} {gone:?}");
}
