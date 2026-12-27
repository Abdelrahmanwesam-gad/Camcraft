//! Parallels fitted under the stock in a built-in vise stand against the two
//! jaw faces, for a vise with a fixed jaw and for a self-centring one, whose
//! frame has its origin at a different place. A through drill beside the pair
//! posts, and a drill that goes into it is refused, at each quarter turn.
//! Provenance: our own fixtures over plain vise practice.
//! Gate map: covers app::accessory, app::commands::accessory, app::vise_grip,
//! app::posting, app::project.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, CreateOperation, DeleteFixture, GenerateOperation, History, InsertAccessory, InsertVise, MoveFixture,
    SeatFixture, SetStock, VisePlacement,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, quat_conjugate, quat_rotate_point};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, Level};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise::{self, ViseParams};
use camcraft_app::world::new_world;
use camcraft_app::{fixture, model, posting, project};

const FIXED: &str = "6 in";
const CENTRED: &str = "125 mm self-centering";
const TURNS: [f64; 4] = [0.0, 90.0, 180.0, 270.0];
/// The stock of each job: 60 x 44 x 15.
const TALL: f64 = 15.0;
/// How far it stands over the jaws.
const ABOVE: f64 = 11.0;

struct Job {
    world: World,
    h: History,
    vise: String,
}

/// The stock `dx` x `dy` with its middle at `mid`, and vise `size` there.
fn job(size: &str, (dx, dy): (f64, f64), mid: (f64, f64), place: VisePlacement) -> Job {
    let world = new_world();
    let mut h = History::default();
    let stock = Location { pos: Point3::new(mid.0, mid.1, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz: TALL }, stock).expect("stock"));
    let mut p = vise::size(size).expect(size).half_open();
    if let VisePlacement::At(_) = place {
        p = p.with_opening(dx);
    }
    let cmd = InsertVise::new(&world, &p, None, place).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    Job { world, h, vise }
}

impl Job {
    fn pose(&self, name: &str) -> Location {
        model::transform_of(&self.world, &model::find_by_name(&self.world, name).expect(name)).unwrap_or_default()
    }

    fn params(&self) -> ViseParams {
        let e = model::find_by_name(&self.world, &self.vise).expect("vise");
        fixture::def_of(&self.world, &e).and_then(|d| d.vise).expect("a built-in vise")
    }

    fn pair(&self, thickness: f64) -> Result<InsertAccessory, String> {
        let par = Accessory::default_of("parallels").expect("kind").with_dim("thickness", thickness).expect("dim");
        let under = AccessoryPlacement::UnderStockInVise { vise: self.vise.clone(), above: ABOVE };
        InsertAccessory::new(&self.world, &par, None, under).map_err(|e| e.to_string())
    }

