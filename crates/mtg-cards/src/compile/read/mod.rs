//! Stage 6: the readers. A template is a small function over a clause's tokens that reads the whole
//! clause into rules data or nothing, and the renderer writes what was read back as oracle text.
//!
//! A clause is read only when the template consumes all of it and the rendering of the result is
//! the clause's own text (whitespace, a closing period, "this creature" for `~` and ", then" for a
//! new sentence aside), so a reading that dropped or changed a word stays with the table. One file
//! per part: `tokens` (the words, numbers and symbols of a clause and the reader that walks them),
//! `selectors` (what a clause targets or counts), `subtypes` (the capitalized words that are
//! types, not names), `amounts`, `effects` (a sentence is an effect), `library` (searching, looking
//! at and shuffling a library), `counters` (putting, removing and moving them), `statics` (how a
//! permanent enters, what it can't do, what it gives), `modal` (the modes
//! of a choice), `triggers` (the event of a triggered ability), `costs` (what is paid before the
//! colon), `abilities` (a spell ability, a triggered ability, an activated ability), `conditional`
//! (an effect that depends on a condition), `reveal` (looking at the top card and revealing it),
//! `damage` (what deals damage to whom and the life gained with it), `copies` (a token that is a copy, populate, entering as a copy), `levels` (the blocks of a level up creature), `chapters` (the lines of a Saga), `class` (the levels of a Class), `stations` (the blocks of a Spacecraft), `copy_spells` (a copy of a spell or an ability, a
//! permanent that becomes a copy), `defining` (the power and toughness a card defines for itself), `life_gain` (replacements and rules about gaining life), `transform`, `draws` (draw and discard wordings), `actions` (the keyword actions of creatures),
//! `pronouns` (the wordings that call the card "it"), `where_x` (an amount named after the sentence: "where X is its power"), `zone_moves` (cards returned from a graveyard, a graveyard exiled, a card put from the hand), `render`, and the writers that no template reads: `replacements`, `batches`, `choices`, `static_parts` and `activations`.

