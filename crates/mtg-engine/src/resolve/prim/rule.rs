//! `Effect::Rule`: a rule of the game changes for a while (CR 611).

use mtg_cards::effect::Effect;
use mtg_cards::modify::{Duration, GameRule};
use mtg_cards::refs::{Pred, Ref};
use mtg_cards::value::Amount;
use mtg_core::ids::EffectId;
use mtg_core::ids::PlayerId;
use serde_json::Value;

use super::wrong_effect;
use crate::events::Event;
use crate::object::Chosen;
use crate::resolve::{Cx, ResolveError, Run, Scope};
use crate::rules::{RuleEffect, lower_rule, names_nothing};

/// The rule begins to apply to the players and objects its references name now (CR 611.2c) and lasts for its duration.
/// Naming no player and no object begins nothing. A rule the engine does not play refuses by name.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::Rule {
        rule: wanted,
        duration,
    } = effect
    else {
        return Err(wrong_effect("Rule"));
    };
    let state = cx.state();
    // "Until that player's next turn": the rule lasts as one until that player's own next turn would.
    let (duration, controller) = if *duration == Duration::UntilTheirNextTurn {
        let who = mtg_cards::r5514_players::r5514_rule_player(wanted).ok_or(
            ResolveError::Unsupported("Rule.Duration.UntilTheirNextTurn"),
        )?;
        let Some(player) = cx.scope.players(who)?.first().copied() else {
            return Ok(Run::events(Vec::new()));
        };
        (&Duration::UntilYourNextTurn, player)
    } else if *duration == Duration::R113UntilTheirNextEndStep {
        // "Until that player's next end step, they may play that card": as long as theirs until their next end step.
        let who = mtg_cards::r5514_players::r113_permitted_player(wanted).ok_or(
            ResolveError::Unsupported("Rule.Duration.R113UntilTheirNextEndStep"),
        )?;
        let Some(player) = cx.scope.players(who)?.first().copied() else {
            return Ok(Run::events(Vec::new()));
        };
        (&Duration::UntilYourNextEndStep, player)
    } else if let Duration::R6700UntilEndOfTheirNextTurn(who) = duration {
        // "They may play those cards until the end of their next turn": as long as one until the end of their own next turn.
        let Some(player) = cx.scope.players(who)?.first().copied() else {
            return Ok(Run::events(Vec::new()));
        };
        (&Duration::UntilEndOfYourNextTurn, player)
    } else {
        (duration, cx.controller())
    };
    // An airbend ends with the rule that lets the owners cast what it exiled; the player airbent even when it exiled
    // nothing (Avatar Aang ruling).
    let airbent = matches!(wanted, GameRule::MayCastRather { .. }).then(|| Event::Bent {
        player: cx.controller(),
        element: crate::events::Bending::Air,
    });
    let wanted = cle_fixed_cost(&cx.scope, fixed_choices(&cx.scope, wanted))?;
    let rule = lower_rule(&cx.scope, &wanted)?;
    let rule =
        crate::later_arrivals::begin_rule(&cx.scope, &wanted, &rule, duration)?.unwrap_or(rule);
    if names_nothing(&rule) {
        return Ok(Run::events(airbent.into_iter().collect()));
    }
    let controller = r5502_held_by(cx, &rule, duration, controller);
    // "During its controller's next turn" of a requirement to attack is the next turn of the players it waits for.
    let duration = match (&rule, duration) {
        (crate::rules::Rule::MustAttackAt { .. }, Duration::DuringItsControllersNextTurn) => {
            Duration::TheirNextTurn
        }
        (_, other) => other.clone(),
    };
    let duration = crate::effects::r109_mark_duration(state, &duration);
    let duration = if let Duration::R611WhileOnTop(card) = &duration {
        // The card is known by this resolution alone, so the rule keeps the object it is; naming none begins nothing.
        let Some(card) = cx.scope.objects(card)?.first().copied() else {
            return Ok(Run::events(Vec::new()));
        };
        Duration::R611WhileOnTop(Box::new(Ref::R111Object(card.id)))
    } else {
        duration
    };
    let holders = clread8_holders(cx, &wanted, &duration, controller)?;
    let created = holders
        .into_iter()
        .zip(state.next_effect..)
        .map(|(controller, id)| Event::RuleCreated {
            effect: Box::new(RuleEffect {
                id: EffectId(id),
                rule: rule.clone(),
                turn: crate::effects::began_turn(state, &duration, controller),
                duration: duration.clone(),
                source: Some(cx.scope.source),
                controller,
            }),
        });
    Ok(Run::events(created.chain(airbent).collect()))
}

