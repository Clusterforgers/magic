//! Goal: a step on what a step before did reads back as printed whatever that step was: "When you do" after an optional step, a payment, all of a step of a number or one or more of a step of any number ("When you sacrifice one or more artifacts this way", "up to that many target creatures"), another player's refusal before any list of steps, and a condition no writer words said in context: of the one target after its step, of what a step you took bound with that step's verb, and otherwise as an intervening "if" or "as long as" says it; a count other than the step's, a step of a fixed number done in part, the opposite condition or another target never does.
use rstest::rstest;

use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn cp5_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

/// An enters trigger of this object with the steps.
fn enters(effects: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":["This"],"to":"Battlefield"}}}},"effects":{effects}}}}}"#
    )
}

/// A spell with one target of the selector and one step under the condition.
fn on_target(target: &str, condition: &str, then: &str) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":{target}}}}}],"effects":[{{"If":{{"condition":{condition},"then":[{then}]}}}}]}}}}"#
    )
}

/// A count of what a step bound as `name`, compared to a number.
fn bound(name: &str, op: &str, right: i64) -> String {
    format!(
        r#"{{"CountOf":{{"subject":{{"Bound":"{name}"}},"selector":[],"op":"{op}","right":{right}}}}}"#
    )
}

const TREASURE_REFLEXIVE: &str = r#"{"Reflexive":{"targets":[{"what":"Opponent"}],"effects":[{"CreateToken":{"who":{"Target":0},"token":{"Named":"treasure"},"tapped":true}}]}}"#;
const LAND_BACK: &str = r#"{"Reflexive":{"targets":[{"what":{"Object":[{"Type":"Land"},{"OwnedBy":"You"},{"In":"Graveyard"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":{"Battlefield":{"tapped":true}}}}]}}"#;
const MILL_FOUR: &str = r#"{"Mill":{"count":4,"as":"milled"}}"#;
const DISCARD_ANY: &str = r#"{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"optional":true,"as":"discarded"}}"#;
const SACRIFICE_ANY: &str = r#"{"SacrificeUpTo":{"filter":[{"Type":"Artifact"}],"count":{"Count":[{"Type":"Artifact"},{"ControlledBy":"You"}]},"as":"sacrificed"}}"#;

/// Up to as many target creatures as the step named `name` took get -2/-2 until end of turn.
fn shrink_that_many(name: &str) -> String {
    format!(
        r#"{{"Reflexive":{{"targets":[{{"what":{{"Object":[{{"Type":"Creature"}}]}},"bounds":{{"min":0,"max":{{"CountOf":{{"of":{{"Bound":"{name}"}},"filter":[]}}}}}}}}],"effects":[{{"Continuous":{{"affected":{{"Target":0}},"mods":[{{"ModifyPT":{{"power":-2,"toughness":-2}}}}],"duration":"UntilEndOfTurn"}}}}]}}}}"#
    )
}

/// Taps up to as many target creatures as were sacrificed and draws that many cards.
const TAP_AND_DRAW: &str = r#"{"Reflexive":{"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":{"CountOf":{"of":{"Bound":"sacrificed"},"filter":[]}}}}],"effects":[{"Tap":{"what":{"Target":0}}},{"Draw":{"count":{"CountOf":{"of":{"Bound":"sacrificed"},"filter":[]}}}}]}}"#;

