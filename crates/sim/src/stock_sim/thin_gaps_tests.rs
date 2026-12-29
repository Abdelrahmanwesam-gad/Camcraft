//! Unit tests for [`super::thin_gaps_onto`] (#9539): our own synthetic solids.

use super::*;
use crate::geometry::{Point3, cube};

fn block(x0: f64, y0: f64, x1: f64, y1: f64, z: f64) -> Vec<Triangle> {
    cube(Point3::new(x0, y0, 0.0), Point3::new(x1, y1, z)).facets.to_vec()
}

fn grid() -> Dexel {
    Dexel::block(-10.0, -10.0, 10.0, 10.0, 30.0, 0.75).expect("grid")
}

#[test]
fn thin_wall_between_cell_centers_is_captured_above_first_and_outside_it() {
    let lat = grid();
    // Cell centers near Y=-2..-1 at y0=-10, cell=0.75 fall at -2.125 and -1.375.
    // Wall Y=-1.9..-1.6 is 0.3 mm wide and falls strictly between cell centers.
    let plate = block(-10.0, -10.0, 10.0, 10.0, 28.0);
    let wall = block(-2.0, -1.9, 2.0, -1.6, 30.0);
    let solid = [plate.as_slice(), wall.as_slice()].concat();

    let mut tops = vec![f64::NEG_INFINITY; lat.nx * lat.ny];
    assert!(thin_gaps_onto(&mut tops, &lat, &solid, &plate, None, 1e-6, || Ok(())).expect("ok"));
    let k = lat.col(Point2::new(0.0, -1.75)).expect("cell");
    assert!((tops[k] - 30.0).abs() <= 1e-9, "got {}", tops[k]);

    // Same thin wall completely outside `first` (air at Z=-inf).
    let mut tops_out = vec![f64::NEG_INFINITY; lat.nx * lat.ny];
    assert!(thin_gaps_onto(&mut tops_out, &lat, &wall, &[], None, 1e-6, || Ok(())).expect("ok"));
    assert!((tops_out[k] - 30.0).abs() <= 1e-9, "outside: {}", tops_out[k]);
}

#[test]
fn shared_vertical_wall_with_first_never_protrudes_across_boundary() {
    let lat = grid();
    let first = block(-5.0, -5.0, 5.0, 5.0, 30.0);
    let mut tops = vec![f64::NEG_INFINITY; lat.nx * lat.ny];
    assert!(!thin_gaps_onto(&mut tops, &lat, &first, &first, None, 1e-6, || Ok(())).expect("ok"));
    assert!(tops.iter().all(|z| *z == f64::NEG_INFINITY));
}

#[test]
fn cut_on_first_copy_exposes_uncut_height_of_solid_there() {
    let lat = grid();
    let box30 = block(-5.0, -5.0, 5.0, 5.0, 30.0);
    let mut fc = lat.clone();
    let k = lat.col(Point2::new(0.0, 0.0)).expect("center");
    fc.set(k, 20.0);
    let mut tops = vec![f64::NEG_INFINITY; lat.nx * lat.ny];
    assert!(thin_gaps_onto(&mut tops, &lat, &box30, &box30, Some(&(fc, 30.0)), 1e-6, || Ok(())).expect("ok"));
    assert!((tops[k] - 30.0).abs() <= 1e-9);
}
