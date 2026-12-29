//! #9632: random commands over three setups, two tools (also with other edges) and three materials.
//!
//! The oracle, after each command, for the feed and the plunge feed of each operation:
//! - no number is above the one that was typed, or above the one of `main`;
//! - a command that types nothing makes no number greater, and a feed per tooth only where the feed
//!   is the one of `main` or lower; a pick of the material for the operation's own stock or document
//!   does as on `main`;
//! - the feed per tooth is at most the one of `main` for the same commands, the one that the tool
//!   states for the material of the block, or the one that the user typed. `main` reads the word
//!   of the setup's own stock, else the document's, and moves a feed at a pick only.
//!
//! - no speed and no feed is above the one of `main`, but where the last pick for the piece says
//!   another material; the feed is at most the one that the tool states for that.
//!
//! Undo and redo come between the commands. At the end undo gives the first document back and redo the last one.
//! Provenance: our own tests.

use std::collections::BTreeMap;

use camcraft_app::commands::turn_places::Places;
use camcraft_app::commands::{ChangeTool, PasteOperation, SetOperationSetup};
use camcraft_app::operation::OpParams;
use camcraft_app::schema::Operation;
use camcraft_app::cutting_rows;

use super::*;

const TINY: f64 = 1e-6;

pub(super) struct Dice(pub(super) u64);

impl Dice {
    pub(super) fn roll(&mut self, of: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).expect("a small number") % of
    }
}

/// What `main` has for the same commands.
#[derive(Clone, Default)]
struct Main {
    document: Option<WorkMaterial>,
    /// The word of the own stock of each setup.
    own: BTreeMap<String, Option<WorkMaterial>>,
    /// The same, where a pick is for the stock of the active setup alone: `main` as it is.
    plain: BTreeMap<String, Option<WorkMaterial>>,
    params: BTreeMap<String, OpParams>,
}

impl Main {
    fn reads(&self, setup: &str) -> Option<WorkMaterial> {
        self.own.get(setup).copied().flatten().or(self.document)
    }

    fn plainly(&self, setup: &str) -> Option<WorkMaterial> {
        self.plain.get(setup).copied().flatten().or(self.document)
    }

    /// A pick moves the feeds of the operations whose material `then` changes.
    fn pick(&mut self, d: &Doc, then: impl FnOnce(&mut Self), of: Option<&[String]>) {
        let before = self.clone();
        then(self);
        for (name, op) in ops(d) {
            let setup = op.setup.clone().unwrap_or_else(|| "Setup1".to_owned());
            if of.is_some_and(|of| !of.contains(&setup)) {
                continue;
            }
            let (from, to) = (before.reads(&setup), self.reads(&setup));
            if let Some(p) = cutting_rows::reseeded_params(&self.params[&name], &tool(d, &op.tool), from, to, self.document) {
                self.params.insert(name, p);
            }
        }
    }
}

fn ops(d: &Doc) -> BTreeMap<String, Operation> {
    model::named_entities(&d.w).into_iter().filter_map(|(n, e)| Some((n, model::operation_of(&d.w, &e)?))).collect()
}

fn tool(d: &Doc, name: &str) -> Tool {
    model::find_by_name(&d.w, name).and_then(|e| model::tool_of(&d.w, &e)).expect("tool")
}

/// The edges of the tool.
fn edges(t: &Tool) -> f64 {
    t.flutes.map_or(1.0, f64::from)
}

/// The edges that pass in a minute.
fn teeth(d: &Doc, op: &Operation) -> f64 {
    let t = tool(d, &op.tool);
    posting::posted_rpm_in(&d.w, op, &t) * edges(&t)
}

/// The feed and the plunge feed.
fn pair(p: &OpParams) -> [f64; 2] {
    let OpParams::Face { feed, plunge_feed, .. } = p else { panic!("a Face") };
    [*feed, *plunge_feed]
}

/// The bounds of an operation: the numbers, and the feeds per tooth that the user typed.
#[derive(Clone, Default)]
struct Typed {
    number: [Option<f64>; 2],
    turn: [f64; 2],
}

fn has_stock(d: &Doc, setup: &str) -> bool {
    setup::stock_entity(&d.w, Some(setup)).is_some()
}

/// What the sequences met.
#[derive(Default, Debug)]
struct Seen {
    lowered: usize,
    /// A speed above the one of `main`, by the word that says so.
    picked: usize,
    undone: usize,
}