#[rstest]
#[case::optional_step(
    format!(r#"[{{"May":{{"effects":[{{"CreateToken":{{"token":{{"Named":"treasure"}}}}}}]}}}},{{"If":{{"condition":"Performed","then":[{TREASURE_REFLEXIVE}]}}}}]"#),
    "When ~ enters, you may create a Treasure token. When you do, target opponent creates a tapped Treasure token.",
    true
)]
#[case::refused_step(
    format!(r#"[{{"May":{{"effects":[{{"CreateToken":{{"token":{{"Named":"treasure"}}}}}}]}}}},{{"If":{{"condition":{{"Not":"Performed"}},"then":[{TREASURE_REFLEXIVE}]}}}}]"#),
    "When ~ enters, you may create a Treasure token. When you do, target opponent creates a tapped Treasure token.",
    false
)]
#[case::all_of_a_number(
    format!(r#"[{MILL_FOUR},{{"If":{{"condition":{},"then":[{LAND_BACK}]}}}}]"#, bound("milled", "Eq", 4)),
    "When ~ enters, mill four cards. When you do, return target land card from your graveyard to the battlefield tapped.",
    true
)]
#[case::part_of_a_number(
    format!(r#"[{MILL_FOUR},{{"If":{{"condition":{},"then":[{LAND_BACK}]}}}}]"#, bound("milled", "Ge", 1)),
    "When ~ enters, mill four cards. When you do, return target land card from your graveyard to the battlefield tapped.",
    false
)]
#[case::another_number(
    format!(r#"[{MILL_FOUR},{{"If":{{"condition":{},"then":[{LAND_BACK}]}}}}]"#, bound("milled", "Eq", 3)),
    "When ~ enters, mill four cards. When you do, return target land card from your graveyard to the battlefield tapped.",
    false
)]
#[case::any_number_that_many(
    format!(r#"[{DISCARD_ANY},{{"If":{{"condition":{},"then":[{{"Bind":{{"what":{{"Bound":"discarded"}},"as":"when2"}}}},{}]}}}}]"#, bound("discarded", "Ge", 1), shrink_that_many("when2")),
    "When ~ enters, you may discard any number of cards. When you do, up to that many target creatures each get -2/-2 until end of turn.",
    true
)]
#[case::any_number_other_targets(
    format!(r#"[{DISCARD_ANY},{{"If":{{"condition":{},"then":[{{"Bind":{{"what":{{"Bound":"discarded"}},"as":"when2"}}}},{}]}}}}]"#, bound("discarded", "Ge", 1), shrink_that_many("when2")),
    "When ~ enters, you may discard any number of cards. When you do, up to two target creatures each get -2/-2 until end of turn.",
    false
)]
#[case::one_or_more_this_way(
    format!(r#"[{SACRIFICE_ANY},{{"If":{{"condition":{{"Compare":{{"left":{{"CountOf":{{"of":{{"Bound":"sacrificed"}},"filter":[]}}}},"op":"Ge","right":1}}}},"then":[{TAP_AND_DRAW}]}}}}]"#),
    "When ~ enters, sacrifice any number of artifacts. When you sacrifice one or more artifacts this way, tap up to that many target creatures and draw that many cards.",
    true
)]
#[case::one_or_more_said_optional(
    format!(r#"[{SACRIFICE_ANY},{{"If":{{"condition":{{"Compare":{{"left":{{"CountOf":{{"of":{{"Bound":"sacrificed"}},"filter":[]}}}},"op":"Ge","right":1}}}},"then":[{TAP_AND_DRAW}]}}}}]"#),
    "When ~ enters, you may sacrifice one or more artifacts. When you do, tap up to that many target creatures and draw that many cards.",
    true
)]
#[case::none_of_any_number(
    format!(r#"[{SACRIFICE_ANY},{{"If":{{"condition":{{"Compare":{{"left":{{"CountOf":{{"of":{{"Bound":"sacrificed"}},"filter":[]}}}},"op":"Eq","right":0}}}},"then":[{TAP_AND_DRAW}]}}}}]"#),
    "When ~ enters, sacrifice any number of artifacts. When you sacrifice one or more artifacts this way, tap up to that many target creatures and draw that many cards.",
    false
)]
#[case::the_card_by_her_pronoun(
    r#"[{"May":{"effects":[{"DealDamage":{"source":"This","to":"You","amount":2}}]}},{"If":{"condition":"Performed","then":[{"Reflexive":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"DealDamage":{"source":"This","to":{"Target":0},"amount":4}}]}}]}}]"#.to_owned(),
    "When ~ enters, you may have her deal 2 damage to you. When you do, she deals 4 damage to target creature.",
    true
)]
fn a_reflexive_trigger_follows_the_step_it_waits_for(
    #[case] effects: String,
    #[case] clause: &str,
    #[case] written: bool,
) {
    assert_eq!(cp5_written(&enters(&effects), clause), written, "{clause}");
}

