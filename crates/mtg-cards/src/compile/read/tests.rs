//! Goal: every template family reads the oracle wordings it models into the DSL, writes each back as the same text, and leaves every near-miss to the table.
use rstest::rstest;

use super::tokens::{Token, canonical, tokenize, without_period};
use super::*;

fn spell(text: &str) -> Option<Ability> {
    clause(text, ClauseKind::Spell, false)
}

fn spell_x(text: &str) -> Option<Ability> {
    clause(text, ClauseKind::Spell, true)
}

fn ability(json: &str) -> Ability {
    serde_json::from_str(json).unwrap_or_else(|error| panic!("{json}: {error}"))
}

/// Reads the wording and checks that the renderer writes the same text back, in one of its wordings.
fn golden(text: &str, kind: ClauseKind, x_free: bool) -> Ability {
    let read = clause(text, kind, x_free).unwrap_or_else(|| panic!("not read: {text}"));
    let wordings = render_variants(&read);
    assert!(!wordings.is_empty(), "not written: {text}");
    assert_eq!(render_ability(&read).as_ref(), wordings.first(), "{text}");
    assert!(
        wordings.iter().any(|written| same_text(written, text)),
        "{text}: {wordings:?}"
    );
    read
}

fn reads_as(text: &str, kind: ClauseKind, x_free: bool, json: &str) {
    assert_eq!(golden(text, kind, x_free), ability(json), "{text}");
}

#[rstest]
#[case::words(
    "Draw a card.",
    &[Token::Word("draw".into()), Token::Word("a".into()), Token::Word("card".into()), Token::Punct('.')]
)]
#[case::symbols_and_numbers(
    "{T}: Add {G}{G}. Scry 12",
    &[Token::Symbol("T".into()), Token::Punct(':'), Token::Word("add".into()), Token::Symbol("G".into()),
      Token::Symbol("G".into()), Token::Punct('.'), Token::Word("scry".into()), Token::Number(12)]
)]
#[case::the_card_itself(
    "~ deals 3 damage",
    &[Token::Source, Token::Word("deals".into()), Token::Number(3), Token::Word("damage".into())]
)]
#[case::this_creature(
    "This creature can't attack",
    &[Token::Source, Token::Word("can't".into()), Token::Word("attack".into())]
)]
#[case::sign_and_slash(
    "+2/-3",
    &[Token::Punct('+'), Token::Number(2), Token::Punct('/'), Token::Punct('-'), Token::Number(3)]
)]
#[case::hyphen_inside_a_word("non-token", &[Token::Word("non-token".into())])]
#[case::curly_apostrophe("don\u{2019}t", &[Token::Word("don't".into())])]
#[case::a_name_inside_a_sentence(
    "create a Treasure token",
    &[Token::Word("create".into()), Token::Word("a".into()), Token::Name("Treasure".into()), Token::Word("token".into())]
)]
#[case::a_capital_opening_a_sentence(
    "Draw a card. Then scry 1.\nGain 2",
    &[Token::Word("draw".into()), Token::Word("a".into()), Token::Word("card".into()), Token::Punct('.'),
      Token::Word("then".into()), Token::Word("scry".into()), Token::Number(1), Token::Punct('.'),
      Token::Word("gain".into()), Token::Number(2)]
)]
#[case::a_capital_after_a_colon_or_a_dash(
    "{T}: Add {G}. \u{2014} Draw",
    &[Token::Symbol("T".into()), Token::Punct(':'), Token::Word("add".into()), Token::Symbol("G".into()),
      Token::Punct('.'), Token::Punct('\u{2014}'), Token::Word("draw".into())]
)]
#[case::the_variable_is_not_a_name("create X tokens", &[Token::Word("create".into()), Token::Word("x".into()), Token::Word("tokens".into())])]
#[case::this_aura("Destroy this Aura", &[Token::Word("destroy".into()), Token::Source])]
fn the_tokens_of_a_clause(#[case] text: &str, #[case] expected: &[Token]) {
    assert_eq!(tokenize(text), expected);
}

#[rstest]
#[case::spaces("Draw  a   card. ", "Draw a card.")]
#[case::this_creature("This creature deals 1 damage to you.", "~ deals 1 damage to you.")]
#[case::this_spell("Counter this spell, and draw.", "Counter ~, and draw.")]
#[case::then("Scry 1, then draw a card.", "Scry 1. Draw a card.")]
#[case::then_twice("Draw a card, then scry 1, then draw.", "Draw a card. Scry 1. Draw.")]
#[case::lines("Scry 1.\nDraw a card.", "Scry 1. Draw a card.")]
#[case::the_older_enters(
    "When ~ enters the battlefield, draw a card.",
    "When ~ enters, draw a card."
)]
#[case::the_older_enters_tapped("~ enters the battlefield tapped.", "~ enters tapped.")]
#[case::leaves_is_not_enters(
    "When ~ leaves the battlefield, draw a card.",
    "When ~ leaves the battlefield, draw a card."
)]
#[case::to_the_battlefield(
    "Put it onto the battlefield. Return it to the battlefield.",
    "Put it onto the battlefield. Return it to the battlefield."
)]
#[case::of_their_choice(
    "Each player sacrifices a creature of their choice.",
    "Each player sacrifices a creature."
)]
#[case::of_their_choice_in_a_list(
    "Target opponent sacrifices a creature of their choice, discards a card.",
    "Target opponent sacrifices a creature, discards a card."
)]
#[case::of_their_own("Pick a card of their own choice.", "Pick a card of their own choice.")]
#[case::this_alone("Do this.", "Do this.")]
#[case::this_other_noun("Do this thing.", "Do this thing.")]
fn canonical_text_collapses_spaces_and_names_the_card(#[case] text: &str, #[case] expected: &str) {
    assert_eq!(canonical(text), expected);
}

#[rstest]
#[case::another_word_order("You draw a card.")]
#[case::digits_for_a_count("Draw 2 cards.")]
#[case::lowercase_start("draw a card.")]
#[case::a_plural_count("Draw a cards.")]
#[case::trailing_words("Draw a card now.")]
fn a_reading_that_does_not_write_back_as_the_text_stays_unread(#[case] text: &str) {
    assert_eq!(spell(text), None, "{text}");
}

#[rstest]
#[case::spell_kind_only(ClauseKind::Static)]
#[case::keyword(ClauseKind::Keyword)]
#[case::modal(ClauseKind::Modal)]
fn only_spell_triggered_activated_and_loyalty_clauses_are_read(#[case] kind: ClauseKind) {
    assert_eq!(clause("Draw a card.", kind, false), None);
    assert_eq!(
        clause("When ~ enters, draw a card.", kind, false),
        None,
        "{kind:?}"
    );
}

#[test]
fn a_card_calling_itself_this_creature_reads_as_the_source() {
    let read = golden(
        "This creature deals 1 damage to any target.",
        ClauseKind::Spell,
        false,
    );
    let tilde = golden("~ deals 1 damage to any target.", ClauseKind::Spell, false);
    assert_eq!(read, tilde);
}

