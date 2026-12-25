//! Goal: an ability of many parts is written toward its printed clause: a thing made, chosen or milled is "it" or "that
//! card" only while the words can mean nothing else, a number a step made is counted from that step alone, a step that
//! hangs on another is said inside it, and modes keep to their own targets; another player, object, zone, number, time or
//! order, and a clause with one word less or more, is refused.
use rstest::rstest;

use super::*;
use crate::ability::Ability;

/// The ability of a JSON text.
fn ability(json: &str) -> Ability {
    serde_json::from_str(json).unwrap_or_else(|error| panic!("{error}: {json}"))
}

#[rstest]
#[case::a_token_made_before(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Skeleton","colors":["Black"],"types":["Creature"],"subtypes":["Skeleton"],"power":2,"toughness":1}},"as":"token"}},{"Suspect":{"what":{"Bound":"token"}}}]}}"#,
    "When this creature enters, create a 2/1 black Skeleton creature token and suspect it.",
    &[
        "When this creature dies, create a 2/1 black Skeleton creature token and suspect it.",
        "When this creature enters, create a 2/2 black Skeleton creature token and suspect it.",
        "When this creature enters, create a 2/1 black Skeleton creature token and suspect ~.",
        "When this creature enters, create a 2/1 black Skeleton creature token and you may suspect it.",
        "When this creature enters, create a 2/1 black Skeleton creature token.",
    ],
    &[
        (r#"{"Suspect":{"what":{"Bound":"token"}}}"#, r#"{"Tap":{"what":{"Bound":"token"}}}"#),
        (r#"{"Suspect":{"what":{"Bound":"token"}}}"#, r#"{"Suspect":{"what":"This"}}"#),
    ],
)]
#[case::damage_of_a_target_named_first(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}},{"DealDamage":{"source":{"Target":0},"to":{"Target":1},"amount":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#,
    "Put a +1/+1 counter on target creature you control. Then that creature deals damage equal to its power to target creature an opponent controls.",
    &[
        "Put a +1/+1 counter on target creature an opponent controls. Then that creature deals damage equal to its power to target creature you control.",
        "Put a +1/+1 counter on target creature you control. Then that creature deals damage equal to its toughness to target creature an opponent controls.",
        "Put a +1/+1 counter on target creature you control. Then ~ deals damage equal to its power to target creature an opponent controls.",
        "Put a +1/+1 counter on target creature you control. Then that creature deals damage equal to its power to target creature.",
    ],
    &[
        (r#""source":{"Target":0}"#, r#""source":{"Target":1}"#),
        (r#""of":{"Target":0}"#, r#""of":{"Target":1}"#),
        (r#""on":{"Target":0}"#, r#""on":{"Target":1}"#),
        (r#""source":{"Target":0},"#, ""),
    ],
)]
#[case::cards_a_step_moved(
    r#"{"Spell":{"effects":[{"Draw":{"count":{"Count":[{"OwnedBy":"You"},{"In":"Hand"}]},"as":"drawn"}},{"Discard":{"count":{"Bound":"drawn~moved"}}}]}}"#,
    "Draw cards equal to the number of cards in your hand, then discard a card for each card drawn this way.",
    &[
        "Draw cards equal to the number of cards in your hand, then discard a card.",
        "Draw cards equal to the number of cards in your graveyard, then discard a card for each card drawn this way.",
        "Draw cards equal to the number of cards in your hand, then discard a card for each card drawn this turn.",
        "Draw cards equal to the number of cards in your hand, then each player discards a card for each card drawn this way.",
    ],
    &[
        (r#"{"Bound":"drawn~moved"}"#, r#"{"Count":[{"OwnedBy":"You"},{"In":"Hand"}]}"#),
        (r#"{"In":"Hand"}"#, r#"{"In":"Library"}"#),
    ],
)]
#[case::the_player_of_a_choice(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"targets":[{"what":"Opponent"}],"effects":[{"Choose":{"who":{"Target":0},"from":{"Each":[{"In":"Hand"},{"OwnedBy":{"Target":0}}]},"as":"picked"}},{"Move":{"what":{"Bound":"picked"},"to":{"Library":{"place":"Top"}}}}]}}"#,
    "When ~ dies, target opponent puts a card from their hand on top of their library.",
    &[
        "When ~ dies, target player puts a card from their hand on top of their library.",
        "When ~ dies, target opponent puts a card from your hand on top of their library.",
        "When ~ dies, target opponent puts a card from their hand on the bottom of their library.",
        "When ~ dies, target opponent puts a card from their graveyard on top of their library.",
        "When ~ dies, put a card from target opponent's hand on top of their library.",
        "When ~ enters, target opponent puts a card from their hand on top of their library.",
    ],
    &[
        (r#""who":{"Target":0},"#, ""),
        (r#""OwnedBy":{"Target":0}"#, r#""OwnedBy":"You""#),
        (r#""Top""#, r#""Bottom""#),
    ],
)]
#[case::exiled_until_the_next_end_step(
    r#"{"Activated":{"cost":[{"Mana":"{2}"},"SacrificeSelf"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Move":{"what":{"Bound":"exiled"},"to":{"Battlefield":{}}}}]}}]}}"#,
    "{2}, Sacrifice this artifact: Exile target creature. Return the exiled card to the battlefield under its owner's control at the beginning of the next end step.",
    &[
        "{2}, Sacrifice this artifact: Exile target creature. Return the exiled card to the battlefield under your control at the beginning of the next end step.",
        "{2}, Sacrifice this artifact: Exile target creature. Return the exiled card to the battlefield under its owner's control at the beginning of your next end step.",
        "{2}, Sacrifice this artifact: Exile target creature. Return the exiled card to the battlefield tapped under its owner's control at the beginning of the next end step.",
        "{2}, Sacrifice this artifact: Exile target creature. Return the exiled card to the battlefield under its owner's control.",
        "{3}, Sacrifice this artifact: Exile target creature. Return the exiled card to the battlefield under its owner's control at the beginning of the next end step.",
    ],
    &[
        (r#"{"step":"End"}"#, r#"{"step":"Upkeep"}"#),
        (r#""Battlefield":{}"#, r#""Battlefield":{"under":"You"}"#),
    ],
)]
#[case::unless_a_player_pays(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"Pay":{"who":"Triggering","cost":[{"PayLife":2}],"unpaid":[{"Choose":{"who":"Triggering","from":{"Each":[{"ControlledBy":"Triggering"}]},"as":"picked"}},{"Move":{"what":{"Bound":"picked"},"to":"Hand"}}]}}]}}"#,
    "At the beginning of each player's upkeep, that player returns a permanent they control to its owner's hand unless they pay 2 life.",
    &[
        "At the beginning of your upkeep, that player returns a permanent they control to its owner's hand unless they pay 2 life.",
        "At the beginning of each player's upkeep, that player returns a permanent you control to its owner's hand unless they pay 2 life.",
        "At the beginning of each player's upkeep, that player returns a permanent they control to its owner's hand unless they pay 3 life.",
        "At the beginning of each player's upkeep, that player returns a permanent they control to its owner's hand unless you pay 2 life.",
        "At the beginning of each player's upkeep, that player returns a permanent they control to its owner's hand. If they do, they pay 2 life.",
        "At the beginning of each player's upkeep, that player returns a creature they control to its owner's hand unless they pay 2 life.",
    ],
    &[
        (r#""unpaid""#, r#""paid""#),
        (r#"{"who":"Triggering","cost""#, r#"{"cost""#),
        (r#"{"ControlledBy":"Triggering"}"#, r#"{"ControlledBy":"You"}"#),
    ],
)]
#[case::when_you_do(
    r#"{"Spell":{"effects":[{"Draw":{"count":2}},{"May":{"effects":[{"Discard":{"count":2,"as":"discarded"}},{"Reflexive":{"effects":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"}]},"amount":{"Greatest":{"of":[{"Is":{"Bound":"discarded"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]}],"stat":"ManaValue"}}}}]}}]}}]}}"#,
    "Draw two cards. Then you may discard two cards. When you do, ~ deals X damage to each creature, where X is the greatest mana value among cards discarded this way.",
    &[
        "Draw two cards. Then discard two cards. When you do, ~ deals X damage to each creature, where X is the greatest mana value among cards discarded this way.",
        "Draw two cards. Then you may discard two cards. ~ deals X damage to each creature, where X is the greatest mana value among cards discarded this way.",
        "Draw two cards. Then you may discard two cards. When you do, ~ deals X damage to each creature, where X is the greatest mana value among cards drawn this way.",
        "Draw two cards. Then you may discard two cards. When you do, ~ deals X damage to each player, where X is the greatest mana value among cards discarded this way.",
        "Draw two cards. Then you may discard two cards. When you do, ~ deals X damage to each creature, where X is the total mana value of cards discarded this way.",
    ],
    &[
        (r#""ManaValue""#, r#""Power""#),
        (r#"{"Type":"Creature"}"#, r#"{"Type":"Artifact"}"#),
    ],
)]
#[case::a_revealed_hand(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":"Opponent"}],"effects":[{"Reveal":{"what":{"Each":[{"In":"Hand"},{"OwnedBy":{"Target":0}}]}}},{"Choose":{"from":{"Each":[{"In":"Hand"},{"OwnedBy":{"Target":0}},{"Not":{"Type":"Land"}}]},"as":"card"}},{"Exile":{"what":{"Bound":"card"},"duration":"WhileSourceOnBattlefield"}}]}}"#,
    "When this creature enters, target opponent reveals their hand and you choose a nonland card from it. Exile that card until this creature leaves the battlefield.",
    &[
        "When this creature enters, target opponent reveals their hand and you choose a card from it. Exile that card until this creature leaves the battlefield.",
        "When this creature enters, target opponent reveals their hand and chooses a nonland card from it. Exile that card until this creature leaves the battlefield.",
        "When this creature enters, target opponent reveals their hand and you choose a nonland card from it. Exile that card.",
        "When this creature enters, target opponent reveals their library and you choose a nonland card from it. Exile that card until this creature leaves the battlefield.",
        "When this creature enters, reveal your hand and you choose a nonland card from it. Exile that card until this creature leaves the battlefield.",
    ],
    &[
        (r#"{"Choose":{"from""#, r#"{"Choose":{"who":{"Target":0},"from""#),
        (r#","duration":"WhileSourceOnBattlefield""#, ""),
        (r#",{"Not":{"Type":"Land"}}"#, r#",{"Not":{"Type":"Creature"}}"#),
    ],
)]
#[case::what_is_not_chosen(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"LookAtTop":{"who":{"Target":0},"count":4,"as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"Choose":{"from":{"Bound":"top"},"count":{"min":2,"max":2},"as":"kept2","rest_as":"rest3"}},{"Move":{"what":{"Bound":"kept2"},"to":"Graveyard"}},{"Move":{"what":{"Bound":"rest3"},"to":{"Library":{"place":"Top","order":"Chosen"}}}}]}}"#,
    "Target player reveals the top four cards of their library. You choose two of those cards and put them into that player's graveyard. Put the rest on top of their library in any order.",
    &[
        "Target player reveals the top four cards of their library. You choose one of those cards and put it into that player's graveyard. Put the rest on top of their library in any order.",
        "Target player reveals the top four cards of their library. You choose two of those cards and put them into that player's graveyard. Put the rest on the bottom of their library in any order.",
        "Target player reveals the top four cards of their library. You choose two of those cards and put them into that player's hand. Put the rest on top of their library in any order.",
        "Target player reveals the top four cards of their library. They choose two of those cards and put them into that player's graveyard. Put the rest on top of their library in any order.",
        "Target player looks at the top four cards of their library. You choose two of those cards and put them into that player's graveyard. Put the rest on top of their library in any order.",
    ],
    &[
        (r#"{"Move":{"what":{"Bound":"rest3"}"#, r#"{"Move":{"what":{"Bound":"kept2"}"#),
        (r#"{"Reveal":{"what":{"Bound":"top"}}},"#, ""),
        (r#"{"Bound":"rest3"},"to":{"Library":{"place":"Top""#, r#"{"Bound":"rest3"},"to":{"Library":{"place":"Bottom""#),
    ],
)]
#[case::modes_with_their_own_targets(
    r#"{"Spell":{"effects":[{"Modal":{"modes":[{"targets":[{"what":"Opponent"}],"effects":[{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}}},{"Draw":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":{"Target":0}}]}}}]},{"effects":[{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"as":"discarded"}},{"Draw":{"count":{"Count":[{"Is":{"Bound":"discarded"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]}]}}}]}]}}]}}"#,
    "Choose one —\n• Discard your hand, then draw cards equal to the number of cards in target opponent's hand.\n• Discard your hand, then draw cards equal to the number of cards discarded this way.",
    &[
        "Choose two —\n• Discard your hand, then draw cards equal to the number of cards in target opponent's hand.\n• Discard your hand, then draw cards equal to the number of cards discarded this way.",
        "Choose one —\n• Discard your hand, then draw cards equal to the number of cards discarded this way.\n• Discard your hand, then draw cards equal to the number of cards in target opponent's hand.",
        "Choose one —\n• Discard your hand, then draw cards equal to the number of cards in target opponent's hand.",
        "Choose one —\n• Discard your hand, then draw cards equal to the number of cards in target player's hand.\n• Discard your hand, then draw cards equal to the number of cards discarded this way.",
    ],
    &[(r#"{"Bound":"discarded"}"#, r#"{"Target":0}"#), (r#"{"what":"Opponent"}"#, r#"{"what":"Player"}"#)],
)]
#[case::from_among_milled_cards(
    r#"{"Spell":{"effects":[{"Mill":{"count":7,"as":"milled"}},{"Choose":{"from":{"Each":[{"AnyOf":[{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"}]},{"Is":{"Bound":"milled"}},{"AnyOf":[{"In":"Graveyard"},{"In":"Exile"}]},{"OwnedBy":"You"}]},"as":"picked2"}},{"Move":{"what":{"Bound":"picked2"},"to":{"Battlefield":{}}}}]}}"#,
    "Mill seven cards. Then put a creature, enchantment, or land card from among the milled cards onto the battlefield.",
    &[
        "Mill seven cards. Then put a creature, enchantment, or land card from your graveyard onto the battlefield.",
        "Mill seven cards. Then put a creature or land card from among the milled cards onto the battlefield.",
        "Mill seven cards. Then you may put a creature, enchantment, or land card from among the milled cards onto the battlefield.",
        "Mill seven cards. Then put a creature, enchantment, or land card from among the milled cards into your hand.",
        "Mill seven cards. Then put a creature, enchantment, or land card from among the milled cards onto the battlefield tapped.",
    ],
    &[(r#"{"Is":{"Bound":"milled"}},"#, "")],
)]
#[case::if_you_do(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat","whose":"You"}},"effects":[{"May":{"effects":[{"Discard":{}}]}},{"If":{"condition":"Performed","then":[{"Choose":{"from":{"Each":[{"Type":"Creature"}]},"as":"chosen"}},{"DelayedTrigger":{"when":{"DealsDamage":{"source":[{"Is":{"Bound":"chosen"}}],"to":"EachPlayer","combat":true}},"once":false,"this_turn":true,"effects":[{"Draw":{"count":2}}]}}]}}]}}"#,
    "At the beginning of combat on your turn, you may discard a card. If you do, choose a creature. Whenever that creature deals combat damage to a player this turn, you draw two cards.",
    &[
        "At the beginning of combat on your turn, you may discard a card. Choose a creature. Whenever that creature deals combat damage to a player this turn, you draw two cards.",
        "At the beginning of combat on your turn, you may discard a card. If you don't, choose a creature. Whenever that creature deals combat damage to a player this turn, you draw two cards.",
        "At the beginning of combat on your turn, you may discard a card. If you do, choose a creature. Whenever that creature deals damage to a player this turn, you draw two cards.",
        "At the beginning of combat on your turn, you may discard a card. If you do, choose a creature. Whenever that creature deals combat damage to an opponent this turn, you draw two cards.",
        "At the beginning of combat on your turn, you may discard a card. If you do, choose a creature. When that creature deals combat damage to a player this turn, you draw two cards.",
        "At the beginning of combat on each player's turn, you may discard a card. If you do, choose a creature. Whenever that creature deals combat damage to a player this turn, you draw two cards.",
    ],
    &[
        (r#""once":false,"#, ""),
        (r#""this_turn":true,"#, ""),
        (r#","combat":true"#, ""),
    ],
)]
#[case::a_choice_after_an_unrelated_step(
    r#"{"Spell":{"effects":[{"Incubate":{"count":2}},{"Choose":{"from":{"Each":[{"Subtype":"Incubator"},"Token",{"ControlledBy":"You"}]},"as":"incubator"}},{"Transform":{"what":{"Bound":"incubator"}}}]}}"#,
    "Incubate 2, then transform an Incubator token you control.",
    &[
        "Incubate 3, then transform an Incubator token you control.",
        "Incubate 2, then transform an Incubator token.",
        "Transform an Incubator token you control, then incubate 2.",
        "Incubate 2, then transform each Incubator token you control.",
    ],
    &[(
        r#"{"Incubate":{"count":2}},{"Choose":{"from":{"Each":[{"Subtype":"Incubator"},"Token",{"ControlledBy":"You"}]},"as":"incubator"}}"#,
        r#"{"Choose":{"from":{"Each":[{"Subtype":"Incubator"},"Token",{"ControlledBy":"You"}]},"as":"incubator"}},{"Incubate":{"count":2}}"#,
    )],
)]
#[case::creatures_that_block_it(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"]}},"effects":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"},{"Blocks":"This"}]},"amount":1}}]}}"#,
    "Whenever this creature becomes blocked, it deals 1 damage to each creature blocking it.",
    &[
        "Whenever this creature becomes blocked, it deals 1 damage to each creature.",
        "Whenever this creature becomes blocked, it deals 1 damage to each creature blocked by it.",
        "Whenever this creature becomes blocked, it deals 1 damage to each blocking creature.",
        "Whenever this creature blocks, it deals 1 damage to each creature blocking it.",
    ],
    &[(r#"{"Blocks":"This"}"#, r#"{"BlockedBy":"This"}"#)],
)]
#[case::counters_on_a_token_made_before(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Fractal","colors":["Green","Blue"],"types":["Creature"],"subtypes":["Fractal"],"power":0,"toughness":0}},"as":"token"}},{"PutCounters":{"on":{"Bound":"token"},"counter":"+1/+1","count":"X"}},{"Attach":{"what":"This","to":{"Bound":"token"}}}]}}"#,
    "When this Equipment enters, create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on it and attach this Equipment to it.",
    &[
        "When this Equipment enters, create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on this Equipment and attach this Equipment to it.",
        "When this Equipment enters, create a 0/0 green and blue Fractal creature token. Put a +1/+1 counter on it and attach this Equipment to it.",
    ],
    &[
        (r#""on":{"Bound":"token"}"#, r#""on":"This""#),
        (r#""on":{"Bound":"token"}"#, r#""on":"Triggering""#),
    ],
)]
#[case::the_power_of_what_was_sacrificed(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Sacrifice":{"who":{"ControllerOf":{"Target":0}},"filter":[{"Is":{"Target":0}}]}},{"CreateToken":{"who":{"ControllerOf":{"Target":0}},"token":{"Custom":{"name":"Elf Warrior","colors":["Green","White"],"types":["Creature"],"subtypes":["Elf","Warrior"],"power":1,"toughness":1}},"count":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#,
    "Target creature's controller sacrifices it, then creates X 1/1 green and white Elf Warrior creature tokens, where X is that creature's power.",
    &[
        "Target creature's controller sacrifices it, then creates X 1/1 green and white Elf Warrior creature tokens, where X is that creature's toughness.",
        "Target creature's controller sacrifices it. You create X 1/1 green and white Elf Warrior creature tokens, where X is that creature's power.",
        "Target player sacrifices a creature, then creates X 1/1 green and white Elf Warrior creature tokens, where X is that creature's power.",
    ],
    &[
        (r#""of":{"Target":0}"#, r#""of":"This""#),
        (r#""who":{"ControllerOf":{"Target":0}},"token""#, r#""token""#),
    ],
)]
#[case::several_changes_of_what_it_is_attached_to(
    r#"{"Static":{"affected":"Attached","mods":["CantAttack","CantBlock",{"ModifyPT":{"power":2,"toughness":0}},{"GrantAbility":{"Activated":{"cost":"{4}","effects":[{"Draw":{}}]}}}]}}"#,
    "Enchanted creature can't attack or block, gets +2/+0, and has \"{4}: Draw a card.\"",
    &[
        "Enchanted creature can't attack, gets +2/+0, and has \"{4}: Draw a card.\"",
        "Enchanted creature can't attack or block and has \"{4}: Draw a card.\"",
        "Enchanted creature can't attack or block, gets +2/+0, and has \"{3}: Draw a card.\"",
        "Enchanted creature gets +2/+0 and has \"{4}: Draw a card.\"",
        "~ can't attack or block, gets +2/+0, and has \"{4}: Draw a card.\"",
        "Creatures you control can't attack or block, get +2/+0, and have \"{4}: Draw a card.\"",
    ],
    &[
        (r#""CantBlock","#, ""),
        (r#""Attached""#, r#""This""#),
        (r#""power":2"#, r#""power":1"#),
        (r#""CantAttack","#, r#""LoseAbilities","CantAttack","#),
    ],
)]
#[case::changes_under_a_condition(
    r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":2,"toughness":2}},{"AddKeyword":"Trample"},{"GrantAbility":{"Activated":{"cost":"{R}","effects":[{"Draw":{}}]}}}],"condition":{"Matches":{"subject":"This","selector":[{"HasAttached":[{"Subtype":"Aura"}]}]}}}}"#,
    "As long as this creature is enchanted, it gets +2/+2, has trample, and has \"{R}: Draw a card.\"",
    &[
        "As long as this creature is equipped, it gets +2/+2, has trample, and has \"{R}: Draw a card.\"",
        "As long as this creature is enchanted, it gets +2/+2 and has \"{R}: Draw a card.\"",
        "As long as this creature is enchanted, it gets +2/+2, has flying, and has \"{R}: Draw a card.\"",
        "This creature gets +2/+2, has trample, and has \"{R}: Draw a card.\"",
    ],
    &[
        (r#""Aura""#, r#""Equipment""#),
        (r#""affected":"This""#, r#""affected":"Attached""#),
        (r#"{"AddKeyword":"Trample"},"#, ""),
    ],
)]
#[case::a_creature_dealt_damage(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":[{"Subtype":"Warrior"},{"ControlledBy":"You"}],"to":{"Each":[{"Type":"Creature"}]},"combat":true}},"effects":[{"Bind":{"what":"Triggering","as":"event"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"EndCombat"}},"effects":[{"Destroy":{"what":{"Bound":"event"}}}]}}]}}"#,
    "Whenever a Warrior you control deals combat damage to a creature, destroy that creature at end of combat.",
    &[
        "Whenever a Warrior you control deals damage to a creature, destroy that creature at end of combat.",
        "Whenever a Warrior you control deals combat damage to a creature, destroy ~ at end of combat.",
        "Whenever a Warrior you control deals combat damage to a creature, destroy that creature at the beginning of the next end step.",
    ],
    &[
        (r#""what":"Triggering""#, r#""what":"Dealer""#),
        (r#""what":"Triggering""#, r#""what":"This""#),
        (r#""EndCombat""#, r#""End""#),
    ],
)]
#[case::the_creature_that_blocks_it(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"],"by":[{"Type":"Creature"}]}},"effects":[{"LoseLife":{"who":{"ControllerOf":"Dealer"},"amount":2}},{"GainLife":{"amount":2}}]}}"#,
    "Whenever this creature becomes blocked by a creature, that creature's controller loses 2 life and you gain 2 life.",
    &[
        "Whenever this creature blocks a creature, that creature's controller loses 2 life and you gain 2 life.",
        "Whenever this creature becomes blocked by a creature, you lose 2 life and you gain 2 life.",
        "Whenever this creature becomes blocked by a creature, that creature's controller loses 2 life and gains 2 life.",
    ],
    &[
        (r#""ControllerOf":"Dealer""#, r#""ControllerOf":"This""#),
        (r#""ControllerOf":"Dealer""#, r#""ControllerOf":"Triggering""#),
        (r#""ControllerOf":"Dealer""#, r#""OwnerOf":"Dealer""#),
    ],
)]
#[case::as_many_as_were_discarded(
    r#"{"Spell":{"effects":[{"Discard":{"count":2,"optional":true,"as":"gone"}},{"Draw":{"count":{"Count":[{"Is":{"Bound":"gone"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]}]}}}]}}"#,
    "Discard up to two cards, then draw that many cards.",
    &[
        "Discard two cards, then draw that many cards.",
        "Discard up to three cards, then draw that many cards.",
        "Discard up to two cards, then draw two cards.",
        "Target player discards up to two cards, then draws that many cards.",
    ],
    &[
        (r#","optional":true"#, ""),
        (r#"{"In":"Library"},{"In":"Graveyard"}"#, r#"{"In":"Library"},{"In":"Library"}"#),
        (r#""Discard":{"#, r#""Discard":{"random":true,"#),
    ],
)]
#[case::a_player_who_goes_on(
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"LoseLife":{"who":{"Target":0},"amount":3}},{"Choose":{"who":{"Target":0},"from":{"Each":[{"In":"Hand"},{"OwnedBy":{"Target":0}}]},"as":"picked"}},{"Move":{"what":{"Bound":"picked"},"to":{"Library":{"place":"Top"}}}}]}}"#,
    "Target opponent loses 3 life and puts a card from their hand on top of their library.",
    &[
        "Target opponent loses 3 life and you put a card from your hand on top of your library.",
        "Target opponent loses 3 life and you put a card from their hand on top of their library.",
        "Target player loses 3 life and puts a card from their hand on top of their library.",
    ],
    &[
        (r#""Choose":{"who":{"Target":0},"#, r#""Choose":{"#),
        (r#""OwnedBy":{"Target":0}"#, r#""OwnedBy":"You""#),
    ],
)]
fn an_ability_is_written_toward_its_clause(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] others: &[&str],
    #[case] edits: &[(&str, &str)],
) {
    assert!(clx_says(&ability(data), clause), "refused: {clause}");
    let without_end = clause.trim_end_matches('.');
    let (short, _) = without_end.rsplit_once(' ').unwrap_or_default();
    assert!(!clx_says(&ability(data), short), "one word less: {short}");
    let longer = format!("{clause} Draw a card.");
    assert!(
        !clx_says(&ability(data), &longer),
        "one step more: {longer}"
    );
    for other in others {
        assert!(!clx_says(&ability(data), other), "accepted: {other}");
    }
    for (from, to) in edits {
        assert!(data.contains(from), "no such part: {from}");
        let near = data.replacen(from, to, 1);
        assert!(!clx_says(&ability(&near), clause), "accepted: {near}");
    }
}

/// Every number of the data and of the clause must be the same one.
#[rstest]
fn a_number_is_said_as_it_is(#[values(1, 2, 3, 5)] done: u64, #[values(1, 2, 3, 5)] said: u64) {
    let data = format!(
        r#"{{"Triggered":{{"when":{{"Attacks":{{"what":["This"]}}}},"effects":[{{"CreateToken":{{"token":{{"Named":"treasure"}},"as":"made"}}}},{{"Continuous":{{"affected":"This","mods":[{{"ModifyPT":{{"power":{done},"toughness":0}}}}],"duration":"UntilEndOfTurn"}}}},{{"Tap":{{"what":{{"Bound":"made"}}}}}}]}}}}"#
    );
    let clause = format!(
        "Whenever ~ attacks, create a Treasure token. ~ gets +{said}/+0 until end of turn. Tap that token."
    );
    assert_eq!(clx_says(&ability(&data), &clause), done == said, "{clause}");
}

/// After a second thing is named "it" is the last one, so the first needs a word of its own.
#[rstest]
#[case(
    "Bound\":\"second",
    "Create a Food token. Create a Treasure token. Tap it.",
    true
)]
#[case(
    "Bound\":\"first",
    "Create a Food token. Create a Treasure token. Tap it.",
    false
)]
#[case(
    "Bound\":\"second",
    "Create a Food token. Create a Treasure token. Tap that Treasure.",
    true
)]
#[case(
    "Bound\":\"first",
    "Create a Food token. Create a Treasure token. Tap that Treasure.",
    false
)]
fn it_is_the_last_thing_named(#[case] name: &str, #[case] clause: &str, #[case] says: bool) {
    let data = format!(
        r#"{{"Spell":{{"effects":[{{"CreateToken":{{"token":{{"Named":"food"}},"as":"first"}}}},{{"CreateToken":{{"token":{{"Named":"treasure"}},"as":"second"}}}},{{"Tap":{{"what":{{"{name}"}}}}}}]}}}}"#
    );
    assert_eq!(clx_says(&ability(&data), clause), says, "{data}");
}

