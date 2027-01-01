//! Goal: damage and tokens read back in the words cards print for them: an amount or count that changes under a condition ("... instead"), a recipient only the trigger or the attachment names, counts of the player dealt damage, multiples, "for each" and "equal to", the colors of mana spent, several targets and any other target, token keywords, named tokens and Equipment; data with another condition, recipient, count, number or keyword never does.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn dt1_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

const DT1_BRIMSTONE_VOLLEY: &str = r#"{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"When":{"condition":{"Compare":{"left":{"Tallied":{"who":"EachPlayer","what":"CreaturesDied"}},"op":"Ge","right":1}},"then":5,"otherwise":3}}}}]}}"#;
const DT1_BRIMSTONE_VOLLEY_TEXT: &str =
    "~ deals 3 damage to any target. ~ deals 5 damage instead if a creature died this turn.";
const DT1_CONQUERORS_PLEDGE: &str = r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Kor Soldier","colors":["White"],"types":["Creature"],"subtypes":["Kor","Soldier"],"power":1,"toughness":1}},"count":{"When":{"condition":"Kicked","then":12,"otherwise":6}}}}]}}"#;
const DT1_CONQUERORS_PLEDGE_TEXT: &str = "Create six 1/1 white Kor Soldier creature tokens. If this spell was kicked, create twelve of those tokens instead.";
const DT1_BRING_LOW: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"When":{"condition":{"Compare":{"left":{"CountOf":{"of":{"Target":0},"filter":[{"Type":"Creature"},{"HasCounter":"+1/+1"}]}},"op":"Ge","right":1}},"then":5,"otherwise":3}}}}]}}"#;
const DT1_BRING_LOW_TEXT: &str = "~ deals 3 damage to target creature. If that creature has a +1/+1 counter on it, ~ deals 5 damage to it instead.";
const DT1_SULFUROUS_BLAST: &str = r#"{"Spell":{"effects":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"}]},"amount":{"When":{"condition":{"All":[{"CountOf":{"subject":"This","selector":[{"WasCast":{"by":"You"}}],"op":"Ge","right":1}},{"Any":[{"Step":"Main1"},{"Step":"Main2"}]},"YourTurn"]},"then":3,"otherwise":2}}}},{"DealDamage":{"to":"EachPlayer","amount":{"When":{"condition":{"All":[{"CountOf":{"subject":"This","selector":[{"WasCast":{"by":"You"}}],"op":"Ge","right":1}},{"Any":[{"Step":"Main1"},{"Step":"Main2"}]},"YourTurn"]},"then":3,"otherwise":2}}}}]}}"#;
const DT1_SULFUROUS_BLAST_TEXT: &str = "~ deals 2 damage to each creature and each player. If you cast this spell during your main phase, ~ deals 3 damage to each creature and each player instead.";
const DT1_GANGRENOUS_ZOMBIES: &str = r#"{"Activated":{"cost":["Tap","SacrificeSelf"],"effects":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"}]},"amount":{"When":{"condition":{"Compare":{"left":{"Count":[{"Subtype":"Swamp"},{"Supertype":"Snow"},{"ControlledBy":"You"}]},"op":"Eq","right":0}},"then":1,"otherwise":2}}}},{"DealDamage":{"to":"EachPlayer","amount":{"When":{"condition":{"Compare":{"left":{"Count":[{"Subtype":"Swamp"},{"Supertype":"Snow"},{"ControlledBy":"You"}]},"op":"Eq","right":0}},"then":1,"otherwise":2}}}}]}}"#;
const DT1_GANGRENOUS_ZOMBIES_TEXT: &str = "{T}, Sacrifice this creature: This creature deals 1 damage to each creature and each player. If you control a snow Swamp, this creature deals 2 damage to each creature and each player instead.";
const DT1_SLAYING_FIRE: &str = r#"{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"When":{"condition":{"Compare":{"left":{"ManaSpent":{"of":"Red"}},"op":"Ge","right":3}},"then":4,"otherwise":3}}}}]}}"#;
const DT1_SLAYING_FIRE_TEXT: &str = "~ deals 3 damage to any target. If at least three red mana was spent to cast this spell, it deals 4 damage instead.";
const DT1_THUNDERDRUM_SOLOIST: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}],"by":"You"}},"effects":[{"DealDamage":{"to":"Opponents","amount":{"When":{"condition":{"Compare":{"left":{"Stat":{"of":"Triggering","stat":"ManaSpent"}},"op":"Ge","right":5}},"then":3,"otherwise":1}}}}]}}"#;
const DT1_THUNDERDRUM_SOLOIST_TEXT: &str = "Whenever you cast an instant or sorcery spell, this creature deals 1 damage to each opponent. If five or more mana was spent to cast that spell, this creature deals 3 damage to each opponent instead.";
const DT1_ANAX: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"AnyOf":["This",{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":"Other"},{"Not":{"Not":"Token"}},{"Not":{"ControlledBy":"You"}}]}}]}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Satyr","colors":["Red"],"types":["Creature"],"subtypes":["Satyr"],"power":1,"toughness":1,"abilities":[{"Static":{"affected":"This","mods":["CantBlock"]}}]}},"count":{"When":{"condition":{"Compare":{"left":{"Stat":{"of":"Triggering","stat":"Power"}},"op":"Ge","right":4}},"then":2,"otherwise":1}}}}]}}"#;
const DT1_ANAX_TEXT: &str = "Whenever ~ or another nontoken creature you control dies, create a 1/1 red Satyr creature token with \"This token can't block.\" If the creature had power 4 or greater, create two of those tokens instead.";
const DT1_HELLRIDER: &str = r#"{"Triggered":{"when":{"Attacks":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}]}},"effects":[{"DealDamage":{"to":"Against","amount":1}}]}}"#;
const DT1_HELLRIDER_TEXT: &str = "Whenever a creature you control attacks, this creature deals 1 damage to the player or planeswalker it's attacking.";
const DT1_RAKDOS_ROUSTABOUT: &str = r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"]}},"effects":[{"DealDamage":{"to":"Against","amount":1}}]}}"#;
const DT1_RAKDOS_ROUSTABOUT_TEXT: &str = "Whenever this creature becomes blocked, it deals 1 damage to the player or planeswalker it's attacking.";
const DT1_ACOLYTE_OF_THE_INFERNO: &str = r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"],"by":[{"Type":"Creature"}]}},"effects":[{"DealDamage":{"to":"Dealer","amount":2}}]}}"#;
const DT1_ACOLYTE_OF_THE_INFERNO_TEXT: &str =
    "Whenever this creature becomes blocked by a creature, it deals 2 damage to that creature.";
