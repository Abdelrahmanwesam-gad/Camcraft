//! The small grip of #8587: how much stock a fixture still holds, read from the
//! material inside the footprint of the foot or the jaw, in the fixture's own frame
//! and its contact Z band (#9489 review, Class A; review 2, the class rule: never
//! from the outermost faces of the section). Provenance: our own design over the
//! faces and heights of `held_stock` and the exact point reads of its history,
//! with the fixture figures of `accessory::chuck` and `vise_grip`.

use super::{Finding, Level, Scene, finding};
use crate::accessory::{Accessory, chuck};
use crate::held_stock::{ALL, Foot, Plan, Range, TOL};
use crate::schema::Location;
use crate::vise_grip::around;

/// #8587: a grip that is still in the stock but at most this small, mm, gets the
/// warning that names its length. Above it the grip is taken as it is.
pub(super) const SMALL_GRIP: f64 = 1.0;
/// The kind of a grip too small to hold the part.
pub(super) const GRIP_SMALL: &str = "fixture_grip_small";
/// The step of the coarse scan, mm (#9489 review 2). A run narrower than this
/// step holds no sample of the lattice and reads 0 (#9489 pre-read); a face
/// that touches anyway is read again at [`FINE_STEP`], and a contact that still
/// reads nothing gets the word of [`unread`].
const STEP: f64 = 0.25;
/// The step of the fine re-read, mm: one eighth of [`STEP`]. A run at least
/// this wide holds a sample of the fine lattice, so the 0.2 mm stem of a
/// T-shaped stock and the 0.15 mm ribs of a comb resolve when the coarse
/// lattice misses them (#9489 pre-read of comment 8214851773). A run narrower
/// than this step reads nothing and gets the word of [`unread`].
const FINE_STEP: f64 = STEP / 8.0;
/// The cell of the verification scan, mm: half the film of [`TOL`]. A gap of air
/// wider than this cell always holds the centre of one of its cells, so no gap of
/// real air passes unseen between two covered samples (#9489 pre-read: the lattice
/// step of [`STEP`] is wider than the gaps between the ribs of a comb).
const CELL: f64 = TOL / 2.0;

/// #8587: the warning for a small grip. `left` mm of the stock is still `in_the`
/// it; it is said when `left` is positive and at most [`SMALL_GRIP`] (#9489
/// review, Class B). A face that reads no run never falls into silence: it gets
/// the word of [`unread`], and runs that are chords of a round surface follow
/// the plate rule of the decision file of this PR.
pub(super) fn small(s: &Scene, fixture: &str, left: f64, in_the: &str) -> Option<Finding> {
    (left > 0.0 && left <= SMALL_GRIP).then(|| {
        finding(fixture, &s.setup, &s.held.from, Level::Unchecked, GRIP_SMALL, format!("only {left:.3} mm of the stock is still {in_the}: the grip is too small to hold the part"))
    })
}

/// #8587 review 2, SHOULD-FIX 2: the small grips of several tops at once. A top
/// says its length only when no other top at the same height carries more than the
/// small limit: where another top carries the part well, the small overlap of one
/// top is a fact of the setup, not a grip that is about to fail.
pub(super) fn small_among(s: &Scene, reads: &[(f64, &str, f64)], in_the: &str) -> Vec<Finding> {
    let carried_elsewhere = |z: f64, name: &str| {
        reads.iter().any(|&(z2, n2, l2)| (z - z2).abs() <= s.held.tol && n2 != name && l2 > SMALL_GRIP)
    };
    reads
        .iter()
        .filter(|&&(z, name, _)| !carried_elsewhere(z, name))
        .filter_map(|&(_, name, left)| small(s, name, left, in_the))
        .collect()
}

/// The frame turned a quarter from `plan`: its along is `plan`'s across, and its
/// across is `plan`'s along run the other way.
fn turned_of(plan: &Plan) -> Option<Plan> {
    Plan::through(plan.world(0.0, 0.0), plan.world(0.0, 1.0))
}

/// Does the stock stand in the Z band `band` at the local point (u, v) of `plan`?
/// One exact point ray into the stock's own history (#9489 review 2, the class
/// rule): a read that cannot be made says no material. With `bottom` given, the
/// material must start at that height within the tolerance of the stock: an
/// overhang that floats inside the band is no contact (#9489 review, 5c).
fn stands_at(s: &Scene, plan: &Plan, u: f64, v: f64, band: Range, bottom: Option<f64>) -> bool {
    let (x, y) = plan.world(u, v);
    let Ok(spans) = s.held.body().continuous_spans_at(x, y) else {
        return false;
    };
    spans.iter().any(|&(lo, hi)| {
        bottom.is_none_or(|top| lo <= top + s.held.tol) && hi.min(band.1) - lo.max(band.0) > TOL
    })
}

