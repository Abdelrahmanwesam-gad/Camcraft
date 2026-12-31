//! #9636: the feeds of an operation that nobody gave ([`OpenFeeds`]), and the feeds that it
//! runs ([`running`]).
//!
//! The stored parameters are the numbers that an operation always had: a face to size
//! without given feeds stores 1200 and 300 mm/min, and each rule that moves a stored feed
//! runs on them as for each other operation. Only what runs is lower: at most the feed
//! that the tool gives for the material in force, and a quarter of that to plunge. It is
//! worked out where an operation is read (`model::operation_of`), as the speed is. So a
//! row, a tool or a material that changes needs no word here, and what runs is never
//! above the stored number, also where a mark is lost or old.
//!
//! A face to size has the marks, and so has each new milling operation for which nobody gave a
//! feed ([`takes`]; the window, `add_operation` and their like say so). Its stored numbers are the
//! ones that a new operation always had, so nothing makes it faster than before. An operation that
//! becomes another kind keeps the marks where that kind can have them.
//!
//! A command that writes an operation back reads the stored one
//! (`model::stored_operation_of`). A door that hands parameters to `EditOperationParams`
//! gives their feeds, whatever the numbers are; one that edits another field says so
//! (`EditOperationParams::giving`).
//!
//! Provenance: our own rule over this repo's cutting-data rows.

use std::cell::RefCell;
use std::collections::HashMap;

use flecs_ecs::core::EntityViewGet; // not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::{Component, Entity, World};
use serde::{Deserialize, Serialize};

use crate::chip_pair::Finding;
use crate::cutting_rows::row_in;
use crate::model;
use crate::operation::OpParams;
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::units;

/// The most that a feed runs that nobody gave: the start value of a new operation.
pub const MOST: f64 = 1200.0;
/// The plunge feed as a share of the cutting feed.
const PLUNGE_SHARE: f64 = 0.25;

/// Which of the two feeds of an operation nobody gave.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenFeeds {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub feed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plunge_feed: bool,
}

impl OpenFeeds {
    /// Nobody gave a feed.
    pub const BOTH: Self = Self { feed: true, plunge_feed: true };

    #[must_use]
    pub fn any(self) -> bool {
        self.feed || self.plunge_feed
    }

    /// Those that `given` does not name.
    #[must_use]
    pub fn without(self, given: Self) -> Self {
        Self { feed: self.feed && !given.feed, plunge_feed: self.plunge_feed && !given.plunge_feed }
    }
}

/// The marks of the operation `entity`.
#[must_use]
pub fn of(world: &World, entity: &Entity) -> OpenFeeds {
    entity.entity_view(world).try_get::<&OpenFeeds>(|o| *o).unwrap_or_default()
}

/// Can an operation with the parameters `p` have the marks? Each mill kind with a cutting and a
/// plunge feed can. Not a Drill and a Thread: the post refuses more than their tool states, and they
/// have a rule of their own (`operation::feed_rating`).
#[must_use]
pub fn takes(p: &OpParams) -> bool {
    pair(p).is_some()
}

/// Set the marks of the operation `entity`; without a mark it has no component, and only a kind
/// that can have them does ([`takes`]).
pub fn set(world: &World, entity: &Entity, open: OpenFeeds) {
    let view = entity.entity_view(world);
    if open.any() && view.try_get::<&Operation>(|o| takes(&o.params)).unwrap_or_default() {
        view.set(open);
    } else {
        view.remove(world.component::<OpenFeeds>());
    }
}

/// The plunge feed of the cutting feed `feed`: whole mm/min, rounded down. It is at
/// least 1, because a post can write less as F0, and never above `feed`.
#[must_use]
pub fn plunge_of(feed: f64) -> f64 {
    (PLUNGE_SHARE * feed.min(MOST) + 1e-6).floor().max(1.0).min(feed)
}

fn usable(feed: f64) -> Option<f64> {
    (feed.is_finite() && feed > 0.0).then_some(feed)
}

