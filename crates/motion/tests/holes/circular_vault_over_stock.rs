//! #9310: the helixes of a Circular vault with Pass start Outside under stock
//! over Top Z. The levels of that stock and of the bowl are not equal steps, so
//! two helixes on one circle had different slopes. A turn then cut up to
//! 4.23 mm with a 3 mm stepdown. Each turn drops at most one stepdown now.
//!
//! Gate map (#9310): covers motion::machining2d (circular, circular_levels,
//! descent, levels).
//!
//! Provenance: our own jobs and our own height map; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{CircularParams, PassStart, circular};

const R_TOOL: f64 = 5.0;
/// Half the side of the block about the center (0, 0).
const HALF: f64 = 23.0;
const HELD: &str = "helix pitch held at";

/// A vault of radius 20 from Z0 to Z-12 in a block with its top at `over`.
fn vault(step: f64, over: f64, helix: f64, level: Link, pitch: f64) -> CircularParams {
    let mut links = Links { level, ..Links::PLANAR };
    links.approach.plunge_height = 5.0;
    links.approach.stock_top = Some(over);
    links.approach.material_top = Some(over);
    links.approach.helix_pitch = pitch;
    CircularParams {
        center: Point2::new(0.0, 0.0),
        radius: 20.0,
        vault: true,
        bottom_z: -12.0,
        top_z: 0.0,
        tool_diameter: 2.0 * R_TOOL,
        stock_to_leave: 0.0,
        stepover: 4.0,
        stepdown: step,
        clearance_z: 15.0,
        retract_z: Some(over + 1.0),
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        pass_start: PassStart::Outside,
        entry: Entry3D::Helix,
        helix_radius: helix,
        links,
    }
}

fn path(p: &CircularParams) -> Result<Toolpath, String> {
    let q = Point2::new;
    let block = Region::new(vec![Loop::new(vec![q(-HALF, -HALF), q(HALF, -HALF), q(HALF, HALF), q(-HALF, HALF)]).unwrap()]).unwrap();
    circular(&block, p).map_err(|e| format!("{e:?}"))
}

/// The deepest bite of a feed in the solid block, on a 0.25 mm grid. The tool
/// removes with its full radius, and a bite counts 0.07 mm inside it: a cell
/// that only the edge of the tool touches is no bite.
fn deepest(t: &Toolpath, top0: f64) -> f64 {
    let cell = 0.25;
    let n = (2.0 * HALF / cell) as usize;
    let mut top = vec![top0; n * n];
    let mut worst = 0.0_f64;
    let span = |x: f64| (((x - R_TOOL + HALF) / cell).floor().max(0.0) as usize)..(((x + R_TOOL + HALF) / cell).ceil().max(0.0) as usize).min(n);
    for m in t.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        for (a, b) in m.segments3(0.002) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                if pz >= top0 {
                    continue;
                }
                for j in span(py) {
                    for i in span(px) {
                        let (cx, cy) = ((i as f64 + 0.5) * cell - HALF, (j as f64 + 0.5) * cell - HALF);
                        let off = (cx - px).hypot(cy - py);
                        let h = &mut top[j * n + i];
                        if off <= R_TOOL && pz < *h {
                            if off <= R_TOOL - 0.07 {
                                worst = worst.max(*h - pz);
                            }
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

/// Stepdown, stock over Top Z, helix radius, level link, typed pitch, and the
/// depth before #9310.
const JOBS: [(f64, f64, f64, Link, f64, f64); 9] = [
    (3.0, 3.0, 4.0, Link::KeepDown, 0.0, 4.230),
    (3.0, 5.0, 4.0, Link::KeepDown, 0.0, 3.820),
    (3.0, 5.0, 3.0, Link::Retract, 0.0, 3.318),
    (2.0, 2.0, 4.0, Link::KeepDown, 0.0, 2.967),
    (2.0, 2.0, 2.5, Link::Retract, 0.0, 2.094),
    (2.0, 5.0, 3.0, Link::KeepDown, 5.0, 2.452),
    (1.5, 3.0, 4.0, Link::KeepDown, 0.0, 2.355),
    (1.5, 3.0, 3.0, Link::Retract, 0.0, 2.122),
    (1.5, 0.5, 3.0, Link::Retract, 5.0, 1.655),
];

#[test]
fn a_vault_helix_under_stock_over_top_z_cuts_one_stepdown() {
    for (step, over, helix, level, pitch, before) in JOBS {
        let label = format!("stepdown {step}, stock {over} over, helix {helix}, {level:?}, pitch {pitch} (was {before})");
        let t = path(&vault(step, over, helix, level, pitch)).unwrap_or_else(|e| panic!("{label}: {e:.300}"));
        let d = deepest(&t, over);
        assert!(d > 0.9 * step, "{label}: the path cuts the block, {d:.3}");
        assert!(d <= step + 1e-3, "{label}: {d:.3} mm deep; notes {:?}", t.notes);
        // A pitch that the user typed is named when the path does not use it.
        assert_eq!(t.notes.iter().any(|n| n.contains(HELD)), pitch > step, "{label}: {:?}", t.notes);
    }
}

/// This job was 2.710 mm deep. More turns share more depth with the helix of
/// the ring around it. A smaller helix or a Plunge entry gives a path.
#[test]
fn a_held_helix_that_crosses_the_next_ring_is_refused_by_name() {
    let job = vault(2.0, 5.0, 3.0, Link::Retract, 0.0);
    let why = path(&job).map(|t| deepest(&t, 5.0)).expect_err("refused");
    assert!(why.contains("crosses the descent of an earlier ring"), "{why:.300}");
    for other in [CircularParams { helix_radius: 2.0, ..job }, CircularParams { entry: Entry3D::Plunge, ..job }] {
        let label = format!("{:?}, helix {}", other.entry, other.helix_radius);
        let d = deepest(&path(&other).unwrap_or_else(|e| panic!("{label}: {e:.300}")), 5.0);
        assert!(d <= 2.0 + 1e-3, "{label}: {d:.3} mm deep");
    }
}

/// The limit is for Pass start Outside under stock over Top Z only, and for a
/// pitch over one stepdown.
#[test]
fn other_vaults_keep_the_typed_pitch() {
    let job = vault(2.0, 3.0, 2.5, Link::KeepDown, 5.0);
    let held = |p: &CircularParams| path(p).expect("a path").notes.iter().any(|n| n.contains(HELD));
    assert!(held(&job));
    let mut shallow = job;
    shallow.links.approach.helix_pitch = 1.5;
    assert!(!held(&shallow));
    assert!(!held(&CircularParams { pass_start: PassStart::Inside, ..job }));
    let mut flush = job;
    flush.links.approach.stock_top = Some(0.0);
    flush.links.approach.material_top = Some(0.0);
    assert!(!held(&flush));
}
