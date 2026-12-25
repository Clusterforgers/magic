//! czb: what several cards say of a card they hold in exile ("the exiled card's mana value", "that shares a card type with
//! the exiled card", a copy of it that is cast), and the short lines of a card that ask when it may be cast, what it does
//! from the opening hand and which number it asks for as it enters.

use serde_json::{Value, json};

use super::clx_groups::stat_word;
use super::clx_names::you;
use super::clx_steps::{entry, list, who};
use super::clx_text::{Place, Said};
use super::clx_toward::Script;
use super::czb_held::is_held;

/// The source of the damage that triggered the ability, by the noun the clause has for it.
pub(super) fn a_source(when: &Value) -> Option<Said> {
    let of = |when: &Value| -> bool {
        let deals = &when["DealsDamage"];
        !list(deals, "source").is_empty()
            && list(deals, "source")
                .iter()
                .all(|item| item.get("ControlledBy").is_some())
    };
    let every = list(when, "AnyOf");
    let fits = of(when) || (!every.is_empty() && every.iter().all(of));
    fits.then(|| Said {
        now: vec![json!("Dealer")],
        was: Vec::new(),
        nouns: vec!["source".to_owned()],
        many: false,
        player: false,
    })
}

impl Script<'_> {
    /// Whether the place is inside a quoted ability.
    pub(super) fn in_quotes(&self, place: &Place) -> bool {
        let marks = self.words[..place.at].iter().filter(|word| *word == "\"");
        marks.count() % 2 == 1
    }

    /// "The exiled card's mana value", "the mana value of the exiled card".
    pub(super) fn held_amount(&self, amount: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let total = &amount["Total"];
        let Some(stat) = total.get("stat").and_then(stat_word) else {
            return found;
        };
        let name = json!({ "Each": total["of"] });
        if Self::fields(total, &["of", "stat"]).is_none() || !is_held(&name) {
            return found;
        }
        for on in self.owner(&name, place) {
            found.extend(self.lit(&on, stat));
        }
        if let Some(on) = self.lit(place, &format!("the {stat} of")) {
            found.extend(Self::places(self.object(&name, &on)));
        }
        found
    }

    /// "That shares a card type with the exiled card", "with the same name as a card exiled with ~".
    pub(super) fn like_the_held(
        &self,
        item: &Value,
        many: bool,
        place: &Place,
    ) -> Option<Vec<Place>> {
        if let Some(found) = self.the_most_among(item, place) {
            return Some(found);
        }
        let (kind, of) = entry(item)?;
        if !is_held(of) {
            return None;
        }
        let verb = if many { "that share" } else { "that shares" };
        match kind {
            "SharesType" => {
                let on = self.lit(place, &format!("{verb} a card type with"))?;
                Some(Self::places(self.object(of, &on)))
            }
            "SharesName" => {
                let on = self.lit(place, "with the same name as")?;
                let mut found = Self::places(self.object(of, &on));
                found.extend(self.lit(&on, "a card exiled with ~"));
                Some(found)
            }
            _ => None,
        }
    }

    /// "It shares a card type with the exiled card".
    pub(super) fn shares_with_held(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let matches = &condition["Matches"];
        let [one] = list(matches, "selector") else {
            return Vec::new();
        };
        let Some(of) = one.get("SharesType").filter(|of| is_held(of)) else {
            return Vec::new();
        };
        if Self::fields(matches, &["subject", "selector"]).is_none() {
            return Vec::new();
        }
        // "It" is what was played or cast; the card itself goes by its name.
        let mut starts: Vec<Place> = if matches["subject"] == "This" {
            self.lit(place, "~").into_iter().collect()
        } else {
            Self::places(self.object(&matches["subject"], place))
        };
        if matches["subject"] == "Triggering" {
            starts.extend(self.lit(place, "it"));
        }
        let mut found = Vec::new();
        for on in starts {
            if let Some(on) = self.lit(&on, "shares a card type with") {
                found.extend(Self::places(self.object(of, &on)));
            }
        }
        found
    }

    /// "Exile all cards from your hand face down".
    pub(super) fn hand_face_down(&self, body: &Value, place: &Place) -> Vec<Place> {
        let sel = list(&body["what"], "Each");
        let own = [json!({ "OwnedBy": "You" }), json!({ "In": "Hand" })];
        let fits = Self::fields(body, &["what", "sealed", "as"]).is_some()
            && body["sealed"] == json!(true)
            && sel.len() == 2
            && own.iter().all(|item| sel.contains(item));
        if !fits {
            return Vec::new();
        }
        let named = body.get("as").map(|name| Said {
            now: vec![json!({ "Bound": name })],
            was: Vec::new(),
            nouns: vec!["card".to_owned(), "exiled card".to_owned()],
            many: true,
            player: false,
        });
        self.doing(&you(), "exile", place)
            .iter()
            .filter_map(|on| self.lit(on, "all cards from your hand face down"))
            .map(|on| match &named {
                Some(said) => on.saying(said.clone()),
                None => on,
            })
            .collect()
    }

    /// "You may copy the exiled card. If you do, you may cast the copy without paying its mana cost."
    pub(super) fn casts_a_copy(&self, body: &Value, place: &Place) -> Vec<Place> {
        let [copy, cast] = list(body, "effects") else {
            return Vec::new();
        };
        let (Some(("CopyCard", copy)), Some(("CastFromZone", cast))) = (entry(copy), entry(cast))
        else {
            return Vec::new();
        };
        let fits = Self::fields(body, &["over", "as", "effects"]).is_some()
            && is_held(&body["over"])
            && Self::fields(copy, &["what", "as"]).is_some()
            && copy["what"] == json!({ "Bound": body["as"] })
            && Self::fields(cast, &["what", "free"]).is_some()
            && cast["what"] == json!({ "Bound": copy["as"] })
            && cast["free"] == json!(true);
        if !fits {
            return Vec::new();
        }
        let mut found = Vec::new();
        for on in self.may(&you(), place) {
            let Some(on) = self.lit(&on, "copy") else {
                continue;
            };
            for (on, _) in self.object(&body["over"], &on) {
                found.extend(self.lit(
                    &on,
                    ". if you do, you may cast the copy without paying its mana cost",
                ));
            }
        }
        found
    }

    /// "Cast ~ only during the declare attackers step", "cast ~ only if you've attacked this turn".
    pub(super) fn casts_only(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["condition"]).is_none() {
            return Vec::new();
        }
        let condition = &body["condition"];
        let mut found = Vec::new();
        let step = match condition.get("Step").and_then(Value::as_str) {
            Some("DeclareAttackers") => "declare attackers",
            Some("DeclareBlockers") => "declare blockers",
            Some("Upkeep") => "upkeep",
            _ => "",
        };
        if !step.is_empty() {
            found.extend(self.lit(place, &format!("cast ~ only during the {step} step")));
            return found;
        }
        if let Some(on) = self.lit(place, "cast ~ only if") {
            found.extend(self.condition(condition, &on));
        }
        found
    }

    /// "You may reveal ~ from your opening hand. If you do, scry 3 at the beginning of your first upkeep."
    pub(super) fn shown_at_the_start(&self, body: &Value, place: &Place) -> Vec<Place> {
        let when = &body["when"]["StepBegins"];
        if Self::fields(body, &["when", "effects"]).is_none()
            || Self::fields(&body["when"], &["StepBegins"]).is_none()
            || Self::fields(when, &["step", "whose"]).is_none()
            || when["whose"] != "You"
        {
            return Vec::new();
        }
        let step = match when["step"].as_str() {
            Some("Upkeep") => "at the beginning of your first upkeep",
            Some("Main1") => "at the beginning of your first main phase",
            _ => return Vec::new(),
        };
        let Some(on) = self.lit(
            place,
            "you may reveal ~ from your opening hand . if you do,",
        ) else {
            return Vec::new();
        };
        let effects = list(body, "effects");
        let mut found = Vec::new();
        if let Some(on) = self.lit(&on, &format!("{step},")) {
            found.extend(self.steps(effects, &on));
        }
        if when["step"] == "Main1"
            && let Some(on) = self.lit(&on, &format!("{step} of the game,"))
        {
            found.extend(self.steps(effects, &on));
        }
        for on in self.steps(effects, &on) {
            found.extend(self.lit(&on, step));
        }
        found
    }

    /// "As ~ enters, choose a number between 1 and 10."
    pub(super) fn asks_a_number(&self, body: &Value, place: &Place) -> Vec<Place> {
        let number = &body["by"]["Choose"]["Number"];
        let enters = json!({ "Enters": { "what": ["This"] } });
        if Self::fields(body, &["when", "by"]).is_none()
            || body["when"] != enters
            || Self::fields(&body["by"], &["Choose"]).is_none()
            || Self::fields(number, &["min", "max"]).is_none()
        {
            return Vec::new();
        }
        let (Some(min), Some(max)) = (number["min"].as_u64(), number["max"].as_u64()) else {
            return Vec::new();
        };
        let words = match (min, max) {
            // A bound no game reaches stands for none.
            (0, 1000..) => "as ~ enters, choose a number".to_owned(),
            _ => format!("as ~ enters, choose a number between {min} and {max}"),
        };
        self.lit(place, &words).into_iter().collect()
    }

    /// "The player with the most life gains control of ~."
    pub(super) fn to_the_most_life(&self, body: &Value, place: &Place) -> Vec<Place> {
        let given = json!([{ "SetController": "MostLife" }]);
        if Self::fields(body, &["affected", "mods", "duration"]).is_none()
            || body["mods"] != given
            || body["duration"] != "Forever"
        {
            return Vec::new();
        }
        self.lit(place, "the player with the most life gains control of")
            .map_or_else(Vec::new, |on| {
                Self::places(self.object(&body["affected"], &on))
            })
    }

    /// "Return all cards exiled with ~", "each player returns to their hand all cards they own exiled with it": the cards
    /// held go to their owners' hands (CR 400.3).
    pub(super) fn each_takes_back(&self, body: &Value, place: &Place) -> Vec<Place> {
        let back = Self::fields(body, &["what", "to"]).is_some()
            && body["to"] == "Hand"
            && who(body, "who") == you()
            && is_held(&body["what"]);
        if !back {
            return Vec::new();
        }
        let head = "each player returns to their hand all cards they own exiled with";
        ["~", "it"]
            .iter()
            .filter_map(|it| self.lit(place, &format!("{head} {it}")))
            .collect()
    }
}