    /// The pair, fitted and placed.
    fn fitted(&mut self, thickness: f64) -> String {
        let cmd = self.pair(thickness).expect("fits");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    /// The four faces of the pair across the frame of the vise, from the
    /// steel that the checks read.
    fn faces(&self, name: &str) -> Vec<f64> {
        let at = self.pose(&self.vise);
        let inv = quat_conjugate(at.rot);
        let e = model::find_by_name(&self.world, name).expect(name);
        let mut ys: Vec<f64> = model::world_facets(&self.world, &e)
            .expect("steel")
            .iter()
            .flat_map(|t| [t.a, t.b, t.c])
            .map(|p| quat_rotate_point(inv, p - at.pos).y)
            .collect();
        ys.sort_by(f64::total_cmp);
        ys.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        ys
    }

    /// The faces of the jaws across the frame of the vise, from its steel:
    /// the ends of the air round the middle of the stock, half way up a jaw.
    fn jaw_faces(&self, mid: (f64, f64)) -> [f64; 2] {
        let at = self.pose(&self.vise);
        let e = model::find_by_name(&self.world, &self.vise).expect("vise");
        let mesh = camcraft_sim::fixture_mesh::FixtureMesh::build(&model::world_facets(&self.world, &e).expect("steel")).expect("mesh");
        let inv = quat_conjugate(at.rot);
        let c = quat_rotate_point(inv, Point3::new(mid.0, mid.1, at.pos.z) - at.pos);
        let steel = |y: f64| {
            let q = quat_rotate_point(at.rot, Point3::new(c.x, y, 0.5 * self.params().jaw_height));
            mesh.contains(Point3::new(q.x + at.pos.x, q.y + at.pos.y, q.z + at.pos.z))
        };
        [-1.0, 1.0].map(|side| {
            let (mut air, mut metal) = (c.y, c.y + side * 0.5 * (self.params().opening + 20.0));
            assert!(!steel(air) && steel(metal), "a jaw on this side");
            for _ in 0..60 {
                let y = 0.5 * (air + metal);
                if steel(y) { metal = y } else { air = y }
            }
            air
        })
    }

    /// What the post says of a 6 mm through hole `off` from the middle of
    /// the stock across the jaws: the program, or why not.
    fn through_hole(&mut self, mid: (f64, f64), off: f64) -> Result<String, String> {
        let d = quat_rotate_point(self.pose(&self.vise).rot, Point3::new(0.0, off, 0.0));
        let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
        self.h.execute(&self.world, AddTool::new(&self.world, "DR-0600", tool).expect("tool"));
        let params = OpParams::Drill {
            break_through: Some(0.5),
            break_through_from: Default::default(),
            clearance_z: Height::fixed(TALL + 10.0),
            retract_z: Some(Height::fixed(TALL + 4.0)),
            top_z: Height::fixed(TALL),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 180.0,
            plunge_feed: 180.0,
            holes: vec![Hole {
                xy: Point2::new(mid.0 + d.x, mid.1 + d.y),
                radius: 3.0,
                entry_z: TALL,
                floor_z: 0.0,
                through: true,
                stepped: false,
            }],
            cross: Vec::new(),
            picks: Default::default(),
            deep_peck: None,
        };
        self.h.execute(&self.world, CreateOperation::new(&self.world, "Drill1", "DR-0600", SrcRef::Stock, params).expect("drill"));
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Drill1").expect("path"));
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }
}

/// The four faces of a pair against the jaws at `jaws`.
fn bars(jaws: [f64; 2], t: f64) -> [f64; 4] {
    [jaws[0], jaws[0] + t, jaws[1] - t, jaws[1]]
}

#[test]
fn the_pair_stands_against_both_jaw_faces() {
    for (size, turn) in [FIXED, CENTRED].into_iter().flat_map(|s| TURNS.map(|t| (s, t))) {
        // Across the jaws: 44 mm of stock, 60 when the vise is turned a quarter.
        let open = if turn % 180.0 == 0.0 { 44.0 } else { 60.0 };
        for mid in [(0.0, 0.0), (30.0, -12.0)] {
            for t in [1.0, 5.0, 12.0] {
                let mut j = job(size, (60.0, 44.0), mid, VisePlacement::FitStockTurned(turn));
                let pair = j.fitted(t);
                let (jaws, got) = (j.jaw_faces(mid), j.faces(&pair));
                let what = format!("{size}, turned {turn}, stock at {mid:?}, {t} thick: jaws {jaws:?}, pair {got:?}");
                assert!((jaws[1] - jaws[0] - open).abs() < 1e-3, "{what}");
                assert!(got.len() == 4 && got.iter().zip(bars(jaws, t)).all(|(g, w)| (g - w).abs() < 1e-3), "{what}");
                assert!(j.h.undo(&j.world) && model::find_by_name(&j.world, &pair).is_none(), "one undo step");
            }
        }
    }
}

#[test]
fn a_through_hole_beside_the_pair_posts_and_one_into_it_is_refused() {
    let mid = (30.0, -12.0);
    for (size, turn) in [FIXED, CENTRED].into_iter().flat_map(|s| TURNS.map(|t| (s, t))) {
        let half = if turn % 180.0 == 0.0 { 22.0 } else { 30.0 };
        // The 5 mm bars start 5 mm inside the jaws. The hole has a radius of 3.
        let (beside, into) = (half - 5.0 - 3.5, half - 5.0 - 1.5);
        for (off, good) in [(0.0, true), (beside, true), (-beside, true), (into, false), (-into, false)] {
            let mut j = job(size, (60.0, 44.0), mid, VisePlacement::FitStockTurned(turn));
            j.fitted(5.0);
            let said = j.through_hole(mid, off);
            let what = format!("{size}, turned {turn}, hole {off} from the middle: {said:?}");
            match said {
                Ok(program) => assert!(good && program.contains("M30"), "{what}"),
                Err(why) => assert!(!good && why.contains("strikes a fixture") && why.contains("Parallels"), "{what}"),
            }
        }
    }
}

/// The place that the fit gave before: half the opening off the origin of
/// the vise, also when that origin is the middle.
fn old_place(j: &Job) -> Location {
    let (vise, open) = (j.pose(&j.vise), j.params().opening);
    let d = quat_rotate_point(vise.rot, Point3::new(0.0, -0.5 * open, 0.0));
    Location { pos: Point3::new(vise.pos.x + d.x, vise.pos.y + d.y, vise.pos.z + d.z), rot: vise.rot }
}

#[test]
fn a_pair_at_a_fixed_jaw_keeps_its_numbers() {
    for turn in TURNS {
        let mut j = job(FIXED, (60.0, 44.0), (30.0, -12.0), VisePlacement::FitStockTurned(turn));
        let pair = j.fitted(5.0);
        assert_eq!(j.pose(&pair), old_place(&j), "turned {turn}: the same bits");
    }
}

#[test]
fn a_saved_pair_stays_where_it_is_and_a_new_fit_puts_it_right() {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let right = j.fitted(5.0);
    let (vise, good) = (j.pose(&j.vise), j.pose(&right));
    let (old, def) = (old_place(&j), fixture::def_of(&j.world, &model::find_by_name(&j.world, &right).expect("pair")).expect("fixture"));
    assert!((old.pos.y - good.pos.y + 22.0).abs() < 1e-9, "the old place was half the opening off: {old:?} {good:?}");
    j.h.execute(&j.world, DeleteFixture::new(&j.world, &right).expect("delete"));
    let sizes = def.accessory.expect("parallels");
    let cmd = InsertAccessory::new(&j.world, &sizes, None, AccessoryPlacement::At(old)).expect("as it was saved");
    let pair = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);

