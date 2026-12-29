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
    /// Its own stock: the shape, and whether a user set it.
    stock: Option<(Value, bool)>,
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
                stock: stock.map(|s| (s["stock"].clone(), s["copied_stock"] != Value::Bool(true))),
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
    pairs_in(&serde_json::from_str(&d.text()).expect("json"))
}

pub fn pairs_in(file: &Value) -> BTreeSet<(String, String)> {
    let rows = setups(file);
    let mut out = BTreeSet::new();
    // The setup that the metal in the machine is of; the last one that cut it; whether a new
    // block came after that cut.
    let (mut metal, mut cut, mut new): (usize, Option<usize>, bool) = (0, rows.first().and_then(|r| r.cuts.then_some(0)), false);
    for (i, row) in rows.iter().enumerate().skip(1) {
        let same_hold = |other: usize| rows[other].hold == row.hold;
        let takes = match row.source.as_deref() {
            Some(word) => word == "from_previous",
            None => !same_hold(i - 1),
        };
        if takes {
            let (a, b) = (&rows[metal], row);
            if b.cuts && a.stock.is_some() && a.says.is_some() && b.says.is_some() && a.says != b.says {
                out.insert((b.name.clone(), a.name.clone()));
            }
        } else {
            // Its own stock. After a cut in the same hold it is a clip: the metal stays, but for
            // another block that the user set.
            let before = &rows[if metal_taken(&rows, i - 1) { metal } else { i - 1 }];
            let other = !same_hold(i - 1) || row.stock.as_ref().is_some_and(|(shape, set)| *set && before.stock.as_ref().is_some_and(|(s, _)| s != shape || before.hold != row.hold));
            let direct = row.cuts && (cut == Some(i - 1) || row.source.is_some() || cut.is_some_and(same_hold));
            if cut.is_none() || other || new || direct {
                (metal, new) = (i, true);
            }
        }
        if row.cuts {
            (cut, new) = (Some(i), false);
        }
    }
    out
}

/// Does the setup `i` take over what the one before it leaves?
fn metal_taken(rows: &[Setup], i: usize) -> bool {
    i > 0 && rows[i].source.as_deref().map_or(rows[i].hold != rows[i - 1].hold, |s| s == "from_previous")
}
