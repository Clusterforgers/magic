//! Goal: continuous effects and statics read back as printed — abilities granted in quotes, changes joined in one sentence, sizes that change instead on a condition, keywords whose cost is each card's mana cost, evasion for a turn (the duration first too) or a combat, counts of a block, the activated abilities of others, bites after a change, groups sharing a quality, selectors in word order — and a near miss of each is refused.
use super::*;

/// Whether some wording the checker accepts for the ability is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| crate::compile::same_written_text(wording, clause))
}

/// Asserts that the ability is written as the clause.
fn reads_back(json: &str, clause: &str) {
    assert!(
        written(json, clause),
        "{clause}: {:?}",
        written_variants(&ability(json))
    );
}

#[rstest]
#[case::static_grant_with_size(
    r#"{"Static":{"affected":"Attached","mods":[{"GrantAbility":{"Triggered":{"when":{"Attacks":{"what":["This"]}},"if":{"Compare":{"left":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"op":"Ge","right":10}},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":10,"toughness":10}}],"duration":"UntilEndOfTurn"}}]}}},{"GrantAbility":{"Rule":{"rule":{"NoMaxHandSize":"You"}}}}]}}"#,
    "Enchanted creature has \"You have no maximum hand size\" and \"Whenever this creature attacks, if you have ten or more cards in hand, it gets +10/+10 until end of turn.\""
)]
#[case::treasure(
    r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":"Trample"},{"GrantAbility":{"Triggered":{"when":{"AnyOf":[{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},{"DealsDamage":{"source":["This"],"to":{"Each":[{"Type":"Planeswalker"}]},"combat":true}}]},"effects":[{"CreateToken":{"token":{"Named":"treasure"},"count":"Triggering"}}]}}}]}}"#,
    "Equipped creature gets +1/+1 and has trample and \"Whenever this creature deals combat damage to a player or planeswalker, create that many Treasure tokens.\""
)]
#[case::activated(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetController":"You"}],"duration":"UntilEndOfTurn"}},{"Untap":{"what":{"Target":0}}},{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Haste"}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":{"Target":0},"mods":[{"GrantAbility":{"Triggered":{"when":{"AnyOf":[{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},{"DealsDamage":{"source":["This"],"to":{"Each":[{"Type":"Battle"}]},"combat":true}}]},"effects":[{"CreateToken":{"token":{"Named":"treasure"}}}]}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Gain control of target creature until end of turn. Untap that creature. Until end of turn, it gains haste and \"Whenever this creature deals combat damage to a player or battle, create a Treasure token.\""
)]
#[case::static_trigger(
    r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":2,"toughness":0}},{"GrantAbility":{"Triggered":{"when":{"BecomesTarget":{"what":["This"],"by":["Spell"]}},"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":2}}]}}}]}}"#,
    "Equipped creature gets +2/+0 and has \"Whenever this creature becomes the target of a spell, this creature deals 2 damage to any target.\""
)]
#[case::dies_returns(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":2,"toughness":0}}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":{"Target":0},"mods":[{"GrantAbility":{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"This","to":{"Battlefield":{"tapped":true}}}}]}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Until end of turn, target creature gets +2/+0 and gains \"When this creature dies, return it to the battlefield tapped under its owner's control.\""
)]
#[case::with_counter(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"GrantAbility":{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"This","to":{"Battlefield":{"tapped":true,"counters":[["+1/+1",1]]}}}}]}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Until end of turn, target creature gains \"When this creature dies, return it to the battlefield tapped under its owner's control with a +1/+1 counter on it.\""
)]
#[case::joined(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":2,"toughness":0}}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":{"Target":0},"mods":[{"GrantAbility":{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"This","to":{"Battlefield":{}}}}]}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Until end of turn, target creature gets +2/+0 and gains \"When this creature dies, return it to the battlefield under its owner's control.\""
)]
#[case::equipment_maker(
    r#"{"Static":{"affected":{"Each":[{"Subtype":"Clue"},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":{"Equip":"{2}"}},{"AddSubtype":"Equipment"},{"GrantAbility":{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":2,"toughness":0}}]}}}]}}"#,
    "Clues you control are Equipment in addition to their other types and have \"Equipped creature gets +2/+0\" and equip {2}."
)]
#[case::each_an_equipment(
    r#"{"Static":{"affected":{"Each":[{"Subtype":"Food"},{"Not":{"Type":"Creature"}},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":{"Equip":"{1}"}},{"AddSubtype":"Equipment"},{"GrantAbility":{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}}]}}"#,
    "Each noncreature Food you control is an Equipment with equip {1} and \"Equipped creature gets +1/+1.\""
)]
#[case::static_in_quotes(
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},"Commander",{"OwnedBy":"You"}]},"mods":[{"GrantAbility":{"Static":{"affected":{"Each":[{"Type":"Creature"},"Token",{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":2,"toughness":2}}]}}}]}}"#,
    "Commander creatures you own have \"Creature tokens you control get +2/+2.\""
)]
#[case::static_with_condition_in_quotes(
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"Subtype":"Sliver"}]},"mods":[{"GrantAbility":{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":1}}],"condition":{"Compare":{"left":{"Count":[{"Subtype":"Swamp"},{"ControlledBy":"You"}]},"op":"Ge","right":1}}}}}]}}"#,
    "All Sliver creatures have \"This creature gets +1/+1 as long as you control a Swamp.\""
)]
fn granted_abilities_read_back(#[case] json: &str, #[case] clause: &str) {
    reads_back(json, clause);
}

#[rstest]
#[case::night(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"When":{"condition":"IsNight","then":13,"otherwise":2}}}},"toughness":{"Times":{"by":-1,"of":{"When":{"condition":"IsNight","then":13,"otherwise":2}}}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Target creature gets -2/-2 until end of turn. If it's night, that creature gets -13/-13 until end of turn instead."
)]
#[case::group(
    r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":{"When":{"condition":{"CitysBlessing":"You"},"then":2,"otherwise":1}},"toughness":{"When":{"condition":{"CitysBlessing":"You"},"then":2,"otherwise":1}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Creatures you control get +1/+1 until end of turn. If you have the city's blessing, those creatures get +2/+2 until end of turn instead."
)]
#[case::trigger_target(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"When":{"condition":{"Compare":{"left":{"Tallied":{"who":"EachPlayer","what":"CreaturesDied"}},"op":"Ge","right":1}},"then":13,"otherwise":1}}}},"toughness":{"Times":{"by":-1,"of":{"When":{"condition":{"Compare":{"left":{"Tallied":{"who":"EachPlayer","what":"CreaturesDied"}},"op":"Ge","right":1}},"then":13,"otherwise":1}}}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "When this creature enters, target creature an opponent controls gets -1/-1 until end of turn. If a creature died this turn, that creature gets -13/-13 until end of turn instead."
)]
#[case::bargained(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"When":{"condition":"AdditionalCostPaid","then":5,"otherwise":3}}}},"toughness":{"Times":{"by":-1,"of":{"When":{"condition":"AdditionalCostPaid","then":5,"otherwise":3}}}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Target creature gets -3/-3 until end of turn. If this spell was bargained, that creature gets -5/-5 until end of turn instead."
)]
#[case::count_condition(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"When":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"op":"Ge","right":4}},"then":4,"otherwise":2}},"toughness":{"When":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"op":"Ge","right":4}},"then":4,"otherwise":2}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Target creature gets +2/+2 until end of turn. If you control four or more creatures, that creature gets +4/+4 until end of turn instead."
)]
fn sizes_instead_read_back(#[case] json: &str, #[case] clause: &str) {
    reads_back(json, clause);
}