const DT1_BATTLE_STRAIN: &str = r#"{"Triggered":{"when":{"Blocks":{"what":[{"Type":"Creature"}]}},"effects":[{"DealDamage":{"to":{"ControllerOf":"Dealer"},"amount":1}}]}}"#;
const DT1_BATTLE_STRAIN_TEXT: &str =
    "Whenever a creature blocks, this enchantment deals 1 damage to that creature's controller.";
const DT1_RETROMANCER: &str = r#"{"Triggered":{"when":{"BecomesTarget":{"what":["This"]}},"effects":[{"DealDamage":{"to":{"ControllerOf":"Dealer"},"amount":3}}]}}"#;
const DT1_RETROMANCER_TEXT: &str = "Whenever this creature becomes the target of a spell or ability, this creature deals 3 damage to that spell or ability's controller.";
const DT1_GREMLIN_INFESTATION: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"effects":[{"DealDamage":{"to":{"ControllerOf":"Attached"},"amount":2}}]}}"#;
const DT1_GREMLIN_INFESTATION_TEXT: &str = "At the beginning of your end step, this Aura deals 2 damage to enchanted artifact's controller.";
const DT1_ENSLAVE: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"DealDamage":{"source":"Attached","to":{"OwnerOf":"Attached"},"amount":1}}]}}"#;
const DT1_ENSLAVE_TEXT: &str =
    "At the beginning of your upkeep, enchanted creature deals 1 damage to its owner.";
