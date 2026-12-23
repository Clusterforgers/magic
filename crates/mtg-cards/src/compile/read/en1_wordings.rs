//! en1: rules of the pieces en1 adds, read back as the print says them: a permission whose land or spell enters tapped, the
//! controller of a destroyed creature amassing, a player who can't lose life, abilities had that work once each turn, a
//! counter on what is exiled, an ability given only to a creature without it, a kind of counter for each other creature,
//! spells of one mana value barred and the card each opponent exiles to play. Most are written from a twin with a rule the
//! writers know, whose words are exchanged.

use serde_json::{Value, json};

use super::render::capitalize;
use super::selectors::{Form, phrase_text};
use super::subtypes::plural_subtype;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::modify::{CastRider, GameRule, Modification};
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::trigger::TriggerPattern;
use crate::value::{Amount, StatKind};

/// The writer of the wordings of an ability.
type Written = fn(&Ability) -> Vec<String>;

/// Adds the wordings of the ability under en1's rules.
pub(super) fn en1_wordings(ability: &Ability, written: Written, texts: &mut Vec<String>) {
    let mut found = Vec::new();
    if let Some(effects) = effects_of(ability) {
        found.extend(enters_tapped(ability, effects, written));
        found.extend(controller_amasses(ability, effects, written));
        found.extend(cant_lose_life(ability, effects, written));
        found.extend(nobody_loses(ability, effects, written));
        found.extend(counter_on_the_exiled(ability, effects, written));
        found.extend(ability_it_lacks(ability, effects, written));
        found.extend(kind_of_counter(ability, effects, written));
        found.extend(same_mana_value(ability, effects, written));
        found.extend(exiled_to_play(ability, effects, written));
        found.extend(copies_it(ability, texts));
        found.extend(each_step_says_who(texts));
    }
    found.extend(once_each_turn(ability, written));
    for text in found {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// The steps of an ability that does something.
fn effects_of(ability: &Ability) -> Option<&Vec<Effect>> {
    match ability {
        Ability::Spell { effects, .. }
        | Ability::Activated { effects, .. }
        | Ability::Triggered { effects, .. } => Some(effects),
        _ => None,
    }
}

/// The ability with other steps.
fn with_effects(ability: &Ability, steps: Vec<Effect>) -> Ability {
    let mut twin = ability.clone();
    if let Ability::Spell { effects, .. }
    | Ability::Activated { effects, .. }
    | Ability::Triggered { effects, .. } = &mut twin
    {
        *effects = steps;
    }
    twin
}

/// The wordings of the ability without its last `count` steps, each with `sentence` after it; the sentence alone for a spell
/// that does nothing else.
fn and_then(
    ability: &Ability,
    effects: &[Effect],
    (count, sentence): (usize, &str),
    written: Written,
) -> Vec<String> {
    let before = &effects[..effects.len() - count];
    if before.is_empty() {
        return if matches!(ability, Ability::Spell { .. }) {
            vec![sentence.to_owned()]
        } else {
            Vec::new()
        };
    }
    written(&with_effects(ability, before.to_vec()))
        .into_iter()
        .map(|text| format!("{text} {sentence}"))
        .collect()
}

/// Whether the step is the one of the JSON.
fn is(effect: &Effect, wanted: &Value) -> bool {
    serde_json::to_value(effect).is_ok_and(|value| value == *wanted)
}

/// "You may play target snow permanent card from your graveyard this turn. If you do, it enters tapped.": the rider of a
/// permission to play one card, a sentence of its own.
fn enters_tapped(ability: &Ability, effects: &[Effect], written: Written) -> Vec<String> {
    let Some((
        Effect::Rule {
            rule: GameRule::MayCast(permission),
            duration,
        },
        before,
    )) = effects.split_last()
    else {
        return Vec::new();
    };
    if permission.riders != [CastRider::EntersTapped] || permission.only.is_none() {
        return Vec::new();
    }
    let mut plain = permission.clone();
    plain.riders.clear();
    let mut steps = before.to_vec();
    steps.push(Effect::Rule {
        rule: GameRule::MayCast(plain),
        duration: duration.clone(),
    });
    written(&with_effects(ability, steps))
        .into_iter()
        .map(|text| format!("{text} If you do, it enters tapped."))
        .collect()
}

/// "Its controller amasses Goblins X, where X is that creature's power.": written as the life the same player would gain.
fn controller_amasses(ability: &Ability, effects: &[Effect], written: Written) -> Vec<String> {
    let Some(at) = effects.iter().position(|effect| {
        matches!(
            effect,
            Effect::Amass {
                who: Ref::ControllerOf(_),
                bind: None,
                ..
            }
        )
    }) else {
        return Vec::new();
    };
    let Effect::Amass {
        who,
        subtype,
        count,
        ..
    } = &effects[at]
    else {
        return Vec::new();
    };
    let Ref::ControllerOf(target) = who else {
        return Vec::new();
    };
    let kind = plural_subtype(&subtype.0);
    let of_target = matches!(count, Amount::Stat { of, stat: StatKind::Power } if *of == **target);
    let exchanges: Vec<(String, String)> = match count {
        Amount::Fixed(number) => vec![(
            format!(" gains {number} life"),
            format!(" amasses {kind} {number}"),
        )],
        _ if of_target => ["that creature's power", "its power"]
            .iter()
            .map(|power| {
                (
                    " gains X life, where X is its power".to_owned(),
                    format!(" amasses {kind} X, where X is {power}"),
                )
            })
            .collect(),
        _ => return Vec::new(),
    };
    let mut steps = effects.to_vec();
    steps[at] = Effect::GainLife {
        who: who.clone(),
        amount: count.clone(),
    };
    exchange(&written(&with_effects(ability, steps)), &exchanges)
}

/// The texts that say a phrase exactly once, with the other phrase in its place.
fn exchange(texts: &[String], exchanges: &[(String, String)]) -> Vec<String> {
    exchanges
        .iter()
        .flat_map(|(old, new)| {
            texts
                .iter()
                .filter(move |text| text.matches(old.as_str()).count() == 1)
                .map(move |text| text.replacen(old.as_str(), new, 1))
        })
        .collect()
}

/// The steps with every "can't lose life" said as "can't gain life"; none when they hold none, or one that already says so.
fn as_no_gain(effects: &[Effect]) -> Option<Vec<Effect>> {
    let mut found = false;
    let mut steps = Vec::new();
    for effect in effects {
        steps.push(match effect {
            Effect::Rule {
                rule: GameRule::CantGainLife(_),
                ..
            } => return None,
            Effect::Rule {
                rule: GameRule::CantLoseLife(who),
                duration,
            } => {
                found = true;
                Effect::Rule {
                    rule: GameRule::CantGainLife(who.clone()),
                    duration: duration.clone(),
                }
            }
            Effect::If {
                condition,
                then,
                otherwise,
            } if otherwise.is_empty() => {
                if let Some(then) = as_no_gain(then) {
                    found = true;
                    Effect::If {
                        condition: condition.clone(),
                        then,
                        otherwise: Vec::new(),
                    }
                } else {
                    effect.clone()
                }
            }
            _ => effect.clone(),
        });
    }
    found.then_some(steps)
}

/// "you can't lose life this turn, you can't lose the game this turn, and your opponents can't win the game this turn".
fn cant_lose_life(ability: &Ability, effects: &[Effect], written: Written) -> Vec<String> {
    let Some(steps) = as_no_gain(effects) else {
        return Vec::new();
    };
    let twin = with_effects(ability, steps);
    let mut out = Vec::new();
    for text in written(&twin) {
        if text.matches("can't gain life").count() != 1 {
            continue;
        }
        let text = text.replacen("can't gain life", "can't lose life", 1);
        // Three prohibitions of one turn are a list of three.
        let listed = text
            .replacen(
                "can't lose life this turn and you can't lose the game this turn and your",
                "can't lose life this turn, you can't lose the game this turn, and your",
                1,
            )
            .replacen(
                "can't lose life this turn. You can't lose the game this turn and your",
                "can't lose life this turn, you can't lose the game this turn, and your",
                1,
            );
        out.push(listed);
        out.push(text);
    }
    out
}

/// "Players can't lose life this turn and players can't lose the game or win the game this turn." after the other steps.
fn nobody_loses(ability: &Ability, effects: &[Effect], written: Written) -> Vec<String> {
    let [.., life, game] = effects else {
        return Vec::new();
    };
    let turn = |rule: Value| json!({"Rule": {"rule": rule, "duration": "UntilEndOfTurn"}});
    if !matches!(
        life,
        Effect::Rule {
            rule: GameRule::CantLoseLife(Ref::EachPlayer),
            ..
        }
    ) || !is(life, &turn(json!({"CantLoseLife": "EachPlayer"})))
        || !is(
            game,
            &turn(json!({"CantLoseGame": {"who": "EachPlayer", "opponents_cant_win": true}})),
        )
    {
        return Vec::new();
    }
    let sentence = "Players can't lose life this turn and players can't lose the game or win the game this turn.";
    and_then(ability, effects, (2, sentence), written)
}

/// "you may exile an artifact or creature card from your hand or graveyard and put a cage counter on it.": the counter the
/// exiled card gets in exile.
fn counter_on_the_exiled(ability: &Ability, effects: &[Effect], written: Written) -> Vec<String> {
    let [Effect::May { effects: steps, .. }] = effects else {
        return Vec::new();
    };
    let [
        before @ ..,
        Effect::Exile {
            what: Ref::Bound(exiled),
            ..
        },
        put @ Effect::PutCounters { counter, count, .. },
    ] = steps.as_slice()
    else {
        return Vec::new();
    };
    let on = json!({"Arrived": {"of": {"Bound": exiled}, "zone": "Exile"}});
    let onto = serde_json::to_value(put)
        .ok()
        .and_then(|put| put.get("PutCounters")?.get("on").cloned());
    if onto != Some(on) || !count.is_one() || before.is_empty() {
        return Vec::new();
    }
    let mut twin = effects.to_vec();
    if let [Effect::May { effects: steps, .. }] = twin.as_mut_slice() {
        steps.pop();
    }
    let Some(counter) = super::counters::text(counter, count) else {
        return Vec::new();
    };
    written(&with_effects(ability, twin))
        .iter()
        .filter_map(|text| text.strip_suffix('.'))
        .flat_map(|text| {
            let put = format!(" and put {counter} on it.");
            let joined = text.replacen(
                "an artifact card or creature card",
                "an artifact or creature card",
                1,
            );
            [format!("{text}{put}"), format!("{joined}{put}")]
        })
        .collect()
}

/// "If it doesn't have "...", it gains that ability.": an ability a target gains for good unless it has that very ability.
fn ability_it_lacks(ability: &Ability, effects: &[Effect], written: Written) -> Vec<String> {
    let Some((
        Effect::If {
            condition,
            then,
            otherwise,
        },
        _,
    )) = effects.split_last()
    else {
        return Vec::new();
    };
    let [
        Effect::Continuous {
            affected: Ref::Target(0),
            mods,
            ..
        },
    ] = then.as_slice()
    else {
        return Vec::new();
    };
    let [Modification::GrantAbility(given)] = mods.as_slice() else {
        return Vec::new();
    };
    let ability_json = serde_json::to_value(given).unwrap_or_default();
    let lacks = json!({"Not": {"Matches": {
        "subject": {"Target": 0},
        "selector": [{"HasThisAbility": ability_json}],
    }}});
    let gains = json!({"Continuous": {
        "affected": {"Target": 0},
        "mods": [{"GrantAbility": ability_json}],
        "duration": "Forever",
    }});
    if !otherwise.is_empty()
        || serde_json::to_value(condition).ok() != Some(lacks)
        || !is(&then[0], &gains)
    {
        return Vec::new();
    }
    written(given)
        .iter()
        .filter_map(|text| text.strip_suffix('.'))
        .filter(|text| !text.contains(". "))
        .flat_map(|quoted| {
            let sentence = format!("If it doesn't have \"{quoted},\" it gains that ability.");
            and_then(ability, effects, (1, &sentence), written)
        })
        .collect()
}

/// "Choose a kind of counter on a creature you control. Put a counter of that kind on each other creature you control."
/// after the other steps.
fn kind_of_counter(ability: &Ability, effects: &[Effect], written: Written) -> Vec<String> {
    let [
        ..,
        Effect::Choose {
            who: Ref::You,
            from: Ref::Each(from),
            bind,
            ..
        },
        put @ Effect::PutCountersOf {
            one_kind: true,
            on: Ref::Each(on),
            ..
        },
    ] = effects
    else {
        return Vec::new();
    };
    let group: Vec<Pred> = from
        .0
        .iter()
        .filter(|pred| **pred != Pred::HasAnyCounter)
        .cloned()
        .collect();
    let mut others = group.clone();
    others.push(Pred::Not(Box::new(Pred::Is(Ref::Bound(bind.clone())))));
    let choose = json!({"Choose": {"from": {"Each": from}, "as": bind}});
    let puts = json!({"PutCountersOf": {
        "on": {"Each": on}, "of": {"Bound": bind}, "each": 1, "one_kind": true,
    }});
    if group.len() == from.0.len()
        || on.0 != others
        || !is(&effects[effects.len() - 2], &choose)
        || !is(put, &puts)
    {
        return Vec::new();
    }
    let mut each = group.clone();
    each.push(Pred::Other);
    let (Some(one), Some(each)) = (
        phrase_text(&Selector(group), Form::Subject),
        phrase_text(&Selector(each), Form::Each),
    ) else {
        return Vec::new();
    };
    let article = if one.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    let sentence = format!(
        "Choose a kind of counter on {article} {one}. Put a counter of that kind on each {each}."
    );
    and_then(ability, effects, (2, &sentence), written)
}

/// "your opponents can't cast spells with the same mana value as that spell until your next turn.": a prohibition by the
/// spell the trigger is about.
fn same_mana_value(ability: &Ability, effects: &[Effect], written: Written) -> Vec<String> {
    let [
        barred @ Effect::Rule {
            rule: GameRule::Cant { .. },
            ..
        },
    ] = effects
    else {
        return Vec::new();
    };
    if !matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::SpellCast { .. },
            ..
        }
    ) {
        return Vec::new();
    }
    let until = |duration: &str| {
        json!({"Rule": {
            "rule": {"Cant": {"who": "Opponents", "action": {"Cast": {"filter": [{"Compare": {
                "stat": "ManaValue", "op": "Eq",
                "to": {"Stat": {"of": "Triggering", "stat": "ManaValue"}},
            }}]}}}},
            "duration": duration,
        }})
    };
    let when = if is(barred, &until("UntilYourNextTurn")) {
        "until your next turn"
    } else if is(barred, &until("UntilEndOfTurn")) {
        "this turn"
    } else {
        return Vec::new();
    };
    let twin = with_effects(
        ability,
        vec![Effect::Draw {
            who: Ref::You,
            count: Amount::one(),
            bind: None,
        }],
    );
    written(&twin)
        .iter()
        .filter_map(|text| text.strip_suffix("draw a card."))
        .filter(|head| head.ends_with(", "))
        .map(|head| {
            format!(
                "{head}your opponents can't cast spells with the same mana value as that spell {when}."
            )
        })
        .collect()
}

