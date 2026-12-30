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

/// The answers of the search over a grid of points against 1,000 planes up from
/// `z0`, next to the halving of the whole list on a rest of its own, and the
/// sections that each asked. The first section that failed must be the same too.
fn both(model: &[Triangle], z0: f64) -> (usize, usize, usize) {
    let ring = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)].map(|(x, y)| Point2::new(x, y));
    let region = Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 5.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 15.0, holder_len: 30.0 };
    let cx = VerifyContext { region: &region, model: Some(model), tool: &tool, stock_top_z: 31.0, clearance_z: 40.0, ..Default::default() };
    let moves = (0..1000)
        .map(|k| z0 + f64::from(k) * 0.031)
        .map(|z| Move::new(MoveKind::Feed, Point3::new(-9.0, 0.0, z), Point3::new(-9.0, 9.0, z), Some(500.0)))
        .collect();
    let path = Toolpath { moves, ..Toolpath::default() };
    let (rest, old) = (Rest::new(&path, &cx, 0.01, &[]), Rest::new(&path, &cx, 0.01, &[]));
    let mut points = 0;
    for ix in 0..36 {
        for iy in 0..36 {
            let q = Point2::new(-3.13 + 2.97 * f64::from(ix), -3.29 + 2.99 * f64::from(iy));
            let got = rest.island_threshold(q);
            assert_eq!(got, old.threshold_halved(model, q), "{q:?}");
            points += 1;
        }
    }
    assert_eq!(rest.failed_slice(), old.failed_slice());
    (points, rest.threshold.probes.get(), old.threshold.probes.get())
}

/// #9327: the reported job read about 14 sections for each point, and each point
/// of each plane asks. Over a plain part two or three sections are sufficient.
#[test]
fn a_plain_part_reads_three_sections_for_a_point_and_not_one_for_each_halving() {
    let (points, fast, slow) = both(&part(false), 0.0);
    assert!(fast <= 3 * points, "{fast} sections for {points} points");
    assert!(slow >= 9 * points, "the halving reads {slow}");
}

/// Under the slab the sections hold the point low and high and not between, so
/// the answer depends on the planes that are read: it must stay the halving's.
#[test]
fn a_hanging_slab_keeps_the_answers_of_the_halving() {
    let ((_, plain, _), (_, fast, slow)) = (both(&part(false), 0.0), both(&part(true), 0.0));
    assert!(fast < slow && fast > plain + 1000, "the slab's columns are halved: {fast} of {slow}, {plain} without it");
}

/// Review of #9980: walls with no lids give solid sections with no facet over or
/// under the points in them. The deepest cuts are below the part.
#[test]
fn an_open_mesh_keeps_the_answers_of_the_halving() {
    let block = cube(Point3::new(20.0, 20.0, 0.0), Point3::new(80.0, 80.0, 20.0)).facets;
    let walls: Vec<Triangle> = block.iter().filter(|t| t.normal().z.abs() < 0.5).copied().collect();
    let no_lid: Vec<Triangle> = block.iter().filter(|t| t.normal().z < 0.5).copied().collect();
    let no_floor: Vec<Triangle> = block.iter().filter(|t| t.normal().z > -0.5).copied().collect();
    assert_eq!((walls.len(), no_lid.len(), no_floor.len()), (8, 10, 10));
    let mut one_wall_facet_missing = block.to_vec();
    one_wall_facet_missing.retain(|t| *t != walls[0]);
    let mut pyramid = part(false);
    pyramid.remove(0);
    for (name, model) in [("walls", walls), ("no lid", no_lid), ("no floor", no_floor), ("a wall facet", one_wall_facet_missing), ("a side", pyramid)] {
        let (points, fast, slow) = both(&model, -3.0);
        assert_eq!(fast, slow, "{name}: an open mesh is halved at each of the {points} points");
    }
}
