//! Goal: wordings that the most played drafts share with other cards (prevented damage by its source, the difference to the base power, a process repeated X times, even mana values) are written toward the printed clause; another source, number, player, kind or time in the clause or in the data is refused.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};

#[rstest]
#[case::prevented_from_two_kinds_of_sources(
    r#"{"Spell":{"effects":[{"Shield":{"when":{"Damage":{"to":{"Union":["You",{"Each":[{"Type":"Planeswalker"},{"ControlledBy":"You"}]}]},"source":[{"Not":{"ControlledBy":"You"}}]}},"by":{"PreventedAnd":[{"If":{"condition":{"Matches":{"subject":"Dealer","selector":[{"Type":"Creature"}]}},"then":[{"DealDamage":{"to":"Dealer","amount":"Triggering"}}],"otherwise":[{"DealDamage":{"to":{"ControllerOf":"Dealer"},"amount":"Triggering"}}]}}]},"duration":"UntilEndOfTurn"}}]}}"#,
    "Prevent all damage that would be dealt to you and planeswalkers you control this turn by sources you don't control. If damage from a creature source is prevented this way, ~ deals that much damage to that creature. If damage from a noncreature source is prevented this way, ~ deals that much damage to the source's controller.",
    &[("from a creature source", "from an artifact source"), ("from a noncreature source", "from a creature source"), ("to that creature", "to that creature's controller"), ("the source's controller", "that source"), ("that much damage to that", "twice that much damage to that")],
    &[(r#""selector":[{"Type":"Creature"}]"#, r#""selector":[{"Type":"Artifact"}]"#), (r#"{"DealDamage":{"to":"Dealer","amount":"Triggering"}}"#, r#"{"DealDamage":{"to":"Dealer","amount":1}}"#), (r#""to":{"ControllerOf":"Dealer"}"#, r#""to":"Dealer""#)],
)]
#[case::up_to_one_other(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Enchantment"}]}]}},{"what":{"Another":{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Enchantment"}]}]},"earlier":[0]}},"bounds":{"min":0,"max":1}}],"effects":[{"Exile":{"what":{"Target":0}}},{"If":{"condition":{"All":[{"CountOf":{"subject":"This","selector":[{"WasCast":{"by":"You"}}],"op":"Ge","right":1}},{"Any":[{"Step":"Main1"},{"Step":"Main2"}]},"YourTurn"]},"then":[{"Exile":{"what":{"Target":1}}}]}}]}}"#,
    "Exile target artifact or enchantment. If you cast this spell during your main phase, you may exile up to one other target artifact or enchantment.",
    &[("up to one other", "up to two other"), ("one other target", "one target"), ("may exile", "may destroy"), ("during your main phase", "during combat")],
    &[(r#""bounds":{"min":0,"max":1}"#, r#""bounds":{"min":0,"max":2}"#), (r#""bounds":{"min":0,"max":1}"#, r#""bounds":{"min":1,"max":1}"#), (r#""then":[{"Exile":{"what":{"Target":1}}}]"#, r#""then":[{"Exile":{"what":{"Target":0}}}]"#), (r#","YourTurn"]"#, "]")],
)]
#[case::hexproof_and_unblockable_by_the_color(
    r#"{"Activated":{"cost":[{"Mana":"{W/P}"},"Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"},"Other"]}}],"effects":[{"ChooseValue":{"kind":"Color","as":"chosen"}},{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":{"Toxic":1}},{"AddKeyword":{"HexproofFrom":[{"ChosenAs":"chosen"}]}}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":{"Target":0},"mods":[{"CantBeBlockedBy":[{"Type":"Creature"},{"ChosenAs":"chosen"}]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{W/P}, {T}: Choose a color. Another target creature you control gains toxic 1 and hexproof from that color until end of turn. It can't be blocked by creatures of that color this turn.",
    &[("toxic 1", "toxic 2"), ("hexproof from that color", "protection from that color"), ("by creatures of that color", "by creatures"), ("It can't be blocked", "It can't block"), ("Another target", "Target")],
    &[(r#"{"Toxic":1}"#, r#"{"Toxic":2}"#), (r#"{"CantBeBlockedBy":[{"Type":"Creature"},{"ChosenAs":"chosen"}]}"#, r#"{"CantBeBlockedBy":[{"Type":"Creature"}]}"#), (r#""HexproofFrom""#, r#""Protection""#), (r#","Other"]"#, "]")],
)]
#[case::the_difference_to_the_base_power(
    r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"RepeatEach":{"over":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},{"Test":{"left":{"Stat":{"of":"Candidate","stat":"Power"}},"op":"Gt","right":{"Stat":{"of":"Candidate","stat":"BasePower"}}}}]},"as":"each","effects":[{"PutCounters":{"on":{"Bound":"each"},"counter":"+1/+1","count":{"Sum":[{"Stat":{"of":{"Bound":"each"},"stat":"Power"}},{"Times":{"by":-1,"of":{"Stat":{"of":{"Bound":"each"},"stat":"BasePower"}}}}]}}}]}}]}}"#,
    "Whenever ~ attacks, for each creature you control with power greater than that creature's base power, put a number of +1/+1 counters on that creature equal to the difference.",
    &[("power greater", "toughness greater"), ("greater than", "less than"), ("base power", "power"), ("equal to the difference", "equal to its power"), ("you control", "an opponent controls")],
    &[(r#""op":"Gt""#, r#""op":"Ge""#), (r#""by":-1"#, r#""by":1"#), (r#""right":{"Stat":{"of":"Candidate","stat":"BasePower"}}"#, r#""right":{"Stat":{"of":"Candidate","stat":"Toughness"}}"#), (r#"{"Stat":{"of":{"Bound":"each"},"stat":"BasePower"}}"#, r#"{"Stat":{"of":{"Bound":"each"},"stat":"Toughness"}}"#)],
)]
#[case::no_even_mana_values(
    r#"{"Rule":{"rule":{"Cant":{"who":"Opponents","action":{"Cast":{"filter":[{"Test":{"left":{"Stat":{"of":"Candidate","stat":"ManaValue"}},"op":"Eq","right":{"Times":{"by":2,"of":{"Half":{"of":{"Stat":{"of":"Candidate","stat":"ManaValue"}},"up":false}}}}}}]}}}}}}"#,
    "Your opponents can't cast spells with even mana values.",
    &[("even", "odd"), ("Your opponents", "You"), ("cast spells", "cast creature spells")],
    &[(r#""up":false"#, r#""up":true"#), (r#""by":2"#, r#""by":3"#), (r#""who":"Opponents""#, r#""who":"EachPlayer""#), (r#""op":"Eq""#, r#""op":"Lt""#)],
)]
#[case::no_blocks_with_even_mana_values(
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"CantBeBlockedBy":[{"Type":"Creature"},{"ControlledBy":"Opponents"},{"Test":{"left":{"Stat":{"of":"Candidate","stat":"ManaValue"}},"op":"Eq","right":{"Times":{"by":2,"of":{"Half":{"of":{"Stat":{"of":"Candidate","stat":"ManaValue"}},"up":false}}}}}}]}]}}"#,
    "Your opponents can't block with creatures with even mana values.",
    &[("even", "odd"), ("Your opponents", "Players"), ("can't block", "can't attack")],
    &[(r#""up":false"#, r#""up":true"#), (r#"{"ControlledBy":"Opponents"},"#, ""), (r#"{"affected":{"Each":[{"Type":"Creature"}]}"#, r#"{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#)],
)]
#[case::the_land_loses_its_types(
    r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"targets":[{"what":{"Object":[{"Type":"Land"}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"blight"}}},{"Continuous":{"affected":{"Target":0},"mods":[{"SetLandTypes":[]},"LoseAbilities",{"GrantAbility":{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Colorless"]}}}]}}}],"duration":{"WhileHasCounter":{"Other":"blight"}}}}]}}"#,
    "Whenever ~ attacks, put a blight counter on target land. For as long as that land has a blight counter on it, it loses all land types and abilities and has \"{T}: Add {C}.\"",
    &[("land types and abilities", "abilities"), ("has a blight counter", "has a charge counter"), ("Add {C}", "Add {B}"), ("loses all land types", "loses all creature types")],
    &[(r#""LoseAbilities","#, ""), (r#"{"SetLandTypes":[]},"#, ""), (r#""duration":{"WhileHasCounter":{"Other":"blight"}}"#, r#""duration":"Forever""#), (r#"["Colorless"]"#, r#"["Black"]"#)],
)]
#[case::at_each_combat_of_the_turn(
    r#"{"Spell":{"effects":[{"AddPhase":{"phases":["Combat","Combat"],"ce7_after_main":true}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"BeginCombat"}},"once":false,"this_turn":true,"effects":[{"Untap":{"what":{"Each":[{"Type":"Creature"},"AttackedThisTurn"]}}}]}}]}}"#,
    "After this main phase, there are two additional combat phases.\nAt the beginning of each combat this turn, untap all creatures that attacked this turn.",
    &[("two additional", "three additional"), ("each combat", "each end step"), ("each combat this turn", "each combat"), ("untap", "tap"), ("that attacked this turn", "you control")],
    &[(r#""once":false,"#, ""), (r#""this_turn":true,"#, ""), (r#""AttackedThisTurn""#, r#""Attacking""#), (r#"["Combat","Combat"]"#, r#"["Combat"]"#)],
)]
#[case::four_kinds_left_out(
    r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Squirrel","colors":["Green"],"types":["Creature"],"subtypes":["Squirrel"],"power":1,"toughness":1}},"count":2}},{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"Not":{"Subtype":"Insect"}},{"Not":{"Subtype":"Rat"}},{"Not":{"Subtype":"Spider"}},{"Not":{"Subtype":"Squirrel"}}]},"mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"Count":[{"Type":"Creature"},{"AnyOf":[{"Subtype":"Insect"},{"Subtype":"Rat"},{"Subtype":"Spider"},{"Subtype":"Squirrel"}]},{"ControlledBy":"You"}]}}},"toughness":{"Times":{"by":-1,"of":{"Count":[{"Type":"Creature"},{"AnyOf":[{"Subtype":"Insect"},{"Subtype":"Rat"},{"Subtype":"Spider"},{"Subtype":"Squirrel"}]},{"ControlledBy":"You"}]}}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Create two 1/1 green Squirrel creature tokens. Then each creature that isn't an Insect, Rat, Spider, or Squirrel gets -1/-1 until end of turn for each creature you control that's an Insect, Rat, Spider, or Squirrel.",
    &[("isn't an Insect, Rat, Spider, or Squirrel", "isn't an Insect, Rat, or Spider"), ("that isn't", "that's"), ("-1/-1", "-2/-1"), ("you control", "an opponent controls")],
    &[(r#"{"Not":{"Subtype":"Spider"}}"#, r#"{"Subtype":"Spider"}"#), (r#"{"Not":{"Subtype":"Spider"}},"#, ""), (r#""by":-1"#, r#""by":-2"#)],
)]
#[case::earthbend_once(
    r#"{"Triggered":{"when":{"SpellCast":{"by":"You"}},"targets":[{"what":{"Object":[{"Type":"Land"},{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddType":"Creature"},{"SetPT":{"power":0,"toughness":0}},{"AddKeyword":"Haste"}],"duration":"Forever"}},{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}},{"DelayedTrigger":{"when":{"AnyOf":[{"ZoneChange":{"what":[{"Is":{"Target":0}}],"from":"Battlefield","to":"Graveyard"}},{"ZoneChange":{"what":[{"Is":{"Target":0}}],"from":"Battlefield","to":"Exile"}}]},"effects":[{"Move":{"what":"Triggering","to":{"Battlefield":{"tapped":true,"under":"You"}}}}]}},{"Performed":{"action":"Earthbent"}},{"If":{"condition":{"CountOf":{"subject":"Triggering","selector":[{"Subtype":"Lesson"}],"op":"Ge","right":1}},"then":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}}]}}]}}"#,
    "Whenever you cast a spell, earthbend 1. If that spell is a Lesson, put an additional +1/+1 counter on that land.",
    &[("earthbend 1", "earthbend 2"), ("is a Lesson", "isn't a Lesson"), ("an additional +1/+1", "two additional +1/+1")],
    &[(r#""toughness":0"#, r#""toughness":1"#), (r#"{"AddKeyword":"Haste"}"#, r#"{"AddKeyword":"Reach"}"#), (r#""tapped":true"#, r#""tapped":false"#), (r#"{"Subtype":"Lesson"}"#, r#"{"Subtype":"Shrine"}"#)],
)]
fn near_misses_are_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
