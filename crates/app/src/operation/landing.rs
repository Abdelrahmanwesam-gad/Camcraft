//! An operation after a change of what its numbers are made for: another tool, another
//! material, an edit of the tool, another setup. The typed numbers come from what they
//! mean (`intents`), and each limit is a ceiling beside them: it never replaces what was
//! typed.
//!
//! | Ceiling | What lifts it |
//! |---|---|
//! | the number that the last landed change left | typing, "Use suggestion", Undo |
//! | the maximum of the spindle, the limit of an axis | another machine, at the next change |
//! | the feed that the tool of a Drill or a Thread states | another tool or material |
//! | the chip table and the maximum chip load, for a feed that was typed on another tool | another tool, material or speed |
//!
//! Provenance: our own law; Vc = pi D n and F = fz z n of any machining handbook.

use super::OpParams;
use super::cut_feeds::{each_feed, feeds, main_feed};
use super::intents::{SPEED, feed_now, fill, key, speed_now, typed_feeds};
use super::numbers::{Cut, given, own};
use super::origins::{Intent, NumberOrigins};
use crate::schema::Operation;
use crate::{chip_pair, posting};

/// Why a typed feed is not the one of its feed per tooth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Limit {
    /// The number that was typed, or that the last landed change left.
    Typed,
    /// What the tool of a Drill or a Thread states.
    Rating,
    Machine,
    /// The chip table or the maximum chip load of a tool that it was not typed on: the
    /// tool's own feed per tooth is taken.
    Chip,
}

/// One typed feed after a change.
#[derive(Clone, Debug)]
pub(crate) struct Moved {
    pub what: &'static str,
    pub typed: f64,
    /// The feed per revolution that was typed.
    pub per: f64,
    /// The feed that keeps the feed per tooth.
    pub wanted: f64,
    pub now: f64,
    pub limit: Option<Limit>,
    pub edges: (f64, f64),
    /// It was typed on another tool.
    away: bool,
}

/// A typed speed after a change; `per`: rpm x diameter.
#[derive(Clone, Debug)]
pub(crate) struct MovedSpeed {
    pub per: f64,
    pub wanted: f64,
    pub now: f64,
}

/// An operation after a change of what its numbers are made for.
pub(crate) struct Changed {
    pub params: OpParams,
    pub spindle_rpm: Option<f64>,
    pub origins: NumberOrigins,
    pub speed: Option<MovedSpeed>,
    pub feeds: Vec<Moved>,
}

/// `op` for `to`. `from`: what stood until now, for a number of a project of before.
#[must_use]
pub(crate) fn land(op: &Operation, from: Option<&Cut<'_>>, to: &Cut<'_>) -> Changed {
    let mut op = op.clone();
    if let Some(from) = from {
        fill(&mut op, from);
    }
    if from.is_some_and(|from| from.name != to.name) {
        for (what, _) in feeds(&op.params) {
            if let Some(i) = op.origins.intent(&key(what)).cloned() {
                op.origins.intend(&key(what), Intent { away: true, ..i });
            }
        }
    }
    let mut out = Changed { params: op.params.clone(), spindle_rpm: op.spindle_rpm, origins: op.origins.clone(), speed: None, feeds: Vec::new() };
    if !posting::spins_spindle(to.tool.kind) {
        out.spindle_rpm = None;
    }
    // A tapping cycle feeds at pitch x speed, and turning feeds for each revolution.
    let synced = posting::feed_depends_on_spindle(&op.params, Some(to.tool.kind));
    let speed = op.origins.intent(SPEED).filter(|_| out.spindle_rpm.is_some() && !synced && !feeds(&op.params).is_empty());
    if let Some((per, (wanted, now))) = speed.and_then(|i| Some((i.per, speed_now(i, to)?))) {
        out.spindle_rpm = Some(now);
        out.speed = Some(MovedSpeed { per, wanted, now });
    }
    out.params = given(&Operation { spindle_rpm: out.spindle_rpm, ..op.clone() }, to);
    let Some(rpm) = to.speed(out.spindle_rpm) else { return out };
    out.feeds = put_typed(&op, &mut out.params, out.spindle_rpm, rpm, to, &|_| true);
    out
}

/// Put each typed feed of `op` that `moves` in `params`, as it is at `rpm` on `to`.
pub(super) fn put_typed(op: &Operation, params: &mut OpParams, stated: Option<f64>, rpm: f64, to: &Cut<'_>, moves: &dyn Fn(&str) -> bool) -> Vec<Moved> {
    let mut out: Vec<Moved> = typed_feeds(op, to)
        .into_iter()
        .filter(|(what, _)| moves(what))
        .filter_map(|(what, _)| {
            let i = op.origins.intent(&key(what))?;
            let f = feed_now(i, what, &op.params, rpm, to);
            Some(Moved { what, typed: i.typed, per: i.per, wanted: f.wanted, now: f.now, limit: f.limit, edges: f.edges, away: i.away })
        })
        .collect();
    hold_to_the_tool(op, params, stated, rpm, to, &mut out);
    each_feed(params, |what, f| {
        if let Some(m) = out.iter().find(|m| m.what == what) {
            *f = m.now;
        }
    });
    out
}

/// The chip table and the maximum chip load of a tool, for the feeds that were typed on
/// another one. Each is judged by itself (the others at a crawl): one that is over gives
/// way to the own feed of the tool, never to a higher one. With the main feed the others
/// that belong to it give way too.
fn hold_to_the_tool(op: &Operation, params: &OpParams, stated: Option<f64>, rpm: f64, to: &Cut<'_>, moved: &mut [Moved]) {
    if !moved.iter().any(|m| m.away) {
        return;
    }
    let main = main_feed(&op.params);
    let own_feeds = feeds(&own(&op.params, stated, to));
    let over = |m: &Moved| {
        let mut params = params.clone();
        each_feed(&mut params, |what, f| *f = if what == m.what { m.now } else { f.min(1.0) });
        let trial = Operation { tool: to.name.to_owned(), params, spindle_rpm: stated, ..op.clone() };
        chip_pair::phrase_in(to.material, &trial, to.tool, rpm).is_some()
    };
    let main_over = moved.iter().any(|m| m.away && m.what == main && over(m));
    let its = |what: &str| own_feeds.iter().find(|(w, _)| *w == what);
    for m in moved.iter_mut().filter(|m| m.away) {
        if !(main_over || over(m)) {
            continue;
        }
        // A feed that no tool states takes that of the main feed.
        let stated = if matches!(m.what, "feed" | "plunge feed") { its(m.what) } else { its(main) };
        if let Some((_, top)) = stated.filter(|(_, top)| m.now > *top) {
            (m.now, m.limit) = (*top, Some(Limit::Chip));
        }
    }
}
