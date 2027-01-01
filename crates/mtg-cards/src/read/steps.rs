//! An ability as steps: what the game asks, checks and does for it, from a walk of the whole ability.

use super::phrase::{self, Ctx};
use super::{Step, effects, left_out, names, parts, written};
use crate::ability::{Ability, Activators, CostChange, Limit, LoyaltyCost, Timing};
use crate::refs::{Selector, ZoneKind};
use crate::value::{Amount, Condition};

/// What kind of ability it is, in a few words.
pub(super) fn label(ability: &Ability) -> String {
    let ctx = Ctx::none();
    match ability {
        Ability::Spell { .. } => "spell".to_owned(),
        Ability::Activated { .. } if ability.is_mana_ability() => "mana ability".to_owned(),
        Ability::Activated { .. } => "activated ability".to_owned(),
        Ability::Loyalty { .. } => "loyalty ability".to_owned(),
        Ability::Triggered { .. } => "triggered ability".to_owned(),
        Ability::Static { defining: true, .. } => "characteristic-defining ability".to_owned(),
        Ability::Static { .. } => "static ability".to_owned(),
        Ability::Rule { .. } => "rule of the game".to_owned(),
        Ability::Replacement { .. } => "replacement effect".to_owned(),
        Ability::CostModifier { .. } => "cost change".to_owned(),
        Ability::AdditionalCost { .. } => "additional cost".to_owned(),
        Ability::FreeCast { .. } | Ability::AltCast { .. } => "alternative cost".to_owned(),
        Ability::FreeActivation { .. } => "alternative activation cost".to_owned(),
        Ability::InstantActivation { .. } => "activation timing".to_owned(),
        Ability::CastOnly { .. } | Ability::CantTargetAsCast { .. } => {
            "casting restriction".to_owned()
        }
        Ability::OpeningHand | Ability::OpeningHandWith { .. } | Ability::OpeningReveal { .. } => {
            "opening-hand ability".to_owned()
        }
        Ability::R115MulliganExile => "mulligan-time ability".to_owned(),
        Ability::CircleColors(_) => "deck-building choice".to_owned(),
        Ability::R120DiscardAnyTime => "special action".to_owned(),
        Ability::Sticker(_) => "sticker".to_owned(),
        Ability::Keyword(keyword) => {
            format!("keyword {}", parts::keyword(&ctx, keyword)).replace(written::RAW, "")
        }
        Ability::Manual { .. } => "played by hand".to_owned(),
    }
}

/// The steps of one ability; a part the words leave out gets a step of its own at the end, so the sheet hides nothing.
pub(super) fn ability(ability: &Ability) -> Vec<Step> {
    let mut out = unnamed(ability);
    names::worded(ability, &mut out);
    for step in &mut out {
        articles(&mut step.text);
    }
    out
}

/// The steps of one ability with the names its steps give what they find, as the rules file has them.
pub(super) fn unnamed(ability: &Ability) -> Vec<Step> {
    let mut out = worded(ability);
    let unsaid = left_out::left_out(ability, &out);
    out.extend(unsaid);
    for step in &mut out {
        step.text.retain(|letter| letter != written::RAW);
    }
    out
}

/// "a artifact" as "an artifact": the words of a kind and of what stands before it come from different places.
pub(super) fn articles(text: &mut String) {
    const LEADS: [&str; 5] = ["a", "e", "i", "o", "un"];
    let mut from = 0;
    while let Some(at) = text[from..].find("a ").map(|at| from + at) {
        let after = text[at + 2..].to_lowercase();
        from = at + 2;
        let alone = text[..at]
            .chars()
            .next_back()
            .is_none_or(|letter| " (".contains(letter));
        if alone && LEADS.iter().any(|lead| after.starts_with(lead)) && !after.starts_with("one") {
            text.insert(at + 1, 'n');
        }
    }
}

/// The steps the words give an ability.
pub(super) fn worded(ability: &Ability) -> Vec<Step> {
    let mut out = Vec::new();
    ability_into(ability, 0, &mut out);
    let acts = matches!(
        ability,
        Ability::Spell { .. }
            | Ability::Activated { .. }
            | Ability::Loyalty { .. }
            | Ability::Triggered { .. }
    );
    if !acts
        && out.iter().any(|step| step.text.contains(written::RAW))
        && let Some(text) = written::ability(&Ctx::none(), ability)
    {
        return vec![Step::new(0, text)];
    }
    out
}

/// "choose: target creature; any target": what the game asks for as the ability is put on the stack.
pub(super) fn targets(ctx: &Ctx, depth: u8, out: &mut Vec<Step>) {
    if ctx.targets.is_empty() {
        return;
    }
    let chosen: Vec<String> = ctx
        .targets
        .iter()
        .map(|spec| phrase::spec_text(ctx, spec))
        .collect();
    out.push(Step::new(depth, format!("choose: {}", chosen.join("; "))));
}

/// The change a loyalty ability makes: `+2`, `-3`, `0`, `-X`.
fn loyalty(cost: LoyaltyCost) -> String {
    match cost {
        LoyaltyCost::Plus(by) => format!("+{by}"),
        LoyaltyCost::Minus(by) => format!("-{by}"),
        LoyaltyCost::Zero => "0".to_owned(),
        LoyaltyCost::MinusX => "-X".to_owned(),
    }
}

