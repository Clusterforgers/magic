//! Goal: a condition inside an effect reads back as printed whatever the steps it governs: a step replaced on a condition ("..., counter that spell instead"), two opposite or equal conditions said as one, a count of a group as "you control", "If you can't" after a step you take, "If the player can't" after another player's (and "they" for that player in the step after it), "excess damage was dealt this way" and the kind of what a step took "this way"; a condition on another count, a step that takes more than one, another player or the other side of a comparison never does.
use rstest::rstest;

use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn cp2_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

/// A spell with a target and the steps.
fn spell(target: &str, effects: &str) -> String {
    format!(r#"{{"Spell":{{"targets":[{{"what":{{"Object":{target}}}}}],"effects":{effects}}}}}"#)
}

/// A trigger at the beginning of the upkeep of `whose`, with the steps.
fn upkeep(whose: &str, effects: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"StepBegins":{{"step":"Upkeep","whose":"{whose}"}}}},"effects":{effects}}}}}"#
    )
}

/// One step under a condition, with an `otherwise` when given.
fn branch(condition: &str, then: &str, otherwise: Option<&str>) -> String {
    otherwise.map_or_else(
        || format!(r#"{{"If":{{"condition":{condition},"then":[{then}]}}}}"#),
        |otherwise| {
            format!(
                r#"{{"If":{{"condition":{condition},"then":[{then}],"otherwise":[{otherwise}]}}}}"#
            )
        },
    )
}

const SPELL: &str = r#"["Spell"]"#;
const NONCREATURE_SPELL: &str = r#"["Spell",{"Not":{"Type":"Creature"}}]"#;
const CREATURE_OR_WALKER: &str =
    r#"[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]},{"Not":{"ControlledBy":"You"}}]"#;
const CREATURE: &str = r#"[{"Type":"Creature"}]"#;

const COUNTER: &str = r#"{"Counter":{"what":{"Target":0}}}"#;
const COUNTER_UNLESS_1: &str = r#"{"Pay":{"who":{"ControllerOf":{"Target":0}},"cost":"{1}","unpaid":[{"Counter":{"what":{"Target":0}}}]}}"#;
const COUNTER_UNLESS_4: &str = r#"{"Pay":{"who":{"ControllerOf":{"Target":0}},"cost":"{4}","unpaid":[{"Counter":{"what":{"Target":0}}}]}}"#;
const TO_HAND: &str = r#"{"Move":{"what":{"Target":0},"to":"Hand"}}"#;
const TO_BOTTOM: &str = r#"{"Move":{"what":{"Target":0},"to":{"Library":{"place":"Bottom"}}}}"#;

/// "you control a creature with power 4 or greater" as a translator counts it: the objects of the group.
const FEROCIOUS: &str = r#"{"CountOf":{"subject":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},{"Compare":{"stat":"Power","op":"Ge","to":4}}]},"selector":[],"op":"Ge","right":1}}"#;
const FLYER: &str = r#"{"CountOf":{"subject":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},{"HasKeyword":"Flying"}]},"selector":[],"op":"Ge","right":1}}"#;
const NOT_KICKED: &str = r#"{"Compare":{"left":"Kicks","op":"Eq","right":0}}"#;
const KICKED_TWICE: &str = r#"{"Compare":{"left":"Kicks","op":"Ge","right":2}}"#;

/// A count of what the step bound as `sacrificed` (or another name) compared to a number.
fn moved(name: &str, op: &str, right: i64) -> String {
    format!(r#"{{"Compare":{{"left":{{"Bound":"{name}~moved"}},"op":"{op}","right":{right}}}}}"#)
}

/// One or more of the objects the step bound as `name` have the qualities (or `op` and `right` otherwise).
fn named(name: &str, selector: &str, op: &str, right: i64) -> String {
    format!(
        r#"{{"CountOf":{{"subject":{{"Bound":"{name}"}},"selector":{selector},"op":"{op}","right":{right}}}}}"#
    )
}

const ANY_PERMANENT: &str = r#"[{"AnyOf":[{"Type":"Artifact"},{"Type":"Battle"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"},{"Type":"Planeswalker"}]}]"#;
const INSTANT_OR_SORCERY: &str = r#"[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}]"#;

#[rstest]
#[case::stubborn_denial(
    spell(NONCREATURE_SPELL, &format!("[{}]", branch(FEROCIOUS, COUNTER, Some(COUNTER_UNLESS_1)))),
    "Counter target noncreature spell unless its controller pays {1}. If you control a creature with power 4 or greater, counter that spell instead.",
    true
)]
#[case::lofty_denial(
    spell(SPELL, &format!("[{}]", branch(FLYER, COUNTER_UNLESS_4, Some(COUNTER_UNLESS_1)))),
    "Counter target spell unless its controller pays {1}. If you control a creature with flying, counter that spell unless its controller pays {4} instead.",
    true
)]
// With no step to replace, nothing is "instead".
#[case::nothing_replaced(
    spell(NONCREATURE_SPELL, &format!("[{}]", branch(FEROCIOUS, COUNTER, None))),
    "Counter target noncreature spell unless its controller pays {1}. If you control a creature with power 4 or greater, counter that spell instead.",
    false
)]
#[case::ronas_vortex(
    spell(CREATURE_OR_WALKER, &format!("[{},{}]", branch(NOT_KICKED, TO_HAND, None), branch(r#""Kicked""#, TO_BOTTOM, None))),
    "Return target creature or planeswalker you don't control to its owner's hand. If this spell was kicked, put that permanent on the bottom of its owner's library instead.",
    true
)]
#[case::kicked_first(
    spell(CREATURE_OR_WALKER, &format!("[{},{}]", branch(r#""Kicked""#, TO_BOTTOM, None), branch(NOT_KICKED, TO_HAND, None))),
    "Return target creature or planeswalker you don't control to its owner's hand. If this spell was kicked, put that permanent on the bottom of its owner's library instead.",
    true
)]
// Kicked twice is not the opposite of not kicked: both steps may be skipped.
#[case::not_opposite(
    spell(CREATURE_OR_WALKER, &format!("[{},{}]", branch(NOT_KICKED, TO_HAND, None), branch(KICKED_TWICE, TO_BOTTOM, None))),
    "Return target creature or planeswalker you don't control to its owner's hand. If this spell was kicked, put that permanent on the bottom of its owner's library instead.",
    false
)]
fn cp2_replaced_steps(#[case] json: String, #[case] clause: &str, #[case] reads: bool) {
    assert_eq!(cp2_written(&json, clause), reads, "{clause}");
}

