//! Goal: small wordings that several cards share say their own data alone: a name or type chosen before, a spell countered
//! and exiled, a price for each card, what mana that is spent copies, excess and prevented damage, counters doubled and
//! costs from the graveyard; another number, player, zone, time or object, and one part less, are refused in the clause
//! and in the data.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};

#[rstest]
#[case::of_a_type_chosen(
    r#"{"Spell":{"effects":[{"RepeatEach":{"over":"EachPlayer","as":"each","effects":[{"ChooseValue":{"who":{"Bound":"each"},"kind":"CreatureType","as":"chosen"}},{"Remember":{"what":{"Each":[{"Type":"Creature"},{"ChosenAs":"chosen"}]},"slot":"spared"}}]}},{"Destroy":{"what":{"Each":[{"Type":"Creature"},{"Not":{"Is":{"Remembered":{"on":"This","slot":"spared"}}}}]},"regenerate":false}}]}}"#,
    "Each player chooses a creature type. Destroy all creatures that aren't of a type chosen this way. They can't be regenerated.",
    &[
        ("Each player chooses", "You choose"),
        ("that aren't of", "of"),
        (" They can't be regenerated.", ""),
        ("Destroy all creatures", "Destroy all permanents"),
    ],
    &[
        (r#""regenerate":false"#, r#""regenerate":true"#),
        (r#"{"Not":{"Is":{"Remembered":{"on":"This","slot":"spared"}}}}"#, r#"{"Is":{"Remembered":{"on":"This","slot":"spared"}}}"#),
    ],
)]
#[case::a_permanent_spell_countered(
    r#"{"Spell":{"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"Shield":{"when":{"Countered":{"what":[{"Is":{"Target":0}},"Spell",{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"},{"Type":"Planeswalker"},{"Type":"Battle"}]}]}},"by":{"MoveTo":"Exile"},"duration":"UntilEndOfTurn"}},{"Counter":{"what":{"Target":0},"as":"countered"}},{"Rule":{"rule":{"MayCast":{"what":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"},{"Type":"Planeswalker"},{"Type":"Battle"}]}],"from":"Exile","free":true,"only":{"Bound":"countered"}}},"duration":"Forever"}}]}}"#,
    "Counter target spell. If a permanent spell is countered this way, exile it instead of putting it into its owner's graveyard. You may cast that card without paying its mana cost for as long as it remains exiled.",
    &[
        ("a permanent spell", "that spell"),
        ("exile it instead", "put it into your hand instead"),
        (" without paying its mana cost", ""),
        (" for as long as it remains exiled", " this turn"),
    ],
    &[
        (r#""MoveTo":"Exile""#, r#""MoveTo":"Hand""#),
        (r#""free":true"#, r#""free":false"#),
        (r#""duration":"Forever""#, r#""duration":"UntilEndOfTurn""#),
        (r#"{"Type":"Battle"}"#, r#"{"Type":"Instant"}"#),
    ],
)]
#[case::countered_unless_paid(
    r#"{"Spell":{"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"Pay":{"who":{"ControllerOf":{"Target":0}},"cost":"{1}","times":"X","unpaid":[{"Shield":{"when":{"Countered":{"what":[{"Is":{"Target":0}},"Spell"]}},"by":{"MoveTo":"Exile"},"duration":"UntilEndOfTurn"}},{"Counter":{"what":{"Target":0}}}]}}]}}"#,
    "Counter target spell unless its controller pays {X}. If that spell is countered this way, exile it instead of putting it into its owner's graveyard.",
    &[
        ("pays {X}", "pays {2}"),
        ("exile it instead", "put it into your hand instead"),
        ("Counter target spell", "Counter target creature spell"),
    ],
    &[
        (r#""times":"X""#, r#""times":2"#),
        (r#""MoveTo":"Exile""#, r#""MoveTo":"Hand""#),
    ],
)]
#[case::more_for_each_named(
    r#"{"Spell":{"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"Pay":{"who":{"ControllerOf":{"Target":0}},"cost":"{2}","times":{"Sum":[1,{"Count":[{"Named":"Rune Snag"},{"In":"Graveyard"}]}]},"unpaid":[{"Counter":{"what":{"Target":0}}}]}}]}}"#,
    "Counter target spell unless its controller pays {2} plus an additional {2} for each card named ~ in each graveyard.",
    &[
        ("pays {2} plus", "pays {3} plus"),
        ("each graveyard", "your graveyard"),
        (" plus an additional {2} for each card named ~ in each graveyard", ""),
    ],
    &[
        (r#""cost":"{2}""#, r#""cost":"{3}""#),
        (r#"{"Sum":[1,"#, r#"{"Sum":[2,"#),
        (r#""In":"Graveyard""#, r#""In":"Exile""#),
    ],
)]
#[case::instead_exile_it_and(
    r#"{"Replacement":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"by":{"Instead":[{"Exile":{"what":"This"}},{"ExtraTurn":{}}]}}}"#,
    "If ~ would be put into a graveyard from the battlefield, instead exile it and take an extra turn after this one.",
    &[
        ("into a graveyard", "into your hand"),
        ("from the battlefield", ""),
        ("exile it and", "sacrifice it and"),
        ("take an extra turn", "draw a card"),
    ],
    &[
        (r#""from":"Battlefield""#, r#""from":"Hand""#),
        (r#",{"ExtraTurn":{}}"#, ""),
        (r#"{"Exile":{"what":"This"}}"#, r#"{"Exile":{"what":"You"}}"#),
    ],
)]
#[case::mana_that_copies(
    r#"{"Activated":{"cost":[{"Mana":"{1}{U}"},"Tap",{"ExileFromGraveyard":{"filter":[],"count":7}}],"effects":[{"AddMana":{"mana":{"Fixed":["Blue"]},"when_spent":{"spell":{},"abilities":true,"effects":[{"If":{"condition":{"Matches":{"subject":"Triggering","selector":["Spell"]}},"then":[{"CopySpell":{"what":"Triggering","new_targets":true}}],"otherwise":[{"CopyAbility":{"what":"Dealer","new_targets":true}}]}}]}}}]}}"#,
    "{1}{U}, {T}, Exile seven cards from your graveyard: Add {U}. When you spend this mana to cast a spell or activate an ability, copy that spell or ability. You may choose new targets for the copy.",
    &[
        ("Add {U}", "Add {R}"),
        ("seven cards", "six cards"),
        (" or activate an ability", ""),
        (" You may choose new targets for the copy.", ""),
    ],
    &[
        (r#""abilities":true"#, r#""abilities":false"#),
        (r#""Fixed":["Blue"]"#, r#""Fixed":["Red"]"#),
        (r#""CopySpell":{"what":"Triggering","new_targets":true"#, r#""CopySpell":{"what":"Triggering","new_targets":false"#),
    ],
)]
#[case::copy_of_an_exiled_card(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"May":{"effects":[{"Choose":{"from":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"count":{"min":0,"max":1},"as":"picked"}},{"CopyCard":{"what":{"Bound":"picked"},"as":"copy2"}},{"CastFromZone":{"what":{"Bound":"copy2"},"free":true}}]}}]}}"#,
    "At the beginning of your upkeep, you may copy a card exiled with this artifact. If you do, you may cast the copy without paying its mana cost.",
    &[
        ("you may copy", "copy"),
        ("without paying its mana cost", "by paying its mana cost"),
        ("your upkeep", "each upkeep"),
    ],
    &[
        (r#""free":true"#, r#""free":false"#),
        (r#"{"ExiledWith":"This"},"#, ""),
        (r#"{"In":"Exile"}"#, r#"{"In":"Graveyard"}"#),
    ],
)]
#[case::twice_that_much(
    r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":["This"],"to":"Battlefield"}},{"Attacks":{"what":["This"]}}]},"effects":[{"Draw":{}},{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"},{"Type":"Land"}]},"filter":[{"Type":"Land"}],"optional":true,"as":"discarded"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"discarded"},"selector":[],"op":"Ge","right":1}},"then":[{"Let":{"as":"number2","amount":{"Bound":"discarded~moved"}}},{"Reflexive":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"Times":{"by":2,"of":{"Bound":"number2"}}}}}]}}]}}]}}"#,
    "Whenever ~ enters or attacks, draw a card, then you may discard any number of land cards. When you discard one or more cards this way, ~ deals twice that much damage to target creature.",
    &[
        ("twice that much", "that much"),
        ("one or more cards", "two or more cards"),
        ("target creature", "target player"),
        ("any number of land cards", "a land card"),
    ],
    &[
        (r#""by":2"#, r#""by":3"#),
        (r#""op":"Ge","right":1"#, r#""op":"Ge","right":2"#),
    ],
)]
#[case::shares_a_type(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"ControlledBy":"You"},"Other"],"to":"Battlefield"}},"effects":[{"LookAtTop":{"as":"top"}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"SharesType":"Triggering"}]},"count":{"min":0,"max":1},"as":"kept2"}},{"Reveal":{"what":{"Bound":"kept2"}}},{"Move":{"what":{"Bound":"kept2"},"to":"Hand"}},{"Move":{"what":{"Bound":"top"},"to":{"Library":{"place":"Top","order":"Chosen"}}}}]}}"#,
    "Whenever another permanent you control enters, look at the top card of your library. If it shares a card type with that permanent, you may reveal that card and put it into your hand.",
    &[
        ("that permanent", "that spell"),
        ("you may reveal", "reveal"),
        ("into your hand", "onto the battlefield"),
    ],
    &[
        (r#"{"SharesType":"Triggering"}"#, r#"{"SharesType":"This"}"#),
        (r#""min":0,"max":1"#, r#""min":1,"max":1"#),
    ],
)]
#[case::excess_dealt(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"DealDamage":{"source":{"Target":0},"to":{"Target":1},"amount":{"Stat":{"of":{"Target":0},"stat":"Power"}},"excess":{"as":"excess"}}},{"If":{"condition":{"Compare":{"left":{"Bound":"excess"},"op":"Ge","right":1}},"then":[{"Discard":{"who":{"ControllerOf":{"Target":1}},"filter":[{"Compare":{"stat":"ManaValue","op":"Eq","to":{"Greatest":{"of":[{"OwnedBy":{"ControllerOf":{"Target":1}}},{"In":"Hand"}],"stat":"ManaValue"}}}}]}}]}}]}}"#,
    "Target creature you control deals damage equal to its power to target creature an opponent controls. If excess damage was dealt to a creature this way, its controller discards a card with the greatest mana value among cards in their hand.",
    &[
        ("If excess damage", "If damage"),
        ("the greatest mana value", "the least mana value"),
        ("its controller discards", "you discard"),
        ("equal to its power", "equal to its toughness"),
    ],
    &[
        (r#""right":1"#, r#""right":2"#),
        (r#""left":{"Bound":"excess"}"#, r#""left":{"Bound":"other"}"#),
        (r#""Greatest""#, r#""Least""#),
    ],
)]
#[case::then_as_many(
    r#"{"Spell":{"effects":[{"RepeatEach":{"over":"EachPlayer","as":"player","effects":[{"Choose":{"who":{"Bound":"player"},"from":{"Each":[{"In":"Hand"},{"OwnedBy":{"Bound":"player"}}]},"count":{"min":0,"max":{"Count":[{"In":"Hand"},{"OwnedBy":{"Bound":"player"}}]}},"as":"chosen"}},{"Discard":{"who":{"Bound":"player"},"count":{"Count":[{"In":"Hand"},{"Is":{"Bound":"chosen"}}]},"filter":[{"Is":{"Bound":"chosen"}}],"as":"discarded"}},{"Draw":{"who":{"Bound":"player"},"count":{"Bound":"discarded~moved"}}}]}}]}}"#,
    "Each player discards any number of cards, then draws that many cards.",
    &[
        ("Each player discards", "You discard"),
        ("draws that many cards", "draws a card"),
        ("any number of cards", "a card"),
    ],
    &[
        (r#""min":0"#, r#""min":1"#),
        (r#""over":"EachPlayer""#, r#""over":"Opponents""#),
    ],
)]
#[case::doubled_this_way(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}},{"MultiplyCounters":{"on":{"Ce6GotCounters":{"counter":"+1/+1"}},"counter":"+1/+1"}}]}}"#,
    "Put a +1/+1 counter on target creature you control, then double the number of +1/+1 counters on each creature that had a +1/+1 counter put on it this way.",
    &[
        ("double", "triple"),
        ("each creature that had", "target creature that had"),
        ("counter on target", "counter on up to one target"),
    ],
    &[
        (r#""on":{"Ce6GotCounters":{"counter":"+1/+1"}},"counter":"+1/+1""#, r#""on":{"Ce6GotCounters":{"counter":"-1/-1"}},"counter":"+1/+1""#),
        (r#""on":{"Ce6GotCounters":{"counter":"+1/+1"}}"#, r#""on":{"Target":0}"#),
    ],
)]
#[case::dealt_damage_this_way_dies(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3}},{"DelayedTrigger":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},{"DamagedBy":"This"}],"from":"Battlefield","to":"Graveyard"}},"this_turn":true,"effects":[{"CreateToken":{"token":{"Custom":{"name":"Skeleton","colors":["Black"],"types":["Creature"],"subtypes":["Skeleton"],"power":1,"toughness":1,"abilities":[{"Activated":{"cost":"{B}","effects":[{"Regenerate":{"what":"This"}}]}}]}}}}]}}]}}"#,
    r#"~ deals 3 damage to target creature. When a creature dealt damage this way dies this turn, create a 1/1 black Skeleton creature token with "{B}: Regenerate this token.""#,
    &[
        ("dies this turn", "dies"),
        ("deals 3 damage", "deals 2 damage"),
        ("dealt damage this way", "you control"),
    ],
    &[
        (r#""this_turn":true"#, r#""this_turn":false"#),
        (r#"{"Type":"Creature"},{"DamagedBy":"This"}"#, r#"{"Type":"Creature"},{"Is":{"Target":0}},{"DamagedBy":"This"}"#),
        (r#""power":1"#, r#""power":2"#),
    ],
)]
#[case::prevented_and_dealt(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Shield":{"when":{"Damage":{"to":{"Union":["You",{"Each":[{"ControlledBy":"You"}]}]},"source":[{"Not":{"ControlledBy":"You"}}]}},"by":{"PreventedAnd":[{"May":{"effects":[{"DealDamage":{"source":"This","to":{"Target":0},"amount":"Triggering"}}]}}]},"duration":"UntilEndOfTurn"}}]}}"#,
    "Prevent all damage that would be dealt to you and permanents you control this turn by sources you don't control. If damage is prevented this way, you may have ~ deal that much damage to target creature.",
    &[
        ("sources you don't control", "sources you control"),
        ("you and permanents you control", "you"),
        ("you may have ~ deal", "~ deals"),
        ("target creature", "target player"),
    ],
    &[
        (r#""source":[{"Not":{"ControlledBy":"You"}}]"#, r#""source":[{"ControlledBy":"You"}]"#),
        (r#""amount":"Triggering""#, r#""amount":2"#),
    ],
)]
#[case::cheaper_from_the_graveyard(
    r#"{"Activated":{"cost":["Tap"],"condition":{"Compare":{"left":{"Count":[{"In":"Graveyard"},{"OwnedBy":"You"}]},"op":"Ge","right":7}},"effects":[{"Rule":{"rule":{"SpellCost":{"applies_to":["Spell",{"WasCast":{"from":"Graveyard"}},{"OwnedBy":"You"},{"ControlledBy":"You"}],"change":"Reduce","mana":"{2}"}},"duration":"UntilEndOfTurn"}}]}}"#,
    "{T}: Spells you cast from your graveyard this turn cost {2} less to cast. Activate only if seven or more cards are in your graveyard.",
    &[
        ("cost {2} less", "cost {2} more"),
        ("from your graveyard", "from your hand"),
        ("seven or more", "six or more"),
        ("this turn cost", "cost"),
    ],
    &[
        (r#""change":"Reduce""#, r#""change":"Increase""#),
        (r#""right":7"#, r#""right":8"#),
        (r#""from":"Graveyard""#, r#""from":"Hand""#),
    ],
)]
#[case::drawn_during_their_turn(
    r#"{"Triggered":{"when":{"Nth":{"event":{"Drew":{"who":{"PlayersWhere":{"who":"EachPlayer","test":"YourTurn"}}}},"nth":2}},"effects":[{"Draw":{}}]}}"#,
    "Whenever a player draws their second card during their turn, you draw a card.",
    &[
        ("second card", "third card"),
        ("during their turn", "each turn"),
        ("a player draws", "you draw"),
    ],
    &[
        (r#""nth":2"#, r#""nth":3"#),
        (r#""test":"YourTurn""#, r#""test":"Monarch""#),
    ],
)]
#[case::cast_during_their_turn(
    r#"{"Triggered":{"when":{"Nth":{"event":{"SpellCast":{"by":{"PlayersWhere":{"who":"EachPlayer","test":"YourTurn"}}}},"nth":2}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Knight","colors":["White"],"types":["Creature"],"subtypes":["Knight"],"power":2,"toughness":2}}}}]}}"#,
    "Whenever a player casts their second spell during their turn, you create a 2/2 white Knight creature token.",
    &[
        ("second spell", "first spell"),
        ("during their turn", "during your turn"),
        ("2/2", "3/2"),
    ],
    &[
        (r#""nth":2"#, r#""nth":1"#),
        (r#""who":"EachPlayer","test""#, r#""who":"Opponents","test""#),
    ],
)]
#[case::abilities_lost_then_destroyed(
    r#"{"Spell":{"effects":[{"Bind":{"what":{"Each":[{"Type":"Creature"},{"Compare":{"stat":"ManaValue","op":"Le","to":"X"}}]},"as":"creatures"}},{"Continuous":{"affected":{"Bound":"creatures"},"mods":["LoseAbilities"],"duration":"UntilEndOfTurn"}},{"Destroy":{"what":{"Bound":"creatures"}}}]}}"#,
    "Each creature with mana value X or less loses all abilities until end of turn. Destroy those creatures.",
    &[
        ("mana value X or less", "mana value X or greater"),
        (" until end of turn", ""),
        ("Destroy those creatures", "Destroy all creatures"),
    ],
    &[
        (r#""op":"Le""#, r#""op":"Ge""#),
        (r#""UntilEndOfTurn""#, r#""Forever""#),
        (r#"{"Destroy":"#, r#"{"Exile":"#),
    ],
)]
#[case::returned_as_a_cost(
    r#"{"AdditionalCost":{"cost":[{"ReturnToHand":{"filter":[{"Subtype":"Swamp"}],"count":"X"}}],"required":true}}"#,
    "As an additional cost to cast this spell, return X Swamps you control to their owner's hand.",
    &[
        ("return X Swamps", "return a Swamp"),
        ("Swamps", "Islands"),
        ("return X", "sacrifice X"),
        (" you control", ""),
    ],
    &[
        (r#""required":true"#, r#""required":false"#),
        (r#""count":"X""#, r#""count":2"#),
        (r#""ReturnToHand""#, r#""Sacrifice""#),
    ],
)]
#[case::endures_by_counters(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},{"ControlledBy":"You"},{"Not":"Token"},"Other"],"to":"Battlefield"}},"effects":[{"If":{"condition":{"Compare":{"left":{"AnyCounters":"This"},"op":"Ge","right":1}},"then":[{"If":{"condition":{"Compare":{"left":{"Count":[{"Is":"Triggering"},{"In":"Battlefield"}]},"op":"Ge","right":1}},"then":[{"Either":{"first":[{"PutCounters":{"on":"Triggering","counter":"+1/+1","count":{"AnyCounters":"This"}}}],"second":[{"CreateToken":{"token":{"Sized":{"size":{"AnyCounters":"This"},"token":{"name":"Spirit","colors":["White"],"types":["Creature"],"subtypes":["Spirit"]}}}}}]}}],"otherwise":[{"CreateToken":{"token":{"Sized":{"size":{"AnyCounters":"This"},"token":{"name":"Spirit","colors":["White"],"types":["Creature"],"subtypes":["Spirit"]}}}}}]}}]}}]}}"#,
    "Whenever another nontoken creature you control enters, it endures X, where X is the number of counters on this creature.",
    &[
        ("nontoken creature", "creature"),
        ("counters on this creature", "+1/+1 counters on this creature"),
        ("endures X", "endures 1"),
    ],
    &[
        (r#"{"Not":"Token"},"#, ""),
        (r#""colors":["White"]"#, r#""colors":["Black"]"#),
    ],
)]
fn a_shared_wording_says_its_own_data_alone(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