mod dk1d_spells;
mod dk25_identity_protection;
mod fix8_writers;
mod fix9_writers;
mod r303b;
mod r7c_writers;
mod r7d;

mod actions;
mod activated;
mod activation_writers;
mod additional;
mod among;
mod as_long_as;
mod attached_kinds;
mod attack_tax;
mod attacked_player;
mod audit;
mod aura_forms;
mod aura_grants;
mod base_stats;
mod batch_writers;
mod becomes;
mod bl1_writers;
mod block_limits;
mod c10_any_counters;
mod c10_cen_writers;
mod c10_dice_targets;
mod c10_pa_attacks;
mod c10_pa_monstrous;
mod c10_pa_pay_x;
mod c10_uc;
mod c10_xp_copy_until;
mod c11a_ability_less;
mod c11a_turn_costs;
mod c11b_cast_target;
mod c11b_once;
mod c11c_counter_costs;
mod c11c_had_counters;
mod c11d_modes;
mod c11e_dice_results;
mod c11f_writers;
mod c11g_writers;
mod c11h_statics;
mod c4_af_writers;
mod c4_conditions;
mod c4_gl_writers;
mod c4_group_writers;
mod c4_move_writers;
mod c4_party_writers;
mod c4_phases;
mod c4_prepare_writers;
mod c4_sz_writers;
mod c4_writers;
mod c5_af_writers;
mod c5_dice_writers;
mod c5_gl_writers;
mod c5_mr_writers;
mod c5_sz_writers;
mod c6_af_writers;
mod c6_au_dead;
mod e15b_writers;
mod g12d_blight_cost;
mod g9b;
mod g9d_writers;
mod r401_flash;
mod r401_riders;
mod r4701_readers;
mod r5501_echo;
mod rmt1_writers;
// dk1b
mod c6_blk_aura;
mod c6_blk_draws;
mod c6_eg_writers;
mod c6_gl_writers;
mod c6_kw_renown_exploit;
mod c6_mr_writers;
mod c6_sz_writers;
mod c7_untap;
mod c8_eg_cast_itself;
mod c8_kwq_counters;
mod c9_fight_modes;
mod c9_wr_writers;
mod card_grants;
mod cast;
mod cast_cost_paid;
mod cast_self;
mod cast_spell_kinds;
mod ce9_after_choice;
mod chance;
mod changes;
mod chapters;
mod choice_writers;
mod chosen_color;
mod class;
mod cls3_choices;
mod combination_mana;
mod commander_statics;
mod compound;
mod conditions;
mod copies;
mod copy_attacks;
mod copy_counts;
mod copy_groups;
mod copy_leftovers;
mod copy_supertypes;
mod cost_conditions;
mod cost_counts;
mod cost_wordings;
mod counted;
mod counted_mana;
mod counter_actions;
mod counters;
mod cp2_writers;
mod cp5_writers;
mod cp7_writers;
mod create;
mod created_others;
mod crew_events;
mod crew_record;
mod d14_wordings;
mod damage_wordings;
mod day_night;
mod defining;
mod died_under;
mod digital_wordings;
mod dk1b_attached_writers;
mod dk1c5_rooms;
mod dk26_forage;
mod dk26_opening;
mod dk26_unattached;
mod draws;
mod e10a_writers;
mod e10b_writers;
mod e14a_mana_writers;
mod e14a_spend_facts;
mod e14b_writers;
mod e14d_writers;
mod e14e_writers;
mod e14g_mana_writers;
mod e15g_writers;
mod e16a_writers;
mod e16c_writers;
mod e17b_writers;
mod each_pump;
mod effect_writers;
mod enchanted_player;
mod entered_this_turn;
mod enters;
mod enters_tapped;
mod ep21_move_any;
mod ep21_plus;
mod ep22_writers;
mod ep23_writers;
mod ep24_writers;
mod ep25_life_cost;
mod ep26_writers;
mod ep27_writers;
mod ep28_writers;
mod ep29_writers;
mod ep30_writers;
mod ep31_writers;
mod ep32_writers;
mod ep33_writers;
mod evasion;
mod event_batches;
mod events;
mod exile_bounce_shrink;
mod exile_while;
mod exiled_kind;
mod fights;
mod fix10;
mod fix13_writers;
mod fix16_writers;
mod fix32_writers;
mod flicker;
mod for_each;
mod g10a_writers;
mod g10b_writers;
mod g10c_writers;
mod g11b_writers;
mod g11c_writers;
mod g12b_writers;
mod g12c_writers;
mod g12f_writers;
mod g13a_writers;
mod g13b_writers;
mod g13c_writers;
mod g13g_writers;
mod g16s_writers;
mod g8c_writers;
mod g8e_writers;
mod g9a_writers;
mod g9c_writers;
mod gn1je_attached;
mod gn1k_activations;
mod gn1l_modifiers;
mod gn1m_r2e_activations;
mod goad;
mod granted_hexproof_from;
mod granted_mana;
mod granted_triggers;
mod grants_counted;
mod graveyard;
mod group_copies;
mod group_statics;
mod hideaway;
mod if_sentence;
mod impulse;
mod instead_pairs;
mod keyword_macros;
mod l291_dice;
mod l291_nth_counter;
mod l292_reads;
mod l293_triggers;
mod l294_activations;
mod l294_damage_facts;
mod l294_turn_window;
mod l31a_events;
mod l31d_any_number;
mod l31d_x_color;
mod land_types;
mod lands;
mod leave_combat;
mod levels;
mod library;
mod life;
mod life_gain;
mod lords;
mod loyalty;
mod loyalty_effect_writers;
mod mana_leftovers;
mod mana_spent;
mod mana_triggers;
mod mana_wordings;
mod manifest;
mod mass_moves;
mod may;
mod mo1_modes;
mod mo1a_writers;
mod model_writers;
mod modes;
mod modes_both;
mod monarch;
mod multiply_counters;
mod mutations;
mod named_tokens;
mod number_of;
mod opponent_attacks;
mod oracle_only_writers;
mod paid_reads;
mod party;
mod pay;
mod payments;
mod per_opponent_writers;
mod performed_writers;
mod persistent_mana;
mod player_event_writers;
mod player_keywords;
mod populate_tails;
mod prepare;
mod prevention;
mod pump_wordings;
mod put_back;
mod r116_05_wordings;
mod r116_trek;
mod r117_01_wordings;
mod r118_01_wordings;
mod r2d_costs;
mod r303c_writers;
mod r304b_writers;
mod r306c_wordings;
mod r371_copy_except;
mod r371_owner;
mod r378_stickers;
mod r3g_outside;
mod r4h_writers;
mod r5502_attack_with_one;
mod r5502_blocked_by_one;
mod r5502_next_combat;
mod r5502_walkers;
mod r5512_mana_writers;
mod r5522_triggers;
mod r5b_writers;
mod r5c;
mod r5e_writers;
mod r5g_lines;
mod r6100_atoms;
mod r6101_stickers;
mod r6a_writers;
mod r6c;
mod r6d;
mod r6f_flash_sacrifice;
mod r7a_writers;
mod r7e_writers;
mod removal_and_return;
mod repeats;
mod replacement_writers;
mod restricted_mana_writers;
mod restrictions;
mod return_and_restriction_writers;
mod returns;
mod reveal;
mod reveal_cast_writers;
mod reveal_until;
mod riot;
mod rk2_players;
mod rmt4_writers;
mod sample_af2_writers;
mod sample_af_writers;
mod sample_ba_writers;
mod sample_c4_writers;
mod sample_gl2_writers;
mod sample_gl3_writers;
mod sample_gl_writers;
mod sample_mr2_writers;
mod sample_mr3_writers;
mod sample_mr_writers;
mod sample_sz_two_writers;
mod search_by_controller;
mod search_lists;
mod search_pairs;
mod soulbond;
mod spell_copies;
mod spell_keywords;
mod spell_x_costs;
mod spend_subtypes;
mod spend_wordings;
mod static_grants;
mod static_group_writers;
mod static_pairs;
mod statics;
mod stations;
mod step_writers;
mod strive;
mod sz3_writers;
mod sz_more_writers;
mod sz_writers;
mod t15a_alt_costs;
mod t15a_rewordings_writers;
mod t16a_named_abilities;
mod t17b_attached;
mod t17b_writers;
mod t18_binds;
mod t18_conditions;
mod t18_dead;
mod t18_demorgan;
mod table_work;
mod tail_alone;
mod tail_pairs;
mod tail_third;
mod tap_and_mill;
mod target_pair_writers;
mod this_or_another;
mod token_binds;
mod token_groups;
mod token_keywords;
mod token_sizes;
mod token_wordings;
mod top_cast;
mod transform;
mod trigger_limits;
mod triggered_mana;
mod triggers;
mod turn_events;
mod turned_face_up;
mod turns;
mod twin_writers;
mod un33_attractions;
mod un34_stickers;
mod untap_rules;
mod vocabulary;
mod votes;
mod w10a_attack_limit_at;
mod w11a_joins;
mod w11b_phase;
mod w11c_clash;
mod w11c_crime;
mod w11d_venture;
mod w12a_writers;
mod w13a_writers;
mod w13b_mill_rad;
mod w14_moves;
mod w14a_leftovers;
mod w14b_incubate;
mod w14c_alt_costs;
mod w14c_block_capacity;
mod w15_wordings;
mod w15a_initiative;
mod w15b_time;
mod w15c_clash;
mod w16_wordings;
mod w16a_writers;
mod w17_wordings;
mod w17b_statics;
mod w17c_cast_only;
mod w17c_vote_again;
mod w18_wordings;
mod w19a_flash;
mod w19b_move_counters;
mod w19c_counter_conditions;
mod w19d_suffixes;
mod w19e_controller_sacrifices;
mod w20a_look_pick;
mod w20b_reflexive;
mod w20c_counter;
mod w20c_owners;
mod w20c_taken;
mod w21_keywords;
mod w21a_atoms;
mod w2b_each_of;
mod w2b_you_and;
mod w2c_counts;
mod w2d_villainous;
mod w2e_trigger_events;
mod w2f_any_counters;
mod w2g_next_cast;
mod w4a_if_writers;
mod w4b_writers;
mod w4c_writers;
mod w4d_writers;
mod w4e_writers;
mod w4f_writers;
mod w4g_variants;
mod w5a_writers;
mod w5b_writers;
mod w5c_writers;
mod w5d_replaced;
mod w6a_attacks_you;
mod w6b_emblem;
mod w6c_x_triggers;
mod w6e_control;
mod w7a_domain;
mod w7b_player_counters;
mod w7c_incubate;
mod w7e_devoured;
mod w7e_phase_out;
mod w8a_declaration_limits;
mod w8b_milled;
mod w8c_writers;
mod w9a_expend;
mod w9b_clash;
mod w9c_replaced;
mod w9d_exert;
mod where_x;
mod written_effects;
mod written_memo_bounds;
mod x_after;
mod zone_moves;
// dk1a
mod dk1a_attached;
mod dk1a_granted;

