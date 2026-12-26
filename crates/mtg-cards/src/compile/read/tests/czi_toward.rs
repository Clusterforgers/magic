//! Goal: copies told, limits after a quote and targets called by what they were chosen as are written toward the printed clause; another player,
//! object, zone, number, time or duration, "if" for "unless" or "when" in the clause or in the data, and one word less are
//! refused.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};

#[rstest]
#[case::a_copy_gains(
    r#"{"Activated":{"cost":[{"Mana":"{1}"},"Tap",{"ExileFromGraveyard":{"filter":[{"Type":"Creature"}]}}],"timing":"Sorcery","effects":[{"CreateToken":{"token":{"CopyOf":{"of":"Paid","except":[{"SetPT":{"power":0,"toughness":0}},{"AddSubtype":"Construct"},{"AddType":"Artifact"},{"GrantAbility":{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":{"Count":[{"Subtype":"Construct"},{"ControlledBy":"You"}]},"toughness":{"Count":[{"Subtype":"Construct"},{"ControlledBy":"You"}]}}}]}}}]}},"as":"token"}},{"Continuous":{"affected":{"Bound":"token"},"mods":[{"AddKeyword":"Haste"}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{1}, {T}, Exile a creature card from your graveyard: Create a token that's a copy of the exiled card, except it's a 0/0 Construct artifact in addition to its other types and it has \"This token gets +1/+1 for each Construct you control.\" It gains haste until end of turn. Activate only as a sorcery.",
    &[("It gains haste", "This artifact gains haste"), ("It gains haste until end of turn.", "It has haste."), ("the exiled card, except", "this creature, except"), ("Construct you control", "artifact you control"), ("until end of turn", "until your next turn")],
    &[(r#""affected":{"Bound":"token"}"#, r#""affected":"This""#), (r#""UntilEndOfTurn""#, r#""Forever""#), (r#""timing":"Sorcery","#, r#""#), (r#""AddKeyword":"Haste""#, r#""AddKeyword":"Flying""#)],
)]
#[case::the_copy_is_sacrificed(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat","whose":"You"}},"effects":[{"Pay":{"cost":[{"PayEnergy":3}],"paid":[{"Reflexive":{"targets":[{"what":{"Object":[{"ControlledBy":"You"}]}}],"effects":[{"CreateToken":{"token":{"CopyOf":{"of":{"Target":0},"except":[{"SetPT":{"power":5,"toughness":5}},{"AddType":"Artifact"},{"AddType":"Creature"},{"AddKeyword":"Haste"}]}},"as":"copy"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Sacrifice":{"filter":[{"Is":{"Bound":"copy"}}],"count":{"Count":[{"Is":{"Bound":"copy"}}]}}}]}}]}}]}}]}}"#,
    "At the beginning of combat on your turn, you may pay {E}{E}{E}. When you do, create a token that's a copy of target permanent you control, except it's a 5/5 artifact creature in addition to its other types and has haste. Sacrifice it at the beginning of the next end step.",
    &[("Sacrifice it", "Exile it"), ("Sacrifice it", "Sacrifice this creature"), ("the next end step", "your next end step"), ("5/5", "5/4"), (" Sacrifice it at the beginning of the next end step.", "")],
    &[(r#"{"Is":{"Bound":"copy"}}],"count""#, r#""This"],"count""#), (r#""step":"End""#, r#""step":"Upkeep""#), (r#""toughness":5"#, r#""toughness":4"#)],
)]
#[case::the_limit_after_a_quote(
    r#"{"Activated":{"cost":[{"Mana":"{3}{W}{U}{B}{R}{G}"},"SacrificeSelf"],"timing":"Sorcery","effects":[{"CreateToken":{"token":{"Custom":{"name":"Reliquary Dragon","colors":["White","Blue","Black","Red","Green"],"types":["Creature"],"subtypes":["Dragon"],"power":4,"toughness":4,"abilities":[{"Keyword":"Flying"},{"Keyword":"Lifelink"},{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3}}]}}]}}}}]}}"#,
    "{3}{W}{U}{B}{R}{G}, Sacrifice this artifact: Create a 4/4 Dragon creature token named Reliquary Dragon that's all colors. It has flying, lifelink, and \"When this token enters, it deals 3 damage to any target.\" Activate only as a sorcery.",
    &[(" Activate only as a sorcery.", ""), ("only as a sorcery", "only as an instant"), ("Activate only as a sorcery", "Activate only during your turn"), ("Activate only as", "Activate no more than once each turn and only as")],
    &[(r#""timing":"Sorcery","#, r#""#), (r#""Lifelink""#, r#""Vigilance""#)],
)]
#[case::a_condition_after_a_quote(
    r#"{"Activated":{"cost":[{"Mana":"{4}"},"Tap"],"condition":{"All":["YourTurn",{"Step":"Upkeep"}]},"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"matrix"}}},{"Continuous":{"affected":{"Target":0},"mods":[{"GrantAbility":{"Activated":{"cost":[{"RemoveCounters":{"counter":{"Other":"matrix"}}}],"effects":[{"Regenerate":{"what":"This"}}]}}}],"duration":"Forever"}}]}}"#,
    "{4}, {T}: Put a matrix counter on target creature and that creature gains \"Remove a matrix counter from this creature: Regenerate this creature.\" Activate only during your upkeep.",
    &[("your upkeep", "your turn"), ("your upkeep", "an opponent's upkeep"), (" Activate only during your upkeep.", ""), ("Activate only during", "Activate during")],
    &[(r#"{"Step":"Upkeep"}"#, r#"{"Step":"End"}"#), (r#""YourTurn","#, r#""#), (r#""condition":{"All":["YourTurn",{"Step":"Upkeep"}]},"#, r#""#)],
)]
#[case::the_creature_you_control(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"If":{"condition":{"Compare":{"left":{"CardTypes":[{"In":"Graveyard"},{"OwnedBy":"You"}]},"op":"Ge","right":4}},"then":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1","count":2}}]}},{"DealDamage":{"source":{"Target":0},"to":{"Target":1},"amount":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#,
    "Choose target creature you control and target creature an opponent controls.\nDelirium — If there are four or more card types among cards in your graveyard, put two +1/+1 counters on the creature you control.\nThe creature you control deals damage equal to its power to the creature an opponent controls.",
    &[("counters on the creature you control", "counters on the creature an opponent controls"), ("The creature you control deals", "The creature an opponent controls deals"), ("to the creature an opponent controls", "to the creature you control"), ("on the creature you control", "on each creature you control"), ("four or more", "five or more")],
    &[(r#""on":{"Target":0}"#, r#""on":{"Target":1}"#), (r#""source":{"Target":0},"to":{"Target":1}"#, r#""source":{"Target":1},"to":{"Target":0}"#), (r#"{"ControlledBy":"Opponents"}"#, r#"{"Not":{"ControlledBy":"You"}}"#)],
)]
#[case::the_creature_of_an_opponent(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"Fight":{"what":{"Target":0},"with":{"Target":1}}},{"Shield":{"when":{"ZoneChange":{"what":[{"Is":{"Target":1}},{"Type":"Creature"}],"from":"Battlefield","to":"Graveyard"}},"by":{"MoveTo":"Exile"},"duration":"UntilEndOfTurn"}}]}}"#,
    "Target creature you control fights target creature an opponent controls. If the creature an opponent controls would die this turn, exile it instead.",
    &[("If the creature an opponent controls", "If the creature you control"), ("would die this turn", "would die"), ("exile it instead", "return it to its owner's hand instead"), ("If the creature an opponent controls", "If a creature an opponent controls"), (" instead", "")],
    &[(r#""what":[{"Is":{"Target":1}}"#, r#""what":[{"Is":{"Target":0}}"#), (r#""UntilEndOfTurn""#, r#""Forever""#), (r#"{"MoveTo":"Exile"}"#, r#"{"MoveTo":"Hand"}"#)],
)]
#[case::the_spell_s_controller(
    r#"{"Spell":{"targets":[{"what":{"Object":["Spell",{"In":"Stack"},{"Not":{"Type":"Creature"}}]}},{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"ExchangeControl":{"what":[{"Target":0},{"Target":1}],"duration":"Forever"}},{"ChangeTargets":{"what":{"Target":0},"to":"Choose","r115_who":{"ControllerOf":{"Target":0}}}}]}}"#,
    "Exchange control of target noncreature spell and target creature. Then the spell's controller may choose new targets for it.",
    &[("the spell's controller", "the creature's controller"), ("the spell's controller", "you"), ("may choose", "chooses"), ("the spell's controller", "the spell's owner"), ("new targets for it", "a new target for it")],
    &[(r#""r115_who":{"ControllerOf":{"Target":0}}"#, r#""r115_who":{"ControllerOf":{"Target":1}}"#), (r#","r115_who":{"ControllerOf":{"Target":0}}"#, r#""#)],
)]
#[case::tapped_and_stay_so(
    r#"{"Spell":{"effects":[{"Shield":{"when":{"Damage":{"combat":true}},"by":"Prevent","duration":"UntilEndOfTurn"}},{"If":{"condition":{"Compare":{"left":{"Life":"You"},"op":"Le","right":5}},"then":[{"Tap":{"what":{"Each":[{"Type":"Creature"},"Attacking"]}}},{"Continuous":{"affected":{"Each":[{"Type":"Creature"},"Attacking"]},"mods":["DoesntUntap"],"duration":"NextUntapStep"}}]}}]}}"#,
    "Prevent all combat damage that would be dealt this turn.\nFateful hour — If you have 5 or less life, tap all attacking creatures. Those creatures don't untap during their controller's next untap step.",
    &[("tap all attacking", "tap all blocking"), ("Those creatures don't", "Creatures don't"), ("their controller's next untap step", "your next untap step"), (" Those creatures don't untap during their controller's next untap step.", ""), ("5 or less", "5 or more"), ("next untap step", "untap steps")],
    &[(r#""NextUntapStep""#, r#""UntilEndOfTurn""#), (r#""Continuous":{"affected":{"Each":[{"Type":"Creature"},"Attacking"]}"#, r#""Continuous":{"affected":{"Each":[{"Type":"Creature"}]}"#), (r#""Tap":"#, r#""Untap":"#)],
)]
#[case::your_next_untap_step(
    r#"{"Activated":{"cost":["Tap",{"Mana":"{W}{W}"}],"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"Shield":{"when":{"Damage":{"to":{"Target":0}}},"by":{"PreventUpTo":4},"duration":"UntilEndOfTurn"}},{"Tap":{"what":{"Target":0}}},{"Continuous":{"affected":{"Target":0},"mods":["DoesntUntap"],"duration":"NextUntapStep"}}]}}"#,
    "{W}{W}, {T}: Prevent the next 4 damage that would be dealt this turn to target creature you control. Tap that creature. It doesn't untap during your next untap step.",
    &[("your next untap step", "its controller's untap step"), ("your next untap step", "your untap step"), ("It doesn't untap", "This creature doesn't untap"), ("Tap that", "Untap that"), (" It doesn't untap during your next untap step.", "")],
    &[(r#"{"Type":"Creature"},{"ControlledBy":"You"}"#, r#"{"Type":"Creature"},{"ControlledBy":"Opponents"}"#), (r#""NextUntapStep""#, r#""UntilEndOfTurn""#)],
)]
#[case::unless_it_bears_the_ring(
    r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"In":"Graveyard"},{"OwnedBy":"You"}]}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"CreateToken":{"token":{"CopyOf":{"of":{"Bound":"exiled"},"except":[{"SetPT":{"power":3,"toughness":3}},{"SetColors":["Black"]},{"SetCreatureTypes":["Wraith"]},{"AddKeyword":"Menace"}]}},"tapped":true,"attacking":true,"as":"copy"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"If":{"condition":{"Not":{"Matches":{"subject":"This","selector":["RingBearer",{"ControlledBy":"You"}]}}},"then":[{"Exile":{"what":{"Bound":"copy"}}}]}}]}}]}}"#,
    "Whenever this creature attacks, exile target creature card from your graveyard. Create a tapped and attacking token that's a copy of that card, except it's a 3/3 black Wraith with menace. At the beginning of the next end step, exile that token unless this creature is your Ring-bearer.",
    &[("unless this creature is", "if this creature is"), ("exile that token", "sacrifice that token"), ("your Ring-bearer", "an opponent's Ring-bearer"), (" unless this creature is your Ring-bearer", ""), ("exile that token", "exile this creature")],
    &[(r#"{"Not":{"Matches":{"subject":"This","selector":["RingBearer",{"ControlledBy":"You"}]}}}"#, r#"{"Matches":{"subject":"This","selector":["RingBearer",{"ControlledBy":"You"}]}}"#), (r#"{"Bound":"copy"}}}]}}]"#, r#""This"}}]}}]"#)],
)]
#[case::as_much_life_as_damage(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Trample"}],"duration":"UntilEndOfTurn"}},{"DelayedTrigger":{"when":{"Batch":{"DealsDamage":{"source":[{"Type":"Creature"},{"Is":{"Target":0}}],"combat":true}}},"once":false,"this_turn":true,"effects":[{"If":{"condition":"Kicked","then":[{"GainLife":{"amount":"Triggering"}}]}}]}}]}}"#,
    "Target creature gains trample until end of turn. Whenever that creature deals combat damage this turn, if this spell was kicked, you gain life equal to that damage.",
    &[("you gain life", "that player gains life"), ("equal to that damage", "equal to twice that damage"), ("equal to that damage", "equal to that creature's power"), ("gain life equal", "lose life equal"), ("if this spell was kicked, ", "")],
    &[(r#""amount":"Triggering""#, r#""amount":1"#), (r#""GainLife":{"#, r#""GainLife":{"who":"Opponents","#), (r#""combat":true"#, r#""combat":false"#)],
)]
fn near_misses_are_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
