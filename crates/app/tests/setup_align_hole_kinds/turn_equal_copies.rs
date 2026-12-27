//! #8790: each setup between the first and the last one has an equal copy of one
//! block. A step can then leave the list of the blocks as it is, while the program
//! goes from one of them to another one that stands turned. No gate for an old copy
//! holds the post, so the question for the fixture (#8877) must.
//! Provenance: the probe of rows R1 to R4 on #8790, over the parent suite.
use super::turn_fixture_tag::{TURNS, ends, entity, notes, op_of, posts};
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, Places};
use camcraft_app::commands::{ActivateSetup, CreateSetup, DeleteEntity, DeleteOperation, DeleteSetup, EditOperationParams, MarkOperationReviewed, PasteOperation, SetOperationSetup, SetSetupRelative, TagFixture};
use camcraft_app::schema::{Operation, OperationMeta};
use camcraft_app::setup_relative::{same, transform_between};
use camcraft_app::setup_stock::{effective_stock_setup, has_declared_stock};

const STILL: [f64; 3] = [0.0; 3];
const TOOL: &str = "EM-0400-2FL";

/// A right-angled wedge in a square box round the origin: a turn about Z keeps the
/// box, and the solid is another one.
fn wedge() -> Mesh {
    let p = |i: usize, z: f64| {
        let (x, y) = [(-30.0, -30.0), (30.0, -30.0), (-30.0, 30.0)][i % 3];
        Point3::new(x, y, z)
    };
    let mut t = vec![Triangle::new(p(0, 5.0), p(1, 5.0), p(2, 5.0)), Triangle::new(p(0, -5.0), p(2, -5.0), p(1, -5.0))];
    for i in 0..3 {
        t.push(Triangle::new(p(i, -5.0), p(i + 1, -5.0), p(i + 1, 5.0)));
        t.push(Triangle::new(p(i, -5.0), p(i + 1, 5.0), p(i, 5.0)));
    }
    Mesh::from_facets(t)
}

fn activate(world: &World, h: &mut History, setup: &str) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
}

/// A second operation on the stock, in `setup`.
fn add(world: &World, h: &mut History, name: &str, setup: &str) {
    activate(world, h, setup);
    let op = op_of(world, "Cut");
    h.execute(world, CreateOperation::new(world, name, &op.tool, SrcRef::Stock, op.params).expect("create"));
}

fn suppress(world: &World, h: &mut History, name: &str, off: bool) {
    h.execute(world, EditOperationParams::with_suppressed(world, name, off).expect("suppress"));
}

/// The stock of Setup1 is made from the wedge, which has a tag. Each middle setup
/// has an equal copy that nobody edited, and the last one has no block. `holds`: how
/// each setup holds the part. `Cut` is on the stock in the last one, in air beside
/// the block, so that only the question can hold the post. `Mid` is in `mid`.
fn equal_copies(holds: &[[f64; 3]], mid: Option<&str>) -> (World, History) {
    let (world, mut h) = document(Case::Baked, TOOL);
    h.execute(&world, ImportModel::from_mesh("jaw", wedge()));
    // A new setup is made first, so that Setup1 has a name; it goes away again.
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    activate(&world, &mut h, "Setup1");
    let mut p = retype_params(&contour_params(), OpType::Slot as usize);
    let OpParams::Slot { a, b, width, .. } = &mut p else { panic!("expected Slot") };
    ((a.x, a.y), (b.x, b.y), *width) = ((100.0, 0.0), (120.0, 0.0), 6.0);
    h.execute(&world, CreateOperation::new(&world, "Cut", TOOL, SrcRef::Entity("jaw".into()), p).expect("create"));
    h.execute(&world, TagFixture::new(&world, "jaw", Some("Setup1")).expect("tag"));
    h.execute(&world, DeleteSetup::new(&world, "Setup2").expect("delete"));
    activate(&world, &mut h, "Setup1");
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "jaw".into() }, Location::default()).expect("stock"));
    let last = holds.len();
    for k in 2..=last {
        let from = format!("Setup{}", k - 1);
        let from = (k < last).then_some(from.as_str());
        h.execute(&world, CreateSetup::new(&world, Some(&format!("Setup{k}")), from).expect("a setup"));
    }
    for (k, deg) in holds.iter().enumerate().filter(|(_, deg)| **deg != STILL) {
        h.execute(&world, AlignPartToSetup::angles(&world, &format!("Setup{}", k + 1), *deg).expect("turn"));
    }
    for k in 2..last {
        let name = format!("Setup{k}");
        assert!(camcraft_app::setup::stock_entity(&world, Some(&name)).is_some(), "{name} has a block");
        assert!(!has_declared_stock(&world, Some(&name)), "{name}: a copy that nobody edited");
    }
    let on_stock = Operation { src: SrcRef::Stock, ..op_of(&world, "Cut") };
    entity(&world, "Cut").entity_view(&world).set(on_stock);
    h.execute(&world, SetOperationSetup::new(&world, "Cut", Some(&format!("Setup{last}"))).expect("the setup"));
    if let Some(mid) = mid {
        add(&world, &mut h, "Mid", mid);
    }
    entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
    (world, h)
}

