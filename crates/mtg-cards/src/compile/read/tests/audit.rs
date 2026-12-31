//! Goal: the wordings that a listing of compiled cards beside their oracle text showed to be read wrongly stay with the table: a counter whose effect the rules give and a counter that reminder text explains; the neighbouring wordings that are read faithfully still read, a mana ability with other effects among them (the data holds it whole, as the rules play it without the stack).
use super::*;
use crate::card::ImplStatus;
use crate::compile::compile;
use crate::support::{PrintedCard, PrintedFace};

fn activated(text: &str) -> Option<Ability> {
    clause(text, ClauseKind::Activated, false)
}

#[rstest]
#[case::mana_and_damage_to_you("{T}: Add {R}. ~ deals 1 damage to you.", true)]
#[case::a_painland("{T}: Add {W} or {U}. ~ deals 1 damage to you.", true)]
#[case::a_painland_of_the_chosen_color(
    "{T}: Add one mana of the chosen color. ~ deals 1 damage to you.",
    true
)]
#[case::an_egg("{T}, Sacrifice ~: Add one mana of any color. Draw a card.", false)]
#[case::a_choice_and_a_second_effect("{T}: Add {W} or {U}. Draw a card.", false)]
#[case::mana_and_a_counter("{2}, {T}: Add one mana of any color. Put a brick counter on ~.", true)]
#[case::mana_and_a_card("{2}, {T}, Sacrifice ~: Add {U}{B}. Draw a card.", false)]
#[case::mana_and_life("{T}: Add {C}. You gain 1 life.", true)]
#[case::life_first("{T}: You gain 1 life. Add {C}.", true)]
fn a_mana_ability_with_other_effects_reads_whole_and_writes_back(
    #[case] text: &str,
    #[case] mana_ability: bool,
) {
    let read = activated(text).unwrap_or_else(|| panic!("{text} is not read"));
    assert_eq!(read.is_mana_ability(), mana_ability, "{text}");
    golden(text, ClauseKind::Activated, false);
}

#[rstest]
#[case::mana_alone("{T}: Add {R}.")]
#[case::two_mana("{T}: Add {C}{C}.")]
#[case::any_color("{1}, {T}: Add one mana of any color.")]
#[case::a_target_makes_it_a_stack_ability(
    "{T}: Add {G}. Target creature gains haste until end of turn."
)]
#[case::no_mana("{T}: ~ deals 1 damage to any target.")]
fn a_mana_ability_alone_and_an_ability_that_is_not_one_still_read(#[case] text: &str) {
    golden(text, ClauseKind::Activated, false);
}

#[rstest]
#[case::spell("Add {B}{B}{B}.", ClauseKind::Spell)]
#[case::spell_with_damage("Add {R}. ~ deals 1 damage to you.", ClauseKind::Spell)]
#[case::trigger("When ~ enters, add {R}. You gain 1 life.", ClauseKind::Triggered)]
fn mana_in_a_spell_or_a_trigger_uses_the_stack_and_reads(
    #[case] text: &str,
    #[case] kind: ClauseKind,
) {
    golden(text, kind, false);
}

#[rstest]
#[case::exalted("Put an exalted counter on target creature.")]
#[case::decayed("Put a decayed counter on ~.")]
#[case::lore("Put a lore counter on ~.")]
#[case::defense("Put two defense counters on ~.")]
#[case::removing("Remove a decayed counter from ~.")]
#[case::moving("Move an exalted counter from target creature onto ~.")]
fn a_counter_the_rules_give_an_effect_to_is_not_read(#[case] text: &str) {
    assert_eq!(spell(text), None, "{text}");
}

#[rstest]
#[case::flying("Put a flying counter on target creature.")]
#[case::first_strike("Put a first strike counter on target creature.")]
#[case::double_strike("Put a double strike counter on ~.")]
#[case::deathtouch("Put a deathtouch counter on each creature you control.")]
#[case::lifelink("Put a lifelink counter on ~.")]
#[case::indestructible("Put an indestructible counter on target creature.")]
#[case::two_reach("Put two reach counters on target creature.")]
#[case::removing_one("Remove a flying counter from ~.")]
#[case::moving_one("Move a flying counter from target creature onto ~.")]
fn a_keyword_counter_reads_and_writes_back(#[case] text: &str) {
    golden(text, ClauseKind::Spell, false);
}

