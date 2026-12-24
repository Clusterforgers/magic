//! Goal: a phrase the print says another way is written that way too, and a phrase of another meaning never is: another
//! number, another player, a second target, a quality moved from one group to its neighbor, a step put under a duration.
use rstest::rstest;

use super::super::clw_phrases::{Told, rephrased};

/// An ability with one target, of no other kind.
const ONE: Told = Told {
    targets: 1,
    is_spell: false,
    is_static: false,
};
/// A spell with one target.
const SPELL: Told = Told {
    is_spell: true,
    ..ONE
};
/// A spell with two targets.
const TWO: Told = Told {
    targets: 2,
    ..SPELL
};
/// A static ability.
const STATIC: Told = Told {
    targets: 0,
    is_spell: false,
    is_static: true,
};

#[rstest]
#[case(
    ONE,
    "~ deals X damage to any target, where X is the number of Elves you control plus 2.",
    "~ deals X damage to any target, where X is 2 plus the number of Elves you control."
)]
#[case(
    ONE,
    "Create X Treasure tokens, where X is that spell's mana value.",
    "Create X Treasure tokens, where X is the mana value of that spell."
)]
#[case(
    ONE,
    "You gain life equal to the number of permanents you control that are blue and/or white.",
    "You gain life equal to the number of white and/or blue permanents you control."
)]
#[case(
    ONE,
    "Destroy target noncreature permanent that's blue and/or black.",
    "Destroy target blue or black noncreature permanent."
)]
#[case(
    ONE,
    "When ~ enters, you may return a land you control to its owner's hand. Then sacrifice it if you can't.",
    "When ~ enters, sacrifice it unless you return a land you control to its owner's hand."
)]
#[case(
    ONE,
    "Return up to two target creature cards from your graveyard to the battlefield. Then that creature card also gain haste until end of turn.",
    "Return up to two target creature cards from your graveyard to the battlefield. They gain haste until end of turn."
)]
#[case(
    ONE,
    "~ can't be blocked this turn, then target creature you control can't be blocked this turn.",
    "~ and target creature you control can't be blocked this turn."
)]
#[case(
    ONE,
    "Target player discards a card. That player mills a card.",
    "Target player discards a card, then mills a card."
)]
#[case(
    ONE,
    "~ deals 2 damage to target player and each creature target player controls.",
    "~ deals 2 damage to target player and each creature that player controls."
)]
#[case(
    STATIC,
    "If it's tapped, creature spells you cast cost {2} less to cast.",
    "As long as ~ is tapped, creature spells you cast cost {2} less to cast."
)]
#[case(
    SPELL,
    "Until end of turn, it gets +2/+2.",
    "It gets +2/+2 until end of turn."
)]
#[case(
    SPELL,
    "Target creature gets -1/-0. If you control a Wolf, instead that creature gets -4/-0.",
    "Target creature gets -1/-0. It gets -4/-0 instead if you control a Wolf."
)]
#[case(
    ONE,
    "Gain control of target creature that player controls with mana value 3 or less.",
    "Gain control of target creature with mana value 3 or less that player controls."
)]
#[case(
    ONE,
    "Target land becomes a Plains until end of turn or it becomes an Island until end of turn.",
    "Target land becomes a Plains or an Island until end of turn."
)]
#[case(
    ONE,
    "Target creature gains first strike until end of turn or it gains vigilance until end of turn.",
    "Target creature gains your choice of first strike or vigilance until end of turn."
)]
#[case(
    ONE,
    "Tap three untapped Advisors, Monks, and/or Artificers you control.",
    "Tap three untapped Advisors, Artificers, and/or Monks you control."
)]
#[case(
    ONE,
    "Choose target creature an opponent controls. Detain the chosen creature.",
    "Detain target creature an opponent controls."
)]
#[case(
    ONE,
    "Each opponent loses X life and x is the number of creature cards in their graveyard.",
    "Each opponent loses 1 life for each creature card in that player's graveyard."
)]
#[case(
    STATIC,
    "Equipped creature has protection from white and has protection from blue and from red",
    "Equipped creature has protection from white, blue, and red"
)]
#[case(
    ONE,
    "Destroy target creature or artifact.",
    "Destroy target artifact or creature."
)]
#[case(
    ONE,
    "Return that card to the battlefield and then it is a Phyrexian in addition to its other types.",
    "Return that card to the battlefield. It's a Phyrexian in addition to its other types."
)]
#[case(
    TWO,
    "Target creature attacks this combat if able. It blocks this combat if able. Until end of combat, up to one target creature can't attack or block.",
    "Target creature attacks or blocks this combat if able and up to one target creature can't attack or block this combat."
)]
#[case(
    ONE,
    "Whenever ~, another creature you control, or another artifact you control enters, you gain 1 life.",
    "Whenever ~ or another creature or artifact you control enters, you gain 1 life."
)]
#[case(
    ONE,
    "Whenever another creature you control with haste, another creature you control with flash, or ~ dies, draw a card.",
    "Whenever ~ or another creature you control with flash or haste dies, draw a card."
)]
#[case(
    ONE,
    "Whenever ~ deals combat damage to a player, they lose X life and x is the number of artifacts they control.",
    "Whenever ~ deals combat damage to a player, that player loses 1 life for each artifact they control."
)]
#[case(
    STATIC,
    "Enchanted creature has flying as long as enchanted permanent is an artifact.",
    "Enchanted artifact has flying."
)]
#[case(
    STATIC,
    "As long as no opponent controls a creature, ~ has indestructible.",
    "As long as your opponents control no creatures, ~ has indestructible."
)]
#[case(
    SPELL,
    "Return each card that's artifact and/or creature with mana value X from your graveyard to the battlefield.",
    "Return each artifact and creature card with mana value X from your graveyard to the battlefield."
)]
#[case(
    SPELL,
    "Untap all creatures you control. Then each creature you control also gains flying until end of turn.",
    "Untap all creatures you control. They gain flying until end of turn."
)]
#[case(
    STATIC,
    "Noncreature spells you cast cost {1} less to cast if you control a Wall.",
    "Noncreature spells you cast cost {1} less to cast as long as you control a Wall."
)]
#[case(
    STATIC,
    "Each permanent your opponents control can't be turned face up as long as it's your turn.",
    "Permanents your opponents control can't be turned face up during your turn."
)]
#[case(
    ONE,
    "Create a token that's a copy of target creature you control, except it has \"At the beginning of the end step, sacrifice ~.\" and it has haste.",
    "Create a token that's a copy of target creature you control, except it has haste and \"At the beginning of the end step, sacrifice ~.\""
)]
#[case(
    STATIC,
    "All Forests have base power and toughness 1/1 and are creatures in addition to their other types.",
    "All Forests are 1/1 creatures that are still lands."
)]
#[case(
    STATIC,
    "Equipped creature gets +X/+0. X is the number of instant and sorcery cards in your graveyard and has first strike.",
    "Equipped creature has first strike and gets +1/+0 for each instant and sorcery card in your graveyard."
)]
#[case(
    ONE,
    "You may put a legendary, artifact, or Saga card from among them into your hand.",
    "You may put a historic card from among them into your hand."
)]
#[case(
    ONE,
    "You may exile a card. Return ~ to its owner's hand if you do.",
    "You may exile a card. If you do, return ~ to its owner's hand."
)]
#[case(
    ONE,
    "~ has base power and toughness 4/2 and gains first strike until end of turn.",
    "~ has base power and toughness 4/2 until end of turn and gains first strike until end of turn."
)]
#[case(
    ONE,
    "Whenever you cast a red white spell, draw a card.",
    "Whenever you cast a spell that's both red and white, draw a card."
)]
#[case(
    ONE,
    "Put a +1/+1 counter on ~ and put an indestructible counter on it.",
    "Put a +1/+1 counter and an indestructible counter on ~."
)]
#[case(
    STATIC,
    "As long as there are 1 or more artifact cards in your graveyard, ~ has flying.",
    "~ has flying as long as an artifact card is in your graveyard."
)]
#[case(
    STATIC,
    "As long as you control no other Allies, ~ attacks each combat if able.",
    "~ attacks each combat if able unless you control another Ally."
)]
#[case(
    ONE,
    "When enchanted creature dies, that player may search their library for a card.",
    "When enchanted creature dies, that creature's controller may search their library for a card."
)]
#[case(
    ONE,
    "Whenever ~ enters or a Detective you control is turned face up, draw a card.",
    "Whenever ~ enters and whenever a Detective you control is turned face up, draw a card."
)]
#[case(
    ONE,
    "~ deals 1 damage to each creature without first strike or haste.",
    "~ deals 1 damage to each creature that doesn't have first strike or haste."
)]
#[case(
    TWO,
    "Return target artifact card from your graveyard to your hand. Return target land card from your graveyard to your hand.",
    "Return target artifact card and target land card from your graveyard to your hand."
)]
#[case(
    STATIC,
    "Equipped creature gets +2/+2 and is a Spider in addition to its other creature types and is a Hero in addition to its other creature types.",
    "Equipped creature gets +2/+2 and is a Spider Hero in addition to its other types."
)]
#[case(
    ONE,
    "Until end of turn, ~ has base power and toughness 4/4 and becomes a Rhino and gains trample.",
    "Until end of turn, ~ becomes a Rhino with base power and toughness 4/4 and gains trample."
)]
#[case(
    STATIC,
    "Each creature you control gets +2/+0.",
    "Creatures you control get +2/+0."
)]
#[case(
    ONE,
    "Target opponent loses 2 life and destroy all creatures.",
    "Target opponent loses 2 life. Then destroy all creatures."
)]
#[case(
    ONE,
    "Destroy target creature that entered this turn you control.",
    "Destroy target creature you control that entered this turn."
)]
#[case(
    SPELL,
    "Exile target creature or planeswalker. You gain life equal to the number of counters on that creature or planeswalker.",
    "Exile target creature or planeswalker. You gain life equal to the number of counters on it."
)]
#[case(
    ONE,
    "Whenever ~ deals damage to an opponent, that player discards a card.",
    "Whenever ~ deals damage to an opponent, that opponent discards a card."
)]
#[case(
    STATIC,
    "~ can't attack or block as long as any player controls an enchantment.",
    "~ can't attack or block if an enchantment is on the battlefield."
)]
#[case(
    ONE,
    "{T}, Remove X charge counters from ~: ~ deals X damage to any target.",
    "{T}, Remove any number of charge counters from ~: ~ deals that much damage to any target."
)]
#[case(
    STATIC,
    "Each permanent is an enchantment in addition to its other types.",
    "All permanents are enchantments in addition to their other types."
)]
#[case(
    ONE,
    "Each player returns a creature card from their graveyard to the battlefield.",
    "Each player puts a creature card from their graveyard onto the battlefield."
)]
#[case(
    ONE,
    "{1}{G}: Put a +1/+1 counter on ~ then activate only as a sorcery and draw a card.",
    "{1}{G}: Put a +1/+1 counter on ~ and draw a card. Activate only as a sorcery."
)]
#[case(
    ONE,
    "Whenever one or more creatures you control attack, those creatures gain indestructible until end of turn.",
    "Whenever one or more creatures you control attack, they gain indestructible until end of turn."
)]
#[case(
    STATIC,
    "If a red source would deal damage to a player, it deals that much damage plus 1 instead.",
    "If a red source would deal damage to a player, it deals that much damage plus 1 to that player instead."
)]
#[case(
    ONE,
    "Whenever ~ attacks, until end of turn, if you control a creature with flying, ~ gains flying, then if you control a creature with haste, ~ gains haste. If you control a creature with trample, ~ gains trample.",
    "Whenever ~ attacks, ~ gains flying until end of turn if you control a creature with flying. The same is true for haste and trample."
)]
#[case(
    ONE,
    "Whenever another creature you control that has a +1/+1 counter on it dies, draw a card.",
    "Whenever another creature you control dies, if it had a +1/+1 counter on it, draw a card."
)]
#[case(
    ONE,
    "Whenever another creature that's enchanted or equipped you control dies, draw a card.",
    "Whenever another creature you control dies, if it was enchanted or equipped, draw a card."
)]
#[case(
    STATIC,
    "~ can't be blocked as long as you've cast two or more spells this turn.",
    "~ can't be blocked if you've cast two or more spells this turn."
)]
#[case(
    ONE,
    "Whenever you cast a blue spell, if ~ is a creature, ~ gets +1/+1 until end of turn.",
    "Whenever you cast a blue spell, if ~ is a creature, it gets +1/+1 until end of turn."
)]
#[case(
    SPELL,
    "Exile target creature card from your graveyard. Draw X cards, where X is that creature's toughness.",
    "Exile target creature card from your graveyard. Draw X cards, where X is the exiled card's toughness."
)]
#[case(
    STATIC,
    "~ can't attack or block unless there are five or more +1/+1 counters on it.",
    "~ can't attack or block unless it has five or more +1/+1 counters on it."
)]
#[case(
    STATIC,
    "Prevent that damage if a source you control would deal damage to a creature you control.",
    "Prevent all damage that would be dealt to creatures you control by sources you control."
)]
#[case(
    STATIC,
    "Each spell that's green and/or red you cast costs {1} less to cast.",
    "Each spell you cast that's red or green costs {1} less to cast."
)]
#[case(
    STATIC,
    "All creatures lose flying and lose islandwalk.",
    "All creatures lose flying and islandwalk."
)]
#[case(
    ONE,
    "{3}: Creatures you control gain hexproof until end of turn, then creatures you control can't be blocked this turn.",
    "{3}: Creatures you control gain hexproof until end of turn and can't be blocked this turn."
)]
#[case(
    ONE,
    "When ~ enters, each opponent may search their library for a creature card and puts that card onto the battlefield and shuffle.",
    "When ~ enters, each opponent may search their library for a creature card and put it onto the battlefield. Then each player who searched their library this way shuffles."
)]
#[case(
    ONE,
    "Return an Elf or land card from your graveyard to your hand and draw a card unless you do.",
    "Return a land card or Elf card from your graveyard to your hand. If you can't, draw a card."
)]
#[case(
    STATIC,
    "~ can block only noncreature or nonblack permanents.",
    "~ can't block black creatures."
)]
#[case(
    ONE,
    "~ deals 2 damage to each creature that was dealt damage this turn.",
    "~ deals 2 damage to each creature dealt damage this turn."
)]
#[case(ONE, "Incubate 2 and then incubate 2.", "Incubate 2 twice.")]
#[case(
    ONE,
    "You may have it deal damage to target creature equal to ~'s power.",
    "You may have it deal damage equal to its power to target creature."
)]
#[case::the_first_phase_is_no_pronoun(
    ONE,
    "Whenever fortified land attacks, if it's the first combat phase of the turn, untap fortified land.",
    "Whenever equipped creature attacks, if it's the first combat phase of the turn, untap it."
)]
#[case::the_value_after_a_comma(
    ONE,
    "You may have ~ become an X/X creature with flying where X is the result.",
    "You may have ~ become an X/X creature with flying, where X is the result."
)]
fn a_phrase_is_also_written_the_other_way(
    #[case] told: Told,
    #[case] text: &str,
    #[case] printed: &str,
) {
    let mut written = rephrased(text, &told);
    written.push(text.to_owned());
    assert!(written.iter().any(|w| w == printed), "{written:#?}");
}

