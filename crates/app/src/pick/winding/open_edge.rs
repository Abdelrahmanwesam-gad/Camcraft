//! Is a mesh closed as a whole, and where is it not? (#9328) The winding check
//! asks it of each body, and it calls an edge with more than two facets a
//! fault. Here bodies can touch, share a face or overlap: each of them is
//! closed, so the sum of them is closed too.
//!
//! The mesh is closed when each edge is used the same number of times in its
//! two directions, and two or more different facets are on it:
//!
//! - **A facet that is there two times counts one time.** Two copies of the
//!   neighbours of a gap could hide the gap.
//! - **A facet and its reverse are one facet.** A sheet with two sides uses its
//!   free edge in the two directions, but it has no solid behind it.
//!
//! Gaps and T-vertices up to the tolerance are closed first ([`healed`]).
//!
//! Provenance: the boundary of a chain of oriented facets is zero for a closed
//! surface; textbook topology (Botsch et al., "Polygon Mesh Processing", A K
//! Peters 2010, ch. 1). Our own code, no vendor material.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use super::{CACHE_CAP, content_key, healed};
use crate::geometry::{Point3, Triangle};

/// The bits of a corner. `healed` puts the corners of one place on one point.
type Key = [u64; 3];

thread_local! {
    static CACHE: RefCell<Vec<(u64, u64, Option<Point3>)>> = const { RefCell::new(Vec::new()) };
}

/// The middle of an edge where the mesh `tris` is not closed, with gaps up to
/// `tol` closed; `None` for a closed mesh. The edge with the lowest place is
/// given, so the answer does not change from run to run. Memoized by content.
#[must_use]
pub fn open_at(tris: &[Triangle], tol: f64) -> Option<Point3> {
    let key = (content_key(tris), tol.to_bits());
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(i) = cache.iter().position(|(k, t, _)| (*k, *t) == key) {
            let entry = cache.remove(i);
            cache.push(entry);
            return entry.2;
        }
        let at = read(tris, tol);
        if cache.len() >= CACHE_CAP {
            cache.remove(0);
        }
        cache.push((key.0, key.1, at));
        at
    })
}

/// The uses of an edge: the sum of its directions, one facet on it, and
/// whether a different facet is on it too.
struct Uses {
    sum: i64,
    facet: [Key; 3],
    more: bool,
}

fn read(tris: &[Triangle], tol: f64) -> Option<Point3> {
    // The weld leaves such a facet out, and nothing says what it closed.
    if let Some(bad) = tris.iter().find(|t| ![t.a, t.b, t.c].iter().all(|p| p.is_finite())) {
        return Some(bad.a);
    }
    let facets = healed(tris, tol).facets;
    if facets.is_empty() {
        return Some(tris.first().map_or(Point3::ZERO, |t| t.a));
    }
    let mut seen: HashSet<[Key; 3]> = HashSet::new();
    let mut edges: HashMap<(Key, Key), Uses> = HashMap::new();
    for t in &facets {
        let [a, b, c] = [t.a, t.b, t.c].map(key);
        // The same facet can start at each of its corners.
        let turned = [[a, b, c], [b, c, a], [c, a, b]].into_iter().min().unwrap_or([a, b, c]);
        if !seen.insert(turned) {
            continue;
        }
        let mut sides = [a, b, c];
        sides.sort_unstable();
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let e = edges.entry((p.min(q), p.max(q))).or_insert(Uses { sum: 0, facet: sides, more: false });
            e.sum = e.sum.saturating_add(if p < q { 1 } else { -1 });
            e.more |= e.facet != sides;
        }
    }
    let mid = |(p, q): &(Key, Key)| {
        let half = |i: usize| (f64::from_bits(p[i]) + f64::from_bits(q[i])) * 0.5;
        Point3::new(half(0), half(1), half(2))
    };
    let order = |a: &Point3, b: &Point3| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)).then(a.z.total_cmp(&b.z));
    edges.iter().filter(|(_, e)| e.sum != 0 || !e.more).map(|(k, _)| mid(k)).min_by(order)
}

/// A zero has one key: -0.0 and 0.0 are one place.
fn key(p: Point3) -> Key {
    [p.x, p.y, p.z].map(|v| (v + 0.0).to_bits())
}

#[cfg(test)]
#[path = "open_edge_tests.rs"]
mod tests;