const SACRIFICE_ARTIFACT: &str =
    r#"{"Sacrifice":{"filter":[{"Type":"Artifact"},"Other"],"as":"sacrificed"}}"#;
const SACRIFICE_TWO_ARTIFACTS: &str =
    r#"{"Sacrifice":{"filter":[{"Type":"Artifact"},"Other"],"count":2,"as":"sacrificed"}}"#;
const THEY_SACRIFICE: &str = r#"{"Sacrifice":{"who":"Triggering","filter":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}],"as":"sacrificed"}}"#;
const TAP_THIS: &str = r#"{"Tap":{"what":"This"}}"#;
const LOSE_4: &str = r#"{"LoseLife":{"amount":4}}"#;
const THEY_LOSE_5: &str = r#"{"LoseLife":{"who":"Triggering","amount":5}}"#;
/// Self-Inflicted Wound: the target opponent sacrifices, and loses life if they did.
const WOUND: &str = r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Sacrifice":{"who":{"Target":0},"filter":[{"Type":"Creature"},{"AnyOf":[{"Color":"White"},{"Color":"Green"}]}],"as":"sacrificed"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"sacrificed"},"selector":[],"op":"Ge","right":1}},"then":[{"LoseLife":{"who":{"Target":0},"amount":2}}]}}]}}"#;
const MILL: &str = r#"{"Mill":{"as":"milled"}}"#;
const TRANSFORM: &str = r#"{"Transform":{"what":"This"}}"#;

