//! #8648: the lift beside the tabbed levels of a 2D Contour is the last change
//! of the path, and a raised rapid is judged by all that the program judges it
//! with: the fixtures on each machine and in each frame, the "Do not touch"
//! items, and each copy of a pattern folder.
//!
//! Gate map: covers app::operation (generate, tab_lift_last, tab_stock).
//! Provenance: our own fixtures and heights; no vendor material consulted.

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{
    AddTool, CreateOperation, CreatePatternFolder, GenerateOperation, History, ImportModel, SetOperationDoNotTouch, SetStock, TagFixture,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, feature};
use camcraft_app::links::{Approach, Link, Links};
use camcraft_app::machine::{self, Machine};
use camcraft_app::machining2d::{Lead, Side, TAB_LIFT_LEFT};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{DoNotTouch, FeatureSel, GeoSel, Height, OpParams, SrcRef, Tilt};
use camcraft_app::schema::{Location, PatternKind, PatternOrder};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const OP: &str = "Contour1";
const TOOL: &str = "EM-0400-2FL";

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The heights: clearance, retract, Top Z, Bottom Z, plunge height, tilt.
struct Heights(f64, f64, f64, f64, f64, Option<Tilt>);

const PLAIN: Heights = Heights(60.0, 22.0, 20.0, 15.0, 5.0, None);

/// Two blocks with a gap from x -30 to x 30, on one stock with its top at Z 20.
/// The last level has tabs. No rapid crosses the gap at clearance.
fn parts(heights: Heights) -> (World, History) {
    let (world, mut h) = blocks();
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, SrcRef::Entity("part".into()), contour(heights, 2)).expect("contour"));
    (world, h)
}

fn blocks() -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    let mut f: Vec<Triangle> = cube(p(-50.0, 30.0, 0.0), p(-30.0, 50.0, 20.0)).facets.to_vec();
    f.extend(cube(p(30.0, 30.0, 0.0), p(50.0, 50.0, 20.0)).facets.iter().cloned());
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    let stock = StockShape::Box { dx: 120.0, dy: 40.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, stock, Location { pos: p(0.0, 40.0, 0.0), ..Default::default() }).expect("stock"));
    let mut tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    // The holder: 30 mm wide, from 40 to 90 mm over the tip.
    (tool.flute_len, tool.shank_len, tool.shank_d, tool.holder_d, tool.holder_len) = (15.0, 25.0, 4.0, 30.0, 50.0);
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    (world, h)
}

fn contour(Heights(clearance, retract, top, bottom, plunge_height, tilt): Heights, tab_count: u32) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(clearance),
        retract_z: Height::fixed(retract),
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 1.5 },
        tolerance: 0.01,
        tab_count,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt,
        links: Links {
            level: Link::Retract,
            pass: Link::Retract,
            approach: Approach { plunge_height, plunge_feed: 60.0, ..Links::PLANAR.approach },
            ..Links::PLANAR
        },
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn made(world: &World, h: &mut History) -> Toolpath {
    h.execute(world, GenerateOperation::new(world, OP).expect("generate"));
    model::toolpath_of(world, &model::find_by_name(world, OP).expect("op")).expect("generated").path
}

fn solid(world: &World, name: &str, lo: Point3, hi: Point3) {
    let e = model::spawn(world, name);
    model::set_facets(world, &e, cube(lo, hi).facets.to_vec().into());
    model::set_rev(world, &e, 1);
}

fn fixture(world: &World, h: &mut History, lo: Point3, hi: Point3) {
    solid(world, "Clamp", lo, hi);
    h.execute(world, TagFixture::new(world, "Clamp", None).expect("tagged"));
}

/// Protect each face of these boxes with a clearance of one millimetre.
fn protect(world: &World, h: &mut History, boxes: &[(Point3, Point3)]) {
    let mut picks = Vec::new();
    for (i, &(lo, hi)) in boxes.iter().enumerate() {
        let name = format!("Item{i}");
        solid(world, &name, lo, hi);
        let faces = feature::features_of_facets(&cube(lo, hi).facets).faces;
        picks.extend(faces.iter().map(|f| GeoSel { entity: name.clone(), feature: FeatureSel::Face(f.id) }));
    }
    h.execute(world, SetOperationDoNotTouch::new(world, OP, DoNotTouch { clearance: 1.0, picks }).expect("protected"));
}

fn across(m: &&Move) -> bool {
    m.kind == MoveKind::Rapid && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6
}

/// The planes of the rapids over the middle of the gap.
fn gap(t: &Toolpath) -> Vec<f64> {
    t.moves.iter().filter(across).filter(|m| m.from.x.min(m.to.x) < 0.0 && m.from.x.max(m.to.x) > 0.0).map(|m| m.from.z.min(m.to.z)).collect()
}

