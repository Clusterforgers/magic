//! Goal: a change of power and toughness whose amount changes under one condition reads back as the change with the amount it has otherwise and a sentence of the other amount with "instead" (a static or a resolving step, either sign, a count of one object of a kind as that kind), and a group made of groups reads back as each group in its own words joined by "and", "or" or "plus" as its place asks (the objects a change applies to, a target, what a condition asks one or none of, a count; three groups as a list), and a step on an object a move bound reads back naming the moved object, on tokens a creation bound as "they"; data with another amount, sign, condition, group, join, moved object or change never does.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn cp8_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

const CP8_MIND_CARVER: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":{"When":{"condition":{"Compare":{"left":{"Largest":{"who":"Opponents","of":[{"In":"Graveyard"},{"OwnedBy":"You"}]}},"op":"Ge","right":8}},"then":3,"otherwise":1}},"toughness":{"When":{"condition":{"Compare":{"left":{"Largest":{"who":"Opponents","of":[{"In":"Graveyard"},{"OwnedBy":"You"}]}},"op":"Ge","right":8}},"then":1,"otherwise":0}}}}]}}"#;
const CP8_MIND_CARVER_TEXT: &str = "Equipped creature gets +1/+0. It gets +3/+1 instead as long as an opponent has eight or more cards in their graveyard.";
const CP8_PRECIPITOUS_DROP: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"When":{"condition":{"Compare":{"left":{"Tallied":{"who":"You","what":"DungeonsCompleted"}},"op":"Ge","right":1}},"then":5,"otherwise":2}}}},"toughness":{"Times":{"by":-1,"of":{"When":{"condition":{"Compare":{"left":{"Tallied":{"who":"You","what":"DungeonsCompleted"}},"op":"Ge","right":1}},"then":5,"otherwise":2}}}}}}]}}"#;
const CP8_PRECIPITOUS_DROP_TEXT: &str =
    "Enchanted creature gets -2/-2. It gets -5/-5 instead as long as you've completed a dungeon.";
const CP8_RELIC_AXE: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":{"When":{"condition":{"Compare":{"left":{"Count":[{"Subtype":"Warrior"},{"Is":"Attached"}]},"op":"Ge","right":1}},"then":2,"otherwise":1}},"toughness":1}}]}}"#;
const CP8_RELIC_AXE_TEXT: &str =
    "Equipped creature gets +1/+1. If it's a Warrior, it gets +2/+1 instead.";
const CP8_GROUNDSWELL: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"When":{"condition":{"Compare":{"left":{"Tally":{"event":"Entered","who":"You","filter":[{"Type":"Land"}]}},"op":"Ge","right":1}},"then":4,"otherwise":2}},"toughness":{"When":{"condition":{"Compare":{"left":{"Tally":{"event":"Entered","who":"You","filter":[{"Type":"Land"}]}},"op":"Ge","right":1}},"then":4,"otherwise":2}}}}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP8_GROUNDSWELL_TEXT: &str = "Target creature gets +2/+2 until end of turn.\nIf you had a land enter the battlefield under your control this turn, that creature gets +4/+4 until end of turn instead.";
const CP8_GUUL_DRAZ_OVERSEER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Land"},{"ControlledBy":"You"}],"to":"Battlefield"}},"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":{"Sum":[{"CountOf":{"of":"Triggering","filter":[{"Subtype":"Swamp"}]}},1]},"toughness":0}}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP8_GUUL_DRAZ_OVERSEER_TEXT: &str = "Whenever a land you control enters, other creatures you control get +1/+0 until end of turn. If that land is a Swamp, those creatures get +2/+0 until end of turn instead.";
const CP8_DEATH_BARON: &str = r#"{"Static":{"affected":{"Each":[{"AnyOf":[{"Not":{"AnyOf":[{"Not":{"Subtype":"Zombie"}},{"Not":"Other"}]}},{"Subtype":"Skeleton"}]},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":"Deathtouch"}]}}"#;
const CP8_DEATH_BARON_TEXT: &str =
    "Skeletons you control and other Zombies you control get +1/+1 and have deathtouch.";