#[rstest]
#[case::rust_elemental(
    upkeep("You", &format!("[{SACRIFICE_ARTIFACT},{},{}]", branch(&moved("sacrificed", "Lt", 1), TAP_THIS, None), branch(&moved("sacrificed", "Lt", 1), LOSE_4, None))),
    "At the beginning of your upkeep, sacrifice another artifact. If you can't, tap this creature and you lose 4 life.",
    true
)]
// After a step you must take, "If you don't" is a refusal the step does not allow.
#[case::not_refused(
    upkeep("You", &format!("[{SACRIFICE_ARTIFACT},{},{}]", branch(&moved("sacrificed", "Lt", 1), TAP_THIS, None), branch(&moved("sacrificed", "Lt", 1), LOSE_4, None))),
    "At the beginning of your upkeep, sacrifice another artifact. If you don't, tap this creature and you lose 4 life.",
    false
)]
// Two artifacts not sacrificed is not none sacrificed.
#[case::two_artifacts(
    upkeep("You", &format!("[{SACRIFICE_TWO_ARTIFACTS},{},{}]", branch(&moved("sacrificed", "Lt", 1), TAP_THIS, None), branch(&moved("sacrificed", "Lt", 1), LOSE_4, None))),
    "At the beginning of your upkeep, sacrifice two other artifacts. If you can't, tap this creature and you lose 4 life.",
    false
)]
#[case::cruel_reality(
    upkeep("AttachedPlayer", &format!("[{THEY_SACRIFICE},{}]", branch(&moved("sacrificed", "Eq", 0), THEY_LOSE_5, None))),
    "At the beginning of enchanted player's upkeep, that player sacrifices a creature or planeswalker. If the player can't, that player loses 5 life.",
    true
)]
#[case::they_do(
    upkeep("AttachedPlayer", &format!("[{THEY_SACRIFICE},{}]", branch(&moved("sacrificed", "Ge", 1), THEY_LOSE_5, None))),
    "At the beginning of enchanted player's upkeep, that player sacrifices a creature or planeswalker. If they do, that player loses 5 life.",
    true
)]
// "can't" is none sacrificed, never one.
#[case::they_did_not_fail(
    upkeep("AttachedPlayer", &format!("[{THEY_SACRIFICE},{}]", branch(&moved("sacrificed", "Ge", 1), THEY_LOSE_5, None))),
    "At the beginning of enchanted player's upkeep, that player sacrifices a creature or planeswalker. If the player can't, that player loses 5 life.",
    false
)]
#[case::cruel_reality_they(
    upkeep("AttachedPlayer", &format!("[{THEY_SACRIFICE},{}]", branch(&moved("sacrificed", "Eq", 0), THEY_LOSE_5, None))),
    "At the beginning of enchanted player's upkeep, that player sacrifices a creature or planeswalker. If the player can't, they lose 5 life.",
    true
)]
#[case::they_do_they(
    upkeep("AttachedPlayer", &format!("[{THEY_SACRIFICE},{}]", branch(&moved("sacrificed", "Ge", 1), THEY_LOSE_5, None))),
    "At the beginning of enchanted player's upkeep, that player sacrifices a creature or planeswalker. If they do, they lose 5 life.",
    true
)]
#[case::they_did_not_fail_they(
    upkeep("AttachedPlayer", &format!("[{THEY_SACRIFICE},{}]", branch(&moved("sacrificed", "Ge", 1), THEY_LOSE_5, None))),
    "At the beginning of enchanted player's upkeep, that player sacrifices a creature or planeswalker. If the player can't, they lose 5 life.",
    false
)]
#[case::self_inflicted_wound(
    WOUND.to_owned(),
    "Target opponent sacrifices a green or white creature. If that player does, they lose 2 life.",
    true
)]
// "they" after the condition is the player who sacrificed, never you.
#[case::you_lose(
    WOUND.replacen(r#"{"LoseLife":{"who":{"Target":0},"amount":2}}"#, r#"{"LoseLife":{"amount":2}}"#, 1),
    "Target opponent sacrifices a green or white creature. If that player does, they lose 2 life.",
    false
)]
#[case::aberrant_researcher(
    upkeep("You", &format!("[{MILL},{}]", branch(&named("milled", INSTANT_OR_SORCERY, "Ge", 1), TRANSFORM, None))),
    "At the beginning of your upkeep, mill a card. If an instant or sorcery card was milled this way, transform this creature.",
    true
)]
#[case::none_milled(
    upkeep("You", &format!("[{MILL},{}]", branch(&named("milled", INSTANT_OR_SORCERY, "Eq", 0), TRANSFORM, None))),
    "At the beginning of your upkeep, mill a card. If an instant or sorcery card was milled this way, transform this creature.",
    false
)]
fn cp2_steps_before(#[case] json: String, #[case] clause: &str, #[case] reads: bool) {
    assert_eq!(cp2_written(&json, clause), reads, "{clause}");
}

const RETURN_ONE: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Not":{"Subtype":"Faerie"}},{"Not":{"Type":"Land"}},{"ControlledBy":"You"}]},"bounds":{"min":0,"max":1}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand","as":"moved"}},CONDITION]}}"#;
const PUT_COUNTER: &str = r#"{"PutCounters":{"on":"This","counter":"+1/+1"}}"#;