const DT1_FATAL_ATTRACTION: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"DealDamage":{"to":"Attached","amount":4}}]}}"#;
const DT1_FATAL_ATTRACTION_TEXT: &str =
    "At the beginning of your upkeep, this Aura deals 4 damage to enchanted creature.";
const DT1_BARBED_WIRE: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"DealDamage":{"to":"ActivePlayer","amount":1}}]}}"#;
const DT1_BARBED_WIRE_TEXT: &str =
    "At the beginning of each player's upkeep, this artifact deals 1 damage to that player.";
const DT1_GENEROUS_PLUNDERER: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"DealDamage":{"to":"Defending","amount":{"Count":[{"Type":"Artifact"},{"ControlledBy":"Defending"}]}}}]}}"#;
const DT1_GENEROUS_PLUNDERER_TEXT: &str = "Whenever this creature attacks, it deals damage to defending player equal to the number of artifacts they control.";
const DT1_ANCIENT_RUNES: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"DealDamage":{"to":"Triggering","amount":{"Count":[{"Type":"Artifact"},{"ControlledBy":"ActivePlayer"}]}}}]}}"#;
const DT1_ANCIENT_RUNES_TEXT: &str = "At the beginning of each player's upkeep, this enchantment deals damage to that player equal to the number of artifacts they control.";
const DT1_JOVIAL_EVIL: &str = r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"Times":{"by":2,"of":{"Count":[{"Type":"Creature"},{"Color":"White"},{"ControlledBy":{"Target":0}}]}}}}}]}}"#;
const DT1_JOVIAL_EVIL_TEXT: &str = "~ deals X damage to target opponent, where X is twice the number of white creatures that player controls.";
const DT1_NIKO_ARIS: &str = r#"{"Loyalty":{"cost":{"Minus":1},"targets":[{"what":{"Object":[{"Type":"Creature"},"Tapped"]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"Times":{"by":2,"of":{"Tallied":{"who":"You","what":"Drawn"}}}}}}]}}"#;
const DT1_NIKO_ARIS_TEXT: &str =
    "−1: ~ deals 2 damage to target tapped creature for each card you've drawn this turn.";
const DT1_FURIOUS_REPRISAL: &str = r#"{"Spell":{"targets":[{"what":"AnyTarget","bounds":{"min":2,"max":2}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":2}}]}}"#;
const DT1_FURIOUS_REPRISAL_TEXT: &str = "~ deals 2 damage to each of two targets.";
const DT1_STORM_OF_STEEL: &str = r#"{"Spell":{"targets":[{"what":"AnyTarget","bounds":{"min":1,"max":2}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":2}}]}}"#;
const DT1_STORM_OF_STEEL_TEXT: &str = "~ deals 2 damage to each of one or two targets.";
const DT1_BLACK_PANTHER: &str = r#"{"Triggered":{"when":{"Batch":{"DealsDamage":{"source":[],"to":"This"}}},"targets":[{"what":{"Either":[{"Object":[{"Type":"Creature"},"Other"]},"Player",{"Object":[{"Type":"Planeswalker"},"Other"]},{"Object":[{"Type":"Battle"},"Other"]}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":"Triggering"}}]}}"#;
const DT1_BLACK_PANTHER_TEXT: &str =
    "Whenever ~ is dealt damage, he deals that much damage to any other target.";
const DT1_CINDERVINES: &str = r#"{"Activated":{"cost":[{"Mana":"{1}"},"SacrificeSelf"],"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Enchantment"}]}]}}],"effects":[{"Destroy":{"what":{"Target":0}}},{"DealDamage":{"to":{"ControllerOf":{"Target":0}},"amount":2}}]}}"#;
const DT1_CINDERVINES_TEXT: &str = "{1}, Sacrifice this enchantment: Destroy target artifact or enchantment. This enchantment deals 2 damage to that permanent's controller.";
const DT1_CRACKLE_WITH_POWER: &str = r#"{"Spell":{"targets":[{"what":"AnyTarget","bounds":{"min":0,"max":"X"}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"Times":{"by":5,"of":"X"}}}}]}}"#;
const DT1_CRACKLE_WITH_POWER_TEXT: &str = "~ deals five times X damage to each of up to X targets.";
const DT1_FIRE_NATION_ATTACKS: &str = r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Soldier","colors":["Red"],"types":["Creature"],"subtypes":["Soldier"],"power":2,"toughness":2,"abilities":[{"Keyword":{"Macro":{"name":"firebending","amount":1}}}]}},"count":2}}]}}"#;
const DT1_FIRE_NATION_ATTACKS_TEXT: &str =
    "Create two 2/2 red Soldier creature tokens with firebending 1.";