#[rstest]
#[case::flashback_for_a_turn(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"OwnedBy":"You"},{"In":"Graveyard"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":{"Flashback":["OwnManaCost"]}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "When this creature enters, target instant or sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana cost."
)]
#[case::flashback_to_each(
    r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"In":"Graveyard"},{"OwnedBy":"You"},{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}]},"mods":[{"AddKeyword":{"Flashback":["OwnManaCost"]}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Each instant and sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana cost."
)]
#[case::escape_with_exile(
    r#"{"Static":{"affected":{"Each":[{"OwnedBy":"You"},{"Not":{"Type":"Land"}},{"In":"Graveyard"}]},"mods":[{"AddKeyword":{"Escape":["OwnManaCost",{"ExileFromGraveyard":{"filter":["Other"],"count":3}}]}}]}}"#,
    "Each nonland card in your graveyard has escape. The escape cost is equal to the card's mana cost plus exile three other cards from your graveyard."
)]
#[case::scavenge(
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]},"mods":[{"AddKeyword":{"Scavenge":["OwnManaCost"]}}]}}"#,
    "Each creature card in your graveyard has scavenge. The scavenge cost is equal to its mana cost."
)]
#[case::that_cards_cost(
    r#"{"Static":{"affected":{"Each":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"OwnedBy":"You"},{"In":"Graveyard"}]},"mods":[{"AddKeyword":{"Flashback":["OwnManaCost"]}}]}}"#,
    "Each instant and sorcery card in your graveyard has flashback. The flashback cost is equal to that card's mana cost."
)]
#[case::escape_for_a_turn(
    r#"{"Activated":{"cost":["Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"},{"Supertype":"Legendary"},{"In":"Graveyard"},{"OwnedBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":{"Escape":["OwnManaCost",{"ExileFromGraveyard":{"filter":["Other"],"count":3}}]}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{T}: Target legendary creature card in your graveyard gains escape until end of turn. The escape cost is equal to its mana cost plus exile three other cards from your graveyard."
)]
#[case::harmonize(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"In":"Graveyard"},{"OwnedBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":{"Harmonize":["OwnManaCost"]}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "When this creature enters, target instant or sorcery card in your graveyard gains harmonize until end of turn. Its harmonize cost is equal to its mana cost."
)]
#[case::cost_equal_to_a_count(
    r#"{"Activated":{"cost":["Tap",{"ExileFromGraveyard":{"filter":[],"count":{"Players":"Opponents"}}}],"targets":[{"what":{"Object":[{"Type":"Creature"},{"In":"Graveyard"},{"OwnedBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":{"Encore":["OwnManaCost"]}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{T}, Exile cards from your graveyard equal to the number of opponents you have: Target creature card in your graveyard gains encore until end of turn. The encore cost is equal to its mana cost."
)]
#[case::spells_you_cast(
    r#"{"Static":{"affected":{"Each":[{"Subtype":"Saga"},{"ControlledBy":"You"},{"In":"Stack"}]},"mods":[{"AddKeyword":{"Replicate":["OwnManaCost"]}}]}}"#,
    "Each Saga spell you cast has replicate. The replicate cost is equal to its mana cost."
)]
fn own_cost_keywords_read_back(#[case] json: &str, #[case] clause: &str) {
    reads_back(json, clause);
}

