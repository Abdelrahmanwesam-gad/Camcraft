//! #9950: the first traverse of an on-centre Drill that a turning post writes, read against the setup's steel; our own reading of the shop rule "never traverse through uncut stock or steel" (machine-tool handbooks), no vendor material consulted.
//!
//! A turning post opens such a section with one diagonal rapid,
//! `G00 X0. Z<R>`, from the place where the tool stands: it writes only
//! the end of a rapid, so the clearance height is not in the program. The
//! mill's first-traverse law (`first_traverse`) reads the clearance.
//!
//! The law asks which post writes the section, not which kind of work the
//! setup holds. On a lathe and on a mill-turn a section that turns the work
//! posts only through a turning post (`posting_serves`). A mill that holds
//! the part in its spindle (`part_in_spindle`) posts through a mill post,
//! which goes to the clearance height first: this law does not read it.

use crate::cl::Toolpath;
use crate::lathe_voice::{LatheVoice, voice};
use crate::machine::Kind;
use crate::verify::{self, Warning};

use super::OpParams;
use super::first_traverse::Over;
use super::material::Z_TOL;

/// Whether a setup on a machine of kind `mounted` can post `params` with the
/// diagonal first rapid: a Drill with no cross holes, on a machine with a work
/// spindle. `mounted` is the kind of the machine (`machine::kind_of_setup`),
/// never the kind of the work (`part_in_spindle::work_kind`).
pub(super) fn may_answer(mounted: Kind, params: &OpParams) -> bool {
    matches!(mounted, Kind::Lathe | Kind::MillTurn) && matches!(params, OpParams::Drill { cross, .. } if cross.is_empty())
}

/// Whether a turning post writes this Drill's section. A lathe drills on its
/// spindle axis only. A mill-turn does so for an on-centre hole about the work
/// offset `origin`; it posts each other hole through a mill post.
pub(super) fn answers(mounted: Kind, lathe_tool: bool, params: &OpParams, path: &Toolpath, origin: [f64; 3]) -> bool {
    !lathe_tool
        && may_answer(mounted, params)
        && (mounted == Kind::Lathe || voice(params, path, origin) == LatheVoice::WorkSpindle)
}

/// Add the verdict to `warns` when the R plane of the first hole stands under
/// the top of a fixture. `path` is an upright path that [`answers`] accepts.
///
/// R comes from the cycle record, not from the end of the first move: with the
/// clearance not over R that move is a rapid of no length (#9651), and a path
/// from before #9651 opens with the plunge.
pub(super) fn judge(path: &Toolpath, over: &Over<'_>, warns: &mut Vec<Warning>) {
    let Some(mut first) = path.moves.first().copied() else { return };
    first.from.z = path.cycles.first().map_or(first.to.z, |c| c.r_z);
    let at_r = Toolpath::new(vec![first]);
    if let Some(mut w) = verify::first_traverse_low(&at_r, f64::NEG_INFINITY, over.fixtures, |p| p.z, Z_TOL) {
        if let Warning::FirstTraverseLow { lathe, .. } = &mut w {
            *lathe = true;
        }
        warns.push(w);
    }
}
