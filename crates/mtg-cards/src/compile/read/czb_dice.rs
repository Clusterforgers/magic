//! czb: a die rolled, with what is added to it and the rows of its table in their order ("roll a d20 and add the number
//! of cards in your hand. 1—14 | ... 15+ | ...").

use serde_json::{Value, json};

use super::clx_steps::{list, who};
use super::clx_text::Place;
use super::clx_toward::Script;

impl Script<'_> {
    /// The places after a `RollDice` of one die, its table included.
    pub(super) fn rolls(&self, body: &Value, place: &Place) -> Vec<Place> {
        let Some(fields) = Self::fields(body, &["who", "sides", "plus", "results"]) else {
            return Vec::new();
        };
        let sides = fields.get("sides").and_then(Value::as_u64).unwrap_or(0);
        let mut dice = vec![format!("a d{sides}")];
        if sides == 6 {
            dice.push("a six-sided die".to_owned());
        }
        let mut heads = Vec::new();
        let starts = self.chosen_for_the_roll(body, place);
        let doer = who(body, "who");
        let doing = (std::iter::once(place).chain(&starts))
            .flat_map(|start| self.doing(&doer, "roll", start));
        for on in doing {
            for on in dice.iter().filter_map(|die| self.lit(&on, die)) {
                match fields.get("plus") {
                    None => heads.push(on),
                    Some(plus) => {
                        if let Some(on) = self.lit(&on, "and add") {
                            heads.extend(self.amount(plus, &on));
                        }
                    }
                }
            }
        }
        for on in &mut heads {
            on.did.push("done".to_owned());
        }
        let rows = list(body, "results");
        if let [row] = rows
            && row["from"] == 1
            && Self::fields(row, &["from", "effects"]).is_some()
        {
            // Whatever is rolled, the steps go on: "roll a d20. When you do, ...".
            return heads
                .iter()
                .flat_map(|on| {
                    let on = Place {
                        fresh: false,
                        ..on.clone()
                    };
                    self.steps(list(row, "effects"), &on)
                })
                .collect();
        }
        self.table(rows, heads)
    }

    /// The places after every row of the table, each done from what was known when the die was rolled.
    fn table(&self, rows: &[Value], heads: Vec<Place>) -> Vec<Place> {
        let mut found = Vec::new();
        for head in heads {
            let mut ends: Vec<Place> = vec![head.clone()];
            for row in rows {
                let Some(ranges) = Self::ranges(row) else {
                    return Vec::new();
                };
                let mut next: Vec<Place> = Vec::new();
                for on in ends.iter().flat_map(|on| self.settled(on)) {
                    let Some(on) = self.lit(&on, ".") else {
                        continue;
                    };
                    for on in ranges.iter().filter_map(|range| self.lit(&on, range)) {
                        let start = Place {
                            at: on.at,
                            doer: None,
                            ..head.clone()
                        };
                        // Every sentence up to the next range is the row's own.
                        let mut said = self.apart(list(row, "effects"), &start);
                        // "Create two of those tokens": as the first row does.
                        if let Some(first) = rows.first().filter(|first| *first != row) {
                            let (one, two) = (list(first, "effects"), list(row, "effects"));
                            said.extend(self.again_of_those(one, two, &start));
                        }
                        for on in said {
                            if !next.iter().any(|known| known.at == on.at) {
                                next.push(on);
                            }
                        }
                    }
                }
                ends = next;
            }
            found.extend(ends.into_iter().map(|on| Place {
                at: on.at,
                x: on.x,
                closed: true,
                doer: None,
                ..head.clone()
            }));
        }
        found
    }

    /// The words of a row's range: "1 — 9 |", "15+ |", "20 |", "3 —".
    fn ranges(row: &Value) -> Option<Vec<String>> {
        let fields = Self::fields(row, &["from", "to", "effects"])?;
        let from = fields.get("from")?.as_u64()?;
        Some(match fields.get("to").and_then(Value::as_u64) {
            None => vec![format!("{from}+ |")],
            Some(to) if to == from => vec![format!("{from} |"), format!("{from} —")],
            Some(to) => vec![format!("{from} — {to} |")],
        })
    }

    /// "The result" of the one die rolled.
    pub(super) fn rolled(&self, amount: &Value, place: &Place) -> Option<Place> {
        (*amount == json!({ "DieResult": "Only" }))
            .then(|| self.lit(place, "the result"))
            .flatten()
    }
}
