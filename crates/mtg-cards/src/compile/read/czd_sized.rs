//! czd: a token of a counted size: "create an X/X black Zombie creature token with menace, where X is ...", "create a black
//! Zombie creature token. Its power is equal to that card's power and its toughness is equal to that card's toughness".

use serde_json::{Value, json};

use super::clx_steps::who;
use super::clx_text::Place;
use super::clx_toward::Script;

impl Script<'_> {
    /// The places after a token whose size is counted: the other writers word it with a printed size in its place.
    pub(super) fn a_sized_token(&self, body: &Value, place: &Place) -> Vec<Place> {
        let sized = &body["token"]["Sized"];
        let known = Self::fields(body, &["who", "token", "as"]).is_some()
            && Self::fields(sized, &["size", "toughness", "token"]).is_some();
        let (Some(mut token), true) = (sized["token"].as_object().cloned(), known) else {
            return Vec::new();
        };
        for side in ["power", "toughness"] {
            token.insert(side.to_owned(), json!(1));
        }
        let step = json!({ "CreateToken": { "token": { "Custom": token } } });
        let made = |words: &str, on: &Place| -> Vec<Place> {
            self.lit(on, words)
                .iter()
                .flat_map(|on| self.leaf_after(&step, &["create", "a", "1/1"], on))
                .collect()
        };
        let (size, tough) = (&sized["size"], sized.get("toughness"));
        let mut found = Vec::new();
        for on in self.doing(&who(body, "who"), "create", place) {
            let shape = match tough.map(Value::as_u64) {
                None => Some("an x/x".to_owned()),
                Some(Some(tough)) => Some(format!("an x/{tough}")),
                Some(None) => None,
            };
            if let Some(shape) = shape {
                for on in made(&shape, &on) {
                    if *size == "X" {
                        found.push(on);
                    } else if let Some(on) = self.lit(&on, ", where x is") {
                        found.extend(self.amount(size, &on));
                    }
                }
            } else if let Some(tough) = tough {
                for on in made("a", &on) {
                    found.extend(self.each_side(size, tough, &on));
                }
            }
        }
        found
    }

    /// The places after the power and the toughness, each said on its own.
    fn each_side(&self, size: &Value, tough: &Value, place: &Place) -> Vec<Place> {
        let ways = [
            ("with power equal to", "and toughness equal to"),
            (". its power is equal to", "and its toughness is equal to"),
        ];
        let mut found = Vec::new();
        for (power, toughness) in ways {
            let Some(on) = self.lit(place, power) else {
                continue;
            };
            for on in self.amount(size, &on) {
                if let Some(on) = self.lit(&on, toughness) {
                    found.extend(self.amount(tough, &on));
                }
            }
        }
        found
    }
}
