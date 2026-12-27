//! #9392: Setup1 cuts the top of a plate of 24 x 80 x 30 with a row of slots, so that
//! cusps stand between them, and Setup2 stands the plate on its edge. The tops of the
//! cusps are a side of the stock there. They can stand between two grid lines, and the
//! rapid law read each line at its centre only: a drill that went along that side at
//! rapid, up to 0.2 mm in the cusps, had no finding, and the job posted. The drill, its
//! shank and its holder have one diameter, so the cutter alone is in question.
//!
//! Provenance: the job of the issue, our own synthetic fixture; no vendor material.
//!
//! Gate map (#9392): covers app::rest (cut_side, round_rim), camcraft_sim::stock_sim
//! (side_reach), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind};
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::{catalog_tool, drill, long_mill, slot};

/// The width of the plate, across the slots.
const WIDE: f64 = 24.0;

/// Slots along Y with a ball of 12 mm, one beside the other over the whole plate.
struct Cusps {
    /// From slot to slot, mm.
    step: f64,
    /// All slots together, along X.
    shift: f64,
    /// The height of the cusp tops.
    top: f64,
}

impl Cusps {
    /// The plate on its edge in Setup2.
    fn world(&self) -> (World, History) {
        let w = camcraft_app::world::new_world();
        let mut h = History::default();
        let d = 12.0;
        let sag = 6.0 - (36.0 - self.step * self.step / 4.0).sqrt();
        h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: WIDE, dy: 80.0, dz: 30.0 }, Default::default()).expect("stock"));
        let thin = Tool { diameter: d, flute_len: 50.0, shank_d: d, shank_len: 30.0, holder_d: d, holder_len: 25.0, ..catalog_tool("DR-0600") };
        let ball = Tool { kind: ToolKind::BallNose, diameter: d, corner_r: 6.0, shank_d: d, ..long_mill() };
        for (name, tool) in [("Drill", thin), ("Ball", ball)] {
            h.execute(&w, AddTool::new(&w, name, tool).expect("tool"));
        }
        h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-10.0, -20.0, 0.0), Point3::new(10.0, 20.0, 6.0))));
        for i in 0..=((36.0 / self.step) as i32) {
            let at = -18.0 + self.shift + self.step * f64::from(i);
            let mut p = slot(at, d);
            let OpParams::Slot { a, b, top_z, bottom_z, floor_radius, .. } = &mut p else { panic!("a slot") };
            (*a, *b, *floor_radius) = (Point2::new(at, -55.0), Point2::new(at, 55.0), 6.0);
            (*top_z, *bottom_z) = (Height::fixed(30.0), Height::fixed(self.top - sag));
            let name = format!("Cut{i}");
            h.execute(&w, CreateOperation::new(&w, &name, "Ball", SrcRef::Stock, p).expect("cut"));
            h.execute(&w, GenerateOperation::new(&w, &name).expect("cut path"));
        }
        h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&w, AlignPartToSetup::angles(&w, "Setup2", [90.0, 0.0, 0.0]).expect("turn"));
        h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
        (w, h)
    }

    /// Each hop of `in_it` mm in the cusp tops is held, and each one of `clear` posts.
    fn row(&self, in_it: &[f64], clear: &[f64]) {
        let (w, mut h) = self.world();
        // The clear ones first: a finding of one operation holds the post of all.
        for (n, deep) in clear.iter().map(|c| -c).chain(in_it.iter().copied()).enumerate() {
            // The part turns about its centre at Z3.
            let out = self.top - 3.0 + 6.0 - deep;
            let mut params = drill(0.0, 12.0, 6.0);
            let OpParams::Drill { holes, .. } = &mut params else { panic!("a drill") };
            for (hole, t) in holes.iter_mut().zip([-30.0, 30.0]) {
                hole.xy = Point2::new(t, -out);
            }
            let name = format!("Drill{n}");
            h.execute(&w, CreateOperation::new(&w, &name, "Drill", SrcRef::Entity("part".into()), params).expect("drill"));
            h.execute(&w, GenerateOperation::new(&w, &name).expect("drill path"));
            let tp = model::toolpath_of(&w, &model::find_by_name(&w, &name).expect("op")).expect("path");
            let named = tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. }));
            let post = posting::post_setup_unwritten(&w).map(|_| ()).map_err(|e| format!("{e:?}"));
            let what = format!("step {}, shift {}, top Z{}: {deep} mm in: {:?}, {post:?}", self.step, self.shift, self.top, tp.warnings);
            assert_eq!(named, deep > 0.0, "{what}");
            assert_eq!(post.is_err(), deep > 0.0, "{what}");
        }
    }
}

/// The rows of the issue that posted, and a clear hop at each.
#[test]
fn a_rapid_into_the_cusps_is_held() {
    for (step, shift) in [(6.0, 0.0), (6.0, 0.5), (6.0, 0.625), (3.0, 0.0), (3.0, 0.625)] {
        Cusps { step, shift, top: 28.0 }.row(&[0.05, 0.1, 0.2], &[0.05]);
    }
}

/// The place of the cusp tops in their cell: half a cell on the side does not hold each.
/// At 28.3 and 28.4 the body keeps a column up to 0.2 mm past the tops, and no side moves
/// in from its columns: a hop is clear only past that column.
#[test]
fn the_cusps_are_held_at_each_height() {
    for i in 1..8 {
        let clear = if matches!(i, 3 | 4) { 0.25 } else { 0.05 };
        Cusps { step: 6.0, shift: 0.625, top: 28.0 + 0.1 * f64::from(i) }.row(&[0.05, 0.15], &[clear]);
    }
}

/// Two cells from cusp to cusp: each grid line reads the same height.
#[test]
fn close_cusps_are_held() {
    Cusps { step: 1.5, shift: 0.625, top: 28.0 }.row(&[0.02], &[0.05]);
}
