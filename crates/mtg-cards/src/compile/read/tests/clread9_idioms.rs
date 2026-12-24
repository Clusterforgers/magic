//! Goal: idioms several cards share are written as printed (a life total that becomes a number, life totals exchanged, the
//! Ring that tempts you, a card put from your hand tapped and attacking, a state that triggers, facts of the turn and of
//! the board as conditions in every place, one number for two steps, a card of a graveyard or hand, spells that target what
//! you control, a creature that can't be blocked while something holds,
//! what becomes the target of a kind of spell or ability, a
//! search for any number of cards, every card of a chosen name exiled), and a near miss of each (another player, number, zone, group, comparison or defender) is never written so.
use super::*;

/// The count of a search that may find every land card of your library.
const ALL_LANDS: &str =
    r#"{"min":0,"max":{"Count":[{"Type":"Land"},{"OwnedBy":"You"},{"In":"Library"}]}}"#;

/// The wordings of the ability of the JSON.
fn wordings(json: &str) -> Vec<String> {
    written_variants(&serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}")))
}

/// Whether the ability is written as the text.
fn says(json: &str, text: &str) -> bool {
    wordings(json).iter().any(|written| written == text)
}

/// Checks that the ability is written as the text exactly when it should be.
fn check(json: &str, text: &str, said: bool) {
    assert_eq!(says(json, text), said, "{text}\n{:#?}", wordings(json));
}