mod mana {
    //! Goal: a plain mana ability reads in the shapes of the cards, and a cost, a choice or a count it does not model stays with the table.
    use super::*;

    #[rstest]
    #[case::green(
        "{T}: Add {G}.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Green"]}}}]}}"#
    )]
    #[case::colorless_pair("{T}: Add {C}{C}.", r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Colorless","Colorless"]}}}]}}"#)]
    #[case::two_colors("{T}: Add {W}{U}.", r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["White","Blue"]}}}]}}"#)]
    #[case::any_color(
        "{T}: Add one mana of any color.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#
    )]
    fn a_plain_mana_ability_reads_in_the_shape_of_the_hand_written_files(
        #[case] text: &str,
        #[case] json: &str,
    ) {
        reads_as(text, ClauseKind::Activated, false, json);
    }

    #[rstest]
    #[case::the_commanders_identity(
        "{T}: Add one mana of any color in your commander's color identity.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"CommanderIdentity":1}}}]}}"#
    )]
    #[case::a_land_an_opponent_controls(
        "{T}: Add one mana of any color that a land an opponent controls could produce.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"ProducedBy":{"among":[{"Type":"Land"},{"ControlledBy":"Opponents"}],"count":1}}}}]}}"#
    )]
    #[case::a_land_you_control(
        "{T}: Add one mana of any color that a land you control could produce.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"ProducedBy":{"among":[{"Type":"Land"},{"ControlledBy":"You"}],"count":1}}}}]}}"#
    )]
    #[case::any_type(
        "{T}: Add one mana of any type that a land you control could produce.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"ProducedBy":{"among":[{"Type":"Land"},{"ControlledBy":"You"}],"count":1,"colorless":true}}}}]}}"#
    )]
    #[case::two_of_one_color(
        "{T}: Add two mana of any one color.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":2}}}]}}"#
    )]
    #[case::three_of_one_color_for_creature_spells(
        "{T}: Add three mana of any one color. Spend this mana only to cast creature spells.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":3},"only":[{"Spell":{"types":["Creature"]}}]}}]}}"#
    )]
    #[case::a_cost_of_life(
        "{T}, Pay 1 life: Add {G} or {W}.",
        r#"{"Activated":{"cost":["Tap",{"PayLife":1}],"effects":[{"AddMana":{"mana":{"OneOf":["Green","White"]}}}]}}"#
    )]
    #[case::a_cost_of_energy(
        "{T}, Pay {E}: Add one mana of any color.",
        r#"{"Activated":{"cost":["Tap",{"PayEnergy":1}],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#
    )]
    #[case::a_counter_removed(
        "{T}, Remove a charge counter from ~: Add one mana of any color.",
        r#"{"Activated":{"cost":["Tap",{"RemoveCounters":{"counter":"charge"}}],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#
    )]
    #[case::only_if_you_control_a_swamp(
        "{T}: Add {W} or {B}. Activate only if you control a Swamp.",
        r#"{"Activated":{"cost":["Tap"],"condition":{"Compare":{"left":{"Count":[{"Subtype":"Swamp"},{"ControlledBy":"You"}]},"op":"Ge","right":1}},"effects":[{"AddMana":{"mana":{"OneOf":["White","Black"]}}}]}}"#
    )]
    #[case::a_signet(
        "{1}, {T}: Add {W}{U}.",
        r#"{"Activated":{"cost":[{"Mana":"{1}"},"Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["White","Blue"]}}}]}}"#
    )]
    #[case::a_prism(
        "{1}, {T}: Add one mana of any color.",
        r#"{"Activated":{"cost":[{"Mana":"{1}"},"Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#
    )]
    #[case::a_quarry(
        "{5}, {T}: Add {W}{U}{B}{R}{G}.",
        r#"{"Activated":{"cost":[{"Mana":"{5}"},"Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["White","Blue","Black","Red","Green"]}}}]}}"#
    )]
    #[case::a_hybrid_cost(
        "{W/U}, {T}: Add {W}{U}.",
        r#"{"Activated":{"cost":[{"Mana":"{W/U}"},"Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["White","Blue"]}}}]}}"#
    )]
    fn a_mana_ability_that_depends_on_the_game_reads_with_its_cost_and_condition(
        #[case] text: &str,
        #[case] json: &str,
    ) {
        reads_as(text, ClauseKind::Activated, false, json);
        golden(text, ClauseKind::Activated, false);
    }

    #[rstest]
    #[case("{T}: Add {W}.")]
    #[case("{T}: Add {U}.")]
    #[case("{T}: Add {B}.")]
    #[case("{T}: Add {R}.")]
    #[case("{T}: Add {C}.")]
    #[case("{T}: Add {G}{G}.")]
    #[case("{T}: Add {R}{G}{W}.")]
    fn every_colour_and_colourless_mana_reads(#[case] text: &str) {
        golden(text, ClauseKind::Activated, false);
    }

    #[rstest]
    #[case::a_creature_spell(
        "{T}: Add one mana of any color. Spend this mana only to cast a creature spell.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1},"only":[{"Spell":{"types":["Creature"]}}]}}]}}"#
    )]
    #[case::artifact_spells(
        "{T}: Add {C}{C}{C}. Spend this mana only to cast artifact spells.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Colorless","Colorless","Colorless"]},"only":[{"Spell":{"types":["Artifact"]}}]}}]}}"#
    )]
    #[case::instant_or_sorcery_spells(
        "{T}: Add {R}. Spend this mana only to cast instant or sorcery spells.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Red"]},"only":[{"Spell":{"types":["Instant","Sorcery"]}}]}}]}}"#
    )]
    #[case::a_multicolored_spell(
        "{T}: Add one mana of any color. Spend this mana only to cast a multicolored spell.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1},"only":[{"Spell":{"multicolored":true}}]}}]}}"#
    )]
    #[case::noncreature_spells(
        "{T}: Add {G}. Spend this mana only to cast noncreature spells.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Green"]},"only":[{"Spell":{"without":["Creature"]}}]}}]}}"#
    )]
    #[case::any_spell(
        "{T}: Add {G}. Spend this mana only to cast spells.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Green"]},"only":[{"Spell":{}}]}}]}}"#
    )]
    #[case::for_each(
        "{T}: Add {G} for each creature you control.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Green"]},"times":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}]}}"#
    )]
    #[case::for_each_and_a_restriction(
        "{T}: Add {R} for each Goblin you control. Spend this mana only to cast creature spells.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Red"]},"times":{"Count":[{"Subtype":"Goblin"},{"ControlledBy":"You"}]},"only":[{"Spell":{"types":["Creature"]}}]}}]}}"#
    )]
    #[case::abilities(
        "{T}: Add {C}{C}. Spend this mana only to activate abilities.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Colorless","Colorless"]},"only":[{"Ability":{}}]}}]}}"#
    )]
    #[case::costs_with_x(
        "{T}: Add {C}{C}{C}{C}. Spend this mana only on costs that contain {X}.",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Colorless","Colorless","Colorless","Colorless"]},"only":["CostWithX"]}}]}}"#
    )]
    fn mana_that_may_be_spent_only_on_some_things_reads_with_its_restriction(
        #[case] text: &str,
        #[case] json: &str,
    ) {
        reads_as(text, ClauseKind::Activated, false, json);
    }

    #[rstest]
    #[case::two_uses(
        "{T}: Add {G}. Spend this mana only to cast artifact spells or activate abilities of creatures."
    )]
    #[case::a_chosen_kind(
        "{T}: Add one mana of any color. Spend this mana only to cast a creature spell of the chosen kind."
    )]
    #[case::without_the_period_after_the_mana(
        "{T}: Add {G} Spend this mana only to cast creature spells."
    )]
    #[case::the_restriction_alone("Spend this mana only to cast creature spells.")]
    fn a_restriction_the_templates_do_not_write_stays_unread(#[case] text: &str) {
        assert_eq!(clause(text, ClauseKind::Activated, false), None, "{text}");
    }

    #[rstest]
    #[case::a_choice_and_a_cost("{T}: Add {R} or {G}. {T}: Add {B}.")]
    #[case::x("{T}: Add {X}.")]
    #[case::generic("{T}: Add {2}.")]
    #[case::snow("{T}: Add {S}.")]
    #[case::no_mana("{T}: Add")]
    #[case::not_a_cost("Draw a card: Add {G}.")]
    fn a_cost_a_choice_or_a_count_the_template_does_not_model_stays_unread(#[case] text: &str) {
        assert_eq!(clause(text, ClauseKind::Activated, false), None, "{text}");
    }
}

