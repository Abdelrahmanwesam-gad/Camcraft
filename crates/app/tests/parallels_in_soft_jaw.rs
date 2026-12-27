//! #9470: a pair of parallels whose bar stands in a soft jaw holds the post,
//! and the text names the pair and the jaw. A pair between the soft jaws, or
//! beside a short one, gives no finding.
//! Provenance: our own fixtures over plain vise practice.
//! Gate map: covers app::seat_check, app::accessory, app::vise_grip,
//! app::posting.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, ConfirmHang, CreateOperation, GenerateOperation, History,
    InsertAccessory, InsertVise, MoveFixture, SeatFixture, SetStock, VisePlacement,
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
/// The stock: 60 x 44 x 15, on parallels of 15.
const TALL: f64 = 15.0;
const UNDER: f64 = 15.0;
const HALF: f64 = 22.0;
/// Each soft jaw: 20 thick, as high as the parallels and 10 mm of the part.
const THICK: f64 = 20.0;
const TURNED: [f64; 4] = [0.0, 0.0, 1.0, 0.0];

struct Job {
    world: World,
    h: History,
    vise: String,
    /// The frame of the vise: X and Y of the middle of the stock, Z of its floor.
    floor: f64,
}

/// The stock between two soft jaws of `width` in a vise, both on its floor.
/// `nest`: cut into each jaw.
fn job(size: &str, width: f64, nest: Option<&Nest>) -> Job {
    let world = new_world();
    let mut h = History::default();
    let at = Location {
        pos: Point3::ZERO,
        ..Default::default()
    };
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 60.0,
                dy: 2.0 * HALF,
                dz: TALL,
            },
            at,
        )
        .expect("stock"),
    );
    // The box stands on Z0.
    let low = 0.0;
    let opening = 2.0 * (HALF + THICK);
    let p = vise::size(size)
        .expect(size)
        .half_open()
        .with_opening(opening);
    // The frame of a vise with a fixed jaw is at that jaw.
    let y = if size == FIXED { 0.5 * opening } else { 0.0 };
    let floor = low - UNDER;
    let place = Location {
        pos: Point3::new(0.0, y, floor),
        ..Default::default()
    };
    let cmd = InsertVise::new(&world, &p, None, VisePlacement::At(place)).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    let mut j = Job {
        world,
        h,
        vise,
        floor,
    };
    for side in [1.0, -1.0] {
        let spec = JawSpec {
            nest: nest.cloned(),
            ..Default::default()
        };
        let soft = Accessory::SoftJaw {
            width,
            height: UNDER + 10.0,
            thickness: THICK,
            spec,
        };
        let mut at = Location {
            pos: Point3::new(0.0, side * HALF, floor),
            ..Default::default()
        };
        if side < 0.0 {
            at.rot = TURNED;
        }
        j.insert(&soft, at);
    }
    j
}

