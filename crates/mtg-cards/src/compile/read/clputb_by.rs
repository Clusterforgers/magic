//! clputb: who puts the counters, where the words name another player than the controller of the instruction ("that player
//! puts a flood counter on target land"). The writers say what is put where; here the player is held against the one the
//! steps around it name, and the ability is written without the field. That the text says a player puts them is asked in
//! `causes/words.txt`.

use serde_json::Value;

use crate::ability::Ability;
use crate::compile::read::ability_json::{ability_of, value_of};

/// The wordings of an ability in which a player named by the steps puts the counters: none when it is a player no step
/// names; `None` when no step says who.
pub(super) fn texts(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
) -> Option<Vec<String>> {
    match plain(ability) {
        Putter::Unsaid => None,
        Putter::Another => Some(Vec::new()),
        Putter::Named(plain) => Some(written(&plain)),
    }
}

/// Who an ability says puts its counters.
pub(super) enum Putter {
    /// No step says who.
    Unsaid,
    /// A player no step names.
    Another,
    /// The player the steps name: the ability without the field.
    Named(Box<Ability>),
}

/// Who puts the counters of an ability, held against the players its steps name.
pub(super) fn plain(ability: &Ability) -> Putter {
    let Some(mut value) = value_of(ability) else {
        return Putter::Unsaid;
    };
    let json = value.to_string();
    if !json.contains("\"PutCounters\"") || !json.contains("\"by\"") {
        return Putter::Unsaid;
    }
    match Names::default().walk(&mut value) {
        Found::Nothing => Putter::Unsaid,
        Found::Named => {
            ability_of(&value).map_or(Putter::Another, |plain| Putter::Named(Box::new(plain)))
        }
        Found::Other => Putter::Another,
    }
}

/// What a walk found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Found {
    /// No step says who puts counters.
    Nothing,
    /// Each that does says the player named.
    Named,
    /// One says another player.
    Other,
}

/// The players the steps name on the way to one that puts counters.
#[derive(Debug, Default)]
struct Names {
    /// Who chose what a name holds.
    chosen: Vec<(Value, Value)>,
    /// The players the last step or the step around names, the nearest last.
    acting: Vec<Value>,
    /// The targets of the ability or mode.
    targets: Vec<Value>,
}

impl Names {
    /// Takes the field out of every step that puts counters; whether the players fit.
    fn walk(&mut self, value: &mut Value) -> Found {
        let fields = match value {
            Value::Array(items) => {
                return (items.iter_mut())
                    .map(|item| self.walk(item))
                    .max()
                    .unwrap_or(Found::Nothing);
            }
            Value::Object(fields) => fields,
            _ => return Found::Nothing,
        };
        if let Some(Value::Array(targets)) = fields.get("targets") {
            self.targets.clone_from(targets);
        }
        let mut found = Found::Nothing;
        for (key, inner) in fields.iter_mut() {
            let around = self.acting.len();
            match key.as_str() {
                "PutCounters" => {
                    found = found.max(self.put(inner));
                    continue;
                }
                "Choose" => {
                    if let (Some(who), Some(name)) = (inner.get("who"), inner.get("as")) {
                        let name = serde_json::json!({ "Bound": name });
                        self.chosen.push((name, who.clone()));
                    }
                }
                "Bind" => {
                    let from = inner.get("what").and_then(|what| self.chooser(what));
                    if let (Some(_), Some(name)) = (from, inner.get("as")) {
                        // Gathered from player to player, it is put on by each.
                        let name = serde_json::json!({ "Bound": name });
                        let all = self.around_all().unwrap_or(Value::Null);
                        self.chosen.push((name, all));
                    }
                }
                "RepeatEach" => {
                    self.acting.extend(inner.get("over").cloned());
                    let each = inner
                        .get("as")
                        .map(|name| serde_json::json!({ "Bound": name }));
                    self.acting.extend(each);
                }
                "May" | "OneOf" | "Pay" => self.acting.extend(inner.get("who").cloned()),
                "Continuous" => {
                    let mods = inner.get("mods").and_then(Value::as_array);
                    let given =
                        (mods.into_iter().flatten()).find_map(|one| one.get("SetController"));
                    self.acting.extend(given.cloned());
                    continue;
                }
                _ => {}
            }
            found = found.max(self.walk(inner));
            self.acting.truncate(around);
        }
        found
    }

