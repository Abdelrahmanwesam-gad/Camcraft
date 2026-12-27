//! The reading of law (d7) ([`super`], #9056, #9395) at the points of its lattice: whether the bands of a leaning rapid meet the stock that stands before it. Our own reading of a height field (textbook rasterization); no vendor material consulted.

use super::super::rapid_stack::StandingStock;
use super::super::rest::Rest;
use super::flutes::Carved;
use super::lattice::{cell_tops, Lattice, Placed, Points};
use super::{Pose, PLANE};

use std::cell::OnceCell;

use crate::cl::Toolpath;
use crate::geo2d::Point2;

/// The rapid that is read: its place in the path, and the poses of the path.
pub(super) struct Rapid<'a> {
    pub(super) path: &'a Toolpath,
    pub(super) poses: &'a [(Pose, Pose)],
    pub(super) at: usize,
}

/// Whether one of the `placed` bands meets stock that stands before `rapid`.
/// With `scrape`, stock at a point that the cut just before the rapid came
/// within [`super::SCRAPE`] of is the wall of that cut, and is not read.
pub(super) fn meets(rest: &Rest, stock: &StandingStock<'_>, rapid: &Rapid<'_>, placed: &[Placed], scrape: bool) -> bool {
    let cx = rest.cx();
    let l = match Lattice::under(placed, stock) {
        Err(()) => return true,
        Ok(None) => return false, // beside the grid of the program ahead
        Ok(Some(l)) => l,
    };
    let (mut corners, mut centres) = (Points::new(&l, 0.0, 1), Points::new(&l, 0.5, 0));
    for p in placed {
        corners.lay(p);
        centres.lay(p);
    }
    let raw = stock.solid.map(|s| cell_tops(s, &l));
    let excess = cx.model_excess.max(0.0);
    let in_stock = |q: Point2| stock.outline.map_or_else(|| rest.in_stock(q), |o| o.contains(q));
    let tol = cx.z_tol.max(0.0) + cx.gouge_tol.max(0.0);
    let carved: OnceCell<Option<Carved>> = OnceCell::new();
    // Whether `top`, the stock ahead of this path, and its cuts leave stock
    // over the band at a point. A height that is no number is stock.
    let struck = |q: Point2, (stands, high): (f64, f64), over_all: f64, top: f64| {
        if stands == f64::INFINITY {
            return false; // no band stands on this point
        }
        let low = stands - excess + cx.z_tol;
        let over = |z: f64| z.partial_cmp(&low).is_none_or(|o| o.is_gt());
        if !over(top.min(cx.stock_top_z)) || (stock.prior.is_none() && !in_stock(q)) {
            return false;
        }
        let own = rest.surface_before(q, rapid.at);
        if !over(own) {
            return false;
        }
        let plane = (over_all.min(cx.stock_top_z) / PLANE).ceil() * PLANE;
        if cx.model.is_some() && rest.part_over(q, plane, rapid.at) == Some(true) {
            return false;
        }
        let ahead = carved.get_or_init(|| Carved::before(rapid, cx, l.plan()));
        // The same tool cut and goes back, so the excess is on neither side.
        // Metal that only the excess reaches is asked at the foot of the band.
        let metal = (stands, high.min(top).min(own).max(stands));
        !ahead.as_ref().is_some_and(|c| (scrape && c.scrapes(q, metal)) || c.holds(q, metal, tol))
    };
    // NaN is stock up to the stock top.
    let top_of = |ix: usize, iy: usize| {
        let top = match (stock.prior, &raw) {
            (Some(p), _) => p.top_at(l.ix + ix, l.iy + iy),
            (None, Some(tops)) => tops.get(iy * l.nx + ix).copied().unwrap_or(f64::NAN),
            (None, None) => cx.stock_top_z,
        };
        if top.is_nan() { f64::INFINITY } else { top }
    };
    // The lowest point of each band, exactly.
    let rim = placed.iter().filter_map(|p| p.lowest().map(|low| (p, low))).any(|(p, low)| {
        let (ix, iy) = (((low.x - l.x0) / l.cell).floor(), ((low.y - l.y0) / l.cell).floor());
        if !(ix >= 0.0 && iy >= 0.0 && ix < l.nx as f64 && iy < l.ny as f64) {
            return false; // beside the grid of the program ahead
        }
        struck(Point2::new(low.x, low.y), (low.z, p.high_over(low)), p.top(), top_of(ix as usize, iy as usize))
    });
    let of = |p: &Points, ix: usize, iy: usize, top: f64| {
        if top == f64::NEG_INFINITY {
            return false; // no stock in the cells about it
        }
        let span = p.span.get(iy * p.nx + ix).copied().unwrap_or((f64::NAN, f64::NAN));
        struck(p.at(ix, iy), span, span.1, top)
    };
    // A corner is read one time, under the highest of the cells about it.
    let about = |ix: usize, iy: usize| {
        let cells = [(ix, iy), (ix + 1, iy), (ix, iy + 1), (ix + 1, iy + 1)];
        let on = cells.into_iter().filter(|&(x, y)| x >= 1 && y >= 1 && x <= l.nx && y <= l.ny);
        on.map(|(x, y)| top_of(x - 1, y - 1)).fold(f64::NEG_INFINITY, f64::max)
    };
    rim || (0..l.ny).any(|iy| (0..l.nx).any(|ix| of(&centres, ix, iy, top_of(ix, iy))))
        || (0..=l.ny).any(|iy| (0..=l.nx).any(|ix| of(&corners, ix, iy, about(ix, iy))))
}
