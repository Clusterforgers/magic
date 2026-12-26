//! Goal: costs, limits and groups that share their words with other cards are written toward the printed clause; another player,
//! object, zone, number, time or duration, "if" for "unless" or "when" in the clause or in the data, and one word less are
//! refused.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};

#[rstest]
#[case::a_creature_that_blocks(
    r#"{"Spell":{"effects":[{"Untap":{"what":{"Each":[{"Type":"Creature"},{"Color":"White"},{"ControlledBy":"You"}]}}},{"DelayedTrigger":{"when":{"Blocks":{"what":[]}},"once":false,"this_turn":true,"effects":[{"Continuous":{"affected":"Dealer","mods":[{"ModifyPT":{"power":0,"toughness":1}}],"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "Untap all white creatures you control.\nWhenever a creature blocks this turn, it gets +0/+1 until end of turn.",
    &[("a creature blocks", "a creature attacks"), ("a creature blocks", "a creature you control blocks"), ("Whenever", "When"), (" this turn, it", ", it"), ("+0/+1", "+1/+0")],
    &[(r#""once":false,"#, r#""#), (r#""Blocks":{"what":[]}"#, r#""Attacks":{"what":[]}"#), (r#""affected":"Dealer""#, r#""affected":"Triggering""#), (r#""toughness":1"#, r#""toughness":2"#)],
)]
#[case::the_creature_exiled_this_way(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Exile":{"what":{"Target":0}}},{"Choose":{"from":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},"Commander"]},"as":"card"}},{"PutCounters":{"on":{"Bound":"card"},"counter":"+1/+1","count":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#,
    "Exile target creature. Put X +1/+1 counters on a commander creature you control, where X is the power of the creature exiled this way.",
    &[("the power", "the toughness"), ("the creature exiled this way", "the creature destroyed this way"), ("commander creature", "creature"), ("the creature exiled this way", "this creature"), ("+1/+1", "-1/-1")],
    &[(r#""stat":"Power""#, r#""stat":"Toughness""#), (r#""of":{"Target":0},"stat""#, r#""of":{"Bound":"card"},"stat""#), (r#","Commander""#, r#""#)],
)]
#[case::exiled_with_a_counter(
    r#"{"Loyalty":{"cost":{"Plus":1},"effects":[{"LookAtTop":{"count":2,"as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"Choose":{"who":"Opponents","from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}}]},"as":"chosen","rest_as":"rest"}},{"Move":{"what":{"Bound":"chosen"},"to":"Hand"}},{"Exile":{"what":{"Bound":"rest"},"as":"exiled"}},{"PutCounters":{"on":{"Bound":"exiled"},"counter":{"Other":"silver"}}}]}}"#,
    "+1: Reveal the top two cards of your library. An opponent chooses one of them. Put that card into your hand and exile the other with a silver counter on it.",
    &[("a silver counter", "a lore counter"), (" with a silver counter on it", ""), ("exile the other", "exile it"), ("An opponent chooses", "You choose"), ("a silver", "two silver")],
    &[(r#"{"Other":"silver"}"#, r#"{"Other":"lore"}"#), (r#""Exile":{"what":{"Bound":"rest"}"#, r#""Exile":{"what":{"Bound":"chosen"}"#), (r#""on":{"Bound":"exiled"}"#, r#""on":{"Bound":"chosen"}"#)],
)]
#[case::no_longer_goaded(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat","whose":"You"}},"effects":[{"Let":{"as":"goaded","amount":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"},"Goaded"]}}},{"CreateToken":{"token":{"Named":"clue"},"count":{"Bound":"goaded"}}},{"Performed":{"action":"Investigated","times":{"Bound":"goaded"}}},{"EndGoad":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}]}}"#,
    "At the beginning of combat on your turn, investigate for each goaded creature you control. Then each creature you control is no longer goaded.",
    &[("is no longer goaded", "is goaded"), ("Then each creature you control", "Then each creature"), ("Then each creature", "Then target creature"), ("no longer goaded", "no longer suspected")],
    &[(r#""EndGoad":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}"#, r#""EndGoad":{"what":{"Each":[{"Type":"Creature"}]}}"#), (r#""EndGoad":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}"#, r#""EndGoad":{"what":"This"}"#)],
)]
#[case::three_kinds_of_spells(
    r#"{"Loyalty":{"cost":{"Minus":2},"targets":[{"what":"Player"}],"effects":[{"Draw":{"who":{"Target":0},"count":2}},{"Rule":{"rule":{"SpellCost":{"applies_to":["Spell",{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"},{"Type":"Planeswalker"}]},{"ControlledBy":{"Target":0}}],"change":"Reduce","mana":"{2}"}},"duration":"UntilYourNextTurn"}}]}}"#,
    "−2: Target player draws two cards. Until your next turn, instant, sorcery, and planeswalker spells that player casts cost {2} less to cast.",
    &[("less to cast", "more to cast"), ("{2} less", "{1} less"), ("that player casts", "you cast"), ("instant, sorcery, and planeswalker", "instant and sorcery"), ("Until your next turn", "Until end of turn")],
    &[(r#""Reduce""#, r#""Increase""#), (r#""mana":"{2}""#, r#""mana":"{1}""#), (r#"{"Type":"Planeswalker"}"#, r#"{"Type":"Creature"}"#), (r#"{"ControlledBy":{"Target":0}}"#, r#"{"ControlledBy":"You"}"#)],
)]
#[case::they_keep_the_mana(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"AddMana":{"who":"Triggering","mana":{"Fixed":["Green","Green","Green"]},"lasts":"Turn"}}]}}"#,
    "At the beginning of each player's upkeep, that player adds {G}{G}{G}. Until end of turn, they don't lose this mana as steps and phases end.",
    &[("they don't lose", "you don't lose"), ("{G}{G}{G}", "{G}{G}"), ("that player adds", "you add"), ("Until end of turn, they", "They"), ("don't lose", "lose")],
    &[(r#","lasts":"Turn""#, r#""#), (r#""who":"Triggering""#, r#""who":"You""#), (r#""Green","Green","Green""#, r#""Green","Green","Red""#)],
)]
#[case::each_who_can_t(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"RepeatEach":{"over":"Opponents","as":"player","effects":[{"Sacrifice":{"who":{"Bound":"player"},"filter":[{"AnyOf":[{"Type":"Creature"},{"Subtype":"Vehicle"}]}]}},{"If":{"condition":{"Not":"Performed"},"then":[{"Discard":{"who":{"Bound":"player"}}}]}}]}}]}}"#,
    "When this enchantment enters, each opponent sacrifices a creature or Vehicle of their choice. Each opponent who can't discards a card.",
    &[("who can't", "who does"), ("Each opponent who", "Each player who"), ("discards a card", "discards two cards"), ("creature or Vehicle", "creature"), (" who can't", "")],
    &[(r#"{"Not":"Performed"}"#, r#""Performed""#), (r#""over":"Opponents""#, r#""over":"EachPlayer""#), (r#"{"Subtype":"Vehicle"}"#, r#"{"Subtype":"Equipment"}"#)],
)]
#[case::each_who_can_t_by_count(
    r#"{"Spell":{"effects":[{"RepeatEach":{"over":"Opponents","as":"opp","effects":[{"If":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":{"Bound":"opp"}}]},"op":"Ge","right":1}},"then":[{"Sacrifice":{"who":{"Bound":"opp"},"filter":[{"Type":"Creature"}]}}],"otherwise":[{"LoseLife":{"who":{"Bound":"opp"},"amount":{"Half":{"of":{"Life":{"Bound":"opp"}},"up":true}}}}]}}]}}]}}"#,
    "Each opponent sacrifices a creature of their choice. Each opponent who can't loses half their life, rounded up.",
    &[("rounded up", "rounded down"), ("who can't", "who does"), ("Each opponent who", "Each player who"), ("half their life", "half your life"), ("a creature", "an artifact")],
    &[(r#""up":true"#, r#""up":false"#), (r#""op":"Ge","right":1"#, r#""op":"Ge","right":2"#), (r#""over":"Opponents""#, r#""over":"EachPlayer""#)],
)]
#[case::the_first_each_turn(
    r#"{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Creature"}],"flash":true}},"condition":{"Compare":{"left":{"Tally":{"event":"SpellCast","who":"EachPlayer","filter":[{"Type":"Creature"},{"ControlledBy":"You"}]}},"op":"Eq","right":0}}}}"#,
    "You may cast the first creature spell you cast each turn as though it had flash.",
    &[("the first creature", "the second creature"), ("creature spell", "artifact spell"), ("each turn", "each of your turns"), ("the first creature spell you cast each turn", "creature spells"), ("it had flash", "it had haste")],
    &[(r#""right":0"#, r#""right":1"#), (r#"{"ControlledBy":"You"}"#, r#"{"ControlledBy":"Opponents"}"#), (r#","flash":true"#, r#""#)],
)]
#[case::while_it_stays_tapped(
    r#"{"Activated":{"cost":[{"Mana":"{1}{U}"},"Tap"],"timing":"Sorcery","targets":[{"what":{"Object":[{"Type":"Artifact"},"Other",{"Not":"Token"},{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetPT":{"power":4,"toughness":4}},{"AddType":"Artifact"},{"AddType":"Creature"}],"duration":"WhileSourceTapped"}}]}}"#,
    "{1}{U}, {T}: Another target nontoken artifact you control becomes a 4/4 artifact creature for as long as this artifact remains tapped. Activate only as a sorcery.",
    &[("remains tapped", "remains on the battlefield"), ("for as long as this artifact remains tapped", "until end of turn"), ("4/4", "4/3"), ("artifact creature for", "creature for"), ("Another target", "Target")],
    &[(r#""WhileSourceTapped""#, r#""Forever""#), (r#""toughness":4"#, r#""toughness":3"#), (r#",{"AddType":"Creature"}"#, r#""#)],
)]
#[case::the_copy_gains(
    r#"{"Spell":{"targets":[{"what":{"Object":["Spell",{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"CopySpell":{"what":{"Target":0},"except":[{"AddKeyword":"Haste"},{"GrantAbility":{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"ActivePlayer"}},"effects":[{"Sacrifice":{"filter":["This","Token"]}}]}}}]}}]}}"#,
    "Copy target creature spell you control. The copy gains haste and \"At the beginning of the end step, sacrifice this token.\"",
    &[("The copy gains haste", "The copy gains flying"), ("gains haste and", "gains"), ("The copy gains", "That spell gains"), ("sacrifice this token", "exile this token"), ("Copy target", "Counter target")],
    &[(r#"{"AddKeyword":"Haste"},"#, r#""#), (r#""step":"End""#, r#""step":"Upkeep""#), (r#""Haste""#, r#""Flying""#)],
)]
#[case::not_cast_this_way(
    r#"{"Spell":{"effects":[{"ExileTop":{"count":6,"as":"exiled"}},{"P160CastWithin":{"from":{"Each":[{"Is":{"Bound":"exiled"}},{"OwnedBy":"You"},{"In":"Exile"}]},"most":2,"spell":[{"Type":"Sorcery"},{"Compare":{"stat":"ManaValue","op":"Le","to":3}}],"free":true}},{"Move":{"what":{"Each":[{"Is":{"Bound":"exiled"}},{"In":"Exile"}]},"to":{"Library":{"place":"Bottom","order":"Random"}}}}]}}"#,
    "Exile the top six cards of your library. You may cast up to two sorcery spells with mana value 3 or less from among them without paying their mana costs. Put the exiled cards not cast this way on the bottom of your library in a random order.",
    &[("in a random order", "in any order"), ("on the bottom", "on the top"), ("not cast this way", "cast this way"), ("Put the exiled cards", "Put the revealed cards"), ("up to two", "any number of")],
    &[(r#""order":"Random""#, r#""order":"Any""#), (r#""place":"Bottom""#, r#""place":"Top""#), (r#""most":2"#, r#""most":3"#)],
)]
#[case::each_other_of_theirs(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":4}},{"If":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Ge","to":4}},{"ControlledBy":"You"}]},"op":"Ge","right":1}},"then":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"},{"ControlledBy":{"ControllerOf":{"Target":0}}},{"Not":{"Is":{"Target":0}}}]},"amount":2}}]}}]}}"#,
    "This spell deals 4 damage to target creature an opponent controls. Then this spell deals 2 damage to each other creature that player controls if you control a creature with power 4 or greater.",
    &[("each other creature", "each creature"), ("that player controls", "you control"), ("power 4", "power 3"), ("each other creature that player controls", "that player"), ("if you control", "if they control")],
    &[(r#"{"Not":{"Is":{"Target":0}}}"#, r#"{"Not":"Token"}"#), (r#"{"ControlledBy":{"ControllerOf":{"Target":0}}}"#, r#"{"ControlledBy":"You"}"#), (r#""amount":2"#, r#""amount":3"#)],
)]
#[case::spells_this_way_free(
    r#"{"Triggered":{"when":{"Attacks":{"what":[{"Type":"Creature"},{"HasAttached":[{"Subtype":"Equipment"}]},{"ControlledBy":"You"}]}},"effects":[{"ExileTop":{"as":"exiled"}},{"Rule":{"rule":{"MayCast":{"from":"Exile","only":{"Bound":"exiled"},"play":true}},"duration":"UntilEndOfTurn"}},{"Rule":{"rule":{"MayCast":{"what":[{"Subtype":"Equipment"}],"from":"Exile","free":true,"only":{"Bound":"exiled"}}},"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever an equipped creature you control attacks, exile the top card of your library. You may play that card this turn. You may cast Equipment spells this way without paying their mana costs.",
    &[("Equipment spells", "Aura spells"), (" this way", ""), ("spells this way without paying their mana costs", "spells this way"), ("You may cast Equipment", "Cast Equipment")],
    &[(r#""free":true,"#, r#""#), (r#""what":[{"Subtype":"Equipment"}]"#, r#""what":[{"Subtype":"Aura"}]"#), (r#""free":true,"only":{"Bound":"exiled"}"#, r#""free":true"#)],
)]
#[case::total_of_the_crafted_with(
    r#"{"Static":{"affected":"This","mods":[{"SetPT":{"power":{"Total":{"of":[{"Is":"R6702CraftedWith"},{"In":"Exile"}],"stat":"Power"}},"toughness":4}}],"defining":true}}"#,
    "This creature's power is equal to the total power of the exiled cards used to craft it.",
    &[("total power", "total toughness"), ("total power", "greatest power"), ("used to craft it", "exiled with it"), ("power is equal", "toughness is equal"), ("the exiled cards", "the creatures")],
    &[(r#""stat":"Power""#, r#""stat":"Toughness""#), (r#"{"Is":"R6702CraftedWith"}"#, r#"{"ExiledWith":"This"}"#), (r#"{"In":"Exile"}"#, r#"{"In":"Graveyard"}"#)],
)]
#[case::if_not_put(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"OwnedBy":"You"},{"AnyOf":[{"Type":"Artifact"},{"Type":"Battle"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"},{"Type":"Planeswalker"}]},{"In":"Graveyard"}]}}],"effects":[{"If":{"condition":{"CountOf":{"subject":{"Target":0},"selector":[{"Compare":{"stat":"ManaValue","op":"Le","to":3}}],"op":"Ge","right":1}},"then":[{"May":{"effects":[{"Move":{"what":{"Target":0},"to":{"Battlefield":{}},"as":"moved"}}]}}]}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"moved"},"selector":[],"op":"Eq","right":0}},"then":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}},{"GainLife":{"amount":3}}]}}"#,
    "Choose target permanent card in your graveyard. If it has mana value 3 or less, you may put it onto the battlefield. If you don't put it onto the battlefield, put it into your hand.\nYou gain 3 life.",
    &[("If you don't put it", "If you put it"), ("into your hand", "on top of your library"), ("put it onto the battlefield, put it", "sacrifice it, put it"), ("If you don't", "When you don't")],
    &[(r#""op":"Eq","right":0"#, r#""op":"Ge","right":1"#), (r#""to":"Hand""#, r#""to":"Exile""#), (r#""subject":{"Bound":"moved"}"#, r#""subject":{"Target":0}"#)],
)]
#[case::put_from_the_graveyard(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Draw":{}},{"Discard":{"as":"discarded"}},{"Move":{"what":{"Each":[{"Type":"Land"},{"Is":{"Bound":"discarded"}},{"In":"Graveyard"}]},"to":{"Battlefield":{"tapped":true}}}}]}}"#,
    "When this creature enters, draw a card, then discard a card. If you discard a land card this way, put it from your graveyard onto the battlefield tapped.",
    &[(" tapped", ""), ("a land card this way", "a creature card this way"), (" this way", ""), ("from your graveyard", "from your hand"), ("onto the battlefield tapped", "into your hand"), ("If you", "When you")],
    &[(r#""tapped":true"#, r#""#), (r#"{"In":"Graveyard"}"#, r#"{"In":"Hand"}"#), (r#"{"Type":"Land"}"#, r#"{"Type":"Creature"}"#)],
)]
#[case::triple_both(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"Times":{"by":2,"of":{"Stat":{"of":{"Target":0},"stat":"Power"}}}},"toughness":{"Times":{"by":2,"of":{"Stat":{"of":{"Target":0},"stat":"Toughness"}}}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Triple target creature's power and toughness until end of turn.",
    &[("Triple", "Double"), (" and toughness", ""), ("until end of turn", "until your next turn"), ("target creature's", "this creature's"), ("power and toughness", "power and loyalty")],
    &[(r#""power":{"Times":{"by":2"#, r#""power":{"Times":{"by":3"#), (r#""UntilEndOfTurn""#, r#""Forever""#), (r#""toughness":{"Times":{"by":2"#, r#""toughness":{"Times":{"by":1"#)],
)]
#[case::from_among_those_cards(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":"Opponent"}],"effects":[{"Reveal":{"what":{"Each":[{"OwnedBy":{"Target":0}},{"In":"Hand"}]}}},{"CastFromZone":{"what":{"Each":[{"OwnedBy":{"Target":0}},{"In":"Hand"}]},"free":true,"spell":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}]}}]}}"#,
    "When this creature enters, target opponent reveals their hand. You may cast an instant or sorcery spell from among those cards without paying its mana cost.",
    &[("You may cast", "Cast"), (" without paying its mana cost", ""), ("an instant or sorcery", "a creature"), ("those cards", "the exiled cards"), ("target opponent", "target player")],
    &[(r#""free":true,"#, r#""#), (r#""free":true"#, r#""free":false"#), (r#"{"Type":"Sorcery"}"#, r#"{"Type":"Artifact"}"#), (r#""CastFromZone":{"what":{"Each":[{"OwnedBy":{"Target":0}},{"In":"Hand"}]}"#, r#""CastFromZone":{"what":{"Each":[{"OwnedBy":{"Target":0}},{"In":"Graveyard"}]}"#)],
)]
#[case::another_nonland_or_a_card(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"-1/-1","count":3}},{"OneOf":{"who":{"ControllerOf":{"Target":0}},"options":[[{"Pay":{"who":{"ControllerOf":{"Target":0}},"cost":[{"Sacrifice":{"filter":[{"Not":{"Is":{"Target":0}}},{"Not":{"Type":"Land"}}]}}],"unpaid":[{"LoseLife":{"who":{"ControllerOf":{"Target":0}},"amount":3}}]}}],[{"Pay":{"who":{"ControllerOf":{"Target":0}},"cost":[{"Discard":{}}],"unpaid":[{"LoseLife":{"who":{"ControllerOf":{"Target":0}},"amount":3}}]}}]]}}]}}"#,
    "Put three -1/-1 counters on target creature. Its controller loses 3 life unless they sacrifice another nonland permanent of their choice or discard a card.",
    &[("another nonland", "a nonland"), ("nonland permanent", "permanent"), (" or discard a card", ""), ("loses 3 life", "loses 2 life"), ("unless", "if"), ("Its controller", "Target opponent"), ("discard a card", "discard two cards")],
    &[(r#"{"Not":{"Is":{"Target":0}}},"#, r#""#), (r#"{"Discard":{}}"#, r#"{"Discard":{"count":2}}"#), (r#""amount":3}}]}}],"#, r#""amount":2}}]}}],"#), (r#",{"Not":{"Type":"Land"}}"#, r#""#)],
)]
fn near_misses_are_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