impl Job {
    fn insert(&mut self, what: &Accessory, at: Location) -> String {
        let cmd = InsertAccessory::new(&self.world, what, None, AccessoryPlacement::At(at))
            .expect("accessory");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    /// Two bars of 5 mm, `wide` over all, at `y` across the jaws.
    fn pair(&mut self, wide: f64, y: f64) -> String {
        self.pair_at(
            wide,
            60.0,
            Location {
                pos: Point3::new(0.0, y, self.floor),
                ..Default::default()
            },
        )
    }

    fn pair_at(&mut self, wide: f64, length: f64, at: Location) -> String {
        self.insert(
            &Accessory::Parallels {
                height: UNDER,
                thickness: 5.0,
                length,
                spacing: wide - 10.0,
            },
            at,
        )
    }

    fn found(&self) -> Vec<(Level, String)> {
        seat_check::findings(&self.world)
            .into_iter()
            .map(|f| (f.level, f.what))
            .collect()
    }

    /// The one hold, in words.
    fn hold(&self) -> String {
        let mut found = self.found();
        assert!(
            found.len() == 1 && found[0].0 == Level::Hold,
            "one hold: {found:?}"
        );
        found.remove(0).1
    }

    /// What the post says of a 6 mm through hole at `y`.
    fn hole(&mut self, y: f64) -> Result<String, String> {
        let tool = catalog()
            .into_iter()
            .find(|(n, _)| *n == "DR-0600")
            .map(|(_, t)| t)
            .expect("catalog");
        self.h.execute(
            &self.world,
            AddTool::new(&self.world, "DR-0600", tool).expect("tool"),
        );
        let low = self.floor + UNDER;
        let params = OpParams::Drill {
            break_through: Some(0.5),
            break_through_from: Default::default(),
            clearance_z: Height::fixed(low + TALL + 30.0),
            retract_z: Some(Height::fixed(low + TALL + 4.0)),
            top_z: Height::fixed(low + TALL),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 180.0,
            plunge_feed: 180.0,
            holes: vec![Hole {
                xy: Point2::new(0.0, y),
                radius: 3.0,
                entry_z: low + TALL,
                floor_z: low,
                through: true,
                stepped: false,
            }],
            cross: Vec::new(),
            picks: Default::default(),
            deep_peck: None,
        };
        self.h.execute(
            &self.world,
            CreateOperation::new(&self.world, "Drill1", "DR-0600", SrcRef::Stock, params)
                .expect("drill"),
        );
        self.h.execute(
            &self.world,
            GenerateOperation::new(&self.world, "Drill1").expect("path"),
        );
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }
}

/// The job of the issue: the drawn bar is 22 mm in the soft jaw, and the hole
/// goes where the real one stands.
#[test]
fn a_pair_in_a_soft_jaw_holds_the_post() {
    for size in [FIXED, CENTRED] {
        for side in [1.0, -1.0] {
            let mut j = job(size, 100.0, None);
            let pair = j.pair(2.0 * HALF, side * 21.999);
            let said = j.hold();
            assert!(
                said.contains(&pair) && said.contains("21.999 mm in the soft jaw"),
                "{size}, {side}: {said}"
            );
            let why = j.hole(-side * 15.5).expect_err("the post went through");
            assert!(
                why.contains(&pair) && why.contains("in the soft jaw"),
                "{size}, {side}: {why}"
            );
        }
    }
}

/// The right place: no finding. A hole in the middle posts, one in a bar does not.
#[test]
fn a_pair_between_the_soft_jaws_is_no_finding() {
    for size in [FIXED, CENTRED] {
        for (wide, y) in [(44.0, 0.0), (34.0, 0.0), (34.0, 5.0), (34.0, -5.0)] {
            let mut j = job(size, 100.0, None);
            j.pair(wide, y);
            assert!(
                j.found().is_empty(),
                "{size}, {wide} at {y}: {:?}",
                j.found()
            );
            let program = j.hole(0.0).expect("clear of the pair");
            assert!(program.contains("M30"), "{size}, {wide} at {y}");
        }
        let mut j = job(size, 100.0, None);
        j.pair(44.0, 0.0);
        let why = j.hole(15.5).expect_err("the hole is in a bar");
        assert!(why.contains("strikes a fixture"), "{size}: {why}");
    }
}

/// The hold starts at the tolerance, on each side.
#[test]
fn the_hold_starts_at_the_face_of_the_soft_jaw() {
    for size in [FIXED, CENTRED] {
        for (y, held) in [
            (5.01, false),
            (-5.01, false),
            (5.05, true),
            (-5.05, true),
            (6.0, true),
            (-6.0, true),
        ] {
            let mut j = job(size, 100.0, None);
            j.pair(34.0, y);
            assert_eq!(
                !j.found().is_empty(),
                held,
                "{size}, a pair of 34 at {y}: {:?}",
                j.found()
            );
        }
    }
}

/// Bars across the jaws carry nothing in the way that the checks read them.
#[test]
fn a_pair_that_runs_across_the_soft_jaws_is_held() {
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let mut j = job(CENTRED, 100.0, None);
    let at = Location {
        pos: Point3::new(0.0, 0.0, j.floor),
        rot: [0.0, 0.0, half, half],
    };
    let pair = j.pair_at(40.0, 40.0, at);
    let said = j.hold();
    assert!(
        said.contains(&pair) && said.contains("do not run along its jaws"),
        "{said}"
    );
    assert!(j.hole(0.0).is_err(), "the post went through");
}

/// A short soft jaw stops nothing beside it: there the vise's own jaw does.
#[test]
fn a_pair_beside_a_short_soft_jaw_is_read_against_the_vise() {
    for (y, held) in [(0.0, None), (15.0, None), (30.0, Some("in a jaw"))] {
        let mut j = job(CENTRED, 40.0, None);
        j.pair(44.0, 0.0);
        let at = Location {
            pos: Point3::new(40.0, y, j.floor),
            ..Default::default()
        };
        let short = j.pair_at(34.0, 20.0, at);
        let found = j.found();
        match held {
            None => assert!(found.is_empty(), "at {y}: {found:?}"),
            Some(word) => assert!(
                found.len() == 1 && found[0].1.contains(word) && found[0].1.contains(&short),
                "at {y}: {found:?}"
            ),
        }
    }
}

/// A nest is cut from the top, so a bar on the floor of the vise still meets
/// the steel under it.
#[test]
fn a_pair_in_a_jaw_with_a_nest_is_held() {
    let nest = Nest {
        shape: NestShape::Circle {
            diameter: 20.0,
            centre: [0.0, 0.0],
        },
        depth: 5.0,
        clearance: 0.0,
    };
    let mut j = job(CENTRED, 100.0, Some(&nest));
    let pair = j.pair(44.0, 10.0);
    let said: Vec<String> = j
        .found()
        .into_iter()
        .filter(|f| f.0 == Level::Hold)
        .map(|f| f.1)
        .collect();
    assert!(
        said.iter()
            .any(|w| w.contains(&pair) && w.contains("10.000 mm in the soft jaw")),
        "{said:?}"
    );
}

/// A gap under the part and a pair in a soft jaw: the word that the part
/// hangs does not cover it, and the seat does not move the pair by itself.
#[test]
fn no_word_and_no_seat_covers_a_pair_in_a_soft_jaw() {
    let mut j = job(CENTRED, 100.0, None);
    let pair = j.pair(44.0, 21.999);
    // The vise and the pair, 2 mm lower.
    for (name, y) in [(j.vise.clone(), 0.0), (pair, 21.999)] {
        let pos = Point3::new(0.0, y, j.floor - 2.0);
        let down = Location { pos, ..Default::default() };
        let down = MoveFixture::locating(&j.world, &name, down).expect("down");
        j.h.execute(&j.world, down);
    }
    let said = j.hold();
    assert!(said.contains("in the soft jaw"), "{said}");
    assert!(
        seat_check::findings(&j.world)
            .iter()
            .all(|f| f.hang.is_none()),
        "a word is offered"
    );
    assert!(
        ConfirmHang::new(&j.world, &j.vise).is_err(),
        "the word was taken"
    );
    let why = SeatFixture::new(&j.world, &j.vise)
        .err()
        .expect("the seat went through")
        .to_string();
    assert!(
        why.contains("stand the parallels between the jaws"),
        "{why}"
    );
}
