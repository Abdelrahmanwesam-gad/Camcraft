//! #8587: a grip that is still in the stock but very small gives a warning that
//! names the length. A bar that stands 0.5 mm into the jaws of a chuck, a block
//! that stands 0.05 mm between the jaws of a vise, and a block under the stock
//! with 0.8 mm of overlap each say their length. A warning does not hold the post.
//! Provenance: our own fixtures; the numbers are those of the issue.

use super::super::own_moved::moved;
use super::super::own_stock::{VISE, hold, own, stock};
use super::*;

#[test]
fn a_bar_that_stands_a_film_into_the_jaws_of_a_chuck_warns() {
    // The probe of the issue: a 20 mm bar, 79.5 mm down the bore of the chuck,
    // so 0.5 mm of it is still in the jaws.
    let mut j = own(false);
    stock(&mut j, StockShape::Cylinder { diameter: 20.0, height: 80.0 }, 0.0);
    let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    let a = Accessory::ThreeJawChuck(c.gripping(20.0));
    let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, 79.5))).expect("chuck");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("in its jaws"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_stock_that_moved_a_film_into_the_jaws_of_a_vise_warns() {
    // The probe of the issue: the 64 mm block moved 94.45 mm in X, so a 0.05 mm
    // sliver of it stands between the jaws of the 125 mm vise. The stock is not
    // cut, so the sliver is exact, and the vise judge is quiet today.
    let mut j = own(false);
    hold(&mut j, false);
    moved(&mut j, 94.45, 0.0, 0.0);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == VISE && said[0].what.contains("only 0.050 mm") && said[0].what.contains("between its jaws"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_block_under_the_stock_with_a_small_overlap_warns() {
    // The probe of the issue: a block under the stock with 0.8 mm of overlap.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let name = put(&world, &mut h, &block(20.0), at(41.2, 0.0, -20.0));
    let said = of(&world, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.800 mm") && said[0].what.contains("on it"), "{:?}", seat_check::findings(&world));
    assert!(of(&world, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&world));
}