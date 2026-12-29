//! #9632: one piece of metal has one material. A setup that takes over what an earlier setup leaves
//! behind works on the block of that setup. Where two setups of the piece state different materials,
//! one of them runs the speeds of the wrong metal, and the program cannot know which. So the post is
//! held and names them. Where a setup states no material and another one does, the tools of the first
//! do not take their numbers for that metal: that is a warning, and the post is the one of before.
//!
//! The word of a setup with no cut counts only as the reference: the one of the block, or the first
//! word of the piece where that one states none. Else nothing cuts in it, and nothing is wrong yet.
//!
//! This is a comparison at the moment of the reading ([`pieces`]). Nothing is stored, no command
//! and no number changes, and the answer is a pick of the user (`commands::piece_material`).
//!
//! The piece goes from "What Setup1 leaves behind" back to the first setup with "Its own stock". A
//! setup that nobody picked a source for, held as the one before, is on the piece of that one: the
//! simulation keeps the body there (`stock_sim::route::is_one_piece`, #9854). "Its own stock" starts a
//! piece only where somebody picked it. One walk over the setups and one over the operations read it.
//!
//! On a piece with such a setup two blocks can be the one in the vise: the first one, and the one that
//! the pages name for a later setup. A cut is compared with both, so each hold of the piece that the
//! pages name stays.
//! Provenance: our own rule.

use flecs_ecs::prelude::*;

use crate::operation::OpType;
use crate::posting::GateWarning;
use crate::stock_sim::{Cut, cut_of, route};
use crate::tools::WorkMaterial;
use crate::setup_stock::{self, StockSource};
use crate::{model, setup, stock_material, stock_proposal};

#[path = "stock_one_piece_words.rs"]
mod words;
pub use words::list;
use words::verb;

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
    /// That stock, where there is one: its entity, shape and place, and whether it is a proposal.
    /// An answer to a piece that the user saw compares all of it.
    block: Option<(Entity, String)>,
    /// A setup that is not on the piece and that has the same stock (a file with one stock for two).
    shared_with: Option<String>,
    /// Its own stock is in force: the block of the pages starts here, also where nobody picked that.
    starts: bool,
    /// Its operations that take material away, in the order of the program.
    cuts: Vec<String>,
}

/// The setups that work on one block, in the order of the program: first the one that the block is of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece(pub Vec<Said>);

/// Does the operation take material away? A laser, a torch, a wire and a jet do. A probe and the mark
/// of a center punch do not, also where the tool of the probe is gone.
fn takes_away(world: &World, op: &crate::schema::Operation) -> bool {
    !op.suppressed && !matches!(op.params.kind(), OpType::CenterPunch | OpType::Probe) && cut_of(world, op) != Cut::Nothing
}

/// The pieces that hold the post ([`Piece::is_held`]), and those with a warning.
#[must_use]
pub fn pieces(world: &World) -> Vec<Piece> {
    let names = setup::names(world);
    let mut cuts: Vec<Vec<String>> = vec![Vec::new(); names.len()];
    for (name, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e) else { continue };
        // An operation that names no setup is of the first one.
        let at = op.setup.as_ref().map_or(Some(0), |s| names.iter().position(|n| n == s));
        if let Some(cuts) = at.and_then(|at| cuts.get_mut(at)).filter(|_| takes_away(world, &op)) {
            cuts.push(name);
        }
    }
    let stocks: Vec<String> = names.iter().map(|n| setup::stock_entity_name(world, Some(n))).collect();
    // The setup that the block is of. Each step goes to an earlier setup, so there is no ring.
    let mut of: Vec<usize> = Vec::with_capacity(names.len());
    for (i, name) in names.iter().enumerate() {
        let before = i.checked_sub(1).filter(|b| route::is_one_piece(world, &names[*b], name));
        of.push(before.map_or(i, |b| of[b]));
    }
    let said = |i: usize, cuts: Vec<String>| {
        let name = &names[i];
        let block = setup::stock_entity(world, Some(name)).map(|e| {
            let (shape, at) = (model::stock_def_of(world, &e), model::transform_of(world, &e));
            (e, format!("{shape:?} {at:?} {} {}", model::rev_of(world, &e), stock_proposal::is_proposed(world, &e)))
        });
        Said {
            setup: name.clone(),
            material: stock_material::in_force(world, Some(name)),
            of_document: stock_material::of_setup(world, Some(name)).is_none(),
            stock: stocks[i].clone(),
            block,
            shared_with: (0..names.len()).find(|j| of[*j] != of[i] && stocks[*j] == stocks[i]).map(|j| names[j].clone()),
            starts: setup_stock::effective(world, name) != Some(StockSource::FromPrevious),
            cuts,
        }
    };
    let mut all: Vec<(usize, Piece)> = Vec::new();
    for (i, cuts) in cuts.into_iter().enumerate() {
        match all.iter_mut().find(|(root, _)| *root == of[i]) {
            Some((_, piece)) => piece.0.push(said(i, cuts)),
            None => all.push((i, Piece(vec![said(i, cuts)]))),
        }
    }
    // A setup without a stock leaves no block behind. So the metal is the one of the first setup of
    // the chain that has a stock, and the piece starts there.
    let from_the_block = |(_, Piece(said)): (usize, Piece)| {
        let first = said.iter().position(|s| s.block.is_some())?;
        Some(Piece(said.into_iter().skip(first).collect()))
    };
    all.into_iter().filter_map(from_the_block).filter(|p| p.is_held() || !p.silent().is_empty()).collect()
}