#[rstest]
#[case::a_target(
    r#""targets":[{"what":"Player"}],"#,
    r#""who":{"Target":0},"amount":10"#,
    "Target player's life total becomes 10.",
    true
)]
#[case::another_number(
    r#""targets":[{"what":"Player"}],"#,
    r#""who":{"Target":0},"amount":20"#,
    "Target player's life total becomes 10.",
    false
)]
#[case::an_opponent(
    r#""targets":[{"what":"Opponent"}],"#,
    r#""who":{"Target":0},"amount":10"#,
    "Target player's life total becomes 10.",
    false
)]
#[case::yours("", r#""amount":15"#, "Your life total becomes 15.", true)]
#[case::the_lowest(
    "",
    r#""who":"EachPlayer","amount":{"LowestLife":"EachPlayer"}"#,
    "Each player's life total becomes the lowest life total among all players.",
    true
)]
#[case::the_highest(
    "",
    r#""who":"EachPlayer","amount":{"HighestLife":"EachPlayer"}"#,
    "Each player's life total becomes the lowest life total among all players.",
    false
)]
#[case::the_lowest_of_opponents(
    "",
    r#""who":"EachPlayer","amount":{"LowestLife":"Opponents"}"#,
    "Each player's life total becomes the lowest life total among all players.",
    false
)]
#[case::each_opponent(
    "",
    r#""who":"Opponents","amount":{"LowestLife":"EachPlayer"}"#,
    "Each player's life total becomes the lowest life total among all players.",
    false
)]
#[case::the_start(
    "",
    r#""amount":{"StartingLife":"You"}"#,
    "Your life total becomes equal to your starting life total.",
    true
)]
#[case::counted(
    "",
    r#""amount":{"Count":[{"OwnedBy":"You"},{"In":"Library"}]}"#,
    "Count the number of cards in your library. Your life total becomes that number.",
    true
)]
#[case::counted_in_hand(
    "",
    r#""amount":{"Count":[{"OwnedBy":"You"},{"In":"Hand"}]}"#,
    "Count the number of cards in your library. Your life total becomes that number.",
    false
)]
fn a_life_total_becomes_a_number(
    #[case] targets: &str,
    #[case] step: &str,
    #[case] text: &str,
    #[case] said: bool,
) {
    let set = format!(r#"{{"Spell":{{{targets}"effects":[{{"SetLife":{{{step}}}}}]}}}}"#);
    check(&set, text, said);
    check(&set.replace("SetLife", "LoseLife"), text, false);
    check(&set.replace("SetLife", "GainLife"), text, false);
}

#[rstest]
#[case::their_own("EachPlayer", "ControlledBy", true)]
#[case::of_opponents("Opponents", "ControlledBy", false)]
#[case::owned("EachPlayer", "OwnedBy", false)]
fn each_life_total_becomes_a_count_of_that_player(
    #[case] over: &str,
    #[case] whose: &str,
    #[case] said: bool,
) {
    let json = format!(
        r#"{{"Spell":{{"effects":[{{"RepeatEach":{{"over":"{over}","as":"each","effects":[{{"SetLife":{{"who":{{"Bound":"each"}},"amount":{{"Count":[{{"Type":"Creature"}},{{"{whose}":{{"Bound":"each"}}}}]}}}}}}]}}}}]}}}}"#
    );
    let text = "Each player's life total becomes the number of creatures they control.";
    check(&json, text, said);
}

const TWO_PLAYERS: &str =
    r#"[{"what":"Player"},{"what":{"Another":{"what":"Player","earlier":[0]}}}]"#;

#[rstest]
#[case::with_you(
    r#"[{"what":"Opponent"}]"#,
    r#""with":{"Target":0}"#,
    "Exchange life totals with target opponent.",
    true
)]
#[case::with_any_player(
    r#"[{"what":"Player"}]"#,
    r#""with":{"Target":0}"#,
    "Exchange life totals with target opponent.",
    false
)]
#[case::two_players(
    TWO_PLAYERS,
    r#""who":{"Target":0},"with":{"Target":1}"#,
    "Two target players exchange life totals.",
    true
)]
#[case::you_and_one_of_two(
    TWO_PLAYERS,
    r#""with":{"Target":1}"#,
    "Two target players exchange life totals.",
    false
)]
#[case::the_same_twice(
    r#"[{"what":"Player"},{"what":"Player"}]"#,
    r#""who":{"Target":0},"with":{"Target":1}"#,
    "Two target players exchange life totals.",
    false
)]
fn life_totals_are_exchanged(
    #[case] targets: &str,
    #[case] step: &str,
    #[case] text: &str,
    #[case] said: bool,
) {
    let json =
        format!(r#"{{"Spell":{{"targets":{targets},"effects":[{{"ExchangeLife":{{{step}}}}}]}}}}"#);
    check(&json, text, said);
    let may = json.replace(r#""effects":["#, r#""effects":[{"May":{"effects":["#);
    let may = format!("{}]}}}}]}}}}", may.strip_suffix("]}}").unwrap());
    let offered = if text.starts_with("Two") {
        "You may have two target players exchange life totals."
    } else {
        "You may exchange life totals with target opponent."
    };
    check(&may, offered, said);
}

const RING: &str = "Whenever the Ring tempts you, draw a card.";
const OTHER_BEARER: &str = "Whenever the Ring tempts you, if you chose a creature other than ~ as your Ring-bearer, draw a card.";

#[rstest]
#[case::you(r#"{"RingTempts":{"who":"You"}}"#, RING, true)]
#[case::an_opponent(r#"{"RingTempts":{"who":"Opponents"}}"#, RING, false)]
#[case::with_a_bearer(
    r#"{"RingTempts":{"who":"You","bearer":[{"Type":"Creature"},{"ControlledBy":"You"},"Other"]}}"#,
    RING,
    false
)]
#[case::another_bearer(
    r#"{"RingTempts":{"who":"You","bearer":[{"Type":"Creature"},{"ControlledBy":"You"},"Other"]}}"#,
    OTHER_BEARER,
    true
)]
#[case::this_bearer(
    r#"{"RingTempts":{"who":"You","bearer":["This"]}}"#,
    OTHER_BEARER,
    false
)]
#[case::any_bearer(r#"{"RingTempts":{"who":"You"}}"#, OTHER_BEARER, false)]
fn the_ring_tempts(#[case] when: &str, #[case] text: &str, #[case] said: bool) {
    let json = format!(r#"{{"Triggered":{{"when":{when},"effects":[{{"Draw":{{}}}}]}}}}"#);
    check(&json, text, said);
}

const KINDS: &str = "Whenever the Ring tempts you, put your choice of a counter from among flying, haste, and reach on ~.";

/// A choice of one of two lists of steps.
fn either(first: &str, second: &str) -> String {
    format!(r#"{{"Either":{{"first":[{first}],"second":[{second}]}}}}"#)
}

/// A counter of the kind put on the thing.
fn counter(kind: &str, on: &str) -> String {
    format!(r#"{{"PutCounters":{{"on":{on},"counter":{{"Other":"{kind}"}}}}}}"#)
}

#[rstest]
#[case::three_kinds("\"This\"", "\"This\"", true)]
#[case::one_on_another("\"This\"", r#""Triggering""#, false)]
fn a_choice_among_counters_names_the_kinds(
    #[case] on: &str,
    #[case] last: &str,
    #[case] said: bool,
) {
    let two = either(&counter("haste", on), &counter("reach", last));
    let steps = either(&counter("flying", on), &two);
    let json = format!(
        r#"{{"Triggered":{{"when":{{"RingTempts":{{"who":"You"}}}},"effects":[{steps}]}}}}"#
    );
    check(&json, KINDS, said);
}

/// An attack trigger that puts a Soldier from your hand onto the battlefield, then the rest of the steps.
fn put(tapped: bool, rest: &str) -> String {
    let to = if tapped { r#"{"tapped":true}"# } else { "{}" };
    format!(
        r#"{{"Triggered":{{"when":{{"Attacks":{{"what":["This"]}}}},"effects":[{{"Choose":{{"from":{{"Each":[{{"Type":"Creature"}},{{"Subtype":"Soldier"}},{{"OwnedBy":"You"}},{{"In":"Hand"}}]}},"count":{{"min":0,"max":1}},"as":"picked"}}}},{{"Move":{{"what":{{"Bound":"picked"}},"to":{{"Battlefield":{to}}},"as":"moved"}}}}{rest}]}}}}"#
    )
}

#[rstest]
#[case::joins(true, r#",{"JoinAttack":{"what":{"Bound":"moved"}}}"#, true)]
#[case::by_its_first_name(true, r#",{"JoinAttack":{"what":{"Bound":"picked"}}}"#, true)]
#[case::stays_back(true, "", false)]
#[case::untapped(false, r#",{"JoinAttack":{"what":{"Bound":"moved"}}}"#, false)]
#[case::another_joins(true, r#",{"JoinAttack":{"what":"This"}}"#, false)]
#[case::one_defender(
    true,
    r#",{"JoinAttack":{"what":{"Bound":"moved"},"against":"Defending"}}"#,
    false
)]
fn a_card_enters_tapped_and_attacking(
    #[case] tapped: bool,
    #[case] rest: &str,
    #[case] said: bool,
) {
    let text = "Whenever ~ attacks, you may put a Soldier creature card from your hand onto the battlefield tapped and attacking.";
    check(&put(tapped, rest), text, said);
}

#[rstest]
#[case::four("Ge", 4, "This", true)]
#[case::five("Ge", 5, "This", false)]
#[case::at_most("Le", 4, "This", false)]
#[case::on_another("Ge", 4, "Other", false)]
fn a_state_triggers(#[case] op: &str, #[case] to: u32, #[case] what: &str, #[case] said: bool) {
    let json = format!(
        r#"{{"Triggered":{{"when":{{"State":{{"condition":{{"Compare":{{"left":{{"Count":["{what}",{{"CounterCount":{{"kind":{{"Other":"page"}},"op":"{op}","to":{to}}}}}]}},"op":"Ge","right":1}}}}}}}},"effects":[{{"Exile":{{"what":"This"}}}}]}}}}"#
    );
    let text = "When there are four or more page counters on ~, exile it.";
    check(&json, text, said);
}

/// The left side of a comparison with the total of a stat of a group of creatures.
fn total(more: &str, stat: &str) -> String {
    format!(r#"{{"Total":{{"of":[{{"Type":"Creature"}}{more}],"stat":"{stat}"}}}}"#)
}

const DRAWN: &str = r#"{"Tallied":{"who":"You","what":"Drawn"}}"#;
const THEY_DREW: &str = r#"{"Tallied":{"who":"Opponents","what":"Drawn"}}"#;
const SACRIFICED: &str = r#"{"Tallied":{"who":"You","what":"Sacrificed"}}"#;
const THEY_CAST: &str = r#"{"Tallied":{"who":"Opponents","what":"SpellsCast"}}"#;
const LANDS_IN_HAND: &str = r#"{"Count":[{"Type":"Land"},{"OwnedBy":"You"},{"In":"Hand"}]}"#;
const LANDS_ANYWHERE: &str = r#"{"Count":[{"Type":"Land"},{"OwnedBy":"You"}]}"#;
const KIN: &str =
    r#"{"MostCommon":{"of":[{"Type":"Creature"},{"ControlledBy":"You"}],"stat":"CreatureType"}}"#;
const THEIR_KIN: &str = r#"{"MostCommon":{"of":[{"Type":"Creature"},{"ControlledBy":"Opponents"}],"stat":"CreatureType"}}"#;

/// Checks the condition as that of a discount, a trigger, a static ability, an activated ability and a step.
fn everywhere(left: &str, op: &str, right: u32, fact: &str, said: bool) {
    let asked = format!(r#"{{"Compare":{{"left":{left},"op":"{op}","right":{right}}}}}"#);
    let draw = r#""effects":[{"Draw":{}}]"#;
    let places = [
        (
            format!(
                r#"{{"CostModifier":{{"applies_to":["This"],"change":"Reduce","mana":"{{2}}","condition":{asked}}}}}"#
            ),
            format!("~ costs {{2}} less to cast if {fact}."),
        ),
        (
            format!(
                r#"{{"Triggered":{{"when":{{"Attacks":{{"what":["This"]}}}},"if":{asked},{draw}}}}}"#
            ),
            format!("Whenever ~ attacks, if {fact}, draw a card."),
        ),
        (
            format!(
                r#"{{"Static":{{"affected":"This","mods":["CantBeBlocked"],"condition":{asked}}}}}"#
            ),
            format!("~ can't be blocked as long as {fact}."),
        ),
        (
            format!(r#"{{"Activated":{{"cost":["Tap"],"condition":{asked},{draw}}}}}"#),
            format!("{{T}}: Draw a card. Activate only if {fact}."),
        ),
        (
            format!(
                r#"{{"Spell":{{"effects":[{{"GainLife":{{"amount":2}}}},{{"If":{{"condition":{asked},"then":[{{"Draw":{{}}}}]}}}}]}}}}"#
            ),
            format!("You gain 2 life. Then if {fact}, draw a card."),
        ),
    ];
    for (json, text) in places {
        check(&json, &text, said);
    }
}

#[rstest]
#[case::drew_two(DRAWN, "Ge", 2, "you've drawn two or more cards this turn", true)]
#[case::you_drew_two(DRAWN, "Ge", 2, "you drew two or more cards this turn", true)]
#[case::you_drew_three(DRAWN, "Ge", 3, "you drew two or more cards this turn", false)]
#[case::an_opponent_drew(
    THEY_DREW,
    "Ge",
    2,
    "an opponent drew two or more cards this turn",
    true
)]
#[case::not_an_opponent(DRAWN, "Ge", 2, "an opponent drew two or more cards this turn", false)]
#[case::drew_three(DRAWN, "Ge", 3, "you've drawn two or more cards this turn", false)]
#[case::drew_fewer(DRAWN, "Le", 2, "you've drawn two or more cards this turn", false)]
#[case::they_drew(THEY_DREW, "Ge", 2, "you've drawn two or more cards this turn", false)]
#[case::an_opponent_drew(
    THEY_DREW,
    "Ge",
    4,
    "an opponent has drawn four or more cards this turn",
    true
)]
#[case::sacrificed(SACRIFICED, "Ge", 1, "you've sacrificed a permanent this turn", true)]
#[case::sacrificed_two(
    SACRIFICED,
    "Ge",
    2,
    "you've sacrificed two or more permanents this turn",
    true
)]
#[case::sacrificed_one_of_two(
    SACRIFICED,
    "Ge",
    2,
    "you've sacrificed a permanent this turn",
    false
)]
#[case::they_cast(
    THEY_CAST,
    "Ge",
    2,
    "an opponent cast two or more spells this turn",
    true
)]
#[case::they_cast_none(
    THEY_CAST,
    "Eq",
    0,
    "an opponent cast two or more spells this turn",
    false
)]
#[case::no_lands(LANDS_IN_HAND, "Eq", 0, "there are no land cards in your hand", true)]
#[case::some_lands(LANDS_IN_HAND, "Ge", 1, "there are no land cards in your hand", false)]
#[case::no_lands_at_all(LANDS_ANYWHERE, "Eq", 0, "there are no land cards in your hand", false)]
#[case::kin(
    KIN,
    "Ge",
    2,
    "you control at least two creatures that share a creature type",
    true
)]
#[case::three_kin(
    KIN,
    "Ge",
    3,
    "you control three or more creatures that share a creature type",
    true
)]
#[case::their_kin(
    THEIR_KIN,
    "Ge",
    2,
    "you control at least two creatures that share a creature type",
    false
)]
#[case::toughness(&total(r#",{"ControlledBy":"You"}"#, "Toughness"), "Ge", 10, "creatures you control have total toughness 10 or greater", true)]
#[case::their_toughness(&total(r#",{"ControlledBy":"Opponents"}"#, "Toughness"), "Ge", 10, "creatures you control have total toughness 10 or greater", false)]
#[case::all_toughness(&total("", "Toughness"), "Ge", 10, "creatures you control have total toughness 10 or greater", false)]
#[case::mana_value(&total(r#",{"ControlledBy":"You"}"#, "ManaValue"), "Ge", 10, "creatures you control have total toughness 10 or greater", false)]
fn a_fact_is_a_condition_everywhere(
    #[case] left: &str,
    #[case] op: &str,
    #[case] right: u32,
    #[case] fact: &str,
    #[case] said: bool,
) {
    everywhere(left, op, right, fact, said);
}

