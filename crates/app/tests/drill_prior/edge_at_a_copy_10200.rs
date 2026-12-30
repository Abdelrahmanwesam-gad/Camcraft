//! #10200: the cut of a face that ends on the edge of a second block is taken there as at the first place. The job of review 8231845603.
//! Provenance: our own synthetic fixture.
//!
//! Gate map (#10200): covers app::rest (cuts_there), app::operation (stands_there), sim::stock_sim (sure).

use super::*;

/// Setup1 faces the block of 100 x 40 x 30 to Z10, with a copy `pitch` along Y-, and Setup2 takes that stock and drills at
/// Y-105, at X-61 and X61, past the ends of the block, with its R plane at Z12.
fn faced(pitch: f64) -> Doc {
    let mut d = block(false, StockSource::FromPrevious);
    d.activate("Setup1");
    d.add("Face", "Mill", SrcRef::Stock, face_to(10.0));
    folder_of(&mut d, "Face", 2, pitch);
    d.activate("Setup2");
    operation(&mut d, Reader::Rapid, -105.0);
    generate_ahead(&mut d);
    d
}

#[test]
fn a_hop_at_the_edge_of_a_faced_second_part_posts_and_half_a_mm_of_block_holds_it() {
    // At the pitch of 89.5 the face of the copy ends 0.5 mm short of the edge of the block at Y-110.
    for (pitch, stands) in [(90.0, false), (89.5, true)] {
        let mut d = faced(pitch);
        assert_eq!(held(&mut d, Reader::Rapid, &format!("faced, pitch {pitch}")), stands, "pitch {pitch}");
    }
}
