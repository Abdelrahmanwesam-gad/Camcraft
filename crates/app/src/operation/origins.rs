//! Where the numbers of an operation come from: typed by the user, or given
//! by its tool. The operation remembers it (`Operation::origins`), and the
//! number itself is never asked: 1200 mm/min can be both.
//!
//! The law: a typed number stays; one that nobody typed follows the tool, the
//! material and the machine (`operation::numbers`, the one function). A number
//! without a mark, of a project of before, counts as typed.
//!
//! Beside each typed speed and feed stands what it means ([`Intent`], `intents`). The
//! project file has both (`origins_file`).
//!
//! Provenance: our own law over our own seeds.

use std::collections::BTreeMap;

use flecs_ecs::prelude::World;
use serde::{Deserialize, Serialize};

use super::OpParams;
use super::cut_feeds::feeds;
use super::intents::FEEDS;
use super::tool_seed;
use crate::machining2d::Lead;
use crate::tools::Tool;

/// A number that a tool gives to an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    Feed,
    Plunge,
    Stepover,
    Stepdown,
    Helix,
    Lead,
    Peck,
}

/// Each number with its name in the project file (its parameter's name).
pub(super) const NUMBERS: [(Number, &str); 7] = [
    (Number::Feed, "feed"),
    (Number::Plunge, "plunge_feed"),
    (Number::Stepover, "stepover"),
    (Number::Stepdown, "stepdown"),
    (Number::Helix, "helix_radius"),
    (Number::Lead, "lead"),
    (Number::Peck, "peck"),
];

impl Number {
    /// Its name in the project file.
    pub(crate) fn name(self) -> &'static str {
        NUMBERS.iter().find(|(n, _)| *n == self).map_or("", |(_, name)| name)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    /// A project of before: not remembered. It counts as typed.
    #[default]
    Unknown,
    Typed,
    /// The tool's, for the material, or the kind's own start value.
    Given,
}

/// What a typed speed or feed means (`operation::intents`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Intent {
    /// The number as it was typed, rpm or mm/min.
    pub typed: f64,
    /// A feed: mm per revolution. A speed: rpm x diameter.
    pub per: f64,
    /// The teeth that shared the feed (0: not stated).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub teeth: u32,
    /// No change by itself gives a higher number.
    pub top: f64,
    /// A feed that was typed on another tool: the chip table of each later one holds it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub away: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's signature
fn is_zero(v: &u32) -> bool {
    *v == 0
}

impl Intent {
    pub(super) fn usable(&self) -> bool {
        [self.typed, self.per, self.top].iter().all(|v| v.is_finite() && *v > 0.0)
    }
}

/// The origin of each number of one operation, and what was typed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NumberOrigins {
    marks: [Origin; NUMBERS.len()],
    pub(super) intent: BTreeMap<String, Intent>,
}

impl NumberOrigins {
    #[must_use]
    pub fn of(&self, n: Number) -> Origin {
        self.marks.get(n as usize).copied().unwrap_or_default()
    }

