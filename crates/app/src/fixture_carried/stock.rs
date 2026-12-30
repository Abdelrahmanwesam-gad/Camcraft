//! The stock that a setup takes over, as the gate reads its fixtures against it (#10010).
//!
//! The rest chain stops at a clip and reads the uncut block there. Where a cut of a setup before it is in
//! that block, the body of the program simulation is the real one ([`behind_a_clip`]).
//!
//! - **The chain is asked first where its block holds all of the real body.** A fixture that is clear of the
//!   larger body is clear of the smaller one, so that answer needs no second scan.
//! - **The real body answers in each other case**: the chain says that steel stands in the stock, or the real
//!   body can stand past the block.
//!
//! Provenance: our own design.

use std::sync::Arc;

use flecs_ecs::prelude::World;

use crate::held_stock::{Behind, behind_a_clip};
use crate::stock_sim::Body;

pub(super) struct Stock {
    chain: Option<(String, Arc<Body>)>,
    real: Option<Behind>,
}

impl Stock {
    /// The stock that comes into `setup` before its operation `name`; `None` where it takes none over, and
    /// where the carry is refused: each operation of the setup refuses then.
    pub(super) fn of(world: &World, name: &str, setup: Option<&str>, tool_r: f64) -> Option<Self> {
        let chain = crate::rest::entered_body(world, name, setup, tool_r).ok()?;
        let real = behind_a_clip(world, setup?, chain.as_ref().map(|c| c.0.as_str()));
        (chain.is_some() || real.is_some()).then_some(Self { chain, real })
    }

    /// What `judge` says, the body that it read, and the setup that leaves it. `clear`: no steel stands in it.
    pub(super) fn read<T>(&self, mut judge: impl FnMut(&Body) -> T, clear: impl Fn(&T) -> bool) -> Option<(T, &Body, &str)> {
        let mut said = None;
        if let Some((origin, body)) = self.chain.as_ref().filter(|_| self.real.as_ref().is_none_or(|r| r.inside)) {
            said = Some((judge(body), &**body, origin.as_str()));
        }
        match &self.real {
            Some(r) if !said.as_ref().is_some_and(|s| clear(&s.0)) => Some((judge(r.held.body()), r.held.body(), r.held.from.as_str())),
            _ => said,
        }
    }
}