/// The across positions a scan reads: the ends within one film, and the eighths.
/// The ends catch a thin slice at the edge of the footprint (#9489 review 2:
/// a rail, a tube wall, the sliver of a moved block).
fn across_samples(across: Range) -> Vec<f64> {
    let (lo, hi) = across;
    let w = hi - lo;
    let mut vs: Vec<f64> = (0..=8).map(|k| lo + w * f64::from(k) / 8.0).collect();
    vs[0] = lo + TOL / 2.0;
    vs[8] = hi - TOL / 2.0;
    vs.sort_by(f64::total_cmp);
    vs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    vs
}

/// The along positions a scan reads: the lattice of `step` from the low end,
/// and the two ends within one film of the range.
fn along_samples(range: Range, step: f64) -> Vec<f64> {
    let mut us = vec![range.0 + TOL / 2.0];
    let mut u = range.0;
    while u < range.1 - TOL / 2.0 {
        us.push(u);
        u += step;
    }
    us.push(range.1 - TOL / 2.0);
    us.sort_by(f64::total_cmp);
    us.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    us
}

/// The exact end of the covered material between two samples that disagree:
/// 40 halvings of the gap, as `held_stock_faces::Ray` does (#9489 review 2).
fn edge(s: &Scene, plan: &Plan, band: Range, bottom: Option<f64>, vs: &[f64], from: f64, to: f64) -> f64 {
    let covered = |u: f64| vs.iter().any(|&v| stands_at(s, plan, u, v, band, bottom));
    let (mut a, mut b) = (from, to);
    let first = covered(a);
    for _ in 0..40 {
        let m = 0.5 * (a + b);
        if covered(m) == first {
            a = m;
        } else {
            b = m;
        }
    }
    a
}

/// The pieces of the stock that stand inside `[a, b]`, read at the film scale
/// (#9489 pre-read): the interval is tiled with cells of [`CELL`], every cell
/// centre is read by one exact point ray, and every transition is bisected with
/// [`edge`]. `a` and `b` stand as the material side, as the samples and the
/// bisected edges of the caller do. A gap wider than the cell always holds a
/// centre of one of its cells, so air is never merged into a run; the pieces
/// narrower than the cell are below the resolution of the film and are dropped,
/// as [`TOL`] drops a column no taller than the film.
fn verified(s: &Scene, plan: &Plan, band: Range, bottom: Option<f64>, vs: &[f64], a: f64, b: f64) -> Vec<(f64, f64)> {
    let w = b - a;
    if w <= 0.0 {
        return Vec::new();
    }
    let covered = |u: f64| vs.iter().any(|&v| stands_at(s, plan, u, v, band, bottom));
    let n = (w / CELL).ceil() as usize;
    let mut out: Vec<(f64, f64)> = Vec::new();
    let mut open = true; // `a` stands as the material side
    let mut from = a;
    let mut last_c = a;
    let mut last_u: Option<f64> = None;
    for k in 0..n {
        let m = a + w * (k as f64 + 0.5) / n as f64;
        if covered(m) {
            if let Some(lu) = last_u {
                // The air ended: the exact edge between the last open cell and
                // this covered one starts the next piece.
                from = edge(s, plan, band, bottom, vs, lu, m);
            }
            open = true;
            last_c = m;
            last_u = None;
        } else if open {
            // The material ended inside the open piece: the exact edge between
            // the last covered cell and this open one ends it.
            out.push((from, edge(s, plan, band, bottom, vs, last_c, m)));
            open = false;
            last_u = Some(m);
        } else {
            last_u = Some(m);
        }
    }
    if open {
        // The piece reaches `b`, the material side the caller gave.
        out.push((from, b));
    } else if let Some(lu) = last_u {
        // The last cell is open; `b` stands as material, so the piece from the
        // exact edge to `b` closes it. It has no width when no material stands
        // below `b`, and the filter below drops it.
        out.push((edge(s, plan, band, bottom, vs, lu, b), b));
    }
    out.retain(|&(lo, hi)| hi - lo > CELL);
    out
}