    let saved = project::save_text(&j.world).expect("save");
    let world = new_world();
    project::open(&world, &saved).expect("open");
    let mut j = Job { world, h: History::default(), vise: j.vise };
    assert_eq!(j.pose(&pair), old, "an open moves nothing");
    j.h.execute(&j.world, DeleteFixture::new(&j.world, &pair).expect("delete"));
    let again = j.fitted(5.0);
    assert_eq!((j.pose(&j.vise), j.pose(&again)), (vise, good), "a second fit gives the right place and leaves the vise");
    j.through_hole((0.0, 0.0), 0.0).expect("clear of the pair");
}

/// #9447, the job of the issue: a pair saved at the old place and opened
/// from the saved text. `shift` 0.0 is the old place exactly (the middle of
/// the pair on the jaw face); +0.001 puts the middle one micron inside the
/// jaws (row R2 of the fix scope). It gives the job and the pair's name.
fn saved_pair_at_old_place(shift: f64) -> (Job, String) {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let right = j.fitted(5.0);
    let (old, def) = (old_place(&j), fixture::def_of(&j.world, &model::find_by_name(&j.world, &right).expect("pair")).expect("fixture"));
    let sizes = def.accessory.expect("parallels");
    j.h.execute(&j.world, DeleteFixture::new(&j.world, &right).expect("delete"));
    let at = Location { pos: Point3::new(old.pos.x, old.pos.y + shift, old.pos.z), rot: old.rot };
    let cmd = InsertAccessory::new(&j.world, &sizes, None, AccessoryPlacement::At(at)).expect("as it was saved");
    let pair = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    let saved = project::save_text(&j.world).expect("save");
    let world = new_world();
    project::open(&world, &saved).expect("open");
    let j = Job { world, h: History::default(), vise: j.vise };
    let got = j.pose(&pair).pos;
    assert!((got.y - (old.pos.y + shift)).abs() < 1e-9, "the open keeps the saved place: {got:?}");
    (j, pair)
}

/// The holds of #9447: a pair whose bar stands in a jaw, in words.
fn jaw_holds(world: &World) -> Vec<String> {
    seat_check::findings(world)
        .into_iter()
        .filter(|f| f.level == Level::Hold && f.what.contains("in a jaw"))
        .map(|f| f.what)
        .collect()
}

