//! #10200: the cut of a face that ends on the edge of a second block is taken there as at the first place. The job of review 8231845603.
//! Provenance: our own synthetic fixture.
//!
//! Gate map (#10200): covers app::rest (cuts_there), app::operation (stands_there), sim::stock_sim (sure).

use super::*;

/// Setup1 faces the block of 100 x 40 x 30 to Z10, with a copy `pitch` along Y-, and Setup2 takes that stock and drills at
/// Y-105, at X-61 and X61, past the ends of the block, with its R plane at Z12. `shown`: a folder of a slot of Setup2 shows a
/// block 90 along Y-, from Y-110 to Y-70.
fn faced(pitch: f64, shown: bool) -> Doc {
    let mut d = block(false, StockSource::FromPrevious);
    d.activate("Setup1");
    d.add("Face", "Mill", SrcRef::Stock, face_to(10.0));
    folder_of(&mut d, "Face", 2, pitch);
    d.activate("Setup2");
    if shown {
        let mut slot = slot_across(0.0, 45.0);
        if let OpParams::Slot { bottom_z, .. } = &mut slot {
            *bottom_z = Height::fixed(7.0);
        }
        d.add("Slot", "Mill", SrcRef::Stock, slot);
        folder_of(&mut d, "Slot", 2, 90.0);
    }
    let w = &d.world;
    // The holder of 20 mm is 12 over the tip, so at X61 it ends 1 mm past the edge of the block at X50.
    d.history.execute(w, AddTool::new(w, "Stub", Tool { flute_len: 8.0, shank_len: 4.0, holder_d: 20.0, ..catalog_tool("DR-0600") }).expect("tool"));
    let mut params = drill(-105.0, 12.0, 3.0);
    if let OpParams::Drill { holes, .. } = &mut params {
        (holes[0].xy.x, holes[1].xy.x) = (-61.0, 61.0);
    }
    d.history.execute(w, CreateOperation::new(w, "Op", "Stub", SrcRef::Entity("part".into()), params).expect("drill"));
    generate_ahead(&mut d);
    d
}

#[test]
fn a_hop_at_the_edge_of_a_faced_second_part_posts_and_half_a_mm_of_block_holds_it() {
    // At the pitch of 89.5 the face of the copy ends 0.5 mm short of the edge at Y-110 of the block that the slot shows.
    for (pitch, shown, stands) in [(90.0, false, false), (90.0, true, false), (89.5, false, false), (89.5, true, true)] {
        let mut d = faced(pitch, shown);
        let what = format!("faced, pitch {pitch}, a block shown {shown}");
        assert_eq!(held(&mut d, Reader::Rapid, &what), stands, "{what}");
    }
}

/// Setup1 cuts a strip 6 wide at the near edge of the block, down to Z10, with a copy 90 along Y-: the copy keeps a wall of the
/// uncut block behind Y-104. "Op" of Setup2 goes by at Y-113.55, at Z3: its holder of 20 mm, from Z15 on, is 0.45 mm in the wall.
fn strip_and_wall(reader: Reader) -> Doc {
    let y = -113.55;
    let mut d = block(false, StockSource::FromPrevious);
    d.activate("Setup1");
    let mut strip = slot_across(0.0, 45.0);
    if let OpParams::Slot { a, b, width, top_z, bottom_z, stepdown, .. } = &mut strip {
        (*a, *b, *width) = (Point2::new(-70.0, -17.0), Point2::new(70.0, -17.0), 6.0);
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(30.0), Height::fixed(10.0), 10.0);
    }
    d.add("Slot", "Mill", SrcRef::Stock, strip);
    folder_of(&mut d, "Slot", 2, 90.0);
    d.activate("Setup2");
    let w = &d.world;
    let part = SrcRef::Entity("part".into());
    let short = |name: &str| Tool { flute_len: 8.0, shank_len: 4.0, holder_d: 20.0, ..catalog_tool(name) };
    match reader {
        Reader::Feed => {
            d.history.execute(w, AddTool::new(w, "Wide", Tool { diameter: 16.0, shank_d: 16.0, ..short("EM-0600-4FL") }).expect("tool"));
            let mut params = slot_across(0.0, 45.0);
            if let OpParams::Slot { a, b, width, top_z, bottom_z, stepdown, retract_z, clearance_z, .. } = &mut params {
                (*a, *b, *width) = (Point2::new(-30.0, y), Point2::new(30.0, y), 16.0);
                (*top_z, *bottom_z, *stepdown) = (Height::fixed(11.0), Height::fixed(3.0), 8.0);
                (*retract_z, *clearance_z) = (Some(Height::fixed(40.0)), Height::fixed(55.0));
            }
            d.history.execute(w, CreateOperation::new(w, "Op", "Wide", part, params).expect("feed"));
        }
        Reader::Plunge => {
            d.history.execute(w, AddTool::new(w, "Flat", Tool { center_cutting: false, shank_d: 6.0, ..short("EM-0600-4FL") }).expect("tool"));
            let coupon = camcraft_app::geometry::cube(Point3::new(-10.0, y + 2.058 - 6.0, 0.0), Point3::new(10.0, y + 2.058, 3.0));
            d.history.execute(w, ImportModel::from_mesh("coupon", coupon));
            let mut params = seed_params(OpType::Contour.ordinal());
            if let OpParams::Contour { top_z, bottom_z, retract_z, clearance_z, stepdown, entry, .. } = &mut params {
                (*top_z, *bottom_z, *stepdown) = (Height::fixed(11.0), Height::fixed(3.0), 8.0);
                (*retract_z, *clearance_z) = (Height::fixed(40.0), Height::fixed(55.0));
                *entry = camcraft_app::machining3d::Entry3D::Plunge;
            }
            d.history.execute(w, CreateOperation::new(w, "Op", "Flat", SrcRef::Entity("coupon".into()), params).expect("plunge"));
        }
        Reader::Rapid | Reader::Traverse => {
            d.history.execute(w, AddTool::new(w, "Stub", short("DR-0600")).expect("tool"));
            let mut params = drill(y, 3.0, 1.0);
            if let OpParams::Drill { holes, .. } = &mut params {
                (holes[0].xy.x, holes[1].xy.x) = (-61.0, 61.0);
            }
            d.history.execute(w, CreateOperation::new(w, "Op", "Stub", part, params).expect("drill"));
        }
    }
    generate_ahead(&mut d);
    d
}

/// Review of e366310f95: a column that is lowered to the edge must not clear a holder that stands a little in the uncut block.
#[test]
fn a_holder_a_little_in_the_wall_behind_a_cut_strip_holds_every_move() {
    for reader in [Reader::Rapid, Reader::Feed, Reader::Plunge] {
        let mut d = strip_and_wall(reader);
        let what = format!("strip and wall, {reader:?}");
        assert!(held(&mut d, reader, &what), "{what}");
    }
}
