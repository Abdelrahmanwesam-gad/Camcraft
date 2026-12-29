//! Pins of the first turn of a rotary operation (#9914): the ways that a
//! control can turn, and what each of them goes through.
//! Provenance: our own fixtures, an r 6 bar of part and stock along X.

use super::*;

fn bar(r: f64) -> Vec<Triangle> {
    let v = |j: usize, x: f64| {
        let th = std::f64::consts::TAU * j as f64 / 32.0;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut f = Vec::new();
    for j in 0..32 {
        let (a, b, c, d) = (v(j, -16.0), v(j + 1, -16.0), v(j, 16.0), v(j + 1, 16.0));
        f.push(Triangle::new(a, b, d));
        f.push(Triangle::new(a, d, c));
    }
    f
}

fn cutter() -> Cutter {
    Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 40.0, holder_radius: 10.0, holder_len: 20.0, body: None, neck: None, undercut: None, pilot: None, outline: None }
}

const AX: RotaryAxis = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
const LAW: RotaryLaw = RotaryLaw { cell: 0.5, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
const TOGETHER: [[f64; 3]; 1] = [[1.0; 3]];

/// The turn to the joints `a`, `b` with the tip at radius `r`, from Z30.
fn turn(a: f64, b: f64, a_outer: bool, r: f64) -> FirstTurn {
    let mut t = FirstTurn { to: Point3::ZERO, from_z: 30.0, joints: [a, b], a_outer };
    let n = t.axis(1.0, 1.0);
    t.to = Point3::new(r * n[0], r * n[1], r * n[2]);
    t
}

fn read(stock: f64) -> FirstTurnLaw {
    FirstTurnLaw::new(&AX, Some(&bar(stock)), &bar(6.0), &cutter(), &LAW).unwrap_or_else(|e| panic!("{e}"))
}

fn every_way(t: &FirstTurn) -> Vec<TurnWay> {
    turn_ways([t.to.z - t.from_z, t.joints[0], t.joints[1]], [None; 3])
}

#[test]
fn each_axis_at_its_own_rate_stops_when_it_is_there() {
    // Z needs 1 s, A 2 s and B 4 s.
    let read = turn_ways([-20.0, 30.0, 60.0], [Some(20.0), Some(15.0), Some(15.0)]);
    assert_eq!(read, [vec![[1.0, 1.0, 1.0]], vec![[1.0, 0.5, 0.25], [1.0, 1.0, 0.5], [1.0, 1.0, 1.0]]]);
}

#[test]
fn a_rate_that_is_not_stated_reads_the_two_ends() {
    let ends = [vec![[1.0; 3]], vec![[1.0, 0.0, 0.0], [1.0; 3]], vec![[0.0, 1.0, 1.0], [1.0; 3]]];
    for rates in [[None, Some(15.0), Some(15.0)], [Some(20.0), Some(0.0), Some(15.0)], [Some(20.0), Some(15.0), Some(f64::NAN)]] {
        assert_eq!(turn_ways([-20.0, 30.0, 60.0], rates), ends);
    }
}

#[test]
fn an_axis_that_stands_still_needs_no_rate() {
    assert_eq!(turn_ways([-20.0, 0.0, 180.0], [Some(20.0), None, Some(90.0)]), [vec![[1.0; 3]], vec![[1.0, 1.0, 0.5], [1.0; 3]]]);
}

#[test]
fn a_turn_to_the_far_side_goes_through_the_part_in_each_order() {
    for (a, b, a_outer) in [(0.0, 180.0, false), (0.0, 180.0, true), (180.0, 0.0, true), (-1.7, 180.0, false)] {
        let t = turn(a, b, a_outer, 12.0);
        for way in every_way(&t) {
            assert_eq!(read(7.0).strikes(&t, std::slice::from_ref(&way)), Ok(Some(true)), "A{a} B{b}, {way:?}");
        }
        assert_eq!(FirstTurnLaw::stays_out(&t, &every_way(&t), &AX, Some(&bar(7.0)), &bar(6.0), &cutter(), &LAW), Some(false));
    }
}

#[test]
fn a_turn_on_the_near_side_is_clear() {
    let t = turn(20.0, 0.0, true, 12.0);
    assert_eq!(read(7.0).strikes(&t, &every_way(&t)), Ok(None));
    assert_eq!(FirstTurnLaw::stays_out(&t, &every_way(&t), &AX, Some(&bar(7.0)), &bar(6.0), &cutter(), &LAW), Some(true));
}

/// The order decides here: the upright ball that goes down first cuts the
/// side of the bar, and the tool that leans out on the way does not.
#[test]
fn clear_in_proportion_is_no_acquittal() {
    let t = turn(130.0, 0.0, true, 12.0);
    let struck: Vec<bool> = every_way(&t).iter().map(|w| read(7.0).strikes(&t, std::slice::from_ref(w)).is_ok_and(|h| h.is_some())).collect();
    assert_eq!(struck, [false, true, false]);
    assert!(matches!(read(7.0).strikes(&t, &every_way(&t)), Ok(Some(_))));
}

#[test]
fn the_stock_alone_is_named_as_the_stock() {
    let t = turn(20.0, 0.0, true, 12.0);
    assert_eq!(read(14.0).strikes(&t, &[TOGETHER.to_vec()]), Ok(Some(false)));
}

#[test]
fn a_turn_about_the_work_keeps_the_radius_and_the_tool_radial() {
    let t = turn(180.0, 0.0, true, 12.0);
    let (to, axis) = read(7.0).about(t.to, t.axis(1.0, 1.0), 90.0);
    for (got, want) in [(to.x, 0.0), (to.y, 12.0), (to.z, 0.0), (axis[0], 0.0), (axis[1], 1.0), (axis[2], 0.0)] {
        assert!((got - want).abs() < 1e-9, "{to:?} {axis:?}");
    }
}

#[test]
fn what_cannot_be_read_is_never_clear() {
    let t = turn(180.0, 0.0, true, 12.0);
    for bad in [FirstTurn { from_z: f64::NAN, ..t }, FirstTurn { joints: [f64::NAN, 0.0], ..t }, FirstTurn { to: Point3::new(f64::NAN, 0.0, 0.0), ..t }] {
        assert!(read(7.0).strikes(&bad, &every_way(&t)).is_err());
        assert_eq!(FirstTurnLaw::stays_out(&bad, &every_way(&t), &AX, None, &bar(6.0), &cutter(), &LAW), None);
    }
    let flat = RotaryAxis { origin: Point3::ZERO, dir: [0.0; 3] };
    assert!(FirstTurnLaw::new(&flat, None, &bar(6.0), &cutter(), &LAW).is_err());
}
