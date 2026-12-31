//! #9497: the feeds of a slow tool as the post writes them. A post rounds a feed: F5 mm/min is 0.2 in/min, which
//! is 5.08, and an entry at a small part of the feed can become F0. An operation whose open feed is the low
//! feed of its tool ran a start value before, which the machine limits refused; so each feed of its path is
//! asked again as it is written. A feed that somebody typed is not asked here: #9660 has that.
//!
//! Provenance: our own rule over our own posts; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::cl::Move;
use crate::machine::{self, feed_problem_in, path_posed};
use crate::units::{self, Unit};
use crate::{model, open_feeds};

/// The decimals of a script that has no feed function to ask: the fewest that a shipped mill post writes.
const UNKNOWN: [u8; 2] = [0, 2];

/// The feed problems of the program as the script of each setup writes them, one line for each operation.
/// `places` says the decimals of a script in mm and in inches.
pub(super) fn problems(world: &World, places: &dyn Fn(Option<&str>) -> [Option<u8>; 2]) -> Vec<String> {
    let inch = units::of(world) == Unit::Inches;
    let of = |setup: Option<&str>| {
        let known = places(setup)[usize::from(inch)];
        let digits = known.unwrap_or(UNKNOWN[usize::from(inch)]);
        (0.1_f64.powi(i32::from(digits)) * if inch { 25.4 } else { 1.0 }, usize::from(digits), known.is_some())
    };
    let program = super::program_ops(world).unwrap_or_default();
    program.iter().filter_map(|(name, e)| problem(world, name, e, &of)).collect()
}

/// One step of the feed in mm/min, its decimals in the unit of the program, and did the script say them?
type Step = (f64, usize, bool);

fn problem(world: &World, name: &str, e: &flecs_ecs::prelude::Entity, step_of: &dyn Fn(Option<&str>) -> Step) -> Option<String> {
    let op = model::operation_of(world, e)?;
    let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t))?;
    if !open_feeds::slow(world, e, &op, &tool) {
        return None;
    }
    let (runs, plunge) = open_feeds::pair(&op.params)?;
    let path = model::toolpath_of(world, e)?.path;
    let (step, digits, known) = step_of(op.setup.as_deref());
    let machine = machine::of_setup(world, op.setup.as_deref()).1;
    let slowest = !machine::feeds_on_slides(world, &op) || path_posed(&path.moves);
    // A half goes up in one script and down in another, so it counts as both.
    let (low, high) = (|feed: f64| (feed / step - 0.5 - 1e-9).ceil() * step, |feed: f64| (feed / step + 0.5 + 1e-9).floor() * step);
    // The last bit of the change of unit is no feed.
    let over = |mv: &Move, i: usize, feed: f64| machine.as_ref().is_some_and(|m| feed_problem_in(m, i, &Move { feed: Some(feed * (1.0 - 1e-12)), ..*mv }, slowest).is_some());
    let feeds = || path.moves.iter().enumerate().filter_map(|(i, mv)| Some((i, mv, mv.feed.filter(|f| *f > 0.0)?)));
    let u = units::of(world);
    let word = |feed: f64| format!("F{:.digits$}", units::to_display(feed, u));
    let mm = if u == Unit::Inches { ", or post in mm" } else { "" };
    let unknown = if known { "" } else { " (this post does not say how it rounds a feed, so the coarsest step is taken)" };
    // The row that names the material gives the feed, else the tool itself.
    let material = crate::stock_material::in_force(world, op.setup.as_deref());
    let row = crate::cutting_rows::row_in(&tool, material).and_then(|r| r.material).map_or_else(String::new, |m| format!("the {} row of ", m.label()));
    let in_tool = format!(", or in {row}the tool {} for each operation on it", op.tool);
    let least = feeds().map(|f| f.2).fold(f64::INFINITY, f64::min);
    if low(least) <= 0.0 {
        // The path scales with the cutting feed: this one writes one step at the slowest move.
        let need = (runs * step / least / step).ceil() * step;
        let in_tool = if need > open_feeds::MOST { "" } else { &in_tool };
        return Some(format!("{name}: the slowest move feeds {least:.3} mm/min, which the post writes as {}{unknown} - state {} or more in the operation{in_tool}{mm}", word(0.0), word(need)));
    }
    let (i, mv, feed) = feeds().find(|(i, mv, feed)| over(mv, *i, high(*feed)))?;
    if over(mv, i, feed) {
        return None; // The machine check says it.
    }
    // The highest feed that is written at or under the limit at this move.
    let most = (0_u32..).map(|n| high(feed) - f64::from(n) * step).find(|f| *f < 0.5 * step || !over(mv, i, *f)).filter(|f| *f > 0.5 * step);
    let floor = |f: f64| (f / step + 1e-9).floor() * step;
    let way = match most {
        None => "take a machine with a higher feed limit".to_owned(),
        Some(f) if feed == plunge && plunge < runs => format!("state a plunge feed of {} or less in the operation", word(f)),
        Some(f) => format!("state {} or less in the operation{in_tool}", word(floor(runs * f / feed))),
    };
    Some(format!("{name}: the post writes {feed:.3} mm/min as {}{unknown}, which is {:.3} mm/min and over what the machine allows for move {i} - {way}{mm}", word(high(feed)), high(feed)))
}