/// The setup whose block the last setup cuts, and how the block stands there.
fn block_of(world: &World, last: &str) -> (String, Location) {
    let origin = effective_stock_setup(world, Some(last)).expect("a carried block");
    let turn = transform_between(world, &origin, last).expect("a turn");
    (origin, turn)
}

/// Whether the program posts after the user confirmed each operation but `Cut`.
fn posts_when_the_others_are_checked(world: &World, h: &mut History) -> Result<String, String> {
    for name in ["Mid", "New"] {
        if model::find_by_name(world, name).is_none() || op_of(world, name).suppressed {
            continue;
        }
        h.execute(world, GenerateOperation::new(world, name).expect("its path"));
        if !notes(world, name).is_empty() {
            h.execute(world, MarkOperationReviewed::new(world, name).expect("checked"));
        }
    }
    posts(world, h)
}

fn step(world: &World, h: &mut History, way: &str, a: [f64; 3]) {
    match way {
        "link" => h.execute(world, SetSetupRelative::link(world, "Setup4", "Setup3", STILL).expect("link")),
        "unlink" => h.execute(world, SetSetupRelative::unlink(world, "Setup4").expect("unlink")),
        "turn Setup2" => h.execute(world, AlignPartToSetup::angles(world, "Setup2", a).expect("turn")),
        "suppress" => suppress(world, h, "Mid", true),
        "bring back" => suppress(world, h, "Mid", false),
        "delete" => h.execute(world, DeleteOperation::new(world, "Mid").expect("delete")),
        "delete the entity" => h.execute(world, DeleteEntity::unreferenced(world, "Mid").expect("delete")),
        "move to Setup1" => h.execute(world, SetOperationSetup::new(world, "Mid", Some("Setup1")).expect("move")),
        "move to Setup3" => h.execute(world, SetOperationSetup::new(world, "Mid", Some("Setup3")).expect("move")),
        "create in Setup3" => {
            let op = op_of(world, "Cut");
            h.execute(world, CreateOperation::new(world, "New", &op.tool, SrcRef::Stock, op.params).expect("create"));
        }
        "paste in Setup3" => {
            let op = Operation { setup: Some("Setup3".into()), ..op_of(world, "Cut") };
            h.execute(world, PasteOperation::new(world, "New", op, Vec::new()).expect("paste"));
        }
        _ => panic!("no step {way}"),
    }
}