mod cards_and_life {
    //! Goal: drawing, discarding, gaining and losing life read for you, a target player and each opponent, and "for each", "unless", "if" and a second effect on another subject stay unread.
    use super::*;

    #[rstest]
    #[case::one("Draw a card.", false, r#"{"Spell":{"effects":[{"Draw":{}}]}}"#)]
    #[case::three(
        "Draw three cards.",
        false,
        r#"{"Spell":{"effects":[{"Draw":{"count":3}}]}}"#
    )]
    #[case::x(
        "Draw X cards.",
        true,
        r#"{"Spell":{"effects":[{"Draw":{"count":"X"}}]}}"#
    )]
    #[case::target_player("Target player draws two cards.", false, r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Draw":{"who":{"Target":0},"count":2}}]}}"#)]
    #[case::each_opponent(
        "Each opponent draws a card.",
        false,
        r#"{"Spell":{"effects":[{"Draw":{"who":"Opponents"}}]}}"#
    )]
    #[case::each_player(
        "Each player draws a card.",
        false,
        r#"{"Spell":{"effects":[{"Draw":{"who":"EachPlayer"}}]}}"#
    )]
    #[case::gain(
        "You gain 3 life.",
        false,
        r#"{"Spell":{"effects":[{"GainLife":{"amount":3}}]}}"#
    )]
    #[case::gain_x(
        "You gain X life.",
        true,
        r#"{"Spell":{"effects":[{"GainLife":{"amount":"X"}}]}}"#
    )]
    #[case::target_gains("Target player gains 5 life.", false, r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"GainLife":{"who":{"Target":0},"amount":5}}]}}"#)]
    #[case::lose(
        "You lose 2 life.",
        false,
        r#"{"Spell":{"effects":[{"LoseLife":{"amount":2}}]}}"#
    )]
    #[case::target_opponent_loses("Target opponent loses 3 life.", false, r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"LoseLife":{"who":{"Target":0},"amount":3}}]}}"#)]
    #[case::each_opponent_loses(
        "Each opponent loses 2 life.",
        false,
        r#"{"Spell":{"effects":[{"LoseLife":{"who":"Opponents","amount":2}}]}}"#
    )]
    #[case::discard(
        "Discard two cards.",
        false,
        r#"{"Spell":{"effects":[{"Discard":{"count":2}}]}}"#
    )]
    #[case::random_discard("Target player discards a card at random.", false, r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Discard":{"who":{"Target":0},"random":true}}]}}"#)]
    #[case::mill("Target player mills three cards.", false, r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Mill":{"who":{"Target":0},"count":3}}]}}"#)]
    #[case::loot(
        "Draw two cards, then discard two cards.",
        false,
        r#"{"Spell":{"effects":[{"Draw":{"count":2}},{"Discard":{"count":2}}]}}"#
    )]
    fn the_wordings_read_into_the_dsl(
        #[case] text: &str,
        #[case] x_free: bool,
        #[case] json: &str,
    ) {
        reads_as(text, ClauseKind::Spell, x_free, json);
    }

    #[rstest]
    #[case("Draw a card.")]
    #[case("Draw two cards.")]
    #[case("Draw four cards.")]
    #[case("Draw seven cards.")]
    #[case("Target player draws a card.")]
    #[case("Target player draws three cards.")]
    #[case("You gain 1 life.")]
    #[case("You gain 4 life.")]
    #[case("You gain 7 life.")]
    #[case("You lose 1 life.")]
    #[case("Each opponent loses 1 life.")]
    #[case("Each player loses 3 life.")]
    #[case("Each player gains 2 life.")]
    #[case("Target opponent loses 5 life.")]
    #[case("Target opponent discards a card.")]
    #[case("Each opponent discards a card.")]
    #[case("Draw a card, then discard a card.")]
    fn more_oracle_wordings_read_and_write_back(#[case] text: &str) {
        golden(text, ClauseKind::Spell, false);
    }

    #[rstest]
    #[case::equal_to_an_unread_count(
        "Draw cards equal to the number of cards in target opponent's hand."
    )]
    #[case::unless("Target player draws a card unless they discard a card.")]
    #[case::if_you_do("Draw a card. If you do, gain 1 life.")]
    #[case::if_first("If you control a creature, draw a card.")]
    #[case::may_for_a_player("Target player may draw a card.")]
    #[case::then_a_player("Each player draws a card, then discards a card.")]
    #[case::x_without_an_x_cost("Draw X cards.")]
    #[case::lose_half("You lose half your life.")]
    #[case::a_second_target("Target player draws a card. Target player loses 1 life.")]
    #[case::zero("You gain 0 life.")]
    #[case::life_equal_to_a_creature("You gain life equal to its power.")]
    #[case::each_creature_draws("Each creature draws a card.")]
    #[case::its_controller_without_an_object("Its controller gains 3 life.")]
    fn near_misses_stay_unread(#[case] text: &str) {
        assert_eq!(spell(text), None, "{text}");
    }

    #[test]
    fn x_reads_only_when_the_mana_cost_has_one() {
        assert!(spell_x("Draw X cards.").is_some());
        assert!(spell("Draw X cards.").is_none());
    }
}

