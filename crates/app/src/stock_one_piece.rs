//! #9632: one piece of metal has one material. A setup that takes over what an earlier setup leaves
//! behind works on the block of that setup. Where the two state different materials, one of them
//! runs the speeds of the wrong metal, and the program cannot know which. So the post is held and
//! names both. Where only one of the two states a material, the other one runs the general speeds
//! of its tools: that is a warning, and the post is the one of before.
//!
//! This is a comparison at the moment of the reading ([`pieces`]). Nothing is stored, no command
//! and no number changes, and the answer is a pick of the user (`commands::piece_material`).
//!
//! The block is the one that the page of the setup names: from "What Setup1 leaves behind" back to
//! the first setup with "Its own stock" (`setup_stock_copy::stands_on`).
//! Provenance: our own rule.

use flecs_ecs::prelude::*;

use crate::posting::GateWarning;
use crate::stock_sim::{Cut, cut_of};
use crate::tools::WorkMaterial;
use crate::{model, setup, setup_stock_copy, stock_material};

/// The kind of the warning, as a client reads it.
pub const ONE_PIECE_NO_MATERIAL: &str = "one_piece_no_material";

/// What one setup of a piece says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub setup: String,
    pub material: Option<WorkMaterial>,
    /// Its own stock has no word, so the document speaks for it.
    pub of_document: bool,
    /// The name of its own stock.
    pub stock: String,
    /// That stock, where there is one.
    block: Option<Entity>,
    /// An operation of it that is not suppressed takes material away. A laser, a torch, a wire and
    /// a jet do; a probe does not.
    cuts: bool,
}

/// A piece on which the setups do not all say the same: first the setup that the block is of, then
/// each setup that works on it, in the order of the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub said: Vec<Said>,
    /// No setup beside this piece cuts in the material of the document.
    document_is_free: bool,
}

fn cuts(world: &World, name: &str) -> bool {
    setup::operation_order(world)
        .into_iter()
        .filter_map(|(_, e)| model::operation_of(world, &e))
        .any(|op| !op.suppressed && setup::belongs(world, op.setup.as_deref(), name) && cut_of(world, &op) != Cut::Nothing)
}

/// The pieces that hold the post ([`Piece::is_held`]), and those with a warning.
#[must_use]
pub fn pieces(world: &World) -> Vec<Piece> {
    let on: Vec<(Said, String)> = setup::names(world)
        .into_iter()
        .map(|name| {
            let said = Said {
                material: stock_material::in_force(world, Some(&name)),
                of_document: stock_material::of_setup(world, Some(&name)).is_none(),
                stock: setup::stock_entity_name(world, Some(&name)),
                block: setup::stock_entity(world, Some(&name)),
                cuts: cuts(world, &name),
                setup: name,
            };
            let block = setup_stock_copy::stands_on(world, &said.setup);
            (said, block)
        })
        .collect();
    let mut out = Vec::new();
    for (first, _) in on.iter().filter(|(s, block)| s.setup == *block && s.block.is_some()) {
        let (its, others): (Vec<_>, Vec<_>) = on.iter().partition(|(_, block)| *block == first.setup);
        let mut said: Vec<Said> = its.into_iter().map(|(s, _)| s.clone()).collect();
        // It is the first one in the program too: each step back goes to an earlier setup.
        said.sort_by_key(|s| s.setup != first.setup);
        let piece = Piece { said, document_is_free: !others.iter().any(|(s, _)| s.cuts && s.of_document) };
        if piece.is_held() || !piece.silent().is_empty() {
            out.push(piece);
        }
    }
    out
}

/// What holds the post: one line for each piece with two materials.
#[must_use]
pub fn problems(world: &World) -> Vec<String> {
    pieces(world).iter().filter(|p| p.is_held()).map(Piece::problem).collect()
}

/// The setups that cut a piece with a stated material and state none: one for each, at its first cut.
#[must_use]
pub fn warnings(world: &World) -> Vec<GateWarning> {
    let mut out = Vec::new();
    for piece in pieces(world).iter().filter(|p| !p.is_held()) {
        for said in piece.silent() {
            let first = setup::operation_order(world).into_iter().find(|(_, e)| {
                model::operation_of(world, e).is_some_and(|op| !op.suppressed && setup::belongs(world, op.setup.as_deref(), &said.setup) && cut_of(world, &op) != Cut::Nothing)
            });
            if let Some((op, _)) = first {
                out.push(GateWarning { op, kind: ONE_PIECE_NO_MATERIAL, message: piece.problem() });
            }
        }
    }
    out
}

