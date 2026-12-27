//! Tests of `sheet`: walls that are close together, but not at one place (#9477).
//! Provenance: our own synthetic meshes.

use super::{TOL, block, in_each_pose};
use crate::geometry::Triangle;

fn free(facets: &[Triangle]) -> bool {
    super::super::free_on_both_sides(facets.to_vec(), TOL).is_some()
}

/// A plate that is thicker than the tolerance, with the wall of a block between
/// its two walls: they are not at one place.
#[test]
fn a_thin_plate_about_a_wall_is_closed() {
    let blocks = [block([0.0, 0.0, -10.0], [20.0, 20.0, 0.0]), block([20.0, 0.0, -10.0], [30.0, 20.0, 0.0])].concat();
    for (below, above) in [(0.000_55, 0.000_55), (0.000_75, 0.000_75), (0.000_95, 0.000_95), (0.000_3, 0.000_9), (0.000_9, 0.000_3)] {
        let plate = block([-5.0, -5.0, -below], [35.0, 25.0, above]);
        let facets = [blocks.clone(), plate].concat();
        assert!(!free(&facets), "{below} below, {above} above");
        in_each_pose(&format!("{below} below, {above} above"), &facets, false);
    }
}

/// Thick blocks with gaps over the wall that are about as small as the tolerance.
/// The place beside the wall is not between the facets at the start.
#[test]
fn thick_blocks_with_gaps_of_the_tolerance_are_closed() {
    for (low, high) in [(0.000_99, 0.001_05), (0.000_6, 0.001_05), (0.000_8, 0.001_5), (0.000_99, 0.001_9), (0.000_5, 0.001_01)] {
        let facets = [
            block([0.0, 0.0, -10.0], [20.0, 20.0, 0.0]),
            block([1.0, 1.0, low], [19.0, 19.0, 10.0]),
            block([1.0, 1.0, low], [18.0, 18.0, 12.0]),
            block([-5.0, -5.0, high], [25.0, 25.0, 15.0]),
        ]
        .concat();
        assert!(!free(&facets), "gaps {low} and {high}");
        in_each_pose(&format!("gaps {low} and {high}"), &facets, false);
    }
}
