//! #10010: the chain of setups of `behind_clip_chains`, as a job by the commands of the user, and the metal
//! that comes into its last setup.
//! Provenance: our own tests.

use super::super::*;
use camcraft_app::commands::{CreatePatternFolder, SetPatternInstanceEnabled};
use camcraft_app::schema::{PatternKind, PatternOrder};

pub(super) const LAST: &str = "Last";
/// The part, in each hold: a turn is round its middle.
const LOW: f64 = 3.0;
pub(super) const HIGH: f64 = 18.0;

pub(super) struct Dice(pub(super) u64);

impl Dice {
    pub(super) fn roll(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }

    pub(super) fn one_in(&mut self, n: u64) -> bool {
        self.roll(n) == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Does {
    Nothing,
    /// A face, so many mm off.
    Cuts(f64),
    /// The same, and off.
    Off(f64),
    Probes,
    /// A face at the other copies of its folder only.
    Beside(f64),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Link {
    pub(super) does: Does,
    /// The source that somebody picked: own (`true`), or what is left.
    pub(super) picked: Option<bool>,
    pub(super) turned: bool,
    /// The height of a block that is set by hand.
    pub(super) block: Option<f64>,
    pub(super) other_machine: bool,
}

impl Link {
    /// One letter for each thing that it is.
    pub(super) fn kind(&self) -> String {
        let does = match self.does {
            Does::Nothing => "empty",
            Does::Cuts(_) => "cut",
            Does::Off(_) => "off",
            Does::Probes => "probe",
            Does::Beside(_) => "copies",
        };
        let block = self.block.map(|b| if b > 29.0 { " higher" } else if b < 29.0 { " lower" } else { " equal" });
        let says = [
            block,
            self.turned.then_some(" turned"),
            self.picked.map(|own| if own { " picked" } else { " takes" }),
            self.other_machine.then_some(" machine"),
        ];
        does.chars().chain(says.into_iter().flatten().flat_map(str::chars)).collect()
    }
}

pub(super) fn link(d: &mut Dice, first: bool) -> Link {
    #[allow(clippy::cast_precision_loss)]
    let deep = if first { (1 + d.roll(10)) as f64 } else { (1 + d.roll(3)) as f64 };
    let does = match d.roll(if first { 5 } else { 9 }) {
        0..=3 => Does::Cuts(deep),
        4 if first => Does::Nothing,
        4 => Does::Off(deep),
        5 => Does::Probes,
        6 => Does::Beside(deep),
        _ => Does::Nothing,
    };
    let block = d.one_in(3).then(|| [29.0, 35.0, 24.0, 31.0][usize::try_from(d.roll(4)).unwrap_or(0)]);
    if first {
        return Link { does, picked: None, turned: false, block: None, other_machine: false };
    }
    let picked = match d.roll(8) {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    };
    Link { does, picked, turned: d.one_in(4), block, other_machine: d.one_in(12) }
}

/// A block, its place, and the cuts: (setup, top before it, bottom).
pub(super) struct Made {
    pub(super) w: World,
    pub(super) h: History,
    pub(super) cuts: Vec<(usize, f64)>,
    over: Vec<bool>,
}

fn setup_name(i: usize, n: usize) -> String {
    if i + 1 == n { LAST.into() } else { format!("Setup{}", i + 1) }
}

fn top(w: &World, setup: &str) -> Option<f64> {
    setup_stock::incoming(w, setup).ok().map(|b| b.max[2]).or_else(|| setup_stock::effective_stock_aabb(w, Some(setup)).map(|b| b.max.z))
}

/// A face of the whole stock down to `z`.
fn face_op(m: &mut Made, op_name: &str, z: f64) -> bool {
    let mut p = face(z);
    if let OpParams::Face { clearance_z, .. } = &mut p {
        *clearance_z = Height::fixed(80.0);
    }
    let Ok(made) = CreateOperation::new(&m.w, op_name, TOOL, SrcRef::Stock, p) else { return false };
    m.h.execute(&m.w, made);
    GenerateOperation::new(&m.w, op_name).map(|g| m.h.execute(&m.w, g)).is_ok()
}

fn base() -> Made {
    let (w, mut h) = (new_world(), History::default());
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -24.0, LOW), Point3::new(30.0, 24.0, HIGH))));
    h.execute(&w, SetStock::new(&w, RAW, Location::default()).expect("stock"));
    for name in [TOOL, "PRB-0400", "DR-0400"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
        h.execute(&w, AddTool::new(&w, name, tool).expect("tool"));
    }
    Made { w, h, cuts: Vec::new(), over: Vec::new() }
}