/// The players the rule is begun for, one rule each: the players whose next spell a `NextSpell` rule is about, and
/// `controller` for any other rule.
fn clread8_holders(
    cx: &Cx<'_>,
    wanted: &GameRule,
    duration: &Duration,
    controller: PlayerId,
) -> Result<Vec<PlayerId>, ResolveError> {
    match wanted {
        GameRule::NextSpell { who, .. } if !who.is_you() => {
            if *duration != Duration::UntilEndOfTurn {
                return Err(ResolveError::Unsupported("Rule.NextSpell.who.Duration"));
            }
            cx.scope.players(who)
        }
        _ => Ok(vec![controller]),
    }
}

/// The player the rule is begun for: `begun_for` (the resolving controller, or the player of `UntilTheirNextTurn`), or for
/// `UntilItsControllersNextCombatEnds` the controller of the creature that must attack, whose combat it waits for.
fn r5502_held_by(
    cx: &Cx<'_>,
    rule: &crate::rules::Rule,
    duration: &Duration,
    begun_for: PlayerId,
) -> PlayerId {
    match (rule, duration) {
        (crate::rules::Rule::MustAttack(named), Duration::UntilItsControllersNextCombatEnds) => {
            named
                .first()
                .and_then(|first| crate::characteristics::controller_of(cx.state(), first.id))
                .unwrap_or(begun_for)
        }
        _ => begun_for,
    }
}

/// The rule with the number of times a cost changes fixed now: "spells you cast this turn cost {X} less to cast, where X is
/// the amount of life you lost this turn" finds X once, as the ability resolves (CR 608.2h). A count of the targets of the
/// spell being cast is known only then and stays live.
fn cle_fixed_cost(scope: &Scope<'_>, mut rule: GameRule) -> Result<GameRule, ResolveError> {
    if let GameRule::SpellCost { per, .. } = &mut rule
        && !matches!(per, Amount::Fixed(_))
        && !mtg_cards::compile::counts_targets(per)
    {
        let times = scope.amount(per)?.max(0);
        *per = Amount::Fixed(i32::try_from(times).unwrap_or(i32::MAX));
    }
    Ok(rule)
}

/// The rule with each value the resolution chose (`Pred::ChosenAs`) written in as what was chosen: "spells with the chosen
/// name can't be cast until your next turn" keeps the name after the resolution that chose it is over. A value that is no
/// characteristic, or one not chosen, is left as it is and matches nothing, as before.
fn fixed_choices(scope: &Scope<'_>, rule: &GameRule) -> GameRule {
    let Ok(mut value) = serde_json::to_value(rule) else {
        return rule.clone();
    };
    let mut chosen = fix(scope, &mut value);
    if matches!(
        rule,
        GameRule::PlayersHave { .. } | GameRule::MayCast(_) | GameRule::SpellCost { .. }
    ) {
        chosen |= fix_named_player(scope, &mut value);
    }
    chosen |= fix_shared_name(scope, &mut value);
    if matches!(rule, GameRule::Cant { .. }) {
        chosen |= clread10_fix_unless(scope, &mut value, false);
    }
    if !en1_fix_compared(scope, &mut value) && !chosen {
        return rule.clone();
    }
    serde_json::from_value(value).unwrap_or_else(|_| rule.clone())
}

