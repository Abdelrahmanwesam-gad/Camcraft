//! The pins of #9461: the seat leaves a pair that stands right where it
//! stands, it refuses two pairs that would stand in one place, the word that
//! the part hangs never covers a pair in a jaw, and a pair wider than the
//! opening the seat closes to is made to fit it.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

use camcraft_app::commands::{AccessoryPlacement, ConfirmHang, InsertAccessory, MoveFixture, SeatFixture, VisePlacement};
use camcraft_app::geometry::Point3;

/// The vise drops so the stock stands 2 mm over the pair that fills the gap
/// under it: a hold with a seat that must run, and jaws that touch the stock.
fn vise_two_mm_low(j: &mut Job, h: f64) {
    let v = j.pose(&j.vise);
    let down = Location { pos: Point3::new(v.pos.x, v.pos.y, v.pos.z - h - 2.0), rot: v.rot };
    j.h.execute(&j.world, MoveFixture::locating(&j.world, &j.vise, down).expect("the drop"));
}

/// One pair of that height, standing at `dy` across the jaws of the vise.
fn pair_at(j: &mut Job, dy: f64, thickness: f64, spacing: f64, height: f64) -> String {
    let par = Accessory::default_of("parallels")
        .expect("kind")
        .with_dim("height", height)
        .expect("dim")
        .with_dim("thickness", thickness)
        .expect("dim")
        .with_dim("spacing", spacing)
        .expect("dim")
        .with_dim("length", 60.0)
        .expect("dim");
    let v = j.pose(&j.vise);
    let at = Location { pos: Point3::new(v.pos.x, v.pos.y + dy, v.pos.z), rot: v.rot };
    let cmd = InsertAccessory::new(&j.world, &par, None, AccessoryPlacement::At(at)).expect("pair");
    let name = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    name
}

/// The holds of one vise, in words.
fn holds(world: &World) -> Vec<String> {
    seat_check::findings(world)
        .into_iter()
        .filter(|f| f.level == Level::Hold)
        .map(|f| f.what)
        .collect()
}

