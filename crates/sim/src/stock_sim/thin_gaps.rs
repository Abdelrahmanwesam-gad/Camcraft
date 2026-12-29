//! Sub-cell thin-wall gap detection over a copy lattice (#9539).
//!
//! [`DeclaredGaps`] samples only at column centres, so a wall narrower than one
//! cell can fall strictly between centres and vanish. This helper clips each
//! non-vertical facet of `solid` to every overlapping cell of `lattice` and
//! checks interior points of that clipped piece against Copy 1 (`first` less
//! any `first_cut` cuts), avoiding both missed thin walls and false overhang on
//! shared vertical boundaries.
//!
//! Provenance: our own design; 2D convex polygon clipping against axis-aligned
//! half-planes is Sutherland and Hodgman (1974), public computational geometry.
//! No vendor material consulted.

use crate::geo2d::Point2;
use crate::geometry::Triangle;

use super::dexel::Dexel;

/// Plane height of `t` at `(x, y)` if `(x, y)` lies on `t`'s XY projection.
fn tri_z_at(t: &Triangle, x: f64, y: f64) -> Option<f64> {
    let det = (t.b.x - t.a.x) * (t.c.y - t.a.y) - (t.b.y - t.a.y) * (t.c.x - t.a.x);
    if det.abs() <= 1e-12 {
        return None;
    }
    let u = ((x - t.a.x) * (t.c.y - t.a.y) - (y - t.a.y) * (t.c.x - t.a.x)) / det;
    let v = ((t.b.x - t.a.x) * (y - t.a.y) - (t.b.y - t.a.y) * (x - t.a.x)) / det;
    let w = 1.0 - u - v;
    (u >= -1e-9 && v >= -1e-9 && w >= -1e-9).then_some(w * t.a.z + u * t.b.z + v * t.c.z)
}

/// Clips `t` in XY against one cell rectangle `[x0, y0, x1, y1]`.
fn clip_tri_cell(t: &Triangle, [x0, y0, x1, y1]: [f64; 4]) -> ([[f64; 2]; 8], usize) {
    let mut buf = [[t.a.x, t.a.y], [t.b.x, t.b.y], [t.c.x, t.c.y], [0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]];
    let mut len = 3usize;
    for (axis, bound, sign) in [(0usize, x0, 1.0f64), (0, x1, -1.0), (1, y0, 1.0), (1, y1, -1.0)] {
        let mut next = [[0.0; 2]; 8];
        let mut n = 0usize;
        for i in 0..len {
            let (p, q) = (buf[i], buf[(i + 1) % len]);
            let (dp, dq) = ((p[axis] - bound) * sign, (q[axis] - bound) * sign);
            if dp >= 0.0 {
                next[n] = p;
                n += 1;
            }
            if (dp >= 0.0) != (dq >= 0.0) {
                let f = dp / (dp - dq);
                next[n] = [p[0] + f * (q[0] - p[0]), p[1] + f * (q[1] - p[1])];
                n += 1;
            }
        }
        (buf, len) = (next, n);
        if len < 3 {
            break;
        }
    }
    (buf, len)
}