#[rstest]
#[case::power_or_less(
    r#"{"Activated":{"cost":"{3}{G}","effects":[{"Continuous":{"affected":"This","mods":[{"CantBeBlockedBy":[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Le","to":2}}]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{3}{G}: This creature can't be blocked by creatures with power 2 or less this turn."
)]
#[case::except_haste(
    r#"{"Activated":{"cost":"{1}","effects":[{"Continuous":{"affected":"This","mods":[{"CantBeBlockedBy":[{"Type":"Creature"},{"Not":{"HasKeyword":"Haste"}}]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{1}: This creature can't be blocked this turn except by creatures with haste."
)]
#[case::except_walls(
    r#"{"Activated":{"cost":[{"Mana":"{4}"},"Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"CantBeBlockedBy":[{"Type":"Creature"},{"Not":{"Subtype":"Wall"}}]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{4}, {T}: Target creature can't be blocked this turn except by Walls."
)]
#[case::this_combat(
    r#"{"Triggered":{"when":{"AttacksAlone":{"what":["This"]}},"effects":[{"Continuous":{"affected":"This","mods":["CantBeBlocked"],"duration":"UntilEndOfCombat"}}]}}"#,
    "Whenever ~ attacks alone, it can't be blocked this combat."
)]
#[case::by_walls(
    r#"{"Activated":{"cost":["Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"CantBeBlockedBy":[{"Subtype":"Wall"}]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{T}: Target creature can't be blocked by Walls this turn."
)]
#[case::power_or_greater(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":1,"toughness":1}}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":{"Target":0},"mods":[{"CantBeBlockedBy":[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Ge","to":3}}]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Target creature you control gets +1/+1 until end of turn. It can't be blocked by creatures with power 3 or greater this turn."
)]
#[case::duration_first(
    r#"{"Triggered":{"when":{"Caused":{"inner":{"Batch":{"CountersPut":{"what":[{"Type":"Creature"}],"each":true}}},"by":"You"}},"effects":[{"Continuous":{"affected":"Triggering","mods":[{"CantBeBlockedBy":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever you put one or more counters on a creature, until end of turn, that creature can't be blocked by creatures your opponents control."
)]
#[case::duration_first_after_a_cost(
    r#"{"Activated":{"cost":["Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"CantBeBlockedBy":[{"Subtype":"Wall"}]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{T}: Until end of turn, target creature can't be blocked by Walls."
)]
fn evasion_for_a_turn_reads_back(#[case] json: &str, #[case] clause: &str) {
    reads_back(json, clause);
}