/// "each opponent exiles a card from their hand and may play that card for as long as it remains exiled. Each spell cast this
/// way costs {1} more to cast. Each land played this way enters tapped."
fn exiled_to_play(ability: &Ability, effects: &[Effect], written: Written) -> Vec<String> {
    let [
        Effect::RepeatEach {
            over: Ref::Opponents,
            bind,
            effects: steps,
        },
    ] = effects
    else {
        return Vec::new();
    };
    let [
        Effect::Choose { bind: card, .. },
        Effect::Exile {
            bind: Some(exiled), ..
        },
        Effect::Rule {
            rule: GameRule::MayCast(permission),
            ..
        },
    ] = steps.as_slice()
    else {
        return Vec::new();
    };
    let player = json!({ "Bound": bind });
    let mut play = json!({
        "who": player, "from": "Exile", "only": {"Bound": exiled}, "play": true,
    });
    let mut more = String::new();
    if let Some(price) = &permission.additional {
        play["additional"] = json!(price);
        let Some(symbols) = play["additional"].as_str() else {
            return Vec::new();
        };
        more.push_str(" Each spell cast this way costs ");
        more.push_str(symbols);
        more.push_str(" more to cast.");
    }
    if permission.riders == [CastRider::LandEntersTapped] {
        play["riders"] = json!(["LandEntersTapped"]);
        more.push_str(" Each land played this way enters tapped.");
    }
    let wanted = [
        json!({"Choose": {
            "who": player,
            "from": {"Each": [{"In": "Hand"}, {"OwnedBy": player}]},
            "as": card,
        }}),
        json!({"Exile": {"what": {"Bound": card}, "as": exiled}}),
        json!({"Rule": {"rule": {"MayCast": play}, "duration": "Forever"}}),
    ];
    if !steps
        .iter()
        .zip(&wanted)
        .all(|(step, wanted)| is(step, wanted))
    {
        return Vec::new();
    }
    let sentence = format!(
        "each opponent exiles a card from their hand and may play that card for as long as it remains exiled.{more}"
    );
    if matches!(ability, Ability::Spell { .. }) {
        return vec![capitalize(&sentence)];
    }
    let twin = with_effects(
        ability,
        vec![Effect::Draw {
            who: Ref::You,
            count: Amount::one(),
            bind: None,
        }],
    );
    written(&twin)
        .iter()
        .filter_map(|text| text.strip_suffix("draw a card."))
        .map(|head| format!("{head}{sentence}"))
        .collect()
}