mod abilities;
mod ability_json;
mod actions;
mod activations;
mod among;
mod amounts;
mod as_long_as;
mod attack_pairs;
mod attack_tax;
mod attackers;
mod aura_additive;
mod aura_forms;
mod batches;
mod becomes;
mod bl1_animate;
mod bl1_conditions;
mod c10_dice_targets;
mod c10_pa_attacks;
mod c10_pa_monstrous;
mod c10_pa_pay_x;
mod c10_uc;
mod c11a_ability_less;
mod c11a_turn_costs;
mod c11b_cast_target;
mod c11b_once;
mod c11c_had_counters;
mod c11h_attached;
mod c11h_prevent;
mod c11h_rules;
mod c4_cast_hand;
mod c4_chosen_pairs;
mod c4_hands;
mod c4_joined_events;
mod c4_phase;
mod c4_rules;
mod c6_au_dead;
mod c6_blk_aura;
mod c6_blk_draws;
mod c7_untap;
mod c8_eg_cast_itself;
mod c8_kwq_abilities;
mod c9_fight_double;
mod card_grants;
mod cast;
mod ce29_arrest;
mod ce29_charm;
mod ce6_being_attacked;
mod ce6_doubling;
mod champion;
mod chance;
mod changes;
mod chapters;
mod choices;
mod cl20_that_player;
mod class;
mod clbeside_one_move;
mod cle2_keep_if;
mod cle3_toward;
mod cle6_pairs;
mod cle_died;
mod cle_wholes;
mod clifd_held;
mod clputb_by;
mod clread11_fights;
mod clread11_stands_for;
mod clread12_sizes;
mod clread13_same_is_true;
mod clread13_until;
mod clread14_stands_for;
mod clread16_named;
mod clread17_bans;
mod clread18_suspended;
mod clread20_aimed;
mod clread24_compared;
mod clread24_search;
mod clread27_loyalty;
mod clread27_returned;
mod clread5_enters_as;
mod cls3_after_choice;
mod cls3_choice_or_mode;
mod clw1_rounded;
mod clw1_small;
mod clw1_types;
mod clw1_votes;
mod clw_choose;
mod clw_clauses;
mod clw_compose;
mod clw_events;
mod clw_facts;
mod clw_groups;
mod clw_normal;
mod clw_onto;
mod clw_otherwise;
mod clw_phrases;
mod clw_quality;
mod clw_sentences;
mod clw_union;
mod clw_wordings;
mod clx_abilities;
mod clx_amounts;
mod clx_changes;
mod clx_events;
mod clx_groups;
mod clx_host;
mod clx_names;
mod clx_roles;
mod clx_steps;
mod clx_text;
mod clx_toward;
mod cly_again;
mod cly_amounts;
mod cly_becomes;
mod cly_casts;
mod cly_conditions;
mod cly_copies;
mod cly_discards;
mod cly_each;
mod cly_either;
mod cly_events;
mod cly_instead;
mod cly_now;
mod cly_owners;
mod cly_permits;
mod cly_picks;
mod cly_shields;
mod cly_steps;
mod cly_unless;
mod cly_whens;
mod cly_whiles;
mod clz_amounts;
mod clz_both;
mod clz_changes;
mod clz_choices;
mod clz_conditions;
mod clz_costs;
mod clz_damage;
mod clz_each;
mod clz_events;
mod clz_exiles;
mod clz_facts;
mod clz_lasting;
mod clz_piles;
mod clz_players;
mod clz_steps;
mod clz_takes;
mod clz_together;
mod conditional;
mod copies;
mod copy_spells;
mod cost_conditions;
mod costs;
mod counters;
mod cp10_apart;
mod cp10_control;
mod cp10_did;
mod cp10_targets;
mod cp10_wordings;
mod cp1_optional;
mod cp2_context;
mod cp2_forms;
mod cp3_continuous;
mod cp3_counted;
mod cp3_effects;
mod cp5_conditions;
mod cp5_reflexive;
mod cp6_inner;
mod cp7_conditions;
mod cp7_placements;
mod cp8_bound;
mod cp8_instead;
mod cp8_unions;
mod cp8_wordings;
mod cp9_named;
mod create;
mod created_other;
mod cx8_wholes;
mod cx8a_wholes;
mod cza_abilities;
mod cza_ahead;
mod cza_counts;
mod cza_events;
mod cza_joined;
mod cza_names;
mod cza_next_time;
mod cza_pairs;
mod cza_search;
mod cza_shapes;
mod cza_spread;
mod cza_steps;
mod cza_taken;
mod czb_bans;
mod czb_cast;
mod czb_costs;
mod czb_dice;
mod czb_each;
mod czb_held;
mod czb_hidden;
mod czb_linked;
mod czb_more;
mod czb_plain;
mod czb_replaced;
mod czb_shared;
mod czb_small;
mod czb_ways;
mod czc_done;
mod czc_words;
mod czd_dice;
mod czd_instead;
mod czd_joints;
mod czd_sized;
mod cze_picks;
mod cze_tokens;
mod czf_frames;
mod czh_modes;
mod czh_sizes;
mod czi_counts;
mod d14_wordings;
mod damage;
mod day_night;
mod defining;
mod df1_dice;
mod df1_modes;
mod df1_pairs;
mod df1_relative;
mod df1_texts;
mod df1_wordings;
mod distinct;
mod dk1a_attached;
mod dk1c5_rooms;
mod dk1d_by_paying;
mod dk27_animate;
mod dk27_batches;
mod dk27_bid;
mod dk27_numbers;
mod dk27_pairs;
mod draws;
mod e10a_targets;
mod e10c_granted;
mod e14b_entering;
mod e14d_sparing;
mod e15a_max_speed;
mod e15b_entering;
mod e15f_words;
mod e15g_licid;
mod e16a_history;
mod e16b_presence;
mod e16c_attacks;
mod e17b_exile_until;
mod e17b_returned;
mod e18a_first;
mod each_other_player;
mod effects;
mod either_way_pairs;
mod en1_wordings;
mod ep21_plus;
mod ep22_everywhere;
pub(crate) use ep22_everywhere::{every_zone, yours_in_every_zone};
pub(crate) use spend::text as spend_text;
mod ep22_pairs;
mod ep23_three;
mod ep24_counters;
mod ep24_retarget;
mod ep24_rules;
mod ep26_mana;
mod ep27_flash;
mod ep28_under;
mod ep29_flash;
mod ep30_paid;
mod ep32_discard;
mod ep33_face_down;
mod ep33_spend;
mod equip_options;
mod evasion;
mod event_wordings;
mod exiled_kind;
mod facts;
mod fd1_wholes;
mod fix16_kicked;
mod fix23_dice;
mod fix32_animate;
mod fix32_pairs;
mod flicker;
mod fm2_draw_up_to;
mod fm4_discards;
mod fm4_those;
mod g10c_facts;
mod g10c_wordings;
mod g10d_spell_costs;
mod g11c_taxes;
mod g12b_copy_kinds;
mod g12b_counters_of;
mod g12f_taxes;
mod g13a_wordings;
mod g13d_attacked;
mod g13g_activation_costs;
mod g8e_attached;
mod g9a_blocks;
mod g9c_blocks;
mod gf1_dealt;
mod gn1k_facts;
mod gn1l_costs;
mod gn1m_facts;
mod group_copies;
mod group_phrases;
mod group_pump;
mod instead_pairs;
mod joined;
mod keyword_actions;
mod kicked_copies;
mod l290_writers;
mod l291_dice;
mod l291_nth_counter;
mod l292_hand_reads;
mod l292_haunt;
mod l292_twins;
mod l293_events;
mod l294_activations;
mod l294_damage_facts;
mod l31a_events;
pub(crate) mod l31a_performed;
mod l31b_any_amount;
mod l31d_any_number;
mod l31d_x_color;
mod l32a_paid;
mod land_types;
mod lands;
mod lc4_wholes;
mod leave_combat;
mod levels;
mod library;
mod life_gain;
mod lost_abilities;
mod lx1_wholes;
mod lx1a_exiles;
mod mana_trigger;
mod manifest;
mod mass_moves;
mod mo1_exiles;
mod mo1_modes;
mod modal;
mod mp4_your_team;
mod nc1_wholes;
mod opponent_attacks;
mod outside;
mod p158_wholes;
mod p159_wholes;
mod p160_wholes;
mod p160w_wholes;
mod p162_wholes;
mod p163_wholes;
mod p164_wholes;
mod p165_wholes;
mod p166_wholes;
mod p170_wholes;
mod p170a_wholes;
mod pairs;
mod pay_phrases;
mod payments;
mod player_keywords;
mod prepare;
mod prevention;
mod pronouns;
mod r109_04_wholes;
mod r109_05_wholes;
mod r109_entering;
mod r109_ignore;
mod r109_wholes;
mod r110_01_wholes;
mod r110_02_wholes;
mod r110_03_wholes;
mod r110_04_wholes;
mod r111_01_wholes;
mod r111_02_wholes;
mod r111_03_wholes;
mod r111_04_wholes;
mod r112_01_wholes;
mod r112_02_wholes;
mod r112_03_wholes;
mod r112_04_wholes;
mod r113_01_wholes;
mod r113_02_wholes;
mod r113_03_wholes;
mod r113_04_wholes;
mod r114_01_wholes;
mod r114_02_wholes;
mod r114_03_wholes;
mod r114_04_wholes;
mod r115_01_wholes;
mod r115_02_wholes;
mod r115_03_wholes;
mod r115_04_wholes;
mod r116_01_wholes;
mod r116_02_wholes;
mod r116_02_writers;
mod r116_03_wholes;
mod r116_04_wholes;
mod r116_05_assimilate;
mod r116_05_mana;
mod r116_06_while;
mod r116_reminder_tokens;
mod r117_02_wholes;
mod r117_03_wholes;
mod r117_04_affected;
mod r117_04_creature;
mod r117_04_during;
mod r117_04_x_target;
mod r118_01_wordings;
mod r118_02_wholes;
mod r119_01_wholes;
mod r119_02_wholes;
mod r120_01_wholes;
mod r120_02_wholes;
mod r121_01_up_to;
mod r121_01_wholes;
mod r121_02_wholes;
mod r122_01_wholes;
mod r122_02_wholes;
mod r123_01_wholes;
mod r123_02_wholes;
mod rf1a_twins;
mod table_work;
mod un34s_wholes;
use crate::seek::Seek as _;
pub(crate) use r116_reminder_tokens::r116_is_reminder_token;
mod dt1_damage;
mod dt1_instead;
mod dt1_tokens;
mod gn1ct_bite;
mod gn1ct_counts;
mod gn1ct_evasion;
mod gn1ct_gains_of;
mod gn1ct_grants;
mod gn1ct_instead;
mod gn1ct_order;
mod gn1ct_own_cost;
mod gn1cte_wordings;
mod gn1j_compose;
mod gn1j_join;
mod gn1ja_counts;
mod gn1jb_steps;
mod gn1jf_riders;
mod gn1jg_pairs;
mod gn1js3_cases;
mod gn1js3_choose;
mod gn1js3_named;
mod gn1js3_phrases;
mod gn1js_objects;
mod gn1js_states;
mod gn1q_cast;
mod gn1q_combat;
mod gn1q_enters;
mod gn1q_rules;
mod gn1qb_casts;
mod mp1_optional;
pub(crate) mod mp1_spells;
mod p170c_contraptions;
mod r117_01_joins;
mod r11w_tallies;
mod r120_01_atoms;
mod r281_unless;
mod r283_atoms;
mod r284_pairs;
mod r284_rules;
mod r285_writers;
mod r287_facts;
mod r289_writers;
mod r2d_costs;
mod r2e_costs;
mod r300b_writers;
mod r300c_cost_pairs;
mod r300c_writers;
mod r301b_atoms;
mod r301b_writers;
mod r302c_writers;
mod r303_forms;
mod r303b_statics;
mod r303b_writers;
mod r303c_writers;
mod r304_as_enters;
mod r304_damage;
mod r304b_writers;
mod r305b_writers;
mod r305c_copies;
mod r307c_events;
mod r371_copy_except;
mod r371_owner;
mod r372_suspend;
mod r374_champion;
mod r374_counts;
mod r375_events;
mod r375_phase;
mod r376_nearest;
mod r376_seats;
mod r376_secret;
mod r379_atoms;
mod r400_reads;
mod r401_flash;
mod r401_riders;
mod r402_copy_riders;
mod r402_spell_costs;
mod r403_excess;
mod r403_hooks;
mod r404_commander;
mod r404_land;
mod r404_look;
mod r405_cast_target;
mod r405_events;
mod r406_actions;
mod r407_wordings;
mod r408_lands;
mod r408_pact;
mod r4700_writers;
mod r4701_flash;
mod r4701_pairs;
mod r4702_names;
pub(crate) mod r4703_reads;
mod r4704_hooks;
mod r4705_reads;
mod r4706_counters;
mod r4707_costs;
mod r4707_printed;
mod r4708_actions;
mod r4708_reveal;
mod r4709_differ;
mod r4710_atoms;
mod r4711_drafted;
mod r5500_reads;
mod r5501_attached;
mod r5501_echo;
mod r5502_attack_with_one;
mod r5502_blocked_by_one;
mod r5502_next_combat;
mod r5504_everywhere;
mod r5504_look;
mod r5505_convert;
mod r5506_costs;
mod r5507_dice;
mod r5507_prevent;
mod r5509_rules;
mod r5510_fortified;
mod r5510_own_cost;
mod r5510_wholes;
mod r5513_events;
mod r5514_pieces;
mod r5515_enchanting;
mod r5515_power_up;
mod r5516_actions;
mod r5516_reflexive;
mod r5517_wholes;
mod r5519_wholes;
mod r5520_atoms;
mod r5521_conditions;
mod r5521_wholes;
mod r5522_facts;
mod r5523_drafted;
mod r5a_order;
mod r5a_wordings;
mod r5b_performed;
mod r5c_order;
mod r5g_lines;
mod r6003_total;
mod r6003_wholes;
mod r6007_wholes;
mod r6008_wholes;
mod r6018_wholes;
mod r6100_atoms;
mod r6100_wholes;
mod r6101_stickers;
mod r6102_wholes;
mod r6103_wholes;
mod r6400_wholes;
mod r6401_wholes;
mod r6402_change_roll;
mod r6402_dice_facts;
mod r6500_wholes;
mod r6501_wholes;
mod r6502_wholes;
mod r6503_wholes;
mod r6600_wholes;
mod r6601_wholes;
mod r6602_wholes;
mod r6603_wholes;
mod r6700_wholes;
mod r6701_wholes;
mod r6702_wholes;
mod r6703_wholes;
mod r6a_effects;
mod r6a_more;
mod r6a_wordings;
mod r6b_pairs;
mod r6b_wordings;
mod r6c_pairs;
mod r6c_wordings;
mod r6d_done;
mod r6d_facts;
mod r6d_heads;
mod r6d_kind;
mod r6f_flash_sacrifice;
mod r7a_more;
mod r7a_wordings;
mod r7b_more;
mod r7b_wordings;
mod r7c_when;
mod r7d_statics;
mod r7e_events;
mod r9w_cant;
mod r9w_players;
mod random_moves;
mod render;
mod repeat;
mod replacements;
mod restrictions;
mod reveal;
mod reveal_until;
mod rk2_players;
mod rmt0_chroma;
mod rmt0_hand_pick;
mod rmt0_kinds;
mod rmt0_x_is;
mod rmt4_untap_limit;
mod rmt4_wordings;
pub(crate) mod rmt7_atoms;
mod rmt8_conditions;
mod selectors;
mod shortened;
mod soulbond;
mod spell_keywords;
mod spend;
mod spent;
mod static_pairs;
mod static_parts;
mod statics;
mod stations;
pub(super) mod subtypes;
mod t15a_alt_costs;
mod t15d_spend;
mod t17b_attached;
mod t18_binds;
mod t18_dead;
mod t18_demorgan;
mod t18_words;
mod t20e_payments;
mod target_phrases;
mod tc34_control;
#[cfg(test)]
mod tests;
mod their_top;
mod token_binds;
mod tokens;
mod transform;
mod triggers;
mod turns;
mod un33_attractions;
mod un34_stickers;
mod untap_rules;
mod us38_quotes;
mod vote;
mod vp20_atoms;
mod w11a_joins;
mod w11b_phase;
mod w11c_clash;
mod w13b_mill_rad;
mod w14_trailing_if;
mod w14a_limits;
mod w14a_wanderer;
mod w14b_or_spell;
mod w14c_alt_costs;
mod w14c_block_capacity;
mod w15_wordings;
mod w15b_time;
mod w15c_clash;
mod w16_wordings;
mod w16b_labels;
mod w16c_lists;
mod w16d_forms;
mod w16e_sequence;
mod w17_forms;
mod w17_wordings;
mod w17b_statics;
mod w17c_cast_only;
mod w18_forms;
mod w19a_flash;
mod w19d_suffixes;
mod w19r_stutter;
mod w20a_look_pick;
mod w20b_reflexive;
mod w20c_counter;
mod w20c_owners;
mod w20c_taken;
mod w21_spells;
mod w21a_atoms;
mod w2b_you_and;
mod w2c_counts;
mod w2d_villainous;
mod w2e_copied;
mod w2f_any_counters;
mod w2g_next_cast;
mod w5d_replaced;
mod w6a_attacks_you;
mod w6b_emblem;
mod w6d_shares;
mod w6e_control;
mod w7b_player_counters;
mod w7e_phase;
mod w8a_declaration_limits;
mod w8b_milled;
mod w8b_then;
mod w9b_clash;
mod w9c_replaced;
mod w9d_exert;
mod wf24_token_bind;
mod wf25_writers;
mod wf26_writers;
mod wf27_writers;
mod where_x;
mod written_memo;
mod zm1_casts;
mod zm1_events;
mod zm1_moves;
mod zone_moves;

