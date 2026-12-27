//! The origins of the numbers in the project file: under `tool` the names of the numbers
//! that the tool gave (`speed`: the operation runs the speed of its tool), and under `gave`
//! their values; under `typed` the names of the typed ones; under `intent` what each typed
//! speed and feed means.
//!
//! The numbers of the operation win. One that somebody changed in the file, so that it is
//! not the one that stands here, counts as typed as it is, and gets a new meaning from
//! itself at the next change: nothing goes up by itself.
//!
//! Provenance: our own file format.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::OpParams;
use super::cut_feeds::feeds;
use super::numbers::{SPEED, key};
use super::origins::{Intent, NUMBERS, Number, NumberOrigins, Origin, Value, close, read};
use crate::machining2d::Lead;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OriginsDto {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tool: Vec<String>,
    /// The values under `tool`, where a number has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gave: Option<BTreeMap<String, f64>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    typed: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    intent: BTreeMap<String, Intent>,
}

impl OriginsDto {
    /// Did the tool give the number `name`, and is it the one that is `now` in the
    /// operation? `None`: the file does not say that the tool gave it.
    fn stands(&self, name: &str, now: Option<f64>) -> Option<bool> {
        self.tool.iter().any(|n| n == name).then(|| {
            self.gave.as_ref().is_none_or(|gave| match (gave.get(name), now) {
                (Some(was), Some(now)) => close(*was, now),
                (was, now) => was.is_none() && now.is_none(),
            })
        })
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The origins for the numbers that stand in the file. A name that this build does not
    /// know is not remembered; one under both words is typed.
    #[must_use]
    pub fn agreed(self, params: &OpParams, spindle_rpm: Option<f64>) -> NumberOrigins {
        let mut out = NumberOrigins::default();
        // The last landed change left each typed number at its ceiling.
        let typed_speed = self.intent.get(SPEED).is_some_and(|i| !i.usable() || !spindle_rpm.is_some_and(|now| close(now, i.top)));
        // Under another speed than the one of the last change no feed is what stood here.
        let other_speed = typed_speed || self.stands(SPEED, spindle_rpm) == Some(false);
        for (n, name) in NUMBERS {
            let given = self.stands(name, plain(params, n)).map(|same| same && !(other_speed && matches!(n, Number::Feed | Number::Plunge)));
            if self.typed.iter().any(|t| t == name) || given == Some(false) {
                out.set(n, Origin::Typed);
            } else if given == Some(true) {
                out.set(n, Origin::Given);
            }
        }
        if other_speed {
            return out;
        }
        let stands: Vec<(String, f64)> = feeds(params).into_iter().map(|(what, v)| (key(what), v)).chain(spindle_rpm.map(|v| (SPEED.to_owned(), v))).collect();
        out.intent = self.intent.into_iter().filter(|(what, i)| i.usable() && stands.iter().any(|(w, v)| w == what && close(*v, i.top))).collect();
        out
    }
}

/// The number `n` of `p` as the file writes it: of a lead its radius.
fn plain(p: &OpParams, n: Number) -> Option<f64> {
    match read(p).of(n)? {
        Value::Plain(v) => v,
        Value::Shape(Lead::Arc { radius }) => Some(radius),
        Value::Shape(_) => None,
    }
}

impl NumberOrigins {
    /// For the file, beside the numbers of the operation.
    #[must_use]
    pub fn to_file(&self, params: &OpParams, spindle_rpm: Option<f64>) -> OriginsDto {
        if self.is_empty() {
            return OriginsDto::default();
        }
        let of = |origin| NUMBERS.iter().filter(move |(n, _)| self.of(*n) == origin);
        OriginsDto {
            tool: of(Origin::Given).map(|(_, name)| (*name).to_owned()).chain(spindle_rpm.is_none().then(|| SPEED.to_owned())).collect(),
            gave: Some(of(Origin::Given).filter_map(|(n, name)| Some(((*name).to_owned(), plain(params, *n).filter(|v| v.is_finite())?))).collect()),
            typed: of(Origin::Typed).map(|(_, name)| (*name).to_owned()).collect(),
            intent: self.intent.clone(),
        }
    }
}