    /// The player who chose what `what` is.
    fn chooser(&self, what: &Value) -> Option<Value> {
        let named = |(name, _): &&(Value, Value)| name == what;
        self.chosen
            .iter()
            .rev()
            .find(named)
            .map(|(_, who)| who.clone())
    }

    /// The players a step is repeated over.
    fn around_all(&self) -> Option<Value> {
        self.acting
            .iter()
            .find(|who| who.get("Bound").is_none())
            .cloned()
    }

    /// Takes the player out of one step that puts counters, held against the one the steps name: who chose what they are
    /// put on, who controls it, or who acts.
    fn put(&self, step: &mut Value) -> Found {
        let Some(by) = step.as_object_mut().and_then(|step| step.remove("by")) else {
            return Found::Nothing;
        };
        let on = step.get("on").cloned().unwrap_or(Value::Null);
        let target = (on.get("Target").and_then(Value::as_u64))
            .and_then(|at| self.targets.get(usize::try_from(at).ok()?))
            .and_then(|target| target.pointer("/what/ChosenBy/who").cloned());
        let controller = (on
            .get("Each")
            .and_then(Value::as_array)
            .into_iter()
            .flatten())
        .find_map(|part| part.get("ControlledBy").cloned());
        let named =
            (self.chooser(&on).or(target).or(controller)).or_else(|| self.acting.last().cloned());
        if named == Some(by) {
            Found::Named
        } else {
            Found::Other
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the player who puts counters is the one the steps around name (who chose the object, who controls the group,
    //! who may do it, who was given control, each player of a repetition), the ability is then written as the one without
    //! the field, and with any other player it has no wording at all.
    use rstest::rstest;
    use serde_json::{Value, json};

    use super::*;

    fn put(on: &Value, by: &Value) -> Value {
        json!({ "PutCounters": { "on": on, "counter": "+1/+1", "by": by } })
    }

    fn spell(effects: &Value) -> Ability {
        ability_of(&json!({ "Spell": { "targets": [{ "what": "Opponent" }], "effects": effects } }))
            .unwrap()
    }

    fn choose(who: &Value) -> Value {
        json!({ "Choose": { "who": who, "from": { "Each": [{ "Type": "Creature" }] }, "as": "it" } })
    }

    #[rstest]
    #[case::who_chose(json!([choose(&json!({ "Target": 0 })), put(&json!({ "Bound": "it" }), &json!({ "Target": 0 }))]), true)]
    #[case::not_who_chose(json!([choose(&json!({ "Target": 0 })), put(&json!({ "Bound": "it" }), &json!("Opponents"))]), false)]
    #[case::who_may(json!([{ "May": { "who": { "Target": 0 }, "effects": [put(&json!("This"), &json!({ "Target": 0 }))] } }]), true)]
    #[case::not_who_may(json!([{ "May": { "who": { "Target": 0 }, "effects": [put(&json!("This"), &json!("EachPlayer"))] } }]), false)]
    #[case::controls(json!([put(&json!({ "Each": [{ "Type": "Creature" }, { "ControlledBy": { "Target": 0 } }] }), &json!({ "Target": 0 }))]), true)]
    #[case::nobody_named(json!([put(&json!("This"), &json!({ "Target": 0 }))]), false)]
    #[case::given_control(json!([{ "Continuous": { "affected": "This", "mods": [{ "SetController": { "Target": 0 } }], "duration": "Forever" } }, put(&json!("This"), &json!({ "Target": 0 }))]), true)]
    #[case::each_player(json!([{ "RepeatEach": { "over": "EachPlayer", "as": "p", "effects": [put(&json!("This"), &json!({ "Bound": "p" }))] } }]), true)]
    fn the_player_is_the_one_the_steps_name(#[case] effects: Value, #[case] named: bool) {
        fn one(_: &Ability) -> Vec<String> {
            vec!["written".to_owned()]
        }
        let said = texts(&spell(&effects), one).unwrap();
        assert_eq!(!said.is_empty(), named);
    }

    #[test]
    fn an_ability_that_names_nobody_is_left_to_the_writers() {
        let plain = spell(&json!([{ "PutCounters": { "on": "This", "counter": "+1/+1" } }]));
        assert_eq!(texts(&plain, |_| vec![String::new()]), None);
    }
}
