//! The small grip of #8587: how much stock a fixture still holds, read from the
//! material inside the footprint of the foot or the jaw, in the fixture's own frame
//! and its contact Z band (#9489 review, Class A; review 2, the class rule: never
//! from the outermost faces of the section). Provenance: our own design over the
//! faces and heights of `held_stock` and the exact point reads of its history,
//! with the fixture figures of `vise_grip`. The chuck jaws read their own module
//! (`seat_check_grip_chuck`).

use super::Scene;
use super::grip_word::SMALL_GRIP;
use crate::held_stock::{ALL, Foot, Plan, Range, TOL};

/// The step of the scan, mm: a run of covered material at least this wide holds a
/// sample of the lattice, so no run is missed (#9489 review 2).
const STEP: f64 = 0.25;
/// The cell of the verification scan, mm: half the film of [`TOL`]. A gap of air
/// wider than this cell always holds the centre of one of its cells, so no gap of
/// real air passes unseen between two covered samples (#9489 pre-read: the lattice
/// step of [`STEP`] is wider than the gaps between the ribs of a comb).
const CELL: f64 = TOL / 2.0;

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

/// The along positions a scan reads: the lattice of [`STEP`] from the low end,
/// and the two ends within one film of the range.
fn along_samples(range: Range) -> Vec<f64> {
    let mut us = vec![range.0 + TOL / 2.0];
    let mut u = range.0;
    while u < range.1 - TOL / 2.0 {
        us.push(u);
        u += STEP;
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
    runs_at(s, plan, band, bottom, range, &vs)
}

/// #9489 point C: the same scan with the across samples at the lattice step of
/// [`STEP`] instead of the eighths. A slice thinner than one eighth of the foot
/// can fall between two across samples and read 0; the lattice hits any slice
/// at least [`STEP`] wide. The miss path of [`on_feet`] reads with it.
fn runs_dense(s: &Scene, plan: &Plan, band: Range, bottom: Option<f64>, range: Range, across: Range) -> Vec<(f64, f64)> {
    let vs = along_samples(across);
    runs_at(s, plan, band, bottom, range, &vs)
}

fn runs_at(s: &Scene, plan: &Plan, band: Range, bottom: Option<f64>, range: Range, vs: &[f64]) -> Vec<(f64, f64)> {
    let us = along_samples(range);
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
/// left out (#9489 point A, the class of review 2 BLOCKER 2, as [`jaw_span`]):
/// the extent from the first start to the last end counts the air between two
/// runs on one foot as held stock.
fn summed(runs: &[(f64, f64)]) -> f64 {
    runs.iter().map(|r| r.1 - r.0).sum()
}

/// The length of the stock between the jaws of the frame `plan`: the sum of the
/// runs of the stock that stands within the jaws' across band `across`, along the
/// range `along` of the frame, in the Z band `z` (#9489 review 2, BLOCKER 2): a
/// gap between the runs is no hold, so the runs are summed, not taken from the
/// outermost faces of the section. The vise judge calls it once per jaw face with
/// a thin strip against that face, and takes the least of the jaws (#9489 review
/// 2, BLOCKER 4).
pub(super) fn jaw_span(s: &Scene, plan: &Plan, z: Range, along: Range, across: Range) -> Option<f64> {
    let runs = runs(s, plan, z, None, along, across);
    (!runs.is_empty()).then(|| summed(&runs))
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

/// #9505 (review 5a of #9489): the thinnest line of material that a standing
/// scan of the foot reads, mm. The sums of [`on_feet`] project the whole foot,
/// so a diagonal or an L-shaped contact reads the wide sum where the true grip
/// is the thin chord of one line. Both frames are read, one across sample at a
/// time; a line that reads 0 is air, not a grip. A chord narrower than [`STEP`]
/// can fall between the lattice samples: the presence of a small grip is what
/// this reads, not its exact length.
fn thinnest(s: &Scene, plan: &Plan, turned: &Plan, band: Range, top_z: f64, fa: Range, fb: Range) -> f64 {
    let mut thin = f64::INFINITY;
    for v in across_samples(fb) {
        let line = summed(&runs_at(s, plan, band, Some(top_z), fa, &[v]));
        if line > 0.0 {
            thin = thin.min(line);
        }
    }
    for u in across_samples(fa) {
        let line = summed(&runs_at(s, turned, band, Some(top_z), fb, &[-u]));
        if line > 0.0 {
            thin = thin.min(line);
        }
    }
    thin
}

/// How much of the piece still lies on the feet of a top at the height `top_z`,
/// mm: the largest overlap of one foot, read from the material inside each foot
/// in the band of the contact (#9489 review 2, BLOCKER 1): the sums of the runs
/// of the covered material along and across the foot, then the branch of the
/// older read on those sums. A foot that lies wholly within the stock across
/// reports the overlap along; a foot that lies wholly within the stock along
/// reports the overlap across; else the smaller of the two (#9489 review,
/// SHOULD-FIX 1; both branches weigh the foot's own extent, 5b). The air
/// between two runs on one foot is no hold (#9489 point A, as [`jaw_span`]), and
/// a scan that reads 0 is read again at the lattice step, alone or with its twin
/// (#9489 points C and D), unless the heights read says no material stands under
/// the foot (#9489 review 2, SHOULD-FIX 2). A read past [`SMALL_GRIP`] is read
/// again line by line for the thin chord of a diagonal or L-shaped contact
/// (#9505, review 5a of #9489).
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
            let read = if ov >= f.1.1 - f.1.0 - s.held.tol {
                ou
            } else if ou >= f.0.1 - f.0.0 - s.held.tol {
                ov
            } else {
                ou.min(ov)
            };
            // #9505 (review 5a of #9489): the sums above project the whole foot.
            // When the projected read passes the small limit, the foot is read
            // again line by line ([`thinnest`]): a diagonal or an L-shaped
            // contact grips by its thin chord, not by its wide sum.
            if read > SMALL_GRIP {
                let thin = thinnest(s, plan, &turned, band, top_z, fa, fb);
                if (0.0..=SMALL_GRIP).contains(&thin) {
                    return thin;
                }
            }
            read
        })
        .fold(0.0, f64::max)
}