/// Pillar Tombs of Aku's upkeep trigger, with the steps under the refusal.
fn tombs(condition: &str, steps: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"StepBegins":{{"step":"Upkeep"}}}},"effects":[{{"May":{{"who":"Triggering","effects":[{{"Sacrifice":{{"who":"Triggering","filter":[{{"Type":"Creature"}}],"as":"sacrificed"}}}}]}}}},{{"If":{{"condition":{condition},"then":[{steps}]}}}}]}}}}"#
    )
}

const LOSE_FIVE_AND_SACRIFICE: &str =
    r#"{"LoseLife":{"who":"Triggering","amount":5}},{"Sacrifice":{"filter":["This"]}}"#;

#[rstest]
#[case::that_player(
    tombs(&bound("sacrificed", "Eq", 0), LOSE_FIVE_AND_SACRIFICE),
    "At the beginning of each player's upkeep, that player may sacrifice a creature of their choice. If that player doesn't, they lose 5 life and you sacrifice ~.",
    true
)]
#[case::they(
    tombs(&bound("sacrificed", "Eq", 0), LOSE_FIVE_AND_SACRIFICE),
    "At the beginning of each player's upkeep, that player may sacrifice a creature. If they don't, they lose 5 life and you sacrifice ~.",
    true
)]
#[case::one_step(
    tombs(&bound("sacrificed", "Eq", 0), r#"{"LoseLife":{"who":"Triggering","amount":5}}"#),
    "At the beginning of each player's upkeep, that player may sacrifice a creature. If that player doesn't, they lose 5 life.",
    true
)]
#[case::did_it(
    tombs(&bound("sacrificed", "Ge", 1), LOSE_FIVE_AND_SACRIFICE),
    "At the beginning of each player's upkeep, that player may sacrifice a creature. If that player doesn't, they lose 5 life and you sacrifice ~.",
    false
)]
#[case::another_name(
    tombs(&bound("destroyed", "Eq", 0), LOSE_FIVE_AND_SACRIFICE),
    "At the beginning of each player's upkeep, that player may sacrifice a creature. If that player doesn't, they lose 5 life and you sacrifice ~.",
    false
)]
fn another_players_refusal_comes_before_its_steps(
    #[case] json: String,
    #[case] clause: &str,
    #[case] written: bool,
) {
    assert_eq!(cp5_written(&json, clause), written, "{clause}");
}

const SPELL: &str = r#"["Spell"]"#;
const COUNTER: &str = r#"{"Counter":{"what":{"Target":0}}}"#;
const KICKED: &str =
    r#"{"CountOf":{"subject":{"Target":0},"selector":["Spell","Kicked"],"op":"Ge","right":1}}"#;
const FREE: &str = r#"{"CountOf":{"subject":{"Target":0},"selector":["Spell",{"Compare":{"stat":"ManaSpent","op":"Eq","to":0}}],"op":"Ge","right":1}}"#;
const SHARES_COLOR: &str = r#"{"Matches":{"subject":{"Target":0},"selector":[{"SharesColor":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}]}}"#;
const MORE_CREATURES: &str = r#"{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"op":"Gt","right":{"Count":[{"Type":"Creature"},{"ControlledBy":{"ControllerOf":{"Target":0}}}]}}}"#;

/// Its controller has `right` or more poison counters.
fn poisoned(right: i64) -> String {
    format!(
        r#"{{"Compare":{{"left":{{"Counters":{{"on":{{"ControllerOf":{{"Target":0}}}},"counter":"poison"}}}},"op":"Ge","right":{right}}}}}"#
    )
}