/// Row R1: the job of the issue holds, and the text names the pair.
#[test]
fn r1_a_saved_pair_at_the_jaw_face_holds_and_names_the_pair() {
    let (mut j, pair) = saved_pair_at_old_place(0.0);
    let why = j.through_hole((0.0, 0.0), 15.5).expect_err("R1: the post went through with the pair at the old place");
    assert!(why.contains("in a jaw") && why.contains(&pair), "R1: {why}");
}

/// Row R2: the pair whose middle reads as inside by a rounding holds too.
#[test]
fn r2_a_pair_one_micron_inside_is_held() {
    let (mut j, pair) = saved_pair_at_old_place(0.001);
    let why = j.through_hole((0.0, 0.0), 15.5).expect_err("R2: the post went through with the middle one micron inside the jaws");
    assert!(why.contains("in a jaw") && why.contains(&pair), "R2: {why}");
}

/// A self-centring vise at a free angle, its floor as deep as the fit gave
/// it, and the pair saved at the old place (row R4).
fn turned_job(turn: f64, mid: (f64, f64), shift: f64) -> Job {
    let mut seed = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let fitted = seed.fitted(5.0);
    let deep = seed.pose(&seed.vise).pos.z;
    let def = fixture::def_of(&seed.world, &model::find_by_name(&seed.world, &fitted).expect("pair")).expect("fixture").accessory.expect("parallels");
    let world = new_world();
    let mut h = History::default();
    let stock = Location { pos: Point3::new(mid.0, mid.1, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 44.0, dz: TALL }, stock).expect("stock"));
    let p = vise::size(CENTRED).expect(CENTRED).half_open().with_opening(44.0);
    let a = 0.5 * turn.to_radians();
    let rot = [0.0, 0.0, a.sin(), a.cos()];
    let cmd = InsertVise::new(&world, &p, None, VisePlacement::At(Location { pos: Point3::new(mid.0, mid.1, deep), rot })).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    let d = quat_rotate_point(rot, Point3::new(0.0, -22.0 + shift, 0.0));
    let at = Location { pos: Point3::new(mid.0 + d.x, mid.1 + d.y, deep), rot };
    let cmd = InsertAccessory::new(&world, &def, None, AccessoryPlacement::At(at)).expect("as it was saved");
    h.execute(&world, cmd);
    Job { world, h, vise }
}

/// Row R4: the job of the issue in a vise at a free angle holds at every
/// place it was tried.
#[test]
fn r4_a_saved_pair_in_a_jaw_holds_at_a_free_angle() {
    for (turn, mid) in [(30.0, (0.0, 0.0)), (30.0, (10.0, -5.0)), (120.0, (0.0, 0.0)), (205.0, (-6.0, 8.0))] {
        let mut j = turned_job(turn, mid, 0.0);
        let why = j
            .through_hole(mid, 15.5)
            .err()
            .unwrap_or_else(|| panic!("R4, turned {turn}, at {mid:?}: the post went through with the pair in a jaw"));
        assert!(why.contains("fixture"), "R4, turned {turn}, at {mid:?}: {why}");
    }
}