#[rstest]
#[case::blocking_it(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"]}},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},"toughness":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever this creature becomes blocked, it gets +1/+1 until end of turn for each creature blocking it."
)]
#[case::two_each(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"]}},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":{"Times":{"by":2,"of":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]}}},"toughness":{"Times":{"by":2,"of":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]}}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever this creature becomes blocked, it gets +2/+2 until end of turn for each creature blocking it."
)]
#[case::it_blocks(
    r#"{"Triggered":{"when":{"Blocks":{"what":["This"]}},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"BlockedBy":"This"}]},"toughness":{"Count":[{"Type":"Creature"},{"BlockedBy":"This"}]}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever this creature blocks, it gets +1/+1 until end of turn for each creature it's blocking."
)]
#[case::beyond_the_first(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"]}},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"When":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},"op":"Ge","right":1}},"then":{"Sum":[{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},-1]},"otherwise":0}}}},"toughness":{"Times":{"by":-1,"of":{"When":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},"op":"Ge","right":1}},"then":{"Sum":[{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},-1]},"otherwise":0}}}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever this creature becomes blocked, it gets -1/-1 until end of turn for each creature blocking it beyond the first."
)]
#[case::event_creature(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":[{"Subtype":"Beast"}]}},"effects":[{"Continuous":{"affected":"Triggering","mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"Blocks":"Triggering"}]},"toughness":{"Count":[{"Type":"Creature"},{"Blocks":"Triggering"}]}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever a Beast becomes blocked, it gets +1/+1 until end of turn for each creature blocking it."
)]
fn block_counts_read_back(#[case] json: &str, #[case] clause: &str) {
    reads_back(json, clause);
}

#[rstest]
#[case::exiled_with_it(
    r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":{"Each":[{"Type":"Creature"},{"ExiledWith":"This"},{"In":"Exile"}]}}]}}"#,
    "This creature has all activated abilities of all creature cards exiled with it."
)]
#[case::all_graveyards(
    r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":{"Each":[{"Type":"Creature"},{"In":"Graveyard"}]}}]}}"#,
    "As long as this creature is on the battlefield, it has all activated abilities of all creature cards in all graveyards."
)]
#[case::the_exiled_card(
    r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]}}]}}"#,
    "This artifact has all activated abilities of the exiled card."
)]
#[case::group_has(
    r#"{"Static":{"affected":{"Each":[{"Subtype":"Food"},{"ControlledBy":"You"}]},"mods":[{"GainAbilitiesOf":{"Each":[{"Type":"Creature"},{"ExiledWith":"This"},{"In":"Exile"}]}}]}}"#,
    "Foods you control have all activated abilities of all creature cards exiled with this creature."
)]
#[case::your_graveyard(
    r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":{"Each":[{"Subtype":"Elf"},{"OwnedBy":"You"},{"In":"Graveyard"}]}}]}}"#,
    "~ has all activated abilities of all Elf cards in your graveyard."
)]
#[case::each_other(
    r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":{"Each":[{"Type":"Creature"},"Other",{"HasCounter":"+1/+1"}]}}]}}"#,
    "~ has all activated abilities of each other creature with a +1/+1 counter on it."
)]
#[case::not_the_same_name(
    r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},{"Not":{"SharesName":"This"}}]}}]}}"#,
    "~ has all activated abilities of creatures you control that don't have the same name as this creature."
)]
fn abilities_of_others_read_back(#[case] json: &str, #[case] clause: &str) {
    reads_back(json, clause);
}