    pub(crate) fn set(&mut self, n: Number, origin: Origin) {
        if let Some(o) = self.marks.get_mut(n as usize) {
            *o = origin;
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// What the typed number `what` means.
    pub(crate) fn intent(&self, what: &str) -> Option<&Intent> {
        self.intent.get(what).filter(|i| i.usable())
    }

    pub(crate) fn intend(&mut self, what: &str, intent: Intent) {
        self.intent.insert(what.to_owned(), intent);
    }

    pub(crate) fn drop_intent(&mut self, what: &str) {
        self.intent.remove(what);
    }

    /// The number `what` has landed as `now`.
    pub(crate) fn land(&mut self, what: &str, now: f64) {
        if let Some(i) = self.intent.get_mut(what) {
            i.top = i.top.min(now);
        }
    }

    /// The origins of a new operation at its own speed `rpm`: a number that its
    /// tool gives there is given, each other one was stated.
    #[must_use]
    pub fn of_new(world: &World, params: &OpParams, tool: Option<(&str, &Tool)>, setup: Option<&str>, rpm: Option<f64>) -> Self {
        let its = tool.map(|(name, t)| super::numbers::own(params, rpm, &super::numbers::Cut::of(world, setup, name, t)));
        let mut out = Self::default();
        for n in read(params).numbers() {
            let seeded = its.as_ref().is_some_and(|p| same(read(p).of(n), read(params).of(n)));
            out.set(n, if seeded { Origin::Given } else { Origin::Typed });
        }
        out
    }

    /// After an edit from `before` to `after`: what changed was typed.
    #[must_use]
    pub fn edited(self, before: &OpParams, after: &OpParams) -> Self {
        self.moved(before, after, Origin::Typed)
    }

    /// The numbers that differ between `before` and `after` are from `origin`.
    #[must_use]
    pub(crate) fn moved(mut self, before: &OpParams, after: &OpParams, origin: Origin) -> Self {
        let (a, b) = (read(before), read(after));
        for n in b.numbers().filter(|n| !same(a.of(*n), b.of(*n))) {
            self.set(n, origin);
            self.intent.remove(n.name());
        }
        let (was, now) = (feeds(before), feeds(after));
        for (what, v) in &now {
            if !was.iter().any(|(w, old)| w == what && close(*old, *v)) {
                self.intent.remove(&super::numbers::key(what));
            }
        }
        self
    }

    /// After a change of kind: a number that came along keeps its origin, a
    /// new one is the kind's start value or came with the tool.
    #[must_use]
    pub(crate) fn retyped(self, before: &OpParams, after: &OpParams) -> Self {
        let (a, b) = (read(before), read(after));
        let mut out = Self { intent: self.intent.clone(), ..Self::default() };
        for n in b.numbers() {
            out.set(n, if same(a.of(n), b.of(n)) { self.of(n) } else { Origin::Given });
        }
        out
    }

    /// The user gave the number `what` (its name in the file): what it meant is over.
    pub fn state(&mut self, what: &str) {
        if let Some((n, _)) = NUMBERS.iter().find(|(_, name)| *name == what) {
            self.set(*n, Origin::Typed);
        }
        self.intent.remove(what);
    }

    /// The mark and the meaning of the number `what` are those of `from`.
    pub(crate) fn take(&mut self, what: &str, from: &Self) {
        if let Some((n, _)) = NUMBERS.iter().find(|(_, name)| *name == what) {
            self.set(*n, from.of(*n));
        }
        self.intent.remove(what);
        if let Some(i) = from.intent.get(what) {
            self.intent.insert(what.to_owned(), i.clone());
        }
    }
}

/// The numbers that a params patch names, by their names in the file: they were given,
/// also with the value of before.
pub(crate) fn named(patch: &serde_json::Value) -> Vec<String> {
    let is = |v: Option<&serde_json::Value>| v.is_some_and(|v| !v.is_null());
    let own = NUMBERS.iter().map(|(_, name)| *name).chain(["finish_feed", "boundary_feed"]).filter(|name| is(patch.get(name)));
    // Those of the links are named inside a group.
    let links = [("ramp_entry_feed", "ramp_feed"), ("entry_plunge_feed", "plunge_feed")];
    own.chain(links.into_iter().filter(|(_, field)| is(patch.pointer(&format!("/links/approach/{field}")))).map(|(what, _)| what)).map(str::to_owned).collect()
}

/// The name of each number and feed in the file.
pub(crate) fn names() -> impl Iterator<Item = String> {
    let marked = NUMBERS.iter().map(|(_, name)| *name);
    marked.chain(FEEDS.iter().copied().filter(|what| !matches!(*what, "feed" | "plunge feed"))).map(super::numbers::key)
}

/// The names of the numbers and feeds that differ between `a` and `b`.
#[must_use]
pub fn differing(a: &OpParams, b: &OpParams) -> Vec<String> {
    let (x, y) = (read(a), read(b));
    let mut out: Vec<String> = y.numbers().filter(|n| !same(x.of(*n), y.of(*n))).map(|n| n.name().to_owned()).collect();
    let was = feeds(a);
    for (what, v) in feeds(b) {
        let what_key = super::numbers::key(what);
        if !out.contains(&what_key) && !was.iter().any(|(w, old)| *w == what && close(*old, v)) {
            out.push(what_key);
        }
    }
    out
}

/// Put the numbers `keys` (names in the file) of `from` in `p`; `None`: each one.
pub fn copy(p: &mut OpParams, from: &OpParams, keys: Option<&[String]>) {
    let wanted = |name: &str| keys.is_none_or(|k| k.iter().any(|k| k == name));
    for (n, _) in NUMBERS.iter().filter(|(_, name)| wanted(name)) {
        put(p, *n, from);
    }
    let its = feeds(from);
    super::cut_feeds::each_feed(p, |what, f| {
        if let Some((_, v)) = its.iter().find(|(w, _)| *w == what && wanted(&super::numbers::key(what))) {
            *f = *v;
        }
    });
}

/// One number as it stands; a lead with its shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Value {
    Plain(Option<f64>),
    Shape(Lead),
}

enum Slot<'a> {
    Plain(&'a mut f64),
    Maybe(&'a mut Option<f64>),
    Shape(&'a mut Lead),
}

pub(crate) struct Values([Option<Value>; NUMBERS.len()]);

impl Values {
    pub(crate) fn of(&self, n: Number) -> Option<Value> {
        self.0.get(n as usize).copied().flatten()
    }

    pub(crate) fn numbers(&self) -> impl Iterator<Item = Number> + '_ {
        NUMBERS.iter().map(|(n, _)| *n).filter(|n| self.of(*n).is_some())
    }
}

pub(crate) fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6
}

fn same(a: Option<Value>, b: Option<Value>) -> bool {
    match (a, b) {
        (Some(Value::Plain(Some(a))), Some(Value::Plain(Some(b)))) => close(a, b),
        (Some(Value::Shape(Lead::Arc { radius: a })), Some(Value::Shape(Lead::Arc { radius: b }))) => close(a, b),
        (a, b) => a == b,
    }
}

/// The numbers that a tool gives to the kind of `p`, by [`Number`].
fn slots(p: &mut OpParams) -> [Option<Slot<'_>>; NUMBERS.len()] {
    use Slot::{Maybe, Plain, Shape};
    match p {
        OpParams::Face { feed, plunge_feed, stepover, stepdown, .. } => [Some(Plain(feed)), Some(Plain(plunge_feed)), Some(Plain(stepover)), Some(Maybe(stepdown)), None, None, None],
        OpParams::Drill { feed, plunge_feed, peck, .. } => [Some(Plain(feed)), Some(Plain(plunge_feed)), None, None, None, None, Some(Plain(peck))],
        OpParams::Thread { feed, plunge_feed, .. } => [Some(Plain(feed)), Some(Plain(plunge_feed)), None, None, None, None, None],
        OpParams::Finish3D { pattern: crate::finishing3d::FinishPattern::Waterline, feed, plunge_feed, stepdown, .. } => {
            [Some(Plain(feed)), Some(Plain(plunge_feed)), None, Some(Maybe(stepdown)), None, None, None]
        }
        other => {
            let f = tool_seed::fields(other);
            [f.feed.map(Plain), f.plunge.map(Plain), f.stepover.map(Plain), f.stepdown.map(Plain), f.helix.map(Plain), f.lead.map(Shape), f.peck.map(Plain)]
        }
    }
}

pub(crate) fn read(p: &OpParams) -> Values {
    let mut p = p.clone();
    Values(slots(&mut p).map(|s| {
        s.map(|s| match s {
            Slot::Plain(v) => Value::Plain(Some(*v)),
            Slot::Maybe(v) => Value::Plain(*v),
            Slot::Shape(l) => Value::Shape(*l),
        })
    }))
}

fn write(p: &mut OpParams, n: Number, value: Option<Value>) {
    let slot = slots(p).into_iter().nth(n as usize).flatten();
    match (slot, value) {
        (Some(Slot::Plain(f)), Some(Value::Plain(Some(v)))) => *f = v,
        (Some(Slot::Maybe(f)), Some(Value::Plain(v))) => *f = v,
        (Some(Slot::Shape(f)), Some(Value::Shape(l))) => *f = l,
        _ => {}
    }
}

/// Put the number `n` of `from` in `p`.
pub(crate) fn put(p: &mut OpParams, n: Number, from: &OpParams) {
    write(p, n, read(from).of(n));
}

/// Set the plain number `n` of `p`, where the kind has it.
pub(crate) fn set(p: &mut OpParams, n: Number, v: f64) {
    write(p, n, Some(Value::Plain(Some(v))));
}

/// The number `n` of `p`, where the kind has one that is set.
#[must_use]
pub(crate) fn number(p: &OpParams, n: Number) -> Option<f64> {
    match read(p).of(n)? {
        Value::Plain(v) => v,
        Value::Shape(_) => None,
    }
}