/// What the gate says of the pieces, read one time for a post.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading(Vec<Piece>);

impl Reading {
    #[must_use]
    pub fn of(world: &World) -> Self {
        Self(pieces(world))
    }

    /// What holds the post: one line for each piece with two materials.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        self.0.iter().filter(|p| p.is_held()).map(Piece::problem).collect()
    }

    /// One warning for each other piece, at the first operation of `ops` (or of all) that it is about.
    #[must_use]
    pub fn warnings(&self, ops: Option<&[String]>) -> Vec<GateWarning> {
        let warning = |piece: &Piece| {
            let op = piece.about().into_iter().find(|op| ops.is_none_or(|ops| ops.contains(op)))?.clone();
            Some(GateWarning { op, kind: ONE_PIECE_NO_MATERIAL, message: piece.problem() })
        };
        self.0.iter().filter(|p| !p.is_held()).filter_map(warning).collect()
    }

    /// [`Self::warnings`] as lines.
    #[must_use]
    pub fn texts(&self, ops: Option<&[String]>) -> Vec<String> {
        self.warnings(ops).into_iter().map(|w| format!("{}: {}", w.op, w.message)).collect()
    }
}

/// The setup that the others are compared with: the one of the block if it states a material, else
/// the first one that does. With a cut or without.
fn reference(said: &[Said]) -> Option<&Said> {
    said.iter().find(|s| s.material.is_some())
}

/// The setups that the pages put on one block with the setup at `i`: from the last one with its own
/// stock in force, to the next one. A setup without a stock leaves no block behind, so it starts at the
/// first one that has a stock, as a piece does. The setup at `i` can be before that one.
fn on_the_pages(said: &[Said], i: usize) -> &[Said] {
    let from = said.iter().take(i + 1).rposition(|s| s.starts).unwrap_or(0);
    let till = said.iter().skip(i + 1).position(|s| s.starts).map_or(said.len(), |n| i + 1 + n);
    let first = said[from..till].iter().position(|s| s.block.is_some()).map_or(till, |n| from + n);
    &said[first..till]
}

/// The setup that a cut in the setup at `i` disagrees with: the reference of the piece, or the one of
/// the block that the pages name.
fn against(said: &[Said], i: usize) -> Option<&Said> {
    let its = said.get(i).filter(|s| !s.cuts.is_empty() && s.material.is_some())?;
    let block = on_the_pages(said, i);
    let of_block = reference(block).filter(|_| block.contains(its));
    [reference(said), of_block].into_iter().flatten().find(|s| s.material != its.material)
}

/// The setups that cut in another material than a reference. Where two setups with a cut state
/// different materials, one of them is here.
fn differing(said: &[Said]) -> Vec<&Said> {
    said.iter().enumerate().filter(|(i, _)| against(said, *i).is_some()).map(|(_, s)| s).collect()
}

/// The setups that state no material where another one does: each one with a cut, and each one of a
/// block also without, when a setup cuts that block. `stated`: when it cuts it in a stated material.
fn silent(said: &[Said], stated: bool) -> Vec<&Said> {
    if reference(said).is_none() {
        return Vec::new();
    }
    let cut = |part: &[Said]| part.iter().any(|s| !s.cuts.is_empty() && (s.material.is_some() || !stated));
    let first = |part: &[Said], i: usize| part.first() == said.get(i) && cut(part);
    let of_block = |i: usize| first(said, i) || first(on_the_pages(said, i), i);
    said.iter().enumerate().filter(|(i, s)| s.material.is_none() && (!s.cuts.is_empty() || of_block(*i))).map(|(_, s)| s).collect()
}