mod damage {
    //! Goal: "deals N damage" reads for any target, one creature, a player or planeswalker, each opponent and each creature, and divided damage, a second target, "for each" and "equal to" stay unread.
    use super::*;

    #[rstest]
    #[case::bolt("~ deals 3 damage to any target.", false, r#"{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3}}]}}"#)]
    #[case::creature("~ deals 4 damage to target creature.", false, r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":4}}]}}"#)]
    #[case::creature_or_planeswalker("~ deals 4 damage to target creature or planeswalker.", false, r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":4}}]}}"#)]
    #[case::player_or_planeswalker("~ deals 3 damage to target player or planeswalker.", false, r#"{"Spell":{"targets":[{"what":{"Either":["Player",{"Object":[{"Type":"Planeswalker"}]}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3}}]}}"#)]
    #[case::opponent("~ deals 1 damage to target opponent.", false, r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":1}}]}}"#)]
    #[case::each_opponent(
        "~ deals 1 damage to each opponent.",
        false,
        r#"{"Spell":{"effects":[{"DealDamage":{"to":"Opponents","amount":1}}]}}"#
    )]
    #[case::each_creature("~ deals 2 damage to each creature.", false, r#"{"Spell":{"effects":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"}]},"amount":2}}]}}"#)]
    #[case::x("~ deals X damage to any target.", true, r#"{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":"X"}}]}}"#)]
    fn the_wordings_read_into_the_dsl(
        #[case] text: &str,
        #[case] x_free: bool,
        #[case] json: &str,
    ) {
        reads_as(text, ClauseKind::Spell, x_free, json);
    }

    #[rstest]
    #[case("~ deals 1 damage to any target.")]
    #[case("~ deals 2 damage to any target.")]
    #[case("~ deals 5 damage to any target.")]
    #[case("~ deals 2 damage to target creature.")]
    #[case("~ deals 5 damage to target creature.")]
    #[case("~ deals 3 damage to target attacking creature.")]
    #[case("~ deals 3 damage to target creature you don't control.")]
    #[case("~ deals 2 damage to target creature an opponent controls.")]
    #[case("~ deals 3 damage to target creature with flying.")]
    #[case("~ deals 2 damage to each opponent.")]
    #[case("~ deals 3 damage to each creature your opponents control.")]
    #[case("~ deals 2 damage to you.")]
    #[case("~ deals 1 damage to each player.")]
    #[case("~ deals 2 damage to target creature or planeswalker.")]
    #[case("~ deals 6 damage to target creature with mana value 3 or less.")]
    #[case("~ deals 3 damage to target Goblin.")]
    fn more_oracle_wordings_read_and_write_back(#[case] text: &str) {
        golden(text, ClauseKind::Spell, false);
    }

    #[rstest]
    #[case::divided("~ deals 2 damage divided as you choose among one or two targets.")]
    #[case::two_targets("~ deals 2 damage to target creature and 1 damage to target player.")]
    #[case::for_each("~ deals 1 damage to any target for each creature you control.")]
    #[case::equal_to("~ deals damage equal to its power to target creature.")]
    #[case::equal_to_a_count_held_by_a_player(
        "~ deals damage to any target equal to the number of cards in their hand."
    )]
    #[case::each_of_up_to("~ deals 2 damage to each of up to two target creatures.")]
    #[case::if_clause(
        "~ deals 3 damage to any target. If you control a Goblin, ~ deals 5 damage instead."
    )]
    #[case::unless("~ deals 3 damage to target creature unless its controller pays {2}.")]
    #[case::two_subtypes("~ deals 3 damage to each Goblin and each Elf.")]
    #[case::any_number("~ deals 1 damage to any number of targets.")]
    #[case::x_without_an_x_cost("~ deals X damage to any target.")]
    #[case::no_amount("~ deals damage to any target.")]
    #[case::not_the_card("Target creature deals 3 damage to any target.")]
    #[case::it("It deals 3 damage to any target.")]
    fn near_misses_stay_unread(#[case] text: &str) {
        assert_eq!(spell(text), None, "{text}");
    }
}