#[rstest]
#[case::putting("Put a shield counter on target creature.", ClauseKind::Spell)]
#[case::on_yours(
    "Put a shield counter on target creature you control.",
    ClauseKind::Spell
)]
#[case::on_any("Put a shield counter on target permanent.", ClauseKind::Spell)]
#[case::on_each(
    "Put a shield counter on each creature you control.",
    ClauseKind::Spell
)]
#[case::two("Put two shield counters on ~.", ClauseKind::Spell)]
#[case::removing("Remove a shield counter from ~.", ClauseKind::Spell)]
#[case::moving(
    "Move a shield counter from target creature onto ~.",
    ClauseKind::Spell
)]
#[case::as_it_dies(
    "When ~ dies, put a shield counter on target creature you control.",
    ClauseKind::Triggered
)]
#[case::each_upkeep(
    "At the beginning of your upkeep, put a shield counter on target creature an opponent controls.",
    ClauseKind::Triggered
)]
#[case::entering_with("~ enters with a shield counter on it.", ClauseKind::Static)]
#[case::of_a_group(
    "Each creature you control with a shield counter on it has haste.",
    ClauseKind::Static
)]
#[case::returned_with(
    "Return target creature card from your graveyard to the battlefield with a shield counter on it.",
    ClauseKind::Spell
)]
fn a_shield_counter_reads_and_writes_back(#[case] text: &str, #[case] kind: ClauseKind) {
    golden(text, kind, false);
}

#[rstest]
#[case::quest("Put a quest counter on ~.")]
#[case::time("Remove a time counter from ~.")]
#[case::charge("Put two charge counters on target artifact.")]
fn a_counter_the_card_gives_its_meaning_to_still_reads(#[case] text: &str) {
    golden(text, ClauseKind::Spell, false);
}

fn card_with(text: &str) -> PrintedCard {
    PrintedCard {
        layout: String::new(),
        oracle_id: "4457ed35-7c10-48c8-9776-456485fdf070".into(),
        name: "Test Card".into(),
        keywords: vec![],
        faces: vec![PrintedFace {
            name: "Test Card".into(),
            type_line: "Creature \u{2014} Dwarf".into(),
            oracle_text: text.into(),
            ..PrintedFace::default()
        }],
    }
}

fn status_of(text: &str) -> Option<ImplStatus> {
    compile(&card_with(text)).card.map(|card| card.impl_status)
}

#[rstest]
#[case::hone(
    "Whenever ~ attacks, put a hone counter on each Equipment you control. (Each hone counter on an Equipment grants +1/+0 to equipped creature.)",
    Some(ImplStatus::Manual)
)]
#[case::a_counter_explained_in_an_activated_ability(
    "{2}: Put a hone counter on target Equipment. (Each hone counter grants +1/+0 to equipped creature.)",
    Some(ImplStatus::Manual)
)]
#[case::a_counter_without_reminder_text(
    "Whenever ~ attacks, put a hone counter on each Equipment you control.",
    Some(ImplStatus::Full)
)]
#[case::reminder_text_about_something_else(
    "When ~ enters, create a Treasure token. (It's an artifact with \"{T}, Sacrifice this token: Add one mana of any color.\")",
    Some(ImplStatus::Full)
)]
#[case::reminder_text_of_a_counter_in_a_keyword_line(
    "Poisonous 1 (Whenever this creature deals combat damage to a player, that player gets a poison counter.)",
    Some(ImplStatus::Full)
)]
fn reminder_text_that_explains_a_counter_keeps_the_clause_with_the_table(
    #[case] text: &str,
    #[case] status: Option<ImplStatus>,
) {
    assert_eq!(status_of(text), status, "{text}");
}