impl Piece {
    /// The setups that cut the piece in another material than a reference ([`Self::against`]).
    #[must_use]
    pub fn differing(&self) -> Vec<&Said> {
        differing(&self.0)
    }

    /// The name of the first setup of the piece that states a material.
    #[must_use]
    pub fn reference(&self) -> &str {
        reference(&self.0).map_or("", |s| &s.setup)
    }

    /// The setup that a cut in `said` disagrees with.
    #[must_use]
    pub fn against(&self, said: &Said) -> Option<&Said> {
        against(&self.0, self.0.iter().position(|s| s == said)?)
    }

    /// Two materials are stated for it, and the post is held.
    #[must_use]
    pub fn is_held(&self) -> bool {
        !self.differing().is_empty()
    }

    /// The setups that state no material where another one does ([`silent`]).
    #[must_use]
    pub fn silent(&self) -> Vec<&Said> {
        silent(&self.0, true)
    }

    /// The operations that the warning is about: the cuts of the silent setups, or the cuts in what a
    /// silent setup leaves behind that has none.
    fn about(&self) -> Vec<&String> {
        let silent: Vec<&String> = self.silent().into_iter().flat_map(|s| &s.cuts).collect();
        if silent.is_empty() { self.0.iter().flat_map(|s| &s.cuts).collect() } else { silent }
    }

    /// The setups whose word an answer agrees with or changes: each one that states a material. Not one
    /// with no stock and no cut: there is no metal of it and nothing cuts, so the document says nothing there.
    #[must_use]
    pub fn stating(&self) -> Vec<&Said> {
        self.0.iter().filter(|s| s.material.is_some() && (s.block.is_some() || !s.cuts.is_empty())).collect()
    }

    /// The materials that an answer can give, the one of the reference first. For a warning that one alone.
    #[must_use]
    pub fn materials(&self) -> Vec<WorkMaterial> {
        let mut out = Vec::new();
        for m in self.stating().into_iter().filter_map(|s| s.material) {
            if !out.contains(&m) {
                out.push(m);
            }
        }
        if !self.is_held() {
            out.truncate(1);
        }
        out
    }

    /// The setups whose stock must get `material`: each one that says another one, also with no cut,
    /// so that no old word stays behind; and for a warning those that say none, the one of a block
    /// that is cut too, or the warning comes back for that one.
    #[must_use]
    pub fn to_change(&self, material: WorkMaterial) -> Vec<&Said> {
        let (stating, silent) = (self.stating(), if self.is_held() { Vec::new() } else { silent(&self.0, false) });
        self.0.iter().filter(|s| s.material != Some(material) && (stating.contains(s) || silent.contains(s))).collect()
    }

    /// Why no answer can give `material` to the piece: a setup with no stock has no place for it, and
    /// a stock that a setup beside the piece has too would change that one. `None`: one can.
    #[must_use]
    pub fn why_not(&self, material: WorkMaterial) -> Option<String> {
        let change = self.to_change(material);
        let bare: Vec<&Said> = change.iter().copied().filter(|s| s.block.is_none()).collect();
        if !bare.is_empty() {
            return Some(format!("{} {} no stock of its own to state {} on", list(&bare), verb(&bare, "has", "have"), material.label()));
        }
        let (setup, other) = change.into_iter().find_map(|s| Some((&s.setup, s.shared_with.as_ref()?)))?;
        Some(format!("the stock of {setup} is the one of {other} too, which works on another piece"))
    }

    /// The first setup that needs a stock of its own before an answer can give it a material.
    #[must_use]
    pub fn without_stock(&self) -> Option<&str> {
        let change = self.materials().into_iter().flat_map(|m| self.to_change(m));
        change.into_iter().find(|s| s.block.is_none()).map(|s| s.setup.as_str())
    }

    /// The setups that this is about: they cut in another material, or they state none.
    fn wrong(&self) -> Vec<&Said> {
        if self.is_held() { self.differing() } else { self.silent() }
    }

    /// The first setup that this is about and that can start from its own stock, as another piece.
    /// Not where one of the two pieces would still have two materials, or for a warning the warning.
    /// Then each setup that is another piece needs the pick, one after the other.
    #[must_use]
    pub fn with_own_stock(&self) -> Option<&str> {
        let agrees = |part: &[Said]| differing(part).is_empty() && (self.is_held() || silent(part, true).is_empty());
        let can = |s: &&Said| {
            let at = self.0.iter().position(|t| t == *s).filter(|at| *at > 0);
            s.block.is_some() && at.is_some_and(|at| agrees(&self.0[..at]) && agrees(&self.0[at..]))
        };
        self.wrong().into_iter().find(can).map(|s| s.setup.as_str())
    }
}