/// A Role token is named alone, so it is refused as soon as it does anything but what the rules say of that Role.
#[rstest]
#[case(
    "Monster",
    r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":"Trample"}]}}"#
)]
#[case(
    "Royal",
    r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":{"Ward":"{1}"}}]}}"#
)]
#[case(
    "Cursed",
    r#"{"Static":{"affected":"Attached","mods":[{"SetPT":{"power":1,"toughness":1}}]}}"#
)]
#[case(
    "Virtuous",
    r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Enchantment"},{"ControlledBy":"You"}]},"toughness":{"Count":[{"Type":"Enchantment"},{"ControlledBy":"You"}]}}}]}}"#
)]
fn a_role_does_what_the_rules_say(#[case] name: &str, #[case] does: &str) {
    let data = |name: &str, does: &str, target: &str| {
        format!(
            r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{{"Type":"Creature"}},{{"ControlledBy":"{target}"}}]}}}}],"effects":[{{"R6602CreateAttached":{{"token":{{"Custom":{{"name":"{name}","types":["Enchantment"],"subtypes":["Aura","Role"],"abilities":[{{"Keyword":{{"Enchant":[{{"Type":"Creature"}}]}}}},{does}]}}}},"to":{{"Target":0}}}}}}]}}}}"#
        )
    };
    let clause = format!("Create a {name} Role token attached to target creature you control.");
    let right = data(name, does, "You");
    assert!(clx_says(&ability(&right), &clause), "{right}");
    let others = [
        "Monster",
        "Royal",
        "Cursed",
        "Virtuous",
        "Wicked",
        "Sorcerer",
        "Young Hero",
    ];
    for other in others.into_iter().filter(|other| *other != name) {
        let near = data(other, does, "You");
        assert!(!clx_says(&ability(&near), &clause), "{near}");
        let near = near.replacen(&format!("\"name\":\"{other}\""), "\"name\":\"Role\"", 1);
        assert!(!clx_says(&ability(&near), &clause), "{near}");
        let clause = clause.replace(name, other);
        assert!(!clx_says(&ability(&right), &clause), "{clause}");
    }
    let near = data(name, does, "Opponents");
    assert!(!clx_says(&ability(&near), &clause), "{near}");
    let near = data(name, &format!(r#"{does},{{"Keyword":"Flash"}}"#), "You");
    assert!(!clx_says(&ability(&near), &clause), "{near}");
}

/// Who sacrifices, plays or creates is said as the data says it.
#[rstest]
fn an_event_names_who_does_it(
    #[values("You", "Opponents")] done: &str,
    #[values("You", "Opponents")] said: &str,
    #[values("artifact", "creature")] kind: &str,
) {
    let data = format!(
        r#"{{"Triggered":{{"when":{{"Sacrificed":{{"what":[{{"Type":"Artifact"}},{{"ControlledBy":"{done}"}}]}}}},"effects":[{{"DealDamage":{{"to":"EachPlayer","amount":2}}}}]}}}}"#
    );
    let who = if said == "You" {
        "you sacrifice"
    } else {
        "an opponent sacrifices"
    };
    let clause = format!("Whenever {who} an {kind}, ~ deals 2 damage to each player.");
    let says = done == said && kind == "artifact";
    assert_eq!(clx_says(&ability(&data), &clause), says, "{clause}");
}

/// "Until end of turn" said first or last is the time of every step of its sentence, so a step for good or for another time is refused.
#[rstest]
fn a_time_said_first_is_the_time_of_all(
    #[values("UntilEndOfTurn", "Forever", "UntilYourNextTurn")] one: &str,
    #[values("UntilEndOfTurn", "Forever", "UntilYourNextTurn")] other: &str,
    #[values(
        "Until end of turn, target creature gets +0/+2 and another target creature gets -2/-0.",
        "Target creature gets +0/+2 and another target creature gets -2/-0 until end of turn."
    )]
    clause: &str,
) {
    let data = format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{{"Type":"Creature"}}]}}}},{{"what":{{"Object":[{{"Type":"Creature"}},{{"Not":{{"Is":{{"Target":0}}}}}}]}}}}],"effects":[{{"Continuous":{{"affected":{{"Target":0}},"mods":[{{"ModifyPT":{{"power":0,"toughness":2}}}}],"duration":"{one}"}}}},{{"Continuous":{{"affected":{{"Target":1}},"mods":[{{"ModifyPT":{{"power":-2,"toughness":0}}}}],"duration":"{other}"}}}}]}}}}"#
    );
    let says = one == "UntilEndOfTurn" && other == "UntilEndOfTurn";
    assert_eq!(clx_says(&ability(&data), clause), says, "{data}");
}