const CP8_NARFI_BETRAYER_KING: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"AnyOf":[{"Subtype":"Zombie"},{"Supertype":"Snow"}]},"Other",{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#;
const CP8_NARFI_BETRAYER_KING_TEXT: &str = "Other snow and Zombie creatures you control get +1/+1.";
const CP8_VAMPIRE_NOCTURNUS: &str = r#"{"Static":{"affected":{"Each":[{"AnyOf":[{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":{"Subtype":"Vampire"}},{"Not":"Other"},{"Not":{"ControlledBy":"You"}}]}},"This"]}]},"mods":[{"ModifyPT":{"power":2,"toughness":1}},{"AddKeyword":"Flying"}],"condition":{"Compare":{"left":{"Count":[{"In":"Library"},{"OwnedBy":"You"},"TopOfLibrary",{"Color":"Black"}]},"op":"Ge","right":1}}}}"#;
const CP8_VAMPIRE_NOCTURNUS_TEXT: &str = "As long as the top card of your library is black, this creature and other Vampire creatures you control get +2/+1 and have flying.";
const CP8_NIGHTHOWLER: &str = r#"{"Static":{"affected":{"Each":[{"AnyOf":["This",{"Is":"Attached"}]}]},"mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"In":"Graveyard"}]},"toughness":{"Count":[{"Type":"Creature"},{"In":"Graveyard"}]}}}]}}"#;
const CP8_NIGHTHOWLER_TEXT: &str = "This creature and enchanted creature each get +X/+X, where X is the number of creature cards in all graveyards.";
const CP8_KUMENAS_SPEAKER: &str = r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":1}}],"condition":{"Compare":{"left":{"Count":[{"AnyOf":[{"Subtype":"Island"},{"Not":{"AnyOf":[{"Not":{"Subtype":"Merfolk"}},{"Not":"Other"}]}}]},{"ControlledBy":"You"}]},"op":"Ge","right":1}}}}"#;
const CP8_KUMENAS_SPEAKER_TEXT: &str =
    "This creature gets +1/+1 as long as you control another Merfolk or an Island.";
const CP8_NYX_HERALD: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat","whose":"You"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"AnyOf":[{"HasAttached":[{"Subtype":"Aura"}]},{"Type":"Enchantment"}]},{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":"Trample"}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP8_NYX_HERALD_TEXT: &str = "At the beginning of combat on your turn, target enchanted creature or enchantment creature you control gets +1/+1 and gains trample until end of turn.";
const CP8_TSAGAN_RAIDER_WARLORD: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"},{"AnyOf":[{"HasKeyword":"FirstStrike"},{"HasKeyword":"DoubleStrike"}]}]},"toughness":0}}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP8_TSAGAN_RAIDER_WARLORD_TEXT: &str = "Whenever ~ attacks, creatures you control get +1/+0 until end of turn for each creature you control with first strike or double strike.";
const CP8_SKITTISH_KAVU: &str = r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":1}}],"condition":{"Compare":{"left":{"Sum":[{"Count":[{"Type":"Creature"},{"Color":"White"},{"ControlledBy":"Opponents"}]},{"Count":[{"Type":"Creature"},{"Color":"Blue"},{"ControlledBy":"Opponents"}]}]},"op":"Eq","right":0}}}}"#;
const CP8_SKITTISH_KAVU_TEXT: &str =
    "This creature gets +1/+1 as long as no opponent controls a white or blue creature.";

const CP8_KARDURS_VICIOUS_RETURN: &str = r#"{"Triggered":{"when":{"Chapter":{"number":3}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":{"Battlefield":{}},"as":"moved"}},{"PutCounters":{"on":{"Bound":"moved"},"counter":"+1/+1"}},{"Continuous":{"affected":{"Bound":"moved"},"mods":[{"AddKeyword":"Haste"}],"duration":"UntilYourNextTurn"}}]}}"#;
const CP8_KARDURS_VICIOUS_RETURN_TEXT: &str = "III — Return target creature card from your graveyard to the battlefield. Put a +1/+1 counter on it. It gains haste until your next turn.";
const CP8_RETCHED_WRETCH: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This",{"HasCounter":"-1/-1"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"Triggering","to":{"Battlefield":{}},"as":"moved"}},{"Continuous":{"affected":{"Bound":"moved"},"mods":["LoseAbilities"],"duration":"Forever"}}]}}"#;
const CP8_RETCHED_WRETCH_TEXT: &str = "When this creature dies, if it had a -1/-1 counter on it, return it to the battlefield under its owner's control and it loses all abilities.";
const CP8_SAHEELI_FILIGREE_MASTER: &str = r#"{"Loyalty":{"cost":{"Minus":2},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Thopter","types":["Artifact","Creature"],"subtypes":["Thopter"],"power":1,"toughness":1,"abilities":[{"Keyword":"Flying"}]}},"count":2,"as":"token"}},{"Continuous":{"affected":{"Bound":"token"},"mods":[{"AddKeyword":"Haste"}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP8_SAHEELI_FILIGREE_MASTER_TEXT: &str = "−2: Create two 1/1 colorless Thopter artifact creature tokens with flying. They gain haste until end of turn.";
const CP8_FLASH_OF_DEFIANCE: &str = r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"AnyOf":[{"Color":"Green"},{"Color":"White"}]}]},"mods":["CantBlock"],"duration":"UntilEndOfTurn"}}]}}"#;
const CP8_FLASH_OF_DEFIANCE_TEXT: &str =
    "Green creatures and white creatures can't block this turn.";
