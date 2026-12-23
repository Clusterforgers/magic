//! Goal: rules that say in more steps or with more care what a proven card says shorter are written in its words (a
//! choice among the milled cards, the mana value of the top card put into the hand, what happens when no card was put
//! into the hand, creatures of the chosen type or not, all but the chosen creatures, two target players who each act,
//! copies for each permanent that entered), and near misses (another player's cards, another count, another group) are
//! never written so.
use super::*;

/// The wordings of the ability of the JSON.
fn wordings(json: &str) -> Vec<String> {
    written_variants(&serde_json::from_str(json).expect("an ability"))
}

/// Four cards milled by `who`, one of the `cards` among them put into the hand.
fn milled(who: &str, cards: &str) -> String {
    format!(
        r#"{{"Spell":{{"effects":[{{"Mill":{{{who}"count":4,"as":"milled"}}}},{{"Choose":{{"from":{{"Each":[{{"Is":{{"Bound":"milled"}}}},{cards},{{"AnyOf":[{{"In":"Graveyard"}},{{"In":"Exile"}}]}},{{"OwnedBy":"You"}}]}},"count":{{"min":0,"max":1}},"as":"picked"}}}},{{"Move":{{"what":{{"Bound":"picked"}},"to":"Hand"}}}}]}}}}"#
    )
}

/// The upkeep trigger that puts the top card into the hand, then `after`.
fn top_card(after: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"StepBegins":{{"step":"Upkeep","whose":"You"}}}},"effects":[{{"LookAtTop":{{"as":"top"}}}},{{"Reveal":{{"what":{{"Bound":"top"}}}}}},{{"Move":{{"what":{{"Each":[{{"In":"Library"}},{{"Is":{{"Bound":"top"}}}}]}},"to":"Hand","as":"put"}}}},{after}]}}}}"#
    )
}

/// The look at five cards that may put a creature card into the hand, then `after` when what `put` names is nothing.
fn looked(put: &str, op: &str) -> String {
    format!(
        r#"{{"Spell":{{"effects":[{{"LookAtTop":{{"count":5,"as":"top"}}}},{{"Choose":{{"from":{{"Each":[{{"In":"Library"}},{{"Is":{{"Bound":"top"}}}},{{"Type":"Creature"}}]}},"count":{{"min":0,"max":1}},"as":"kept"}}}},{{"Reveal":{{"what":{{"Bound":"kept"}}}}}},{{"Move":{{"what":{{"Bound":"kept"}},"to":"Hand","as":"put"}}}},{{"Move":{{"what":{{"Bound":"top"}},"to":{{"Library":{{"place":"Bottom","order":"Random"}}}}}}}},{{"If":{{"condition":{{"CountOf":{{"subject":{{"Bound":"{put}"}},"selector":[],"op":"{op}","right":0}}}},"then":[{{"Draw":{{}}}}]}}}}]}}}}"#
    )
}

/// A creature type chosen, then `step`.
fn chosen(step: &str) -> String {
    format!(
        r#"{{"Spell":{{"effects":[{{"ChooseValue":{{"kind":"CreatureType","as":"kind"}}}},{step}]}}}}"#
    )
}

/// Up to two creatures chosen, then the `rest` destroyed.
fn the_rest(rest: &str) -> String {
    format!(
        r#"{{"Spell":{{"effects":[{{"Choose":{{"from":{{"Each":[{{"Type":"Creature"}}]}},"count":{{"min":0,"max":2}},"as":"card"}}}},{{"Destroy":{{"what":{{"Each":[{rest}{{"Not":{{"Is":{{"Bound":"card"}}}}}}]}}}}}}]}}}}"#
    )
}

/// The {2} ability that takes the top card and does `after`.
fn the_top(after: &str) -> String {
    format!(
        r#"{{"Activated":{{"cost":"{{2}}","effects":[{{"LookAtTop":{{"as":"top"}}}},{after}]}}}}"#
    )
}

/// `then` when the top card is a land card.
fn if_land(then: &str) -> String {
    format!(
        r#"{{"If":{{"condition":{{"CountOf":{{"subject":{{"Bound":"top"}},"selector":[{{"Type":"Land"}}],"op":"Ge","right":1}}}},"then":[{then}]}}}}"#
    )
}

