//! #9021: a closed mesh can prove a fixture box clear of one upright band
//! about the hole. A mesh of another name, or a solid the tip sits in, keeps
//! the box and the refusal. Provenance: our own geometry.

use super::super::{circular_v2, CircularV2Job, Obstacle};
use super::{job, params};
use crate::geometry::{Point3, Triangle};
use camcraft_sim::fixture_mesh::FixtureMesh;

fn cube(lo: [f64; 3], hi: [f64; 3]) -> FixtureMesh {
    let p = |i: usize| Point3::new(if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] });
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let tris: Vec<Triangle> = quads.iter().flat_map(|q| [Triangle::new(p(q[0]), p(q[1]), p(q[2])), Triangle::new(p(q[0]), p(q[2]), p(q[3]))]).collect();
    FixtureMesh::build(&tris).expect("a closed box")
}

fn run(who: &'static str, bx: [f64; 6], mesh: Option<(&str, &FixtureMesh)>) -> Result<(), String> {
    let obstacles = [Obstacle { who: who.into(), bx }];
    let meshes: Vec<(&str, &FixtureMesh)> = mesh.into_iter().collect();
    circular_v2(&params(), &CircularV2Job { obstacles: &obstacles, meshes: &meshes, ..job(&[]) }).map(|_| ()).map_err(|e| e.to_string())
}

/// The hole is about (4, -7), radius 25, tip at Z0. The box covers that hole.
/// The steel is a closed box off to the side, so the band about the hole misses it.
#[test]
fn a_closed_mesh_clear_of_the_hole_band_drops_the_box() {
    let jaw = cube([80.0, -10.0, 0.0], [100.0, 10.0, 40.0]);
    let bx = [-100.0, -100.0, -10.0, 100.0, 100.0, 40.0];
    assert!(run("fixture 'jaw'", bx, Some(("jaw", &jaw))).is_ok());
}

/// The tip at Z0 sits inside the solid. The box stays, named.
#[test]
fn a_mesh_the_tip_sits_inside_keeps_the_box() {
    let slab = cube([-50.0, -50.0, -5.0], [50.0, 50.0, 5.0]);
    let bx = [-50.0, -50.0, -5.0, 50.0, 50.0, 5.0];
    let why = run("fixture 'slab'", bx, Some(("slab", &slab))).expect_err("inside");
    assert!(why.contains("fixture 'slab'"), "{why}");
}

/// A mesh whose name is not the box's name is no proof.
#[test]
fn a_mesh_of_another_name_is_no_proof() {
    let jaw = cube([80.0, -10.0, 0.0], [100.0, 10.0, 40.0]);
    let bx = [-100.0, -100.0, -10.0, 100.0, 100.0, 40.0];
    let why = run("fixture 'jaw'", bx, Some(("other", &jaw))).expect_err("name");
    assert!(why.contains("fixture 'jaw'"), "{why}");
}
