//! #9499: a block that stands in a soft jaw holds the post, and the text names
//! the block and the soft jaw. A block between the soft jaws, also one that is
//! turned, gives no finding.
//!
//! The limit #9499 names: in a vise with no soft jaws the seat check reads the
//! jaws of the vise itself, and how far a bar of parallels stands in them
//! (#9447); a block there is not read the same way. That path is
//! `seat_check_vise`, and checking blocks against the jaws of a plain vise is
//! other work, named here as the limit of this fix.
//! Provenance: our own fixtures over plain vise practice.
//! Gate map: covers app::seat_check, app::accessory, app::vise_grip,
//! app::posting.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, CreateOperation, GenerateOperation, History, InsertAccessory, InsertVise, SetStock, VisePlacement,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, Level};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise;
use camcraft_app::world::new_world;

const FIXED: &str = "6 in";
const CENTRED: &str = "125 mm self-centering";
/// The stock: 60 x 44 x 15 on Z0, as high as the parallels it would stand on.
const TALL: f64 = 15.0;
const UNDER: f64 = 15.0;
const HALF: f64 = 22.0;
/// Each soft jaw: 20 thick, as high as the stock and 10 mm of it.
const THICK: f64 = 20.0;

struct Job {
    world: World,
    h: History,
    vise: String,
    quarter: bool,
}

/// The stock between two soft jaws of `width`, on the floor of a vise.
fn job(size: &str, width: f64, quarter: bool) -> Job {
    let world = new_world();
    let mut h = History::default();
    let (dx, dy) = if quarter { (2.0 * HALF, 60.0) } else { (60.0, 2.0 * HALF) };
    let at = Location { pos: Point3::ZERO, ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz: TALL }, at).expect("stock"));
    let opening = 2.0 * (HALF + THICK);
    let p = vise::size(size).expect(size).half_open().with_opening(opening);
    let mut j = Job { world, h, vise: String::new(), quarter };
    // The frame of a vise with a fixed jaw is at that jaw.
    let y = if size == FIXED { 0.5 * opening } else { 0.0 };
    let cmd = InsertVise::new(&j.world, &p, None, VisePlacement::At(j.spot(0.0, y, 0.0, 0.0))).expect("vise");
    j.vise = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    for (side, deg) in [(1.0, 0.0), (-1.0, 180.0)] {
        let soft = Accessory::SoftJaw { width, height: UNDER + 10.0, thickness: THICK, spec: JawSpec::default() };
        let at = j.spot(0.0, side * HALF, 0.0, deg);
        j.insert(&soft, at);
    }
    j
}

impl Job {
    /// `x` along the jaws from the middle of the stock, `y` across them, `up`
    /// over the floor of the vise, turned by `deg`.
    fn spot(&self, x: f64, y: f64, up: f64, deg: f64) -> Location {
        let z = up - UNDER;
        let (pos, deg) = if self.quarter { (Point3::new(-y, x, z), deg + 90.0) } else { (Point3::new(x, y, z), deg) };
        let half = 0.5 * deg.to_radians();
        Location { pos, rot: [0.0, 0.0, half.sin(), half.cos()] }
    }