#[rstest]
#[case::attackers(r#"["Attacking",{"Type":"Creature"}]"#, "Ge", "Power", true)]
#[case::everyone(r#"[{"Type":"Creature"}]"#, "Ge", "Power", false)]
#[case::toughness(r#"["Attacking",{"Type":"Creature"}]"#, "Ge", "Toughness", false)]
#[case::at_most(r#"["Attacking",{"Type":"Creature"}]"#, "Le", "Power", false)]
fn the_total_power_you_attacked_with(
    #[case] of: &str,
    #[case] op: &str,
    #[case] stat: &str,
    #[case] said: bool,
) {
    let json = format!(
        r#"{{"Triggered":{{"when":{{"Attacks":{{"what":["This"]}}}},"if":{{"AtTrigger":{{"Compare":{{"left":{{"Total":{{"of":{of},"stat":"{stat}"}}}},"op":"{op}","right":6}}}}}},"effects":[{{"Draw":{{}}}}]}}}}"#
    );
    let text = "Whenever ~ attacks, if you attacked with creatures with total power 6 or greater this combat, draw a card.";
    check(&json, text, said);
}

#[rstest]
#[case::went_second(0, 1, true)]
#[case::went_first(1, 0, false)]
#[case::twice_as_much(0, 2, false)]
fn the_discount_of_the_second_player(
    #[case] then: u32,
    #[case] otherwise: u32,
    #[case] said: bool,
) {
    let json = format!(
        r#"{{"CostModifier":{{"applies_to":["This"],"change":"Reduce","mana":"{{1}}","per":{{"When":{{"condition":{{"StartingPlayer":"You"}},"then":{then},"otherwise":{otherwise}}}}}}}}}"#
    );
    for text in [
        "~ costs {1} less to cast if you weren't the starting player.",
        "If you weren't the starting player, ~ costs {1} less to cast.",
    ] {
        check(&json, text, said);
    }
}

