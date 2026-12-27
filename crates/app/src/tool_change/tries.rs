//! Tools that are tried on the open page. Each try is worked out from the numbers of the
//! first tool, not from those of the try before, and the first tool gives them all back:
//! speed, feeds, stepover, stepdown and each other typed number. A number that is typed
//! while another tool is on the page counts from that tool.
//!
//! Provenance: our own law over `operation::numbers`.

use std::collections::BTreeMap;

use flecs_ecs::prelude::World;

use super::{Basis, Changed, as_it_is_now, basis, changed, tool_named};
use crate::operation::numbers::SPEED;
use crate::operation::origins::{self, Intent, Number};
use crate::schema::Operation;

#[derive(Clone, Debug)]
pub struct Tries {
    /// The draft on its first tool, as it was left.
    first: Operation,
    basis: Option<Basis>,
    /// Each number that was typed since, and the tool that was on the page then.
    since: BTreeMap<String, String>,
    /// The draft on each tool as it was left, and the words of the change to it, while
    /// nothing is typed after that.
    left: BTreeMap<String, Operation>,
    said: BTreeMap<String, String>,
}

impl Tries {
    /// `first`: the draft before another tool is put in it, with what its typed numbers mean.
    #[must_use]
    pub fn new(world: &World, first: Operation) -> Self {
        Self { basis: basis(world, &first), first, since: BTreeMap::new(), left: BTreeMap::new(), said: BTreeMap::new() }
    }

    /// The user typed the numbers `what` on the page, with `tool` on it.
    pub fn typed(&mut self, what: impl IntoIterator<Item = String>, tool: &str) {
        for what in what {
            self.since.insert(what, tool.to_owned());
            self.left.clear();
            self.said.clear();
        }
    }

    /// The document changed: the numbers of the first tool are those for its material of now.
    pub fn follow(&mut self, world: &World) {
        let now = basis(world, &self.first);
        if now != self.basis {
            self.first = as_it_is_now(world, &self.first);
            self.left.clear();
            self.said.clear();
            self.basis = now;
        }
    }

    /// The draft `now` with the tool `tool`: the numbers of the first tool under what was
    /// typed since. `None`: there is no such tool.
    #[must_use]
    pub fn on(&mut self, world: &World, now: &Operation, tool: &str) -> Option<Changed> {
        let new = tool_named(world, tool)?;
        self.left.insert(now.tool.clone(), now.clone());
        if let Some(left) = self.left.get(tool) {
            let mut params = now.params.clone();
            origins::copy(&mut params, &left.params, None);
            return Some(Changed { params, spindle_rpm: left.spindle_rpm, origins: left.origins.clone(), kept: self.said.get(tool).cloned() });
        }
        let back = tool == self.first.tool;
        let kept: Vec<String> = origins::names().filter(|what| !self.since.contains_key(what)).collect();
        // Everything that is no number of a tool is the draft's of now.
        let mut op = Operation { tool: self.first.tool.clone(), ..now.clone() };
        origins::copy(&mut op.params, &self.first.params, Some(&kept));
        for what in &kept {
            op.origins.take(what, &self.first.origins);
        }
        let speed_typed = self.since.contains_key(SPEED);
        if !speed_typed {
            op.spindle_rpm = self.first.spindle_rpm;
            op.origins.take(SPEED, &self.first.origins);
        }
        for what in origins::names() {
            let on = self.since.get(&what).unwrap_or(&self.first.tool);
            if let Some(i) = op.origins.intent(&what).cloned() {
                op.origins.intend(&what, Intent { away: i.away || on != tool, ..i });
            }
        }
        if !back {
            // The stepover of a Face is a share of the cutter that it was typed on.
            let old = self.since.get(Number::Stepover.name()).unwrap_or(&self.first.tool);
            let out = changed(world, &op, None, tool_named(world, old).as_ref(), tool, &new);
            if let Some(words) = &out.kept {
                self.said.insert(tool.to_owned(), words.clone());
            }
            return Some(out);
        }
        let mut out = changed(world, &op, None, None, tool, &new);
        // Its own numbers stand as they were, also one that the user typed over a limit.
        // Under another speed the feeds go with it.
        let feed = |what: &String| what.ends_with("feed");
        let still: Vec<String> = kept.into_iter().filter(|what| !speed_typed || !feed(what)).collect();
        origins::copy(&mut out.params, &op.params, Some(&still));
        for what in &still {
            out.origins.take(what, &op.origins);
        }
        if !speed_typed {
            (out.spindle_rpm, out.kept) = (op.spindle_rpm, None);
        }
        Some(out)
    }
}
