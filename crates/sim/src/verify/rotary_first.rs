//! The first turn of a rotary operation (#9914): from the upright tool over
//! the start to the first pose of the path.
//!
//! The path has no record of that turn. [`super::rotary::rotary_hits`] and
//! [`super::rotary_turn`] start the first move on its own pose. A post that
//! writes the pose under tool centre point control goes to the target X/Y at
//! the clearance height with the rotaries at zero. Then one rapid takes Z
//! down and turns the rotaries. With a first pose near B180 the tool goes
//! through the bar on that rapid.
//!
//! X and Y stand still. The control moves Z, A and B in proportion, or each
//! at its own rapid rate, and then the first one that is there waits
//! ([`turn_ways`]). Each way is read on the uncut field of the rotary law:
//! nothing is cut before the first rapid.
//!
//! Provenance: the rapid of ISO 6983 (G00: the path between the ends is not
//! stated by the standard, each axis can go at its own rate), and Rodrigues'
//! rotation formula, over the field of [`super::rotary_field`] (sources cited
//! there). Our own design.

use crate::cl::tilt_chain::chain_axis;
use crate::geometry::{Point3, Triangle};

use super::probe::{Atom, Cutter};
use super::rotary::{lerp, pose, RotaryAxis, RotaryLaw, MAX_SAMPLES};
use super::rotary_field::Field;
use super::rotary_geom::{add_s, cross, dot, p3, shapes, sub, unit, V3};

/// The largest turn between two samples, degrees (the letters' law too).
const TURN_STEP: f64 = 2.0;
/// The largest way of the far end of the tool between two samples, mm.
const SWING_STEP: f64 = 1.0;
/// A travel smaller than this is none.
const STILL: f64 = 1e-9;

/// The fractions 0..1 of the travels of Z, A and B at each stop of one way.
pub type TurnWay = Vec<[f64; 3]>;

/// The first rapid of an operation, X and Y at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirstTurn {
    /// The target of the rapid: the tip at the first pose.
    pub to: Point3,
    /// The height that the rapid starts at, over the target X/Y.
    pub from_z: f64,
    /// The joints [A, B] of the first pose, degrees. The start is A0 B0.
    pub joints: [f64; 2],
    /// A is the outer factor of the chain. Else B is, and the letters of the
    /// pose law are the joints.
    pub a_outer: bool,
}

impl FirstTurn {
    /// The tool axis with the rotaries at the fractions `a` and `b`.
    fn axis(&self, a: f64, b: f64) -> V3 {
        let j = [self.joints[0] * a, self.joints[1] * b, 0.0];
        if self.a_outer { chain_axis([j[0], j[1]]) } else { pose(j, j, 0.0) }
    }

    fn finite(&self) -> bool {
        self.to.is_finite() && self.from_z.is_finite() && self.joints.iter().all(|v| v.is_finite())
    }
}

/// The ways of a turn from rest to rest. `travel` is the way of Z (mm), A and
/// B (degrees); `rates` are their rapid rates per minute, where the machine
/// states them. In proportion comes first. With each rate known, the second
/// way is each axis at its own rate. If not, the two ends are read: Z before
/// the rotaries, and the rotaries before Z.
#[must_use]
pub fn turn_ways(travel: [f64; 3], rates: [Option<f64>; 3]) -> Vec<TurnWay> {
    const DONE: [f64; 3] = [1.0; 3];
    let mut out = vec![vec![DONE]];
    let mut times = [0.0; 3];
    for k in 0..3 {
        if travel[k].abs() < STILL {
            continue; // an axis that stands still needs no rate
        }
        match rates[k].filter(|r| r.is_finite() && *r > 0.0) {
            Some(r) => times[k] = travel[k].abs() / r,
            None => {
                out.extend([vec![[1.0, 0.0, 0.0], DONE], vec![[0.0, 1.0, 1.0], DONE]]);
                return out;
            }
        }
    }
    let mut ends = times;
    ends.sort_by(f64::total_cmp);
    let stops = ends.iter().filter(|t| **t > 0.0).map(|t| times.map(|own| if own <= *t { 1.0 } else { t / own }));
    out.push(stops.collect());
    out
}

/// The work of one operation before its first cut, and the tool that comes.
pub struct FirstTurnLaw {
    field: Field,
    /// The line of the work.
    origin: V3,
    dir: V3,
    atoms: Vec<Atom>,
    pilot: f64,
    reach: f64,
    law: RotaryLaw,
}