#[rstest]
#[case::kicked(KICKED.to_owned(), "Counter target spell if it was kicked.", true)]
#[case::kicked_negated(KICKED.to_owned(), "Counter target spell if it wasn't kicked.", false)]
#[case::no_mana(FREE.to_owned(), "Counter target spell if no mana was spent to cast it.", true)]
#[case::no_mana_other(FREE.to_owned(), "Counter target spell if mana was spent to cast it.", false)]
#[case::shares_color(
    SHARES_COLOR.to_owned(),
    "Counter target spell if it shares a color with a creature you control.",
    true
)]
#[case::poisoned(
    poisoned(1),
    "Counter target spell if its controller is poisoned.",
    true
)]
#[case::poisoned_three(
    poisoned(3),
    "Counter target spell if its controller has three or more poison counters.",
    true
)]
#[case::poisoned_other_number(
    poisoned(1),
    "Counter target spell if its controller has three or more poison counters.",
    false
)]
#[case::more_creatures(
    MORE_CREATURES.to_owned(),
    "Counter target spell if you control more creatures than that spell's controller.",
    true
)]
#[case::fewer_creatures(
    MORE_CREATURES.to_owned(),
    "Counter target spell if you control fewer creatures than that spell's controller.",
    false
)]
fn a_condition_on_the_target_follows_its_step(
    #[case] condition: String,
    #[case] clause: &str,
    #[case] written: bool,
) {
    assert_eq!(
        cp5_written(&on_target(SPELL, &condition, COUNTER), clause),
        written,
        "{clause}"
    );
}

const DAMAGED: &str = r#"{"CountOf":{"subject":{"Target":0},"selector":[{"Type":"Creature"},"DamagedThisTurn"],"op":"Ge","right":1}}"#;
const CLUE: &str = r#"{"CreateToken":{"token":{"Named":"clue"}}}"#;

#[rstest]
#[case::damaged(
    "Exile target creature. If it was dealt damage this turn, create a Clue token.",
    true
)]
#[case::undamaged(
    "Exile target creature. If it wasn't dealt damage this turn, create a Clue token.",
    false
)]
fn a_condition_on_the_target_after_its_step_names_it(#[case] clause: &str, #[case] written: bool) {
    let json = format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{{"Type":"Creature"}}]}}}}],"effects":[{{"Exile":{{"what":{{"Target":0}}}}}},{{"If":{{"condition":{DAMAGED},"then":[{CLUE}]}}}}]}}}}"#
    );
    assert_eq!(cp5_written(&json, clause), written, "{clause}");
}

const COUNTERED_CREATURE: &str = r#"{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"},"HasAnyCounter"]},"op":"Ge","right":1}}"#;
const PLUS_ONE_ON_THIS: &str = r#"{"PutCounters":{"on":"This","counter":"+1/+1"}}"#;

#[rstest]
#[case::no_card_drawn(
    format!(r#"[{{"If":{{"condition":{COUNTERED_CREATURE},"then":[{{"Draw":{{"as":"drawn"}}}}]}}}},{{"If":{{"condition":{},"then":[{PLUS_ONE_ON_THIS}]}}}}]"#, bound("drawn", "Eq", 0)),
    "When ~ enters, draw a card if you control a creature with a counter on it. If you don't draw a card this way, put a +1/+1 counter on ~.",
    true
)]
#[case::card_drawn_said_not(
    format!(r#"[{{"If":{{"condition":{COUNTERED_CREATURE},"then":[{{"Draw":{{"as":"drawn"}}}}]}}}},{{"If":{{"condition":{},"then":[{PLUS_ONE_ON_THIS}]}}}}]"#, bound("drawn", "Ge", 1)),
    "When ~ enters, draw a card if you control a creature with a counter on it. If you don't draw a card this way, put a +1/+1 counter on ~.",
    false
)]
#[case::one_or_more_drawn(
    format!(r#"[{{"May":{{"effects":[{{"Draw":{{"count":"ColorsSpent","as":"drawn"}}}}]}}}},{{"If":{{"condition":{},"then":[{{"Discard":{{"count":2}}}}]}}}}]"#, bound("drawn", "Ge", 1)),
    "When ~ enters, you may draw X cards, where X is the number of colors of mana spent to cast this spell. If you draw one or more cards this way, discard two cards.",
    true
)]
#[case::one_drawn_of_many(
    format!(r#"[{{"May":{{"effects":[{{"Draw":{{"count":"ColorsSpent","as":"drawn"}}}}]}}}},{{"If":{{"condition":{},"then":[{{"Discard":{{"count":2}}}}]}}}}]"#, bound("drawn", "Ge", 1)),
    "When ~ enters, you may draw X cards, where X is the number of colors of mana spent to cast this spell. If you draw a card this way, discard two cards.",
    false
)]
#[case::none_put_into_hand(
    format!(r#"[{{"May":{{"effects":[{{"Search":{{"filter":[{{"Subtype":"Food"}}],"reveal":true,"as":"found"}}}},{{"Move":{{"what":{{"Bound":"found"}},"to":"Hand"}}}},{{"Shuffle":{{}}}}]}}}},{{"If":{{"condition":{},"then":[{{"CreateToken":{{"token":{{"Named":"food"}}}}}}]}}}}]"#, bound("found", "Eq", 0)),
    "When ~ enters, you may search your library for a Food card, reveal it, put it into your hand, then shuffle. If you don't put a card into your hand this way, create a Food token.",
    true
)]
fn what_a_step_you_took_did_is_said_with_its_verb(
    #[case] effects: String,
    #[case] clause: &str,
    #[case] written: bool,
) {
    assert_eq!(cp5_written(&enters(&effects), clause), written, "{clause}");
}

