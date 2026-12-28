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
    let at = |rpm| Stood { material: None, rpm, edges: 4.0 };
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
        let half = lower(&p, &p, &tool, (at(4000.0), at(2000.0)), None).unwrap_or_else(|| p.clone());
        for ((what, was), (_, now)) in written(&p).into_iter().zip(written(&half)).filter(|((_, was), _)| *was > 0.0) {
            assert!(now == (was * 0.5).floor(), "{}: {what} from {was} to {now}", kind.label);
            checked += 1;
        }
        assert_eq!(lower(&p, &p, &tool, (at(2000.0), at(4000.0)), None), None, "{}: nothing goes up", kind.label);
    }
    assert!(new.is_empty(), "new feeds: {new:?}");
    assert!(checked > 80 && none.len() == 9, "{checked} {none:?}");
}

#[test]
fn a_feed_is_a_whole_number_over_zero() {
    assert_eq!((share(100.0, 1.0 / 3.0), share(240.0, 0.375), share(300.0, 2.0)), (33.0, 90.0, 300.0));
    assert_eq!((share(2.0, 0.1), share(0.4, 0.1)), (1.0, 0.4));
}