#[rstest]
#[case::it_deals(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":1,"toughness":0}}],"duration":"UntilEndOfTurn"}},{"DealDamage":{"source":{"Target":0},"to":{"Target":1},"amount":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#,
    "Target creature you control gets +1/+0 until end of turn. It deals damage equal to its power to target creature an opponent controls."
)]
#[case::then_it_deals(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"Type":"Creature"},{"Not":{"Is":{"Target":0}}}]},"bounds":{"min":0,"max":1}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":"X","toughness":0}}],"duration":"UntilEndOfTurn"}},{"DealDamage":{"source":{"Target":0},"to":{"Target":1},"amount":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#,
    "Target creature you control gets +X/+0 until end of turn. Then it deals damage equal to its power to up to one other target creature."
)]
#[case::keywords_first(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"Type":"Creature"},{"Not":{"ControlledBy":"You"}}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Vigilance"},{"AddKeyword":"Trample"}],"duration":"UntilEndOfTurn"}},{"DealDamage":{"source":{"Target":0},"to":{"Target":1},"amount":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#,
    "Target creature you control gains vigilance and trample until end of turn. It deals damage equal to its power to target creature you don't control."
)]
#[case::or_planeswalker(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]},{"Not":{"ControlledBy":"You"}}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":1,"toughness":1}}],"duration":"UntilEndOfTurn"}},{"DealDamage":{"source":{"Target":0},"to":{"Target":1},"amount":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#,
    "Target creature you control gets +1/+1 until end of turn. Then it deals damage equal to its power to target creature or planeswalker you don't control."
)]
fn bites_read_back(#[case] json: &str, #[case] clause: &str) {
    reads_back(json, clause);
}

#[rstest]
#[case::artifact_creature(
    r#"{"Activated":{"cost":"{U}","targets":[{"what":{"Object":[{"Type":"Creature"},{"Type":"Artifact"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetColors":["Blue"]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{U}: Target artifact creature becomes blue until end of turn."
)]
#[case::one_or_more(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":1,"max":{"Count":[{"Type":"Creature"}]}}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetColors":["Red"]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "One or more target creatures become red until end of turn."
)]
#[case::base_power(
    r#"{"Activated":{"cost":["Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"},{"HasKeyword":"Flying"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetPower":0}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{T}: Target creature with flying has base power 0 until end of turn."
)]
#[case::shares_a_color(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Each":[{"AnyOf":[{"Is":{"Target":0}},{"SharesColor":{"Target":0}}]},{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Target creature and each other creature that shares a color with it get +1/+1 until end of turn."
)]
#[case::shares_a_type(
    r#"{"Activated":{"cost":["SacrificeSelf"],"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"AnyOf":[{"Is":"Attached"},{"SharesSubtype":"Attached"}]}]},"mods":[{"AddKeyword":{"Protection":[{"Color":"Black"}]}},{"AddKeyword":{"Protection":[{"Color":"Red"}]}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Sacrifice this Aura: Enchanted creature and other creatures that share a creature type with it gain protection from black and from red until end of turn."
)]
#[case::same_name(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":2,"toughness":2}}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":{"Each":[{"SharesName":{"Target":0}},{"Not":{"Is":{"Target":0}}},{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":2,"toughness":2}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Target creature and all other creatures with the same name as that creature get +2/+2 until end of turn."
)]
#[case::targets_in_your_graveyard(
    r#"{"Activated":{"cost":[{"Mana":"{2}"},"Tap","ExileSelf"],"targets":[{"what":{"Object":[{"OwnedBy":"You"},{"In":"Graveyard"}]},"bounds":{"min":0,"max":5}}],"effects":[{"Move":{"what":{"Target":0},"to":{"Library":{"place":"Shuffled"}}}}]}}"#,
    "{2}, {T}, Exile ~: Shuffle up to five target cards from your graveyard into your library."
)]
fn groups_and_word_order_read_back(#[case] json: &str, #[case] clause: &str) {
    reads_back(json, clause);
}