/// Writes in the one player a quality names by this resolution, as a fixed seat, since the rule is read after the
/// resolution is over: "you gain protection from that player", "you may play the top card of their library", "spells that
/// player casts cost {2} less". An ability the rule holds is left alone, as its targets and names are its own.
pub(super) fn fix_named_player(scope: &Scope<'_>, value: &mut Value) -> bool {
    match value {
        Value::Object(fields) => {
            for whose in ["ControlledBy", "OwnedBy"] {
                if let Some(named) = fields.get(whose)
                    && (named.get("Bound").is_some()
                        || named.get("Target").is_some()
                        || named == "Triggering"
                        || named == "TriggeringPlayer")
                    && let Ok(named) = serde_json::from_value::<mtg_cards::refs::Ref>(named.clone())
                    && let Ok([player]) = scope.players(&named).as_deref()
                    && let Some(seat) = super::continuous::r110_seat_of(*player)
                {
                    fields.insert(whose.to_owned(), serde_json::json!({ "R110Seat": seat }));
                    return true;
                }
            }
            fields.iter_mut().fold(false, |any, (key, inner)| {
                let held = matches!(
                    key.as_str(),
                    "riders" | "effects" | "abilities" | "GrantAbility"
                );
                (!held && fix_named_player(scope, inner)) | any
            })
        }
        Value::Array(items) => items
            .iter_mut()
            .fold(false, |any, item| fix_named_player(scope, item) | any),
        _ => false,
    }
}

/// Writes into the `unless` of a prohibition the player and the numbers only this resolution knows: "you can't attack that
/// player this turn" asks for the player the spell named, and "you can cast only one more spell this turn" for the spells
/// cast when the rule begins (CR 611.2c). What the condition counts itself stays live.
fn clread10_fix_unless(scope: &Scope<'_>, value: &mut Value, inside: bool) -> bool {
    match value {
        Value::Object(fields) => {
            if inside
                && let Some(named) = fields.get("Among")
                && (named.get("Bound").is_some() || named.get("Target").is_some())
                && let Ok(named) = serde_json::from_value::<mtg_cards::refs::Ref>(named.clone())
                && let Ok([player]) = scope.players(&named).as_deref()
                && let Some(seat) = super::continuous::r110_seat_of(*player)
            {
                fields.insert("Among".to_owned(), serde_json::json!({ "R110Seat": seat }));
                return true;
            }
            let mut any = false;
            if inside && let Some(Value::Object(test)) = fields.get_mut("Compare") {
                for side in ["left", "right"] {
                    if let Some(number) = test.get_mut(side)
                        && clread10_names_resolution(number)
                        && let Ok(amount) = serde_json::from_value::<Amount>(number.clone())
                        && let Ok(known) = scope.amount(&amount)
                    {
                        *number = serde_json::json!(known);
                        any = true;
                    }
                }
            }
            for (key, inner) in fields.iter_mut() {
                any |= clread10_fix_unless(scope, inner, inside || key == "unless");
            }
            any
        }
        Value::Array(items) => items.iter_mut().fold(false, |any, item| {
            clread10_fix_unless(scope, item, inside) | any
        }),
        _ => false,
    }
}

/// Whether an amount reads a name or a target of the resolution anywhere.
fn clread10_names_resolution(amount: &Value) -> bool {
    match amount {
        Value::Object(fields) => fields.iter().any(|(key, inner)| {
            matches!(key.as_str(), "Bound" | "Target") || clread10_names_resolution(inner)
        }),
        Value::Array(items) => items.iter().any(clread10_names_resolution),
        _ => false,
    }
}