/// "If that player can't, they discard a card, they lose 2 life, you draw a card, you gain 2 life, ..., then you sacrifice ~.":
/// the steps of two players in one list, each saying who does it and the last "then".
fn each_step_says_who(texts: &[String]) -> Vec<String> {
    const LEAD: &str = " If that player can't, ";
    let mut out = Vec::new();
    for text in texts {
        let Some((before, after)) = text.split_once(LEAD) else {
            continue;
        };
        let Some(sentence) = after.strip_suffix('.').filter(|kept| !kept.contains(". ")) else {
            continue;
        };
        let steps: Vec<&str> = sentence.split(", ").collect();
        let Some((last, first)) = steps.split_last().filter(|(_, first)| first.len() > 1) else {
            continue;
        };
        let Some(last) = last.strip_prefix("and ") else {
            continue;
        };
        let said: Option<Vec<String>> = first
            .iter()
            .map(|step| step_with_its_player(step))
            .collect();
        if let (Some(said), Some(last)) = (said, step_with_its_player(last)) {
            out.push(format!("{before}{LEAD}{}, then {last}.", said.join(", ")));
        }
    }
    out
}

/// "that player discards a card" as "they discard a card" and "draw a card" as "you draw a card"; none for what is no step of
/// one of the two.
fn step_with_its_player(step: &str) -> Option<String> {
    if let Some(theirs) = step.strip_prefix("that player ") {
        let (verb, rest) = theirs.split_once(' ')?;
        let plain = super::mp1_optional::mp1_plain_verb(verb)?;
        return Some(format!("they {plain} {rest}"));
    }
    if step.starts_with("you ") {
        return Some(step.to_owned());
    }
    [
        "draw ",
        "create ",
        "sacrifice ",
        "put ",
        "exile ",
        "return ",
    ]
    .iter()
    .any(|verb| step.starts_with(verb))
    .then(|| format!("you {step}"))
}