/// The runs of the stock that stands in the band `band`, along the range `range`
/// of `plan`, over the across band `across`. A run that touches an end of the
/// range reaches that end. Each transition is read exactly by bisection
/// (#9489 review 2, the class rule), and every run is read again at the film
/// scale (#9489 pre-read): the lattice of [`STEP`] is wider than the gaps of a
/// comb, so [`verified`] takes the air out of the merged samples and returns the
/// pieces of the material, each with its exact ends.
fn runs(s: &Scene, plan: &Plan, band: Range, bottom: Option<f64>, range: Range, across: Range) -> Vec<(f64, f64)> {
    let vs = across_samples(across);
    runs_at(s, plan, band, bottom, range, &vs, STEP)
}

/// #9489 point C: the same scan with the across samples at the lattice step of
/// [`STEP`] instead of the eighths. A slice thinner than one eighth of the foot
/// can fall between two across samples and read 0; the lattice hits any slice
/// at least [`STEP`] wide. The miss path of [`on_feet`] reads with it.
fn runs_dense(s: &Scene, plan: &Plan, band: Range, bottom: Option<f64>, range: Range, across: Range) -> Vec<(f64, f64)> {
    let vs = along_samples(across, STEP);
    runs_at(s, plan, band, bottom, range, &vs, STEP)
}

/// The scan along `range` at the lattice step `step`: [`STEP`] for the coarse
/// reads, [`FINE_STEP`] for the fine re-read of a face that touches and reads
/// nothing (#9489 pre-read).
fn runs_at(s: &Scene, plan: &Plan, band: Range, bottom: Option<f64>, range: Range, vs: &[f64], step: f64) -> Vec<(f64, f64)> {
    let us = along_samples(range, step);
    // #9489 review 2, SHOULD-FIX 2: one pass flags every along sample and every
    // across sample; the film-scale verification reads only the across samples
    // that stood, and the bisections keep the full list.
    let mut flags = vec![false; us.len()];
    let mut hit = vec![false; vs.len()];
    for (i, &u) in us.iter().enumerate() {
        for (j, &v) in vs.iter().enumerate() {
            if stands_at(s, plan, u, v, band, bottom) {
                flags[i] = true;
                hit[j] = true;
            }
        }
    }
    let active: Vec<f64> = vs.iter().copied().zip(hit).filter(|&(_, h)| h).map(|(v, _)| v).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < flags.len() {
        if !flags[i] {
            i += 1;
            continue;
        }
        let i0 = i;
        while i < flags.len() && flags[i] {
            i += 1;
        }
        let lo = if i0 == 0 {
            range.0
        } else {
            edge(s, plan, band, bottom, vs, us[i0 - 1], us[i0])
        };
        let hi = if i == flags.len() {
            range.1
        } else {
            edge(s, plan, band, bottom, vs, us[i - 1], us[i])
        };
        // #9489 pre-read: the merged samples of one run can hold air wider
        // than the lattice step. The run is read again at the film scale, and
        // the pieces of the material take the place of the merged run.
        out.extend(verified(s, plan, band, bottom, &active, lo, hi));
    }
    out
}

/// The sum of the runs: the length of the material, the air between the runs
/// left out (#9489 point A, the class of review 2 BLOCKER 2, as [`jaw_grip`]):
/// the extent from the first start to the last end counts the air between two
/// runs on one foot as held stock.
fn summed(runs: &[(f64, f64)]) -> f64 {
    runs.iter().map(|r| r.1 - r.0).sum()
}

/// What one jaw face reads from its thin strip (#9489 pre-read): a flat contact
/// of a length, a line contact that says no length, or a contact that cannot be
/// read at all.
enum FaceGrip {
    /// A flat contact of this many mm stands against the face.
    Read(f64),
    /// Every run of the strip is the chord of a round surface: a line contact
    /// says no length (the plate rule of the decision file, as the carriers say
    /// it for a bar on a plate).
    Line,
    /// The face touches and no run can be read: the contact is narrower than
    /// [`FINE_STEP`], or the read fails. The word says it cannot be read; it
    /// never yields to the other jaw.
    Miss,
}

/// What the two jaws say together (#9489 pre-read): the least flat contact, a
/// line contact on every face, or an unreadable contact on a jaw that touches.
pub(super) enum JawGrip {
    /// The least flat contact of the jaws, in mm: the word of [`small`].
    Length(f64),
    /// Every run of both faces is a chord of a round surface: no word, the
    /// stock is held in a line (the decision file names the rule).
    Line,
    /// A jaw that touches has no readable contact: the word of [`unread`].
    Unread,
}