pub use champion::champion_line;
pub use chance::{add_row as add_die_row, die_row, ends_in_roll, row_texts as die_row_texts};
pub use chapters::block as chapter_block;
pub use class::block as class_block;
pub(crate) use clread14_stands_for::clread14_alone;
pub(crate) use clw1_types::of_each_type as clw1_of_each_type;
pub use clx_toward::{Reach as ClxReach, clx_says, clx_walk};
pub use costs::{text as render_cost, text_from as render_cost_from};
pub use cza_pairs::{cza_calls_itself_that, cza_pair_says};
pub use czc_words::czc_try_words;
pub use e15f_words::block as word_block;
pub use either_way_pairs::texts as either_way_pair_texts;
pub use ep23_three::ep23_texts as ep23_three_texts;
pub use equip_options::equip_line;
pub use group_phrases::{all_groups, subject_group};
pub use levels::block as level_block;
pub use levels::{Plan as BlockPlan, given as keyword_grant, plan as block_plan, without_header};
pub use r5g_lines::{
    escalate_cost, escalate_line_cost, escalate_reads, forecast_lines, reinforce_line,
};
pub use r303_forms::form_text;
pub use r304b_writers::r304b_triple_texts;
pub use r4708_reveal::r4708_reveal_group_texts;
pub use render::asked::{AskedPlace, asked_clause, mode_line, rules_words, table_words};
pub use render::{
    ability as render_ability, mode as render_mode, variants as render_variants, written_variants,
    written_within,
};
pub use selectors::keyword_text;
pub use static_pairs::texts as static_pair_texts;
pub use stations::block as station_block;
pub use target_phrases::target_phrases;
pub use tokens::{same_text, same_written_text};
pub use un33_attractions::{is_visit_line, un33_visit_block as visit_block};

