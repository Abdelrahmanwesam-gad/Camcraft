//! #9632: one piece of metal has one material. A setup that cuts what an earlier
//! setup leaves behind works on the block of that setup. Where the two state
//! different materials, one of them runs the speeds of the wrong metal, and the
//! program cannot know which. So the post is held and names both.
//!
//! This is a comparison at the moment of the reading ([`pieces`]). Nothing is
//! stored, no command and no number changes, and the answer is a pick of the
//! user: main's own [`SetStockMaterial`] on each stock of the piece, or main's
//! own [`SetSetupStockSource`] for a setup that has its own stock.
//!
//! [`SetStockMaterial`]: crate::commands::SetStockMaterial
//! [`SetSetupStockSource`]: crate::commands::SetSetupStockSource
//! Provenance: our own rule.

use flecs_ecs::prelude::*;

use crate::tools::WorkMaterial;
use crate::{setup, stock_material, stock_sim};

/// What one setup of a piece says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub setup: String,
    pub material: WorkMaterial,
    /// The document says it: the stock of the setup has no word of its own.
    pub of_document: bool,
    /// The name of its own stock.
    pub stock: String,
    /// That stock, where there is one.
    block: Option<Entity>,
    /// It cuts, and says another material than the setup of the block.
    pub differs: bool,
}

/// A piece with two materials or more: the setup that the block is of, then each
/// setup on it that says a material, in the order of the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece(pub Vec<Said>);

/// The pieces that hold the post: a setup with a cut that is not suppressed takes
/// over the living block of an earlier setup, both have a material in force, and the
/// two are not the same.
#[must_use]
pub fn pieces(world: &World) -> Vec<Piece> {
    let blocks = stock_sim::route::block_setups(world);
    let said = |name: &str, first: Option<WorkMaterial>, cuts: bool| {
        let material = stock_material::in_force(world, Some(name))?;
        Some(Said {
            setup: name.to_owned(),
            material,
            of_document: stock_material::of_setup(world, Some(name)).is_none(),
            stock: setup::stock_entity_name(world, Some(name)),
            block: setup::stock_entity(world, Some(name)),
            differs: cuts && first.is_some_and(|first| first != material),
        })
    };
    let mut out = Vec::new();
    for (at, of_block) in blocks.iter().enumerate() {
        let Some(first) = said(&of_block.name, None, false).filter(|first| first.block.is_some()) else { continue };
        let material = Some(first.material);
        let on = blocks.iter().enumerate().filter(|(i, b)| *i != at && b.block == at);
        let mut piece = vec![first];
        piece.extend(on.filter_map(|(_, b)| said(&b.name, material, b.cuts)));
        if piece.iter().any(|s| s.differs) {
            out.push(Piece(piece));
        }
    }
    out
}

/// What holds the post: one line for each piece.
#[must_use]
pub fn problems(world: &World) -> Vec<String> {
    pieces(world).iter().map(Piece::problem).collect()
}

/// "Setup1", "Setup1 and Setup2", "Setup1, Setup2 and Setup3".
fn list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

impl Piece {
    /// The setup that the block is of.
    #[must_use]
    pub fn first(&self) -> Option<&Said> {
        self.0.first()
    }

    /// Each material that a setup says, the one of the block first.
    #[must_use]
    pub fn materials(&self) -> Vec<WorkMaterial> {
        let mut out = Vec::new();
        for said in &self.0 {
            if !out.contains(&said.material) {
                out.push(said.material);
            }
        }
        out
    }

    /// "One piece, two materials: Setup1 says Mild steel, Setup2 says Brass"
    #[must_use]
    pub fn title(&self) -> String {
        let mut groups: Vec<(WorkMaterial, bool, Vec<&str>)> = Vec::new();
        for said in &self.0 {
            match groups.iter_mut().find(|(m, of_document, _)| (*m, *of_document) == (said.material, said.of_document)) {
                Some((.., names)) => names.push(&said.setup),
                None => groups.push((said.material, said.of_document, vec![&said.setup])),
            }
        }
        let words: Vec<String> = groups
            .iter()
            .map(|(m, of_document, names)| {
                let says = if names.len() == 1 { "says" } else { "say" };
                format!("{} {says} {}{}", list(names), m.label(), if *of_document { " (document)" } else { "" })
            })
            .collect();
        let many = match self.materials().len() {
            2 => "two".to_owned(),
            3 => "three".to_owned(),
            n => n.to_string(),
        };
        format!("One piece, {many} materials: {}", words.join(", "))
    }

    /// "Setup2 cuts what Setup1 leaves behind"
    #[must_use]
    pub fn cut(&self) -> String {
        let names: Vec<&str> = self.0.iter().filter(|s| s.differs).map(|s| s.setup.as_str()).collect();
        let cuts = if names.len() == 1 { "cuts" } else { "cut" };
        format!("{} {cuts} what {} leaves behind", list(&names), self.first().map_or("", |s| &s.setup))
    }

    /// What the page of `setup` says: which other material the piece has, and that the post waits.
    #[must_use]
    pub fn note(&self, setup: &str) -> Option<String> {
        let first = self.first()?;
        let others: Vec<&Said> = if first.setup == setup {
            self.0.iter().filter(|s| s.differs).collect()
        } else {
            self.0.iter().any(|s| s.differs && s.setup == setup).then(|| vec![first])?
        };
        let says: Vec<String> = others.iter().map(|s| format!("{} says {}", s.setup, s.material.label())).collect();
        let agree = if others.len() == 1 { "the two" } else { "they" };
        Some(format!("{} for the same piece. The post waits until {agree} agree.", says.join(", ")))
    }

    /// The setups whose stock must get `material`, one for each stock.
    #[must_use]
    pub fn to_change(&self, material: WorkMaterial) -> Vec<&Said> {
        let mut out: Vec<&Said> = Vec::new();
        for said in self.0.iter().filter(|s| s.material != material) {
            if !out.iter().any(|s| s.stock == said.stock) {
                out.push(said);
            }
        }
        out
    }

    /// Whether [`SetPieceMaterial`](crate::commands::SetPieceMaterial) can give `material` to each
    /// setup: a setup with no stock of its own has no place for the word.
    #[must_use]
    pub fn can_be(&self, material: WorkMaterial) -> bool {
        self.to_change(material).iter().all(|s| s.block.is_some())
    }

    /// The first setup that cuts another material here and has a stock of its own: it can be
    /// another piece.
    #[must_use]
    pub fn with_own_stock(&self) -> Option<&str> {
        self.0.iter().find(|s| s.differs && s.block.is_some()).map(|s| s.setup.as_str())
    }

    /// The line of the gate, with each way out.
    #[must_use]
    pub fn problem(&self) -> String {
        let way = |m: &WorkMaterial| {
            let change = self.to_change(*m);
            let names: Vec<&str> = change.iter().map(|s| s.setup.as_str()).collect();
            let none: Vec<&str> = change.iter().filter(|s| s.block.is_none()).map(|s| s.setup.as_str()).collect();
            let first = if none.is_empty() { String::new() } else { format!(" (set a stock for {} first)", list(&none)) };
            format!("state {} on the stock of {}{first}", m.label(), list(&names))
        };
        let mut ways: Vec<String> = self.materials().iter().map(way).collect();
        if let Some(name) = self.with_own_stock() {
            ways.push(format!("let {name} start from its own stock if it is another piece"));
        }
        let title = self.title();
        format!("{}, and {} - {}", title.replacen("One", "one", 1), self.cut(), ways.join(", or "))
    }
}
