//! Provenance: our own tests.

use super::*;
use crate::operation::{KindInfo, seed_params};
use crate::project::ParamsDto;
use serde_json::Value;

/// Each number of the file whose name ends in `feed`, by its place there.
fn feeds(v: &Value, at: &str, out: &mut Vec<(String, f64)>) {
    match v {
        Value::Object(map) => map.iter().for_each(|(k, v)| feeds(v, &format!("{at}.{k}"), out)),
        Value::Number(n) if at.ends_with("feed") && !at.ends_with("infeed") => out.extend(n.as_f64().map(|n| (at.to_owned(), n))),
        _ => {}
    }
}

fn written(p: &OpParams) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    feeds(&serde_json::to_value(ParamsDto::from_params(p)).expect("json"), "", &mut out);
    out
}

/// The names with "feed" in the parameters of all kinds: feeds that go with the speed ...
const NAMES: [&str; 18] = [
    "feed", "plunge_feed", "finish_feed", "boundary_feed", "return_feed", "ramp_feed", "retract_feed", "preposition_feed",
    // ... a share of the feed, and words that are no feed ...
    "lead_feed_pct", "feed_opt", "feed_start", "infeed", "infeed_plan", "infeed_angle",
    // ... and those of a probe, a torch and an electrode, that turn no cutter.
    "fast_feed", "slow_feed", "small_hole_feed", "auto_feed",
];

/// No feed of a kind is forgotten: each one in the project file goes down with the speed.
#[test]
fn each_feed_of_each_kind_goes_down_with_the_speed() {
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    let at = |rpm| Stood { material: None, rpm, edges: 4.0, own: None };
    let (mut checked, mut none, mut new) = (0, Vec::new(), Vec::new());
    for (i, kind) in KindInfo::ALL.iter().enumerate() {
        let mut p = seed_params(i);
        if let OpParams::Contour { finish_feed, .. } = &mut p {
            *finish_feed = Some(500.0);
        }
        if let OpParams::Finish3D { boundary_feed, .. } = &mut p {
            *boundary_feed = Some(500.0);
        }
        if let OpParams::Adaptive2D { troch, .. } = &mut p {
            troch.return_feed = Some(900.0);
        }
        if let OpParams::Drill { deep_peck, .. } = &mut p {
            *deep_peck = Some(crate::cl::DeepPeck {
                decrement: 0.0,
                min_peck: 1.0,
                chip_break_depth: 0.0,
                chip_break_retract: 0.2,
                advance_stop: 0.5,
                start_depth: 3.0,
                preposition_feed: Some(40.0),
            });
        }
        if let Some(links) = p.links_mut() {
            (links.approach.ramp_feed, links.approach.plunge_feed, links.approach.retract_feed) = (400.0, 200.0, Some(700.0));
        }
        // Each field of the kind and of what it holds (a cycle, links, a lead, a finish) by its
        // name, also one that states nothing: a new one is not here, so it fails.
        let shown = format!("{p:?}");
        for name in shown.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|w| w.contains("feed") && w.chars().all(|c| !c.is_ascii_uppercase())) {
            if !NAMES.contains(&name) {
                new.push((kind.label, name.to_owned()));
            }
        }
        // The kinds that state no feed that goes with a speed, by the list of `numbers`.
        if numbers(&mut p).is_empty() {
            none.push(kind.label);
            continue;
        }
        // No start value: each of them stays one (the test below).
        numbers(&mut p).into_iter().filter(|(what, _)| what.contains("feed")).for_each(|(_, v)| *v += 6.0);
        let half = lower(&p, &p, &tool, (at(4000.0), at(2000.0)), None).unwrap_or_else(|| p.clone());
        for ((what, was), (_, now)) in written(&p).into_iter().zip(written(&half)).filter(|((_, was), _)| *was > 0.0) {
            assert!(now == (was * 0.5).floor(), "{}: {what} from {was} to {now}", kind.label);
            checked += 1;
        }
        assert_eq!(lower(&p, &p, &tool, (at(2000.0), at(4000.0)), None), None, "{}: nothing goes up", kind.label);
    }
    assert!(new.is_empty(), "new feeds: {new:?}");
    assert!(checked > 80 && none.len() == 8, "{checked} {none:?}");
}

