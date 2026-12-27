//! The plate that a copy of a pattern folder stands on with the first place (#9212), and what the blocks of the other copies fill
//! past its edge (#9270).
//!
//! A copy that is as far away as the stock is wide has a block of its own, also when the pitch is that width rounded
//! ([`PITCH_STEP`], #9402). A nearer copy stands on the plate of the first place, for
//! two blocks beside each other are at least one block apart along an axis. After an earlier setup that proves nothing, and the reader
//! asks `rest::one_part` too (#9319). Past the edge of the plate a copy meets nothing, but for the block of another copy: a copy
//! between two blocks that touch stands on the two of them.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use super::copies::{V, sub};

/// Float noise of a size (mm).
const SAME: f64 = 1e-6;

/// x0, x1, y0, y1.
pub(super) type Rect = [f64; 4];

/// One plate holds the first place and the copy at `at`.
#[derive(Clone)]
pub(super) struct Plate {
    at: V,
    block: Rect,
    /// Where stock can stand as this copy sees it: its part of the plate of the first place, and the blocks beside it.
    parts: Vec<Rect>,
    bottom: f64,
}

/// A pitch that is short of the width of the block by no more than this (mm) is that width, rounded (#9402): 1.5748 in for 40 mm. It is
/// half a thousandth of an inch, the most that a width loses when it is typed with three decimals. Two blocks are then the likely
/// meaning, and they stand beside each other. One number for each reader that asks for one block.
pub(crate) const PITCH_STEP: f64 = 0.0127 + SAME;

/// How much shorter than the block the shift is, along the axis where that is less.
fn short_by(at: V, block: Rect) -> f64 {
    (block[1] - block[0] - at[0].abs()).min(block[3] - block[2] - at[1].abs())
}

/// The shift is shorter than the block along each axis, and by more than a rounding step.
pub(super) fn in_one_block(at: V, block: Rect) -> bool {
    short_by(at, block) > PITCH_STEP
}

/// For a stamp: can [`PITCH_STEP`] change what a reader says of the shift? In the frame of a tilted tool a step along an axis can be
/// the square root of 3 times as long here. The height is not asked, so a shift along Z always can.
pub(super) fn a_step_short(at: V, block: Rect) -> bool {
    let short = short_by(at, block);
    at[2] != 0.0 || short > 1e-9 && short <= 1.75 * PITCH_STEP
}

/// The part of `block` that `block` moved by `v` fills.
fn met(block: Rect, v: V) -> Option<Rect> {
    let [x0, x1, y0, y1] = block;
    let m = [x0.max(x0 + v[0]), x1.min(x1 + v[0]), y0.max(y0 + v[1]), y1.min(y1 + v[1])];
    (m[1] - m[0] > SAME && m[3] - m[2] > SAME).then_some(m)
}

fn holds(a: Rect, b: Rect) -> bool {
    a[0] <= b[0] && a[1] >= b[1] && a[2] <= b[2] && a[3] >= b[3]
}

impl Plate {
    /// The plate of the copy at `at`; none for a copy that can have a block of its own. `others`: the places of the program so far
    /// that have a block of their own.
    pub(super) fn of(at: V, others: &[V], block: Rect, bottom: f64) -> Option<Self> {
        // The first place is at `-at` as this copy sees it.
        let mut parts = vec![met(block, sub([0.0; 3], at)).filter(|_| in_one_block(at, block))?];
        for r in others.iter().filter_map(|c| met(block, sub(*c, at))) {
            if !parts.iter().any(|b| holds(*b, r)) {
                parts.push(r);
            }
        }
        Some(Self { at, block, parts, bottom })
    }

    pub(super) fn parts(&self) -> &[Rect] {
        &self.parts
    }

    /// The box round all of [`Self::parts`].
    pub(super) fn bounds(&self) -> (f64, f64, f64, f64) {
        let none = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
        let [x0, x1, y0, y1] = self.parts.iter().fold(none, |b, p| [b[0].min(p[0]), b[1].max(p[1]), b[2].min(p[2]), b[3].max(p[3])]);
        (x0, x1, y0, y1)
    }

    /// Its numbers, for a key.
    pub(super) fn numbers(&self) -> impl Iterator<Item = f64> {
        self.at.into_iter().chain(self.block).chain([self.bottom, self.parts.len() as f64]).chain(self.parts.iter().flatten().copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: Rect = [-50.0, 50.0, -20.0, 20.0];

    fn plate(at: f64, others: &[f64]) -> Option<Plate> {
        let others: Vec<V> = others.iter().map(|y| [0.0, *y, 0.0]).collect();
        Plate::of([0.0, at, 0.0], &others, BLOCK, 0.0)
    }

    #[test]
    fn a_copy_sees_the_first_plate_and_each_block_that_reaches_it() {
        let parts = |at, others: &[f64]| plate(at, others).expect("on the plate").parts().to_vec();
        assert_eq!(parts(-20.0, &[]), [[-50.0, 50.0, 0.0, 20.0]], "one plate: air past its edge");
        assert_eq!(parts(-20.0, &[-40.0]), [[-50.0, 50.0, 0.0, 20.0], [-50.0, 50.0, -20.0, 0.0]], "two blocks that touch");
        assert_eq!(parts(-30.0, &[-60.0]), [[-50.0, 50.0, 10.0, 20.0], [-50.0, 50.0, -20.0, -10.0]], "20 mm of air between them");
        assert_eq!(parts(0.0, &[-40.0]), [BLOCK], "the first place sees its own block");
        assert!(plate(-40.0, &[-40.0]).is_none(), "a block of its own");
    }

    #[test]
    fn a_pitch_a_rounding_step_under_the_width_is_two_blocks() {
        for (pitch, one, asked) in [
            (40.0, false, false),
            (40.0 - 1e-7, false, true),
            (1.574_803 * 25.4, false, true),
            (1.5748 * 25.4, false, true),
            (40.0 - 0.0127, false, true),
            (40.0 - 0.0128, true, true),
            (39.9, true, false),
            (20.0, true, false),
            (40.1, false, false),
        ] {
            assert_eq!(in_one_block([0.0, -pitch, 0.0], BLOCK), one, "{pitch}");
            assert_eq!(plate(-pitch, &[]).is_some(), one, "{pitch}");
            assert_eq!(a_step_short([0.0, -pitch, 0.0], BLOCK), asked, "{pitch}");
        }
        let x = 100.0 - 0.005;
        assert!(!in_one_block([x, 0.0, 0.0], BLOCK) && a_step_short([x, 0.0, 0.0], BLOCK), "along X");
        assert!(!a_step_short([x, 50.0, 0.0], BLOCK), "clear along Y");
        assert!(a_step_short([0.0, 0.0, 5.0], BLOCK), "along Z");
    }

    #[test]
    fn the_box_round_the_parts_holds_the_block_beside() {
        assert_eq!(plate(-20.0, &[-40.0]).expect("plate").bounds(), (-50.0, 50.0, -20.0, 20.0));
        assert_eq!(plate(-20.0, &[]).expect("plate").bounds(), (-50.0, 50.0, 0.0, 20.0));
    }

    #[test]
    fn a_block_beside_is_in_the_key() {
        let key = |others: &[f64]| plate(-20.0, others).expect("plate").numbers().collect::<Vec<_>>();
        assert_ne!(key(&[]), key(&[-40.0]));
    }
}