/// A damage step that keeps its excess, then a step under a comparison of the excess.
fn excess(op: &str, right: i64) -> String {
    spell(
        CREATURE,
        &format!(
            r#"[{{"DealDamage":{{"to":{{"Target":0}},"amount":6,"excess":{{"as":"excess"}}}}}},{}]"#,
            branch(
                &format!(
                    r#"{{"Compare":{{"left":{{"Bound":"excess"}},"op":"{op}","right":{right}}}}}"#
                ),
                r#"{"Draw":{}}"#,
                None
            )
        ),
    )
}

#[rstest]
#[case::nurturing_pixie(
    RETURN_ONE.replace("CONDITION", &branch(&named("moved", ANY_PERMANENT, "Ge", 1), PUT_COUNTER, None)),
    "When this creature enters, return up to one target non-Faerie, nonland permanent you control to its owner's hand. If a permanent was returned this way, put a +1/+1 counter on this creature.",
    true
)]
#[case::creature_returned(
    RETURN_ONE.replace("CONDITION", &branch(&named("moved", CREATURE, "Ge", 1), PUT_COUNTER, None)),
    "When this creature enters, return up to one target non-Faerie, nonland permanent you control to its owner's hand. If a creature was returned this way, put a +1/+1 counter on this creature.",
    true
)]
// A creature is not every permanent.
#[case::creature_not_permanent(
    RETURN_ONE.replace("CONDITION", &branch(&named("moved", CREATURE, "Ge", 1), PUT_COUNTER, None)),
    "When this creature enters, return up to one target non-Faerie, nonland permanent you control to its owner's hand. If a permanent was returned this way, put a +1/+1 counter on this creature.",
    false
)]
#[case::excess(
    excess("Ge", 1),
    "~ deals 6 damage to target creature. If excess damage was dealt this way, draw a card.",
    true
)]
#[case::excess_to_creature(
    excess("Gt", 0),
    "~ deals 6 damage to target creature. If excess damage was dealt to that creature this way, draw a card.",
    true
)]
#[case::no_excess(
    excess("Eq", 0),
    "~ deals 6 damage to target creature. If excess damage was dealt this way, draw a card.",
    false
)]
fn cp2_this_way(#[case] json: String, #[case] clause: &str, #[case] reads: bool) {
    assert_eq!(cp2_written(&json, clause), reads, "{clause}");
}

/// A trigger on entering that returns up to `most` other target creatures you control, then a step under `condition`.
fn bounce(most: u32, condition: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":["This"],"to":"Battlefield"}}}},"targets":[{{"what":{{"Object":[{{"Type":"Creature"}},"Other",{{"ControlledBy":"You"}}]}},"bounds":{{"min":0,"max":{most}}}}}],"effects":[{{"Move":{{"what":{{"Target":0}},"to":"Hand","as":"moved"}}}},{}]}}}}"#,
        branch(condition, r#"{"Draw":{}}"#, None)
    )
}

/// A trigger at your upkeep that destroys ~ unless you pay, then deals damage to you if it was destroyed.
fn unless_paid(condition: &str) -> String {
    upkeep(
        "You",
        &format!(
            r#"[{{"Pay":{{"cost":"{{3}}{{B}}{{B}}{{B}}","unpaid":[{{"Destroy":{{"what":"This","as":"destroyed"}}}}]}}}},{}]"#,
            branch(condition, r#"{"DealDamage":{"to":"You","amount":7}}"#, None)
        ),
    )
}

#[rstest]
#[case::token(1, r#"["Token"]"#, "Ge", "If it was a token, draw a card.", true)]
#[case::soldier(
    1,
    r#"[{"Subtype":"Soldier"}]"#,
    "Ge",
    "If it was a Soldier, draw a card.",
    true
)]
#[case::soldier_card(
    1,
    r#"[{"Subtype":"Soldier"},{"Is":{"Bound":"moved"}}]"#,
    "Eq",
    "If that card is a Soldier card, draw a card.",
    true
)]
#[case::controlled(
    1,
    r#"[{"ControlledBy":"You"}]"#,
    "Ge",
    "If you controlled it, draw a card.",
    true
)]
// Two creatures returned are not "it".
#[case::two_returned(2, r#"["Token"]"#, "Ge", "If it was a token, draw a card.", false)]
fn cp2_one_object(
    #[case] most: u32,
    #[case] selector: &str,
    #[case] op: &str,
    #[case] rest: &str,
    #[case] reads: bool,
) {
    let returned = if most == 1 {
        "up to one other target creature"
    } else {
        "up to two other target creatures"
    };
    let hand = if most == 1 {
        "its owner's hand"
    } else {
        "their owners' hands"
    };
    let clause =
        format!("When this creature enters, return {returned} you control to {hand}. {rest}");
    let json = bounce(most, &named("moved", selector, op, 1));
    assert_eq!(cp2_written(&json, &clause), reads, "{clause}");
}