const DT1_DRAGON_BROODMOTHER: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Dragon","colors":["Red","Green"],"types":["Creature"],"subtypes":["Dragon"],"power":1,"toughness":1,"abilities":[{"Keyword":"Flying"},{"Keyword":{"Devour":{"counters":2,"of":[{"Type":"Creature"}]}}}]}}}}]}}"#;
const DT1_DRAGON_BROODMOTHER_TEXT: &str = "At the beginning of each upkeep, create a 1/1 red and green Dragon creature token with flying and devour 2.";
const DT1_FARID: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Artifact"},{"Not":"Token"},{"ControlledBy":"You"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Scrap","types":["Artifact"]}}}}]}}"#;
const DT1_FARID_TEXT: &str = "Whenever a nontoken artifact you control is put into a graveyard from the battlefield, create a colorless artifact token named Scrap.";
const DT1_IRON_HILLS_BLACKSMITH: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Axe","types":["Artifact"],"subtypes":["Equipment"],"abilities":[{"Keyword":{"Equip":"{2}"}},{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":1,"toughness":0}}]}}]}}}}]}}"#;
const DT1_IRON_HILLS_BLACKSMITH_TEXT: &str = "When this creature enters, create a colorless Equipment artifact token named Axe with \"Equipped creature gets +1/+0\" and equip {2}.";
const DT1_SWEEP_THE_SKIES: &str = r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Thopter","types":["Artifact","Creature"],"subtypes":["Thopter"],"power":1,"toughness":1,"abilities":[{"Keyword":"Flying"}]}},"count":"ColorsSpent"}}]}}"#;
const DT1_SWEEP_THE_SKIES_TEXT: &str = "Create a 1/1 colorless Thopter artifact creature token with flying for each color of mana spent to cast this spell.";
const DT1_SPOROGENESIS: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},{"HasCounter":{"Other":"fungus"}}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Saproling","colors":["Green"],"types":["Creature"],"subtypes":["Saproling"],"power":1,"toughness":1}},"count":{"Counters":{"on":"Triggering","counter":{"Other":"fungus"}}}}}]}}"#;
const DT1_SPOROGENESIS_TEXT: &str = "Whenever a creature with a fungus counter on it dies, create a 1/1 green Saproling creature token for each fungus counter on that creature.";

const DT1_ARCANE_OMENS: &str = r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Discard":{"who":{"Target":0},"count":"ColorsSpent"}}]}}"#;
const DT1_ARCANE_OMENS_TEXT: &str = "Target player discards X cards, where X is the number of colors of mana spent to cast this spell.";
const DT1_SENTINEL_SARAH_LYONS: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"if":{"AtTrigger":{"Compare":{"left":{"Count":[{"Type":"Creature"},"Attacking","Other"]},"op":"Ge","right":2}}},"targets":[{"what":"Player"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"Count":[{"Type":"Artifact"},{"ControlledBy":"You"}]}}}]}}"#;
const DT1_SENTINEL_SARAH_LYONS_TEXT: &str = "Whenever ~ and at least two other creatures attack, ~ deals damage equal to the number of artifacts you control to target player.";
const DT1_GLINTING_CREEPER: &str = r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"WithCounters":{"counter":"+1/+1","count":{"Times":{"by":2,"of":"ColorsSpent"}}}}}}"#;
const DT1_GLINTING_CREEPER_TEXT: &str =
    "~ enters with two +1/+1 counters on it for each color of mana spent to cast it.";