/// [`warnings`] as lines, of the operations `ops` or of all.
#[must_use]
pub fn texts(world: &World, ops: Option<&[String]>) -> Vec<String> {
    let of = |w: &GateWarning| ops.is_none_or(|o| o.contains(&w.op));
    warnings(world).into_iter().filter(of).map(|w| format!("{}: {}", w.op, w.message)).collect()
}

/// "Setup1", "Setup1 and Setup2", "Setup1, Setup2 and Setup3".
#[must_use]
pub fn list(said: &[&Said]) -> String {
    let names: Vec<&str> = said.iter().map(|s| s.setup.as_str()).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// The verb for one setup or for several.
fn verb<'a>(said: &[&Said], one: &'a str, more: &'a str) -> &'a str {
    if said.len() == 1 { one } else { more }
}

impl Piece {
    /// The setup that the block is of.
    #[must_use]
    pub fn first(&self) -> &str {
        self.said.first().map_or("", |s| &s.setup)
    }

    fn material(&self) -> Option<WorkMaterial> {
        self.said.first().and_then(|s| s.material)
    }

    /// The setups that cut the block in another material than the one of its own setup.
    #[must_use]
    pub fn differing(&self) -> Vec<&Said> {
        let Some(first) = self.material() else { return Vec::new() };
        self.said.iter().skip(1).filter(|s| s.cuts && s.material.is_some_and(|m| m != first)).collect()
    }

    /// Two materials are stated for it, and the post is held.
    #[must_use]
    pub fn is_held(&self) -> bool {
        !self.differing().is_empty()
    }

    /// The setups that cut it and state no material, where the other side states one.
    #[must_use]
    pub fn silent(&self) -> Vec<&Said> {
        let others = self.said.iter().skip(1).filter(|s| s.cuts);
        if self.material().is_some() {
            others.filter(|s| s.material.is_none()).collect()
        } else if others.clone().any(|s| s.material.is_some()) {
            self.said.iter().take(1).filter(|s| s.cuts).collect()
        } else {
            Vec::new()
        }
    }

    /// Each material that a setup says, the one of the block first.
    #[must_use]
    pub fn materials(&self) -> Vec<WorkMaterial> {
        let mut out = Vec::new();
        for m in self.said.iter().filter_map(|s| s.material) {
            if !out.contains(&m) {
                out.push(m);
            }
        }
        out
    }

    /// "Setup1 says Mild steel, Setup2 and Setup3 say Brass (document)"
    fn says(&self) -> String {
        let mut groups: Vec<(WorkMaterial, bool, Vec<&Said>)> = Vec::new();
        for said in &self.said {
            let Some(m) = said.material else { continue };
            match groups.iter_mut().find(|(n, of_document, _)| (*n, *of_document) == (m, said.of_document)) {
                Some((.., all)) => all.push(said),
                None => groups.push((m, said.of_document, vec![said])),
            }
        }
        let words = groups.iter().map(|(m, of_document, all)| format!("{} {} {}{}", list(all), verb(all, "says", "say"), m.label(), if *of_document { " (document)" } else { "" }));
        words.collect::<Vec<_>>().join(", ")
    }

    /// "One piece, two materials: Setup1 says Mild steel, Setup2 says Brass", or
    /// "Setup2 states no material. Setup1 says Mild steel for the same piece"
    #[must_use]
    pub fn title(&self) -> String {
        if !self.is_held() {
            let silent = self.silent();
            return format!("{} {} no material. {} for the same piece", list(&silent), verb(&silent, "states", "state"), self.says());
        }
        let many = match self.materials().len() {
            2 => "two".to_owned(),
            3 => "three".to_owned(),
            n => n.to_string(),
        };
        format!("One piece, {many} materials: {}", self.says())
    }

    /// "Setup2 cuts what Setup1 leaves behind", or
    /// "Setup2 runs the general speeds and feeds of its tools"
    #[must_use]
    pub fn facts(&self) -> String {
        if self.is_held() {
            let cut = self.differing();
            return format!("{} {} what {} leaves behind", list(&cut), verb(&cut, "cuts", "cut"), self.first());
        }
        let silent = self.silent();
        format!("{} {} the general speeds and feeds of {} tools", list(&silent), verb(&silent, "runs", "run"), verb(&silent, "its", "their"))
    }

    /// What the page of `setup` says: which other material the piece has, and that the post waits.
    #[must_use]
    pub fn note(&self, setup: &str) -> Option<String> {
        let differing = self.differing();
        let others: Vec<&Said> = if self.first() == setup {
            differing
        } else if differing.iter().any(|s| s.setup == setup) {
            self.said.iter().take(1).collect()
        } else {
            Vec::new()
        };
        let says: Vec<String> = others.iter().filter_map(|s| Some(format!("{} says {}", s.setup, s.material?.label()))).collect();
        let agree = verb(&others, "the two", "they");
        (!says.is_empty()).then(|| format!("{} for the same piece. The post waits until {agree} agree.", says.join(", ")))
    }

    /// The setups that must get `material`: those that say another one, or those that say none.
    #[must_use]
    pub fn to_change(&self, material: WorkMaterial) -> Vec<&Said> {
        if self.is_held() { self.said.iter().filter(|s| s.material.is_some_and(|m| m != material)).collect() } else { self.silent() }
    }

    /// The stocks that must get `material`, each one time, and whether the document must get it: for
    /// a setup without a stock of its own, which has no other place for the word.
    pub(crate) fn places(&self, material: WorkMaterial) -> (Vec<&Said>, bool) {
        let change = self.to_change(material);
        let document = change.iter().any(|s| s.block.is_none());
        let mut stocks: Vec<&Said> = Vec::new();
        for said in change.into_iter().filter(|s| !(document && s.of_document)) {
            if !stocks.iter().any(|s| s.stock == said.stock) {
                stocks.push(said);
            }
        }
        (stocks, document)
    }

    /// Whether one answer can give `material` to each of them. The document can only get it where no
    /// setup beside this piece cuts in the material of the document.
    #[must_use]
    pub fn can_be(&self, material: WorkMaterial) -> bool {
        !self.places(material).1 || (self.is_held() && self.document_is_free)
    }

    /// The first setup that this is about and that takes the block over with a stock of its own: it
    /// can be another piece.
    #[must_use]
    pub fn with_own_stock(&self) -> Option<&str> {
        let about = if self.is_held() { self.differing() } else { self.silent() };
        about.into_iter().find(|s| s.block.is_some() && s.setup != self.first()).map(|s| s.setup.as_str())
    }

    /// How to give `material` to each setup, in words.
    #[must_use]
    pub fn way(&self, material: WorkMaterial) -> String {
        let (m, (stocks, document)) = (material.label(), self.places(material));
        let change = self.to_change(material);
        let bare: Vec<&Said> = change.iter().copied().filter(|s| s.block.is_none()).collect();
        if !document {
            return format!("state {m} on the stock of {}", list(&stocks));
        }
        if !self.can_be(material) {
            let on: Vec<&Said> = change.iter().copied().filter(|s| s.block.is_some()).collect();
            let also = if on.is_empty() { String::new() } else { format!(" and on the stock of {}", list(&on)) };
            return format!("set a stock for {} and state {m} on it{also}", list(&bare));
        }
        let also = if stocks.is_empty() { String::new() } else { format!(" and on the stock of {}", list(&stocks)) };
        format!("state {m} for the document{also} ({} {} no stock of its own)", list(&bare), verb(&bare, "has", "have"))
    }

    /// The line of the gate or of the warning, with each way out.
    #[must_use]
    pub fn problem(&self) -> String {
        let mut ways: Vec<String> = self.materials().iter().map(|m| self.way(*m)).collect();
        if let Some(name) = self.with_own_stock() {
            ways.push(format!("let {name} start from its own stock if it is another piece"));
        }
        let (title, ways) = (self.title(), ways.join(", or "));
        if self.is_held() {
            format!("{}, and {} - {ways}", title.replacen("One", "one", 1), self.facts())
        } else {
            format!("{title}. {} - {ways}", self.facts())
        }
    }
}