/// A condition in the card writer's words, after "if" ("you control a Wizard"); none when the writer has no words for it.
pub fn condition_text(condition: &crate::value::Condition) -> Option<String> {
    conditional::condition_texts(condition).into_iter().next()
}

/// A counted amount in the card writer's words ("the number of creatures you control"); none when the writer has no
/// words for it.
pub fn counting_text(amount: &crate::value::Amount) -> Option<String> {
    defining::counting_text(amount)
}

use super::{ClauseKind, classify};
use crate::ability::Ability;
use crate::cost::Cost;
use crate::refs::{Pred, Selector, ZoneKind};
use tokens::{Reader, tokenize};

/// Whether a cost modifier counts the targets of its spell ("for each target beyond the first"), so that it needs the
/// spell ability beside it.
pub fn counts_targets(per: &crate::value::Amount) -> bool {
    statics::counts_targets(per)
}

/// The event of a triggered clause the table plays by hand ("Whenever a creature dies, ..."), when the words before its
/// first comma read as one; `names` are the face's own names, which the clause reads as `~`. A clause of several lines
/// waits for no one event.
pub fn by_hand_event(text: &str, names: &[String]) -> Option<crate::trigger::TriggerPattern> {
    let normalized = super::normalize::normalize(text, names);
    let lines = normalized.lines();
    let [line] = lines.as_slice() else {
        return None;
    };
    let line = normalized.slice(line.clone());
    if classify::classify(&line, false) != ClauseKind::Triggered {
        return None;
    }
    let line = line.get(classify::ability_word_len(&line).unwrap_or(0)..)?;
    let tokens = tokenize(line);
    let mut reader = Reader::new(&tokens, false);
    let when = triggers::pattern(&mut reader)?;
    reader.punct(',').then_some(when)
}

/// The cost a keyword of a spell prints in words ("Sacrifice a creature", "{1}{U}, Pay 3 life"), when all of the text
/// reads as the parts of one cost.
pub fn cost_in_words(text: &str) -> Option<Cost> {
    if let Some(cost) = r113_bottom_cost(text) {
        return Some(cost);
    }
    let tokens = tokenize(text);
    let mut reader = Reader::new(&tokens, false);
    let cost = costs::cost(&mut reader)?;
    reader.end().then_some(cost)
}

/// "Put two cards from a single graveyard on the bottom of their owner's library" (`CostItem::R113BottomFromOneGraveyard`).
fn r113_bottom_cost(text: &str) -> Option<Cost> {
    let cards = text
        .strip_prefix("Put ")?
        .strip_suffix(" from a single graveyard on the bottom of their owner's library")?;
    let count = (1..=9).find_map(|number| {
        let amount = crate::value::Amount::Fixed(number);
        (amounts::cards_text(&amount)? == cards).then_some(amount)
    })?;
    Some(Cost(vec![
        crate::cost::CostItem::R113BottomFromOneGraveyard {
            filter: Selector::default(),
            count,
        },
    ]))
}

/// What an Aura may enchant, from the words after "Enchant": the objects a phrase names ("creature you control",
/// "nonland permanent", "artifact or land", "creature, land, or planeswalker", "Forest"), when all of the text reads.
pub fn enchant_filter(text: &str) -> Option<Selector> {
    // "Enchant creature card in a graveyard" (Animate Dead): the kind of card, in a graveyard.
    if let Some(kind) = text.strip_suffix(" card in a graveyard") {
        let mut selector =
            enchant_filter(kind).filter(|found| matches!(found.0.as_slice(), [Pred::Type(_)]))?;
        selector.0.push(Pred::In(ZoneKind::Graveyard));
        return Some(selector);
    }
    // An article in front keeps a subtype at the start from being read as the capital of a sentence.
    let spelled = format!(
        "a {}",
        text.swap_all(", or ", " or ").swap_all(", ", " or ")
    );
    let tokens = tokenize(&spelled);
    let mut reader = Reader::new(&tokens, false);
    reader.word("a").then_some(())?;
    let selector = selectors::phrase(&mut reader, selectors::Form::Target);
    match selector {
        Some(selector) if reader.end() => Some(selector),
        _ => wf26_enchant_either(text),
    }
}