const DUNGEON: &str = r#"{"Compare":{"left":{"Tallied":{"who":"You","what":"DungeonsCompleted"}},"op":"Ge","right":1}}"#;
const KITSUNE_TAILS: &str = r#"{"Compare":{"left":{"Count":[{"Type":"Creature"},{"Named":"Eight-and-a-Half-Tails"}]},"op":"Ge","right":1}}"#;
const CREATURE_OR_LESSON: &str = r#"{"Compare":{"left":{"Count":[{"AnyOf":[{"Type":"Creature"},{"Subtype":"Lesson"}]},{"OwnedBy":"You"},{"In":"Graveyard"}]},"op":"Ge","right":1}}"#;

#[rstest]
#[case::dungeon(
    DUNGEON,
    "When ~ enters, draw a card. If you've completed a dungeon, you gain 3 life.",
    true
)]
#[case::dungeon_this_turn(
    DUNGEON,
    "When ~ enters, draw a card. If you completed a dungeon this turn, you gain 3 life.",
    false
)]
#[case::named_on_the_battlefield(
    KITSUNE_TAILS,
    "When ~ enters, draw a card. Then if a creature named Eight-and-a-Half-Tails is on the battlefield, you gain 3 life.",
    true
)]
#[case::named_you_control(
    KITSUNE_TAILS,
    "When ~ enters, draw a card. Then if you control a creature named Eight-and-a-Half-Tails, you gain 3 life.",
    false
)]
#[case::there_is_in_graveyard(
    CREATURE_OR_LESSON,
    "When ~ enters, draw a card. If there's a creature or Lesson card in your graveyard, you gain 3 life.",
    true
)]
fn a_condition_without_words_in_effects_is_said_as_its_other_places_say_it(
    #[case] condition: &str,
    #[case] clause: &str,
    #[case] written: bool,
) {
    let effects = format!(
        r#"[{{"Draw":{{}}}},{{"If":{{"condition":{condition},"then":[{{"GainLife":{{"amount":3}}}}]}}}}]"#
    );
    assert_eq!(cp5_written(&enters(&effects), clause), written, "{clause}");
}

/// The dungeon condition inside a number that is `then` when it holds and `otherwise` when not, compared to 1.
fn dungeon_number(then: i64, otherwise: i64) -> String {
    format!(
        r#"{{"Compare":{{"left":{{"When":{{"condition":{DUNGEON},"then":{then},"otherwise":{otherwise}}}}},"op":"Ge","right":1}}}}"#
    )
}

/// Spells cast this turn by every player, counted by their controller.
fn cast_by(filter: &str) -> String {
    format!(
        r#"{{"Compare":{{"left":{{"Tally":{{"event":"SpellCast","filter":{filter},"who":"EachPlayer"}}}},"op":"Ge","right":1}}}}"#
    )
}