/// The most that an open feed runs on `tool` in `material`: the feed of the row in force,
/// else that of the tool. A tool that states less than 1 mm/min gives 1, because a post
/// can write less as F0. `None`: the tool states no feed.
#[must_use]
pub fn cap(tool: &Tool, material: Option<WorkMaterial>) -> Option<f64> {
    row_in(tool, material).and_then(|r| usable(r.feed)).or_else(|| usable(tool.feed)).map(|f| f.max(1.0))
}

/// The cutting and the plunge feed of a kind that can have the marks.
fn feeds_mut(p: &mut OpParams) -> Option<(&mut f64, &mut f64)> {
    match p {
        OpParams::Face { feed, plunge_feed, .. }
        | OpParams::Contour { feed, plunge_feed, .. }
        | OpParams::Pocket { feed, plunge_feed, .. }
        | OpParams::Adaptive2D { feed, plunge_feed, .. }
        | OpParams::Offset2D { feed, plunge_feed, .. }
        | OpParams::VCarve { feed, plunge_feed, .. }
        | OpParams::Engrave { feed, plunge_feed, .. }
        | OpParams::Chamfer2D { feed, plunge_feed, .. }
        | OpParams::Circular { feed, plunge_feed, .. }
        | OpParams::Slot { feed, plunge_feed, .. }
        | OpParams::TrochoidalSlot { feed, plunge_feed, .. }
        | OpParams::Trace { feed, plunge_feed, .. }
        | OpParams::Pocket3D { feed, plunge_feed, .. }
        | OpParams::Finish3D { feed, plunge_feed, .. }
        | OpParams::Deburr { feed, plunge_feed, .. }
        | OpParams::MultiAxisDeburr { feed, plunge_feed, .. }
        | OpParams::Contour5D { feed, plunge_feed, .. }
        | OpParams::Parallel5D { feed, plunge_feed, .. }
        | OpParams::Swarf { feed, plunge_feed, .. }
        | OpParams::AdvancedSwarf { feed, plunge_feed, .. }
        | OpParams::RotaryContour { feed, plunge_feed, .. }
        | OpParams::RotaryParallel { feed, plunge_feed, .. }
        | OpParams::RotaryOffset { feed, plunge_feed, .. }
        | OpParams::MultiAxisRough { feed, plunge_feed, .. }
        | OpParams::Flow5D { feed, plunge_feed, .. }
        | OpParams::MultiAxisContour { feed, plunge_feed, .. }
        | OpParams::RotaryFlow { feed, plunge_feed, .. }
        | OpParams::RotaryGuided { feed, plunge_feed, .. }
        | OpParams::Bore { feed, plunge_feed, .. } => Some((feed, plunge_feed)),
        OpParams::SlotUndercut(op) => Some((&mut op.feed, &mut op.plunge_feed)),
        _ => None,
    }
}

/// The cutting and the plunge feed of a kind that can have the marks.
#[must_use]
pub fn pair(p: &OpParams) -> Option<(f64, f64)> {
    feeds_mut(&mut p.clone()).map(|(f, d)| (*f, *d))
}

/// Write the two feeds of `p`.
pub fn put(p: &mut OpParams, (feed, plunge): (f64, f64)) {
    if let Some((f, d)) = feeds_mut(p) {
        (*f, *d) = (feed, plunge);
    }
}

/// The feeds that run where `stored` are the stored ones.
#[must_use]
pub fn capped((feed, plunge): (f64, f64), open: OpenFeeds, cap: Option<f64>) -> (f64, f64) {
    let Some(cap) = cap else { return (feed, plunge) };
    let runs = if open.feed { feed.min(cap) } else { feed };
    (runs, if open.plunge_feed { plunge.min(plunge_of(runs.min(cap))) } else { plunge })
}

/// The least feed that an open feed runs from the general values of a tool, mm/min. An entry, a corner and a
/// thin wall can take a tenth of the feed, and a post in inches writes less than F0.005 (0.127 mm/min) as F0:
/// that is a feed of 1.27. A Face has no such move, and stays as #9636 has it.
const LEAST: f64 = 2.0;