const DT1_KROTHUSS: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"targets":[{"what":{"Object":["Other",{"Type":"Creature"},"Attacking"]}}],"effects":[{"CreateToken":{"token":{"CopyOf":{"of":{"Target":0}}},"count":{"When":{"condition":{"Matches":{"subject":{"Target":0},"selector":[{"AnyOf":[{"Subtype":"Kraken"},{"Subtype":"Leviathan"},{"Subtype":"Octopus"},{"Subtype":"Serpent"}]}]}},"then":2,"otherwise":1}},"tapped":true,"attacking":true}}]}}"#;
const DT1_KROTHUSS_TEXT: &str = "Whenever ~ attacks, create a tapped and attacking token that's a copy of another target attacking creature. If that creature is a Kraken, Leviathan, Octopus, or Serpent, create two of those tokens instead.";
const DT1_CREATURE_BOND: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Is":"Attached"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"DealDamage":{"to":{"ControllerOf":"Triggering"},"amount":{"Stat":{"of":"Triggering","stat":"Toughness"}}}}]}}"#;
const DT1_CREATURE_BOND_TEXT: &str = "When enchanted creature dies, ~ deals damage equal to that creature's toughness to the creature's controller.";

#[rstest]
#[case::instead_if_a_creature_died(DT1_BRIMSTONE_VOLLEY, DT1_BRIMSTONE_VOLLEY_TEXT)]
#[case::those_tokens_instead(DT1_CONQUERORS_PLEDGE, DT1_CONQUERORS_PLEDGE_TEXT)]
#[case::that_creature_has_a_counter(DT1_BRING_LOW, DT1_BRING_LOW_TEXT)]
#[case::main_phase_two_recipients(DT1_SULFUROUS_BLAST, DT1_SULFUROUS_BLAST_TEXT)]
#[case::opposite_condition_first(DT1_GANGRENOUS_ZOMBIES, DT1_GANGRENOUS_ZOMBIES_TEXT)]
#[case::red_mana_spent(DT1_SLAYING_FIRE, DT1_SLAYING_FIRE_TEXT)]
#[case::mana_spent_on_that_spell(DT1_THUNDERDRUM_SOLOIST, DT1_THUNDERDRUM_SOLOIST_TEXT)]
#[case::the_creature_had_power(DT1_ANAX, DT1_ANAX_TEXT)]
#[case::player_or_planeswalker_attacked(DT1_HELLRIDER, DT1_HELLRIDER_TEXT)]
#[case::the_blocker(DT1_ACOLYTE_OF_THE_INFERNO, DT1_ACOLYTE_OF_THE_INFERNO_TEXT)]
#[case::the_blockers_controller(DT1_BATTLE_STRAIN, DT1_BATTLE_STRAIN_TEXT)]
#[case::spell_or_abilitys_controller(DT1_RETROMANCER, DT1_RETROMANCER_TEXT)]
#[case::enchanted_artifacts_controller(DT1_GREMLIN_INFESTATION, DT1_GREMLIN_INFESTATION_TEXT)]
#[case::its_owner(DT1_ENSLAVE, DT1_ENSLAVE_TEXT)]
#[case::enchanted_creature(DT1_FATAL_ATTRACTION, DT1_FATAL_ATTRACTION_TEXT)]
#[case::the_active_player(DT1_BARBED_WIRE, DT1_BARBED_WIRE_TEXT)]
#[case::defending_player_they_control(DT1_GENEROUS_PLUNDERER, DT1_GENEROUS_PLUNDERER_TEXT)]
#[case::each_players_upkeep_they_control(DT1_ANCIENT_RUNES, DT1_ANCIENT_RUNES_TEXT)]
#[case::twice_that_player_controls(DT1_JOVIAL_EVIL, DT1_JOVIAL_EVIL_TEXT)]
#[case::damage_for_each(DT1_NIKO_ARIS, DT1_NIKO_ARIS_TEXT)]
#[case::each_of_two_targets(DT1_FURIOUS_REPRISAL, DT1_FURIOUS_REPRISAL_TEXT)]
#[case::each_of_one_or_two_targets(DT1_STORM_OF_STEEL, DT1_STORM_OF_STEEL_TEXT)]
#[case::any_other_target(DT1_BLACK_PANTHER, DT1_BLACK_PANTHER_TEXT)]
#[case::that_permanents_controller(DT1_CINDERVINES, DT1_CINDERVINES_TEXT)]
#[case::five_times_x_up_to_x_targets(DT1_CRACKLE_WITH_POWER, DT1_CRACKLE_WITH_POWER_TEXT)]
#[case::firebending(DT1_FIRE_NATION_ATTACKS, DT1_FIRE_NATION_ATTACKS_TEXT)]
#[case::devour(DT1_DRAGON_BROODMOTHER, DT1_DRAGON_BROODMOTHER_TEXT)]
#[case::named_artifact(DT1_FARID, DT1_FARID_TEXT)]
#[case::equip_last(DT1_IRON_HILLS_BLACKSMITH, DT1_IRON_HILLS_BLACKSMITH_TEXT)]
#[case::each_color_spent(DT1_SWEEP_THE_SKIES, DT1_SWEEP_THE_SKIES_TEXT)]
#[case::each_counter_on_that_creature(DT1_SPOROGENESIS, DT1_SPOROGENESIS_TEXT)]
#[case::instead_if_the_target_is_of_a_subtype(DT1_KROTHUSS, DT1_KROTHUSS_TEXT)]
#[case::colors_spent_as_x(DT1_ARCANE_OMENS, DT1_ARCANE_OMENS_TEXT)]
#[case::colors_spent_to_cast_it(DT1_GLINTING_CREEPER, DT1_GLINTING_CREEPER_TEXT)]
#[case::damage_equal_to_a_count(DT1_SENTINEL_SARAH_LYONS, DT1_SENTINEL_SARAH_LYONS_TEXT)]
#[case::damage_equal_to_a_stat_to_a_named_player(DT1_CREATURE_BOND, DT1_CREATURE_BOND_TEXT)]
fn dt1_damage_and_tokens_read_back(#[case] json: &str, #[case] clause: &str) {
    assert!(
        dt1_written(json, clause),
        "{clause}\n{:#?}",
        written_variants(&ability(json))
    );
}