#[rstest]
#[case::another_number(
    ONE,
    "~ deals X damage to any target, where X is the number of Elves you control plus 2.",
    "~ deals X damage to any target, where X is 3 plus the number of Elves you control."
)]
#[case::the_sum_of_two_counts(
    ONE,
    "~ deals X damage to any target, where X is the number of Elves you control plus the number of Goblins you control.",
    "~ deals X damage to any target, where X is the number of Goblins you control plus the number of Elves you control plus 2."
)]
#[case::both_colors(
    ONE,
    "Destroy target noncreature permanent that's blue and/or black.",
    "Destroy target blue and black noncreature permanent."
)]
#[case::a_second_target_is_no_that_player(
    TWO,
    "~ deals 2 damage to target player and each creature target player controls.",
    "~ deals 2 damage to target player and each creature that player controls."
)]
#[case::a_second_target_is_no_it(
    TWO,
    "Tap target creature. That creature gets -4/-0.",
    "Tap target creature. It gets -4/-0."
)]
#[case::another_object_than_a_spells_target(
    ONE,
    "Tap target creature. That creature gets -4/-0.",
    "Tap target creature. It gets -4/-0."
)]
#[case::a_payment_kept_a_choice(
    ONE,
    "When ~ enters, you may return a land you control to its owner's hand. Then sacrifice it if you do.",
    "When ~ enters, sacrifice it unless you return a land you control to its owner's hand."
)]
#[case::another_turn(
    ONE,
    "~ can't be blocked this turn, then target creature can't attack this turn.",
    "~ and target creature can't be blocked this turn."
)]
#[case::a_condition_of_a_trigger(
    ONE,
    "If it's tapped, draw a card.",
    "As long as ~ is tapped, draw a card."
)]
#[case::a_step_after_the_change(
    ONE,
    "Until end of turn, it gets +2/+2, then draw a card.",
    "It gets +2/+2, then draw a card until end of turn."
)]
#[case::a_quality_of_the_last_type(
    ONE,
    "Destroy target creature or artifact with mana value 3 or less.",
    "Destroy target artifact or creature with mana value 3 or less."
)]
#[case::a_quality_of_the_first_type(
    ONE,
    "Destroy target tapped creature or artifact.",
    "Destroy target tapped artifact or creature."
)]
#[case::a_longer_list(
    ONE,
    "Destroy target white, blue or black creature.",
    "Destroy target white, black or blue creature."
)]
#[case::two_words_of_a_kind(
    ONE,
    "Whenever you cast an artifact creature spell, you cast an Elf spell, or you cast a Horse creature spell, draw a card.",
    "Whenever you cast an artifact creature spell, Elf spell, or Horse creature spell, draw a card."
)]
#[case::two_changes(
    ONE,
    "Target land becomes a Plains until end of turn or it gains flying until end of turn.",
    "Target land becomes a Plains or flying until end of turn."
)]
#[case::the_chosen_named_again(
    ONE,
    "Choose target creature. Tap the chosen creature. Put a stun counter on the chosen creature.",
    "Tap target creature. Put a stun counter on target creature."
)]
#[case::x_used_twice(
    ONE,
    "Target player loses X life and you gain X life, where X is the number of Elves you control.",
    "Target player loses X life and you gain 1 life for each Elf you control."
)]
#[case::another_count(ONE, "Incubate 2 and then incubate 3.", "Incubate 2 twice.")]
#[case::protection_from_a_kind(
    STATIC,
    "Equipped creature has protection from white and has protection from Dragons",
    "Equipped creature has protection from white and Dragons"
)]
#[case::a_duration_that_would_reach_back(
    TWO,
    "Target creature gains flying. Another target creature gets +2/+2 until end of turn.",
    "Target creature gains flying and another target creature gets +2/+2 until end of turn."
)]
#[case::groups_of_two_words(
    ONE,
    "Whenever ~, another creature you control, or another artifact an opponent controls enters, you gain 1 life.",
    "Whenever ~ or another creature or artifact you control enters, you gain 1 life."
)]
#[case::another_player_loses(
    ONE,
    "Whenever ~ attacks a player, they lose 1 life.",
    "Whenever ~ attacks a player, that player loses 1 life for each artifact they control."
)]
#[case::a_kind_the_print_does_not_name(
    STATIC,
    "Enchanted creature has flying as long as enchanted permanent is legendary.",
    "Enchanted legendary has flying."
)]
#[case::a_creature_of_a_quality(
    STATIC,
    "As long as no opponent controls a creature with flying, ~ has indestructible.",
    "As long as your opponents control no creatures, ~ has indestructible."
)]
#[case::not_all_creatures(
    SPELL,
    "Untap all creatures. Each creature you control gains flying until end of turn.",
    "Untap all creatures. They gain flying until end of turn."
)]
#[case::a_condition_of_a_step(
    ONE,
    "Draw a card if there are 3 or more cards in your graveyard.",
    "Draw a card as long as there are 3 or more cards in your graveyard."
)]
#[case::two_of_the_historic_kinds(
    ONE,
    "You may put a legendary, artifact, or land card into your hand.",
    "You may put a historic card into your hand."
)]
#[case::a_choice_before_the_step(
    ONE,
    "You may return ~ to its owner's hand if you do.",
    "If you do, you may return ~ to its owner's hand."
)]
#[case::either_color(
    ONE,
    "Whenever you cast a red or white spell, draw a card.",
    "Whenever you cast a spell that's both red and white, draw a card."
)]
#[case::two_artifact_cards(
    STATIC,
    "As long as there are 2 or more artifact cards in your graveyard, ~ has flying.",
    "~ has flying as long as an artifact card is in your graveyard."
)]
#[case::the_events_player(
    ONE,
    "Whenever a player sacrifices a creature that dies, that player may draw a card.",
    "Whenever a player sacrifices a creature that dies, that creature's controller may draw a card."
)]
#[case::one_objects_events(
    ONE,
    "Whenever ~ enters or attacks, draw a card.",
    "Whenever ~ enters and whenever attacks, draw a card."
)]
#[case::its_own_power(
    STATIC,
    "Each creature you control gets +X/+0, where X is its power.",
    "Creatures you control get +X/+0, where X is its power."
)]
#[case::a_step_under_if(
    ONE,
    "If you control a Wall, draw a card and destroy all creatures.",
    "If you control a Wall, draw a card. Then destroy all creatures."
)]
#[case::a_step_you_may_take(
    ONE,
    "You may draw a card and sacrifice a land.",
    "You may draw a card. Then sacrifice a land."
)]
#[case::both_objects(
    ONE,
    "Sacrifice a creature and/or a land.",
    "Sacrifice a creature or a land."
)]
#[case::a_union_of_two_ends(
    ONE,
    "Destroy target creature with flying or haste you control.",
    "Destroy target creature you control with flying or haste or both."
)]
#[case::one_event_of_several_sources(
    ONE,
    "Whenever a source deals noncombat damage to an opponent, ~ gets +3/+0 until end of turn.",
    "Whenever an opponent is dealt noncombat damage, ~ gets +3/+0 until end of turn."
)]
#[case::damage_the_effect_names(
    ONE,
    "Whenever a source deals damage to an opponent, its controller draws a card.",
    "Whenever an opponent is dealt damage, its controller draws a card."
)]
#[case::a_player_who_may_be_you(
    ONE,
    "Whenever ~ deals damage to a player, that player discards a card.",
    "Whenever ~ deals damage to a player, that opponent discards a card."
)]
#[case::another_players_permanent(
    STATIC,
    "~ can't attack as long as an opponent controls an enchantment.",
    "~ can't attack if an enchantment is on the battlefield."
)]
#[case::a_number_the_cost_does_not_choose(
    ONE,
    "{X}, Remove X charge counters from ~: ~ deals X damage to any target.",
    "{X}, Remove any number of charge counters from ~: ~ deals that much damage to any target."
)]
#[case::another_players_graveyard(
    ONE,
    "Each player returns a creature card from your graveyard to the battlefield.",
    "Each player puts a creature card from their graveyard onto the battlefield."
)]
#[case::one_attacker(
    ONE,
    "Whenever a creature you control attacks, those creatures gain haste until end of turn.",
    "Whenever a creature you control attacks, they gain haste until end of turn."
)]
#[case::a_keyword_of_another(
    ONE,
    "If you control a creature with flying, ~ gains flying. If you control a creature with haste, ~ gains trample.",
    "~ gains flying if you control a creature with flying. The same is true for haste."
)]
#[case::a_creature_that_may_live(
    ONE,
    "Whenever another creature that has a +1/+1 counter on it attacks, draw a card.",
    "Whenever another creature attacks, if it had a +1/+1 counter on it, draw a card."
)]
#[case::a_step_with_its_condition(
    ONE,
    "~ can't be blocked as long as you control an artifact.",
    "~ can't be blocked if you control an artifact."
)]
#[case::a_permanent_for_a_source(
    STATIC,
    "Prevent that damage if a permanent you don't control would deal damage to you.",
    "Prevent all damage that would be dealt to you by sources you don't control."
)]
#[case::damage_for_combat_damage(
    STATIC,
    "Prevent that damage if a source would deal combat damage to you.",
    "Prevent all damage that would be dealt to you."
)]
#[case::one_color_of_two(
    STATIC,
    "Each spell that's green and red you cast costs {1} less to cast.",
    "Each spell you cast that's red or green costs {1} less to cast."
)]
#[case::life_and_a_keyword(
    ONE,
    "Creatures lose flying and you lose 2 life.",
    "Creatures lose flying and 2 life."
)]
#[case::another_group(
    ONE,
    "Creatures you control gain hexproof until end of turn, then creatures target player controls can't be blocked this turn.",
    "Creatures you control gain hexproof until end of turn and can't be blocked this turn."
)]
#[case::a_step_you_may_refuse(
    ONE,
    "You may return a land card from your graveyard to your hand and draw a card unless you do.",
    "You may return a land card from your graveyard to your hand. If you can't, draw a card."
)]
#[case::the_exiled_spells_size(
    ONE,
    "Exile target creature. Draw X cards, where X is that creature's toughness.",
    "Exile target creature. Draw X cards, where X is the exiled card's toughness."
)]
#[case::a_restriction_on_when(
    ONE,
    "{1}: Draw a card then activate only as a sorcery and draw a card.",
    "{1}: Draw a card and draw a card."
)]
#[case::one_quality_alone(
    STATIC,
    "~ can block only nonblack permanents.",
    "~ can't block black creatures."
)]
#[case::two_other_qualities(
    STATIC,
    "~ can block only nonwhite or nonblack permanents.",
    "~ can't block black creatures."
)]
#[case::one_card(
    ONE,
    "Search your library for up to one basic land card, put it onto the battlefield. Shuffle.",
    "Search your library for one basic land card, put it onto the battlefield, then shuffle."
)]
#[case::any_cards(
    ONE,
    "Search your library for up to three cards, put them into your hand. Shuffle.",
    "Search your library for three cards, put them into your hand, then shuffle."
)]
#[case::not_the_same_group(
    ONE,
    "Create a 1/1 white Soldier creature token. Those creatures gain haste until end of turn.",
    "Create a 1/1 white Soldier creature token. They gain haste until end of turn."
)]
#[case::a_fact_said_again(
    ONE,
    "~ becomes a 0/0 creature. It's still a land. Then it's still a land.",
    "~ becomes a 0/0 creature. It's still a land twice."
)]
#[case::another_value(
    ONE,
    "You may have ~ become an X/X creature with flying where X is the result.",
    "You may have ~ become an X/X creature with flying, where X is twice the result."
)]
#[case::the_power_of_the_attachment(
    ONE,
    "Whenever fortified land attacks, fortified land deals damage equal to ~'s power to target creature.",
    "Whenever equipped creature attacks, it deals damage equal to ~'s power to target creature."
)]
#[case::that_land_is_no_creature(
    ONE,
    "When fortified land is dealt damage, destroy that land.",
    "When enchanted creature is dealt damage, destroy that land."
)]
#[case::its_is_the_attachment(
    ONE,
    "Whenever fortified land attacks, fortified land deals damage equal to its power to target creature.",
    "Whenever equipped creature attacks, it deals damage equal to its power to target creature."
)]
fn a_phrase_of_another_meaning_is_not_written(
    #[case] told: Told,
    #[case] text: &str,
    #[case] refused: &str,
) {
    let written = rephrased(text, &told);
    assert!(!written.iter().any(|w| w == refused), "{written:#?}");
}

