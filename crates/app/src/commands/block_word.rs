//! #9632: the material word of a stock that is made while a setup works on the same piece.
//!
//! A pick is for the piece: it writes each stock of the setups on that block
//! (`SetStockMaterial`). Two steps would lose that word, and a setup would read another one:
//!
//! - The stock of the piece is deleted and made again. The new one gets the word of the old one
//!   back ([`Lost`]), while another setup takes it over. Alone in its setup it states none, as a
//!   new stock always did.
//! - A setup that takes a stock over gets a new stock of its own. It gets the word of the piece.
//!
//! The history asks this around each command (`block_material::apply`), so no command that makes a
//! stock can go past it. A stock that the window proposes counts when somebody confirms it.
//! Provenance: our own command law.

use std::collections::BTreeMap;

use flecs_ecs::prelude::World;

use crate::schema::{Name, SetupDef, StockDef};
use crate::tools::WorkMaterial;
use crate::{setup, stock_material, stock_proposal};

/// For each setup: its stock, and the word of that, where somebody stated the stock.
type Stocks = BTreeMap<String, (String, Option<Option<WorkMaterial>>)>;

pub(super) fn stocks(world: &World) -> Stocks {
    let (mut defs, mut there) = (Vec::new(), BTreeMap::new());
    world.each_entity::<(&Name, &SetupDef)>(|_, (n, d)| defs.push((n.0.clone(), d.stock.clone())));
    world.each_entity::<(&Name, &StockDef)>(|e, (n, _)| {
        if !stock_proposal::is_proposed(world, &e) {
            there.insert(n.0.clone(), stock_material::of_entity(world, &e));
        }
    });
    defs.into_iter().map(|(setup, stock)| (setup, (stock.clone(), there.get(&stock).copied()))).collect()
}

/// The words of the deleted stocks that another setup takes over, by the setup of the stock.
/// They are of this session: a file does not have them.
#[derive(Default)]
pub(super) struct Lost(BTreeMap<String, WorkMaterial>);

impl Lost {
    /// Somebody stated another material for each stock without a word.
    pub(super) fn forget(&mut self) {
        self.0.clear();
    }

    /// A command ran, and the stocks were `before`. The words for the new ones, written already.
    /// None where the command made operations too: it read its feeds without the word.
    pub(super) fn words(&mut self, world: &World, before: &Stocks, same_operations: impl FnOnce() -> bool) -> Vec<(String, WorkMaterial)> {
        let now = stocks(world);
        let source = |name: &str| stock_material::source_setup(world, Some(name)).filter(|source| source != name);
        let taken = |name: &String| setup::names(world).iter().any(|other| source(other).as_ref() == Some(name));
        let mut made = Vec::new();
        for (name, (stock, word)) in &now {
            match (before.get(name).map(|(_, word)| word), word) {
                (Some(Some(was)), None) => {
                    match was.filter(|_| taken(name)) {
                        Some(was) => self.0.insert(name.clone(), was),
                        None => self.0.remove(name),
                    };
                }
                (Some(None), Some(None)) => {
                    let of_block = source(name).and_then(|source| now.get(&source)?.1?);
                    made.extend(of_block.or_else(|| self.0.get(name).copied().filter(|_| taken(name))).map(|word| (stock.clone(), word)));
                }
                _ => {}
            }
        }
        if made.is_empty() || !same_operations() {
            return Vec::new();
        }
        made.iter().for_each(|(stock, word)| stock_material::land(world, stock, Some(*word)));
        made
    }
}
