//! #9632, the law on random chains: after a pick each setup on the piece reads that pick, and no setup
//! runs faster than on `main` where its last pick does not say so.
//! Provenance: our own tests.

use std::collections::{BTreeMap, BTreeSet};

use camcraft_app::commands::DeleteSetup;
use camcraft_app::commands::operation::ReorderSetup;

use super::random_commands::Dice;
use super::second_word::tool;
use super::*;

/// A Face in the active setup, where there is stock for one.
fn try_face(d: &mut Doc, setup: usize) -> bool {
    let face = seed_params(KindInfo::ALL.iter().position(|k| k.label == "Face").expect("kind"));
    let Ok(new) = CreateOperation::new(&d.w, &format!("Op{setup}"), "T", SrcRef::Stock, face) else { return false };
    d.h.execute(&d.w, new);
    true
}

/// The project without the active setup: the undo of a deleted setup names the one that counts
/// for active, also where the name that was stored is of a deleted one, as on `main`.
fn text(d: &Doc) -> String {
    let text = project::save_text(&d.w).expect("save");
    text.lines().filter(|l| !l.contains("\"active_setup\"")).collect::<Vec<_>>().join("\n")
}

/// The piece, its last pick, the steps until here, and the project.
type Snap = (BTreeSet<String>, Option<WorkMaterial>, usize, String);

/// What the user picked: the word that `main` has for each setup, and the last pick that reached the
/// setup here.
#[derive(Clone, Default)]
struct Picks {
    plain: BTreeMap<String, Option<WorkMaterial>>,
    last: BTreeMap<String, Option<WorkMaterial>>,
}

impl Picks {
    /// A pick in `active` for the setups of `piece`. `main` writes the stock of `active` alone.
    fn pick(&mut self, d: &Doc, active: &str, piece: &BTreeSet<String>, m: Option<WorkMaterial>) {
        // `main` refuses the pick where the setup has no stock.
        if setup::stock_entity(&d.w, Some(active)).is_some() {
            self.plain.insert(active.to_owned(), m);
        }
        self.last.extend(piece.iter().map(|s| (s.clone(), m)));
    }

    /// No setup runs faster than on `main`, but where its last pick, or the one of the block, says so.
    fn judge(&self, d: &Doc, faster: &mut usize, tell: &dyn Fn() -> String) {
        let t = model::find_by_name(&d.w, "T").and_then(|e| model::tool_of(&d.w, &e)).expect("tool");
        let speed = |m| camcraft_app::cutting_rows::row_in(&t, m).map_or(t.rpm, |r| r.rpm);
        let document = camcraft_app::cutting::material_of(&d.w);
        for s in setup::names(&d.w) {
            let here = stock_material::in_force(&d.w, Some(&s));
            let there = self.plain.get(&s).copied().flatten().or(document);
            if speed(here) <= speed(there) {
                continue;
            }
            let source = stock_material::source_setup(&d.w, Some(&s)).expect("a setup");
            let block = setup::stock_entity(&d.w, Some(&source)).and_then(|e| stock_material::of_entity(&d.w, &e));
            assert!(here.is_some() && (block == here || self.last.get(&s) == Some(&here)), "{s} on {source} runs {here:?}, the block {block:?}, `main` {there:?}, {}", tell());
            *faster += 1;
        }
    }
}