impl FirstTurnLaw {
    /// Whether each way of `turn` stays outside the cylinder that holds all
    /// the work: the cheap door before a field is built.
    /// `None`: this cannot be read.
    #[must_use]
    pub fn stays_out(turn: &FirstTurn, ways: &[TurnWay], ax: &RotaryAxis, stock: Option<&[Triangle]>, part: &[Triangle], cutter: &Cutter, law: &RotaryLaw) -> Option<bool> {
        let (atoms, dir, origin) = (cutter.atoms(), unit(ax.dir)?, p3(ax.origin));
        if atoms.is_empty() || !turn.finite() || !(law.step.is_finite() && law.step > 0.0) {
            return None;
        }
        let from_line = |p: V3| {
            let w = sub(p, origin);
            let off = add_s(w, dir, -dot(w, dir));
            dot(off, off).sqrt()
        };
        let mut round = 0.0f64;
        for q in stock.unwrap_or(&[]).iter().chain(part).flat_map(|t| [t.a, t.b, t.c]) {
            let r = from_line(p3(q));
            if !r.is_finite() {
                return None;
            }
            round = round.max(r);
        }
        let (reach, pilot) = (reach_of(&atoms), cutter.pilot_band());
        Some(samples(turn, ways, reach, law.step).iter().all(|&(tip, axis)| {
            shapes(&atoms, tip, axis, 0.0, pilot).iter().all(|(s, ..)| {
                let (a, b, r) = s.ends();
                // The nearest point of the piece's middle line to the axis.
                let (wa, wb) = (sub(a, origin), sub(b, origin));
                let (pa, pb) = (add_s(wa, dir, -dot(wa, dir)), add_s(wb, dir, -dot(wb, dir)));
                let d = sub(pb, pa);
                let t = if dot(d, d) > 1e-18 { (-dot(pa, d) / dot(d, d)).clamp(0.0, 1.0) } else { 0.0 };
                let near = add_s(pa, d, t);
                dot(near, near).sqrt() - r > round
            })
        }))
    }

    /// The uncut field of the work.
    ///
    /// # Errors
    /// The work or the tool cannot be read: the caller refuses, never passes.
    pub fn new(ax: &RotaryAxis, stock: Option<&[Triangle]>, part: &[Triangle], cutter: &Cutter, law: &RotaryLaw) -> Result<Self, &'static str> {
        const NO_WORK: &str = "the work about its axis cannot be read";
        let atoms = cutter.atoms();
        if atoms.is_empty() || !(law.step.is_finite() && law.step > 0.0) {
            return Err("its tool has no shape to judge");
        }
        let field = Field::build(ax, stock, None, part, law.cell).ok_or(NO_WORK)?;
        let dir = unit(ax.dir).ok_or(NO_WORK)?;
        let reach = reach_of(&atoms);
        Ok(Self { field, origin: p3(ax.origin), dir, atoms, pilot: cutter.pilot_band(), reach, law: *law })
    }

    /// What the tool goes through on `turn`, in one of `ways`: `Some(true)`
    /// for the part, `Some(false)` for the stock alone, `None` when each way
    /// is clear.
    ///
    /// # Errors
    /// The turn is not finite: the caller refuses, never passes.
    pub fn strikes(&self, turn: &FirstTurn, ways: &[TurnWay]) -> Result<Option<bool>, &'static str> {
        if !turn.finite() || ways.iter().flatten().flatten().any(|v| !v.is_finite()) {
            return Err("its first pose is not known");
        }
        let mut struck = None;
        for (tip, axis) in samples(turn, ways, self.reach, self.law.step) {
            if let Some(h) = self.field.check(&self.atoms, tip, axis, 0.0, self.pilot, self.law.rapid_allow) {
                if h.part {
                    return Ok(Some(true));
                }
                struck = Some(false);
            }
        }
        Ok(struck)
    }

    /// The tip `to` and the tool axis `axis` turned `deg` degrees about the
    /// line of the work.
    #[must_use]
    pub fn about(&self, to: Point3, axis: V3, deg: f64) -> (Point3, V3) {
        let (s, c) = deg.to_radians().sin_cos();
        let turned = |v: V3| {
            let across = add_s(v.map(|x| x * c), cross(self.dir, v), s);
            add_s(across, self.dir, dot(self.dir, v) * (1.0 - c))
        };
        let p = add_s(self.origin, turned(sub(p3(to), self.origin)), 1.0);
        (Point3::new(p[0], p[1], p[2]), turned(axis))
    }
}

fn reach_of(atoms: &[Atom]) -> f64 {
    atoms.iter().map(|a| a.z1.hypot(a.rho_peak(a.z0, a.z1))).fold(0.0, f64::max)
}

/// The tip and the tool axis at each sample of each way.
fn samples(turn: &FirstTurn, ways: &[TurnWay], reach: f64, step: f64) -> Vec<(Point3, V3)> {
    let over = Point3::new(turn.to.x, turn.to.y, turn.from_z);
    let mut out = Vec::new();
    for way in ways {
        let mut from = [0.0; 3];
        for &to in way {
            let down = ((to[0] - from[0]) * (turn.to.z - turn.from_z)).abs();
            let deg = ((to[1] - from[1]) * turn.joints[0]).abs() + ((to[2] - from[2]) * turn.joints[1]).abs();
            let n = (down / step).max(deg / TURN_STEP).max(reach * deg.to_radians() / SWING_STEP).ceil();
            let n = (n as usize).clamp(1, MAX_SAMPLES);
            out.extend((0..=n).map(|k| {
                let s = k as f64 / n as f64;
                let at = |i: usize| from[i] + (to[i] - from[i]) * s;
                (lerp(over, turn.to, at(0)), turn.axis(at(1), at(2)))
            }));
            from = to;
        }
    }
    out
}

#[cfg(test)]
#[path = "rotary_first_tests.rs"]
mod tests;