/// One or more creatures you control and the greatest power among them against the greatest among `others`.
fn best_power(others: &str, with_yours: bool) -> String {
    let best = format!(
        r#"{{"Compare":{{"left":{{"Greatest":{{"of":[{{"Type":"Creature"}},{{"ControlledBy":"You"}}],"stat":"Power"}}}},"op":"Ge","right":{{"Greatest":{{"of":{others},"stat":"Power"}}}}}}}}"#
    );
    if with_yours {
        format!(
            r#"{{"All":[{{"Compare":{{"left":{{"Count":[{{"Type":"Creature"}},{{"ControlledBy":"You"}}]}},"op":"Ge","right":1}}}},{best}]}}"#
        )
    } else {
        best
    }
}

const OTHERS_CREATURES: &str = r#"[{"Type":"Creature"},{"Not":{"ControlledBy":"You"}}]"#;

#[rstest]
#[case::number_of_a_condition(
    dungeon_number(1, 0),
    "When ~ enters, draw a card. If you've completed a dungeon, you gain 3 life.",
    true
)]
#[case::number_of_its_opposite(
    dungeon_number(0, 1),
    "When ~ enters, draw a card. If you've completed a dungeon, you gain 3 life.",
    false
)]
#[case::opponent_cast(
    cast_by(r#"[{"Color":"Blue"},{"ControlledBy":"Opponents"}]"#),
    "When ~ enters, draw a card. If an opponent cast a blue spell this turn, you gain 3 life.",
    true
)]
#[case::opponent_has_cast(
    cast_by(r#"[{"Compare":{"op":"Le","stat":"ManaValue","to":3}},{"ControlledBy":"Opponents"}]"#),
    "When ~ enters, draw a card. If an opponent has cast a spell with mana value 3 or less this turn, you gain 3 life.",
    true
)]
#[case::opponent_cast_said_yours(
    cast_by(r#"[{"Color":"Blue"},{"ControlledBy":"Opponents"}]"#),
    "When ~ enters, draw a card. If you've cast a blue spell this turn, you gain 3 life.",
    false
)]
#[case::you_cast_another(
    cast_by(r#"["Other",{"Color":"Black"},{"ControlledBy":"You"}]"#),
    "When ~ enters, draw a card. If you've cast another black spell this turn, you gain 3 life.",
    true
)]
#[case::best_against_the_others(
    best_power(OTHERS_CREATURES, true),
    "When ~ enters, draw a card. If you control the creature with the greatest power or tied for the greatest power, you gain 3 life.",
    true
)]
#[case::best_with_none_of_yours(
    best_power(OTHERS_CREATURES, false),
    "When ~ enters, draw a card. If you control the creature with the greatest power or tied for the greatest power, you gain 3 life.",
    false
)]
fn a_condition_in_a_translators_shape_is_said_as_its_normal_form(
    #[case] condition: String,
    #[case] clause: &str,
    #[case] written: bool,
) {
    let effects = format!(
        r#"[{{"Draw":{{}}}},{{"If":{{"condition":{condition},"then":[{{"GainLife":{{"amount":3}}}}]}}}}]"#
    );
    assert_eq!(cp5_written(&enters(&effects), clause), written, "{clause}");
}

#[rstest]
#[case::controlled(
    "Return target nonland permanent to its owner's hand. If you controlled that permanent, draw a card.",
    true
)]
#[case::controlled_it(
    "Return target nonland permanent to its owner's hand. If you controlled it, draw a card.",
    true
)]
#[case::did_not_control(
    "Return target nonland permanent to its owner's hand. If you didn't control that permanent, draw a card.",
    false
)]
fn the_controller_of_a_target_that_left_is_said_in_the_past(
    #[case] clause: &str,
    #[case] written: bool,
) {
    let json = r#"{"Spell":{"targets":[{"what":{"Object":[{"Not":{"Type":"Land"}}]}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}},{"If":{"condition":{"Matches":{"subject":{"Departed":{"Target":0}},"selector":[{"ControlledBy":"You"}]}},"then":[{"Draw":{}}]}}]}}"#;
    assert_eq!(cp5_written(json, clause), written, "{clause}");
}