const SPEED: &str = r#"{"Speed":"You"}"#;
const HALF: &str =
    r#"{"Half":{"of":{"Count":[{"Type":"Artifact"},{"ControlledBy":"You"}]},"up":false}}"#;

#[rstest]
#[case::speed(SPEED, SPEED, "your speed", true)]
#[case::half(
    HALF,
    HALF,
    "half the number of artifacts you control, rounded down",
    true
)]
#[case::half_up(
    HALF,
    HALF,
    "half the number of artifacts you control, rounded up",
    false
)]
#[case::two_numbers(SPEED, "2", "your speed", false)]
#[case::the_other_way("2", SPEED, "your speed", false)]
fn one_number_for_two_steps(
    #[case] drawn: &str,
    #[case] lost: &str,
    #[case] words: &str,
    #[case] said: bool,
) {
    let json = format!(
        r#"{{"Triggered":{{"when":{{"StepBegins":{{"step":"End","whose":"You"}}}},"effects":[{{"Draw":{{"count":{drawn}}}}},{{"LoseLife":{{"amount":{lost}}}}}]}}}}"#
    );
    for you in ["", "you "] {
        let text = format!(
            "At the beginning of your end step, you draw X cards and {you}lose X life, where X is {words}."
        );
        check(&json, &text, said);
    }
}

const BOTH: &str = r#"{"AnyOf":[{"In":"Hand"},{"In":"Graveyard"}]}"#;

#[rstest]
#[case::both(BOTH, r#"{"Target":0}"#, true)]
#[case::the_hand(r#"{"In":"Hand"}"#, r#"{"Target":0}"#, false)]
#[case::the_library_too(
    r#"{"AnyOf":[{"In":"Hand"},{"In":"Graveyard"},{"In":"Library"}]}"#,
    r#"{"Target":0}"#,
    false
)]
#[case::your_own(BOTH, r#""You""#, false)]
fn a_card_of_a_graveyard_or_hand(#[case] zones: &str, #[case] owner: &str, #[case] said: bool) {
    let json = format!(
        r#"{{"Spell":{{"targets":[{{"what":"Opponent"}}],"effects":[{{"Reveal":{{"what":{{"Each":[{{"OwnedBy":{{"Target":0}}}},{{"In":"Hand"}}]}}}}}},{{"Choose":{{"from":{{"Each":[{{"Not":{{"Type":"Land"}}}},{zones},{{"OwnedBy":{owner}}}]}},"as":"picked"}}}},{{"Exile":{{"what":{{"Bound":"picked"}}}}}}]}}}}"#
    );
    let text = "Target opponent reveals their hand. You choose a nonland card from that player's graveyard or hand and exile it.";
    check(&json, text, said);
}

