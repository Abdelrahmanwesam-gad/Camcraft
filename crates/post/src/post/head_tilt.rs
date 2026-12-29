//! The tilting-head refusal of the posts that write for a rotary table
//! (issue #9864): one rule and one text, in the prelude every post script
//! sees.
//!
//! Provenance: original. The pose law is our own (`cl::pose`): the tool axis
//! is Rz(C) Ry(B) Rx(A) Z.
//!
//! Such a post writes the positions of a part that a table turned. When the
//! rotary that makes the tilt stands in the head, the part stands still, and
//! each of these positions is wrong.
//!
//! The law, for a record that leans the tool:
//! - an A that the machine states in the head (`turnsPart` false) refuses it;
//! - a B in the head refuses it only when no A about X reaches the tilt;
//! - an upright record, and a rotary that does not say what it turns
//!   (`turnsPart` unstated, a job from before #804), are not judged here.
//!
//! The use, from a post script: `headTilt(p, post, where)` gives the refusal
//! text, or `""`. `post` is the name of the post, `where` the words that name
//! the operation (or `""`). The script counts it with its own `msg`.

/// Appended to [`super::js::PRELUDE`]: plain JS, no host calls.
pub const HEAD_TILT_JS: &str = r#"
// #9864 (head_tilt.rs): a post for a table refuses a tilt of the head.
function headTilt(p, post, where) {
  function deg(v) { return v !== null && v !== undefined && isFinite(v) ? Number(v) : 0; }
  function word(l, v) { return l + String(Number(v.toFixed(3)) || 0); }
  var a = deg(p.A), b = deg(p.B), r = Math.PI / 180;
  var ax = Math.cos(a * r) * Math.sin(b * r), ay = -Math.sin(a * r), az = Math.cos(a * r) * Math.cos(b * r);
  if (Math.abs(ax) < 1e-8 && Math.abs(ay) < 1e-8 && az > 0) return "";  // upright
  var m = typeof machine !== "undefined" && machine ? machine : {};
  var rs = Array.isArray(m.rotaries) ? m.rotaries : [], inHead = "";
  for (var i = 0; i < rs.length && !inHead; i++) {
    var n = String(rs[i].name || "").toUpperCase();
    if (rs[i].turnsPart === false && (n === "A" || (n === "B" && Math.abs(ax) > 1e-9))) inHead = n;
  }
  if (!inHead) return "";
  return "tilt " + word("A", a) + " " + word("B", b) + (where || "") + " - " + (m.name || m.model || "this machine") + " has its " + inHead
    + " axis in the head, so the part does not turn; the " + post + " post writes the positions of a part that a table turns; select a post for a tilting head (Fanuc or Doosan DNM)";
}
"#;
