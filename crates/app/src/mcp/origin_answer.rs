//! #8281: every caller of an MCP tool (the MCP server, the window's live
//! bridge, a script's `cam.call`) comes through `tools::call`, so this is
//! the one place an answer names the origins anchored on a stock point that
//! its call carried (a stock change, a part move or alignment, a re-import,
//! undo and redo alike) in `origins_moved`; no key when none moved. A
//! refusal that still carried one says so in its text. Also `lowered_feeds` (#9632): the
//! operations whose feeds went down beside the call, "1 operation: lower feeds for Mild steel",
//! and `kept_stock_material`: the setups that run another material than their block since the call.
//! Provenance: our own code over our own WCS watch.

use serde_json::{Value, json};

use crate::script::Env;
use crate::stock_material_kept;
use crate::wcs_origin_watch::OriginWatch;

/// Run one tool by name; its answer names the origins that it carried.
pub(super) fn call(env: &mut Env, name: &str, args: &Value, headless: bool) -> Result<Value, String> {
    let step = env.session.history().top_id();
    let known = stock_material_kept::notes(env.session.world());
    let mut answer = watched(env, |env| super::tools::dispatch(env, name, args, headless));
    // #9632: the feeds of operations that the call does not name.
    let lowered = env.session.history().lowered().filter(|_| env.session.history().top_id() > step);
    if let (Some(lowered), Ok(Value::Object(out))) = (lowered, &mut answer) {
        out.insert("lowered_feeds".into(), json!(lowered));
    }
    let mut kept = stock_material_kept::notes(env.session.world());
    kept.retain(|line| !known.contains(line));
    if let (false, Ok(Value::Object(out))) = (kept.is_empty(), &mut answer) {
        out.insert(stock_material_kept::KEPT_STOCK_MATERIAL.into(), json!(kept));
    }
    answer
}

/// Run `call` on `env` and name in its answer the origins it carried.
fn watched(env: &mut Env, call: impl FnOnce(&mut Env) -> Result<Value, String>) -> Result<Value, String> {
    let watch = OriginWatch::take(env.session.world());
    let outcome = call(env);
    let moved = watch.moved_words(env.session.world());
    if moved.is_empty() {
        return outcome;
    }
    match outcome {
        Ok(mut value) => {
            if let Some(out) = value.as_object_mut() {
                out.insert("origins_moved".into(), json!(moved));
            }
            Ok(value)
        }
        Err(e) => Err(format!("{e} ({} moved with the stock)", moved.join(", "))),
    }
}

#[cfg(test)]
#[path = "origin_answer_tests.rs"]
mod tests;