    fn insert(&mut self, what: &Accessory, at: Location) -> String {
        let cmd = InsertAccessory::new(&self.world, what, None, AccessoryPlacement::At(at)).expect("accessory");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    /// A block of `length` x `width` on the floor of the vise, as high as the
    /// parallels it stands in for.
    fn block(&mut self, length: f64, width: f64, at: Location) -> String {
        self.insert(&Accessory::Block { length, width, height: UNDER }, at)
    }

    fn found(&self) -> Vec<(Level, String)> {
        seat_check::findings(&self.world).into_iter().map(|f| (f.level, f.what)).collect()
    }

    /// The one hold, in words.
    fn hold(&self) -> String {
        let mut found = self.found();
        assert!(found.len() == 1 && found[0].0 == Level::Hold, "one hold: {found:?}");
        found.remove(0).1
    }

    /// What the post says of a 6 mm through hole at `y` across the jaws.
    fn hole(&mut self, y: f64) -> Result<String, String> {
        let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
        self.h.execute(&self.world, AddTool::new(&self.world, "DR-0600", tool).expect("tool"));
        let at = self.spot(0.0, y, UNDER, 0.0).pos;
        let xy = Point2::new(at.x, at.y);
        let params = OpParams::Drill {
            break_through: Some(0.5),
            break_through_from: Default::default(),
            clearance_z: Height::fixed(TALL + 30.0),
            retract_z: Some(Height::fixed(TALL + 4.0)),
            top_z: Height::fixed(TALL),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 180.0,
            plunge_feed: 180.0,
            holes: vec![Hole { xy, radius: 3.0, entry_z: TALL, floor_z: 0.0, through: true, stepped: false }],
            cross: Vec::new(),
            picks: Default::default(),
            deep_peck: None,
        };
        self.h.execute(&self.world, CreateOperation::new(&self.world, "Drill1", "DR-0600", SrcRef::Stock, params).expect("drill"));
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Drill1").expect("path"));
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }
}

/// The job of the issue: the block is 6 mm in the soft jaw, and the hole goes
/// where the real one stands. A cut that clears the drawn block can go into the
/// real one, so the post is held and the text names the block and the jaw.
#[test]
fn a_block_that_stands_in_a_soft_jaw_holds_the_post() {
    for (size, quarter) in [(FIXED, false), (CENTRED, false), (FIXED, true), (CENTRED, true)] {
        for side in [1.0, -1.0] {
            let case = format!("{size}, side {side}, turned {quarter}");
            let mut j = job(size, 100.0, quarter);
            let block = j.block(30.0, 8.0, j.spot(0.0, side * 24.0, 0.0, 0.0));
            let said = j.hold();
            assert!(said.contains(&block) && said.contains("6.000 mm in the soft jaw"), "{case}: {said}");
            let why = j.hole(-side * 15.5).expect_err("the post went through");
            assert!(why.contains(&block) && why.contains("in the soft jaw"), "{case}: {why}");
        }
    }
}

/// A block turned across the jaws and drawn in is read the same way: its
/// length now reaches across, so it stands 17 mm in the soft jaw.
#[test]
fn a_turned_block_that_stands_in_a_soft_jaw_holds_the_post() {
    let mut j = job(CENTRED, 100.0, false);
    let block = j.block(30.0, 8.0, j.spot(0.0, 24.0, 0.0, 90.0));
    let said = j.hold();
    assert!(said.contains(&block) && said.contains("17.000 mm in the soft jaw"), "{said}");
}

/// The right place: no finding, also for a block that is turned. A hole beside
/// the block that lies along the jaws posts.
#[test]
fn a_block_between_the_soft_jaws_is_no_finding() {
    for (size, quarter) in [(FIXED, false), (CENTRED, false), (FIXED, true), (CENTRED, true)] {
        for (length, width, deg) in [(30.0, 8.0, 0.0), (30.0, 8.0, 90.0), (40.0, 8.0, 90.0)] {
            let case = format!("{size}, {length} x {width} at {deg}, turned {quarter}");
            let mut j = job(size, 100.0, quarter);
            j.block(length, width, j.spot(0.0, 0.0, 0.0, deg));
            assert!(j.found().is_empty(), "{case}: {:?}", j.found());
            if deg == 0.0 {
                assert!(j.hole(15.5).expect("clear of the block").contains("M30"), "{case}");
            }
        }
    }
}

/// #9669: a rotated block whose centre stands past the jaws is not lost. Its
/// footprint reaches the soft jaw, so the hold names the block.
#[test]
fn reviewer_9669_rotated_block_with_centre_past_the_jaw_is_not_lost() {
    let mut j = job(CENTRED, 100.0, false);
    j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
    let block = j.block(80.0, 8.0, j.spot(0.0, 45.0, 0.0, 90.0));
    let found = j.found();
    let posted = j.hole(-15.5);
    assert!(found.iter().any(|(level, what)| *level == Level::Hold && what.contains(&block)),
        "block={block}, findings={found:?}, post={posted:?}");
}

/// #9669: a block with no stock over it is kept for the reading of its place,
/// as a spare pair is: the deeper it stands in the jaw, the sooner the stock
/// ends, and the post must not go through.
#[test]
fn a_block_wholly_in_the_soft_jaw_holds_the_post() {
    for y in [26.1, 30.0, 32.0, 38.0] {
        let mut j = job(CENTRED, 100.0, false);
        j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
        let block = j.block(30.0, 8.0, j.spot(0.0, y, 0.0, 0.0));
        let found = j.found();
        assert!(found.iter().any(|(l, what)| *l == Level::Hold && what.contains(&block)), "at {y}: {found:?}");
        assert!(j.hole(-15.5).is_err(), "at {y}: the post went through");
    }
}

/// Review 6531925664, BLOCKER 1: the selection reads a block by its real
/// corners, not by its centre and nominal length, so the same steel is read
/// whichever way its sizes are typed.
#[test]
fn a_block_that_reaches_a_soft_jaw_from_its_end_holds_the_post() {
    for (length, width, soft, x, deg) in [(80.0, 8.0, 100.0, 85.0, 0.0), (8.0, 80.0, 100.0, 85.0, 90.0), (50.0, 50.0, 125.0, 90.0, 45.0)] {
        let mut j = job(CENTRED, soft, false);
        j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
        let block = j.block(length, width, j.spot(x, 32.0, 0.0, deg));
        let found = j.found();
        assert!(found.iter().any(|(l, what)| *l == Level::Hold && what.contains(&block)), "{length} x {width} at {deg}: {found:?}");
        assert!(j.hole(-15.5).is_err(), "{length} x {width} at {deg}: the post went through");
    }
}

/// Review 6531925664, BLOCKER 2: a block that lies on its side is read by the
/// box of its eight corners, and the post is held.
#[test]
fn a_block_on_its_side_in_the_soft_jaw_steel_holds_the_post() {
    let mut j = job(CENTRED, 100.0, false);
    j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
    let q = std::f64::consts::FRAC_PI_4;
    let at = Location { pos: Point3::new(0.0, 38.0, -11.0), rot: [q.sin(), 0.0, 0.0, q.cos()] };
    let block = j.block(30.0, 8.0, at);
    let found = j.found();
    assert!(
        found.iter().any(|(l, what)| *l == Level::Hold && what.contains(&block) && what.contains("16.000 mm in the soft jaw")),
        "{found:?}"
    );
    assert!(j.hole(-15.5).is_err(), "the post went through");
}

/// Review 6531925664, SHOULD-FIX: a block that stands on top of a soft jaw
/// stands over the vise's jaw too; it names no depth in steel it does not
/// touch, and the post goes through.
#[test]
fn a_block_on_top_of_a_soft_jaw_is_no_finding() {
    for y in [40.0, 32.0] {
        let mut j = job(CENTRED, 100.0, false);
        j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
        j.block(30.0, 8.0, j.spot(0.0, y, 25.0, 0.0));
        assert!(j.found().is_empty(), "at {y}: {:?}", j.found());
        assert!(j.hole(15.5).expect("the post was held").contains("M30"), "at {y}");
    }
}