/// "while: ...": a condition that gates an ability.
fn gate(ctx: &Ctx, word: &str, condition: Option<&Condition>, depth: u8, out: &mut Vec<Step>) {
    if let Some(condition) = condition {
        out.push(Step::new(
            depth,
            format!("{word}: {}", phrase::condition(ctx, condition)),
        ));
    }
}

/// "limit: once each turn" and "from: a graveyard": where and how often.
fn bounds(limit: Option<Limit>, from: ZoneKind, depth: u8, out: &mut Vec<Step>) {
    if limit.is_some() {
        out.push(Step::new(depth, "limit: once each turn"));
    }
    if from != ZoneKind::Battlefield {
        out.push(Step::new(
            depth,
            format!("works from: {}", phrase::zone_text(from)),
        ));
    }
}

/// Who may activate an ability when it is not the controller alone.
const fn activators(by: Activators) -> Option<&'static str> {
    match by {
        Activators::Controller => None,
        Activators::Anyone => Some("any player may activate it"),
        Activators::Opponents => Some("only opponents may activate it"),
        Activators::Owner => Some("only its owner may activate it"),
        Activators::R113AttachedController => {
            Some("only the controller of the permanent it is attached to may activate it")
        }
        Activators::R6022Granter => Some("only the player who gave it may activate it"),
    }
}

/// Adds the steps of an ability at a depth.
pub(super) fn ability_into(ability: &Ability, depth: u8, out: &mut Vec<Step>) {
    match ability {
        Ability::Spell {
            targets: specs,
            effects: list,
        } => {
            let ctx = Ctx::spell(specs);
            targets(&ctx, depth, out);
            effects::list(&ctx, list, depth, out);
        }
        Ability::Activated {
            cost,
            timing,
            condition,
            limit,
            by,
            from,
            uncopiable,
            targets: specs,
            effects: list,
        } => {
            let ctx = Ctx::new(specs);
            out.push(Step::new(
                depth,
                format!("cost: {}", parts::cost(&ctx, cost)),
            ));
            match timing {
                Timing::Instant => {}
                Timing::Sorcery => out.push(Step::new(depth, "only as a sorcery")),
                Timing::AsInstant => out.push(Step::new(depth, "only as an instant")),
            }
            if let Some(who) = activators(*by) {
                out.push(Step::new(depth, who));
            }
            gate(&ctx, "only if", condition.as_ref(), depth, out);
            bounds(*limit, *from, depth, out);
            if *uncopiable {
                out.push(Step::new(depth, "can't be copied"));
            }
            targets(&ctx, depth, out);
            effects::list(&ctx, list, depth, out);
        }
        Ability::Loyalty {
            cost,
            condition,
            targets: specs,
            effects: list,
        } => {
            let ctx = Ctx::new(specs);
            out.push(Step::new(depth, format!("loyalty: {}", loyalty(*cost))));
            gate(&ctx, "only if", condition.as_ref(), depth, out);
            targets(&ctx, depth, out);
            effects::list(&ctx, list, depth, out);
        }
        Ability::Triggered {
            when,
            intervening_if,
            limit,
            from,
            targets: specs,
            effects: list,
        } => {
            let ctx = Ctx::new(specs).set_off_by(when);
            out.push(Step::new(
                depth,
                format!("when: {}", parts::trigger(&ctx, when)),
            ));
            gate(&ctx, "only if", intervening_if.as_ref(), depth, out);
            bounds(*limit, *from, depth, out);
            targets(&ctx, depth, out);
            effects::list(&ctx, list, depth, out);
        }
        _ => other(ability, depth, out),
    }
}

/// The abilities that are not an action: static abilities, rules, replacements, costs and keywords.
fn other(ability: &Ability, depth: u8, out: &mut Vec<Step>) {
    let ctx = Ctx::none();
    match ability {
        Ability::Static {
            affected,
            mods,
            condition,
            defining,
            from,
        } => {
            out.push(Step::new(
                depth,
                format!("affects: {}", parts::affected(&ctx, affected)),
            ));
            if *defining {
                out.push(Step::new(
                    depth,
                    "defines its own characteristics, in every zone",
                ));
            }
            gate(&ctx, "while", condition.as_ref(), depth, out);
            bounds(None, *from, depth, out);
            parts::modifications(&ctx, mods, depth, out);
        }
        Ability::Rule {
            rule,
            condition,
            from,
        } => {
            out.push(Step::new(depth, parts::rule(&ctx, rule)));
            gate(&ctx, "while", condition.as_ref(), depth, out);
            bounds(None, *from, depth, out);
        }
        Ability::Replacement {
            when,
            by,
            condition,
            from,
        } => {
            out.push(Step::new(
                depth,
                format!("if {}:", parts::replace_when(&ctx, when)),
            ));
            parts::replace_by(&ctx, by, depth + 1, out);
            gate(&ctx, "while", condition.as_ref(), depth, out);
            bounds(None, *from, depth, out);
        }
        _ => costs(ability, depth, out),
    }
}