mod removal {
    //! Goal: destroy, exile and counter read with the common targets, "all" and the regeneration sentence, and "unless", "if", a second target, a subtype and a zone stay unread.
    use super::*;

    #[rstest]
    #[case::doom_blade("Destroy target nonblack creature.", r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"Not":{"Color":"Black"}}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]}}"#)]
    #[case::counterspell("Counter target spell.", r#"{"Spell":{"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"Counter":{"what":{"Target":0}}}]}}"#)]
    #[case::wrath("Destroy all creatures. They can't be regenerated.", r#"{"Spell":{"effects":[{"Destroy":{"what":{"Each":[{"Type":"Creature"}]},"regenerate":false}}]}}"#)]
    #[case::swords("Exile target creature. Its controller gains life equal to its power.", r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Exile":{"what":{"Target":0}}},{"GainLife":{"who":{"ControllerOf":{"Target":0}},"amount":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#)]
    #[case::no_regeneration("Destroy target creature. It can't be regenerated.", r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Destroy":{"what":{"Target":0},"regenerate":false}}]}}"#)]
    #[case::that_creature_cant_be_regenerated("Destroy target creature. That creature can't be regenerated.", r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Destroy":{"what":{"Target":0},"regenerate":false}}]}}"#)]
    #[case::any_permanent("Destroy target permanent.", r#"{"Spell":{"targets":[{"what":{"Object":[]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]}}"#)]
    #[case::artifact_or_enchantment("Destroy target artifact or enchantment.", r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Enchantment"}]}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]}}"#)]
    #[case::an_opponent_controls("Destroy target creature an opponent controls.", r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]}}"#)]
    #[case::up_to_two("Exile up to two target creatures.", r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":2}}],"effects":[{"Exile":{"what":{"Target":0}}}]}}"#)]
    #[case::noncreature_spell("Counter target noncreature spell.", r#"{"Spell":{"targets":[{"what":{"Object":["Spell",{"Not":{"Type":"Creature"}}]}}],"effects":[{"Counter":{"what":{"Target":0}}}]}}"#)]
    #[case::creature_spell("Counter target creature spell.", r#"{"Spell":{"targets":[{"what":{"Object":["Spell",{"Type":"Creature"}]}}],"effects":[{"Counter":{"what":{"Target":0}}}]}}"#)]
    #[case::all_you_control("Exile all creatures you control.", r#"{"Spell":{"effects":[{"Exile":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}]}}"#)]
    fn the_wordings_read_into_the_dsl(#[case] text: &str, #[case] json: &str) {
        reads_as(text, ClauseKind::Spell, false, json);
    }

    #[rstest]
    #[case("Destroy target creature.")]
    #[case("Destroy target artifact.")]
    #[case("Destroy target enchantment.")]
    #[case("Destroy target land.")]
    #[case("Destroy target planeswalker.")]
    #[case("Destroy target nonland permanent.")]
    #[case("Destroy target nonartifact creature.")]
    #[case("Destroy target creature or planeswalker.")]
    #[case("Destroy target tapped creature.")]
    #[case("Destroy target untapped creature.")]
    #[case("Destroy target attacking creature.")]
    #[case("Destroy target creature with flying.")]
    #[case("Destroy target creature you don't control.")]
    #[case("Destroy target red creature.")]
    #[case("Destroy target legendary creature.")]
    #[case("Destroy target creature with power 4 or greater.")]
    #[case("Destroy target creature with mana value 3 or less.")]
    #[case("Destroy all creatures.")]
    #[case("Destroy all lands.")]
    #[case("Destroy all artifacts.")]
    #[case("Destroy all nonland permanents.")]
    #[case("Destroy all artifacts and enchantments.")]
    #[case("Destroy all creatures your opponents control.")]
    #[case("Destroy all creatures. They can't be regenerated.")]
    #[case("Destroy all lands. They can't be regenerated.")]
    #[case("Destroy target land. It can't be regenerated.")]
    #[case("Exile target creature.")]
    #[case("Exile target nonland permanent.")]
    #[case("Exile target artifact or enchantment.")]
    #[case("Exile target creature or planeswalker.")]
    #[case("Destroy target Goblin.")]
    #[case("Exile target Clue.")]
    #[case("Exile all creatures.")]
    #[case("Exile all nonland permanents.")]
    #[case("Counter target creature spell.")]
    #[case("Counter target instant or sorcery spell.")]
    #[case("Counter target red spell.")]
    #[case("Counter target spell with mana value 3 or less.")]
    #[case("Counter target artifact spell.")]
    fn more_oracle_wordings_read_and_write_back(#[case] text: &str) {
        golden(text, ClauseKind::Spell, false);
    }

    #[rstest]
    #[case::unless_destroy("Destroy target creature unless its controller pays {3}.")]
    #[case::if_clause("Destroy target creature if it's attacking.")]
    #[case::a_second_target("Destroy target creature and target land.")]
    #[case::that("Destroy target creature that was dealt damage this turn.")]
    #[case::an_ability_of_a_creature("Counter target activated ability of a creature.")]
    #[case::a_player("Destroy target player.")]
    #[case::any_target("Destroy any target.")]
    #[case::counter_a_creature("Counter target creature.")]
    #[case::counter_all("Counter all spells.")]
    #[case::regeneration_without_destroy("Exile target creature. It can't be regenerated.")]
    #[case::regeneration_twice(
        "Destroy target creature. It can't be regenerated. It can't be regenerated."
    )]
    #[case::wrong_pronoun("Destroy all creatures. It can't be regenerated.")]
    #[case::controller_of_all("Destroy all creatures. Its controller gains 3 life.")]
    #[case::exile_all_gain("Exile all creatures. Its controller gains life equal to its power.")]
    #[case::life_for_spell("Counter target spell. Its controller gains life equal to its power.")]
    #[case::a_second_sentence(
        "Destroy target creature. Draw a card, then discard two cards at will."
    )]
    #[case::and_gain("Destroy target creature and gain 3 life.")]
    #[case::mixed_connector("Destroy all artifacts or enchantments.")]
    #[case::two_types_adjective("Destroy target artifact land.")]
    fn near_misses_stay_unread(#[case] text: &str) {
        assert_eq!(spell(text), None, "{text}");
    }
}

mod scry {
    //! Goal: "Scry N" reads alone and chained with "then" to the steps of "you", and a scry for another player, a second sentence or a following choice stays unread.
    use super::*;