#[test]
fn no_command_makes_a_feed_or_a_chip_greater() {
    let mut seen = Seen::default();
    for seed in 0..120 {
        sequence(seed, &mut seen);
    }
    println!("{seen:?}");
    assert!(seen.lowered > 100 && seen.picked > 20 && seen.undone > 60, "{seen:?}");
}

fn sequence(seed: u64, seen: &mut Seen) {
    let mut dice = Dice(9632 + seed);
    let mut d = Doc::empty((4000.0, 1200.0), &[(STEEL, 1500.0, 120.0), (BRASS, 5000.0, 600.0)]);
    d.tool("T2", (3000.0, 1200.0), &[(BRASS, 4000.0, 240.0)]);
    let (first, mut done) = (project::save_text(&d.w).expect("save"), 0);
    let materials = [STEEL, BRASS, Some(WorkMaterial::Stainless304), None];
    let (mut main, mut typed): (Main, BTreeMap<String, Typed>) = Default::default();
    let mut clip: Option<(Operation, Places, OpParams, Typed)> = None;
    for i in 1..=3 {
        d.setup(None);
        d.on(i);
        d.stock();
        done += 3;
        main.own.insert(name(i), None);
    }
    let (mut said, mut made) = (Vec::new(), 0);
    let mut last: Option<(usize, Main, BTreeMap<String, Typed>, String)> = None;
    for _ in 0..40 {
        // Undo the last command, whole; redo gives it back, or the chain goes on without it.
        if let Some((count, was, turns, text)) = last.take().filter(|_| dice.roll(6) == 0) {
            let after = project::save_text(&d.w).expect("save");
            (count..done).for_each(|_| assert!(d.h.undo(&d.w)));
            assert_eq!(project::save_text(&d.w).expect("save"), text, "seed {seed}: undo after {said:#?}");
            seen.undone += 1;
            if dice.roll(2) == 0 {
                (count..done).for_each(|_| assert!(d.h.redo(&d.w)));
                assert_eq!(project::save_text(&d.w).expect("save"), after, "seed {seed}: redo after {said:#?}");
            } else {
                (done, main, typed) = (count, was, turns);
                said.push("undo".to_owned());
            }
        }
        last = Some((done, main.clone(), typed.clone(), project::save_text(&d.w).expect("save")));
        let (before, i) = (ops(&d), 1 + dice.roll(3));
        let ran: BTreeMap<String, f64> = before.iter().map(|(n, op)| (n.clone(), teeth(&d, op))).collect();
        let some = before.keys().nth(dice.roll(before.len().max(1))).cloned();
        let m = materials[dice.roll(4)];
        let (mut states, mut edited) = (None, false);
        // The operations of a pick for their own stock or document: it gives a seed the feed of
        // its row, as on `main`.
        let mut named: Vec<String> = Vec::new();
        let what = match (dice.roll(12), some) {
            (0 | 1, _) => {
                d.on(i);
                done += 1;
                let Ok(pick) = SetStockMaterial::new(&d.w, m) else { continue };
                // The pick is for the piece, so the model gets it in each setup on that block, as if
                // the user of `main` picked it there one by one. This is the one rule that `main`
                // does not have: there each setup has a word of its own for one piece of metal.
                let of: Vec<String> = setup::names(&d.w).into_iter().filter(|s| stock_material::block_of(&d.w, Some(s)) == pick.stock_name() && has_stock(&d, s)).collect();
                let take = |main: &mut Main| main.own.extend(of.iter().map(|s| (s.clone(), m)));
                main.pick(&d, take, Some(&of));
                // `main` refuses the pick in a setup without a stock.
                if has_stock(&d, &name(i)) {
                    main.plain.insert(name(i), m);
                }
                named = before.iter().filter(|(_, op)| setup::stock_entity_name(&d.w, op.setup.as_deref()) == pick.stock_name()).map(|(n, _)| n.clone()).collect();
                d.h.execute(&d.w, pick);
                done += 1;
                format!("{m:?} for the stock of Setup{i}")
            }
            (2, _) => {
                let Ok(pick) = SetWorkMaterial::new(&d.w, m) else { continue };
                main.pick(&d, |main| main.document = m, None);
                let own = |op: &Operation| setup::stock_entity(&d.w, op.setup.as_deref()).and_then(|e| stock_material::of_entity(&d.w, &e));
                named = before.iter().filter(|(_, op)| own(op).is_none()).map(|(n, _)| n.clone()).collect();
                d.h.execute(&d.w, pick);
                done += 1;
                format!("{m:?} for the document")
            }
            (3 | 4, _) if i > 1 => {
                let to = [StockSource::Own, StockSource::FromPrevious][dice.roll(2)];
                let Ok(source) = SetSetupStockSource::new(&d.w, &name(i), to) else { continue };
                d.h.execute(&d.w, source);
                done += 1;
                format!("{to:?} for Setup{i}")
            }
            (5, _) => {
                if setup::stock_entity(&d.w, Some(&name(i))).is_some() {
                    d.delete_stock(i);
                    main.own.insert(name(i), None);
                    main.plain.insert(name(i), None);
                    done += 1;
                    format!("the stock of Setup{i} is deleted")
                } else {
                    d.on(i);
                    d.stock();
                    // A new own stock on a block that is there has the word of that block.
                    main.own.insert(name(i), setup::stock_entity(&d.w, Some(&name(i))).and_then(|e| stock_material::of_entity(&d.w, &e)));
                    done += 2;
                    format!("a stock for Setup{i}")
                }
            }
            (6, Some(op)) => {
                let (feed, plunge) = ([120.0, 240.0, 300.0, 600.0, 1200.0][dice.roll(5)], [100.0, 300.0][dice.roll(2)]);
                let Ok(edit) = EditOperationParams::with_params_patch(&d.w, &op, &json!({ "feed": feed, "plunge_feed": plunge })) else { continue };
                d.h.execute(&d.w, edit);
                done += 1;
                let turn = [feed / ran[&op], plunge / ran[&op]];
                typed.insert(op.clone(), Typed { number: [Some(feed), Some(plunge)], turn });
                main.params.insert(op.clone(), ops(&d)[&op].params.clone());
                states = Some(op.clone());
                format!("F{feed} and F{plunge} typed for {op}")
            }
            (7, Some(op)) => {
                let Ok(to) = SetOperationSetup::new(&d.w, &op, Some(&name(i))) else { continue };
                d.h.execute(&d.w, to);
                done += 1;
                format!("{op} to Setup{i}")
            }
            (8, Some(op)) => {
                let it = &before[&op];
                clip = Some((it.clone(), Places::copy(&d.w, it), main.params[&op].clone(), typed[&op].clone()));
                continue;
            }
            (9, _) if clip.is_some() => {
                let Some((mut op, places, params, was)) = clip.clone() else { continue };
                let (key, mut notes) = (format!("Paste{made}"), Vec::new());
                let stood = pair(&op.params);
                places.place(&d.w, &key, &mut op, &mut notes).expect("place");
                assert!(pair(&op.params).iter().zip(stood).all(|(now, was)| *now <= was), "seed {seed}: {said:?}");
                let Ok(paste) = PasteOperation::new(&d.w, &key, op, notes) else { continue };
                d.h.execute(&d.w, paste);
                (made, done) = (made + 1, done + 1);
                main.params.insert(key.clone(), params);
                typed.insert(key.clone(), was);
                format!("paste {key}")
            }
            (10, Some(op)) => {
                let off = !before[&op].suppressed;
                d.h.execute(&d.w, EditOperationParams::with_suppressed(&d.w, &op, off).expect("on or off"));
                done += 1;
                format!("{op} off: {off}")
            }
            (11, _) => {
                let key = ["T", "T2"][dice.roll(2)];
                let t = tool(&d, key);
                let flutes = if t.flutes == Some(4) { 2 } else { 4 };
                let Ok(edit) = ChangeTool::new(&d.w, key, Tool { flutes: Some(flutes), ..t }) else { continue };
                d.h.execute(&d.w, edit);
                done += 1;
                edited = true;
                // The user stated it: what each operation has a tooth now is his. A copy has its own.
                for (name, op) in ops(&d) {
                    let teeth = teeth(&d, &op);
                    let typed = typed.get_mut(&name).expect("an operation");
                    for (turn, feed) in typed.turn.iter_mut().zip(pair(&op.params)) {
                        *turn = turn.max(feed / teeth);
                    }
                }
                format!("{key} with {flutes} edges")
            }
            _ => {
                d.on(i);
                let t = ["T", "T2"][dice.roll(2)];
                let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "Face").expect("kind"));
                seed_for_tool(&d.w, &mut p, &tool(&d, t));
                done += 1;
                let key = format!("New{made}");
                let Ok(new) = CreateOperation::new(&d.w, &key, t, SrcRef::Stock, p.clone()) else { continue };
                d.h.execute(&d.w, new);
                (made, done) = (made + 1, done + 1);
                let rpm = teeth(&d, &ops(&d)[&key]);
                // The start numbers count as stated: the oracle is about what comes after.
                typed.insert(key.clone(), Typed { number: [None; 2], turn: pair(&p).map(|f| f / rpm) });
                main.params.insert(key.clone(), p);
                format!("{key} with {t} in Setup{i}")
            }
        };
        said.push(what);
        for i in 1..=3 {
            let (setup, t) = (name(i), tool(&d, "T"));
            let speed = |m| cutting_rows::row_in(&t, m).expect("a row").rpm;
            if speed(d.reads(i)) <= speed(main.plainly(&setup)) {
                continue;
            }
            let source = stock_material::source_setup(&d.w, Some(&setup)).expect("a setup");
            let block = setup::stock_entity(&d.w, Some(&source));
            let word = block.as_ref().and_then(|e| stock_material::of_entity(&d.w, e));
            // The word of the block, or that of the own stock: the pick that reached it last. A pick
            // of "no material" for the piece names the one of the document.
            let own = main.own[&setup].or(main.document) == d.reads(i);
            assert!(word.is_some() && word == d.reads(i) || own,"seed {seed}, {setup} on {source} (there: {}) reads {:?}, the word {word:?}, the model {:?}, `main` {:?}, document {:?}: faster after {said:#?}", block.is_some(), d.reads(i), main.own, main.plain, main.document);
            seen.picked += 1;
        }
        for (key, op) in ops(&d) {
            let t = tool(&d, &op.tool);
            let (rpm, now) = (teeth(&d, &op), pair(&op.params));
            let setup = op.setup.clone().unwrap_or_else(|| "Setup1".to_owned());
            let row = cutting_rows::row_in(&t, d.reads(setup[5..].parse().expect("a number"))).expect("a row");
            let m = &main.params[&key];
            let on_main = cutting_rows::row_in(&t, main.reads(&setup)).expect("a row").rpm * edges(&t);
            // A pick keeps a typed feed, as on `main`: what it gives a tooth then counts from here on.
            if named.contains(&key) && op.setup == before.get(&key).and_then(|op| op.setup.clone()) {
                let turn = &mut typed.get_mut(&key).expect("an operation").turn;
                *turn = [0, 1].map(|at| turn[at].max(pair(m)[at] / on_main));
            }
            for (at, now) in now.into_iter().enumerate() {
                let tell = || format!("seed {seed}, {key} {}: F{now} at {rpm} edges a minute after {said:#?}", ["feed", "plunge"][at]);
                assert!(typed[&key].number[at].is_none_or(|top| now <= top.max(pair(m)[at]) + TINY), "over the typed one: {}", tell());
                let bound = (pair(m)[at] / on_main).max(typed[&key].turn[at]).max(if at == 0 { row.feed / (row.rpm * edges(&t)) } else { 0.0 });
                let theirs = pair(m)[at];
                // Above `main` only where the last pick gives another material, and then at most the
                // feed that the tool states for that one.
                let picked = at == 0 && d.reads(setup[5..].parse().expect("a number")) != main.reads(&setup) && now <= row.feed + TINY;
                assert!(now <= theirs + TINY || picked, "above the F{theirs} of `main`: {}", tell());
                assert!(now / rpm <= bound + TINY || now <= theirs + TINY && rpm <= on_main + TINY || picked, "over {bound}: {}", tell());
                if let Some(was) = before.get(&key).filter(|_| states.as_ref() != Some(&key) && !named.contains(&key)) {
                    let was = pair(&was.params)[at];
                    assert!(now <= was + TINY && (edited || now / rpm <= was / ran[&key] + TINY || now <= theirs + TINY || picked), "from F{was} at {} edges a minute: {}", ran[&key], tell());
                    seen.lowered += usize::from(now < was);
                }
            }
        }
    }
    let last = project::save_text(&d.w).expect("save");
    for _ in 0..done {
        assert!(d.h.undo(&d.w));
    }
    assert_eq!(project::save_text(&d.w).expect("save"), first, "seed {seed}: undo");
    while d.h.redo(&d.w) {}
    assert_eq!(project::save_text(&d.w).expect("save"), last, "seed {seed}: redo");
}
