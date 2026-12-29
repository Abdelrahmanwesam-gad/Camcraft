// Provenance: our own fixtures (cubes and a pyramid) for issue #9327.
use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Region};
use crate::geometry::{Point3, cube};
use crate::verify::types::{ToolGeom, VerifyContext};

#[test]
fn each_start_finds_the_one_step() {
    for len in [0usize, 1, 2, 3, 7, 64, 100] {
        for step in 0..=len {
            for start in 0..=len + 2 {
                let holds = |k: usize| {
                    assert!(k < len, "read past the list: {k} of {len}");
                    k < step
                };
                assert_eq!(threshold_from(start, len, &holds), step, "len {len}, start {start}");
            }
        }
    }
}

/// A pyramid 60 mm wide and 30 high on a 100 mm plate (Z -2 to 0), and, with
/// `roof`, a slab that hangs beside it at Z 12 to 15.
fn part(roof: bool) -> Vec<Triangle> {
    let p = Point3::new;
    let (base, plate) = ([(20.0, 20.0), (80.0, 20.0), (80.0, 80.0), (20.0, 80.0)], [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)]);
    let mut f = Vec::new();
    for k in 0..4 {
        let (a, b, c, d) = (base[k], base[(k + 1) % 4], plate[k], plate[(k + 1) % 4]);
        f.push(Triangle::new(p(a.0, a.1, 0.0), p(b.0, b.1, 0.0), p(50.0, 50.0, 30.0)));
        f.push(Triangle::new(p(c.0, c.1, 0.0), p(d.0, d.1, 0.0), p(b.0, b.1, 0.0)));
        f.push(Triangle::new(p(c.0, c.1, 0.0), p(b.0, b.1, 0.0), p(a.0, a.1, 0.0)));
        f.push(Triangle::new(p(c.0, c.1, -2.0), p(d.0, d.1, -2.0), p(d.0, d.1, 0.0)));
        f.push(Triangle::new(p(c.0, c.1, -2.0), p(d.0, d.1, 0.0), p(c.0, c.1, 0.0)));
    }
    f.push(Triangle::new(p(0.0, 0.0, -2.0), p(100.0, 100.0, -2.0), p(100.0, 0.0, -2.0)));
    f.push(Triangle::new(p(0.0, 0.0, -2.0), p(0.0, 100.0, -2.0), p(100.0, 100.0, -2.0)));
    if roof {
        f.extend(cube(p(5.0, 5.0, 12.0), p(45.0, 45.0, 15.0)).facets.iter().copied());
    }
    f
}

/// The answers of the search over a grid of points against 1,000 planes, next to
/// the halving of the whole list, and the sections that each asked.
fn both(model: &[Triangle]) -> (usize, usize, usize) {
    let ring = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)].map(|(x, y)| Point2::new(x, y));
    let region = Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 5.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 15.0, holder_len: 30.0 };
    let cx = VerifyContext { region: &region, model: Some(model), tool: &tool, stock_top_z: 31.0, clearance_z: 40.0, ..Default::default() };
    let moves = (0..1000)
        .map(|k| f64::from(k) * 0.031)
        .map(|z| Move::new(MoveKind::Feed, Point3::new(-9.0, 0.0, z), Point3::new(-9.0, 9.0, z), Some(500.0)))
        .collect();
    let path = Toolpath { moves, ..Toolpath::default() };
    let rest = Rest::new(&path, &cx, 0.01, &[]);
    let (mut fast, mut slow, mut points) = (0, 0, 0);
    for ix in 0..36 {
        for iy in 0..36 {
            let q = Point2::new(-3.13 + 2.97 * f64::from(ix), -3.29 + 2.99 * f64::from(iy));
            rest.threshold.probes.set(0);
            let got = rest.island_threshold(q);
            fast += rest.threshold.probes.replace(0);
            assert_eq!(got, rest.threshold_halved(model, q), "{q:?}");
            slow += rest.threshold.probes.get();
            points += 1;
        }
    }
    assert!(!rest.law_failed(), "each plane slices");
    (points, fast, slow)
}

/// #9327: the reported job read about 14 sections for each point, and each point
/// of each plane asks. Over a plain part two or three sections are sufficient.
#[test]
fn a_plain_part_reads_three_sections_for_a_point_and_not_one_for_each_halving() {
    let (points, fast, slow) = both(&part(false));
    assert!(fast <= 3 * points, "{fast} sections for {points} points");
    assert!(slow >= 9 * points, "the halving reads {slow}");
}

/// Under the slab the sections hold the point low and high and not between, so
/// the answer depends on the planes that are read: it must stay the halving's.
#[test]
fn a_hanging_slab_keeps_the_answers_of_the_halving() {
    let ((_, plain, _), (_, fast, slow)) = (both(&part(false)), both(&part(true)));
    assert!(fast < slow && fast > plain + 1000, "the slab's columns are halved: {fast} of {slow}, {plain} without it");
}