    #[rstest]
    #[case::opt(
        "Scry 1, then draw a card.",
        false,
        r#"{"Spell":{"effects":[{"Scry":{}},{"Draw":{}}]}}"#
    )]
    #[case::two("Scry 2.", false, r#"{"Spell":{"effects":[{"Scry":{"count":2}}]}}"#)]
    #[case::preordain(
        "Scry 2, then draw a card.",
        false,
        r#"{"Spell":{"effects":[{"Scry":{"count":2}},{"Draw":{}}]}}"#
    )]
    #[case::x("Scry X.", true, r#"{"Spell":{"effects":[{"Scry":{"count":"X"}}]}}"#)]
    fn the_wordings_read_into_the_dsl(
        #[case] text: &str,
        #[case] x_free: bool,
        #[case] json: &str,
    ) {
        reads_as(text, ClauseKind::Spell, x_free, json);
    }

    #[rstest]
    #[case("Scry 1.")]
    #[case("Scry 3.")]
    #[case("Scry 4.")]
    #[case("Scry 2, then draw two cards.")]
    #[case("Draw a card, then scry 1.")]
    #[case("Scry 1, then scry 1.")]
    #[case("Scry 1. Draw a card.")]
    #[case("Scry 1.\nDraw a card.")]
    #[case("Draw two cards.\nDiscard a card.")]
    #[case("Scry 1, then draw a card, then discard a card.")]
    #[case("Draw a card, then discard a card.")]
    fn more_oracle_wordings_read_and_write_back(#[case] text: &str) {
        golden(text, ClauseKind::Spell, false);
    }

    #[rstest]
    #[case::zero("Scry 0.")]
    #[case::another_player("Target player scries 2.")]
    #[case::each_player("Each player scries 1.")]
    #[case::then_a_choice("Scry 2, then you may sacrifice a creature.")]
    #[case::a_second_sentence(
        "Scry 2. You may put a card from your hand on the bottom of your library."
    )]
    #[case::a_comma("Scry 2, draw a card.")]
    #[case::then_alone("Scry 2, then.")]
    #[case::x_without_an_x_cost("Scry X.")]
    #[case::no_number("Scry.")]
    fn near_misses_stay_unread(#[case] text: &str) {
        assert_eq!(spell(text), None, "{text}");
    }
}

mod pump {
    //! Goal: "gets +N/+N" and "gains a keyword until end of turn" read for a target creature, the card itself and the creatures you control, and "for each", a different duration, a second target and a conditional stay unread.
    use super::*;

    #[rstest]
    #[case::giant_growth("Target creature gets +3/+3 until end of turn.", false, r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":3,"toughness":3}}],"duration":"UntilEndOfTurn"}}]}}"#)]
    #[case::negative("Target creature gets -2/-2 until end of turn.", false, r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":-2,"toughness":-2}}],"duration":"UntilEndOfTurn"}}]}}"#)]
    #[case::mixed("Target creature gets +3/-3 until end of turn.", false, r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":3,"toughness":-3}}],"duration":"UntilEndOfTurn"}}]}}"#)]
    #[case::x("Target creature gets +X/+X until end of turn.", true, r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":"X","toughness":"X"}}],"duration":"UntilEndOfTurn"}}]}}"#)]
    #[case::flying("Target creature gains flying until end of turn.", false, r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Flying"}],"duration":"UntilEndOfTurn"}}]}}"#)]
    #[case::both("Target creature gets +1/+1 and gains trample until end of turn.", false, r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":"Trample"}],"duration":"UntilEndOfTurn"}}]}}"#)]
    #[case::your_creatures("Creatures you control get +1/+1 until end of turn.", false, r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}],"duration":"UntilEndOfTurn"}}]}}"#)]
    #[case::the_card("~ gets +2/+2 until end of turn.", false, r#"{"Spell":{"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":2,"toughness":2}}],"duration":"UntilEndOfTurn"}}]}}"#)]
    #[case::unblockable_this_turn("Target creature can't be blocked this turn.", false, r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":["CantBeBlocked"],"duration":"UntilEndOfTurn"}}]}}"#)]
    #[case::your_creatures_unblockable("Creatures you control can't be blocked this turn.", false, r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":["CantBeBlocked"],"duration":"UntilEndOfTurn"}}]}}"#)]
    fn the_wordings_read_into_the_dsl(
        #[case] text: &str,
        #[case] x_free: bool,
        #[case] json: &str,
    ) {
        reads_as(text, ClauseKind::Spell, x_free, json);
    }

    #[rstest]
    #[case("Target creature gets +2/+2 until end of turn.")]
    #[case("Target creature gets +4/+4 until end of turn.")]
    #[case("Target creature gets +2/+0 until end of turn.")]
    #[case("Target creature gets +0/+3 until end of turn.")]
    #[case("Target creature gets -1/-1 until end of turn.")]
    #[case("Target creature gets +1/-1 until end of turn.")]
    #[case("Target creature gains first strike until end of turn.")]
    #[case("Target creature gains double strike until end of turn.")]
    #[case("Target creature gains lifelink until end of turn.")]
    #[case("Target creature gains indestructible until end of turn.")]
    #[case("Target creature gains flying and haste until end of turn.")]
    #[case("Target creature gains flying, trample, and haste until end of turn.")]
    #[case("Target creature you control gets +2/+2 until end of turn.")]
    #[case("Target attacking creature gets +1/+1 until end of turn.")]
    #[case("Target creature gets +2/+2 and gains flying until end of turn.")]
    #[case("Target creature gets +1/+1 and gains first strike until end of turn.")]
    #[case("Creatures you control get +2/+0 until end of turn.")]
    #[case("Creatures you control gain trample until end of turn.")]
    #[case("Creatures you control get +1/+1 and gain vigilance until end of turn.")]
    #[case("Other creatures you control get +1/+1 until end of turn.")]
    #[case("Attacking creatures get +1/+0 until end of turn.")]
    #[case("~ gains flying until end of turn.")]
    #[case("Target creature can't be blocked this turn.")]
    #[case("Target creature you control can't be blocked this turn.")]
    #[case("Creatures you control can't be blocked this turn.")]
    #[case("~ can't be blocked this turn.")]
    #[case("You may draw a card. If you do, discard a card.")]
    fn more_oracle_wordings_read_and_write_back(#[case] text: &str) {
        golden(text, ClauseKind::Spell, false);
    }