fn stays(t: &Toolpath, word: &str) {
    let planes = gap(t);
    assert!(!planes.is_empty() && planes.iter().all(|z| (z - 22.0).abs() < 1e-6), "{word}: the rapids stay at Z 22: {planes:?}");
    assert!(t.notes.iter().any(|n| n == TAB_LIFT_LEFT), "{word}: {:?}", t.notes);
}

/// The holder ends 90 mm over the tip: at Z 112 now, at Z 115 when raised.
const LOW: f64 = 113.5;

#[test]
fn a_raised_rapid_clears_the_fixtures_on_each_machine_and_in_a_frame() {
    let level = Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 0.0, origin: [0.0; 3] });
    for (word, mill_turn, tilt) in [("mill", false, None), ("mill-turn", true, None), ("frame", false, level)] {
        let (world, mut h) = parts(Heights(60.0, 22.0, 20.0, 15.0, 5.0, tilt));
        if mill_turn {
            machine::set(&world, "mt.mch", Some(&Machine { kind: Some("mill-turn".into()), ..Default::default() }));
        }
        let free = gap(&made(&world, &mut h));
        assert!(free.iter().any(|z| (z - 25.0).abs() < 1e-6), "{word}: raised with no fixture: {free:?}");
        fixture(&world, &mut h, p(-1.0, -40.0, LOW), p(1.0, 120.0, 118.0));
        stays(&made(&world, &mut h), word);
    }
}

/// An item that the raised holder clears by the clearance and no more: the later
/// link over the items must not lay the rapid again. And an item at copy 2 only.
#[test]
fn a_raised_rapid_clears_the_items_with_the_gap_and_at_each_copy() {
    let (world, mut h) = parts(PLAIN);
    protect(&world, &mut h, &[(p(-1.0, 36.0, 116.01), p(1.0, 60.0, 118.0))]);
    stays(&made(&world, &mut h), "gap");

    let (world, mut h) = parts(PLAIN);
    let kind = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 2, spacing: 400.0 };
    h.execute(&world, CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &[OP.to_owned()]).expect("folder"));
    let free = gap(&made(&world, &mut h));
    assert!(free.iter().any(|z| (z - 25.0).abs() < 1e-6), "raised at the two copies: {free:?}");
    protect(&world, &mut h, &[(p(-1.0, 436.0, LOW), p(1.0, 460.0, 118.0))]);
    stays(&made(&world, &mut h), "copy 2");
}

/// The link goes over the clamp at Z 65. There the holder meets the first item,
/// and the tool goes over the second one too. Raised to Z 100 first, it would
/// clear the two, and the height of that link would be lost.
#[test]
fn the_links_over_the_items_come_before_the_lift() {
    let (world, mut h) = parts(Heights(125.0, 22.0, 20.0, 15.0, 80.0, None));
    fixture(&world, &mut h, p(-5.0, 10.0, 20.0), p(5.0, 70.0, 60.0));
    protect(&world, &mut h, &[(p(-1.0, 60.0, 113.5), p(1.0, 62.0, 114.0)), (p(-1.0, 36.0, 192.5), p(1.0, 70.0, 193.0))]);
    let t = made(&world, &mut h);
    let planes = gap(&t);
    assert!(planes.last().is_some_and(|&z| z >= 194.0), "over the second item: {planes:?}");
}

/// The feed down to the plane that the rapid had is not faster than the entry.
/// The stock ends at Z 20, and the hops between the tall tabs are at Z 15.02.
#[test]
fn the_added_plunge_takes_the_feed_of_the_entry() {
    let (world, mut h) = blocks();
    let mut params = contour(Heights(60.0, 15.02, 15.0, 10.0, 5.0, None), 2);
    if let OpParams::Contour { tab_height, .. } = &mut params {
        *tab_height = 5.0;
    }
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, SrcRef::Entity("part".into()), params).expect("contour"));
    let t = made(&world, &mut h);
    let added: Vec<_> = t.moves.iter().filter(|m| m.kind == MoveKind::Plunge && (m.from.z, m.to.z) == (20.0, 15.02)).collect();
    assert!(!added.is_empty() && added.iter().all(|m| m.feed == Some(60.0)), "{added:?}");
}

/// The note of the link over the clamp has the height of that link. The rapid
/// crosses higher, and a second note says at what height.
#[test]
fn a_note_has_the_height_of_the_raised_rapid() {
    let (world, mut h) = parts(Heights(60.0, 22.0, 20.0, 15.0, 12.0, None));
    fixture(&world, &mut h, p(-5.0, 10.0, 20.0), p(5.0, 70.0, 24.0));
    let t = made(&world, &mut h);
    assert!(gap(&t).iter().any(|z| (z - 32.0).abs() < 1e-6), "{:?}", gap(&t));
    assert!(t.notes.iter().any(|n| n.contains("raised over the workholding") && n.contains("Z 29.000")), "{:?}", t.notes);
    assert!(t.notes.iter().any(|n| n.contains("beside the tabbed levels cross at Z 32.000")), "{:?}", t.notes);
}