/// The top card put into the hand if it is a creature card, and otherwise `other` when nothing named `put` was put.
fn may_take(put: &str, other: &str) -> String {
    the_top(&format!(
        r#"{{"Choose":{{"from":{{"Each":[{{"In":"Library"}},{{"Is":{{"Bound":"top"}}}},{{"Type":"Creature"}}]}},"count":{{"min":0,"max":1}},"as":"kept"}}}},{{"Reveal":{{"what":{{"Bound":"kept"}}}}}},{{"Move":{{"what":{{"Bound":"kept"}},"to":"Hand","as":"put"}}}},{{"If":{{"condition":{{"CountOf":{{"subject":{{"Bound":"{put}"}},"selector":[],"op":"Eq","right":0}}}},"then":[{other}]}}}}"#
    ))
}

/// Any number of cards of the group revealed, then damage of the `amount`.
fn revealed(group: &str, amount: &str) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{{"what":"AnyTarget"}}],"effects":[{{"Choose":{{"from":{{"Each":[{group}]}},"count":{{"min":0,"max":null}},"as":"shown"}}}},{{"Reveal":{{"what":{{"Bound":"shown"}}}}}},{{"DealDamage":{{"to":{{"Target":0}},"amount":{amount}}}}}]}}}}"#
    )
}

/// "~ or another Zombie you control dies", its second part `other`.
fn dies(other: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":[{{"AnyOf":["This",{{"Not":{{"AnyOf":[{other}]}}}}]}}],"from":"Battlefield","to":"Graveyard"}}}},"effects":[{{"Draw":{{}}}}]}}}}"#
    )
}

/// "~ dies" for a permanent that was `asked`, returned to the place.
fn died(asked: &str, place: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":["This",{asked}],"from":"Battlefield","to":"Graveyard"}}}},"effects":[{{"Move":{{"what":"This","to":{place}}}}}]}}}}"#
    )
}

const RED_HAND: &str = r#"{"Color":"Red"},{"In":"Hand"},{"OwnedBy":"You"}"#;
const SHOWN: &str = r#"{"Count":[{"Is":{"Bound":"shown"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]}]}"#;
const TO_GRAVEYARD: &str =
    r#"{"May":{"effects":[{"Move":{"what":{"Bound":"top"},"to":"Graveyard"}}]}}"#;
const PERMANENT: &str = r#"{"AnyOf":[{"Type":"Artifact"},{"Type":"Battle"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"},{"Type":"Planeswalker"}]}"#;
const PUT_WORTH: &str = r#"{"Stat":{"of":{"Bound":"put"},"stat":"ManaValue"}}"#;

