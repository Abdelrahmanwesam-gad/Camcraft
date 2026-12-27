//! #9434: the solid law with an allowance of its own for each move. A grant is for its own move, and a list that cannot be read is refused.
//! Provenance: our own synthetic path beside a cube.
//!
//! Gate map (#9434): covers camcraft_sim::verify::solid_each.

use camcraft_sim::cl::{MoveKind, Toolpath};
use camcraft_sim::geometry::{cube, Point3};
use camcraft_sim::verify::{solid_hits, solid_hits_each, Cutter, SolidLaw, Warning};
use camcraft_sim::verify::ToolGeom;

use super::undercut_laws::mv;

/// Two feeds of a mill of 4 beside a cube: the first goes 0.5 mm in, the second 1.5 mm.
#[test]
fn a_grant_is_for_its_own_move_and_a_bad_list_is_refused() {
    let facets = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 20.0, 10.0)).facets;
    let feed = |x: f64, y: f64| mv(MoveKind::Feed, (x, y, 5.0), (x + 10.0, y, 5.0));
    let path = Toolpath::new(vec![feed(5.0, -1.5), feed(25.0, -0.5)]);
    let mill = ToolGeom { radius: 2.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 2.0, shank_len: 20.0, holder_radius: 10.0, holder_len: 30.0 };
    let (cutter, law) = (Cutter::flat(&mill), SolidLaw { step: 0.25, allow: 0.01, hole_walls: false });
    let hit = |allow: &[f64]| solid_hits_each(&path, &facets, &cutter, &law, allow);
    let gouge = |at: usize| Warning::Gouge { at };
    assert_eq!(hit(&[0.01, 0.01]), solid_hits(&path, &facets, &cutter, &law), "the one allowance of the law");
    assert_eq!(hit(&[0.01, 0.01]), vec![gouge(0), gouge(1)]);
    assert_eq!(hit(&[0.51, 0.51]), vec![gouge(1)]);
    assert_eq!(hit(&[0.01, 1.51]), vec![gouge(0)]);
    assert_eq!(hit(&[0.51, 1.51]), vec![]);
    for bad in [&[0.51][..], &[0.51, f64::NAN], &[f64::INFINITY, 1.51]] {
        assert!(matches!(hit(bad)[..], [Warning::EnvelopeUnjudged { .. }]), "{bad:?}");
    }
}