    #[rstest]
    #[case::for_each("Target creature gets +1/+1 for each creature you control until end of turn.")]
    #[case::no_duration("Target creature gets +2/+2.")]
    #[case::end_of_combat("Target creature gets +2/+2 until end of combat.")]
    #[case::then_untap("Target creature gets +2/+2 until end of turn. Untap it.")]
    #[case::second_target(
        "Target creature gets +2/+2 until end of turn and target creature gets -2/-2 until end of turn."
    )]
    #[case::second_target_sentence(
        "Target creature gets +2/+2 until end of turn. Target creature gets -2/-2 until end of turn."
    )]
    #[case::conditional("If you control a Goblin, target creature gets +2/+2 until end of turn.")]
    #[case::x_without_an_x_cost("Target creature gets +X/+X until end of turn.")]
    #[case::negative_x("Target creature gets -X/-X until end of turn.")]
    #[case::not_a_number("Target creature gets +a/+b until end of turn.")]
    #[case::one_number("Target creature gets +2 until end of turn.")]
    #[case::a_player("Target player gets +2/+2 until end of turn.")]
    #[case::nothing("Target creature gets until end of turn.")]
    #[case::with_an_ability("Target creature gains \"{T}: Add {G}.\" until end of turn.")]
    fn near_misses_stay_unread(#[case] text: &str) {
        assert_eq!(spell(text), None, "{text}");
    }
}

mod sentences {
    //! Goal: a clause is one or more sentences read in order, with one target and the pronouns that refer to it, and a clause with an unread sentence is not read at all.
    use super::*;

    #[rstest]
    #[case::two_templates("Destroy target creature. You gain 3 life.")]
    #[case::pump_then_draw("Target creature gets +2/+2 until end of turn. Draw a card.")]
    #[case::damage_then_life("~ deals 2 damage to any target. You gain 2 life.")]
    #[case::three_sentences("Destroy all creatures. They can't be regenerated. You gain 3 life.")]
    fn sentences_read_in_order_when_each_one_reads(#[case] text: &str) {
        let read = golden(text, ClauseKind::Spell, false);
        assert!(read.effects().len() >= 2, "{read:?}");
    }

    #[rstest]
    #[case::a_second_target("Exile target creature. Target player draws a card.")]
    #[case::unread_second("Destroy target creature. Flip two coins.")]
    #[case::unread_first("Wish for a card. Draw a card.")]
    #[case::garbled("Destroy target creature. Draw")]
    #[case::empty("")]
    #[case::only_a_period(".")]
    #[case::a_conditional("Destroy target creature. If you do, draw a card.")]
    fn one_unread_sentence_leaves_the_whole_clause_unread(#[case] text: &str) {
        assert_eq!(spell(text), None, "{text:?}");
    }

    #[test]
    fn a_missing_closing_period_is_accepted() {
        assert!(spell("Draw a card").is_some());
        assert!(spell("Destroy target creature. Draw a card").is_some());
    }

    #[test]
    fn the_target_is_the_clauses_first_and_only_target() {
        let Some(Ability::Spell { targets, effects }) =
            spell("Exile target creature. Its controller gains life equal to its power.")
        else {
            panic!("not read");
        };
        assert_eq!(targets.len(), 1);
        assert_eq!(effects.len(), 2);
    }
}

// dk1c
mod dk1c_writers;

// deck-casting
mod dk1c2_affinity;
// deck-auras
mod deck_auras;

// t19c
mod t19c_writers;

// t20b
mod t20b_writers;
// t20a
mod t20a_writers;
// t20c
mod e16b_writers;
mod r5a;
mod t20c_writers;
// g8a
mod g8a_writers;
// r6b
mod cle6_wordings;
mod r6b;
// r7b
mod r7b;
// r9w
mod r9w;
// r379
mod r379_writers;
// r11w
mod r11w;
// e10c
mod cl18_chooser;
mod cl6_shared_steps;
mod cle2_checker;
mod cle3_toward;
mod clknown_causer;
mod clp_misses;
mod clread10_chain;
mod clread10_delayed;
mod clread10_grave_or_hand;
mod clread10_hands;
mod clread10_until;
mod clread11_fights;
mod clread11_stands_for;
mod clread11_steps;
mod clread12_sizes;
mod clread13_same_is_true;
mod clread13_until;
mod clread14_stands_for;
mod clread15_damage_to_either;
mod clread15_put_there;
mod clread16_named;
mod clread17_bans;
mod clread17_impulse;
mod clread17_mana_value_size;
mod clread18_suspended;
mod clread19_removed;
mod clread20_aimed;
mod clread21_repeats;
mod clread22_chosen_source;
mod clread22_hand_choice;
mod clread22_redirects_and_traps;
mod clread22_unpreventable;
mod clread23_as_chosen;
mod clread23_words;
mod clread24_as_activated;
mod clread24_compared;
mod clread24_search;
mod clread25_words;
mod clread26_misses;
mod clread27_misses;
mod clread5_idioms;
mod clread7_all_but;
mod clread7_tokens_later;
mod clread8_idioms;
mod clread9_idioms;
mod cls2_misses;
mod clw1_toward;
mod clw_otherwise;
mod clw_phrases;
mod clw_proven;
mod clw_steps;
mod clw_union;
mod clx_toward;
mod cly_toward;
mod clz_toward;
mod cp10_wordings;
mod cp1_optional_writers;
mod cp3_continuous_writers;
mod cp6_inner_writers;
mod cp8_wordings;
mod cp9_named_writers;
mod cza_toward;
mod czb_misses;
mod czb_misses_shared;
mod czb_toward;
mod czc_misses;
mod czd_joints;
mod czd_misses;
mod czd_walks;
mod cze_walks;
mod czf_frames;
mod czh_toward;
mod czi_counts;
mod czi_misses;
mod czi_misses_more;
mod czi_toward;
mod df1_wordings;
mod dk27_animate;
mod dk27_bid;
mod dk27_numbers;
mod dk27_readers;
mod dt1_writers;
mod e10c_writers;
mod e17a_writers;
mod e18a_writers;
mod ef1_writers;
mod en1_wordings;
mod fix20_writers;
mod fix23_writers;
mod fix25_writers;
mod fix27_wordings;
mod g10d_writers;
mod g11a_writers;
mod g12a_writers;
mod g13d_writers;
mod gn1ct_writers;
mod gn1j_compose;
mod gn1j_join;
mod gn1ja_writers;
mod gn1jb_steps;
mod gn1jf_steps;
mod gn1jg_pairs;
mod gn1jh_hand_pick;
mod gn1js3_wordings;
mod gn1js_conditions;
mod gn1js_target_kinds;
mod gn1q_cast;
mod gn1q_combat;
mod gn1q_enters;
mod gn1q_rules;
mod gn1qb_casts;
mod mo1e_modes;
mod mp1_optional_writers;
mod pe1_permissions;
mod r115_pack_tactics;
mod r116_03_tokens;
mod r121_01_up_to;
mod r376_seats;
mod r376_secret;
mod r390_elsewhere;
mod r390c_hand;
mod r5508_readers;
mod r5519_oddities;
mod r5520_foretold_named;
mod r6402_change_roll;
mod r6402_dice_facts;
mod rk3_idioms;
mod rk4_writers;
mod rr1_lasting;
mod rr1_passes;
mod shared_words;
mod t15d_spend;
mod t20e_payments;
mod tc34_control;
mod their_top;
mod w20_attached;
mod w22_moves;
mod w22_shields;
mod wf24_writers;
mod wf25_writers;
mod wf26_writers;
mod wf27_writers;
mod zm1_event_writers;
mod zm1a_own_zones;