/// The length of the stock between the jaws of the frame `plan`: each face reads
/// one thin strip against it (the depth of the film plus one TOL, so a wide body
/// cannot mask the small contact of a tab at a face), and the judge takes the
/// least of the jaws (#9489 review 2, BLOCKER 2 and BLOCKER 4). A face that
/// touches and reads no run is read again at the fine lattice, and a contact
/// that still reads nothing gets the word of [`unread`]; it never silently
/// yields to the other jaw (#9489 pre-read). A run whose material recedes from
/// the face toward its ends is the chord of a round surface, and the plate rule
/// of the decision file suppresses it.
///
/// The fine re-read and the word of [`unread`] stand on an exact stock body
/// alone (`Held::exact`: a declared box or bar, a closed model mesh). An open
/// model mesh - facets that do not pair up - has no exact body: the world reads
/// it from its grid, and that read is partial. A face that reads no run may
/// still touch, and a fine re-read of the partial mesh can resolve a sliver
/// that is not the contact. Such a body states nothing rather than a wrong
/// length, as the decision file names: a face that reads nothing drops, as it
/// did before #9489.
pub(super) fn jaw_grip(s: &Scene, plan: &Plan, band: Range, along: Range, jaws: Range) -> JawGrip {
    let deep = s.held.tol + TOL;
    let exact = s.held.exact();
    let mut reads = Vec::new();
    for (face, face_at_lo) in [(jaws.0, true), (jaws.1, false)] {
        let across = if face_at_lo { (face, face + deep) } else { (face - deep, face) };
        reads.push(face_grip(s, plan, band, along, across, face_at_lo, exact));
    }
    if exact && reads.iter().any(|r| matches!(r, FaceGrip::Miss)) {
        return JawGrip::Unread;
    }
    let flats = reads
        .iter()
        .filter_map(|r| match r {
            FaceGrip::Read(x) => Some(*x),
            FaceGrip::Line | FaceGrip::Miss => None,
        })
        .collect::<Vec<f64>>();
    match flats.into_iter().reduce(f64::min) {
        Some(left) => JawGrip::Length(left),
        None => JawGrip::Line,
    }
}

/// One face and its thin strip: the coarse read at [`STEP`], the fine re-read
/// at [`FINE_STEP`] when the coarse read is empty and the body is exact (see
/// [`jaw_grip`]), and the chord rule on the runs that stand.
fn face_grip(s: &Scene, plan: &Plan, band: Range, along: Range, across: Range, face_at_lo: bool, exact: bool) -> FaceGrip {
    let vs = across_samples(across);
    let mut runs = runs_at(s, plan, band, None, along, &vs, STEP);
    if runs.is_empty() && exact {
        // #9489 pre-read: the face touches and the coarse lattice read nothing.
        // A run narrower than the lattice step holds no sample; the fine lattice
        // resolves a run at least [`FINE_STEP`] wide (a 0.2 mm stem, a 0.15 mm
        // rib). What still reads nothing is unreadable, not zero.
        runs = runs_at(s, plan, band, None, along, &vs, FINE_STEP);
    }
    if runs.is_empty() {
        return FaceGrip::Miss;
    }
    let flat: f64 = runs
        .iter()
        .filter(|&&(lo, hi)| !is_a_chord(s, plan, band, &vs, face_at_lo, lo, hi))
        .map(|&(lo, hi)| hi - lo)
        .sum();
    if flat > 0.0 {
        FaceGrip::Read(flat)
    } else {
        FaceGrip::Line
    }
}

/// Is this run the chord of a round surface rather than a flat grip against the
/// jaw face? The sample nearest the face that stands at the middle of the run
/// must stand near the ends too: a flat face stands at every along position of
/// the run, and the chord of a round surface stands only near its tangent and
/// recedes from the face toward its ends (a 6 mm bar in the strip reads a chord
/// near 0.9 mm, and the number is a result of the strip depth, not of the grip -
/// #9489 pre-read). The probe is conservative: any hit at an end reads as flat
/// and the word speaks; a false warning is the safe direction, the silent miss
/// is the failure this removes. A run narrower than two cells is taken as flat:
/// its end probes would cross the run. A tilted face can read as a chord when
/// it recedes past the sample spacing at both ends; that is a named limit of
/// the decision file.
fn is_a_chord(s: &Scene, plan: &Plan, band: Range, vs: &[f64], face_at_lo: bool, lo: f64, hi: f64) -> bool {
    if hi - lo <= 2.0 * CELL {
        return false;
    }
    let (u0, u1, mid) = (lo + CELL, hi - CELL, 0.5 * (lo + hi));
    let stands = |u: f64, v: f64| stands_at(s, plan, u, v, band, None);
    let mut face_first: Box<dyn Iterator<Item = f64> + '_> = if face_at_lo {
        Box::new(vs.iter().copied())
    } else {
        Box::new(vs.iter().copied().rev())
    };
    let Some(v_near) = face_first.find(|&v| stands(mid, v)) else {
        // Nothing stands at the middle of the run: not a chord read. Treat it
        // as flat; the word speaks, and it is never silent.
        return false;
    };
    !stands(u0, v_near) && !stands(u1, v_near)
}