/// Writes in the names of the objects of this resolution a quality asks to share ("spells with the same name as that
/// creature"): the rule keeps them after those objects are gone (CR 611.2c). An ability the rule holds is left alone.
fn fix_shared_name(scope: &Scope<'_>, value: &mut Value) -> bool {
    match value {
        Value::Object(fields) => {
            if fields.len() == 1
                && let Some(of) = fields.get("SharesName")
                && (of == "Triggering" || of.get("Target").is_some() || of.get("Bound").is_some())
                && let Ok(of) = serde_json::from_value::<mtg_cards::refs::Ref>(of.clone())
                && let Ok(names) = scope.names_of(&of)
                && let Ok(written) =
                    serde_json::to_value(Pred::AnyOf(names.into_iter().map(Pred::Named).collect()))
            {
                *value = written;
                return true;
            }
            fields.iter_mut().fold(false, |any, (key, inner)| {
                let held = matches!(key.as_str(), "effects" | "abilities" | "GrantAbility");
                (!held && fix_shared_name(scope, inner)) | any
            })
        }
        Value::Array(items) => items
            .iter_mut()
            .fold(false, |any, item| fix_shared_name(scope, item) | any),
        _ => false,
    }
}

/// Writes in the number a quality compares with when an object of this resolution has it ("spells with the same mana value
/// as that spell"): the rule keeps it after that object is gone (CR 611.2c). An ability the rule holds is left alone, as
/// its "that spell" is another.
fn en1_fix_compared(scope: &Scope<'_>, value: &mut Value) -> bool {
    match value {
        Value::Object(fields) => {
            if let Some(to) = fields
                .get_mut("Compare")
                .and_then(|test| test.get_mut("to"))
                && let Some(of) = to.get("Stat").and_then(|stat| stat.get("of"))
                && (of == "Triggering" || of.get("Target").is_some() || of.get("Bound").is_some())
                && let Ok(amount) = serde_json::from_value::<Amount>(to.clone())
                && let Ok(number) = scope.amount(&amount)
            {
                *to = serde_json::json!(number);
                return true;
            }
            let mut any = false;
            for (key, inner) in fields.iter_mut() {
                if !matches!(key.as_str(), "effects" | "abilities" | "GrantAbility") {
                    any |= en1_fix_compared(scope, inner);
                }
            }
            any
        }
        Value::Array(items) => items
            .iter_mut()
            .fold(false, |any, item| en1_fix_compared(scope, item) | any),
        _ => false,
    }
}

/// The granted ability with each `SameCard` it names fixed to the object its name holds now (CR 611.2c): "that creature
/// gains 'Whenever this creature deals combat damage to a player, copy the exiled card'" keeps naming the card this
/// resolution exiled after the resolution is over. Each `R6112FixedPlayer` becomes the seat of the player it names now.
pub(super) fn r6112_fixed_ability(
    scope: &Scope<'_>,
    granted: &std::sync::Arc<mtg_cards::ability::Ability>,
) -> std::sync::Arc<mtg_cards::ability::Ability> {
    fn walk(scope: &Scope<'_>, value: &mut Value) -> bool {
        match value {
            Value::Object(fields) => {
                if fields.len() == 1
                    && let Some(named) = fields.get("SameCard")
                    && let Ok(named) = serde_json::from_value::<mtg_cards::refs::Ref>(named.clone())
                    && !matches!(named, mtg_cards::refs::Ref::R111Object(_))
                    && let Ok([object]) = scope.objects(&named).as_deref()
                {
                    fields.insert(
                        "SameCard".to_owned(),
                        serde_json::json!({ "R111Object": object.id }),
                    );
                    return true;
                }
                // "That player" in the granted ability: the one player the reference names now, as a fixed seat.
                if fields.len() == 1
                    && let Some(named) = fields.get("R6112FixedPlayer")
                    && let Ok(named) = serde_json::from_value::<mtg_cards::refs::Ref>(named.clone())
                {
                    let seat = match scope.players(&named).as_deref() {
                        Ok([player]) => super::continuous::r110_seat_of(*player),
                        _ => None,
                    };
                    // Nobody to fix leaves a seat no player has, so the ability names nobody.
                    *value = serde_json::json!({ "R110Seat": seat.unwrap_or(u8::MAX) });
                    return true;
                }
                let mut any = false;
                for inner in fields.values_mut() {
                    any |= walk(scope, inner);
                }
                any
            }
            Value::Array(items) => items
                .iter_mut()
                .fold(false, |any, item| walk(scope, item) | any),
            _ => false,
        }
    }
    let Ok(mut value) = serde_json::to_value(&**granted) else {
        return std::sync::Arc::clone(granted);
    };
    if !walk(scope, &mut value) {
        return std::sync::Arc::clone(granted);
    }
    serde_json::from_value(value)
        .map_or_else(|_| std::sync::Arc::clone(granted), std::sync::Arc::new)
}