#[test]
fn a_feed_is_a_whole_number_over_zero() {
    assert_eq!((share(100.0, 1.0 / 3.0), share(240.0, 0.375), share(300.0, 2.0)), (33.0, 90.0, 300.0));
    assert_eq!((share(2.0, 0.1), share(0.4, 0.1)), (1.0, 0.4));
}

/// #9631: a start value of a turning kind goes to the feed of its insert for the new material, with
/// a pick for its own stock and with one for the block that it takes over. A typed one goes down
/// with the speed: 250 x 1500 / 2000 = 187.
#[test]
fn a_turning_feed_goes_down_to_that_of_its_insert() {
    use crate::tool_cutting_rows::CuttingRow;
    let (steel, stainless) = (Some(WorkMaterial::MildSteel), Some(WorkMaterial::Stainless304));
    let rows = vec![CuttingRow::plain(None, 2000.0, 400.0), CuttingRow::plain(steel, 2000.0, 300.0), CuttingRow::plain(stainless, 1500.0, 120.0)];
    let any = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    let tool = Tool { rpm: 2000.0, feed: 400.0, turning: None, cutting: rows, ..any };
    for kind in [crate::operation::OpType::Facing, crate::operation::OpType::Threading] {
        let place = KindInfo::ALL.iter().position(|k| k.ty == kind).expect("kind");
        for (feed, plunge, named, want) in [(300.0, 150.0, true, (120.0, 60.0)), (300.0, 150.0, false, (120.0, 60.0)), (250.0, 100.0, false, (187.0, 75.0)), (250.0, 100.0, true, (250.0, 100.0))] {
            let mut params = seed_params(place);
            for (what, v) in numbers(&mut params) {
                *v = if what == "feed" { feed } else { plunge };
            }
            let op = Operation {
                tool: "T".into(),
                src: crate::operation::SrcRef::Stock,
                params,
                stamp: None,
                setup: None,
                area: Default::default(),
                coolant: Default::default(),
                after: Default::default(),
                suppressed: false,
                spindle_rpm: None,
            };
            let mut next = after_pick(&op, &tool, (steel, stainless), None, named).unwrap_or_else(|| op.params.clone());
            let now: Vec<f64> = numbers(&mut next).into_iter().map(|(_, v)| *v).collect();
            assert_eq!(now, [want.0, want.1], "{kind:?} F{feed}, named {named}");
        }
    }
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, of: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).expect("a small number") % of
    }
}