/// Row R5: a new fit gives no finding, at each quarter turn and in both vise
/// styles.
#[test]
fn r5_a_new_fit_gives_no_finding() {
    for (size, turn) in [FIXED, CENTRED].into_iter().flat_map(|s| TURNS.map(|t| (s, t))) {
        let mut j = job(size, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStockTurned(turn));
        j.fitted(5.0);
        let found = seat_check::findings(&j.world);
        assert!(found.is_empty(), "R5, {size}, turned {turn}: {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
    }
}

/// Row R6: a pair 10 mm narrower than the opening, in the middle, is normal
/// shop practice and gives no finding.
#[test]
fn r6_a_narrow_pair_in_the_middle_gives_no_finding() {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    // The same fit as #9429, by hand: the vise drops so the stock stands
    // ABOVE mm over the jaws, and a pair of that height fills the gap under
    // the stock. Here the pair is 10 mm narrower than the opening: its outer
    // faces stand 5 mm clear of each jaw face.
    let height = j.params().jaw_height + ABOVE - TALL;
    assert!(height > 0.0, "the fit needs a positive pair height");
    let v = j.pose(&j.vise);
    let down = Location { pos: Point3::new(v.pos.x, v.pos.y, v.pos.z - height), rot: v.rot };
    j.h.execute(&j.world, MoveFixture::locating(&j.world, &j.vise, down).expect("the drop"));
    let par = Accessory::default_of("parallels")
        .expect("kind")
        .with_dim("height", height)
        .expect("dim")
        .with_dim("thickness", 5.0)
        .expect("dim")
        .with_dim("spacing", 24.0)
        .expect("dim")
        .with_dim("length", 60.0)
        .expect("dim");
    let v = j.pose(&j.vise);
    let cmd = InsertAccessory::new(&j.world, &par, None, AccessoryPlacement::At(v)).expect("in the middle");
    j.h.execute(&j.world, cmd);
    let found = seat_check::findings(&j.world);
    assert!(found.is_empty(), "R6: {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
    j.through_hole((0.0, 0.0), 0.0).expect("R6: the post went through");
}

/// Row R7: a pair on the table beside a vise gives no new finding.
#[test]
fn r7_a_pair_on_the_table_beside_a_vise_gives_no_new_finding() {
    // A working setup: the stock in the vise with its own pair fitted (#9429),
    // and nothing found in it. The second pair stands on the table beside the
    // vise, past the span of the vise and the stock along the jaws.
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    j.fitted(5.0);
    let texts = |j: &Job| {
        let mut v: Vec<String> = seat_check::findings(&j.world).into_iter().map(|f| f.text()).collect();
        v.sort();
        v
    };
    let before = texts(&j);
    let (v, p) = (j.pose(&j.vise), j.params());
    let off = 0.5 * (p.width + 60.0) + 5.0;
    let d = quat_rotate_point(v.rot, Point3::new(off, 0.0, 0.0));
    let at = Location { pos: Point3::new(v.pos.x + d.x, v.pos.y + d.y, v.pos.z), rot: v.rot };
    // The 60 mm length is what the offset above clears: the pair stands past
    // 0.5 * (vise width + length), so the checks do not read it as in the vise.
    let par = Accessory::default_of("parallels")
        .expect("kind")
        .with_dim("length", 60.0)
        .expect("dim");
    let cmd = InsertAccessory::new(&j.world, &par, None, AccessoryPlacement::At(at)).expect("beside the vise");
    j.h.execute(&j.world, cmd);
    let after = texts(&j);
    assert_eq!(before, after, "R7: the pair beside the vise is a new finding");
    j.through_hole((0.0, 0.0), 0.0).expect("R7: the post went through");
}

/// Row R8: the seat step moves the pair out of the jaw, leaves no finding,
/// and one undo step takes it back.
#[test]
fn r8_the_seat_step_moves_the_pair_out_of_the_jaw() {
    for shift in [0.0, 0.001] {
        let (mut j, pair) = saved_pair_at_old_place(shift);
        let holds = jaw_holds(&j.world);
        assert_eq!(holds.len(), 1, "R8, shift {shift}: {holds:?}");
        let vise = j.vise.clone();
        j.h.execute(&j.world, SeatFixture::new(&j.world, &vise).expect("the finding seats"));
        let found = seat_check::findings(&j.world);
        assert!(found.is_empty(), "R8, shift {shift}: after the seat {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
        let (v, at) = (j.pose(&vise), j.pose(&pair));
        assert!((at.pos.x - v.pos.x).abs() < 1e-6 && (at.pos.y - v.pos.y).abs() < 1e-6, "R8, shift {shift}: the pair stands in the middle: {at:?}");
        assert!(j.h.undo(&j.world), "R8, shift {shift}: one undo step");
        assert_eq!(jaw_holds(&j.world).len(), 1, "R8, shift {shift}: the hold is back after the undo");
    }
}

#[test]
fn a_stock_that_is_narrower_than_two_parallels_is_refused_by_name() {
    for size in [FIXED, CENTRED] {
        for (dy, fits) in [(9.0, false), (10.0, false), (10.5, true)] {
            let j = job(size, (60.0, dy), (0.0, 0.0), VisePlacement::FitStock);
            let said = j.pair(5.0).err();
            assert_eq!(said.is_none(), fits, "{size}, {dy} mm: {said:?}");
            assert!(said.is_none_or(|e| e.contains("do not fit in the vise's")), "{size}, {dy} mm");
        }
    }
}
