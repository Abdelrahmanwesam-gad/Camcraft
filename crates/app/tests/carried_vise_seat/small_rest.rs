//! #9505: the same warning in each row of the issue's table. A vise that holds
//! a sliver of the stock height says its length; a vise with ten millimetres of
//! the stock height in its jaws stays silent; a block under a taken-over stock
//! with an overlap smaller than one grid cell says the grid cannot read it; and
//! a foot over an L-shaped or a diagonal contact says the thickness of the thin
//! wall or the chord of the bar (review 5a of #9489). A warning does not hold
//! the post.
//! Provenance: our own fixtures; the numbers are those of the issue and of the
//! review of #9489.

use super::super::own_stock::{VISE, own};
use super::grip_material::{mesh_from, mesh_stock, placed_block, polar_prism};
use super::*;

/// The vise closed on the own stock, on parallels that leave `above` mm of the
/// stock over the jaws (the parallels' height is the jaw height plus `above`
/// less the stock's height, so the jaws hold `29 - above` mm of its height).
fn hold_above(j: &mut (World, History), above: f64) {
    let p = vise::size("125 mm").expect("125 mm").half_open();
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::FitStock).expect("vise"));
    let pair = Accessory::Parallels { height: 25.0, thickness: 3.175, length: 152.4, spacing: 40.0 };
    let to = AccessoryPlacement::UnderStockInVise { vise: VISE.into(), above };
    j.1.execute(&j.0, InsertAccessory::new(&j.0, &pair, None, to).expect("parallels"));
}

#[test]
fn a_vise_that_holds_a_sliver_of_the_stock_height_says_its_length() {
    // Row 1 of #9505: the own 29 mm stock in the 125 mm vise on parallels, the
    // jaws holding 0.05 or 0.5 mm of its height. The width read is the whole
    // 64 mm; the height read is the sliver, and the warning says the sliver
    // (#9505 row 1: the base reading was silent in both cases).
    for (above, want) in [(28.95, "0.050"), (28.5, "0.500")] {
        let mut j = own(false);
        hold_above(&mut j, above);
        let said = of(&j.0, Level::Unchecked);
        assert!(said.len() == 1 && said[0].fixture == VISE && said[0].what.contains(&format!("only {want} mm")) && said[0].what.contains("between its jaws"), "{above}: {:?}", seat_check::findings(&j.0));
        assert!(of(&j.0, Level::Hold).is_empty(), "{above}: a warning, not a hold: {:?}", seat_check::findings(&j.0));
    }
}

#[test]
fn a_vise_with_ten_mm_of_the_stock_height_in_its_jaws_is_silent() {
    // The Done-means of #9505 row 1: a vise with 10 mm of the stock height in
    // its jaws holds the part, and the seat check stays silent.
    let mut j = own(false);
    hold_above(&mut j, 19.0);
    assert!(seat_check::findings(&j.0).is_empty(), "{:?}", seat_check::findings(&j.0));
}

#[test]
fn a_block_under_a_taken_over_stock_with_a_sub_cell_overlap_says_it_cannot_be_read() {
    // Row 2 of #9505: the faced and turned-over stock of the job, a block under
    // it with an overlap of 0.1 to 0.5 mm. The stock is read in grid cells, and
    // an overlap under one cell reads as no material: the warning says the grid
    // cannot read the length instead of staying silent (#9505 row 2).
    for overlap in [0.1, 0.2, 0.3, 0.4, 0.5] {
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        let x = 42.0 - overlap;
        let name = put(&world, &mut h, &block(20.0), at(x, 0.0, -20.0));
        let said = of(&world, Level::Unchecked);
        assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("cannot be read"), "{overlap}: {:?}", seat_check::findings(&world));
        assert!(of(&world, Level::Hold).is_empty(), "{overlap}: a warning, not a hold: {:?}", seat_check::findings(&world));
    }
    // At 0.6 mm the grid reads the overlap, and the older word stands: the
    // reading of the base is kept, not replaced.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let name = put(&world, &mut h, &block(20.0), at(41.4, 0.0, -20.0));
    let said = of(&world, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.600 mm") && said[0].what.contains("on it"), "{:?}", seat_check::findings(&world));
    assert!(of(&world, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&world));
}

#[test]
fn a_block_at_a_tube_corner_warns_the_wall_thickness() {
    // Review 5a of #9489 (P4b-1): the block at the corner of the tube stands
    // over an L of two walls, each 0.5 mm thick. The 1D reads project the whole
    // foot; the line-by-line read says the wall (#9505).
    let mut j = own(false);
    let p = Point3::new;
    mesh_stock(&mut j, "tube", &[
        (p(29.5, -24.0, 0.0), p(30.0, 24.0, 29.0)),
        (p(-30.0, -24.0, 0.0), p(-29.5, 24.0, 29.0)),
        (p(-30.0, 23.5, 0.0), p(30.0, 24.0, 29.0)),
        (p(-30.0, -24.0, 0.0), p(30.0, -23.5, 29.0)),
    ]);
    let name = placed_block(&mut j, at(20.0, 14.0, -20.0));
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("on it"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_diagonal_bar_under_a_block_warns_its_chord() {
    // Review 5a of #9489 (P4b-2): a half-millimetre wide bar rotated 45
    // degrees diagonally across the 20 x 20 block. The 1D reads project the
    // whole foot; the line-by-line read says a chord of the bar. The chord the
    // lattice samples read depends on where a line falls on the bar, so this
    // pin asserts the warning, not one exact length (#9505).
    let mut j = own(false);
    let half: f64 = 15.0;
    let wide: f64 = 0.25;
    let r = (half * half + wide * wide).sqrt();
    let d = (wide / half).atan().to_degrees();
    let ring = [(45.0 - d, r), (45.0 + d, r), (225.0 - d, r), (225.0 + d, r)];
    mesh_from(&mut j, "ribbon", polar_prism(&ring, 0.0, 5.0));
    let name = placed_block(&mut j, at(0.0, 0.0, -20.0));
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("on it"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}