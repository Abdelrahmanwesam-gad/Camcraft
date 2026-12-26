//! #9293: the bodies of a mesh that have each facet in both directions - our own design notes (a facet and its copy the other way round face no side), no vendor material consulted.
//!
//! Some files have each wall two times, one time for each side. Such a facet does
//! not say where the material is: in each count that reads its direction, the two
//! cancel. The number of its walls between a place and the outside still tells.
//!
//! - **A sheet** is a facet with its copy the other way round. One of the two is kept.
//! - **Sheets that share an edge are one body.** Two bodies that overlap are read
//!   one by one, so their walls are not added.
//! - **The face where two closed bodies touch is no such body.** It is a sheet
//!   too, but facets that have no copy meet it at its edges.

use std::collections::{HashMap, HashSet};

use super::declared_shells::{Corner, corner, root};
use crate::geometry::Triangle;

/// The three corners of a facet from its lowest one on, and if the other two are
/// in ascending order. A facet and its copy the other way round differ in the
/// second part only.
fn key(f: &Triangle) -> ([Corner; 3], bool) {
    let mut c = [f.a, f.b, f.c].map(corner);
    let least = (0..3).min_by_key(|i| c[*i]).unwrap_or(0);
    c.rotate_left(least);
    let ascends = c[1] < c[2];
    if !ascends {
        c.swap(1, 2);
    }
    (c, ascends)
}

/// For each of `facets`: is its copy the other way round in the mesh too?
pub(super) fn has_copy(facets: &[Triangle]) -> Vec<bool> {
    let keys: Vec<([Corner; 3], bool)> = facets.iter().map(key).collect();
    let all: HashSet<&([Corner; 3], bool)> = keys.iter().collect();
    keys.iter().map(|(c, way)| all.contains(&(*c, !way))).collect()
}

/// The bodies of `facets` that have each facet in both directions, with one facet
/// of each two.
pub(super) fn sheets(facets: &[Triangle]) -> Vec<Vec<Triangle>> {
    let paired = has_copy(facets);
    if !paired.contains(&true) {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let kept: Vec<Triangle> = facets.iter().zip(&paired).filter(|(f, p)| **p && seen.insert(key(f).0)).map(|(f, _)| *f).collect();
    let edges = |f: &Triangle| {
        let [a, b, c] = [f.a, f.b, f.c].map(corner);
        [(a, b), (b, c), (c, a)].map(|(p, q)| (p.min(q), p.max(q)))
    };
    let single: HashSet<(Corner, Corner)> = facets.iter().zip(&paired).filter(|(_, p)| !**p).flat_map(|(f, _)| edges(f)).collect();
    let mut up: Vec<usize> = (0..kept.len()).collect();
    let mut on: HashMap<(Corner, Corner), usize> = HashMap::new();
    for (i, f) in kept.iter().enumerate() {
        for e in edges(f) {
            let (a, b) = (root(&mut up, i), *on.entry(e).or_insert(i));
            let b = root(&mut up, b);
            up[a] = b;
        }
    }
    let mut bodies: HashMap<usize, (Vec<Triangle>, bool)> = HashMap::new();
    for (i, f) in kept.iter().enumerate() {
        let body = bodies.entry(root(&mut up, i)).or_insert_with(|| (Vec::new(), true));
        body.0.push(*f);
        body.1 &= !edges(f).iter().any(|e| single.contains(e));
    }
    bodies.into_values().filter(|(_, alone)| *alone).map(|(body, _)| body).collect()
}