/// The setups with their blocks, holds, machines and sources. The last one takes the part over.
fn setups(chain: &[Link]) -> Option<Made> {
    let mut m = base();
    let n = chain.len();
    let mut over = false;
    for i in 0..n {
        let (name, before) = (setup_name(i, n), i.checked_sub(1).map(|b| setup_name(b, n)));
        m.h.execute(&m.w, CreateSetup::new(&m.w, Some(&name), before.as_deref()).expect("setup"));
    }
    for (i, l) in chain.iter().enumerate() {
        let name = setup_name(i, n);
        over ^= l.turned;
        m.over.push(over);
        if over {
            m.h.execute(&m.w, AlignPartToSetup::preset(&m.w, &name, AlignPreset::FlipX).expect("turn"));
        }
        if let Some(dz) = l.block {
            activate(&m.w, &mut m.h, &name);
            m.h.execute(&m.w, SetStock::new(&m.w, StockShape::Box { dx: 64.0, dy: 53.72, dz }, Location::default()).expect("block"));
        }
        if l.other_machine {
            m.h.execute(&m.w, SetSetupMachine::builtin(&m.w, &name, "Tormach 770M").expect("machine"));
        }
        if let Some(own) = l.picked {
            pick(&m.w, &mut m.h, &name, if own { StockSource::Own } else { StockSource::FromPrevious }).then_some(())?;
        }
    }
    Some(m)
}

/// What each setup does. `None`: a cut with no path, so there is no job.
pub(super) fn job(chain: &[Link]) -> Option<Made> {
    let (mut m, n) = (setups(chain)?, chain.len());
    for (i, l) in chain.iter().enumerate() {
        let (name, op_name) = (setup_name(i, n), format!("Op{}", i + 1));
        activate(&m.w, &mut m.h, &name);
        match l.does {
            Does::Nothing => {}
            Does::Cuts(d) | Does::Off(d) | Does::Beside(d) => {
                let z = top(&m.w, &name)? - d;
                if !face_op(&mut m, &op_name, z) {
                    return None;
                }
                match l.does {
                    Does::Off(_) => m.h.execute(&m.w, EditOperationParams::with_suppressed(&m.w, &op_name, true).ok()?),
                    Does::Beside(_) => {
                        let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 200.0 };
                        let folder = CreatePatternFolder::new(&m.w, &row, PatternOrder::ByTool, &[op_name]).ok()?;
                        let key = folder.name().to_owned();
                        m.h.execute(&m.w, folder);
                        m.h.execute(&m.w, SetPatternInstanceEnabled::new(&m.w, &key, 1, false).ok()?);
                        let path = GenerateOperation::new(&m.w, &format!("Op{}", i + 1)).ok()?;
                        m.h.execute(&m.w, path);
                    }
                    _ => m.cuts.push((i, z)),
                }
            }
            Does::Probes => {
                let mut p = KindInfo::ALL.iter().position(|k| k.label == "Probe").map(seed_params)?;
                let OpParams::Probe { target, clearance_z, .. } = &mut p else { return None };
                (*target, *clearance_z) = ([0.0, 0.0, top(&m.w, &name)?], Height::fixed(80.0));
                m.h.execute(&m.w, CreateOperation::new(&m.w, &op_name, "PRB-0400", SrcRef::Stock, p).ok()?);
                let path = GenerateOperation::new(&m.w, &op_name).ok()?;
                m.h.execute(&m.w, path);
            }
        }
    }
    // A folder changes the stamps of the operations before it.
    for (op_name, _) in camcraft_app::setup::operation_order(&m.w) {
        if let Ok(path) = GenerateOperation::new(&m.w, &op_name) {
            m.h.execute(&m.w, path);
        }
    }
    Some(m)
}

