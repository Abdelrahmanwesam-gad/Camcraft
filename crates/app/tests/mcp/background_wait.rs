//! #9465: `verify` and `post` sent while a `generate` runs name that
//! generate and say to wait; they never tell the client to generate again.
//! `get_job` still answers (#3035).
//!
//! Provenance: our own tests over our own server; no HSMWorks material.
//!
//! Gate map: covers app::mcp (background, background::wait).

use super::*;

/// The answer text of a refused call, which must be the next line.
fn refusal(s: &Session, id: i64, tool: &str, args: Value) -> String {
    s.call(id, tool, args);
    let reply = s.next();
    assert_eq!(reply["id"], json!(id), "{reply}");
    assert_eq!(reply["result"]["isError"], json!(true), "{tool}: {reply}");
    reply["result"]["content"][0]["text"].as_str().expect("text").to_string()
}

#[test]
fn verify_and_post_during_a_generate_name_it_and_say_to_wait() {
    let s = one_face();
    s.call(10, "generate", json!({ "name": "First" }));
    for (id, tool, args) in [(11, "verify", json!({})), (12, "post", json!({ "output": "never-written.nc" }))] {
        let text = refusal(&s, id, tool, args);
        assert!(text.contains("refused while generate runs (First)") && text.contains("wait"), "{tool}: {text}");
        assert!(!text.contains("generate it first"), "{tool}: {text}");
    }
    s.ok(13, "get_job", json!({ "summary": true }));
    s.release();
    let done = s.next();
    assert_eq!(done["id"], json!(10), "{done}");
    s.finish();
}
