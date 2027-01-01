//! clw1: what happens for each vote, with the player who cast it: "for each money vote, choose a permanent owned by the
//! voter and gain control of it".

use serde_json::{Value, json};

use super::clx_steps::list;
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

impl Script<'_> {
    /// The steps done for each player who voted for one of the words the vote before named.
    pub(super) fn each_vote(&self, body: &Value, place: &Place) -> Vec<Place> {
        let (Some(_), Some(word), Some(name)) = (
            Self::fields(body, &["over", "as", "effects"]),
            body["over"].get("Bound").and_then(Value::as_str),
            body.get("as"),
        ) else {
            return Vec::new();
        };
        // The word is one the clause lets the players vote for.
        let before = &self.words[..place.at];
        let asked = before
            .iter()
            .position(|word| word == "votes" || word == "vote");
        let named = asked.is_some_and(|at| before[at..].iter().any(|one| one == word));
        let Some(mut on) = self
            .lit(place, &format!("for each {word} vote ,"))
            .filter(|_| named)
        else {
            return Vec::new();
        };
        on.doer = None;
        let voter = json!({ "Bound": name });
        let on = on.saying(Said {
            now: vec![voter],
            was: Vec::new(),
            nouns: vec!["voter".to_owned()],
            many: false,
            player: true,
        });
        let effects = list(body, "effects");
        self.inside(effects, &on)
            .into_iter()
            .map(|on| Self::after_each(effects, on, place))
            .collect()
    }

    /// "Owned by the voter", of a player named before.
    pub(super) fn owned_by(&self, item: &Value, place: &Place) -> Vec<Place> {
        let Some(who) = item.get("OwnedBy").filter(|who| who.is_object()) else {
            return Vec::new();
        };
        if place.find(who, false).is_none() {
            return Vec::new();
        }
        self.lit(place, "owned by")
            .map_or_else(Vec::new, |on| Self::places(self.player(who, &on)))
    }
}