/// The metal in the last setup: (lowest Z, highest Z, volume). A second document starts in the last setup
/// where another part lies: a picked own stock, or an own stock that is cut on another machine than the part
/// before it. `None`: the part is brought from another machine.
pub(super) fn metal(chain: &[Link], m: &Made) -> Option<(f64, f64, f64)> {
    let n = chain.len();
    let machine = |i: usize| chain[i].other_machine;
    let carried = |i: usize| chain[i].picked.map_or(chain[i].turned, |own| !own);
    // An empty setup is no visit to its machine: the program does nothing there.
    let cuts: Vec<usize> = (0..n).filter(|i| m.cuts.iter().any(|(c, _)| c == i)).collect();
    let is_first = |i: usize| i > cuts[0] && cuts.iter().filter(|c| **c < i).all(|c| machine(*c) != machine(i));
    let begins = |i: &usize| chain[*i].picked == Some(true) || !carried(*i) && cuts.contains(i) && is_first(*i);
    let from = (1..n).rev().find(begins).unwrap_or(0);
    if cuts.iter().filter(|c| **c >= from).any(|c| machine(*c) != machine(n - 1)) {
        return None;
    }
    let block_of = |i: usize| {
        let here = camcraft_app::setup::stock_entity(&m.w, Some(&setup_name(i, n)))?;
        Some((model::stock_def_of(&m.w, &here)?, model::transform_of(&m.w, &here)?))
    };
    if m.cuts.iter().all(|(i, _)| *i < from) {
        // No cut: the block of the last setup that has its own, as it stands.
        let own = (from..n).rev().find(|i| *i == from || !carried(*i))?;
        let (StockShape::Box { dx, dy, dz }, place) = block_of(own)? else { return None };
        let z = (place.pos.z, place.pos.z + dz);
        let (low, high) = if m.over[own] == m.over[n - 1] { z } else { (LOW + HIGH - z.1, LOW + HIGH - z.0) };
        return Some((low, high, dx * dy * dz));
    }
    let mut other = base();
    let (shape, place) = block_of(from)?;
    for i in from..n {
        let before = (i > from).then(|| setup_name(i - 1, n));
        other.h.execute(&other.w, CreateSetup::new(&other.w, Some(&setup_name(i, n)), before.as_deref()).ok()?);
    }
    for i in from..n {
        let name = setup_name(i, n);
        if m.over[i] {
            other.h.execute(&other.w, AlignPartToSetup::preset(&other.w, &name, AlignPreset::FlipX).ok()?);
        }
        let block = if i == from { Some((shape.clone(), place)) } else { chain[i].block.map(|dz| (StockShape::Box { dx: 64.0, dy: 53.72, dz }, Location::default())) };
        if let Some((shape, place)) = block {
            activate(&other.w, &mut other.h, &name);
            other.h.execute(&other.w, SetStock::new(&other.w, shape, place).ok()?);
        }
        if i > from && let Some(false) = chain[i].picked {
            pick(&other.w, &mut other.h, &name, StockSource::FromPrevious).then_some(())?;
        }
    }
    for (i, z) in m.cuts.iter().filter(|(i, _)| *i >= from) {
        activate(&other.w, &mut other.h, &setup_name(*i, n));
        if !face_op(&mut other, &format!("Op{}", i + 1), *z) {
            return None;
        }
    }
    let b = setup_stock::incoming(&other.w, LAST).ok()?;
    Some((b.min[2], b.max[2], b.volume))
}