/// What a tool states in a material: the feed of a row that names it, and its general feed.
#[derive(Clone, Copy, Default)]
struct States {
    row: Option<f64>,
    general: Option<f64>,
}

fn states(tool: &Tool, material: Option<WorkMaterial>) -> States {
    let (named, unknown) = row_in(tool, material).map_or((None, None), |r| if r.material.is_some() { (usable(r.feed), None) } else { (None, usable(r.feed)) });
    States { row: named, general: unknown.or_else(|| usable(tool.feed)) }
}

/// The most that the tool lets an operation with the parameters `p` run. A row that names the material gives its
/// own feed: somebody chose it for that. The general feed gives [`LEAST`] at least, and no more than the start
/// value: a row of another tool can have left a higher stored feed. `None`: the tool states no feed.
fn most(p: &OpParams, s: States) -> Option<f64> {
    if matches!(p, OpParams::Face { .. }) {
        return s.row.or(s.general).map(|f| f.max(1.0));
    }
    s.row.or_else(|| s.general.map(|f| f.clamp(LEAST, MOST)))
}

/// The feed that `tool` states for the operation `op`, for the words of its page. `None`: it states none.
pub(crate) fn from_tool(world: &World, op: &Operation, tool: &Tool) -> Option<f64> {
    let s = states(tool, crate::stock_material::in_force(world, op.setup.as_deref()));
    s.row.or(s.general)
}

/// Does the operation `entity` run the feed of a slow tool, where a start value ran before (a tool under F10,
/// #9497)? A given feed is no mark, and a Face ran the feed of its tool already.
pub(crate) fn slow(world: &World, entity: &Entity, op: &Operation, tool: &Tool) -> bool {
    of(world, entity).any() && !matches!(op.params, OpParams::Face { .. }) && from_tool(world, op, tool).is_some_and(|feed| feed < 10.0)
}

/// The feeds that `p` runs. A tool that states no feed leaves the start values; a Face runs its stored ones.
fn runs(p: &OpParams, stored: (f64, f64), open: OpenFeeds, s: States) -> (f64, f64) {
    let face = matches!(p, OpParams::Face { .. });
    capped(stored, open, most(p, s).or_else(|| (!face).then_some(MOST)))
}

/// The feeds that the stored operation `op` runs when its tool has the numbers of `tool`.
#[must_use]
pub fn with_tool(world: &World, op: &Operation, open: OpenFeeds, tool: &Tool) -> Option<(f64, f64)> {
    let states = states(tool, crate::stock_material::in_force(world, op.setup.as_deref()));
    pair(&op.params).map(|stored| runs(&op.params, stored, open, states))
}

/// The parameters of `op`, the operation `entity` as it runs, for a check that reads one feed of the
/// operation: the highest feed that cuts, and never more than the stored one. Where nobody gave the cutting
/// feed, a feed that the user gave for the entry or the finish can be over it. A given one runs as it is stored.
#[must_use]
pub fn for_one_feed(world: &World, entity: &Entity, op: &Operation) -> OpParams {
    let mut p = op.params.clone();
    let stored = model::stored_operation_of(world, entity).and_then(|s| pair(&s.params));
    if let (Some((most, _)), Some((runs, plunge))) = (stored, pair(&p)) {
        let cuts = crate::chip_pair::feeds::posted(&p).into_iter().map(|f| f.feed).fold(runs, f64::max);
        put(&mut p, (cuts.min(most), plunge));
    }
    p
}

/// Lower the open feeds of `p` to what they run with the tool `tool` on the setup `setup`.
pub fn lower(world: &World, p: &mut OpParams, open: OpenFeeds, tool: &str, setup: Option<&str>) {
    let Some(stored) = pair(p).filter(|_| open.any()) else { return };
    let states = states_in(world, tool, setup);
    put(p, runs(p, stored, open, states));
}