#[rstest]
#[case::either_kind(r#"{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]},{"ControlledBy":"You"},{"In":"Battlefield"}"#, "a creature or planeswalker you control", true)]
#[case::theirs(
    r#"{"Type":"Creature"},{"ControlledBy":"Opponents"},{"In":"Battlefield"}"#,
    "a creature you control",
    false
)]
#[case::commanders(
    r#""Commander",{"ControlledBy":"You"},{"In":"Battlefield"}"#,
    "one or more commanders you control",
    true
)]
#[case::creatures(
    r#"{"Type":"Creature"},{"ControlledBy":"You"},{"In":"Battlefield"}"#,
    "one or more commanders you control",
    false
)]
#[case::itself(r#""This""#, "~", true)]
fn spells_that_target(#[case] what: &str, #[case] phrase: &str, #[case] said: bool) {
    let json = format!(
        r#"{{"CostModifier":{{"applies_to":["Spell",{{"ControlledBy":"Opponents"}},{{"Targeting":[{what}]}}],"change":"Increase","mana":"{{2}}"}}}}"#
    );
    let text = format!("Spells your opponents cast that target {phrase} cost {{2}} more to cast.");
    check(&json, &text, said);
    check(&json, &text.replace("your opponents", "you"), false);
}

#[rstest]
#[case::alone(
    r#"{"Each":["This","Attacking"]}"#,
    r#"{"Compare":{"left":{"Count":["Other","Attacking"]},"op":"Eq","right":0}}"#,
    "~ can't be blocked as long as it's attacking alone.",
    true
)]
#[case::alone_of_this(
    r#""This""#,
    r#"{"Compare":{"left":{"Count":["Other","Attacking"]},"op":"Eq","right":0}}"#,
    "~ can't be blocked as long as it's attacking alone.",
    true
)]
#[case::alone_in_all(
    r#"{"Each":["This","Attacking"]}"#,
    r#"{"Compare":{"left":{"Count":["Attacking"]},"op":"Eq","right":1}}"#,
    "~ can't be blocked as long as it's attacking alone.",
    true
)]
#[case::enchanted_alone(
    r#"{"Each":[{"Type":"Creature"},{"Is":"Attached"},"Attacking"]}"#,
    r#"{"Compare":{"left":{"Count":["Attacking"]},"op":"Eq","right":1}}"#,
    "Enchanted creature can't be blocked as long as it's attacking alone.",
    true
)]
#[case::one_besides_the_aura(
    r#"{"Each":[{"Type":"Creature"},{"Is":"Attached"},"Attacking"]}"#,
    r#"{"Compare":{"left":{"Count":["Other","Attacking"]},"op":"Eq","right":0}}"#,
    "Enchanted creature can't be blocked as long as it's attacking alone.",
    false
)]
#[case::with_one_other(
    r#"{"Each":["This","Attacking"]}"#,
    r#"{"Compare":{"left":{"Count":["Other","Attacking"]},"op":"Eq","right":1}}"#,
    "~ can't be blocked as long as it's attacking alone.",
    false
)]
#[case::with_others(
    r#"{"Each":["This","Attacking"]}"#,
    r#"{"Compare":{"left":{"Count":["Other","Attacking"]},"op":"Ge","right":0}}"#,
    "~ can't be blocked as long as it's attacking alone.",
    false
)]
#[case::small(
    r#"{"Each":["This",{"Compare":{"stat":"Power","op":"Le","to":3}}]}"#,
    "",
    "~ can't be blocked as long as its power is 3 or less.",
    true
)]
#[case::small_equipped(
    r#"{"Each":[{"Type":"Creature"},{"Is":"Attached"},{"Compare":{"stat":"Power","op":"Le","to":3}}]}"#,
    "",
    "Equipped creature can't be blocked as long as its power is 3 or less.",
    true
)]
#[case::tough(
    r#"{"Each":["This",{"Compare":{"stat":"Toughness","op":"Le","to":3}}]}"#,
    "",
    "~ can't be blocked as long as its power is 3 or less.",
    false
)]
#[case::large(
    r#"{"Each":["This",{"Compare":{"stat":"Power","op":"Ge","to":3}}]}"#,
    "",
    "~ can't be blocked as long as its power is 3 or less.",
    false
)]
#[case::small_ones(
    r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},{"Compare":{"stat":"Power","op":"Le","to":3}}]}"#,
    "",
    "Creatures you control can't be blocked as long as its power is 3 or less.",
    false
)]
#[case::small_and_alone(
    r#"{"Each":["This",{"Compare":{"stat":"Power","op":"Le","to":3}}]}"#,
    r#"{"Compare":{"left":{"Count":["Attacking"]},"op":"Eq","right":1}}"#,
    "~ can't be blocked as long as its power is 3 or less.",
    false
)]
#[case::under_an_aura(
    r#"{"Each":["This",{"HasAttached":[{"Subtype":"Aura"}]}]}"#,
    "",
    "~ can't be blocked as long as it's enchanted.",
    true
)]
#[case::under_an_equipment(
    r#"{"Each":["This",{"HasAttached":[{"Subtype":"Equipment"}]}]}"#,
    "",
    "~ can't be blocked as long as it's enchanted.",
    false
)]
#[case::sacrificed(
    r#"{"Each":["This","Attacking"]}"#,
    r#"{"Compare":{"left":{"Tally":{"event":"Sacrificed","who":"You","filter":[{"Type":"Artifact"}]}},"op":"Ge","right":1}}"#,
    "~ can't be blocked as long as you've sacrificed an artifact this turn.",
    true
)]
#[case::sacrificed_by_others(
    r#"{"Each":["This","Attacking"]}"#,
    r#"{"Compare":{"left":{"Tally":{"event":"Sacrificed","who":"Opponents","filter":[{"Type":"Artifact"}]}},"op":"Ge","right":1}}"#,
    "~ can't be blocked as long as you've sacrificed an artifact this turn.",
    false
)]
#[case::shared_type(
    r#""This""#,
    r#"{"Compare":{"left":{"MostCommon":{"of":[{"Type":"Creature"},{"ControlledBy":"Defending"}],"stat":"CreatureType"}},"op":"Lt","right":3}}"#,
    "~ can't be blocked unless defending player controls three or more creatures that share a creature type.",
    true
)]
#[case::your_shared_type(
    r#""This""#,
    r#"{"Compare":{"left":{"MostCommon":{"of":[{"Type":"Creature"},{"ControlledBy":"You"}],"stat":"CreatureType"}},"op":"Lt","right":3}}"#,
    "~ can't be blocked unless defending player controls three or more creatures that share a creature type.",
    false
)]
#[case::defenders_land(
    r#""This""#,
    r#"{"Compare":{"left":{"Count":[{"Type":"Artifact"},{"ControlledBy":"Defending"},{"Type":"Land"}]},"op":"Ge","right":1}}"#,
    "~ can't be blocked as long as defending player controls an artifact land.",
    true
)]
#[case::the_player_each_attacks(
    r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#,
    r#"{"Compare":{"left":{"Count":[{"Type":"Artifact"},{"ControlledBy":"Defending"},{"Type":"Land"}]},"op":"Ge","right":1}}"#,
    "Each creature you control can't be blocked as long as defending player controls an artifact land.",
    false
)]
#[case::two_lands(
    r#""This""#,
    r#"{"Compare":{"left":{"Count":[{"Type":"Artifact"},{"ControlledBy":"Defending"},{"Type":"Land"}]},"op":"Ge","right":2}}"#,
    "~ can't be blocked as long as defending player controls an artifact land.",
    false
)]
#[case::your_land(
    r#""This""#,
    r#"{"Compare":{"left":{"Count":[{"Type":"Artifact"},{"ControlledBy":"You"},{"Type":"Land"}]},"op":"Ge","right":1}}"#,
    "~ can't be blocked as long as defending player controls an artifact land.",
    false
)]
fn a_creature_is_not_blocked_while_it_holds(
    #[case] affected: &str,
    #[case] condition: &str,
    #[case] text: &str,
    #[case] said: bool,
) {
    let condition = match condition {
        "" => String::new(),
        some => format!(r#","condition":{some}"#),
    };
    let json =
        format!(r#"{{"Static":{{"affected":{affected},"mods":["CantBeBlocked"]{condition}}}}}"#);
    check(&json, text, said);
    check(&json.replace("CantBeBlocked", "CantBlock"), text, false);
}

#[rstest]
#[case::any(
    r#"{"Type":"Creature"},{"In":"Battlefield"}"#,
    "",
    "a creature becomes the target of a spell or ability",
    true
)]
#[case::spelled_out(
    r#"{"Type":"Creature"},{"ControlledBy":"You"},{"In":"Battlefield"}"#,
    r#"{"AnyOf":["Spell",{"Ability":"Activated"},{"Ability":"Triggered"}]}"#,
    "a creature you control becomes the target of a spell or ability",
    true
)]
#[case::of_an_opponent(
    r#"{"Type":"Creature"},{"ControlledBy":"You"},{"In":"Battlefield"}"#,
    r#"{"AnyOf":["Spell",{"Ability":"Activated"},{"Ability":"Triggered"}]},{"ControlledBy":"Opponents"}"#,
    "a creature you control becomes the target of a spell or ability an opponent controls",
    true
)]
#[case::of_yours(
    r#"{"Type":"Creature"},{"ControlledBy":"You"},{"In":"Battlefield"}"#,
    r#"{"AnyOf":["Spell",{"Ability":"Activated"},{"Ability":"Triggered"}]},{"ControlledBy":"You"}"#,
    "a creature you control becomes the target of a spell or ability an opponent controls",
    false
)]
#[case::a_card(
    r#"{"Type":"Creature"},{"In":"Graveyard"}"#,
    r#"{"AnyOf":["Spell",{"Ability":"Activated"},{"Ability":"Triggered"}]}"#,
    "a creature becomes the target of a spell or ability",
    false
)]
#[case::instants(
    r#"{"Type":"Creature"},{"ControlledBy":"You"},{"In":"Battlefield"}"#,
    r#"{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}"#,
    "a creature you control becomes the target of an instant or sorcery spell",
    true
)]
#[case::instants_alone(
    r#"{"Type":"Creature"},{"ControlledBy":"You"},{"In":"Battlefield"}"#,
    r#"{"Type":"Instant"}"#,
    "a creature you control becomes the target of an instant or sorcery spell",
    false
)]
#[case::auras(
    r#"{"Type":"Creature"},{"In":"Battlefield"}"#,
    r#""Spell",{"Subtype":"Aura"}"#,
    "a creature becomes the target of an Aura spell",
    true
)]
#[case::spells(
    r#"{"Type":"Creature"},{"In":"Battlefield"}"#,
    r#""Spell""#,
    "a creature becomes the target of an Aura spell",
    false
)]
#[case::abilities(
    r#"{"Type":"Creature"},{"In":"Battlefield"}"#,
    r#"{"AnyOf":[{"Ability":"Activated"},{"Ability":"Triggered"}]}"#,
    "a creature becomes the target of an ability",
    true
)]
#[case::one_kind_of_ability(
    r#"{"Type":"Creature"},{"In":"Battlefield"}"#,
    r#"{"AnyOf":[{"Ability":"Activated"}]}"#,
    "a creature becomes the target of an ability",
    false
)]
#[case::abilities_are_not_spells(
    r#"{"Type":"Creature"},{"In":"Battlefield"}"#,
    r#"{"AnyOf":[{"Ability":"Activated"},{"Ability":"Triggered"}]}"#,
    "a creature becomes the target of a spell or ability",
    false
)]
fn what_becomes_the_target(
    #[case] what: &str,
    #[case] by: &str,
    #[case] event: &str,
    #[case] said: bool,
) {
    let json = format!(
        r#"{{"Triggered":{{"when":{{"BecomesTarget":{{"what":[{what}],"by":[{by}]}}}},"effects":[{{"Destroy":{{"what":"TriggeringFirst"}}}}]}}}}"#
    );
    check(
        &json,
        &format!("Whenever {event}, destroy that creature."),
        said,
    );
}