/// "Enchant creature or Vehicle": two kinds the phrase reader does not join, each read alone (a type and a subtype).
fn wf26_enchant_either(text: &str) -> Option<Selector> {
    let (first, second) = text.cut_once(" or ")?;
    let mut either = Vec::new();
    for part in [first, second] {
        if part.contains([',', ' ']) {
            return None;
        }
        let tokens = tokenize(&format!("a {part}"));
        let mut reader = Reader::new(&tokens, false);
        reader.word("a").then_some(())?;
        let Selector(preds) = selectors::phrase(&mut reader, selectors::Form::Target)?;
        let [pred] = <[Pred; 1]>::try_from(preds).ok()?;
        reader.end().then_some(())?;
        either.push(pred);
    }
    Some(Selector(vec![Pred::AnyOf(either)]))
}

/// What an affinity counts, from the words after "Affinity for" ("artifacts", "artifact creatures", "Equipment",
/// "Islands", "tokens"), when all of the text reads.
pub fn affinity_filter(text: &str) -> Option<Selector> {
    let tokens = tokenize(&format!("all {text}"));
    let mut reader = Reader::new(&tokens, false);
    reader.word("all").then_some(())?;
    let selector = selectors::phrase(&mut reader, selectors::Form::All)?;
    reader.end().then_some(selector)
}

/// Reads a spell, a modal, a triggered, an activated or a loyalty clause into an ability, or `None` when it
/// is not a wording the templates know. The text of a spell may run over several lines, which are
/// its sentences in order; a modal's lines are its bullets. An ability word before a dash
/// ("Landfall — ") is flavor and left out.
/// `x_free` says the card's mana cost has an `{X}`, which an amount may use.
#[cfg(test)]
pub fn clause(text: &str, kind: ClauseKind, x_free: bool) -> Option<Ability> {
    clause_with(text, kind, x_free, &Own::default())
}

/// Reads a static clause that is two statics in one sentence after one condition ("As long as you control your
/// commander, this creature gets +2/+2 and creatures you control have vigilance.") into the two abilities in order. An
/// ability word before a dash is flavor and left out.
/// A pair that holds a `Manual` is not a reading, as with `clause_with`.
pub fn static_pair(text: &str, x_free: bool, own: &Own) -> Option<Vec<Ability>> {
    read_static_pair(text, x_free, own).filter(|found| !found.iter().any(Ability::is_manual))
}

/// The readers of `static_pair`, in order.
fn read_static_pair(text: &str, x_free: bool, own: &Own) -> Option<Vec<Ability>> {
    let head = text.lines().next().unwrap_or_default();
    let text = text.get(classify::ability_word_len(head).unwrap_or(0)..)?;
    if let Some(found) = r4708_reveal::r4708_reveal_group_read(text, |sentence| {
        clause_with(sentence, ClauseKind::Triggered, x_free, own)
    }) {
        return r4708_reveal::r4708_reveal_group_texts(&found)
            .iter()
            .any(|written| same_text(written, text))
            .then_some(found);
    }
    let tokens = tokenize(text);
    let mut reader = Reader::new(&tokens, x_free);
    reader.subtypes.clone_from(&own.subtypes);
    let found = if let Some(found) = r109_ignore::r109_ignore_read(text, x_free, own) {
        found
    } else if let Some(found) = r4705_reads::r4705_pair_read(text) {
        found
    } else if let Some(found) = r110_01_wholes::r110_01_pair_read(text) {
        found
    } else if let Some(found) = r114_03_wholes::r114_03_pair_read(text) {
        found
    } else if let Some(found) = r115_03_wholes::r115_03_pair_read(text) {
        found
    } else if let Some(found) = r120_01_wholes::r120_01_pair_read(text) {
        found
    } else if let Some(found) = r121_01_wholes::r121_01_pair_read(text) {
        found
    } else if let Some(found) = r122_01_wholes::r122_01_pair_read(text) {
        found
    } else if let Some(found) = r123_01_wholes::r123_01_pair_read(text) {
        found
    } else if let Some(found) = r116_03_wholes::r116_03_pair_read(text) {
        found
    } else if let Some(found) = r116_02_wholes::r116_02_pair_read(text) {
        found
    } else if let Some(found) = r117_02_wholes::r117_02_pair_read(text) {
        found
    } else if let Some(found) = r113_01_wholes::r113_01_pair_read(text) {
        found
    } else if let Some(found) = r114_01_wholes::r114_01_pair_read(text) {
        found
    } else if let Some(found) = r115_01_wholes::r115_01_pair_read(text) {
        found
    } else if let Some(found) = r112_01_wholes::r112_01_pair_read(text) {
        found
    } else if let Some(found) = r113_04_wholes::r113_04_pair_read(text) {
        found
    } else if let Some(found) = r114_04_wholes::r114_04_pair_read(text) {
        found
    } else if let Some(found) = r116_04_wholes::r116_04_pair_read(text) {
        found
    } else if let Some(found) = r117_03_wholes::r117_03_pair_read(text) {
        found
    } else if let Some(found) = r119_02_wholes::r119_02_pair_read(text) {
        found
    } else if let Some(found) = r120_02_wholes::r120_02_pair_read(text) {
        found
    } else if let Some(found) = r121_02_wholes::r121_02_pair_read(text) {
        found
    } else if let Some(found) = r122_02_wholes::r122_02_pair_read(text) {
        found
    } else if let Some(found) = r118_02_wholes::r118_02_pair_read(text) {
        found
    } else if let Some(found) = r115_04_wholes::r115_04_pair_read(text) {
        found
    } else if let Some(found) = r116_01_wholes::r116_01_pair_read(text) {
        found
    } else if let Some(found) = r111_01_wholes::r111_01_pair_read(text) {
        found
    } else if let Some(found) = r406_actions::r406_pair_read(text) {
        found
    } else if let Some(found) = dk27_pairs::dk27_any_number_less(text) {
        found
    } else if let Some(found) = cle6_pairs::read(text) {
        found
    } else if let Some(found) = ce29_arrest::ce29_arrest(text, x_free, own) {
        found
    } else {
        let found = static_pairs::read(&mut reader)?;
        if !reader.end() {
            return None;
        }
        found
    };
    if let [first, second, third] = found.as_slice() {
        let mut written = r371_owner::r371_three_texts(first, second, third);
        written.extend(r109_ignore::r109_ignore_texts(first, second, third));
        return written
            .iter()
            .any(|written| same_text(written, text))
            .then_some(found);
    }
    let [first, second] = found.as_slice() else {
        return None;
    };
    let said = ce29_arrest::ce29_said(text);
    static_pairs::texts(first, second)
        .iter()
        .any(|written| same_text(written, &said))
        .then_some(found)
}