/// Each row: how the setups hold the part, the setup of `Mid`, the step, the setup
/// that has the block before and after it, and whether that block turns. The user is
/// asked where it turns, and only there.
#[test]
fn a_step_that_gives_a_turned_copy_asks() {
    let mut bad = Vec::new();
    for a in [TURNS[0], TURNS[1]] {
        let five = vec![STILL, a, a, a, STILL];
        let four = vec![STILL, a, a, STILL];
        let rows = [
            (five.clone(), Some("Setup4"), "link", ("Setup4", "Setup1"), true),
            (five.clone(), Some("Setup4"), "unlink", ("Setup1", "Setup4"), true),
            (vec![STILL, STILL, a, a, STILL], Some("Setup3"), "turn Setup2", ("Setup1", "Setup3"), true),
            (four.clone(), Some("Setup3"), "suppress", ("Setup3", "Setup1"), true),
            (four.clone(), Some("Setup3"), "bring back", ("Setup1", "Setup3"), true),
            (four.clone(), Some("Setup3"), "delete", ("Setup3", "Setup1"), true),
            (four.clone(), Some("Setup3"), "delete the entity", ("Setup3", "Setup1"), true),
            (four.clone(), Some("Setup3"), "move to Setup1", ("Setup3", "Setup1"), true),
            (four.clone(), None, "create in Setup3", ("Setup1", "Setup3"), true),
            (four.clone(), None, "paste in Setup3", ("Setup1", "Setup3"), true),
            // The program goes to an equal block that stands in the same way.
            (five, Some("Setup4"), "move to Setup3", ("Setup4", "Setup3"), false),
            (vec![STILL, STILL, a], Some("Setup2"), "suppress", ("Setup2", "Setup1"), false),
            // The setup had an operation before.
            (four, Some("Setup3"), "create in Setup3", ("Setup3", "Setup3"), false),
        ];
        for (holds, mid, way, (from, to), asks) in rows {
            let last = format!("Setup{}", holds.len());
            let row = format!("{holds:?} Mid in {mid:?}: {way}");
            let (world, mut h) = equal_copies(&holds, mid);
            activate(&world, &mut h, "Setup3");
            match way {
                "unlink" => step(&world, &mut h, "link", a),
                "bring back" => step(&world, &mut h, "suppress", a),
                _ => {}
            }
            entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
            let (places, before) = (ends(&op_of(&world, "Cut")), block_of(&world, &last));
            step(&world, &mut h, way, a);
            let after = block_of(&world, &last);
            let turned = !same(Some(before.1), Some(after.1));
            let said = notes(&world, "Cut");
            let want: &[&str] = if asks { &[LOOSE] } else { &[] };
            let stay = ends(&op_of(&world, "Cut")) == places;
            let back = h.undo(&world) && notes(&world, "Cut").is_empty() && block_of(&world, &last).0 == before.0;
            let again = h.redo(&world) && notes(&world, "Cut") == said && block_of(&world, &last).0 == after.0;
            let post = posts_when_the_others_are_checked(&world, &mut h);
            let held = post.as_ref().is_err_and(|why| why.contains(LOOSE));
            let origins = (before.0.as_str(), after.0.as_str());
            if !(origins == (from, to) && turned == asks && said == want && stay && back && again && held == asks && post.is_ok() != asks) {
                bad.push(format!("{row}: block of {origins:?}, turned={turned}, {said:?}, stay={stay}, undo={back}, redo={again}, post={:?}", post.map(|_| "posts")));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// While a second operation is in Setup3, the block stays when `Mid` goes.
#[test]
fn a_setup_with_another_operation_keeps_the_block() {
    let a = TURNS[0];
    for way in ["suppress", "delete", "move to Setup1"] {
        let (world, mut h) = equal_copies(&[STILL, a, a, STILL], Some("Setup3"));
        add(&world, &mut h, "New", "Setup3");
        step(&world, &mut h, way, a);
        assert_eq!(block_of(&world, "Setup4").0, "Setup3", "{way}");
        assert!(notes(&world, "Cut").is_empty(), "{way}: {:?}", notes(&world, "Cut"));
    }
}

/// `Mid` goes into the setup of `Cut`, so the same step states the position of
/// `Cut` and asks about it. The undo takes the two back.
#[test]
fn a_move_into_the_setup_of_the_asked_operation_keeps_its_position() {
    let a = TURNS[0];
    let (world, mut h) = equal_copies(&[STILL, a, a, STILL], Some("Setup3"));
    let meta = |name: &str| model::operation_meta_of(&world, &entity(&world, name));
    let before = meta("Cut");
    assert_eq!(before.order, None);
    h.execute(&world, SetOperationSetup::new(&world, "Mid", Some("Setup4")).expect("move"));
    for _ in 0..2 {
        assert_eq!((meta("Cut").order, meta("Mid").order), (Some(0), Some(1)));
        assert_eq!(meta("Cut").needs_review, [LOOSE]);
        assert!(h.undo(&world));
        assert!(meta("Cut") == before);
        assert!(h.redo(&world));
    }
}

/// With each operation suppressed there is no program, and the block is the
/// nearest copy. `Cut` comes back alone: the program steps over the copy then.
#[test]
fn an_operation_that_comes_back_alone_asks_about_itself() {
    let a = TURNS[0];
    let (world, mut h) = equal_copies(&[STILL, a, a, STILL], Some("Setup3"));
    suppress(&world, &mut h, "Cut", true);
    suppress(&world, &mut h, "Mid", true);
    assert_eq!(block_of(&world, "Setup4").0, "Setup3");
    assert!(notes(&world, "Cut").is_empty());
    suppress(&world, &mut h, "Cut", false);
    assert_eq!(block_of(&world, "Setup4").0, "Setup1");
    assert_eq!(notes(&world, "Cut"), [LOOSE]);
    assert!(h.undo(&world) && notes(&world, "Cut").is_empty());
}

/// The block turned between the copy and the paste, by a suppression.
#[test]
fn a_paste_after_a_suppression_asks() {
    let a = TURNS[0];
    for off in [false, true] {
        let (world, mut h) = equal_copies(&[STILL, a, a, STILL], Some("Setup3"));
        let mut op = op_of(&world, "Cut");
        let places = Places::copy(&world, &op);
        if off {
            suppress(&world, &mut h, "Mid", true);
        }
        let mut said = Vec::new();
        places.place(&world, "Cut2", &mut op, &mut said).expect("place");
        assert_eq!(said.len(), usize::from(off), "suppressed={off}: {said:?}");
    }
}