#[rstest]
#[case::a_milled_permanent(
    &milled("", PERMANENT),
    "Mill four cards. You may put a permanent card from among them into your hand."
)]
#[case::among_the_milled_cards(
    &milled("", r#"{"Type":"Land"}"#),
    "Mill four cards. You may put a land card from among the milled cards into your hand."
)]
#[case::the_top_card_costs_life(
    &top_card(&format!(r#"{{"LoseLife":{{"amount":{PUT_WORTH}}}}}"#)),
    "At the beginning of your upkeep, reveal the top card of your library and put that card into your hand. You lose life equal to its mana value."
)]
#[case::no_card_put(
    &looked("put", "Eq"),
    "Look at the top five cards of your library. You may reveal a creature card from among them and put it into your hand. Put the rest on the bottom of your library in a random order. If you didn't put a card into your hand this way, draw a card."
)]
#[case::not_of_the_type(
    &chosen(r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"},{"Not":{"ChosenAs":"kind"}}]}}}"#),
    "Choose a creature type. Destroy all creatures that aren't of the chosen type."
)]
#[case::not_of_the_type_to_hand(
    &chosen(r#"{"Move":{"what":{"Each":[{"Type":"Creature"},{"Not":{"ChosenAs":"kind"}}]},"to":"Hand"}}"#),
    "Choose a creature type. Return all creatures that aren't of the chosen type to their owners' hands."
)]
#[case::all_but_the_chosen(
    &the_rest(r#"{"Type":"Creature"},"#),
    "Choose up to two creatures, then destroy the rest."
)]
#[case::two_players(
    r#"{"Activated":{"cost":"{2}{W}","targets":[{"what":"Player","bounds":{"min":2,"max":2}}],"effects":[{"Draw":{"who":{"Target":0}}}]}}"#,
    "{2}{W}: Two target players each draw a card."
)]
#[case::copies_of_each(
    r#"{"Triggered":{"when":{"Batch":{"ZoneChange":{"what":["Token",{"ControlledBy":"Opponents"}],"to":"Battlefield"}}},"limit":"OncePerTurn","effects":[{"CreateToken":{"token":{"CopyOf":{"of":"Triggering"}},"tapped":true}}]}}"#,
    "Whenever one or more tokens your opponents control enter, for each of them, create a tapped token that's a copy of it. This ability triggers only once each turn."
)]
#[case::the_commander_deals_it(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["Commander",{"ControlledBy":"You"}],"to":"Opponents","combat":true}},"effects":[{"DealDamage":{"source":"Dealer","to":{"PlayersWhere":{"who":"Opponents","test":{"Not":{"Among":"Triggering"}}}},"amount":"Triggering"}}]}}"#,
    "Whenever a commander you control deals combat damage to an opponent, it deals that much damage to each other opponent."
)]
#[case::a_creature_that_hits_you(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":[{"Type":"Creature"},{"In":"Battlefield"}],"to":"You"}},"effects":[{"Destroy":{"what":"Dealer"}}]}}"#,
    "Whenever a creature deals damage to you, destroy it."
)]
#[case::the_owners_graveyard(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Graveyard"}},"from":"Graveyard","effects":[{"Move":{"what":{"Each":[{"In":"Graveyard"},{"OwnedBy":{"OwnerOf":"This"}}]},"to":{"Library":{"place":"Shuffled"}}}}]}}"#,
    "When ~ is put into a graveyard from anywhere, its owner shuffles their graveyard into their library."
)]
#[case::revealed_top(
    &the_top(&format!(r#"{{"Reveal":{{"what":{{"Bound":"top"}}}}}},{}"#, if_land(r#"{"Continuous":{"affected":"This","mods":[{"AddKeyword":"Flying"}],"duration":"UntilEndOfTurn"}}"#))),
    "{2}: Reveal the top card of your library. If it's a land card, ~ gains flying until end of turn."
)]
#[case::top_land_into_play(
    &the_top(&if_land(r#"{"May":{"effects":[{"Move":{"what":{"Bound":"top"},"to":{"Battlefield":{}}}}]}}"#)),
    "{2}: Look at the top card of your library. If it's a land card, you may put it onto the battlefield."
)]
#[case::top_creature_or_away(
    &may_take("put", TO_GRAVEYARD),
    "{2}: Look at the top card of your library. If it's a creature card, you may reveal it and put it into your hand. If you don't put the card into your hand, you may put it into your graveyard."
)]
#[case::as_many_as_revealed(
    &revealed(RED_HAND, SHOWN),
    "Reveal any number of red cards in your hand. ~ deals X damage to any target, where X is the number of cards revealed this way."
)]
#[case::this_or_another(
    &dies(r#"{"Not":{"Subtype":"Zombie"}},{"Not":"Other"},{"Not":{"ControlledBy":"You"}}"#),
    "Whenever ~ or another Zombie you control dies, draw a card."
)]
#[case::returned_from_the_milled(
    &milled("", r#"{"Type":"Land"}"#),
    "Mill four cards, then you may return a land card from among them to your hand."
)]
#[case::a_card_milled_this_way(
    &milled("", r#"{"Type":"Land"}"#),
    "Mill four cards. You may put a land card milled this way into your hand."
)]
#[case::of_the_type_of_your_choice(
    &chosen(r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"},{"ChosenAs":"kind"}]}}}"#),
    "Destroy all creatures of the creature type of your choice."
)]
#[case::a_land_revealed_this_way(
    &the_top(&format!(r#"{{"Reveal":{{"what":{{"Bound":"top"}}}}}},{}"#, if_land(r#"{"Move":{"what":{"Bound":"top"},"to":{"Battlefield":{"tapped":true}}}}"#))),
    "{2}: Reveal the top card of your library. If a land card is revealed this way, put it onto the battlefield tapped."
)]
#[case::back_as_an_enchantment(
    &died(r#"{"Type":"Creature"}"#, r#"{"R6502BattlefieldAs":{"becomes":[{"SetTypes":["Enchantment"]}]}}"#),
    "When ~ dies, if it was a creature, return it to the battlefield under its owner's control. It's an enchantment."
)]
#[case::back_without_counters(
    &died(r#"{"Not":"HasAnyCounter"}"#, r#"{"Battlefield":{}}"#),
    "When ~ dies, if it had no counters on it, return it to the battlefield under its owner's control."
)]
#[case::another_target(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}},{"what":{"Another":{"what":{"Object":[{"Type":"Creature"}]},"earlier":[0]}}}],"effects":[{"MoveCounters":{"from":{"Target":0},"to":{"Target":1}}}]}}"#,
    "Move a counter from target creature onto another target creature."
)]
#[case::another_with_the_same_controller(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}},{"what":{"Another":{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":{"ControllerOf":{"Target":0}}}]},"earlier":[0]}}}],"effects":[{"MoveCounters":{"from":{"Target":0},"to":{"Target":1},"counter":"+1/+1"}}]}}"#,
    "Move a +1/+1 counter from target creature onto another target creature with the same controller."
)]
fn an_idiom_is_written_as_the_print_says_it(#[case] json: &str, #[case] text: &str) {
    let written = wordings(json);
    assert!(written.iter().any(|found| found == text), "{written:#?}");
}