/// #9489 pre-read: the word for a jaw that touches the stock and reads no
/// contact. It claims no length, and the length of the other jaw never stands
/// in its place. The kind is [`GRIP_SMALL`] so the own-stock path keeps it, as
/// it keeps the word of [`small`].
pub(super) fn unread(s: &Scene, fixture: &str) -> Finding {
    finding(fixture, &s.setup, &s.held.from, Level::Unchecked, GRIP_SMALL, "a jaw touches the stock, and the length of the grip cannot be read: the contact may be too small to hold the part".into())
}

/// The stock's extent along and across `plan` at the contact band around `z`,
/// read from the stock's own faces (#9489 review, Class A).
pub(super) fn spans_at(s: &Scene, plan: &Plan, z: f64) -> Option<(Range, Range)> {
    let band = (z - s.held.tol, z + s.held.tol + 4.0 * TOL);
    let across = s.held.faces(plan, band, ALL).ok()??;
    let on = s.held.faces(&turned_of(plan)?, band, ALL).ok()??;
    Some(((-on.1, -on.0), across))
}

/// The overlap of two ranges when it is not empty (#9489 review 2, SHOULD-FIX 2):
/// no material stands outside the footprint that [`spans_at`] reads at the same
/// band, so the scan of a foot reads the clip and nothing else.
fn meet(a: Range, b: Range) -> Option<Range> {
    let (lo, hi) = (a.0.max(b.0), a.1.min(b.1));
    (hi > lo).then_some((lo, hi))
}

/// How much of the piece still lies on the feet of a top at the height `top_z`,
/// mm: the largest overlap of one foot, read from the material inside each foot
/// in the band of the contact (#9489 review 2, BLOCKER 1): the sums of the runs
/// of the covered material along and across the foot, then the branch of the
/// older read on those sums. A foot that lies wholly within the stock across
/// reports the overlap along; a foot that lies wholly within the stock along
/// reports the overlap across; else the smaller of the two (#9489 review,
/// SHOULD-FIX 1; both branches weigh the foot's own extent, 5b). The air
/// between two runs on one foot is no hold (#9489 point A, as [`jaw_grip`]), and
/// a scan that reads 0 is read again at the lattice step, alone or with its twin
/// (#9489 points C and D), unless the heights read says no material stands under
/// the foot (#9489 review 2, SHOULD-FIX 2).
pub(super) fn on_feet(s: &Scene, plan: &Plan, top_z: f64, feet: &[Foot]) -> f64 {
    let Some((su, sv)) = spans_at(s, plan, top_z) else {
        return 0.0;
    };
    let Some(turned) = turned_of(plan) else {
        return 0.0;
    };
    let band = (top_z - s.held.tol, top_z + s.held.tol + 4.0 * TOL);
    feet.iter()
        .map(|f| {
            // #9489 review 2, SHOULD-FIX 2: the scan reads the clip of the foot
            // against the footprint of the stock at the same band; no material
            // stands outside it, so the clip only shortens the scan.
            let (Some(fa), Some(fb)) = (meet(f.0, su), meet(f.1, sv)) else {
                return 0.0;
            };
            // The across scan runs in the frame turned a quarter: its along is
            // this plan's across, and its across is this plan's along the other
            // way. The foot then reads (f.1, -f.0) in that frame, and the runs
            // it finds lie along the foot's own across (#9489 review 2: both
            // reads take the material inside the foot in their own
            // direction).
            let (ou, ov) = (
                summed(&runs(s, plan, band, Some(top_z), fa, fb)),
                summed(&runs(s, &turned, band, Some(top_z), fb, (-fa.1, -fa.0))),
            );
            // #9489 points C and D: a scan reads 0 when its across samples fall
            // between the slices of the foot that the eighths miss. When the
            // other scan sees material, or when both read 0 - on_feet reads only
            // a top that carries, so a zero from both is a miss, not an empty
            // foot - the missed scans are read again with the across samples at
            // the lattice step ([`runs_dense`]), which hits any slice at least
            // one step wide.
            let (ou, ov) = if ou == 0.0 && ov == 0.0 {
                // #9489 review 2, SHOULD-FIX 2: when the heights read says no
                // material stands under the foot, the dense rescan reads the
                // same 0; the skip saves the lattice for an empty foot.
                if s.held.heights(plan, *f).is_none() {
                    (0.0, 0.0)
                } else {
                    (
                        summed(&runs_dense(s, plan, band, Some(top_z), fa, fb)),
                        summed(&runs_dense(s, &turned, band, Some(top_z), fb, (-fa.1, -fa.0))),
                    )
                }
            } else if ou == 0.0 && ov > 0.0 {
                (summed(&runs_dense(s, plan, band, Some(top_z), fa, fb)), ov)
            } else if ov == 0.0 && ou > 0.0 {
                (ou, summed(&runs_dense(s, &turned, band, Some(top_z), fb, (-fa.1, -fa.0))))
            } else {
                (ou, ov)
            };
            if ov >= f.1.1 - f.1.0 - s.held.tol {
                ou
            } else if ou >= f.0.1 - f.0.0 - s.held.tol {
                ov
            } else {
                ou.min(ov)
            }
        })
        .fold(0.0, f64::max)
}

