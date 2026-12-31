//! The words of the triggers that a keyword or the frame of a card gives and no line of the card says: champion, warp and
//! the defeat of a Siege, and of the abilities of station and partner with.

use crate::ability::Ability;
use crate::alt_riders::CLE_WARPED;
use crate::effect::Effect;
use crate::refs::{Pred, Ref, Selector};
use crate::value::{Amount, CastWay, Condition, StatKind};

/// The name the creature a champion exiles is bound to.
const CHAMPION: &str = "champion";

/// The name the card partner with finds is bound to.
const PARTNER: &str = "partner";

/// The name a defeated Siege is bound to in exile.
const SIEGE: &str = "siege";

/// What the trigger of a keyword or a frame does, or the whole of its activated ability, `~` for the name of the card;
/// `None` for every other ability.
pub fn frame_words(rules: &Ability) -> Option<String> {
    if let Ability::Activated { effects, .. } = rules {
        return stations(effects).then(|| {
            "Tap another untapped creature you control: Put charge counters equal to its power on ~.".to_owned()
        });
    }
    let Ability::Triggered {
        when,
        effects,
        intervening_if,
        ..
    } = rules
    else {
        return None;
    };
    if let Some(words) = crate::keyword_words::keyword_words(when, effects) {
        return Some(words);
    }
    // Impending: only its reminder text speaks of the counters that go.
    if matches!(
        intervening_if,
        Some(Condition::CastWith(CastWay::Impending))
    ) && matches!(
        effects.as_slice(),
        [Effect::RemoveCounters {
            from: Ref::This,
            ..
        }]
    ) {
        return Some("Remove a time counter from ~.".to_owned());
    }
    match effects.first()? {
        Effect::May {
            who: Ref::Target(0),
            effects,
            ..
        } => Some(format!(
            "Target player may put {} into their hand from their library, then shuffle.",
            partner(effects)?
        )),
        Effect::Choose {
            from: Ref::This,
            bind,
            ..
        } if bind == CLE_WARPED => {
            Some("Exile ~ at the beginning of the next end step. You may cast it from exile on a later turn.".to_owned())
        }
        Effect::Choose {
            from: Ref::Each(from),
            bind,
            ..
        } if bind == CHAMPION => {
            Some(format!("Sacrifice ~ unless you exile {}.", championed(from)?))
        }
        Effect::Exile {
            what: Ref::This,
            bind: Some(bind),
            ..
        } if bind == SIEGE => {
            Some("Exile ~, then you may cast it transformed without paying its mana cost.".to_owned())
        }
        _ => None,
    }
}

/// Whether `effects` are those of station.
fn stations(effects: &[Effect]) -> bool {
    matches!(
        effects,
        [Effect::PutCounters {
            on: Ref::This,
            count: Amount::Stat {
                of: Ref::Paid,
                stat: StatKind::R6500StationValue,
            },
            ..
        }]
    )
}

/// The card partner with searches for.
fn partner(effects: &[Effect]) -> Option<&str> {
    let [Effect::Search { filter, bind, .. }, ..] = effects else {
        return None;
    };
    match filter.0.as_slice() {
        [Pred::Named(name)] if bind == PARTNER => Some(name),
        _ => None,
    }
}

/// "another Goblin you control", "another Goblin or Shaman you control".
fn championed(from: &Selector) -> Option<String> {
    fn kind(pred: &Pred) -> Option<String> {
        match pred {
            Pred::Type(kind) => Some(format!("{kind:?}").to_ascii_lowercase()),
            Pred::Subtype(kind) => Some(kind.0.clone()),
            Pred::AnyOf(kinds) => {
                let kinds: Vec<String> = kinds.iter().map(kind).collect::<Option<_>>()?;
                Some(kinds.join(" or "))
            }
            _ => None,
        }
    }
    Some(format!("another {} you control", kind(from.0.first()?)?))
}