/// "Whenever you activate an ability that isn't a mana ability, copy it.": the ability activated said "it".
fn copies_it(ability: &Ability, texts: &[String]) -> Vec<String> {
    if !matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::Did { .. },
            ..
        }
    ) {
        return Vec::new();
    }
    texts
        .iter()
        .filter(|text| text.contains(" ability, copy that ability."))
        .map(|text| text.replacen(", copy that ability.", ", copy it.", 1))
        .collect()
}

/// "~ has all activated abilities of all cards you own in exile with cage counters on them. You may activate each of those
/// abilities only once each turn."
fn once_each_turn(ability: &Ability, written: Written) -> Vec<String> {
    const LIMIT: &str = "You may activate each of those abilities only once each turn.";
    let Ability::Static { mods, .. } = ability else {
        return Vec::new();
    };
    let [Modification::GainAbilitiesOfOnceEachTurn(of)] = mods.as_slice() else {
        return Vec::new();
    };
    // The materials of a craft lend each ability they have.
    if *of == Ref::R6702CraftedWith {
        let whole = json!({"Static": {
            "affected": "This",
            "mods": [{"GainAbilitiesOfOnceEachTurn": "R6702CraftedWith"}],
        }});
        return if serde_json::to_value(ability).is_ok_and(|value| value == whole) {
            vec![format!(
                "~ has each activated ability of the exiled cards used to craft it. {LIMIT}"
            )]
        } else {
            Vec::new()
        };
    }
    let mut twin = ability.clone();
    if let Ability::Static { mods, .. } = &mut twin {
        *mods = vec![Modification::GainAbilitiesOf(of.clone())];
    }
    written(&twin)
        .into_iter()
        .map(|text| format!("{text} {LIMIT}"))
        .collect()
}

/// The words of the cards in exile whose abilities are had: "all cards you own in exile with cage counters on them" and "all
/// cards in exile with brain counters on them".
pub(super) fn en1_exiled_sources(of: &Selector) -> Vec<String> {
    let mut owned = false;
    let mut counted = None;
    let mut exile = false;
    for pred in &of.0 {
        match pred {
            Pred::In(ZoneKind::Exile) => exile = true,
            Pred::OwnedBy(Ref::You) => owned = true,
            Pred::HasCounter(kind) if counted.is_none() => counted = Some(kind),
            _ => return Vec::new(),
        }
    }
    let (true, Some(kind)) = (exile, counted) else {
        return Vec::new();
    };
    let own = if owned { " you own" } else { "" };
    super::counters::kind_text(kind)
        .map(|kind| format!("all cards{own} in exile with {kind} counters on them"))
        .into_iter()
        .collect()
}