/// Texts whose pieces the rules look for, cut and joined below.
const PIECES: [&str; 14] = [
    "~ can't be blocked this turn, then target creature can't be blocked this turn.",
    "Whenever ~, another creature you control, or another artifact you control enters, they lose 1 life.",
    "You may put a legendary, artifact, or Saga card from among them into your hand and draw a card unless you do.",
    "Incubate 2, then incubate 2. Then draw X cards and x is that creature's mana value.",
    "Until end of turn, ~ becomes a 4/4 creature with \"{B}: Regenerate ~.\". It's still a land.",
    "Remove X charge counters from ~: ~ deals X damage to any target and you gain X life.",
    "Whenever another creature that's enchanted and/or equipped you control dies, that player gains control of it.",
    "~ gets +X/+X until end of turn, where X is the number of artifacts and/or creatures you control plus two.",
    "As long as there are 1 or more artifact cards in your graveyard, ~ has flying and has protection from red.",
    "Each creature you control also gets +1/+1 and gains haste until end of turn, then destroy all lands.",
    "Prevent that damage if a source would deal damage to a creature you control, it deals that much damage instead.",
    "If you control a creature with flying, ~ gains flying, then if you control a creature with haste, ~ gains haste.",
    "Choose target creature or planeswalker. Return it to its owner's hand if it has 2 or more counters on it.",
    "Whenever you cast a red white spell, you may sacrifice a Wall. Whenever a player sacrifices ~, scry 2.",
];

#[test]
fn every_cut_of_a_text_is_read_without_a_panic() {
    let cuts = |text: &str| -> Vec<usize> {
        text.char_indices()
            .filter(|(_, c)| matches!(c, ' ' | ',' | '.' | '"'))
            .map(|(at, _)| at)
            .chain([0, text.len()])
            .collect()
    };
    for (at, text) in PIECES.iter().enumerate() {
        for told in [&ONE, &STATIC] {
            for cut in cuts(text) {
                rephrased(&text[..cut], told);
                rephrased(&text[cut..], told);
                let other = PIECES[(at + cut) % PIECES.len()];
                for joint in ["", ", then ", ". ", " and ", " or "] {
                    for start in cuts(other) {
                        rephrased(&format!("{}{joint}{}", &text[..cut], &other[start..]), told);
                    }
                }
            }
        }
    }
}
