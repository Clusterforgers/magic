//! czi: more of the same in one case, said with both numbers: "Search your library for up to two basic Forest cards ...
//! If ..., search your library for up to three basic Forest cards instead of two." The data has one step with a count
//! that asks.

use serde_json::{Value, json};

use super::clx_amounts::NUMBERS;
use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// The most steps the first number is said with.
const MOST: usize = 6;

/// The step with a count that asks, taken apart.
struct Asks<'a> {
    /// The step as it is where the condition does not hold.
    plain: Value,
    /// What the count asks.
    condition: &'a Value,
    /// The count where it holds, and where it does not.
    counts: [usize; 2],
}

/// The step taken apart when the most of its count asks and grows.
fn asks<'a>(step: &'a Value, kind: &str) -> Option<Asks<'a>> {
    let count = step.get(kind)?.get("count")?;
    Script::fields(count, &["min", "max"])?;
    let when = Script::fields(
        Script::fields(&count["max"], &["When"])?.get("When")?,
        &["condition", "then", "otherwise"],
    )?;
    let number = |key: &str| usize::try_from(when.get(key)?.as_u64()?).ok();
    let counts = [number("then")?, number("otherwise")?];
    let mut plain = step.clone();
    if kind == "Search" && counts[1] == 1 {
        // One card is what a search is for without a count.
        plain[kind].as_object_mut()?.remove("count");
    } else {
        plain[kind]["count"]["max"] = json!(counts[1]);
    }
    let grows = count["min"] == json!(0) && counts[0] > counts[1] && counts[1] > 0;
    grows.then_some(Asks {
        plain,
        condition: when.get("condition")?,
        counts,
    })
}

impl Script<'_> {
    /// Steps, then ". If ..., " and the first of them once more with the other number "instead of" the one said.
    pub(super) fn more_instead_of(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let said = |words: &[String]| words == ["instead".to_owned(), "of".to_owned()];
        if !self.words.windows(2).any(said) {
            return Vec::new();
        }
        let Some((at, kind, asked)) =
            effects
                .iter()
                .take(MOST)
                .enumerate()
                .find_map(|(at, step)| {
                    let kinds = ["Search", "Choose"];
                    kinds
                        .into_iter()
                        .find_map(|kind| Some((at, kind, asks(step, kind)?)))
                })
        else {
            return Vec::new();
        };
        let (first, rest) = (&effects[at], &effects[at + 1..]);
        let mut found = Vec::new();
        for count in at + 1..=(at + MOST).min(effects.len()) {
            let mut steps = effects[..count].to_vec();
            steps[at] = asked.plain.clone();
            for on in self.steps(&steps, place) {
                let Some(on) = self.lit(&on, ".") else {
                    continue;
                };
                let on = self.past_label(&on).unwrap_or(on);
                let Some(mut on) = self.lit(&on, "if") else {
                    continue;
                };
                on.doer = None;
                on.closed = false;
                for on in self.condition(asked.condition, &on) {
                    let Some(on) = self.lit(&on, ",") else {
                        continue;
                    };
                    let ends = match kind {
                        "Search" => self.searched_more(&first[kind], &asked, &on),
                        _ => {
                            self.put_more(&first[kind], (&effects[..at], rest.first()), &asked, &on)
                        }
                    };
                    found.extend(ends.into_iter().map(|on| (count, on)));
                }
            }
        }
        found
    }

    /// "Three basic Forest cards" after each of the openings, and what stands behind them up to "instead of two".
    fn number_for_number(
        &self,
        openings: &[&str],
        cards: &[Value],
        ends: &[String],
        asked: &Asks<'_>,
        place: &Place,
    ) -> Vec<Place> {
        let [Some(more), Some(less)] = asked.counts.map(|count| NUMBERS.get(count)) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for opening in openings {
            let Some(on) = self.lit(place, &format!("{opening} {more}")) else {
                continue;
            };
            for (on, _) in self.group(cards, true, &on) {
                let ends = ends.iter();
                found.extend(
                    ends.filter_map(|end| self.lit(&on, &format!("{end} instead of {less}"))),
                );
            }
        }
        found
    }

    /// "Search your library for up to three basic Forest cards instead of two."
    fn searched_more(&self, body: &Value, asked: &Asks<'_>, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["filter", "count", "reveal", "as"]).is_none() {
            return Vec::new();
        }
        let mut cards = list(body, "filter").to_vec();
        cards.push(json!({ "In": "Pile" }));
        let openings = ["search your library for up to", "search your library for"];
        self.number_for_number(&openings, &cards, &[String::new()], asked, place)
    }

    /// "Put up to two creature cards from among the revealed cards into your hand instead of one."
    fn put_more(
        &self,
        body: &Value,
        (before, next): (&[Value], Option<&Value>),
        asked: &Asks<'_>,
        place: &Place,
    ) -> Vec<Place> {
        let from = list(&body["from"], "Each");
        let library = json!({ "In": "Library" });
        // The cards a step before looked at, more than one.
        let seen = from.iter().filter_map(|item| item["Is"].get("Bound"));
        let seen = seen.filter(|pile| {
            before.iter().any(|step| {
                let look = &step["LookAtTop"];
                look["as"] == **pile && look["count"].as_u64().is_some_and(|count| count > 1)
            })
        });
        let one_pile = seen.count() == 1;
        let put = next.and_then(|next| Self::fields(next.get("Move")?, &["what", "to"]));
        let Some(put) = put.filter(|put| {
            Self::fields(body, &["from", "count", "as"]).is_some()
                && one_pile
                && from.contains(&library)
                && put["what"] == json!({ "Bound": body["as"] })
        }) else {
            return Vec::new();
        };
        let to = if put["to"] == "Hand" {
            "into your hand"
        } else if put["to"] == json!({ "Battlefield": {} }) {
            "onto the battlefield"
        } else {
            return Vec::new();
        };
        let mut cards: Vec<Value> = from
            .iter()
            .filter(|item| **item != library && item["Is"].get("Bound").is_none())
            .cloned()
            .collect();
        cards.push(json!({ "In": "Pile" }));
        let mut ends = vec![to.to_owned()];
        if self.words[..place.at].iter().any(|word| word == "reveal") {
            ends.push(format!("from among the revealed cards {to}"));
        }
        let openings = ["put up to", "you may put up to", "you may put"];
        self.number_for_number(&openings, &cards, &ends, asked, place)
    }
}