#[rstest]
#[case::what_targets("Dealer", true)]
#[case::what_is_targeted("TriggeringFirst", false)]
fn what_targets_is_countered(#[case] what: &str, #[case] said: bool) {
    let json = format!(
        r#"{{"Triggered":{{"when":{{"Nth":{{"event":{{"BecomesTarget":{{"what":["This"]}}}},"nth":1}}}},"effects":[{{"Counter":{{"what":"{what}"}}}}]}}}}"#
    );
    check(
        &json,
        "Whenever ~ becomes the target of a spell or ability for the first time each turn, counter that spell or ability.",
        said,
    );
}

#[rstest]
#[case::all_of_them(r#"{"min":0,"max":{"Count":[{"Type":"Creature"},{"Subtype":"Elf"},{"OwnedBy":"You"},{"In":"Library"}]}}"#, true)]
#[case::no_choice(r#"{"min":1,"max":{"Count":[{"Type":"Creature"},{"Subtype":"Elf"},{"OwnedBy":"You"},{"In":"Library"}]}}"#, false)]
#[case::others(
    r#"{"min":0,"max":{"Count":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Library"}]}}"#,
    false
)]
#[case::of_an_opponent(r#"{"min":0,"max":{"Count":[{"Type":"Creature"},{"Subtype":"Elf"},{"OwnedBy":"Opponents"},{"In":"Library"}]}}"#, false)]
#[case::in_the_graveyard(r#"{"min":0,"max":{"Count":[{"Type":"Creature"},{"Subtype":"Elf"},{"OwnedBy":"You"},{"In":"Graveyard"}]}}"#, false)]
#[case::up_to_nine(r#"{"min":0,"max":9}"#, false)]
fn a_search_for_any_number(#[case] count: &str, #[case] said: bool) {
    let json = format!(
        r#"{{"Loyalty":{{"cost":{{"Minus":7}},"effects":[{{"Search":{{"filter":[{{"Type":"Creature"}},{{"Subtype":"Elf"}}],"count":{count},"as":"found"}}}},{{"Move":{{"what":{{"Bound":"found"}},"to":{{"Battlefield":{{}}}}}}}},{{"Shuffle":{{}}}}]}}}}"#
    );
    let text = "\u{2212}7: Search your library for any number of Elf creature cards, put them onto the battlefield, then shuffle.";
    check(&json, text, said);
}