#[rstest]
#[case::amounts_swapped(&DT1_BRIMSTONE_VOLLEY.replace(r#""then":5,"otherwise":3"#, r#""then":3,"otherwise":5"#), DT1_BRIMSTONE_VOLLEY_TEXT)]
#[case::other_counter(&DT1_BRING_LOW.replace("+1/+1", "-1/-1"), DT1_BRING_LOW_TEXT)]
#[case::end_step(&DT1_SULFUROUS_BLAST.replace(r#"{"Step":"Main2"}"#, r#"{"Step":"End"}"#), DT1_SULFUROUS_BLAST_TEXT)]
#[case::blue_mana(&DT1_SLAYING_FIRE.replace("Red", "Blue"), DT1_SLAYING_FIRE_TEXT)]
#[case::four_mana(&DT1_THUNDERDRUM_SOLOIST.replace(r#""right":5"#, r#""right":4"#), DT1_THUNDERDRUM_SOLOIST_TEXT)]
#[case::toughness(&DT1_ANAX.replace(r#""stat":"Power""#, r#""stat":"Toughness""#), DT1_ANAX_TEXT)]
#[case::attacked_without_an_attack(DT1_RAKDOS_ROUSTABOUT, DT1_RAKDOS_ROUSTABOUT_TEXT)]
#[case::no_blocker_named(&DT1_ACOLYTE_OF_THE_INFERNO.replace(r#","by":[{"Type":"Creature"}]"#, ""), DT1_ACOLYTE_OF_THE_INFERNO_TEXT)]
#[case::the_attackers_controller(&DT1_BATTLE_STRAIN.replace(r#"{"ControllerOf":"Dealer"}"#, r#"{"ControllerOf":"Against"}"#), DT1_BATTLE_STRAIN_TEXT)]
#[case::owner(&DT1_GREMLIN_INFESTATION.replace("ControllerOf", "OwnerOf"), DT1_GREMLIN_INFESTATION_TEXT)]
#[case::defending(&DT1_BARBED_WIRE.replace(r#""to":"ActivePlayer""#, r#""to":"Defending""#), DT1_BARBED_WIRE_TEXT)]
#[case::count_of_yours(&DT1_ANCIENT_RUNES.replace(r#"{"ControlledBy":"ActivePlayer"}"#, r#"{"ControlledBy":"You"}"#), DT1_ANCIENT_RUNES_TEXT)]
#[case::count_of_opponents(&DT1_GENEROUS_PLUNDERER.replace(r#"{"ControlledBy":"Defending"}"#, r#"{"ControlledBy":"Opponents"}"#), DT1_GENEROUS_PLUNDERER_TEXT)]
#[case::three_times(&DT1_JOVIAL_EVIL.replace(r#""by":2"#, r#""by":3"#), DT1_JOVIAL_EVIL_TEXT)]
#[case::three_for_each(&DT1_NIKO_ARIS.replace(r#""by":2"#, r#""by":3"#), DT1_NIKO_ARIS_TEXT)]
#[case::up_to_two(&DT1_FURIOUS_REPRISAL.replace(r#""min":2"#, r#""min":0"#), DT1_FURIOUS_REPRISAL_TEXT)]
#[case::the_source_too(&DT1_BLACK_PANTHER.replace(r#","Other""#, ""), DT1_BLACK_PANTHER_TEXT)]
#[case::owner_of_target(&DT1_CINDERVINES.replace("ControllerOf", "OwnerOf"), DT1_CINDERVINES_TEXT)]
#[case::firebending_two(&DT1_FIRE_NATION_ATTACKS.replace(r#""amount":1"#, r#""amount":2"#), DT1_FIRE_NATION_ATTACKS_TEXT)]
#[case::devour_three(&DT1_DRAGON_BROODMOTHER.replace(r#""counters":2"#, r#""counters":3"#), DT1_DRAGON_BROODMOTHER_TEXT)]
#[case::a_clue_named_scrap(&DT1_FARID.replace(r#""types":["Artifact"]"#, r#""types":["Artifact"],"subtypes":["Clue"]"#), DT1_FARID_TEXT)]
#[case::equip_three(&DT1_IRON_HILLS_BLACKSMITH.replace("{2}", "{3}"), DT1_IRON_HILLS_BLACKSMITH_TEXT)]
#[case::colors_not_counted(&DT1_SWEEP_THE_SKIES.replace(r#""count":"ColorsSpent""#, r#""count":2"#), DT1_SWEEP_THE_SKIES_TEXT)]
#[case::counters_on_this(&DT1_SPOROGENESIS.replace(r#"{"Counters":{"on":"Triggering""#, r#"{"Counters":{"on":"This""#), DT1_SPOROGENESIS_TEXT)]
#[case::a_spell_is_not_it(
    DT1_ARCANE_OMENS,
    "Target player discards a card for each color of mana spent to cast it."
)]
#[case::not_a_serpent(&DT1_KROTHUSS.replace(r#",{"Subtype":"Serpent"}"#, ""), DT1_KROTHUSS_TEXT)]
#[case::party_not_colors(&DT1_ARCANE_OMENS.replace(r#""count":"ColorsSpent""#, r#""count":{"Party":"You"}"#), DT1_ARCANE_OMENS_TEXT)]
#[case::creatures_not_artifacts(&DT1_SENTINEL_SARAH_LYONS.replace(r#"{"Type":"Artifact"}"#, r#"{"Type":"Creature"}"#), DT1_SENTINEL_SARAH_LYONS_TEXT)]
#[case::power_not_toughness(&DT1_CREATURE_BOND.replace(r#""stat":"Toughness""#, r#""stat":"Power""#), DT1_CREATURE_BOND_TEXT)]
#[case::counters_on_an_artifact(&DT1_SPOROGENESIS.replace(r#"{"Type":"Creature"}"#, r#"{"Type":"Artifact"}"#), "Whenever an artifact with a fungus counter on it is put into a graveyard from the battlefield, create a 1/1 green Saproling creature token for each fungus counter on that creature.")]
fn dt1_other_rules_never_read_back(#[case] json: &str, #[case] clause: &str) {
    assert!(
        !dt1_written(json, clause),
        "{clause}\n{:#?}",
        written_variants(&ability(json))
    );
}
