//! Goal: the wordings of parity, shields, piles and exiled cards in the table of small wordings (`czc_words`) are written
//! toward the printed clause; another player, object, zone, number, order or stat and one word less are refused, in the
//! clause and in the data.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};

#[rstest]
#[case::all_with_that_quality(
    r#"{"Spell":{"effects":[{"ChooseValue":{"kind":{"Options":["odd","even"]},"as":"parity"}},{"Exile":{"what":{"Each":[{"Type":"Creature"},{"Test":{"left":{"Sum":[{"Stat":{"of":"Candidate","stat":"ManaValue"}},{"Times":{"by":-2,"of":{"Quotient":{"of":{"Stat":{"of":"Candidate","stat":"ManaValue"}},"by":2,"up":false}}}}]},"op":"Eq","right":{"When":{"condition":{"ChosenWord":{"name":"parity","word":"odd"}},"then":1,"otherwise":0}}}}]}}}]}}"#,
    "Choose odd or even. Exile each creature with mana value of the chosen quality.",
    &[
        ("odd or even", "a color"),
        ("Exile each", "Destroy each"),
        ("mana value", "power"),
        ("chosen quality", "chosen type"),
    ],
    &[
        (r#""then":1,"otherwise":0"#, r#""then":0,"otherwise":1"#),
        (r#""by":-2"#, r#""by":-3"#),
        (r#""stat":"ManaValue"}},{"#, r#""stat":"Power"}},{"#),
    ],
)]
#[case::commanders_you_own(
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},"Commander",{"OwnedBy":"You"}]},"mods":[{"GrantAbility":{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":["This"],"to":"Battlefield"}},{"ZoneChange":{"what":["This"],"from":"Battlefield"}}]},"effects":[{"Draw":{}}]}}}]}}"#,
    r#"Commander creatures you own have "When this creature enters or leaves the battlefield, draw a card.""#,
    &[
        ("you own", "you control"),
        ("Commander creatures", "Creatures"),
        ("enters or leaves", "leaves"),
    ],
    &[
        (r#""Commander","#, ""),
        (r#"{"OwnedBy":"You"}"#, r#"{"ControlledBy":"You"}"#),
        (r#""Draw":{}"#, r#""Draw":{"count":2}"#),
    ],
)]
#[case::counter_shield(
    r#"{"Replacement":{"when":{"Damage":{"to":{"Each":["This",{"HasCounter":"+1/+1"}]}}},"by":{"PreventRemovingCounter":"+1/+1"}}}"#,
    "If damage would be dealt to this creature while it has a +1/+1 counter on it, prevent that damage and remove a +1/+1 counter from it.",
    &[
        ("while it has a +1/+1 counter on it", "if it has a -1/-1 counter on it"),
        ("while it has a", "while it has two"),
        ("remove a +1/+1", "put a +1/+1"),
        ("prevent that damage and ", ""),
    ],
    &[
        (r#""PreventRemovingCounter":"+1/+1""#, r#""PreventRemovingCounter":"-1/-1""#),
        (r#""HasCounter":"+1/+1""#, r#""HasCounter":"-1/-1""#),
        (r#""This",{"#, "{"),
    ],
)]
#[case::cards_in_its_controllers_graveyard(
    r#"{"Spell":{"effects":[{"Modal":{"modes":[{"targets":[{"what":{"Object":["Spell",{"Test":{"left":{"Stat":{"of":"Candidate","stat":"ManaValue"}},"op":"Le","right":{"Count":[{"In":"Graveyard"},{"OwnedBy":{"ControllerOf":"Candidate"}}]}}}]}}],"effects":[{"Counter":{"what":{"Target":0}}}]},{"targets":[{"what":{"Object":[{"Type":"Creature"},{"Test":{"left":{"Stat":{"of":"Candidate","stat":"ManaValue"}},"op":"Le","right":{"Count":[{"In":"Graveyard"},{"OwnedBy":{"ControllerOf":"Candidate"}}]}}}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]}]}}]}}"#,
    "Choose one —\n• Counter target spell with mana value less than or equal to the number of cards in its controller's graveyard.\n• Destroy target creature with mana value less than or equal to the number of cards in its controller's graveyard.",
    &[
        ("less than or equal", "greater than or equal"),
        ("its controller's graveyard", "your graveyard"),
        ("cards in its", "creature cards in its"),
    ],
    &[
        (r#""op":"Le""#, r#""op":"Lt""#),
        (r#"{"In":"Graveyard"}"#, r#"{"In":"Hand"}"#),
        (r#""stat":"ManaValue""#, r#""stat":"Power""#),
    ],
)]
#[case::the_rest_on_the_bottom(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"if":{"Compare":{"left":{"Sum":[{"Tallied":{"who":"You","what":"LifeGainedTotal"}},{"Tallied":{"who":"You","what":"LifeLost"}}]},"op":"Ge","right":1}},"effects":[{"LookAtTop":{"count":4,"as":"top"}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Le","to":3}}]},"count":{"min":0,"max":1},"as":"kept2"}},{"Reveal":{"what":{"Bound":"kept2"}}},{"Move":{"what":{"Bound":"kept2"},"to":"Hand"}},{"Move":{"what":{"Bound":"top"},"to":{"Library":{"place":"Bottom","order":"Random"}}}}]}}"#,
    "At the beginning of your end step, if you gained or lost life this turn, look at the top four cards of your library. You may reveal a creature card with power 3 or less from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
    &[
        ("You may reveal", "Reveal"),
        ("into your hand", "onto the battlefield"),
        ("on the bottom", "on the top"),
        (" in a random order", " in any order"),
        ("Put the rest", "Exile the rest"),
    ],
    &[
        (r#""min":0,"max":1"#, r#""min":1,"max":1"#),
        (r#""place":"Bottom""#, r#""place":"Top""#),
        (r#""to":"Hand""#, r#""to":"Graveyard""#),
    ],
)]
#[case::one_of_them_exiled(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":[{"Type":"Creature"},{"Is":"Attached"}],"to":"EachPlayer","combat":true}},"effects":[{"LookAtTop":{"count":"Triggering","as":"top"}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Not":{"Type":"Land"}}]},"count":{"min":0,"max":1},"as":"kept2"}},{"Exile":{"what":{"Bound":"kept2"},"as":"kept2_exiled"}},{"Move":{"what":{"Bound":"top"},"to":{"Library":{"place":"Bottom","order":"Random"}}}},{"Choose":{"from":{"Each":[{"Is":{"Bound":"kept2_exiled"}},{"In":"Exile"}]},"count":{"min":0,"max":1},"as":"picked4"}},{"CastFromZone":{"what":{"Bound":"picked4"},"free":true}}]}}"#,
    "Whenever equipped creature deals combat damage to a player, look at that many cards from the top of your library. You may exile a nonland card from among them. Put the rest on the bottom of your library in a random order. You may cast the exiled card without paying its mana cost.",
    &[
        ("may exile", "exile"),
        ("a nonland card", "a land card"),
        ("without paying its mana cost", "by paying its mana cost"),
        ("the exiled card", "a card from your hand"),
    ],
    &[
        (r#""free":true"#, r#""free":false"#),
        (r#""place":"Bottom""#, r#""place":"Top""#),
    ],
)]
#[case::a_reveal_and_a_choice(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"effects":[{"May":{"effects":[{"RemoveCounters":{"from":"This","counter":{"Other":"menace"}}},{"Reflexive":{"effects":[{"Reveal":{"what":{"Each":[{"In":"Hand"},{"OwnedBy":"Triggering"}]}}},{"Choose":{"from":{"Each":[{"In":"Hand"},{"OwnedBy":"Triggering"},{"Not":{"Type":"Land"}}]},"as":"card"}},{"Exile":{"what":{"Bound":"card"}}}]}}]}}]}}"#,
    "Whenever this creature deals combat damage to a player, you may remove a menace counter from it. When you do, that player reveals their hand and you choose a nonland card from it. Exile that card.",
    &[
        ("When you do", "If you do"),
        ("you choose", "they choose"),
        ("a nonland card", "a land card"),
        ("that player reveals", "you reveal"),
        ("you may remove", "remove"),
    ],
    &[
        (r#"{"OwnedBy":"Triggering"}"#, r#"{"OwnedBy":"You"}"#),
        (r#"{"Not":{"Type":"Land"}}"#, r#"{"Type":"Land"}"#),
    ],
)]
#[case::an_opponents_attack(
    r#"{"Triggered":{"when":{"Batch":{"Attacks":{"what":[{"Type":"Creature"},{"ControlledBy":"Opponents"},{"AttackingPlaneswalkerOf":"You"}]}}},"effects":[{"PutCounters":{"on":{"Each":[{"Type":"Planeswalker"},{"ControlledBy":"You"}]},"counter":"loyalty"}}]}}"#,
    "Whenever an opponent attacks one or more planeswalkers you control, put a loyalty counter on each planeswalker you control.",
    &[
        ("an opponent attacks", "a player attacks"),
        ("planeswalkers you control, put", "players, put"),
        ("one or more", "two or more"),
    ],
    &[
        (r#"{"ControlledBy":"Opponents"}"#, r#"{"ControlledBy":"You"}"#),
        (r#"{"AttackingPlaneswalkerOf":"You"}"#, r#"{"AttackingPlaneswalkerOf":"Opponents"}"#),
    ],
)]
#[case::no_draw_from_an_empty_library(
    r#"{"Replacement":{"when":{"Draw":{}},"by":"Prevent","condition":{"Compare":{"left":{"Count":[{"In":"Library"},{"OwnedBy":"You"}]},"op":"Eq","right":0}}}}"#,
    "If you would draw a card while your library has no cards in it, skip that draw instead.",
    &[
        ("your library", "your hand"),
        ("skip that draw", "draw two cards"),
        ("If you would", "If a player would"),
    ],
    &[
        (r#"{"In":"Library"}"#, r#"{"In":"Hand"}"#),
        (r#""right":0"#, r#""right":1"#),
        (r#""by":"Prevent""#, r#""by":{"Multiply":2}"#),
    ],
)]
#[case::all_but_the_bottom_card(
    r#"{"Loyalty":{"cost":{"Minus":12},"targets":[{"what":"Player"}],"effects":[{"ExileTop":{"who":{"Target":0},"count":{"Sum":[{"Count":[{"OwnedBy":{"Target":0}},{"In":"Library"}]},-1]},"as":"exiled"}}]}}"#,
    "−12: Exile all but the bottom card of target player's library.",
    &[
        ("bottom", "top"),
        ("target player's", "your"),
        ("−12", "−2"),
        ("Exile", "Mill"),
    ],
    &[
        ("-1]", "-2]"),
        (r#""Minus":12"#, r#""Minus":11"#),
    ],
)]
#[case::highest_life_total(
    r#"{"Static":{"affected":"This","mods":[{"SetPT":{"power":{"Sum":[20,{"Times":{"by":-1,"of":{"HighestLife":"EachPlayer"}}}]},"toughness":{"Sum":[20,{"Times":{"by":-1,"of":{"HighestLife":"EachPlayer"}}}]}}}],"defining":true}}"#,
    "~'s power and toughness are each equal to 20 minus the highest life total among players.",
    &[
        ("20 minus", "19 minus"),
        ("highest", "lowest"),
        ("among players", "among your opponents"),
    ],
    &[
        (r#""HighestLife":"EachPlayer""#, r#""HighestLife":"Opponents""#),
        (r#""by":-1"#, r#""by":-2"#),
    ],
)]
#[case::hand_size(
    r#"{"Rule":{"rule":{"MaxHandSize":{"who":"You","size":{"Counters":{"on":"This","counter":{"Other":"hour"}}}}}}}"#,
    "Your maximum hand size is equal to the number of hour counters on this enchantment.",
    &[
        ("Your maximum", "Each player's maximum"),
        ("hour", "time"),
        ("equal to", "reduced by"),
    ],
    &[
        (r#""who":"You""#, r#""who":"Opponents""#),
        (r#""Other":"hour""#, r#""Other":"time""#),
    ],
)]
#[case::mana_spent_twice(
    r#"{"Spell":{"effects":[{"GainLife":{"amount":{"Sum":[{"When":{"condition":{"ManaSpent":"Green"},"then":"X","otherwise":0}},{"When":{"condition":{"ManaSpent":"White"},"then":"X","otherwise":0}}]}}}]}}"#,
    "You gain X life if {G} was spent to cast this spell and X life if {W} was spent to cast this spell.",
    &[
        ("{G}", "{R}"),
        ("and X life", "or X life"),
        ("You gain", "You lose"),
    ],
    &[
        (r#""ManaSpent":"White""#, r#""ManaSpent":"Blue""#),
        (r#""then":"X""#, r#""then":1"#),
        (r#""otherwise":0"#, r#""otherwise":1"#),
    ],
)]
#[case::kept_from_untapping(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":[],"by":[{"Is":"Attached"}]}},"effects":[{"Continuous":{"affected":"Triggering","mods":["DoesntUntap"],"duration":"NextUntapStep"}}]}}"#,
    "Whenever equipped creature blocks a creature, that creature doesn't untap during its controller's next untap step.",
    &[
        ("blocks a creature", "becomes blocked by a creature"),
        ("next untap step", "untap steps"),
        ("doesn't untap", "untaps"),
    ],
    &[
        (r#""NextUntapStep""#, r#""Forever""#),
        (r#""Triggering""#, r#""Attached""#),
    ],
)]
#[case::caused_by_an_opponent(
    r#"{"Triggered":{"when":{"Caused":{"inner":{"ZoneChange":{"what":[{"Type":"Land"},{"OwnedBy":"You"}],"from":"Battlefield","to":"Graveyard"}},"by":"Opponents"}},"effects":[{"Move":{"what":"Triggering","to":{"Battlefield":{}}}}]}}"#,
    "Whenever a spell or ability an opponent controls causes a land to be put into your graveyard from the battlefield, return that card to the battlefield.",
    &[
        ("an opponent controls", "you control"),
        ("a land", "a creature"),
        ("to the battlefield", "to your hand"),
        ("your graveyard", "a graveyard"),
    ],
    &[
        (r#""by":"Opponents""#, r#""by":"You""#),
        (r#"{"Type":"Land"}"#, r#"{"Type":"Creature"}"#),
        (r#"{"OwnedBy":"You"}"#, r#"{"OwnedBy":"Opponents"}"#),
    ],
)]
#[case::exiled_cards_owner(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Not":"FaceDown"},{"In":"Exile"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":{"Library":{"place":"Shuffled"}}}}]}}"#,
    "When this creature enters, choose target face-up exiled card. Its owner shuffles it into their library.",
    &[
        ("face-up", "face-down"),
        ("Its owner shuffles", "You shuffle"),
        ("into their library", "on top of their library"),
    ],
    &[
        (r#"{"Not":"FaceDown"}"#, r#""FaceDown""#),
        (r#""Shuffled""#, r#""Bottom""#),
        (r#"{"In":"Exile"}"#, r#"{"In":"Graveyard"}"#),
    ],
)]
#[case::coin_of_a_clash(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Clash":{"win":[{"Discard":{"who":{"Target":0},"count":2}}],"lose":[{"Discard":{"who":{"Target":0}}}]}}]}}"#,
    "Clash with an opponent. If you win, target player discards two cards. Otherwise, that player discards a card.",
    &[
        ("If you win", "If you lose"),
        ("two cards", "three cards"),
        ("Otherwise, that player", "Otherwise, you"),
    ],
    &[
        (r#""count":2"#, r#""count":1"#),
        (r#""lose":[{"Discard":{"who":{"Target":0}}}]"#, r#""lose":[{"Discard":{}}]"#),
    ],
)]
#[case::nothing_regenerates(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"Not":{"Color":"Black"}}]}},{"what":{"Object":[{"Type":"Land"}]}}],"effects":[{"Together":{"effects":[{"Destroy":{"what":{"Target":0},"regenerate":false}},{"Destroy":{"what":{"Target":1},"regenerate":false}}]}}]}}"#,
    "Destroy target nonblack creature and target land. They can't be regenerated.",
    &[
        ("They can't be regenerated.", ""),
        ("and target land", "or target land"),
        ("nonblack", "black"),
    ],
    &[
        (r#""regenerate":false"#, r#""regenerate":true"#),
    ],
)]
#[case::an_ability_that_costs_less(
    r#"{"CostModifier":{"applies_to":[{"Subtype":"Equipment"},{"ControlledBy":"You"}],"change":"Reduce","mana":"{1}","activating":"Every","targeting":["This"]}}"#,
    "Activated abilities of Equipment you control that target this creature cost {1} less to activate.",
    &[
        ("{1} less", "{1} more"),
        ("target this creature", "target a creature"),
        ("you control", "your opponents control"),
    ],
    &[
        (r#""change":"Reduce""#, r#""change":"Increase""#),
        (r#""mana":"{1}""#, r#""mana":"{2}""#),
    ],
)]
fn near_misses_are_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