/// Raises each column in `tops` where a facet of `solid` inside that cell stands
/// strictly higher than `first` (capped by `first_cut` where Copy 1 cuts lowered
/// it below its initial height `init`). Returns `true` if any column rose.
///
/// # Errors
/// Propagates cancellation from `go`.
pub fn thin_gaps_onto(
    tops: &mut [f64],
    lattice: &Dexel,
    solid: &[Triangle],
    first: &[Triangle],
    first_cut: Option<&(Dexel, f64)>,
    tol: f64,
    go: impl Fn() -> Result<(), String>,
) -> Result<bool, String> {
    let (x0, y0, cell, nx, ny) = (lattice.x0, lattice.y0, lattice.cell, lattice.nx, lattice.ny);
    if tops.len() != nx * ny || nx == 0 || ny == 0 {
        return Ok(false);
    }
    let (lx1, ly1) = (x0 + nx as f64 * cell, y0 + ny as f64 * cell);
    let xy_box = |t: &Triangle| {
        [
            t.a.x.min(t.b.x).min(t.c.x),
            t.a.x.max(t.b.x).max(t.c.x),
            t.a.y.min(t.b.y).min(t.c.y),
            t.a.y.max(t.b.y).max(t.c.y),
        ]
    };
    let cell_span = |lo: f64, hi: f64, o: f64, n: usize| {
        let i0 = ((lo - o) / cell).floor().clamp(0.0, n as f64 - 1.0) as usize;
        let i1 = ((hi - o) / cell).floor().clamp(0.0, n as f64 - 1.0) as usize;
        i0..=i1
    };
    let mut first_near: Vec<(&Triangle, [f64; 4])> = Vec::new();
    let mut cell_first: Vec<Vec<u32>> = vec![Vec::new(); nx * ny];
    for (idx, t) in first.iter().enumerate() {
        if idx & 255 == 0 {
            go()?;
        }
        let det = (t.b.x - t.a.x) * (t.c.y - t.a.y) - (t.b.y - t.a.y) * (t.c.x - t.a.x);
        if det.abs() <= 1e-12 {
            continue;
        }
        let b = xy_box(t);
        if !b.iter().all(|v| v.is_finite()) || b[1] < x0 - 1e-9 || b[0] > lx1 + 1e-9 || b[3] < y0 - 1e-9 || b[2] > ly1 + 1e-9 {
            continue;
        }
        let fi = first_near.len() as u32;
        first_near.push((t, b));
        let xs = cell_span(b[0] - 1e-9, b[1] + 1e-9, x0, nx);
        for iy in cell_span(b[2] - 1e-9, b[3] + 1e-9, y0, ny) {
            for ix in xs.clone() {
                cell_first[ix + iy * nx].push(fi);
            }
        }
    }
    let roof_at = |k: usize, x: f64, y: f64| {
        let mut best = cell_first[k]
            .iter()
            .map(|&fi| first_near[fi as usize])
            .filter(|(_, [a, b, c, d])| x >= *a - 1e-9 && x <= *b + 1e-9 && y >= *c - 1e-9 && y <= *d + 1e-9)
            .filter_map(|(f, _)| tri_z_at(f, x, y))
            .fold(f64::NEG_INFINITY, f64::max);
        if let Some((fc, init)) = first_cut
            && let Some(fk) = fc.col(Point2::new(x, y))
            && fc.top_at(fk) < *init - tol
        {
            best = best.min(fc.top_at(fk));
        }
        best
    };
    let mut raised = false;
    for (idx, t) in solid.iter().enumerate() {
        if idx & 255 == 0 {
            go()?;
        }
        let det = (t.b.x - t.a.x) * (t.c.y - t.a.y) - (t.b.y - t.a.y) * (t.c.x - t.a.x);
        if det.abs() <= 1e-12 {
            continue;
        }
        let [tx0, tx1, ty0, ty1] = xy_box(t);
        if ![tx0, tx1, ty0, ty1].iter().all(|v| v.is_finite()) || tx1 < x0 || tx0 > lx1 || ty1 < y0 || ty0 > ly1 {
            continue;
        }
        let top_t = t.a.z.max(t.b.z).max(t.c.z);
        let xs = cell_span(tx0, tx1, x0, nx);
        for iy in cell_span(ty0, ty1, y0, ny) {
            for ix in xs.clone() {
                let k = ix + iy * nx;
                if tops[k] >= top_t - tol {
                    continue;
                }
                let cell_box = [x0 + ix as f64 * cell, y0 + iy as f64 * cell, x0 + (ix + 1) as f64 * cell, y0 + (iy + 1) as f64 * cell];
                let (poly, len) = clip_tri_cell(t, cell_box);
                if len < 3 {
                    continue;
                }
                let area2: f64 = (0..len).map(|i| poly[i][0] * poly[(i + 1) % len][1] - poly[(i + 1) % len][0] * poly[i][1]).sum();
                if area2.abs() <= 1e-12 {
                    continue;
                }
                let cx = poly[..len].iter().map(|p| p[0]).sum::<f64>() / len as f64;
                let cy = poly[..len].iter().map(|p| p[1]).sum::<f64>() / len as f64;
                for [sx, sy] in std::iter::once([cx, cy]).chain(poly[..len].iter().map(|p| [0.5 * (cx + p[0]), 0.5 * (cy + p[1])])) {
                    if let Some(sz) = tri_z_at(t, sx, sy)
                        && sz > roof_at(k, sx, sy) + tol
                        && sz > tops[k]
                    {
                        tops[k] = sz;
                        raised = true;
                    }
                }
            }
        }
    }
    Ok(raised)
}

#[cfg(test)]
#[path = "thin_gaps_tests.rs"]
mod tests;
