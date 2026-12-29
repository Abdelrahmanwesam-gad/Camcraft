//! The words of the small grip (#8587, `seat_check`): what a grip that is too
//! small says, and what the grid says where it cannot read the overlap of a
//! top that carries the part (#9505).
//! Provenance: our own design over the reads of `seat_check_grip`; the issue
//! numbers name the cases.

use super::{Finding, Level, Scene, finding};

/// #8587: a grip that is still in the stock but at most this small, mm, gets the
/// warning that names its length. Above it the grip is taken as it is.
pub(super) const SMALL_GRIP: f64 = 1.0;
/// The kind of a grip too small to hold the part.
pub(super) const GRIP_SMALL: &str = "fixture_grip_small";

/// #8587: the warning for a small grip. `left` mm of the stock is still `in_the`
/// it; it is said when `left` is positive and at most [`SMALL_GRIP`], so that no
/// positive grip length falls into a silent dead band (#9489 review, Class B).
pub(super) fn small(s: &Scene, fixture: &str, left: f64, in_the: &str) -> Option<Finding> {
    (left > 0.0 && left <= SMALL_GRIP).then(|| {
        finding(fixture, &s.setup, &s.held.from, Level::Unchecked, GRIP_SMALL, format!("only {left:.3} mm of the stock is still {in_the}: the grip is too small to hold the part"))
    })
}

/// #8587 review 2, SHOULD-FIX 2: the small grips of several tops at once. A top
/// says its length only when no other top at the same height carries more than the
/// small limit: where another top carries the part well, the small overlap of one
/// top is a fact of the setup, not a grip that is about to fail.
fn carried_elsewhere(s: &Scene, reads: &[(f64, &str, f64)], z: f64, name: &str) -> bool {
    reads.iter().any(|&(z2, n2, l2)| (z - z2).abs() <= s.held.tol && n2 != name && l2 > SMALL_GRIP)
}

/// #8587 review 2, SHOULD-FIX 2: the small grips of several tops at once ([`carried_elsewhere`]).
fn small_among(s: &Scene, reads: &[(f64, &str, f64)], in_the: &str) -> Vec<Finding> {
    reads
        .iter()
        .filter(|&&(z, name, _)| !carried_elsewhere(s, reads, z, name))
        .filter_map(|&(_, name, left)| small(s, name, left, in_the))
        .collect()
}

/// #9505 row 2: the word where the grid cannot read the overlap of a top that
/// carries the part. A read of 0 from a stock without a continuous history says
/// the overlap is smaller than one cell of the grid, not that the top carries
/// nothing: [`small`] needs a length to say, and here there is none. The word
/// says so and names the cell. An exact stock never reads 0 for a top that
/// carries, so the word is gated on the read; a top that another top at the same
/// height carries well is hushed as [`small_among`] hushes it.
fn unread_among(s: &Scene, reads: &[(f64, &str, f64)]) -> Vec<Finding> {
    if s.held.exact() {
        return Vec::new();
    }
    reads
        .iter()
        .filter(|&&(z, name, left)| left <= 0.0 && !carried_elsewhere(s, reads, z, name))
        .map(|&(_, name, _)| {
            finding(
                name,
                &s.setup,
                &s.held.from,
                Level::Unchecked,
                GRIP_SMALL,
                format!("the stock is read in cells of {:.3} mm: the overlap of this fixture is smaller than one cell, so the length of the grip cannot be read; check the setup by hand", s.held.cell()),
            )
        })
        .collect()
}

/// #8587 and #9505: the words of the reads of several tops at once. Each read
/// that is a small grip says its length ([`small_among`]); each read of 0 on a
/// stock the grid reads in cells says that the grid cannot read it
/// ([`unread_among`], #9505 row 2).
pub(super) fn say(s: &Scene, reads: &[(f64, &str, f64)], in_the: &str) -> Vec<Finding> {
    let mut out = small_among(s, reads, in_the);
    out.extend(unread_among(s, reads));
    out
}