#[rstest]
#[case::exiled(
    ALL_LANDS,
    r#"{"Exile":{"what":{"Bound":"found"}}},{"Shuffle":{}}"#,
    "any number of land cards, exile them, then shuffle",
    true
)]
#[case::exiled_for_later(
    ALL_LANDS,
    r#"{"Exile":{"what":{"Bound":"found"},"as":"kept"}},{"Shuffle":{}}"#,
    "any number of land cards, exile them, then shuffle",
    false
)]
#[case::put_there(
    ALL_LANDS,
    r#"{"Move":{"what":{"Bound":"found"},"to":{"Battlefield":{}}}},{"Shuffle":{}}"#,
    "any number of land cards, exile them, then shuffle",
    false
)]
#[case::on_top(
    ALL_LANDS,
    r#"{"Shuffle":{}},{"Move":{"what":{"Bound":"found"},"to":{"Library":{"place":"Top"}}}}"#,
    "any number of land cards, reveal them, then shuffle and put those cards on top in any order",
    true
)]
#[case::on_top_without_a_word_on_the_order(
    ALL_LANDS,
    r#"{"Shuffle":{}},{"Move":{"what":{"Bound":"found"},"to":{"Library":{"place":"Top"}}}}"#,
    "any number of land cards, reveal those cards, then shuffle and put them on top",
    true
)]
#[case::shuffled_after(
    ALL_LANDS,
    r#"{"Move":{"what":{"Bound":"found"},"to":{"Library":{"place":"Top"}}}},{"Shuffle":{}}"#,
    "any number of land cards, reveal those cards, then shuffle and put them on top",
    false
)]
#[case::one_on_top(
    r#"{"min":0,"max":1}"#,
    r#"{"Shuffle":{}},{"Move":{"what":{"Bound":"found"},"to":{"Library":{"place":"Top"}}}}"#,
    "any number of land cards, reveal them, then shuffle and put those cards on top in any order",
    false
)]
fn what_a_search_for_any_number_does(
    #[case] count: &str,
    #[case] then: &str,
    #[case] text: &str,
    #[case] said: bool,
) {
    let reveal = if text.contains("reveal") {
        r#""reveal":true,"#
    } else {
        ""
    };
    let json = format!(
        r#"{{"Spell":{{"effects":[{{"Search":{{"filter":[{{"Type":"Land"}}],"count":{count},{reveal}"as":"found"}}}},{then}]}}}}"#
    );
    check(&json, &format!("Search your library for {text}."), said);
}