#[rstest]
#[case::grants_dies_returns(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":2,"toughness":0}}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":{"Target":0},"mods":[{"GrantAbility":{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"This","to":{"Battlefield":{"tapped":true}}}}]}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Until end of turn, target creature gets +2/+0 and gains \"When this creature dies, return it to the battlefield tapped under your control.\""
)]
#[case::grants_with_counter(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"GrantAbility":{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"This","to":{"Battlefield":{"tapped":true,"counters":[["+1/+1",1]]}}}}]}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Until end of turn, target creature gains \"When this creature dies, return it to the battlefield tapped under its owner's control with two +1/+1 counters on it.\""
)]
#[case::grants_treasure(
    r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":"Trample"},{"GrantAbility":{"Triggered":{"when":{"AnyOf":[{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},{"DealsDamage":{"source":["This"],"to":{"Each":[{"Type":"Planeswalker"}]},"combat":true}}]},"effects":[{"CreateToken":{"token":{"Named":"treasure"},"count":"Triggering"}}]}}}]}}"#,
    "Equipped creature gets +1/+1 and has trample and \"Whenever this creature deals combat damage to a player or planeswalker, create that many Food tokens.\""
)]
#[case::instead_night(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"When":{"condition":"IsNight","then":13,"otherwise":2}}}},"toughness":{"Times":{"by":-1,"of":{"When":{"condition":"IsNight","then":13,"otherwise":2}}}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Target creature gets -2/-2 until end of turn. If it's night, that creature gets -13/-13 until end of turn as well."
)]
#[case::instead_trigger_target(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"When":{"condition":{"Compare":{"left":{"Tallied":{"who":"EachPlayer","what":"CreaturesDied"}},"op":"Ge","right":1}},"then":13,"otherwise":1}}}},"toughness":{"Times":{"by":-1,"of":{"When":{"condition":{"Compare":{"left":{"Tallied":{"who":"EachPlayer","what":"CreaturesDied"}},"op":"Ge","right":1}},"then":13,"otherwise":1}}}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "When this creature enters, target creature an opponent controls gets -1/-1 until end of turn. If a creature died this turn, that creature gets -12/-12 until end of turn instead."
)]
#[case::instead_count_condition(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"When":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"op":"Ge","right":4}},"then":4,"otherwise":2}},"toughness":{"When":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"op":"Ge","right":4}},"then":4,"otherwise":2}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Target creature gets +2/+2 until end of turn. If you control three or more creatures, that creature gets +4/+4 until end of turn instead."
)]
#[case::own_flashback_for_a_turn(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"OwnedBy":"You"},{"In":"Graveyard"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":{"Flashback":["OwnManaCost"]}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "When this creature enters, target instant or sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana value."
)]
#[case::own_escape_with_exile(
    r#"{"Static":{"affected":{"Each":[{"OwnedBy":"You"},{"Not":{"Type":"Land"}},{"In":"Graveyard"}]},"mods":[{"AddKeyword":{"Escape":["OwnManaCost",{"ExileFromGraveyard":{"filter":["Other"],"count":3}}]}}]}}"#,
    "Each nonland card in your graveyard has escape. The escape cost is equal to the card's mana cost plus exile two other cards from your graveyard."
)]
#[case::own_scavenge(
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]},"mods":[{"AddKeyword":{"Scavenge":["OwnManaCost"]}}]}}"#,
    "Each creature card in your graveyard has scavenge. The unearth cost is equal to its mana cost."
)]
#[case::evasion_power_or_less(
    r#"{"Activated":{"cost":"{3}{G}","effects":[{"Continuous":{"affected":"This","mods":[{"CantBeBlockedBy":[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Le","to":2}}]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{3}{G}: This creature can't be blocked by creatures with power 3 or less this turn."
)]
#[case::evasion_except_haste(
    r#"{"Activated":{"cost":"{1}","effects":[{"Continuous":{"affected":"This","mods":[{"CantBeBlockedBy":[{"Type":"Creature"},{"Not":{"HasKeyword":"Haste"}}]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{1}: This creature can't be blocked this turn except by creatures with flying."
)]
#[case::evasion_this_combat(
    r#"{"Triggered":{"when":{"AttacksAlone":{"what":["This"]}},"effects":[{"Continuous":{"affected":"This","mods":["CantBeBlocked"],"duration":"UntilEndOfCombat"}}]}}"#,
    "Whenever ~ attacks alone, it can't be blocked this turn."
)]
#[case::beyond_the_first_without_a_floor(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"]}},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"Sum":[{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},-1]}}},"toughness":{"Times":{"by":-1,"of":{"Sum":[{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},-1]}}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever this creature becomes blocked, it gets -1/-1 until end of turn for each creature blocking it beyond the first."
)]
#[case::beyond_the_first_of_another_count(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"]}},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"When":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"}]},"op":"Ge","right":1}},"then":{"Sum":[{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},-1]},"otherwise":0}}}},"toughness":{"Times":{"by":-1,"of":{"When":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"}]},"op":"Ge","right":1}},"then":{"Sum":[{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},-1]},"otherwise":0}}}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever this creature becomes blocked, it gets -1/-1 until end of turn for each creature blocking it beyond the first."
)]
#[case::beyond_the_second(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"]}},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":{"Times":{"by":-1,"of":{"When":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},"op":"Ge","right":3}},"then":{"Sum":[{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},-1]},"otherwise":0}}}},"toughness":{"Times":{"by":-1,"of":{"When":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},"op":"Ge","right":3}},"then":{"Sum":[{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},-1]},"otherwise":0}}}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever this creature becomes blocked, it gets -1/-1 until end of turn for each creature blocking it beyond the first."
)]
#[case::counts_blocking_it(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"]}},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},"toughness":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever this creature becomes blocked, it gets +1/+1 until end of turn for each creature blocking it beyond the first."
)]
#[case::counts_it_blocks(
    r#"{"Triggered":{"when":{"Blocks":{"what":["This"]}},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"BlockedBy":"This"}]},"toughness":{"Count":[{"Type":"Creature"},{"BlockedBy":"This"}]}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever this creature blocks, it gets +1/+1 until end of turn for each creature blocking it."
)]
#[case::counts_two_each(
    r#"{"Triggered":{"when":{"BecomesBlocked":{"what":["This"]}},"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":{"Times":{"by":2,"of":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]}}},"toughness":{"Times":{"by":2,"of":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]}}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever this creature becomes blocked, it gets +1/+1 until end of turn for each creature blocking it."
)]
#[case::gains_all_graveyards(
    r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":{"Each":[{"Type":"Creature"},{"In":"Graveyard"}]}}]}}"#,
    "As long as this creature is on the battlefield, it has all activated abilities of all creature cards in your graveyard."
)]
#[case::gains_the_exiled_card(
    r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]}}]}}"#,
    "This artifact has all activated abilities of all cards exiled with it."
)]
#[case::gains_exiled_with_it(
    r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":{"Each":[{"Type":"Creature"},{"ExiledWith":"This"},{"In":"Exile"}]}}]}}"#,
    "This creature has all activated abilities of all land cards exiled with it."
)]
#[case::bite_it_deals(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":1,"toughness":0}}],"duration":"UntilEndOfTurn"}},{"DealDamage":{"source":{"Target":0},"to":{"Target":1},"amount":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#,
    "Target creature you control gets +1/+0 until end of turn. It deals damage equal to its toughness to target creature an opponent controls."
)]
#[case::bite_then_it_deals(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"Object":[{"Type":"Creature"},{"Not":{"Is":{"Target":0}}}]},"bounds":{"min":0,"max":1}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":"X","toughness":0}}],"duration":"UntilEndOfTurn"}},{"DealDamage":{"source":{"Target":0},"to":{"Target":1},"amount":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#,
    "Target creature you control gets +X/+0 until end of turn. Then it deals damage equal to its power to any target."
)]
#[case::order_artifact_creature(
    r#"{"Activated":{"cost":"{U}","targets":[{"what":{"Object":[{"Type":"Creature"},{"Type":"Artifact"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetColors":["Blue"]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{U}: Target creature artifact becomes blue until end of turn."
)]
#[case::order_one_or_more(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":1,"max":{"Count":[{"Type":"Creature"}]}}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetColors":["Red"]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "One or more target creatures become blue until end of turn."
)]
#[case::order_base_power(
    r#"{"Activated":{"cost":["Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"},{"HasKeyword":"Flying"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetPower":0}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{T}: Target creature with flying has base power 1 until end of turn."
)]
#[case::order_same_name(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":2,"toughness":2}}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":{"Each":[{"SharesName":{"Target":0}},{"Not":{"Is":{"Target":0}}},{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":2,"toughness":2}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Target creature and each other creature that shares a color with it get +2/+2 until end of turn."
)]
#[case::grants_equipment_maker(
    r#"{"Static":{"affected":{"Each":[{"Subtype":"Clue"},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":{"Equip":"{2}"}},{"AddSubtype":"Equipment"},{"GrantAbility":{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":2,"toughness":0}}]}}}]}}"#,
    "Clues you control are Equipment in addition to their other types and have \"Equipped creature gets +2/+0\" and equip {3}."
)]
#[case::grants_static_in_quotes(
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},"Commander",{"OwnedBy":"You"}]},"mods":[{"GrantAbility":{"Static":{"affected":{"Each":[{"Type":"Creature"},"Token",{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":2,"toughness":2}}]}}}]}}"#,
    "Commander creatures you own have \"Creature tokens you control get +1/+1.\""
)]
#[case::instead_zero_with_keywords(
    r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":{"When":{"condition":"Kicked","then":1,"otherwise":0}},"toughness":{"When":{"condition":"Kicked","then":1,"otherwise":0}}}},{"AddKeyword":"FirstStrike"}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Creatures you control gain first strike and get +0/+0 until end of turn. If this spell was kicked, instead until end of turn, each creature you control gains first strike and gets +1/+1."
)]
#[case::order_targets_in_your_graveyard(
    &r#"{"Activated":{"cost":[{"Mana":"{2}"},"Tap","ExileSelf"],"targets":[{"what":{"Object":[{"OwnedBy":"You"},{"In":"Graveyard"}]},"bounds":{"min":0,"max":5}}],"effects":[{"Move":{"what":{"Target":0},"to":{"Library":{"place":"Shuffled"}}}}]}}"#.replace(r#""max":5"#, r#""max":4"#),
    "{2}, {T}, Exile ~: Shuffle up to five target cards from your graveyard into your library."
)]
#[case::duration_first_other_blockers(
    r#"{"Activated":{"cost":["Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"CantBeBlockedBy":[{"Subtype":"Wall"}]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{T}: Until end of turn, target creature can't be blocked by Goblins."
)]
#[case::duration_first_for_a_combat(
    r#"{"Triggered":{"when":{"AttacksAlone":{"what":["This"]}},"effects":[{"Continuous":{"affected":"This","mods":["CantBeBlocked"],"duration":"UntilEndOfCombat"}}]}}"#,
    "Whenever ~ attacks alone, until end of turn, it can't be blocked."
)]
fn near_misses_are_refused(#[case] json: &str, #[case] clause: &str) {
    assert!(!written(json, clause), "{clause}");
}