/// The note on the operation `op` as it runs, named `name`, with the marks `open`: its `tool` states no feed,
/// or one under [`LEAST`]. A note only: its factor never blocks a post.
pub(crate) fn finding(world: &World, name: &str, op: &Operation, open: OpenFeeds, tool: &Tool) -> Option<Finding> {
    let runs = pair(&op.params).filter(|_| open.any())?;
    let material = crate::stock_material::in_force(world, op.setup.as_deref());
    let s = states(tool, material);
    let feed = s.row.or(s.general);
    if feed.is_some_and(|feed| feed >= LEAST || matches!(op.params, OpParams::Face { .. })) {
        return None;
    }
    let f = |feed: f64| format!("F{}", units::feed(feed, units::of(world)));
    // A row of a material or a tool of before can have left another number than the start value.
    let which = match feed {
        Some(_) => "it runs",
        None if runs.0 == MOST => "the start values run",
        None => "the stored feed runs",
    };
    let what = match (open.feed, open.plunge_feed) {
        (true, true) => format!("{which}: {}, and {} to plunge", f(runs.0), f(runs.1)),
        (true, false) => format!("{which}: {}", f(runs.0)),
        _ => format!("it plunges at {}", f(runs.1)),
    };
    let (why, repair) = match (s.row, s.general) {
        (Some(feed), _) => (format!("the row of tool {} for {} states {}, under {}", op.tool, material.map_or("", WorkMaterial::label), f(feed), f(LEAST)), "a higher feed in the row"),
        (None, Some(feed)) => (format!("tool {} states {}, and the lowest feed that runs is {}", op.tool, f(feed), f(LEAST)), "a higher feed of the tool"),
        (None, None) => (format!("tool {} states no feed", op.tool), "the feed of the tool"),
    };
    Some(Finding { factor: 1.0, message: format!("{name}: {why}, so {what} - state {repair}"), phrase: format!("{why}, so {what}") })
}

type Caps = HashMap<(usize, String, Option<String>), States>;

thread_local! {
    static CAPS: RefCell<Option<Caps>> = const { RefCell::new(None) };
}

/// While it lives, the cap of a tool on a setup is worked out one time on this thread. For
/// code that reads many operations and changes nothing of the document (a list that is
/// drawn).
pub struct OneLook(bool);

impl OneLook {
    #[must_use]
    pub fn new() -> Self {
        Self(CAPS.with_borrow_mut(|caps| caps.is_none() && caps.insert(Caps::new()).is_empty()))
    }
}

impl Default for OneLook {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for OneLook {
    fn drop(&mut self) {
        if self.0 {
            CAPS.take();
        }
    }
}

fn states_in(world: &World, tool: &str, setup: Option<&str>) -> States {
    let look = || {
        let tool = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e));
        tool.map_or_else(States::default, |tool| states(&tool, crate::stock_material::in_force(world, setup)))
    };
    let key = (std::ptr::from_ref(world).addr(), tool.to_owned(), setup.map(str::to_owned));
    if let Some(known) = CAPS.with_borrow(|caps| caps.as_ref().and_then(|c| c.get(&key).copied())) {
        return known;
    }
    let states = look();
    CAPS.with_borrow_mut(|caps| {
        if let Some(caps) = caps {
            caps.insert(key, states);
        }
    });
    states
}

/// The stored operation `op` with the feeds that it runs.
#[must_use]
pub fn running(world: &World, mut op: Operation, open: OpenFeeds) -> Operation {
    let (tool, setup) = (op.tool.clone(), op.setup.clone());
    lower(world, &mut op.params, open, &tool, setup.as_deref());
    op
}

/// Which of the two feeds of `p` stands at the address `at`: for a field of a page, which
/// knows the number that it writes and not its name.
#[must_use]
pub fn feed_at(p: &mut OpParams, at: usize) -> OpenFeeds {
    let here = |v: &f64| std::ptr::from_ref(v).addr() == at;
    feeds_mut(p).map_or_else(OpenFeeds::default, |(f, d)| OpenFeeds { feed: here(f), plunge_feed: here(d) })
}

/// The feeds that a parameter patch names.
#[must_use]
pub fn named(patch: &serde_json::Value) -> OpenFeeds {
    let has = |key: &str| patch.get(key).is_some_and(|v| !v.is_null());
    OpenFeeds { feed: has("feed"), plunge_feed: has("plunge_feed") }
}
