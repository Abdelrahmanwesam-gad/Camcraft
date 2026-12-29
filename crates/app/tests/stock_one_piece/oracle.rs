//! Which posts must be held, worked out from the text of the project file and not from the app: one
//! pass over the setups in their order, with the metal that is in the machine.
//! Provenance: our own tests.

use std::collections::BTreeSet;

use serde_json::Value;

use super::doc::Doc;

struct Setup {
    name: String,
    /// Its own word, else the one of the document.
    says: Option<String>,
    has_stock: bool,
    source: Option<String>,
    hold: Value,
    cuts: bool,
}

fn setups(file: &Value) -> Vec<Setup> {
    let entities = file["entities"].as_array().expect("entities");
    let named = |name: &Value| entities.iter().find(|e| e["name"] == *name);
    let mut rows: Vec<(u64, Setup)> = entities
        .iter()
        .filter(|e| e["setup"].is_object())
        .map(|e| {
            let (setup, stock) = (&e["setup"], named(&e["setup"]["stock"]));
            let word = stock.map(|s| &s["stock_material"]).filter(|m| m.is_string()).unwrap_or(&file["material"]);
            let row = Setup {
                name: e["name"].as_str().expect("a name").to_owned(),
                says: word.as_str().map(str::to_owned),
                has_stock: stock.is_some(),
                source: setup["stock_source"].as_str().map(str::to_owned),
                hold: setup["part_alignment"].clone(),
                cuts: false,
            };
            (setup["order"].as_u64().expect("an order"), row)
        })
        .collect();
    rows.sort_by_key(|(order, _)| *order);
    let mut rows: Vec<Setup> = rows.into_iter().map(|(_, s)| s).collect();
    for e in entities.iter().filter(|e| e["operation"].is_object() && e["operation"]["suppressed"] != Value::Bool(true)) {
        // The Face, the laser and the others of these tests all cut; a probe does not.
        let probe = named(&e["operation"]["tool"]).is_some_and(|t| t["tool"]["kind"] == "probe");
        let of = e["operation"]["setup"].as_str().map_or(Some(0), |s| rows.iter().position(|r| r.name == s));
        if let Some(row) = of.and_then(|i| rows.get_mut(i)).filter(|_| !probe) {
            row.cuts = true;
        }
    }
    rows
}

/// Each setup that cuts the block of an earlier one in another material, with that one.
pub fn pairs(d: &Doc) -> BTreeSet<(String, String)> {
    law(d).0
}

/// The pairs, and each setup that cuts such a block and states no material where the other one of
/// the two states one.
pub fn law(d: &Doc) -> (BTreeSet<(String, String)>, BTreeSet<String>) {
    let rows = setups(&serde_json::from_str(&d.text()).expect("json"));
    let (mut pairs, mut silent) = (BTreeSet::new(), BTreeSet::new());
    // The setup that the metal in the machine is of: a setup with its own stock brings another piece.
    let mut metal = 0;
    for (i, row) in rows.iter().enumerate().skip(1) {
        let takes = match row.source.as_deref() {
            Some(word) => word == "from_previous",
            None => rows[i - 1].hold != row.hold,
        };
        if !takes {
            metal = i;
            continue;
        }
        let first = &rows[metal];
        if !row.cuts || !first.has_stock {
            continue;
        }
        match (&first.says, &row.says) {
            (Some(a), Some(b)) if a != b => drop(pairs.insert((row.name.clone(), first.name.clone()))),
            (Some(_), None) => drop(silent.insert(row.name.clone())),
            (None, Some(_)) if first.cuts => drop(silent.insert(first.name.clone())),
            _ => {}
        }
    }
    // A piece with a hold has no second row.
    silent.retain(|s| !pairs.iter().any(|(_, first)| s == first || on_piece(&rows, s, first)));
    (pairs, silent)
}

/// Does `s` work on the block of `first`?
fn on_piece(rows: &[Setup], s: &str, first: &str) -> bool {
    let at = |name: &str| rows.iter().position(|r| r.name == name).expect("a setup");
    let takes = |i: usize| rows[i].source.as_deref().map_or(rows[i].hold != rows[i - 1].hold, |s| s == "from_previous");
    at(first) < at(s) && (at(first) + 1..=at(s)).all(takes)
}