#[rstest]
#[case::destroyed(
    unless_paid(&named("destroyed", "[]", "Ge", 1)),
    "At the beginning of your upkeep, destroy this creature unless you pay {3}{B}{B}{B}. If this creature is destroyed this way, this creature deals 7 damage to you.",
    true
)]
// After a payment, "you do" is the payment.
#[case::not_you_do(
    unless_paid(&named("destroyed", "[]", "Ge", 1)),
    "At the beginning of your upkeep, destroy this creature unless you pay {3}{B}{B}{B}. If you do, this creature deals 7 damage to you.",
    false
)]
#[case::not_when_you_do(
    unless_paid(&named("destroyed", "[]", "Ge", 1)),
    "At the beginning of your upkeep, destroy this creature unless you pay {3}{B}{B}{B}. When you do, this creature deals 7 damage to you.",
    false
)]
fn cp2_destroyed_this_way(#[case] json: String, #[case] clause: &str, #[case] reads: bool) {
    assert_eq!(cp2_written(&json, clause), reads, "{clause}");
}

const CREATURE_OR_PLANESWALKER: &str =
    r#"[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}]"#;
const ATTACKED: &str =
    r#"{"Compare":{"left":{"Tallied":{"who":"You","what":"Attackers"}},"op":"Ge","right":1}}"#;
const NOT_ATTACKED: &str =
    r#"{"Compare":{"left":{"Tallied":{"who":"You","what":"Attackers"}},"op":"Eq","right":0}}"#;

/// Damage to the target, `amount` of it.
fn damage(amount: u32) -> String {
    format!(r#"{{"DealDamage":{{"to":{{"Target":0}},"amount":{amount}}}}}"#)
}

#[rstest]
#[case::voltage_surge(
    spell(CREATURE_OR_PLANESWALKER, &format!("[{}]", branch(r#""AdditionalCostPaid""#, &damage(4), Some(&damage(2))))),
    "~ deals 2 damage to target creature or planeswalker. If this spell's additional cost was paid, ~ deals 4 damage instead.",
    true
)]
#[case::firecannon_blast(
    spell(CREATURE, &format!("[{},{}]", branch(NOT_ATTACKED, &damage(3), None), branch(ATTACKED, &damage(6), None))),
    "~ deals 3 damage to target creature. ~ deals 6 damage instead if you attacked this turn.",
    true
)]
// Damage to another recipient is another step, not another amount.
#[case::other_recipient(
    spell(CREATURE_OR_PLANESWALKER, &format!("[{}]", branch(r#""AdditionalCostPaid""#, &damage(4), Some(r#"{"DealDamage":{"to":"You","amount":2}}"#)))),
    "~ deals 2 damage to target creature or planeswalker. If this spell's additional cost was paid, ~ deals 4 damage instead.",
    false
)]
fn cp2_amount_instead(#[case] json: String, #[case] clause: &str, #[case] reads: bool) {
    assert_eq!(cp2_written(&json, clause), reads, "{clause}");
}

/// A trigger at your upkeep that chooses at least `min` and at most one creature card in your hand, puts it onto the
/// battlefield, and draws a card when none was put.
fn put_chosen(min: u32) -> String {
    upkeep(
        "You",
        &format!(
            r#"[{{"Choose":{{"from":{{"Each":[{{"Type":"Creature"}},{{"In":"Hand"}},{{"OwnedBy":"You"}}]}},"count":{{"min":{min},"max":1}},"as":"picked"}}}},{{"Move":{{"what":{{"Bound":"picked"}},"to":{{"Battlefield":{{}}}},"as":"moved"}}}},{}]"#,
            branch(&named("moved", "[]", "Eq", 0), r#"{"Draw":{}}"#, None)
        ),
    )
}

#[rstest]
#[case::chosen_up_to_one(
    put_chosen(0),
    "At the beginning of your upkeep, you may put a creature card from your hand onto the battlefield. If you don't, draw a card.",
    true
)]
// A card that must be chosen is not refused.
#[case::chosen_one(
    put_chosen(1),
    "At the beginning of your upkeep, put a creature card from your hand onto the battlefield. If you don't, draw a card.",
    false
)]
fn cp2_refused_choice(#[case] json: String, #[case] clause: &str, #[case] reads: bool) {
    assert_eq!(cp2_written(&json, clause), reads, "{clause}");
}