/// Rows 1 and 2 of the change request (the BLOCKER): two pairs that stand
/// right each keep their place when the seat runs, the seat ends the hold on
/// both of them, and the drill still refuses at the pair.
#[test]
fn the_seat_leaves_two_correct_pairs_where_they_stand() {
    for off in [-18.5, 18.5] {
        let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
        let h = j.params().jaw_height + ABOVE - TALL;
        vise_two_mm_low(&mut j, h);
        let first = pair_at(&mut j, -11.0, 4.0, 10.0, h);
        let second = pair_at(&mut j, 11.0, 4.0, 10.0, h);
        assert!(jaw_holds(&j.world).is_empty(), "rows 1 and 2, off {off}: a pair stands in a jaw already");
        let vise = j.vise.clone();
        j.h.execute(&j.world, SeatFixture::new(&j.world, &vise).expect("the two pairs seat"));
        let found = seat_check::findings(&j.world);
        assert!(found.is_empty(), "rows 1 and 2, off {off}: after the seat {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
        for (name, dy) in [(&first, -11.0), (&second, 11.0)] {
            let (v, at) = (j.pose(&vise), j.pose(name));
            assert!((at.pos.y - v.pos.y - dy).abs() < 1e-6, "rows 1 and 2, off {off}: {name} moved: {at:?}");
        }
        let why = j.through_hole((0.0, 0.0), off).expect_err("rows 1 and 2: the post went through with a pair at the hole");
        assert!(why.contains("strikes a fixture") && why.contains("Parallels"), "rows 1 and 2, off {off}: {why}");
    }
}

/// Row 3: one pair that stands right keeps its place.
#[test]
fn the_seat_leaves_one_correct_pair_where_it_stands() {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let h = j.params().jaw_height + ABOVE - TALL;
    vise_two_mm_low(&mut j, h);
    let pair = pair_at(&mut j, -10.0, 5.0, 10.0, h);
    assert!(jaw_holds(&j.world).is_empty(), "row 3: a pair stands in a jaw already");
    let vise = j.vise.clone();
    j.h.execute(&j.world, SeatFixture::new(&j.world, &vise).expect("the pair seats"));
    let found = seat_check::findings(&j.world);
    assert!(found.is_empty(), "row 3: after the seat {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
    let (v, at) = (j.pose(&vise), j.pose(&pair));
    assert!((at.pos.y - v.pos.y + 10.0).abs() < 1e-6, "row 3: the pair moved: {at:?}");
    let why = j.through_hole((0.0, 0.0), -17.5).expect_err("row 3: the post went through with a pair at the hole");
    assert!(why.contains("strikes a fixture") && why.contains("Parallels"), "row 3: {why}");
}

/// The row of the second review: two pairs that each stand 1 mm in a jaw
/// would both go to the middle, so the seat refuses by name and the post
/// stays held.
#[test]
fn the_seat_refuses_two_pairs_that_would_stand_in_one_place() {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let h = j.params().jaw_height + ABOVE - TALL;
    vise_two_mm_low(&mut j, h);
    let first = pair_at(&mut j, -14.0, 4.0, 10.0, h);
    let second = pair_at(&mut j, 14.0, 4.0, 10.0, h);
    let holds = holds(&j.world);
    assert_eq!(holds.len(), 1, "the refusal row: {holds:?}");
    assert!(
        holds[0].contains("in a jaw") && holds[0].contains(&first) && holds[0].contains(&second),
        "the refusal row: {}",
        holds[0]
    );
    let vise = j.vise.clone();
    let why = SeatFixture::new(&j.world, &vise)
        .err()
        .expect("the refusal row: the seat went through with two pairs in one place")
        .to_string();
    assert!(why.contains("one place"), "the refusal row: {why}");
    let post = j.through_hole((0.0, 0.0), 0.0).expect_err("the refusal row: the post went through with two pairs in a jaw");
    assert!(post.contains("in a jaw"), "the refusal row: {post}");
}

/// The first missing pin: the word that the part hangs never covers a pair
/// that stands in a jaw, whatever the gap under the part is.
#[test]
fn the_hang_word_does_not_cover_a_pair_in_a_jaw() {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let h = j.params().jaw_height + ABOVE - TALL;
    vise_two_mm_low(&mut j, h);
    // One bar deep in the jaw steel, one under the stock: the pair is held,
    // and the 2 mm gap under the stock is no word for it.
    let pair = pair_at(&mut j, -19.999, 4.0, 40.0, h);
    let holds = holds(&j.world);
    assert_eq!(holds.len(), 1, "the hang pin: {holds:?}");
    assert!(holds[0].contains("in a jaw") && holds[0].contains(&pair), "the hang pin: {}", holds[0]);
    assert!(
        seat_check::findings(&j.world).iter().all(|f| f.hang.is_none()),
        "the hang pin: a hang word stands on a pair in a jaw"
    );
    let vise = j.vise.clone();
    let why = ConfirmHang::new(&j.world, &vise)
        .err()
        .expect("the hang pin: the word covered a pair in a jaw")
        .to_string();
    assert!(why.contains("gap"), "the hang pin: {why}");
    let post = j.through_hole((0.0, 0.0), 0.0).expect_err("the hang pin: the post went through with a pair in a jaw");
    assert!(post.contains("in a jaw"), "the hang pin: {post}");
}

/// The second missing pin: a pair that is wider than the opening the seat
/// closes to is made to fit it, and the seat ends the hold.
#[test]
fn a_pair_wider_than_the_new_opening_is_made_to_fit() {
    let mut j = job(
        CENTRED,
        (60.0, 44.0),
        (0.0, 0.0),
        VisePlacement::At(Location { pos: Point3::new(0.0, 0.0, 0.0), ..Default::default() }),
    );
    // The vise stands wide: the jaws are 8 mm off the stock on each side.
    let h = j.params().jaw_height + ABOVE - TALL;
    let v = j.pose(&j.vise);
    let down = Location { pos: Point3::new(v.pos.x, v.pos.y, v.pos.z - h), rot: v.rot };
    j.h.execute(&j.world, MoveFixture::locating(&j.world, &j.vise, down).expect("the drop"));
    let pair = pair_at(&mut j, 0.0, 5.0, 40.0, h);
    let holds = holds(&j.world);
    assert_eq!(holds.len(), 1, "the wide pin: {holds:?}");
    assert!(holds[0].contains("off the stock"), "the wide pin: {}", holds[0]);
    let vise = j.vise.clone();
    j.h.execute(&j.world, SeatFixture::new(&j.world, &vise).expect("the wide pin: the pair does not seat"));
    let found = seat_check::findings(&j.world);
    assert!(found.is_empty(), "the wide pin: after the seat {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
    assert!((j.pose(&pair).pos.y - v.pos.y).abs() < 1e-6, "the wide pin: the pair left its middle");
}