/// A cost modifier: "this spell costs {1} less to cast", "activated abilities of artifacts cost {1} less to activate".
fn cost_modifier(ability: &Ability, depth: u8, out: &mut Vec<Step>) {
    let ctx = Ctx::none();
    let Ability::CostModifier {
        applies_to,
        change,
        mana,
        per,
        condition,
        activating,
        ..
    } = ability
    else {
        return;
    };
    let more = if *change == CostChange::Increase {
        "more"
    } else {
        "less"
    };
    let each = if *per == Amount::one() {
        String::new()
    } else {
        format!(", times {}", phrase::amount(&ctx, per))
    };
    let words = if activating.is_some() {
        format!(
            "activated abilities of {} cost {mana} {more} to activate{each}",
            phrase::selectors(&ctx, applies_to)
        )
    } else if *applies_to == Selector::this() {
        format!("this spell costs {mana} {more} to cast{each}")
    } else {
        format!(
            "{} cost {mana} {more} to cast{each}",
            phrase::selectors(&ctx, applies_to)
        )
    };
    out.push(Step::new(depth, words));
    gate(&ctx, "while", condition.as_ref(), depth, out);
}

/// A sticker of a sheet: what it does and its ticket cost, and the ability of an ability sticker under it.
fn sticker_steps(sticker: &crate::ability::Sticker, depth: u8, out: &mut Vec<Step>) {
    let tickets = match sticker.tickets() {
        0 => String::new(),
        count => format!(" for {count} tickets"),
    };
    let what = match sticker {
        crate::ability::Sticker::Name { words, .. } => {
            format!("the name gains \"{words}\"")
        }
        crate::ability::Sticker::Ability { .. } => "the permanent has this ability".to_owned(),
        crate::ability::Sticker::PowerToughness {
            power, toughness, ..
        } => format!("the power and toughness become {power}/{toughness}"),
        crate::ability::Sticker::Art {} => "an art sticker".to_owned(),
    };
    out.push(Step::new(depth, format!("sticker{tickets}: {what}")));
    if let crate::ability::Sticker::Ability { ability, .. } = sticker {
        ability_into(ability, depth.saturating_add(1), out);
    }
}