/// The law, on random chains: a pick, and then one to six steps, with undo, redo, another pick, a
/// save and open, and a setup with the name of a deleted one between them. Each setup that was on the piece at the last pick, and each copy of one, reads that
/// pick while it stands on the piece. A block that is deleted is no piece any more.
#[test]
fn after_a_pick_no_step_brings_another_word() {
    let (mut checked, mut faster, mut gone) = (0, 0, [0; 13]);
    for seed in 0..600 {
        let mut dice = Dice(4096 + seed);
        let mut d = tool();
        let words = [STEEL, BRASS, None, Some(WorkMaterial::Stainless304)];
        let on = |d: &Doc, stock: &str| -> BTreeSet<String> { setup::names(&d.w).into_iter().filter(|s| stock_material::block_of(&d.w, Some(s)) == stock).collect() };
        let mut picks = Picks::default();
        for i in 1..=4 {
            let from = (i > 1 && dice.roll(3) == 0).then(|| name(i - 1));
            let word = from.as_ref().map(|from| stock_material::of_setup(&d.w, Some(from)));
            d.setup(from.as_deref());
            if let Some((from, word)) = from.zip(word) {
                let plain = picks.plain.get(&from).copied().flatten();
                picks.plain.insert(name(i), plain);
                picks.last.insert(name(i), word);
            }
            d.on(i);
            if setup::stock_entity(&d.w, Some(&name(i))).is_none() && dice.roll(8) > 0 {
                d.stock();
            }
            let word = words[dice.roll(4)];
            if let Ok(pick) = SetStockMaterial::new(&d.w, word) {
                let stock = pick.stock_name().to_owned();
                d.h.execute(&d.w, pick);
                picks.pick(&d, &name(i), &on(&d, &stock), word);
            }
            if i > 1 && dice.roll(3) > 0 && let Ok(source) = SetSetupStockSource::new(&d.w, &name(i), StockSource::FromPrevious) {
                d.h.execute(&d.w, source);
            }
            if dice.roll(2) == 0 {
                try_face(&mut d, i);
            }
        }
        let first = 1 + dice.roll(4);
        d.on(first);
        let mut next = words[dice.roll(2)];
        let Ok(pick) = SetStockMaterial::new(&d.w, next) else { continue };
        let stock = pick.stock_name().to_owned();
        d.h.execute(&d.w, pick);
        let of = |d: &Doc, s: &str| stock_material::source_setup(&d.w, Some(s)).expect("a setup");
        let mut piece = on(&d, &stock);
        picks.pick(&d, &name(first), &piece, next);
        let (mut said, mut start, mut steps) = (vec![format!("{next:?} for {piece:?}")], text(&d), 0);
        let mut snaps: Vec<(Snap, Picks)> = Vec::new();
        for _ in 0..=dice.roll(6) {
            let all = setup::names(&d.w);
            let at = all[dice.roll(all.len())].clone();
            let number: usize = at[5..].parse().expect("a number");
            let door = dice.roll(13);
            let snap = ((piece.clone(), next, steps, text(&d)), picks.clone());
            let deleted = of(&d, &at) == at && setup::stock_entity(&d.w, Some(&at)).is_some();
            let has = setup::stock_entity(&d.w, Some(&at)).is_some();
            match door {
                0 if has => {
                    d.delete_stock(number);
                    picks.plain.insert(at.clone(), None);
                    // Its own stock is gone, and the word with it.
                    picks.last.remove(&at);
                }
                1 | 2 => {
                    d.on(number);
                    d.stock();
                    steps += 1;
                    // A new own stock has the word of the block that is there.
                    if !has {
                        picks.last.insert(at.clone(), setup::stock_entity(&d.w, Some(&of(&d, &at))).and_then(|e| stock_material::of_entity(&d.w, &e)));
                    }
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
                    picks.plain.remove(&at);
                    picks.last.remove(&at);
                }
                5 => {
                    let copy = has && piece.contains(&at);
                    let word = stock_material::of_setup(&d.w, Some(&at));
                    d.setup(Some(&at));
                    let made = setup::active(&d.w).expect("the new setup");
                    let plain = picks.plain.get(&at).copied().flatten();
                    picks.plain.insert(made.clone(), plain);
                    picks.last.insert(made.clone(), word);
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
                // Undo the last step whole. One time in two redo gives it back.
                9 => {
                    let Some(((was, word, count, saved), before)) = snaps.pop() else { continue };
                    let after = text(&d);
                    for _ in count..steps {
                        assert!(d.h.undo(&d.w));
                    }
                    assert_eq!(text(&d), saved, "seed {seed}: undo after {said:#?}");
                    gone[9] += 1;
                    if dice.roll(2) == 0 {
                        for _ in count..steps {
                            assert!(d.h.redo(&d.w));
                        }
                        assert_eq!(text(&d), after, "seed {seed}: redo after {said:#?}");
                        snaps.push(((was, word, count, saved), before));
                    } else {
                        (piece, next, steps, picks) = (was, word, count, before);
                        said.push("undo".to_owned());
                    }
                    for s in &piece {
                        assert_eq!(stock_material::in_force(&d.w, Some(s)), next, "seed {seed}, {s} after {said:#?}");
                    }
                    continue;
                }
                10 => {
                    d.on(number);
                    let word = words[dice.roll(2)];
                    steps += 1;
                    let Ok(pick) = SetStockMaterial::new(&d.w, word) else { continue };
                    let stock = pick.stock_name().to_owned();
                    d.h.execute(&d.w, pick);
                    next = word;
                    piece = on(&d, &stock);
                    picks.pick(&d, &at, &piece, word);
                }
                // Save and open: the history starts again.
                11 => {
                    d = Doc::open(&project::save_text(&d.w).expect("save"));
                    (start, steps) = (text(&d), 0);
                    snaps.clear();
                    gone[11] += 1;
                    said.push("save and open".to_owned());
                    for s in &piece {
                        assert_eq!(stock_material::in_force(&d.w, Some(s)), next, "seed {seed}, {s} after {said:#?}");
                    }
                    picks.judge(&d, &mut faster, &|| format!("seed {seed} after {said:#?}"));
                    continue;
                }
                // A new setup, with the name of a deleted one where there is one.
                12 => {
                    let free = (1..).map(name).find(|n| !all.contains(n)).expect("a name");
                    d.h.execute(&d.w, CreateSetup::new(&d.w, Some(&free), None).expect("setup"));
                }
                _ => continue,
            }
            snaps.push(snap);
            if door == 0 && deleted {
                piece.retain(|s| *s != at && of(&d, s) != at);
            }
            (steps, gone[door]) = (steps + 1, gone[door] + 1);
            said.push(format!("door {door} at {at}"));
            let there = setup::names(&d.w);
            // A setup leaves the piece when it is deleted, and when it stands on the stock of another
            // one or on none.
            let stands = |s: &String| setup::stock_entity(&d.w, Some(&of(&d, s))).is_some() && piece.contains(&of(&d, s));
            piece = piece.iter().filter(|s| there.contains(s) && stands(s)).cloned().collect();
            for s in &piece {
                assert_eq!(stock_material::in_force(&d.w, Some(s)), next, "seed {seed}, {s} on the stock of {} after {said:#?}", of(&d, s));
                checked += 1;
            }
            picks.judge(&d, &mut faster, &|| format!("seed {seed} after {said:#?}"));
        }
        for _ in 0..steps {
            assert!(d.h.undo(&d.w));
        }
        let back = text(&d);
        let other: Vec<_> = back.lines().zip(start.lines()).filter(|(a, b)| a != b).take(6).collect();
        assert!(back == start, "seed {seed}: undo of {steps} steps after {said:#?}: {other:#?}");
    }
    println!("{checked} words, {faster} faster than `main` by the last pick, doors {gone:?}");
    assert!(checked > 1500 && gone.iter().all(|n| *n > 20), "{checked} {gone:?}");
}