/// Every number of every kind, against the law of `main`: a pick there gives `reseeded_params`, else
/// `turn_feed`, and no other command moves a number. Ours makes the same picks, and between them it
/// stands on materials that the one of `main` reads or does not read. After each pick both read the
/// same material, and no number is above that of `main`, but where it is the one that the tool states
/// for the last pick: `main` can have lost that start value, and ours has it still. A pick that the
/// tool has no number for leaves it, there and here.
/// Some numbers are typed.
#[test]
fn no_number_of_any_kind_ends_above_main() {
    use crate::tool_cutting_rows::CuttingRow;
    let m = [None, Some(WorkMaterial::MildSteel), Some(WorkMaterial::Brass), Some(WorkMaterial::Stainless304), Some(WorkMaterial::Copper)];
    let row = |m, s, f, down, over| CuttingRow { stepdown: down, stepover: over, ..CuttingRow::plain(m, s, f) };
    let rows = [vec![row(m[1], 1500.0, 120.0, Some(1.0), Some(2.0)), row(m[2], 5000.0, 600.0, Some(4.0), None), row(m[3], 900.0, 1200.0, None, Some(1.5))], vec![row(m[1], 1500.0, 700.0, None, None), row(m[2], 5000.0, 90.0, None, None)]];
    let (mut picks, mut less, mut given, mut kinds) = (0, 0, 0, std::collections::BTreeSet::new());
    for (i, kind) in KindInfo::ALL.iter().enumerate() {
        for seed in 0..120 {
            let mut dice = Dice(9632 + 1000 * i as u64 + seed);
            let any = crate::tools::catalog().into_iter().find(|(n, _)| *n == if kind.label == "Drill" { "DR-0600" } else { "EM-1000-4FL" }).map(|(_, t)| t).expect("tool");
            let tool = Tool { rpm: 4000.0, feed: [800.0, 1200.0][dice.roll(2)], turning: None, cutting: rows[dice.roll(2)].clone(), ..any };
            let mut params = seed_params(i);
            for (_, v) in numbers(&mut params) {
                if dice.roll(3) == 0 {
                    *v = 0.37 * *v + 1.3;
                }
            }
            let mut on = m[dice.roll(5)];
            let mut op = Operation { tool: "T".into(), src: crate::operation::SrcRef::Stock, params, stamp: None, setup: None, area: Default::default(), coolant: Default::default(), after: Default::default(), suppressed: false, spindle_rpm: None };
            let mut main = (op.clone(), on);
            let mut stated = HashMap::new();
            let mut said = vec![format!("{} on {on:?} {:?}", kind.label, numbers(&mut op.params))];
            for _ in 0..8 {
                let to = m[dice.roll(5)];
                if dice.roll(2) == 0 {
                    // Another command. The setup of `main` reads the new material too, or not.
                    if let Some(next) = lower(&op.params, &op.params, &tool, (Stood::at(&op, &tool, on), Stood::at(&op, &tool, to)), None) {
                        op.params = next;
                    }
                    on = to;
                    if dice.roll(2) == 0 {
                        main.1 = to;
                    }
                    said.push(format!("to {to:?}: {:?}", numbers(&mut op.params)));
                    continue;
                }
                // A pick for its own stock: the setup is on that stock, so both read the same before.
                if on != main.1 {
                    let back = (Stood::at(&op, &tool, on), Stood::at(&op, &tool, main.1));
                    op.params = lower(&op.params, &op.params, &tool, back, None).unwrap_or_else(|| op.params.clone());
                    on = main.1;
                }
                if let Some(next) = after_pick(&op, &tool, (on, to), None, true) {
                    op.params = next;
                }
                if let Some(next) = cutting_rows::reseeded_params(&main.0.params, &tool, main.1, to, None).or_else(|| turn_feed::on_material_change(&main.0, &tool, main.1, to)) {
                    main.0.params = next;
                }
                (on, main.1) = (to, to);
                said.push(format!("{to:?} is picked: {:?}, main {:?}", numbers(&mut op.params), numbers(&mut main.0.params)));
                for ((what, ours), (_, theirs)) in numbers(&mut op.params.clone()).into_iter().zip(numbers(&mut main.0.params)) {
                    // The number that the tool states for the last pick that it has a number for.
                    if cutting_rows::start_value(&op.params, &tool, to, what).flatten() == Some(*ours) {
                        stated.insert(what, *ours);
                    }
                    assert!(*ours <= *theirs + 1e-9 || stated.get(what).is_some_and(|s| *ours <= *s), "seed {seed}, {what} {ours} above {theirs}: {said:#?}");
                    given += usize::from(*ours > *theirs + 1e-9);
                    (picks, less) = (picks + 1, less + usize::from(*ours < *theirs));
                    kinds.insert(kind.label);
                }
            }
        }
    }
    println!("{picks} numbers after a pick, {less} under main, {given} the row of the pick where main lost it, {} kinds", kinds.len());
    assert!(picks > 20_000 && less > 500 && kinds.len() > 30, "{picks} {less} {kinds:?}");
}