const CP8_AIRSHIP_CRASH: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Enchantment"},{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":{"HasKeyword":"Flying"}}]}}]}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]}}"#;
const CP8_AIRSHIP_CRASH_TEXT: &str =
    "Destroy target artifact, enchantment, or creature with flying.";

const CP8_INSATIABLE_APPETITE: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"May":{"effects":[{"Sacrifice":{"filter":[{"Subtype":"Food"}],"as":"sacrificed"}}]}},{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"When":{"condition":{"Compare":{"left":{"Bound":"sacrificed~moved"},"op":"Ge","right":1}},"then":5,"otherwise":3}},"toughness":{"When":{"condition":{"Compare":{"left":{"Bound":"sacrificed~moved"},"op":"Ge","right":1}},"then":5,"otherwise":3}}}}],"duration":"UntilEndOfTurn"}}]}}"#;
const CP8_INSATIABLE_APPETITE_TEXT: &str = "You may sacrifice a Food. If you do, target creature gets +5/+5 until end of turn. Otherwise, that creature gets +3/+3 until end of turn.";
const CP8_TERMINAL_CRITICISM: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":{"Color":"Blue"}}]}},{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":{"Color":"Red"}}]}},{"Not":{"AnyOf":[{"Not":{"Type":"Planeswalker"}},{"Not":{"Color":"Blue"}}]}},{"Not":{"AnyOf":[{"Not":{"Type":"Planeswalker"}},{"Not":{"Color":"Red"}}]}}]}]}}],"effects":[{"Destroy":{"what":{"Target":0}}},{"GainLife":{"amount":1}}]}}"#;
const CP8_WOLF_STRIKE: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"Type":"Creature"},{"Not":{"ControlledBy":"You"}}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"When":{"condition":"IsNight","then":2,"otherwise":0}},"toughness":0}}],"duration":"UntilEndOfTurn"}},{"DealDamage":{"source":{"Target":0},"to":{"Target":1},"amount":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#;

#[rstest]
#[case::instead_as_long_as(CP8_MIND_CARVER, CP8_MIND_CARVER_TEXT)]
#[case::instead_of_less(CP8_PRECIPITOUS_DROP, CP8_PRECIPITOUS_DROP_TEXT)]
#[case::if_it_one_side(CP8_RELIC_AXE, CP8_RELIC_AXE_TEXT)]
#[case::step_then_if(CP8_GROUNDSWELL, CP8_GROUNDSWELL_TEXT)]
#[case::count_of_the_trigger_object(CP8_GUUL_DRAZ_OVERSEER, CP8_GUUL_DRAZ_OVERSEER_TEXT)]
#[case::otherwise_after_the_condition(CP8_INSATIABLE_APPETITE, CP8_INSATIABLE_APPETITE_TEXT)]
#[case::groups_with_their_own_words(CP8_DEATH_BARON, CP8_DEATH_BARON_TEXT)]
#[case::qualities_one_noun(CP8_NARFI_BETRAYER_KING, CP8_NARFI_BETRAYER_KING_TEXT)]
#[case::this_and_others(CP8_VAMPIRE_NOCTURNUS, CP8_VAMPIRE_NOCTURNUS_TEXT)]
#[case::two_objects_each(CP8_NIGHTHOWLER, CP8_NIGHTHOWLER_TEXT)]
#[case::condition_one_of(CP8_KUMENAS_SPEAKER, CP8_KUMENAS_SPEAKER_TEXT)]
#[case::target_one_of(CP8_NYX_HERALD, CP8_NYX_HERALD_TEXT)]
#[case::counted_one_of(CP8_TSAGAN_RAIDER_WARLORD, CP8_TSAGAN_RAIDER_WARLORD_TEXT)]
#[case::sum_none_of(CP8_SKITTISH_KAVU, CP8_SKITTISH_KAVU_TEXT)]
#[case::moved_object_named(CP8_KARDURS_VICIOUS_RETURN, CP8_KARDURS_VICIOUS_RETURN_TEXT)]
#[case::moved_trigger_object(CP8_RETCHED_WRETCH, CP8_RETCHED_WRETCH_TEXT)]
#[case::tokens_they(CP8_SAHEELI_FILIGREE_MASTER, CP8_SAHEELI_FILIGREE_MASTER_TEXT)]
#[case::color_inside_a_sentence(CP8_FLASH_OF_DEFIANCE, CP8_FLASH_OF_DEFIANCE_TEXT)]
#[case::three_groups_listed(CP8_AIRSHIP_CRASH, CP8_AIRSHIP_CRASH_TEXT)]
fn cp8_writes_the_print(#[case] json: &str, #[case] clause: &str) {
    assert!(cp8_written(json, clause), "{clause}");
}

#[rstest]
#[case::other_amount_instead(
    &CP8_MIND_CARVER.replace(r#""then":3"#, r#""then":2"#),
    CP8_MIND_CARVER_TEXT
)]
#[case::other_sign(
    &CP8_PRECIPITOUS_DROP.replace(r#""by":-1"#, r#""by":1"#),
    CP8_PRECIPITOUS_DROP_TEXT
)]
#[case::other_condition(
    &CP8_RELIC_AXE.replace("Warrior", "Knight"),
    CP8_RELIC_AXE_TEXT
)]
#[case::other_kind_entered(
    &CP8_GROUNDSWELL.replace(r#"{"Type":"Land"}"#, r#"{"Type":"Creature"}"#),
    CP8_GROUNDSWELL_TEXT
)]
#[case::other_kind_of_trigger_object(
    &CP8_GUUL_DRAZ_OVERSEER.replace("Swamp", "Forest"),
    CP8_GUUL_DRAZ_OVERSEER_TEXT
)]
#[case::other_without_other(
    &CP8_DEATH_BARON.replace(r#",{"Not":"Other"}"#, ""),
    CP8_DEATH_BARON_TEXT
)]
#[case::or_for_the_objects_a_change_applies_to(
    CP8_DEATH_BARON,
    "Skeletons you control or other Zombies you control get +1/+1 and have deathtouch."
)]
#[case::and_for_one_object_a_condition_asks(
    CP8_KUMENAS_SPEAKER,
    "This creature gets +1/+1 as long as you control another Merfolk and an Island."
)]
#[case::and_for_one_target(
    CP8_NYX_HERALD,
    "At the beginning of combat on your turn, target enchanted creature and enchantment creature you control gets +1/+1 and gains trample until end of turn."
)]
#[case::other_counted_group(
    &CP8_TSAGAN_RAIDER_WARLORD.replace("DoubleStrike", "Flying"),
    CP8_TSAGAN_RAIDER_WARLORD_TEXT
)]
#[case::some_not_none(
    &CP8_SKITTISH_KAVU.replace(r#""op":"Eq","right":0"#, r#""op":"Ge","right":1"#),
    CP8_SKITTISH_KAVU_TEXT
)]
#[case::other_noun_not_other(
    &CP8_NARFI_BETRAYER_KING.replace(r#","Other""#, ""),
    CP8_NARFI_BETRAYER_KING_TEXT
)]
#[case::many_moved_not_it(
    &CP8_KARDURS_VICIOUS_RETURN.replace(r#""what":{"Target":0}"#, r#""what":{"Each":[{"Type":"Creature"},{"In":"Graveyard"}]}"#),
    CP8_KARDURS_VICIOUS_RETURN_TEXT
)]
#[case::other_keyword_for_tokens(
    &CP8_SAHEELI_FILIGREE_MASTER.replace("Haste", "Vigilance"),
    CP8_SAHEELI_FILIGREE_MASTER_TEXT
)]
#[case::other_color(
    &CP8_FLASH_OF_DEFIANCE.replace("White", "Blue"),
    CP8_FLASH_OF_DEFIANCE_TEXT
)]
#[case::two_of_three_groups(
    &CP8_AIRSHIP_CRASH.replace(r#"{"Type":"Enchantment"},"#, ""),
    CP8_AIRSHIP_CRASH_TEXT
)]
#[case::and_for_one_target_of_three(
    CP8_AIRSHIP_CRASH,
    "Destroy target artifact, enchantment, and creature with flying."
)]
#[case::four_groups_of_two_choices(
    CP8_TERMINAL_CRITICISM,
    "Destroy target blue creature, red creature, blue planeswalker, or red planeswalker. You gain 1 life."
)]
#[case::no_change_otherwise(
    CP8_WOLF_STRIKE,
    "Target creature you control gets +0/+0 until end of turn. If it's night, it gets +2/+0 until end of turn instead. Then it deals damage equal to its power to target creature you don't control."
)]
fn cp8_never_writes_other_data(#[case] json: &str, #[case] clause: &str) {
    assert!(!cp8_written(json, clause), "{clause}");
}