#[rstest]
#[case::another_players_cards(&milled(r#""who":"Opponents","#, PERMANENT), "from among them")]
#[case::the_worth_of_another_card(
    &top_card(r#"{"LoseLife":{"amount":{"Stat":{"of":"This","stat":"ManaValue"}}}}"#),
    "its mana value"
)]
#[case::the_power_of_the_card(
    &top_card(&format!(r#"{{"LoseLife":{{"amount":{}}}}}"#, PUT_WORTH.replace("ManaValue", "Power"))),
    "mana value"
)]
#[case::a_card_was_put(&looked("put", "Ge"), "If you didn't put a card")]
#[case::nothing_of_the_rest(&looked("top", "Eq"), "If you didn't put a card")]
#[case::another_choice(
    &chosen(r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"},{"Not":{"ChosenAs":"other"}}]}}}"#),
    "chosen type"
)]
#[case::the_rest_of_all_permanents(&the_rest(""), "then destroy the rest")]
#[case::one_player(
    r#"{"Activated":{"cost":"{2}{W}","targets":[{"what":"Player"}],"effects":[{"Draw":{"who":{"Target":0}}}]}}"#,
    "Two target players"
)]
#[case::your_graveyard(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Graveyard"}},"from":"Graveyard","effects":[{"Move":{"what":{"Each":[{"In":"Graveyard"},{"OwnedBy":"You"}]},"to":{"Library":{"place":"Shuffled"}}}}]}}"#,
    "its owner shuffles"
)]
#[case::the_top_was_put(
    &may_take("top", TO_GRAVEYARD),
    "If you don't put"
)]
#[case::the_top_not_a_land(
    &the_top(&if_land(TO_GRAVEYARD).replace(r#""op":"Ge""#, r#""op":"Le""#)),
    "If it's a land card"
)]
#[case::cards_of_all_hands(
    &revealed(r#"{"Color":"Red"},{"In":"Hand"}"#, SHOWN),
    "in your hand"
)]
#[case::cards_not_shown(
    &revealed(RED_HAND, &SHOWN.replace("shown", "other")),
    "number of cards revealed this way"
)]
#[case::this_or_neither(
    &dies(r#"{"Subtype":"Zombie"},{"Not":"Other"},{"Not":{"ControlledBy":"You"}}"#),
    "another Zombie you control"
)]
#[case::back_with_other_types(
    &died(r#"{"Type":"Creature"}"#, r#"{"R6502BattlefieldAs":{"becomes":[{"AddType":"Enchantment"}]}}"#),
    "control. It's an enchantment."
)]
#[case::back_with_counters(&died(r#""HasAnyCounter""#, r#"{"Battlefield":{}}"#), "no counters")]
#[case::a_must_is_no_may(&milled("", r#"{"Type":"Land"}"#), "then return a land card")]
#[case::another_than_itself(r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}},{"what":{"Another":{"what":{"Object":[{"Type":"Creature"}]},"earlier":[1]}}}],"effects":[{"MoveCounters":{"from":{"Target":0},"to":{"Target":1}}}]}}"#, "another target")]
#[case::another_of_yours(r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}},{"what":{"Another":{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]},"earlier":[0]}}}],"effects":[{"MoveCounters":{"from":{"Target":0},"to":{"Target":1},"counter":"+1/+1"}}]}}"#, "with the same controller")]
fn a_near_miss_is_not(#[case] json: &str, #[case] never: &str) {
    let written = wordings(json);
    assert!(
        !written.iter().any(|found| found.contains(never)),
        "{written:#?}"
    );
}