/// The length of the stock still in the jaws of chuck `a` at `at`, over the
/// heights from `low` up: the smallest of the per-jaw grips. Each grip is the
/// sum of the pieces of the stock that stand in the window of the jaws at the
/// wall of the bore, read by one exact point ray (#9489 review 2, SHOULD-FIX 1):
/// a groove between the pieces is no hold. Where the ray cannot be read, the
/// older heights read stands.
pub(super) fn chuck_span(s: &Scene, a: &Accessory, at: &Location, low: f64) -> Option<f64> {
    let deep = chuck::hold_length(a)?;
    let own = Plan::of(at)?;
    let (jaws, wide, r) = match a {
        Accessory::ThreeJawChuck(c) => (3_u32, c.jaw_width, 0.5 * c.grip_diameter),
        Accessory::FourJawChuck(c) => (4, c.jaw_width, 0.5 * c.grip_diameter),
        // A collet closes all round.
        Accessory::ColletChuck(c) => (24, 1.0, 0.5 * c.collet_bore),
        _ => return None,
    };
    // The strip at the wall of the bore: inside the flats a round model can
    // stand, and no further out than the bore itself. Each side is one TOL
    // wide more, so the film of `inside` leaves the band from the flats to the
    // wall of the bore: a narrow jaw still reads the stock where its band
    // meets the wall.
    let strip = (r - super::other::flats_of(a) - s.held.tol, r + s.held.tol);
    // #9489 review 2, BLOCKER 1 (B2): the ray stands at the inner acceptance
    // bound of the strip, not at its middle; the middle falls into the air
    // inside a small bar when the flats of the model are under half the film.
    // B1: each jaw reads at its true radial vector, the first jaw at +x.
    let ray = r - super::other::flats_of(a).max(s.held.tol) - 0.5 * TOL;
    let grips = (0..jaws).filter_map(|k| {
        let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / f64::from(jaws)).sin_cos();
        let (x, y) = own.world(ray * cos, ray * sin);
        let grip = if let Ok(spans) = s.held.body().continuous_spans_at(x, y) {
            spans
                .iter()
                .map(|&(lo, hi)| (hi.min(low + deep) - lo.max(low)).max(0.0))
                .sum::<f64>()
        } else {
            // No exact read: the frame that has this jaw on its far side, and
            // the oldest read of the strip. The foot is (along, across) as the
            // frames of `worst_jaw` build it: along is the tangential jaw
            // width, across is the radial contact strip (#9489 review 2,
            // BLOCKER 1).
            let plan = Plan::through(own.world(0.0, 0.0), own.world(sin, -cos))?;
            let span = s.held.heights(&plan, (around(0.0, wide), strip))?;
            span.1.min(low + deep) - span.0.max(low)
        };
        (grip > 0.0).then_some(grip)
    });
    grips.reduce(f64::min)
}
