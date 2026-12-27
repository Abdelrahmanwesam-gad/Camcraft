//! Tests of `sheet`, also read through `open_at` (#9414). Provenance: our own
//! synthetic meshes.

use crate::geometry::{Point3, Triangle, cube};
use crate::pick::winding::open_at;

const TOL: f64 = 1e-3;

fn block(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |[x, y, z]: [f64; 3]| Point3::new(x, y, z);
    cube(p(lo), p(hi)).facets.to_vec()
}

fn turned(facets: &[Triangle]) -> Vec<Triangle> {
    facets.iter().map(|f| Triangle::new(f.a, f.c, f.b)).collect()
}

/// The middle block, seen in a mirror at X5: the same walls with other diagonals.
fn mirrored(facets: &[Triangle]) -> Vec<Triangle> {
    let m = |p: Point3| Point3::new(10.0 - p.x, p.y, p.z);
    facets.iter().map(|f| Triangle::new(m(f.a), m(f.b), m(f.c))).collect()
}

/// The block 10 x 10 x 10 at the zero point, without its top.
fn cup() -> Vec<Triangle> {
    let whole = block([0.0; 3], [10.0; 3]);
    whole.into_iter().filter(|f| [f.a, f.b, f.c].iter().any(|p| p.z != 10.0)).collect()
}

/// A closed block against each of the four sides of the cup.
fn around() -> Vec<Triangle> {
    [(-10.0, 0.0), (10.0, 0.0), (0.0, -10.0), (0.0, 10.0)]
        .iter()
        .flat_map(|(x, y)| block([*x, *y, 0.0], [x + 10.0, y + 10.0, 10.0]))
        .collect()
}

/// The mesh turned about two axes and put far off, with the corners of an STL.
fn posed(facets: &[Triangle], turn: f64) -> Vec<Triangle> {
    let (s, c) = turn.sin_cos();
    let (t, k) = (turn * 0.7).sin_cos();
    let put = |p: Point3| {
        let (x, y) = (p.x * c - p.y * s, p.x * s + p.y * c);
        let v = [x + 200.0, y * k - p.z * t - 90.0, y * t + p.z * k + 40.0].map(|v| f64::from(v as f32));
        Point3::new(v[0], v[1], v[2])
    };
    facets.iter().map(|f| Triangle::new(put(f.a), put(f.b), put(f.c))).collect()
}

#[test]
fn a_sheet_between_closed_blocks_is_open() {
    let two_sides = [cup(), turned(&cup())].concat();
    let table = block([-30.0, -30.0, -20.0], [30.0, 30.0, -9.0]);
    for (what, facets) in [
        ("two sides", [around(), two_sides.clone()].concat()),
        ("two sides, other diagonals inside", [around(), cup(), mirrored(&cup())].concat()),
        ("two sides, two times", [around(), two_sides.clone(), two_sides.clone()].concat()),
        ("two sides, 9 mm over a table", [around(), two_sides, table].concat()),
    ] {
        assert!(open_at(&facets, TOL).is_some(), "{what}");
        for i in 1..12 {
            assert!(open_at(&posed(&facets, f64::from(i) * 0.51), TOL).is_some(), "{what}, turn {i}");
        }
    }
}

/// The place is on the sheet, under the gap.
#[test]
fn the_place_of_the_sheet_is_given() {
    let at = open_at(&[around(), cup(), turned(&cup())].concat(), TOL).expect("open");
    assert!(at.x > 0.0 && at.x < 10.0 && at.y > 0.0 && at.y < 10.0 && at.z == 0.0, "{at:?}");
}

/// The limit of `docs/decisions/9414-sheet-between-blocks.md`: closed bodies
/// stand on each outer side of the sheet, so it is only a wall that is there
/// three times. A pocket of closed blocks is the same mesh.
#[test]
fn a_sheet_with_a_block_on_each_outer_side_reads_as_closed() {
    let below = block([0.0, 0.0, -10.0], [10.0, 10.0, 0.0]);
    assert_eq!(open_at(&[around(), below, cup(), turned(&cup())].concat(), TOL), None);
}

/// Some edges have the same uses as at the sheet, but each body is closed.
#[test]
fn closed_blocks_with_the_same_edges_are_closed() {
    let one = block([0.0; 3], [10.0; 3]);
    let east = block([10.0, 0.0, 0.0], [20.0, 10.0, 10.0]);
    let wall: Vec<Triangle> = one.iter().filter(|f| [f.a, f.b, f.c].iter().all(|p| p.x == 10.0)).copied().collect();
    for (what, facets) in [
        ("four blocks about a hole", around()),
        ("five blocks", [around(), one.clone()].concat()),
        ("the middle block two times", [around(), one.clone(), turned(&one)].concat()),
        ("the middle block two times, other diagonals", [around(), one.clone(), mirrored(&one)].concat()),
        ("a wall three times", [one.clone(), wall.clone(), turned(&wall)].concat()),
        ("a wall four times between two blocks", [one, east, wall.clone(), turned(&wall)].concat()),
    ] {
        assert_eq!(open_at(&facets, TOL), None, "{what}");
        for i in 1..12 {
            assert_eq!(open_at(&posed(&facets, f64::from(i) * 0.51), TOL), None, "{what}, turn {i}");
        }
    }
}

/// Closed blocks at places of a coarse grid touch, overlap and share walls and
/// edges in each way. No facet of such a heap is a sheet. (If an edge has an
/// odd count is a different question, `open_edge`.)
#[test]
fn no_heap_of_closed_blocks_has_a_sheet() {
    let mut seed = 9414_u64;
    let mut next = |n: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % n
    };
    for heap in 0..400_u32 {
        let mut facets = Vec::new();
        for _ in 0..2 + next(5) {
            let lo = [0; 3].map(|_| next(4) as f64 * 5.0);
            let hi = lo.map(|v| v + 5.0 * (1 + next(3)) as f64);
            let one = block(lo, hi);
            match next(4) {
                0 => facets.extend([one.clone(), turned(&one)].concat()),
                1 => facets.extend(turned(&one)),
                _ => facets.extend(one),
            }
        }
        let far = posed(&facets, f64::from(heap) * 0.37);
        assert_eq!(super::free_on_both_sides(facets, |_| true, TOL), None, "heap {heap}");
        assert_eq!(super::free_on_both_sides(far, |_| true, TOL), None, "heap {heap}, turned");
    }
}