/// What a card put onto the battlefield "is" holds as it enters (CR 611.2e), so a change after the move is another rule;
/// what it "gains" comes after it entered.
#[rstest]
#[case(
    r#"{"AddSubtype":"Angel"}"#,
    "It's an Angel in addition to its other types.",
    false
)]
#[case(
    r#"{"AddSubtype":"Vampire"}"#,
    "The creature is a Vampire in addition to its other types.",
    false
)]
#[case(r#"{"AddKeyword":"Haste"}"#, "It gains haste.", true)]
fn what_a_card_is_as_it_enters(#[case] change: &str, #[case] said: &str, #[case] says: bool) {
    let data = format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{{"Type":"Creature"}},{{"OwnedBy":"You"}},{{"In":"Graveyard"}}]}}}}],"effects":[{{"Move":{{"what":{{"Target":0}},"to":{{"Battlefield":{{}}}},"as":"moved"}}}},{{"Continuous":{{"affected":{{"Bound":"moved"}},"mods":[{change}],"duration":"Forever"}}}}]}}}}"#
    );
    let clause =
        format!("Return target creature card from your graveyard to the battlefield. {said}");
    assert_eq!(clx_says(&ability(&data), &clause), says, "{clause}");
}

/// "Solved" is a condition, not an ability word: without it the ability is not read, whatever its kind.
#[rstest]
#[case("{1}{B}, Sacrifice ~: Draw a card.", ClauseKind::Activated)]
#[case("At the beginning of your upkeep, draw a card.", ClauseKind::Triggered)]
#[case("Creatures you control have flying.", ClauseKind::Static)]
fn solved_is_no_flavor(#[case] text: &str, #[case] kind: ClauseKind) {
    let read = |word: &str| super::super::clause(&format!("{word}{text}"), kind, false);
    let plain = read("");
    assert!(plain.is_some(), "{text}");
    assert_eq!(read("Morbid \u{2014} "), plain, "{text}");
    assert_ne!(read("Solved \u{2014} "), plain, "{text}");
}

/// A mode keeps the name the clause prints, capitals too.
#[rstest]
#[case("Charge Them", true)]
#[case("Charge them", false)]
#[case("Charge It", false)]
fn a_mode_has_its_printed_name(#[case] name: &str, #[case] says: bool) {
    let data = format!(
        r#"{{"Spell":{{"effects":[{{"Modal":{{"modes":[{{"label":"{name}","effects":[{{"Draw":{{}}}}]}},{{"label":"Befriend Them","effects":[{{"GainLife":{{"amount":2}}}}]}}]}}}}]}}}}"#
    );
    let clause = "Choose one \u{2014}\n\u{2022} Charge Them \u{2014} Draw a card.\n\u{2022} Befriend Them \u{2014} You gain 2 life.";
    assert_eq!(clx_says(&ability(&data), clause), says, "{name}");
}