/// A wording of the r67-01 table, read whole whatever its kind and reminder text.
pub fn r6701_whole(text: &str) -> Option<Ability> {
    r6701_wholes::r6701_whole_read(text)
}

/// A wording of the r66-00 table, read whole whatever its kind and reminder text.
pub fn r6600_whole(text: &str) -> Option<Ability> {
    r6600_wholes::r6600_whole_read(text)
}

/// A wording of the r66-03 table, read whole whatever its kind and reminder text.
pub fn r6603_whole(text: &str) -> Option<Ability> {
    r6603_wholes::r6603_whole_read(text)
}

/// A wording of the r67-00 table, read whole whatever its kind and reminder text.
pub fn r6700_whole(text: &str) -> Option<Ability> {
    r6700_wholes::r6700_whole_read(text)
}

/// A sticker line of the un34s table, read whole whatever its kind and reminder text.
pub fn un34s_whole(text: &str) -> Option<Ability> {
    un34s_wholes::un34s_whole_read(text)
}

/// A wording of the r64-01 or r66-01 table, read whole whatever its kind and reminder text.
pub fn r6401_whole(text: &str) -> Option<Ability> {
    r6401_wholes::r6401_whole_read(text).or_else(|| r6601_wholes::r6601_whole_read(text))
}

/// A wording of the r65-01 table, read whole whatever its kind and reminder text.
pub fn r6501_whole(text: &str) -> Option<Ability> {
    r6501_wholes::r6501_whole_read(text)
}

/// A wording of the r65-03 table, read whole whatever its kind and reminder text.
pub fn r6503_whole(text: &str) -> Option<Ability> {
    r6503_wholes::r6503_whole_read(text)
}

/// A wording of the r66-02 table, read whole whatever its kind and reminder text.
pub fn r6602_whole(text: &str) -> Option<Ability> {
    r6602_wholes::r6602_whole_read(text)
}

/// Reads a whole ability of the r47-05 table of wordings one card prints (a keyword line among them).
pub fn r4705_whole(text: &str) -> Option<Ability> {
    r4705_reads::r4705_read(text)
}

/// A line of the table of a die roll ("1—9 | Each player sacrifices a permanent of their choice.") as a row: its totals and
/// the spell that follows the bar, which names no target.
pub fn die_row_of(text: &str, x_free: bool, own: &Own) -> Option<crate::effect::DieRow> {
    let (from, to, body) = chance::die_row(text)?;
    let Ability::Spell { targets, effects } = clause_with(body, ClauseKind::Spell, x_free, own)?
    else {
        return None;
    };
    targets
        .is_empty()
        .then_some(crate::effect::DieRow { from, to, effects })
}

/// What the readers know of the face a clause is on besides its text.
#[derive(Debug, Clone, Default)]
pub struct Own {
    /// The subtypes on the type line: a word among them is a subtype (in the singular or the plural) even where the
    /// rules' list does not have it.
    pub subtypes: Vec<String>,
    /// The printed power when it is a number.
    pub power: Option<i32>,
    /// The printed toughness when it is a number.
    pub toughness: Option<i32>,
    /// The charge counters at which a Spacecraft with a printed power becomes a creature: its highest station threshold.
    pub creature_at: Option<i32>,
    /// Whether the spell must pay an additional cost that takes objects out of their zones ("As an additional cost to
    /// cast this spell, sacrifice a creature."), which its effects read as "the sacrificed creature's power".
    pub pays: bool,
    /// Whether the face has an `{X}` in its cycling cost ("Cycling {X}{1}{U}"), which "when you cycle this card" reads.
    pub w6c_cost_x: bool,
}

/// The word before an ability that works only while the Case is solved (CR 719.3c); read without it, the ability would
/// work at any time.
const SOLVED: &str = "Solved \u{2014} ";

/// The words before an activated ability that are rules, not flavor: the ability works from another zone (a hand, an
/// exile) or only after something happened ("Boast \u{2014} {1}: ...").
const MEANINGFUL_WORDS: [&str; 7] = [
    SOLVED,
    "Power-up \u{2014} ",
    "Channel \u{2014} ",
    "Bloodrush \u{2014} ",
    "Boast \u{2014} ",
    "Exhaust \u{2014} ",
    "Forecast \u{2014} ",
];

/// Reads a clause like `clause`, with what the face itself says (`Own`).
///
/// A clause left to the table is the compiler's to mark with its own span, so a table entry that reads as `Manual`
/// is not a reading.
pub fn clause_with(text: &str, kind: ClauseKind, x_free: bool, own: &Own) -> Option<Ability> {
    mp4_your_team::read(text, |twin| clause_read(twin, kind, x_free, own))
        .or_else(|| each_other_player::read(text, |twin| clause_read(twin, kind, x_free, own)))
        .or_else(|| clause_read(text, kind, x_free, own))
        .filter(|found| !found.is_manual())
        .map(r117_04_affected::r117_04_affected)
        .map(|found| ce6_doubling::ce6_marked(text, found))
        .map(|found| rf1a_twins::marked(text, found))
        .map(|found| cl20_that_player::read(text, found))
}