#[cfg(test)]
mod tests {
    //! Goal: the triggers a keyword or a frame gives say what they do with the kinds they name, and no other trigger is taken for one of them.
    use rstest::rstest;

    use super::*;

    fn trigger(effects: &str) -> Ability {
        serde_json::from_str(&format!(
            r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":["This"],"to":"Battlefield"}}}},"effects":[{effects}]}}}}"#
        ))
        .unwrap()
    }

    #[rstest]
    #[case::warp(
        r#"{"Choose":{"from":"This","as":"warped"}}"#,
        Some(
            "Exile ~ at the beginning of the next end step. You may cast it from exile on a later turn."
        )
    )]
    #[case::champion_a_creature(
        r#"{"Choose":{"from":{"Each":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]},"count":{"min":0,"max":1},"as":"champion"}}"#,
        Some("Sacrifice ~ unless you exile another creature you control.")
    )]
    #[case::champion_two_kinds(
        r#"{"Choose":{"from":{"Each":[{"AnyOf":[{"Subtype":"Goblin"},{"Subtype":"Shaman"}]},"Other",{"ControlledBy":"You"}]},"count":{"min":0,"max":1},"as":"champion"}}"#,
        Some("Sacrifice ~ unless you exile another Goblin or Shaman you control.")
    )]
    #[case::a_siege(
        r#"{"Exile":{"what":"This","as":"siege"}}"#,
        Some("Exile ~, then you may cast it transformed without paying its mana cost.")
    )]
    #[case::partner_with(
        r#"{"May":{"who":{"Target":0},"effects":[{"Search":{"who":{"Target":0},"filter":[{"Named":"Bear"}],"as":"partner"}},{"Move":{"what":{"Bound":"partner"},"to":"Hand"}}]}}"#,
        Some("Target player may put Bear into their hand from their library, then shuffle.")
    )]
    #[case::another_search(
        r#"{"May":{"who":{"Target":0},"effects":[{"Search":{"who":{"Target":0},"filter":[{"Named":"Bear"}],"as":"found"}}]}}"#,
        None
    )]
    #[case::another_choice(r#"{"Choose":{"from":"This","as":"one"}}"#, None)]
    #[case::another_exile(r#"{"Exile":{"what":"This"}}"#, None)]
    #[case::a_draw(r#"{"Draw":{}}"#, None)]
    fn a_trigger_of_a_keyword_says_what_it_does(
        #[case] effects: &str,
        #[case] expected: Option<&str>,
    ) {
        assert_eq!(frame_words(&trigger(effects)).as_deref(), expected);
    }

    #[rstest]
    #[case::impending(
        r#""if":{"CastWith":"Impending"},"#,
        Some("Remove a time counter from ~.")
    )]
    #[case::a_line_of_the_card("", None)]
    fn the_counters_of_impending_go(#[case] condition: &str, #[case] expected: Option<&str>) {
        let rules: Ability = serde_json::from_str(&format!(
            r#"{{"Triggered":{{"when":{{"StepBegins":{{"step":"End","whose":"You"}}}},{condition}"effects":[{{"RemoveCounters":{{"from":"This","counter":{{"Other":"time"}}}}}}]}}}}"#
        ))
        .unwrap();
        assert_eq!(frame_words(&rules).as_deref(), expected);
    }

    #[rstest]
    #[case::station(
        r#"{"on":"This","counter":"charge","count":{"Stat":{"of":"Paid","stat":"R6500StationValue"}}}"#,
        true
    )]
    #[case::one_counter(r#"{"on":"This","counter":"charge"}"#, false)]
    fn station_says_what_the_tapped_creature_is_for(#[case] put: &str, #[case] says: bool) {
        let rules: Ability = serde_json::from_str(&format!(
            r#"{{"Activated":{{"cost":["Tap"],"effects":[{{"PutCounters":{put}}}]}}}}"#
        ))
        .unwrap();
        assert_eq!(frame_words(&rules).is_some(), says);
    }
}
