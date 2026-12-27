//! The covering read of a body that went through a tilted turn (#9351).
//!
//! `Body::carry_tilted` reads each new column at its centre line. A face that
//! slants after the turn, or the edge between two of them, stands over that
//! reading between the centres. A law that must never see less stock than
//! there is (a rapid, a holder beside a wall) reads this one: no column is
//! lower, higher at its floor, or missing where material stands in its cell.
//! The exact read stays for all that shows, measures or holds the part.
//!
//! ## The bound
//!
//! `c` is the cell. Each point of the square lattice's plane has a column
//! centre within `r = c / sqrt 2`. Take a point `p` of the material that is
//! the corner of a cube of material with an edge of `2 r` (1.42 cells):
//!
//! - **Any turn.** The ball in that cube has its centre `r sqrt 3` from `p`,
//!   and a column line within `r` of that centre meets the ball at or over
//!   its middle. So a column within `r (1 + sqrt 3)` of `p` reads at most
//!   `r sqrt 3 = c sqrt 1.5` under it.
//! - **A small tilt `a` of a level face.** The disc of radius `r / cos a` in
//!   that face, inside its corner at `p`, covers a circle of `r` as seen from
//!   above. A column in it reads at most `r (1 + sqrt 2) tan a` under `p`. A
//!   turn about the tool axis thus raises nothing.
//!
//! In both cases that column is at most two cells from the cell of `p` along
//! each axis. So each column takes the highest top and the lowest floor of its
//! five by five block, and the smaller of the two bounds. A web thinner than
//! that cube is below the grid, as it is before the turn.
//!
//! Provenance: our own geometry (the covering radius of a square lattice and
//! the ball in a cube). No vendor material consulted.

use super::carried::CarriedStock;
use super::carry::Body;
use super::carry_exact::Frame;
use super::carry_side::CarryTurn;
use super::carry_tilt::TiltTurn;
use super::dexel::Dexel;

/// How many cells away the column of the bound can be.
const REACH: usize = 2;

/// How a body is read after a tilted turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiltRead {
    /// At the centre line of each column: what shows, measures or holds.
    Exact,
    /// Never less than the stock in the whole cell: what a law judges.
    Covering,
}

impl CarriedStock {
    /// [`CarriedStock::carry_through`], with the read that a tilted turn takes.
    /// The bodies kept from before the turns still bound a covering read, so a
    /// part that is turned back lands as tight as it was.
    ///
    /// # Errors
    /// As [`CarriedStock::carry_through`].
    pub fn carry_read(self, turn: &CarryTurn, read: TiltRead) -> Result<CarriedStock, String> {
        match (turn, self) {
            (CarryTurn::Tilted(t), CarriedStock::Column(b)) if read == TiltRead::Covering => {
                let over = b.carry_tilted(t)?.covering(cells_under(t, b.lean()))?;
                Ok(CarriedStock::Column(over.remember(b.memory_through(Frame::tilted(t), true))))
            }
            (_, stock) => stock.carry_through(turn),
        }
    }
}

/// The bound of the module law, in cells. A body that leaned before the turn
/// holds faces that are not level, so only the first bound is true for it.
fn cells_under(turn: &TiltTurn, lean: f64) -> f64 {
    let any = 1.5_f64.sqrt();
    let cos = turn.r[2][2].abs().min(1.0);
    let small = (1.0 + std::f64::consts::FRAC_1_SQRT_2) * (1.0 - cos * cos).sqrt() / cos;
    // A tilt of 90 degrees divides by zero: the bound for any turn stands.
    if lean == 0.0 && small < any { small } else { any }
}

impl Body {
    /// Each column out to its five by five block, and `cells` cells more.
    fn covering(&self, cells: f64) -> Result<Body, String> {
        let d = &self.dex;
        let (n, margin) = ([d.nx, d.ny], cells * d.cell);
        let column = |k: usize| if self.empty_at(k) { (f64::NEG_INFINITY, f64::INFINITY) } else { (d.top_at(k), self.floor_at(k)) };
        let (tops, floors): (Vec<f64>, Vec<f64>) = (0..d.nx * d.ny).map(column).unzip();
        // An infinite height (no material in the block) stays infinite.
        let top: Vec<f64> = spread(tops, n, f64::max).into_iter().map(|z| z + margin).collect();
        let floor = spread(floors, n, f64::min).into_iter().map(|z| z - margin).collect();
        let stock_z = top.iter().copied().filter(|z| z.is_finite()).fold(f64::NEG_INFINITY, f64::max);
        let stock_z = if stock_z.is_finite() { stock_z } else { 0.0 };
        Body::from_parts(Dexel::from_grid(d.x0, d.y0, d.cell, d.nx, d.ny, stock_z, top), floor, self.floor_judged())
    }
}

/// `v` with each value replaced by the `pick` of its block, one axis at a time.
fn spread(v: Vec<f64>, [nx, ny]: [usize; 2], pick: fn(f64, f64) -> f64) -> Vec<f64> {
    let along = |v: &[f64], at: usize, step: usize, n: usize, k: usize| {
        let first = k - at.min(REACH) * step;
        let count = at.min(REACH) + 1 + (n - 1 - at).min(REACH);
        (0..count).map(|i| v[first + i * step]).fold(v[k], pick)
    };
    let rows: Vec<f64> = (0..v.len()).map(|k| along(&v, k % nx, 1, nx, k)).collect();
    (0..rows.len()).map(|k| along(&rows, k / nx, nx, ny, k)).collect()
}

#[cfg(test)]
#[path = "carry_cover_tests.rs"]
mod tests;
