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

/// No feed of a kind is forgotten: each one in the project file goes down with the speed.
#[test]
fn each_feed_of_each_kind_goes_down_with_the_speed() {
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    let at = |rpm| Stood { material: None, rpm };
    let mut checked = 0;
    for (i, kind) in KindInfo::ALL.iter().enumerate() {
        let mut p = seed_params(i);
        if let OpParams::Contour { finish_feed, .. } = &mut p {
            *finish_feed = Some(500.0);
        }
        if let OpParams::Finish3D { boundary_feed, .. } = &mut p {
            *boundary_feed = Some(500.0);
        }
        if let Some(links) = p.links_mut() {
            (links.approach.ramp_feed, links.approach.plunge_feed) = (400.0, 200.0);
        }
        // A turned thread feeds by its lead, and a probe cuts nothing.
        // The feed of a torch, a jet or a wire goes with no spindle speed.
        let spins = !["Plasma", "Waterjet", "Laser", "Wire", "Agie", "Sinker"].iter().any(|word| kind.label.contains(word));
        if !spins || matches!(p, OpParams::Threading { .. } | OpParams::Probe { .. }) {
            continue;
        }
        let half = lower(&p, &p, &tool, (at(4000.0), at(2000.0)), None).unwrap_or_else(|| p.clone());
        for ((what, was), (_, now)) in written(&p).into_iter().zip(written(&half)).filter(|((_, was), _)| *was > 0.0) {
            assert!(now == (was * 0.5).floor(), "{}: {what} from {was} to {now}", kind.label);
            checked += 1;
        }
        assert_eq!(lower(&p, &p, &tool, (at(2000.0), at(4000.0)), None), None, "{}: nothing goes up", kind.label);
    }
    assert!(checked > 80, "{checked}");
}

#[test]
fn a_feed_is_a_whole_number_over_zero() {
    assert_eq!((share(100.0, 1.0 / 3.0), share(240.0, 0.375), share(300.0, 2.0)), (33.0, 90.0, 300.0));
    assert_eq!((share(2.0, 0.1), share(0.4, 0.1)), (1.0, 0.4));
}