#[rstest]
#[case::nonland(
    r#"{"Not":{"Type":"Land"}}"#,
    "Player",
    r#"["Hand","Library"]"#,
    "a nonland card name. Search target player's",
    true
)]
#[case::creature(
    r#"{"Type":"Creature"}"#,
    "Opponent",
    r#"["Hand","Library"]"#,
    "a creature card name. Search target opponent's",
    true
)]
#[case::two_kinds(
    r#"{"Not":{"Type":"Land"}},{"Not":{"Type":"Artifact"}}"#,
    "Player",
    r#"["Hand","Library"]"#,
    "a nonartifact, nonland card name. Search target player's",
    true
)]
#[case::no_basic(
    r#"{"Not":{"Supertype":"Basic"}}"#,
    "Opponent",
    r#"["Hand","Library"]"#,
    "a card name other than a basic land card name. Search target opponent's",
    true
)]
#[case::another_target(
    r#"{"Not":{"Type":"Land"}}"#,
    "Player",
    r#"["Hand","Library"]"#,
    "a nonland card name. Search target opponent's",
    false
)]
#[case::another_kind(
    r#"{"Type":"Creature"}"#,
    "Player",
    r#"["Hand","Library"]"#,
    "a nonland card name. Search target player's",
    false
)]
#[case::without_the_hand(
    r#"{"Not":{"Type":"Land"}}"#,
    "Player",
    r#"["Library"]"#,
    "a nonland card name. Search target player's",
    false
)]
fn every_card_of_a_name_is_exiled(
    #[case] kind: &str,
    #[case] target: &str,
    #[case] zones: &str,
    #[case] text: &str,
    #[case] said: bool,
) {
    let spell = |exile: &str, then: &str| {
        format!(
            r#"{{"Spell":{{"targets":[{{"what":"{target}"}}],"effects":[{{"ChooseValue":{{"kind":{{"CardName":[{kind}]}},"as":"name"}}}},{{"Search":{{"of":{{"Target":0}},"zone":"Graveyard","also":{zones},"filter":[{{"ChosenAs":"name"}}],"count":{{"min":0,"max":null}},"as":"found"}}}},{{"Exile":{{"what":{{"Bound":"found"}}{exile}}}}},{{"Shuffle":{{"who":{{"Target":0}}}}}}{then}]}}}}"#
        )
    };
    let start = format!(
        "Choose {text} graveyard, hand, and library for any number of cards with that name and exile them."
    );
    check(
        &spell("", ""),
        &format!("{start} Then that player shuffles."),
        said,
    );
    let draw = |from: &str| {
        spell(
            r#","as":"gone""#,
            &format!(
                r#",{{"Draw":{{"who":{{"Target":0}},"count":{{"Count":[{{"Is":{{"Bound":"gone"}}}},{{"In":"Exile"}},{{"ArrivedFrom":"{from}"}}]}}}}}}"#
            ),
        )
    };
    let drawn = format!(
        "{start} That player shuffles, then draws a card for each card exiled from their hand this way."
    );
    check(&draw("Hand"), &drawn, said);
    check(&draw("Graveyard"), &drawn, false);
}

#[rstest]
#[case::from_the_hand(r#"{"WasCast":{"by":"You","from":"Hand"}},{"OwnedBy":"You"}"#, true)]
#[case::from_the_hand_alone(r#"{"WasCast":{"by":"You","from":"Hand"}}"#, true)]
#[case::from_exile(r#"{"WasCast":{"by":"You","from":"Exile"}}"#, false)]
#[case::from_anywhere(r#"{"WasCast":{"by":"You"}}"#, false)]
#[case::and_kicked(r#"{"WasCast":{"by":"You","from":"Hand"}},"Kicked""#, false)]
fn counters_when_you_cast_it_from_your_hand(#[case] cast: &str, #[case] said: bool) {
    let json = format!(
        r#"{{"Replacement":{{"when":{{"Enters":{{"what":["This"]}}}},"by":{{"WithCounters":{{"counter":{{"Other":"divinity"}},"count":1}}}},"condition":{{"Matches":{{"subject":"This","selector":["This",{cast}]}}}}}}}}"#
    );
    let text = "~ enters with a divinity counter on it if you cast it from your hand.";
    check(&json, text, said);
}

#[rstest]
#[case::mounts_and_vehicles(
    r#"{"TapPower":{"Plus":2}}"#,
    "saddles Mounts and crews Vehicles as though its power were 2 greater",
    true
)]
#[case::vehicles(
    r#"{"CrewPower":{"Plus":2}}"#,
    "crews Vehicles as though its power were 2 greater",
    true
)]
#[case::vehicles_alone(
    r#"{"CrewPower":{"Plus":2}}"#,
    "saddles Mounts and crews Vehicles as though its power were 2 greater",
    false
)]
#[case::by_one(
    r#"{"TapPower":{"Plus":1}}"#,
    "saddles Mounts and crews Vehicles as though its power were 2 greater",
    false
)]
fn a_token_with_a_rule(#[case] quirk: &str, #[case] rule: &str, #[case] said: bool) {
    let json = format!(
        r#"{{"Spell":{{"effects":[{{"CreateToken":{{"token":{{"Custom":{{"name":"Pilot","types":["Creature"],"subtypes":["Pilot"],"power":1,"toughness":1,"abilities":[{{"Rule":{{"rule":{{"Combat":{{"who":"This","quirk":{quirk}}}}}}}}}]}}}}}}}}]}}}}"#
    );
    let text = format!("Create a 1/1 colorless Pilot creature token with \"This token {rule}.\"");
    check(&json, &text, said);
}
