//! #8946: a link that is raised over carried stock never stands down more
//! than the link of the retract plane did. An entry planned from the raised
//! plane is longer than the one from the retract plane: it can cross an
//! earlier cut, or no longer fit, at that link or at a later one. Each
//! program here was generated with the links on the retract plane, with no
//! refusal and no dive; it must stay so with the links over the stock.
//!
//! Gate map: covers camcraft_motion::machining2d (ladder_links, start_plane).
//!
//! Provenance: our own outlines (two of them from the review of the first
//! version of this change); the shop rule. No vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{PocketParams, PocketStrategy, pocket};

/// Top, bottom, retract plane and clearance plane of a case.
type Frame = (f64, f64, f64, f64);
const LOW: Frame = (14.0, 7.0, 15.0, 26.0);
const CELL: f64 = 0.4;
const N: usize = 200;

fn area(p: &[(f64, f64)]) -> Region {
    Region::new(vec![Loop::new(p.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("ring")]).expect("area")
}

/// What one case asks: tool, stepover, stepdown, plunge height, the level
/// and pass links, the entry and the transition, and the carried top.
struct Ask {
    tool: f64,
    stepover: f64,
    stepdown: f64,
    height: f64,
    links: (Link, Link),
    entry: (Entry3D, Option<Entry3D>),
    carried: f64,
    frame: Frame,
    blend: bool,
}

fn params(a: &Ask, center_cutting: bool) -> PocketParams {
    let mut links = Links { level: a.links.0, pass: a.links.1, transition: a.entry.1, ..Links::PLANAR };
    links.approach.center_cutting = center_cutting;
    links.approach.plunge_height = a.height;
    links.approach.material_top = Some(a.carried);
    PocketParams {
        blend_radius: None,
        links,
        tool_diameter: a.tool,
        stepover: a.stepover,
        stock_to_leave: 0.0,
        clearance_z: a.frame.3,
        retract_z: Some(a.frame.2),
        top_z: a.frame.0,
        bottom_z: a.frame.1,
        stepdown: a.stepdown,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: a.entry.0,
        helix_radius: a.tool * 0.25,
        optimal_load: 0.4,
        blend_turns: a.blend,
    }
}

/// The rapids of `path` that go into what is still uncut of a block to
/// `top`, read with the whole disc of the tool, and the lowest rapid with a
/// run in XY.
fn rapids(path: &Toolpath, top: f64, tool: f64) -> (usize, f64) {
    let (half, r) = (N as f64 * CELL / 2.0, tool / 2.0);
    let mut z = vec![top; N * N];
    let disc = |x: f64, y: f64| {
        let lo = move |v: f64| ((v - r + half) / CELL).floor().max(0.0) as usize;
        let hi = move |v: f64| (((v + r + half) / CELL).ceil().max(0.0) as usize).min(N);
        (lo(y)..hi(y)).flat_map(move |j| (lo(x)..hi(x)).map(move |i| (i, j))).filter_map(move |(i, j)| {
            let (cx, cy) = ((i as f64 + 0.5) * CELL - half, (j as f64 + 0.5) * CELL - half);
            ((cx - x).hypot(cy - y) <= r).then_some(j * N + i)
        })
    };
    let (mut n, mut lowest) = (0, f64::INFINITY);
    for m in &path.moves {
        let pts: Vec<_> = m.segments3(0.01).iter().flat_map(|(a, b)| {
            let k = ((b.x - a.x).hypot(b.y - a.y) / (CELL * 0.25)).ceil().max(1.0) as usize;
            (0..=k).map(move |i| i as f64 / k as f64).map(|t| (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)).collect::<Vec<_>>()
        }).collect();
        if m.kind == MoveKind::Rapid {
            if pts.iter().any(|&(x, y, h)| disc(x, y).any(|c| z[c] - h > 0.05)) {
                n += 1;
            }
            if m.from.x != m.to.x || m.from.y != m.to.y {
                lowest = lowest.min(m.from.z.min(m.to.z));
            }
            continue;
        }
        for (x, y, h) in pts {
            for c in disc(x, y) {
                z[c] = z[c].min(h);
            }
        }
    }
    (n, lowest)
}

/// The path of `a` over `part`: made, with no entry that became an axial
/// dive, no rapid in the carried stock and each link over it.
fn assert_kept(what: &str, part: &Region, a: &Ask, center_cutting: bool) -> Toolpath {
    let path = pocket(part, &params(a, center_cutting)).unwrap_or_else(|e| panic!("{what}: refused over carried stock: {e}"));
    assert!(!path.notes.iter().any(|n| n.contains("axial dive") || n.contains("did not fit")), "{what}: an entry dives: {:?}", path.notes);
    let (n, lowest) = rapids(&path, a.carried, a.tool);
    assert_eq!(n, 0, "{what}: {n} rapids go into the carried stock");
    assert!(lowest >= a.carried - 1e-9, "{what}: a link crosses at Z {lowest:.3}, under the stock top Z {:.3}", a.carried);
    path
}

/// The outline that the review of the first version published: a tool that
/// is not centre-cutting, a Ramp entry, the level link Keep down. From the
/// raised plane the ramp of a level link started 3 mm higher, crossed an
/// earlier cut, and the operation was refused at Z 12.
#[test]
fn a_level_link_keeps_the_ramp_of_the_retract_plane() {
    let part = area(&[(1.183, -14.229), (7.591, 12.093), (-1.183, 14.229), (-7.591, -12.093)]);
    let ask = Ask { tool: 4.0, stepover: 2.2, stepdown: 1.0, height: 5.0, links: (Link::KeepDown, Link::Clearance), entry: (Entry3D::Ramp, Some(Entry3D::Plunge)), carried: 16.5, frame: LOW, blend: false };
    assert_kept("the published quadrilateral", &part, &ask, false);
}

/// The same at a plunge height of 2 mm, with the level link Retract.
#[test]
fn a_level_link_keeps_its_entry_at_a_small_plunge_height() {
    let part = area(&[(-11.346, -10.789), (13.885, -7.233), (12.996, -0.926), (-3.223, -3.211), (-4.874, 8.503), (-13.885, 7.233)]);
    let ask = Ask { tool: 3.0, stepover: 1.2, stepdown: 0.5, height: 2.0, links: (Link::Retract, Link::Clearance), entry: (Entry3D::Ramp, Some(Entry3D::Helix)), carried: 15.5, frame: LOW, blend: false };
    assert_kept("the published L", &part, &ask, false);
}

/// A case: its name, outline, settings, and whether the tool is centre-cutting.
type Row<'a> = (&'a str, &'a [(f64, f64)], Ask, bool);

/// Three programs that the first version of the change lost, from a seeded
/// comparison with the kernel before it: each is made, with no dive and no
/// rapid in the stock, with the links on the retract plane. A turned
/// rectangle with the level link Keep down; a larger one with a Helix
/// transition and stock 0.1 mm over the plane; an L with an Arc entry and a
/// tool that is not centre-cutting.
#[test]
fn programs_that_were_made_from_the_retract_plane_are_made_over_the_stock() {
    let high = |retract: f64| (25.0, 15.0, retract, 35.0);
    let cases: [Row; 3] = [
        (
            "turned rectangle",
            &[(9.173, -3.913), (7.918, 6.064), (-9.173, 3.913), (-7.918, -6.064)],
            Ask { tool: 3.0, stepover: 0.672, stepdown: 3.0, height: 12.0, links: (Link::KeepDown, Link::Clearance), entry: (Entry3D::Ramp, None), carried: 34.8, frame: high(25.2), blend: true },
            true,
        ),
        (
            "stock just over the plane",
            &[(19.071, 5.426), (-0.841, 19.81), (-19.071, -5.426), (0.841, -19.81)],
            Ask { tool: 4.0, stepover: 1.144, stepdown: 1.0, height: 12.0, links: (Link::Retract, Link::Clearance), entry: (Entry3D::Ramp, Some(Entry3D::Helix)), carried: 25.3, frame: high(25.2), blend: true },
            true,
        ),
        (
            "L with an arc entry",
            &[(-17.375, -7.858), (17.375, -7.858), (17.375, 2.371), (6.252, 2.371), (6.252, 7.858), (-17.375, 7.858)],
            Ask { tool: 3.0, stepover: 1.074, stepdown: 1.0, height: 2.0, links: (Link::KeepDown, Link::Clearance), entry: (Entry3D::Arc, None), carried: 25.3, frame: high(25.2), blend: false },
            false,
        ),
    ];
    for (what, outline, ask, center_cutting) in &cases {
        assert_kept(what, &area(outline), ask, *center_cutting);
    }
}

/// The moves straight down that end under the carried top, by kind.
fn downs(path: &Toolpath, carried: f64, kind: MoveKind) -> usize {
    path.moves.iter().filter(|m| m.kind == kind && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z && m.to.z < carried).count()
}

/// The feeds straight down from `plane`, over the carried stock, to the
/// retract plane `low`: the way down a column to the entry of that plane.
fn fed_from(path: &Toolpath, plane: f64, low: f64) -> usize {
    path.moves.iter().filter(|m| m.kind == MoveKind::Plunge && m.from.x == m.to.x && m.from.y == m.to.y && m.from.z == plane && m.to.z == low).count()
}

/// A level link whose start stands over a column of which the path has cut
/// the core, and the full disc of the tool is not proved cut (a grid of
/// 0.1 mm finds no stock under the disc at (7.511, -3.183); the proof keeps
/// a slack and does not reach the rim). The tool is not fed down it from
/// over the stock, and it does not come down it by a rapid from there: that
/// link is the one of the retract plane, as before. A miss of the proof
/// costs the link over the stock, never a feed of the rim or a rapid into
/// stock at a place where the link of before has none.
#[test]
fn a_level_link_is_not_fed_down_a_column_whose_full_disc_is_not_proved_cut() {
    let part = area(&[(-3.699, -13.859), (14.342, 0.258), (3.699, 13.859), (-14.342, -0.258)]);
    let ask = Ask { tool: 3.0, stepover: 1.053, stepdown: 3.0, height: 5.0, links: (Link::KeepDown, Link::Clearance), entry: (Entry3D::Ramp, Some(Entry3D::Arc)), carried: 34.8, frame: (25.0, 15.0, 25.2, 35.0), blend: false };
    let path = pocket(&part, &params(&ask, true)).expect("made");
    assert!(!path.notes.iter().any(|n| n.contains("axial dive") || n.contains("did not fit")), "{:?}", path.notes);
    assert_eq!(fed_from(&path, 35.0, 25.2), 0, "no link feeds down from the clearance plane to the retract plane");
    let (_, lowest) = rapids(&path, 34.8, 3.0);
    assert_eq!(lowest, 25.2, "the link of the retract plane");
    assert_eq!((downs(&path, 34.8, MoveKind::Rapid), downs(&path, 34.8, MoveKind::Plunge), path.moves.len()), (5, 2, 201));
}

/// A pass link of Offset rings round an island, with a Helix entry: the
/// ring ahead has cut the core of the column where the helix of the retract
/// plane starts at (15.7, -9.0), and not the whole disc of the tool: 0.87 mm
/// of its rim stand over stock for the 5 mm from the stock top to that
/// plane. The tool is not fed down that column from over the stock: the
/// entry is planned from the raised plane, and no link is under the stock.
#[test]
fn a_pass_link_is_not_fed_down_a_column_whose_rim_stands() {
    let ring = |p: &[(f64, f64)]| Loop::new(p.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("ring");
    let part = Region::new(vec![ring(&[(-18.0, -15.0), (18.0, -15.0), (18.0, 15.0), (-18.0, 15.0)]), ring(&[(-5.0, -5.0), (-5.0, 5.0), (5.0, 5.0), (5.0, -5.0)])]).expect("area");
    let ask = Ask { tool: 4.0, stepover: 2.0, stepdown: 5.0, height: 0.5, links: (Link::Clearance, Link::Retract), entry: (Entry3D::Helix, None), carried: 32.0, frame: (25.0, 15.0, 27.0, 35.0), blend: false };
    let path = assert_kept("rings round an island", &part, &ask, true);
    assert_eq!(fed_from(&path, 32.5, 27.0), 0, "no link feeds down from over the stock to the retract plane");
    assert_eq!((downs(&path, 32.0, MoveKind::Rapid), downs(&path, 32.0, MoveKind::Plunge), path.moves.len()), (1, 3, 231));
}

/// A pass link Clearance is planned from the clearance plane, as it was:
/// with stock so high that the raised plane is the clearance plane, no link
/// of a Zigzag pocket takes the entry of the retract plane.
#[test]
fn a_clearance_pass_link_is_planned_from_the_clearance_plane() {
    let part = area(&[(-20.0, -15.0), (20.0, -15.0), (20.0, 15.0), (2.0, 15.0), (2.0, -9.0), (-15.0, -9.0), (-15.0, 15.0), (-20.0, 15.0)]);
    let ask = Ask { tool: 4.0, stepover: 2.0, stepdown: 5.0, height: 0.5, links: (Link::Clearance, Link::Clearance), entry: (Entry3D::Helix, None), carried: 34.8, frame: (25.0, 15.0, 27.0, 35.0), blend: false };
    let mut p = params(&ask, true);
    p.strategy = PocketStrategy::Zigzag;
    let path = pocket(&part, &p).expect("made");
    let fed = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge && m.from.z == 35.0 && m.to.z == 27.0).count();
    assert_eq!((fed, rapids(&path, 34.8, 4.0).0), (0, 0), "a link feeds down to the retract plane, or a rapid is in the stock");
}

/// A pass link round a clamp ("Do not touch"), with a tool that is not
/// centre-cutting: the start of the helix of the retract plane stands where
/// several cuts opened the whole disc of the tool, and no single one its
/// core. That column is open too: the tool feeds down it and takes that
/// helix, one time at the first level.
#[test]
fn a_pass_link_reads_a_column_that_several_cuts_opened() {
    use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter, ToolGeom};
    let part = area(&[(13.456, 0.0), (10.249, 8.6), (2.708, 15.357), (-8.476, 14.682), (-18.223, 6.633), (-8.521, -3.101), (-9.709, -16.816), (2.108, -11.956), (8.239, -6.913)]);
    let ask = Ask { tool: 3.0, stepover: 1.674, stepdown: 5.0, height: 0.3, links: (Link::Retract, Link::KeepDown), entry: (Entry3D::Plunge, None), carried: 32.0, frame: (25.0, 15.0, 26.0, 35.0), blend: false };
    let tool = ToolGeom { radius: 1.5, nose_radius: 0.0, flute_len: 30.0, shank_radius: 1.5, shank_len: 20.0, holder_radius: 1.5, holder_len: 20.0 };
    let clamp = AvoidItem { label: "clamp".into(), tris: vec![], edges: vec![([4.0, 5.0, 10.0], [4.0, 9.0, 21.0])] };
    let spec = AvoidSpec { items: vec![clamp], cutter: Cutter::flat(&tool), clearance: 0.5 };
    let path = camcraft_motion::machining2d::pocket_avoid(&part, &params(&ask, false), &spec).expect("made");
    let fed = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge && m.from.z == 32.3 && m.to.z == 26.0).count();
    assert_eq!((fed, rapids(&path, 32.0, 3.0).0), (1, 0), "the links that feed down to the retract plane, and the rapids in the stock");
    assert_eq!((downs(&path, 32.0, MoveKind::Rapid), downs(&path, 32.0, MoveKind::Plunge), path.moves.len()), (2, 3, 274));
}