/// The abilities about the cost of casting a spell, and the keywords and clauses left to the table.
// One arm for each kind of ability.
#[allow(clippy::too_many_lines)]
fn costs(ability: &Ability, depth: u8, out: &mut Vec<Step>) {
    let ctx = Ctx::none();
    match ability {
        Ability::CostModifier { .. } => cost_modifier(ability, depth, out),
        Ability::AdditionalCost { cost, required, .. } => {
            let how = if *required { "must pay" } else { "may pay" };
            let paid = parts::cost(&ctx, cost);
            out.push(Step::new(
                depth,
                if paid.starts_with("X is ") {
                    format!("as you cast this spell, {paid}")
                } else {
                    format!("as an additional cost, you {how}: {paid}")
                },
            ));
        }
        Ability::FreeCast { condition, cost } => {
            let by = cost.as_ref().map_or_else(String::new, |cost| {
                format!(" by paying {}", parts::cost(&ctx, cost))
            });
            out.push(Step::new(
                depth,
                format!("may be cast without paying its mana cost{by}"),
            ));
            gate(&ctx, "if", condition.as_ref(), depth, out);
        }
        Ability::FreeActivation { kind, condition } => {
            out.push(Step::new(
                depth,
                format!("may pay {{0}} rather than the cost of {kind:?} abilities"),
            ));
            gate(&ctx, "if", condition.as_ref(), depth, out);
        }
        Ability::InstantActivation { kind, condition } => {
            out.push(Step::new(
                depth,
                format!("may activate {kind:?} abilities any time they could cast an instant"),
            ));
            gate(&ctx, "if", condition.as_ref(), depth, out);
        }
        Ability::OpeningHand | Ability::OpeningHandWith { .. } => out.push(Step::new(
            depth,
            "may begin the game on the battlefield if in the opening hand".to_owned(),
        )),
        Ability::CircleColors(count) => out.push(Step::new(
            depth,
            format!("{count} colors are circled for it as the deck is built"),
        )),
        Ability::R115MulliganExile => out.push(Step::new(
            depth,
            "may exile the hand and draw that many whenever a mulligan could be taken".to_owned(),
        )),
        Ability::R120DiscardAnyTime => out.push(Step::new(
            depth,
            "may be discarded from the hand whenever its owner could cast an instant".to_owned(),
        )),
        Ability::Sticker(sticker) => sticker_steps(sticker, depth, out),
        Ability::OpeningReveal {
            when,
            effects: list,
            only_if,
        } => {
            out.push(Step::new(
                depth,
                format!(
                    "may be revealed from the opening hand; then {}, when: {}",
                    only_if.as_ref().map_or_else(
                        || "once".to_owned(),
                        |held| format!("each time that {}", super::phrase::condition(&ctx, held))
                    ),
                    parts::trigger(&ctx, when)
                ),
            ));
            effects::list(&ctx, list, depth, out);
        }
        Ability::AltCast {
            cost,
            condition,
            from,
            flash,
            ..
        } => {
            let flash = if *flash {
                " as though it had flash"
            } else {
                ""
            };
            let by = cost.as_ref().map_or_else(String::new, |cost| {
                format!(" by paying {}", parts::cost(&ctx, cost))
            });
            let place = if from.is_hand() {
                String::new()
            } else {
                format!(" from {from:?}")
            };
            out.push(Step::new(
                depth,
                format!("may be cast{place} in place of its mana cost{by}{flash}"),
            ));
            gate(&ctx, "if", condition.as_ref(), depth, out);
        }
        Ability::CantTargetAsCast { what } => {
            out.push(Step::new(
                depth,
                format!(
                    "as it is cast, it can't target: {}",
                    phrase::selector(&ctx, what)
                ),
            ));
        }
        Ability::CastOnly { condition } => {
            out.push(Step::new(
                depth,
                format!(
                    "can be cast only if: {}",
                    phrase::condition(&ctx, condition)
                ),
            ));
        }
        Ability::Keyword(keyword) => out.push(Step::new(
            depth,
            format!("has {}", parts::keyword(&ctx, keyword)),
        )),
        Ability::Manual { reason, .. } => {
            out.push(Step::new(depth, format!("played by hand: {reason}")));
        }
        // The actions are worded by `ability_into`, the rules and replacements by `other`.
        Ability::Spell { .. }
        | Ability::Activated { .. }
        | Ability::Loyalty { .. }
        | Ability::Triggered { .. }
        | Ability::Static { .. }
        | Ability::Rule { .. }
        | Ability::Replacement { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    //! Goal: every kind of ability becomes a non-empty list of steps that names what the game does, in the order the game does it.
    use rstest::rstest;

    use super::*;

    fn shown(json: &str) -> Vec<String> {
        let parsed: Ability = serde_json::from_str(json).unwrap();
        ability(&parsed)
            .iter()
            .map(|step| format!("{}{}", "  ".repeat(usize::from(step.depth)), step.text))
            .collect()
    }

    #[rstest]
    #[case::bolt(
        r#"{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3}}]}}"#,
        &["choose: any target", "deal 3 damage to any target"]
    )]
    #[case::trigger(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Draw":{}}]}}"#,
        &["when: this permanent enters the battlefield", "draw a card"]
    )]
    #[case::intervening_if(
        r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"if":{"Compare":{"left":{"Life":"You"},"op":"Ge","right":40}},"effects":[{"WinGame":{}}]}}"#,
        &["when: the beginning of your upkeep", "only if: your life total is at least 40", "win the game"]
    )]
    #[case::activated(
        r#"{"Activated":{"cost":["Tap","SacrificeSelf"],"timing":"Sorcery","limit":"OncePerTurn","effects":[{"Draw":{}}]}}"#,
        &["cost: {T}, sacrifice this permanent", "only as a sorcery", "limit: once each turn", "draw a card"]
    )]
    #[case::x_cost(
        r#"{"Activated":{"cost":"{X}{R}","effects":[{"DealDamage":{"to":"This","amount":"X"}}]}}"#,
        &["cost: {X}{R}", "deal X damage to this permanent"]
    )]
    #[case::loyalty(r#"{"Loyalty":{"cost":{"Minus":2},"effects":[{"Draw":{}}]}}"#, &["loyalty: -2", "draw a card"])]
    #[case::keyword(r#"{"Keyword":"Flying"}"#, &["has flying"])]
    #[case::manual(r#"{"Manual":{"reason":"a clause the engine lacks","span":{"start":0,"end":4}}}"#, &["played by hand: a clause the engine lacks"])]
    fn an_ability_is_a_list_of_steps(#[case] json: &str, #[case] expected: &[&str]) {
        assert_eq!(shown(json), expected);
    }

    /// A cast permission names every term it sets: a sheet that drops one reads as a card without it (Dawnhand Dissident).
    #[rstest]
    #[case::additional_counters(
        r#"{"MayCast":{"what":[{"Type":"Creature"}],"from":"Exile","additional":[{"RemoveCountersAmong":{"count":3,"from":[{"Type":"Creature"}]}}]}}"#,
        "(in addition to its other costs: remove 3 counters from among creatures you control)"
    )]
    #[case::additional_life(
        r#"{"MayCast":{"what":[],"from":"Graveyard","additional":[{"PayLife":3}]}}"#,
        "(in addition to its other costs: pay 3 life)"
    )]
    #[case::rather(
        r#"{"MayCast":{"what":[],"rather":[{"PayLife":2}]}}"#,
        "(instead of its mana cost: pay 2 life)"
    )]
    #[case::flash(r#"{"MayCast":{"what":[],"flash":true}}"#, "as though it had flash")]
    #[case::once(
        r#"{"MayCast":{"what":[],"once":true}}"#,
        "once during each of your turns"
    )]
    #[case::any_color(
        r#"{"MayCast":{"what":[],"spend_as":"AnyColor"}}"#,
        "mana of any color"
    )]
    fn a_cast_permission_names_its_terms(#[case] rule: &str, #[case] words: &str) {
        let steps = shown(&format!(r#"{{"Rule":{{"rule":{rule}}}}}"#));
        assert!(steps[0].contains(words), "{steps:?}");
    }

    /// A trigger names every limit it sets: who caused the event, what the source may be and the condition checked as it
    /// triggers (Obelisk Spider, Ghyrson Starn).
    #[rstest]
    #[case::caused_by_you(
        r#"{"Caused":{"inner":{"CountersPut":{"what":[{"Type":"Creature"}],"counter":"-1/-1"}},"by":"You"}}"#,
        &["caused by you"][..],
        &["a spell or ability"][..]
    )]
    #[case::caused_by_anyone(
        r#"{"Caused":{"inner":{"CountersPut":{"what":[{"Type":"Creature"}],"counter":"-1/-1"}}}}"#,
        &["caused by a spell or ability"][..],
        &[][..]
    )]
    #[case::any_source(
        r#"{"DealsDamage":{"source":["Other",{"ControlledBy":"You"}],"to":"EachPlayer"}}"#,
        &["other source you control deals damage"][..],
        &["permanent"][..]
    )]
    #[case::creature_source(
        r#"{"DealsDamage":{"source":[{"Type":"Creature"}]}}"#,
        &["creature deals damage"][..],
        &["source"][..]
    )]
    #[case::damage_to_a_player(
        r#"{"DealsDamage":{"source":["Other",{"ControlledBy":"You"}],"to":"EachPlayer"}}"#,
        &["deals damage to a player"][..],
        &["each player"][..]
    )]
    #[case::damage_to_a_permanent(
        r#"{"DealsDamage":{"source":["Other",{"ControlledBy":"You"}],"to":{"Each":[]}}}"#,
        &["deals damage to a permanent"][..],
        &["each"][..]
    )]
    #[case::the_second_time(
        r#"{"Nth":{"event":{"SpellCast":{"by":"Opponents"}},"nth":2}}"#,
        &["for the second time each turn"][..],
        &["2th"][..]
    )]
    #[case::attacking_you(
        r#"{"GroupAttacks":{"what":[{"AttackingPlayerOrPlaneswalker":"You"}],"at_least":2}}"#,
        &["attacking you or a planeswalker you control"][..],
        &["AttackingPlayerOrPlaneswalker", "player or planeswalker you"][..]
    )]
    fn a_trigger_names_its_limits(
        #[case] when: &str,
        #[case] said: &[&str],
        #[case] unsaid: &[&str],
    ) {
        let steps = shown(&format!(
            r#"{{"Triggered":{{"when":{when},"effects":[{{"Draw":{{}}}}]}}}}"#
        ));
        for words in said {
            assert!(steps[0].contains(words), "{steps:?}");
        }
        for words in unsaid {
            assert!(!steps[0].contains(words), "{steps:?}");
        }
    }

    /// What a reader must check is in words, never a node name: the abilities of a token (empower Jace), a repeat's count
    /// (Torment of Hailfire) and a count of different names (Liliana's Contract).
    #[rstest]
    #[case::token_abilities(
        r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Jace","colors":["Blue"],"types":["Planeswalker"],"subtypes":["Jace"],"abilities":[{"Loyalty":{"cost":{"Minus":1},"effects":[{"Surveil":{}}]}},{"Loyalty":{"cost":{"Minus":3},"effects":[{"Draw":{}}]}}]}}}}]}}"#,
        &["“loyalty: -1; surveil 1”", "“loyalty: -3; draw a card”"][..],
        &["an ability ("][..]
    )]
    #[case::repeat_x_times(
        r#"{"Spell":{"effects":[{"RepeatWhile":{"condition":{"Compare":{"left":0,"op":"Eq","right":0}},"effects":[{"Draw":{}}],"most":1000,"times":"X"}}]}}"#,
        &["repeat X times:"][..],
        &["condition", "most", "while"][..]
    )]
    #[case::repeat_while(
        r#"{"Spell":{"effects":[{"RepeatWhile":{"condition":"YourTurn","effects":[{"Draw":{}}],"most":3}}]}}"#,
        &["repeat at most 3 times while it is your turn:"][..],
        &[][..]
    )]
    #[case::repeat_as_often_as_chosen(
        r#"{"Spell":{"effects":[{"RepeatWhile":{"condition":{"Compare":{"left":{"Count":[{"In":"Library"},{"OwnedBy":"You"}]},"op":"Ge","right":1}},"effects":[{"ExileTop":{"as":"card"}}],"most":1000,"ask":"You"}}]}}"#,
        &["repeat while", ", each time you choose to:"][..],
        &["at most", "1000"][..]
    )]
    #[case::repeat_an_opponent_chooses(
        r#"{"Spell":{"effects":[{"RepeatWhile":{"condition":"YourTurn","effects":[{"Draw":{}}],"most":3,"ask":"Opponents"}}]}}"#,
        &["repeat at most 3 times while it is your turn, each time each opponent chooses to:"][..],
        &[][..]
    )]
    #[case::copy_with_exceptions(
        r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"CreateToken":{"who":{"ControllerOf":{"Target":0}},"token":{"CopyOf":{"of":{"Target":0},"except":[{"SetPT":{"power":{"Half":{"of":{"Stat":{"of":{"Target":0},"stat":"Power"}},"up":true}},"toughness":{"Half":{"of":{"Stat":{"of":{"Target":0},"stat":"Toughness"}},"up":true}}}}]}},"count":2}}]}}"#,
        &["a copy of target creature, except it has base power half", "and base toughness half"][..],
        &["base power and toughness half"][..]
    )]
    #[case::copy_as_a_fixed_size(
        r#"{"Spell":{"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"This","except":[{"SetPT":{"power":1,"toughness":1}}]}}}}]}}"#,
        &["a copy of this spell, except it has base power and toughness 1/1"][..],
        &[][..]
    )]
    #[case::exile_until_a_nonland_card(
        r#"{"Spell":{"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"ExileUntil":{"filter":[{"Not":{"Type":"Land"}},{"Not":{"SharesName":{"Target":0}}}],"as":"found","exiled_as":"exiled"}}]}}"#,
        &["exile cards from the top of your library until a nonland card with a different name than target spell is exiled"][..],
        &["permanent", "SharesName"][..]
    )]
    #[case::a_number_chosen(
        r#"{"Spell":{"effects":[{"ChooseValue":{"who":"Opponents","kind":{"Number":[0,2]},"as":"drawn"}},{"Draw":{"who":"Opponents","count":{"ChosenAs":"drawn"}}}]}}"#,
        &["each opponent chooses a number from 0 to 2", "draws cards equal to the chosen number"][..],
        &["ChooseValue"][..]
    )]
    #[case::cast_free(
        r#"{"Spell":{"targets":[{"what":{"Object":[{"In":"Graveyard"}]}}],"effects":[{"CastFromZone":{"what":{"Target":0},"free":true}}]}}"#,
        &["you may cast target card in a graveyard without paying its mana cost"][..],
        &["CastFromZone"][..]
    )]
    #[case::life_by_commander_colors(
        r#"{"Activated":{"cost":[{"Mana":"{3}"},"Tap",{"PayLife":{"CommanderColors":"You"}}],"effects":[{"Draw":{}}]}}"#,
        &["pay life equal to the number of colors in your commanders' color identity"][..],
        &["pay commander"][..]
    )]
    #[case::different_names(
        r#"{"Spell":{"effects":[{"If":{"condition":{"Compare":{"left":{"Distinct":{"of":[{"Subtype":"Demon"},{"ControlledBy":"You"}],"stat":"Name"}},"op":"Ge","right":4}},"then":[{"WinGame":{}}]}}]}}"#,
        &["the number of different names among Demons you control"][..],
        &["distinct ("][..]
    )]
    #[case::still_on_the_battlefield(
        r#"{"Activated":{"cost":"{0}","effects":[{"If":{"condition":{"Compare":{"left":{"Count":["This"]},"op":"Eq","right":1}},"then":[{"Draw":{}}]}}]}}"#,
        &["if this permanent is on the battlefield:"][..],
        &["the number of"][..]
    )]
    #[case::no_player_can_cast(
        r#"{"Rule":{"rule":{"Cant":{"who":"EachPlayer","action":{"Cast":{"filter":[{"Type":"Instant"}]}}}},"condition":"InCombat"}}"#,
        &["players can't cast instant spells"][..],
        &["filter", "action", "("][..]
    )]
    #[case::opponents_cast_one(
        r#"{"Rule":{"rule":{"Cant":{"who":"Opponents","action":{"Cast":{"more_than":1}}}}}}"#,
        &["your opponents can't cast more than 1 spell each turn"][..],
        &["more than 1 spells"][..]
    )]
    #[case::no_player_can_activate(
        r#"{"Rule":{"rule":{"Cant":{"who":"EachPlayer","action":{"Activate":[{"Type":"Artifact"}]}}}}}"#,
        &["players can't activate abilities of artifacts that aren't mana abilities"][..],
        &["("][..]
    )]
    #[case::a_named_spell(
        r#"{"Spell":{"effects":[{"ChooseValue":{"kind":{"CardName":[]},"as":"name"}},{"Rule":{"rule":{"Cant":{"who":"EachPlayer","action":{"Cast":{"filter":[{"ChosenAs":"name"}]}}}},"duration":"UntilYourNextTurn"}}]}}"#,
        &["players can't cast spells with the chosen card name until your next turn"][..],
        &["permanent"][..]
    )]
    #[case::some_of_the_named(
        r#"{"Spell":{"effects":[{"If":{"condition":{"CountOf":{"subject":{"Bound":"seen"},"selector":[{"Named":"Opt"}],"op":"Ge","right":1}},"then":[{"Draw":{}}]}}]}}"#,
        &["if at least one of the seen ones is a card named Opt:"][..],
        &["op ge", "selector", "permanent"][..]
    )]
    #[case::none_of_the_named(
        r#"{"Spell":{"effects":[{"If":{"condition":{"CountOf":{"subject":{"Bound":"gone"},"selector":[{"Subtype":"Forest"}],"op":"Eq","right":0}},"then":[{"Draw":{}}]}}]}}"#,
        &["if none of the gone ones is a Forest:"][..],
        &["count of", "right 0"][..]
    )]
    #[case::several_of_the_named(
        r#"{"Spell":{"effects":[{"If":{"condition":{"CountOf":{"subject":{"Bound":"gone"},"selector":[{"Subtype":"Forest"}],"op":"Lt","right":3}},"then":[{"Draw":{}}]}}]}}"#,
        &["if the number of the gone ones that are Forests is less than 3:"][..],
        &["op lt"][..]
    )]
    #[case::that_player_chooses(
        r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"OneOf":{"who":"Triggering","options":[[{"Draw":{}}],[{"Draw":{"who":"Triggering"}}]]}}]}}"#,
        &["that player chooses one as this resolves:", "draw a card", "that player draws a card"][..],
        &["object"][..]
    )]
    #[case::what_a_later_event_is_about(
        r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat"}},"effects":[{"DelayedTrigger":{"when":{"Blocks":{"what":[{"Type":"Creature"}],"blocking":["This"]}},"effects":[{"Destroy":{"what":"Triggering"}}]}}]}}"#,
        &["destroy what triggered this"][..],
        &["that player"][..]
    )]
    #[case::a_player_dealt_damage(
        r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"targets":[{"what":{"Object":[{"ControlledBy":"Triggering"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}"#,
        &["choose: target permanent controlled by that player"][..],
        &["triggering"][..]
    )]
    #[case::a_spell_is_no_permanent(
        r#"{"Spell":{"effects":[{"Seek":{"filter":[{"Not":{"Type":"Land"}}],"count":2}},{"Move":{"what":"This","to":{"Library":{"place":"Bottom"}}}}]}}"#,
        &["seek 2 nonland cards", "put this spell on the bottom of its owner's library"][..],
        &["permanent"][..]
    )]
    #[case::a_search_for_different_names(
        r#"{"Spell":{"effects":[{"Search":{"also":["Graveyard"],"filter":[{"Type":"Creature"}],"count":{"min":0,"max":3},"distinct":true,"as":"cards"}}]}}"#,
        &["search your library and graveyard for up to 3 creature cards with different names"][..],
        &["permanent"][..]
    )]
    #[case::a_choice_of_nothing(
        r#"{"Spell":{"effects":[{"Choose":{"from":{"Bound":"top"},"count":{"min":0,"max":0},"as":"kept"}}]}}"#,
        &["choose none of the top ones"][..],
        &["up to 0"][..]
    )]
    #[case::blockers_by_power(
        r#"{"Static":{"affected":"This","mods":[{"CantBeBlockedBy":[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Le","to":{"Count":[{"Subtype":"Island"},{"ControlledBy":"You"}]}}}]}]}}"#,
        &["can't be blocked by creatures with power at most the number of Islands you control"][..],
        &["op le", "compare"][..]
    )]
    #[case::a_long_owner_of_a_step(
        r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":{"ControllerOf":"Attached"}}},"effects":[{"Draw":{}}]}}"#,
        &["when: the beginning of the upkeep of the controller of the permanent it is attached to"][..],
        &["to's"][..]
    )]
    #[case::every_graveyard(
        r#"{"Spell":{"effects":[{"Exile":{"what":{"Each":[{"Type":"Artifact"},{"In":"Graveyard"}]}}},{"Exile":{"what":{"Each":[{"In":"Graveyard"},{"OwnedBy":"You"}]}}}]}}"#,
        &["exile each artifact in any graveyard", "exile each card in your graveyard"][..],
        &["you own"][..]
    )]
    #[case::some_of_the_named_twice(
        r#"{"Spell":{"effects":[{"If":{"condition":{"CountOf":{"subject":{"Each":[{"AnyOf":[{"Is":{"Bound":"a"}},{"Is":{"Bound":"b"}}]}]},"selector":[{"Named":"Opt"}],"op":"Ge","right":1}},"then":[{"Draw":{}}]}}]}}"#,
        &["if at least one of one among the a ones or one among the b ones is a card named Opt:"][..],
        &["permanent"][..]
    )]
    #[case::the_top_card(
        r#"{"Spell":{"effects":[{"If":{"condition":{"CountOf":{"subject":{"Each":[{"In":"Library"},{"OwnedBy":"You"},"TopOfLibrary"]},"selector":[{"Type":"Creature"}],"op":"Ge","right":1}},"then":[{"Draw":{}}]}}]}}"#,
        &["if at least one of the cards on top of your library is a creature:"][..],
        &["you own"][..]
    )]
    #[case::none_of_the_creatures(
        r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":1}}],"condition":{"CountOf":{"subject":{"Each":[{"Type":"Creature"}]},"selector":[{"Color":"Red"}],"op":"Eq","right":0}}}}"#,
        &["while: none of the creatures is a red permanent"][..],
        &["count of"][..]
    )]
    #[case::a_card_cast_from_exile(
        r#"{"Spell":{"effects":[{"Rule":{"rule":{"MayCast":{"what":[{"Not":{"Type":"Land"}}],"from":"Exile","only":{"Bound":"found"}}},"duration":"Forever"}}]}}"#,
        &["you may cast nonland cards (only the found ones) from exile"][..],
        &["permanents"][..]
    )]
    #[case::one_card_of_two_types(
        r#"{"Spell":{"effects":[{"Choose":{"from":{"Each":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"In":"Hand"},{"OwnedBy":"You"}]},"as":"picked"}}]}}"#,
        &["choose one instant or sorcery in your hand"][..],
        &["one of each"][..]
    )]
    #[case::the_others_named(
        r#"{"Spell":{"effects":[{"Choose":{"from":{"Bound":"top"},"count":{"min":2,"max":2},"as":"kept","rest_as":"rest"}}]}}"#,
        &["choose 2 of the top ones"][..],
        &[][..]
    )]
    #[case::a_spell_with_one_target(
        r#"{"Activated":{"cost":"{U}","targets":[{"what":{"Object":["Spell"]}}],"effects":[{"If":{"condition":{"Matches":{"subject":{"Target":0},"selector":["SingleTarget",{"Targeting":["This"]}]}},"then":[{"ChangeTargets":{"what":{"Target":0},"to":"Another"}}]}}]}}"#,
        &["if target spell is one with a single target that targets this permanent:", "change the target of target spell to another legal target, a player or an object"][..],
        &["is a permanent"][..]
    )]
    #[case::damage_prevented_for_a_while(
        r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Shield":{"when":{"Damage":{"source":[{"Is":{"Target":0}}],"combat":true}},"by":"Prevent","duration":"UntilEndOfTurn"}}]}}"#,
        &["until end of turn, if target creature would deal combat damage:", "prevent it"][..],
        &["shield"][..]
    )]
    fn a_sheet_words_what_a_reader_checks(
        #[case] json: &str,
        #[case] said: &[&str],
        #[case] unsaid: &[&str],
    ) {
        let text = shown(json).join("\n");
        for words in said {
            assert!(text.contains(words), "{text}");
        }
        for words in unsaid {
            assert!(!text.contains(words), "{text}");
        }
    }

    #[rstest]
    #[case::damage_dealt_at_once(
        r#"{"Spell":{"effects":[{"Together":{"effects":[{"DealDamage":{"to":"You","amount":1}},{"DealDamage":{"to":"Opponents","amount":1}}]}}]}}"#,
        "at the same time:"
    )]
    #[case::damage_dealt_in_turn(
        r#"{"Spell":{"effects":[{"DealDamage":{"to":"You","amount":1}},{"DealDamage":{"to":"Opponents","amount":1}}]}}"#,
        "deal 1 damage to you"
    )]
    #[case::all_choose_first(
        r#"{"Spell":{"effects":[{"RepeatEach":{"over":"EachPlayer","as":"p","effects":[{"Choose":{"who":{"Bound":"p"},"from":{"Each":[{"Type":"Creature"}]},"as":"pick"}},{"Destroy":{"what":{"Bound":"pick"}}}]}}]}}"#,
        "for each player (all choose first, then all of it happens at once):"
    )]
    #[case::one_after_another(
        r#"{"Spell":{"effects":[{"RepeatEach":{"over":"EachPlayer","as":"p","effects":[{"CastFromZone":{"who":{"Bound":"p"},"what":"This","free":true}}]}}]}}"#,
        "for each player (one after another: each finishes before the next begins):"
    )]
    #[case::one_deed_for_each_thing(
        r#"{"Spell":{"effects":[{"RepeatEach":{"over":{"Each":[{"Type":"Creature"}]},"as":"c","effects":[{"DealDamage":{"to":{"Bound":"c"},"amount":1}}]}}]}}"#,
        "for each creature (all choose first, then all of it happens at once):"
    )]
    #[case::things_have_no_turn(
        r#"{"Spell":{"effects":[{"RepeatEach":{"over":{"Each":[{"Type":"Creature"}]},"as":"c","effects":[{"DealDamage":{"to":{"Bound":"c"},"amount":1}},{"Draw":{}}]}}]}}"#,
        "for each creature:"
    )]
    fn a_sheet_says_what_happens_at_the_same_time(#[case] json: &str, #[case] first: &str) {
        assert_eq!(shown(json)[0], first);
    }

    #[test]
    fn a_condition_checked_only_as_it_triggers_says_so() {
        let steps = shown(
            r#"{"Triggered":{"when":{"DealsDamage":{"source":[]}},"if":{"AtTrigger":{"Compare":{"left":"Triggering","op":"Eq","right":1}}},"effects":[{"Draw":{}}]}}"#,
        );
        assert!(
            steps[1].contains("checked as it triggers only"),
            "{steps:?}"
        );
        assert!(!steps[1].contains("at trigger ("), "{steps:?}");
    }

    #[test]
    fn a_plain_cast_permission_adds_no_terms() {
        let steps = shown(
            r#"{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Creature"}],"from":"Graveyard"}}}}"#,
        );
        for word in ["costs", "flash", "once", "spending", "while", "only"] {
            assert!(!steps[0].contains(word), "{steps:?}");
        }
    }

    #[test]
    fn every_kind_of_ability_has_a_label_and_steps() {
        for json in [
            r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#,
            r#"{"Rule":{"rule":{"CantGainLife":"Opponents"}}}"#,
            r#"{"Replacement":{"when":{"Draw":{"who":"You"}},"by":"Prevent"}}"#,
            r#"{"CostModifier":{"applies_to":[{"Type":"Creature"}],"change":"Reduce","mana":"{1}"}}"#,
            r#"{"AdditionalCost":{"cost":[{"PayLife":2}],"required":true}}"#,
            r#"{"FreeCast":{}}"#,
            r#"{"AltCast":{"way":"Surge","cost":[{"Mana":"{1}{R}"}]}}"#,
            r#"{"CastOnly":{"condition":"YourTurn"}}"#,
        ] {
            let parsed: Ability = serde_json::from_str(json).unwrap();
            assert!(!label(&parsed).is_empty(), "{json}");
            let steps = ability(&parsed);
            assert!(
                !steps.is_empty() && steps.iter().all(|step| !step.text.trim().is_empty()),
                "{json}"
            );
        }
    }
}