/// Writes the chosen values into `value`; whether it wrote any.
pub(super) fn fix(scope: &Scope<'_>, value: &mut Value) -> bool {
    match value {
        Value::Object(fields) => {
            // "Protection from the chosen player": the player the source chose, fixed as the rule begins.
            if fields.len() == 1
                && fields.get("ControlledBy").and_then(Value::as_str) == Some("Chosen")
                && let Some(Chosen::Player(player)) = scope.entered_choice()
                && let Some(seat) = super::continuous::r110_seat_of(*player)
            {
                fields.insert(
                    "ControlledBy".to_owned(),
                    serde_json::json!({ "R110Seat": seat }),
                );
                return true;
            }
            if fields.len() == 1
                && let Some(name) = fields.get("ChosenAs").and_then(Value::as_str)
                && let Some(pred) = scope.chosen_value(name).and_then(as_pred)
                && let Ok(written) = serde_json::to_value(pred)
            {
                *value = written;
                return true;
            }
            // "That copy costs {2} less to cast": the object a name holds now, fixed as the rule begins (CR 611.2c).
            if fields.len() == 1
                && let Some(named) = fields.get("SameCard")
                && let Ok(named) = serde_json::from_value::<mtg_cards::refs::Ref>(named.clone())
                && !matches!(named, mtg_cards::refs::Ref::R111Object(_))
                && let Ok(objects) = scope.objects(&named)
                && !objects.is_empty()
            {
                let mut each: Vec<Value> = objects
                    .iter()
                    .map(|object| serde_json::json!({"SameCard": {"R111Object": object.id}}))
                    .collect();
                // "An artifact spell from among them ... it has affinity": any one of the objects the name holds.
                *value = if each.len() == 1 {
                    each.remove(0)
                } else {
                    serde_json::json!({ "AnyOf": each })
                };
                return true;
            }
            let mut any = false;
            for inner in fields.values_mut() {
                any |= fix(scope, inner);
            }
            any
        }
        Value::Array(items) => {
            let mut any = false;
            for item in items {
                any |= fix(scope, item);
            }
            any
        }
        // "The next spell you cast this turn of the chosen type": the card type the source chose as it entered.
        Value::String(word) if word == "ChosenSubtype" => {
            let Some(Chosen::CardType(kind)) = scope.entered_choice() else {
                return false;
            };
            match serde_json::to_value(Pred::Type(*kind)) {
                Ok(written) => {
                    *value = written;
                    true
                }
                Err(_) => false,
            }
        }
        _ => false,
    }
}

/// The predicate a chosen characteristic stands for.
pub(crate) fn as_pred(chosen: &Chosen) -> Option<Pred> {
    Some(match chosen {
        Chosen::Name(name) => Pred::Named(name.clone()),
        Chosen::Color(color) => Pred::Color(*color),
        Chosen::CreatureType(subtype)
        | Chosen::LandType(subtype)
        | Chosen::R6700PlaneswalkerType(subtype) => Pred::Subtype(subtype.clone()),
        Chosen::CardType(kind) => Pred::Type(*kind),
        _ => return None,
    })
}