/// The reading of `clause_with` before the object of a group static is named.
#[allow(clippy::too_many_lines)]
fn clause_read(text: &str, kind: ClauseKind, x_free: bool, own: &Own) -> Option<Ability> {
    if let Some(found) = render::r6105_read_whole(text) {
        return Some(found);
    }
    if let Some(found) = r6008_wholes::r6008_read(text) {
        return Some(found);
    }
    if let Some(found) = r6102_wholes::r6102_read(text) {
        return Some(found);
    }
    if let Some(found) = r6502_wholes::r6502_read(text) {
        return Some(found);
    }
    if let Some(found) = r6018_wholes::r6018_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6100_wholes::r6100_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6401_wholes::r6401_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6701_wholes::r6701_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6500_wholes::r6500_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6503_wholes::r6503_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6600_wholes::r6600_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6601_wholes::r6601_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6602_wholes::r6602_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6603_wholes::r6603_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6700_wholes::r6700_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r111_04_wholes::r111_04_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r113_04_wholes::r113_04_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r114_04_wholes::r114_04_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r116_04_wholes::r116_04_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r117_03_wholes::r117_03_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r119_02_wholes::r119_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r120_02_wholes::r120_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r121_02_wholes::r121_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r122_02_wholes::r122_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = p160w_wholes::p160w_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = p170_wholes::p170_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = p165_wholes::p165_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = lc4_wholes::lc4_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = lx1_wholes::lx1_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = lx1a_exiles::lx1a_rule_read(text) {
        return Some(found);
    }
    if let Some(found) = p166_wholes::p166_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = p170a_wholes::p170a_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = p163_wholes::p163_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = p159_wholes::p159_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = cx8_wholes::cx8_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = cx8a_wholes::cx8a_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r123_02_wholes::r123_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = p158_wholes::p158_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = p160_wholes::p160_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = p164_wholes::p164_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = p162_wholes::p162_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = fd1_wholes::fd1_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = nc1_wholes::nc1_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r118_02_wholes::r118_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r120_01_wholes::r120_01_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r121_01_wholes::r121_01_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r122_01_wholes::r122_01_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r123_01_wholes::r123_01_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r119_01_wholes::r119_01_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r115_04_wholes::r115_04_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r116_01_wholes::r116_01_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r112_04_wholes::r112_04_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r110_04_wholes::r110_04_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r109_04_wholes::r109_04_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r110_02_wholes::r110_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6702_wholes::r6702_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r109_wholes::r109_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = cle_wholes::cle_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6703_wholes::r6703_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r109_05_wholes::r109_05_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r110_01_wholes::r110_01_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r114_03_wholes::r114_03_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r115_03_wholes::r115_03_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r116_03_wholes::r116_03_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r116_02_wholes::r116_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r117_02_wholes::r117_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r113_01_wholes::r113_01_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r114_01_wholes::r114_01_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r115_01_wholes::r115_01_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r112_01_wholes::r112_01_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r111_01_wholes::r111_01_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r110_03_wholes::r110_03_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r111_03_wholes::r111_03_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r112_02_wholes::r112_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r113_02_wholes::r113_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r114_02_wholes::r114_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r115_02_wholes::r115_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r112_03_wholes::r112_03_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r113_03_wholes::r113_03_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r111_02_wholes::r111_02_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6103_wholes::r6103_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6400_wholes::r6400_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r5517_wholes::r5517_read(text) {
        return Some(found);
    }
    if let Some(found) = r4705_reads::r4705_read(text) {
        return Some(found);
    }
    if kind == ClauseKind::Spell
        && let Some(joined) = rmt0_x_is::rmt0_joined(text)
    {
        let ability = clause_with(&joined, kind, x_free, own)?;
        return render::variants(&ability)
            .iter()
            .any(|written| same_text(written, text))
            .then_some(ability);
    }
    if let Some(found) = r5519_wholes::r5519_whole_read(text) {
        return Some(found);
    }
    if let Some(found) = r6003_wholes::r6003_whole_read(text) {
        return Some(found);
    }
    if let Some(found) =
        r5510_fortified::r5510_read(text, |twin| clause_with(twin, kind, x_free, own))
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if let Some(found) = r5510_wholes::r5510_whole_read(text) {
        return Some(found);
    }
    if kind == ClauseKind::Static
        && let Some(found) =
            r5510_own_cost::r5510_read_twice(text, |twin| clause_with(twin, kind, x_free, own))
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if kind == ClauseKind::Static
        && let Some(found) =
            r5510_own_cost::r5510_read(text, |twin| clause_with(twin, kind, x_free, own))
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if let Some(found) = r109_wholes::r109_read(text, kind) {
        return Some(found);
    }
    if let Some(found) = r110_03_wholes::r110_03_read(text, kind) {
        return Some(found);
    }
    if let Some(found) = r111_03_wholes::r111_03_read(text, kind) {
        return Some(found);
    }
    if let Some(found) = r112_02_wholes::r112_02_read(text, kind) {
        return Some(found);
    }
    if let Some(found) = r113_02_wholes::r113_02_read(text, kind) {
        return Some(found);
    }
    if let Some(found) = r114_02_wholes::r114_02_read(text, kind) {
        return Some(found);
    }
    if let Some(found) = r115_02_wholes::r115_02_read(text, kind) {
        return Some(found);
    }
    if let Some(found) = r112_03_wholes::r112_03_read(text, kind) {
        return Some(found);
    }
    if let Some(found) = r113_03_wholes::r113_03_read(text, kind) {
        return Some(found);
    }
    if let Some(found) = r111_02_wholes::r111_02_read(text, kind) {
        return Some(found);
    }
    if let Some(found) = r5521_wholes::r5521_read(text, kind) {
        return Some(found);
    }
    if let Some(found) = r6007_wholes::r6007_read(text, kind) {
        return Some(found);
    }
    if let Some(found) = render::r5522_read_whole(text, same_text) {
        return Some(found);
    }
    // An ability word is flavor to the pack's readers as to the templates below.
    let bare = match kind {
        ClauseKind::Triggered | ClauseKind::Static => text
            .get(classify::ability_word_len(text.lines().next().unwrap_or_default()).unwrap_or(0)..)
            .unwrap_or(text),
        _ => text,
    };
    if let Some(found) = r4704_hooks::r4704_read(bare, kind)
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, bare))
    {
        return Some(found);
    }
    if let Some(found) =
        r4711_drafted::r4711_read(text, |twin| clause_with(twin, kind, x_free, own))
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if let Some(found) = render::r5523_read_whole(text) {
        return Some(found);
    }
    if let Some(found) = render::r6001_read_whole(text) {
        return Some(found);
    }
    if let Some(found) = render::r6104_read_whole(text) {
        return Some(found);
    }
    if let Some(found) = render::r6403_read_whole(text) {
        return Some(found);
    }
    if let Some(found) = render::r6404_read_whole(text) {
        return Some(found);
    }
    if let Some(found) =
        r5523_drafted::r5523_read(text, |twin| clause_with(twin, kind, x_free, own))
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if let Some(found) =
        r403_hooks::r403_read(text, kind, |twin| clause_with(twin, kind, x_free, own))
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if kind == ClauseKind::Triggered
        && let Some(found) = dk27_animate::dk27_animate_read(text)
    {
        return Some(found);
    }
    if kind == ClauseKind::Static
        && let Some(found) = r5515_power_up::r5515_power_up_again(text)
    {
        return Some(found);
    }
    if kind == ClauseKind::Activated
        && let Some(body) = r5515_power_up::r5515_power_up_body(text)
    {
        return r5515_power_up::r5515_power_up(clause_with(body, kind, x_free, own)?);
    }
    if let Some(found) = l31d_any_number::l31d_any_number_read(text, kind, |twin, kind, x_free| {
        clause_with(twin, kind, x_free, own)
    }) && written_variants(&found)
        .iter()
        .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if let Some(found) =
        l31d_x_color::r405_chosen_only_read(text, kind, |head| clause_with(head, kind, x_free, own))
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if let Some(found) =
        l31d_x_color::l31d_x_color_read(text, kind, |head| clause_with(head, kind, x_free, own))
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if let Some(found) = r5500_reads::r5500_read(text, kind) {
        return Some(found);
    }
    if let Some(found) = r406_actions::r406_read(text) {
        return Some(found);
    }
    if let Some(found) = r4708_actions::r4708_read(text) {
        return Some(found);
    }
    if let Some(found) = r5504_look::r5504_read(text) {
        return Some(found);
    }
    if let Some(found) = r5507_prevent::r5507_read(text) {
        return Some(found);
    }
    if let Some(found) = r5507_dice::r5507_read(text, kind, |twin, kind| {
        clause_with(twin, kind, x_free, own)
    }) {
        return Some(found);
    }
    if let Some(found) = r5516_actions::r5516_read(text) {
        return Some(found);
    }
    if let Some(found) = r5514_pieces::r5514_read(text) {
        return Some(found);
    }
    if kind == ClauseKind::Static
        && let Some(found) = r4708_reveal::r4708_reveal_read(text)
    {
        return Some(found);
    }
    if kind == ClauseKind::Triggered
        && let Some(found) =
            r402_copy_riders::r402_rider_read(text, |head| clause_with(head, kind, x_free, own))
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if kind == ClauseKind::Static
        && let Some(found) = r5506_costs::r5506_cost_read(text)
    {
        return Some(found);
    }
    if kind == ClauseKind::Static
        && let Some(found) = r402_spell_costs::r402_special_cost_read(text)
    {
        return Some(found);
    }
    if kind == ClauseKind::Static
        && let Some(twin) = r402_spell_costs::r402_spells_twin(text)
        && let Some(found) = clause_with(&twin, kind, x_free, own)
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if kind == ClauseKind::Static
        && let Some(found) = r404_commander::r404_commander_read(text)
    {
        return Some(found);
    }
    if kind == ClauseKind::Static
        && let Some(found) = r375_phase::r375_no_phase_in_read(text)
    {
        return Some(found);
    }
    if kind == ClauseKind::Static
        && let Some(found) = r400_reads::r400_static_read(text)
    {
        return Some(found);
    }
    if kind == ClauseKind::Static
        && let Some(found) = r4703_reads::r4703_static_read(text)
    {
        return Some(found);
    }
    if kind == ClauseKind::Triggered
        && let Some(found) = r400_reads::r400_triggered_read(text)
    {
        return Some(found);
    }
    if let Some(found) = r400_reads::r400_alt_cost_read(text) {
        return Some(found);
    }
    if let Some(found) =
        r404_land::r404_land_read(text, |twin| clause_with(twin, kind, x_free, own))
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if let Some(found) =
        r375_phase::r375_held_read(text, |twin| clause_with(twin, kind, x_free, own))
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if kind == ClauseKind::Triggered
        && let Some(found) =
            r375_events::r375_crew_read(text, |twin| clause_with(twin, kind, x_free, own))
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if kind == ClauseKind::Triggered
        && let Some(found) =
            l32a_paid::l32a_times_read(text, |twin| clause_with(twin, kind, x_free, own))
                .or_else(|| {
                    l32a_paid::l32a_still_read(text, |twin| clause_with(twin, kind, x_free, own))
                })
                .or_else(|| {
                    l32a_paid::l32a_reattack_read(text, |twin| clause_with(twin, kind, x_free, own))
                })
                .or_else(|| {
                    l32a_paid::l32a_exchange_read(text, |twin| clause_with(twin, kind, x_free, own))
                })
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if kind == ClauseKind::Triggered
        && let Some(found) = r372_suspend::r372_not_from_exile_read(text, |twin| {
            clause_with(twin, kind, x_free, own)
        })
    {
        return Some(found);
    }
    if kind == ClauseKind::Triggered
        && let Some(found) = r304b_writers::r304b_tapped_read(text)
    {
        return Some(found);
    }
    if kind == ClauseKind::Triggered
        && let Some(found) =
            l293_events::l293_won_read(text, |twin| clause_with(twin, kind, x_free, own))
        && written_variants(&found)
            .iter()
            .any(|written| same_text(written, text))
    {
        return Some(found);
    }
    if let Some(granted) = text.strip_prefix("Max speed \u{2014} ") {
        let inner = classify::classify(granted, false);
        if kind != ClauseKind::Static {
            return None;
        }
        return clause_with(granted, inner, x_free, own)
            .or_else(|| {
                e15a_max_speed::e15a_read_body(granted, |body| {
                    clause_with(body, inner, x_free, own)
                })
            })
            .map(e15a_max_speed::e15a_wrap);
    }
    let text = match kind {
        // An ability word is flavor: "Landfall — ", "Strive — ".
        ClauseKind::Triggered | ClauseKind::Static => {
            let head = text.lines().next().unwrap_or_default();
            let word = (!head.starts_with(SOLVED)).then(|| classify::ability_word_len(head));
            text.get(word.flatten().unwrap_or(0)..)?
        }
        // An ability word is flavor ("Ferocious — ", "Devouring Monster — ") except the words that name a zone the
        // ability works from or a limit on it.
        ClauseKind::Activated => {
            let head = text.lines().next().unwrap_or_default();
            let word = (!MEANINGFUL_WORDS.iter().any(|word| head.starts_with(word)))
                .then(|| classify::ability_word_len(head))
                .flatten();
            text.get(word.unwrap_or(0)..)?
        }
        _ => text,
    };
    let tokens = tokenize(text);
    let mut reader = Reader::new(&tokens, x_free);
    reader.subtypes.clone_from(&own.subtypes);
    reader.ability = matches!(
        kind,
        ClauseKind::Triggered | ClauseKind::Activated | ClauseKind::Loyalty
    );
    reader.power = own.power;
    reader.toughness = own.toughness;
    reader.paid = own.pays;
    reader.w6c_cost_x = own.w6c_cost_x;
    let ability = match kind {
        ClauseKind::Spell => abilities::spell(&mut reader)?,
        ClauseKind::Modal => abilities::modal_spell(&mut reader)?,
        ClauseKind::Triggered => abilities::triggered(&mut reader)?,
        ClauseKind::Activated => abilities::activated(&mut reader)?,
        ClauseKind::Loyalty => abilities::loyalty(&mut reader)?,
        ClauseKind::Static => statics::ability(&mut reader)?,
        ClauseKind::Keyword => return None,
    };
    if !reader.end() {
        return None;
    }
    render::variants(&ability)
        .iter()
        .any(|written| same_text(written, text))
        .then_some(ability)
}
