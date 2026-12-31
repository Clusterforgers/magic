//! Deterministic rules engine (no IO).
//!
//! A game is a pure fold of [`Event`]s over a [`GameSetup`]. [`Engine`] runs the game until a
//! player must decide, publishes that [`Decision`] with every legal option, and validates the
//! [`Answer`]; illegal answers never change state. Characteristics are always derived through
//! [`characteristics`], never stored.

mod activation_kind;
mod announce;
mod answers;
mod any_mana;
mod attach;
mod attack_tax;
mod batch_ids;
pub mod battle;
pub mod block_tax;
pub mod boss_sheet;
mod by_id;
mod c10_xp_copy_ends;
mod c11a_less;
mod c7_untap;
mod cant_named;
mod card_facts;
mod cast;
mod circled;
mod cle_resolution_riders;
mod combat_quirks;
mod commanders;
pub mod cost_colors;
mod costly_mana;
mod damage;
pub mod draw_answers;
#[cfg(test)]
mod e14a_spend_facts;
mod encoded;
mod exile_return;
mod face_down;
mod faces;
pub mod fall;
#[cfg(test)]
mod fixtures;
mod flow;
mod free_activation;
#[cfg(test)]
mod help_tests;
mod l292_haunt;
mod land_types;
mod last_seen;
pub mod later_arrivals;
mod layers;
mod legal_declaration;
#[cfg(test)]
mod legal_declaration_tests;
mod legend;
mod mana_ability;
mod mana_bonus;
mod mana_cost;
mod mana_kinds;
#[cfg(test)]
mod mana_lands_first_tests;
#[cfg(test)]
mod mana_lasts_tests;
mod mana_picks;
mod mana_plain;
#[cfg(test)]
mod mana_plain_tests;
mod mana_plan;
mod mana_repeat;
#[cfg(test)]
mod mana_repeat_tests;
mod mana_replace;
#[cfg(test)]
mod mana_scale_tests;
mod mana_snow;
#[cfg(test)]
mod mana_snow_tests;
mod mana_sole;
#[cfg(test)]
mod mana_sources_tests;
mod mana_takes;
pub mod mana_tally;
mod mp1_given_costs;
mod mp1_ways_anywhere;
mod mp3_entering_counters;
mod mp5_two_costs;
mod mp6_turn_up;
mod mulligan;
mod parts;
mod permit_costs;
#[cfg(test)]
mod pf23_hand_mana_tests;
mod play_on;
mod prepared;
mod preview;
mod price;
mod r303b_blocked_by;
mod r303b_haste_at;
mod r372_suspend;
mod r377_skips;
mod r379_since;
mod r401_riders;
mod r404_commander_color;
mod r4701_boast;
mod r4707_pay_costs;
mod r513_copy_ends;
mod r5512_until_cast;
mod r5523_sentinels;
mod r6013_winds;
mod r60310_granter;
mod r6104_activation_facts;
mod r6401_history;
mod r6500_caps;
mod r6500_devoured;
pub mod r6700_flips;
mod replace_dry;
mod rmt3_skips;
mod saga;
mod sba;
mod shared_objects;
mod sneak;
mod soulbond;
mod spell_keywords;
mod spend_rider;
#[cfg(test)]
mod spend_tests;
mod steps;
#[cfg(test)]
#[path = "../../mtg-testkit/src/stopwatch.rs"]
mod stopwatch;
mod stun;
mod teams;
pub mod tm1d_consult;
mod unplayable;
mod w10a_attack_limits_at;
mod w11a_exert;
mod w14c_block_capacity;
mod w7b_rad;
mod w8a_declaration_limits;
mod ways;
mod why;
mod wording;
#[cfg(test)]
mod zone_abilities;

pub mod abilities;
pub mod ability_reader;
mod c9_emerge_ways;
pub mod caps;
mod ce6_as_own;
mod ce6_linked;
pub mod ce7_spend_wishes;
pub mod ce7_titles;
mod ce8_own_flash;
pub mod characteristics;
mod checked;
pub mod choose;
mod citys_blessing;
pub mod combat;
pub mod companions;
pub mod conjure;
mod control_watch;
pub mod copies;
pub mod counters;
pub mod day_night;
pub mod decision;
pub mod dk1c5_rooms;
pub(crate) mod e15g_paid;
pub mod effects;
pub mod engine;
pub mod error;
pub mod events;
pub mod fold;
pub mod forecast;
pub mod format;
pub mod gives;
pub mod go_back;
pub mod hash;
pub mod help;
pub mod keywords;
mod l294_damage;
pub mod library;
pub mod loops;
pub mod loyalty;
pub mod mana;
pub mod mana_undo;
pub mod manual;
mod manual_control;
mod manual_effects;
mod manual_faces;
pub mod manual_grant;
mod manual_library;
mod manual_roll;
mod manual_show;
pub mod manual_tokens;
pub mod memory;
pub mod merged;
pub mod modifiers;
pub mod monarch;
pub mod object;
pub mod opening_lands;
pub mod p170a_sectors;
pub mod p170b_contraptions;
mod party;
mod party_attacks;
pub mod phases;
pub mod phasing;
pub mod pile_goals;
pub mod player;
pub mod player_control;
pub mod priority;
pub mod prohibit;
mod r110_foretell;
mod r110_sacrifice_tax;
mod r111_history;
pub mod r111_spend_as;
mod r112_next_spend;
pub(crate) mod r112_not_generic;
pub mod r112_x_colors;
mod r114_enlist;
mod r114_pay_to_do;
pub(crate) mod r114_sole_target;
mod r115_cost_choice;
mod r2013_names;
mod r281_kicked_spend;
mod r281_mana_at_priority;
pub mod r286_joins;
mod r300c_activation_spent;
mod r301_offering;
#[cfg(test)]
mod r301b_spend_facts;
mod r304b_lost_priority;
mod r371_token_loyalty;
mod r400_attack_follow;
mod r400_no_mana;
mod r4705_spend_from;
pub mod r509_piles;
mod r5500_tax_life;
mod r5502_attack_with_one;
mod r5502_blocked_by_one;
mod r5516_damage;
mod r5522_history;
mod r6001_blocked_by_many;
pub mod r6008_face_down;
mod r6018_plot_less;
mod r6100_history;
mod r6703_ignore;
pub mod r706_dice;
pub mod r707_spells;
mod redeal;
pub mod replace;
mod replace_results;
pub mod resolve;
mod restart;
pub mod retargeted;
mod ring;
pub mod rivalry;
mod rmt4_untap_limit;
#[cfg(test)]
mod rmt6_pieces_tests;
mod rmt6_storied;
mod rmt8_turns;
pub mod rng;
mod rule_flips;
#[cfg(test)]
mod rule_options;
pub mod rules;
mod same_name;
pub mod satchel;
#[cfg(test)]
mod sba_rule_tests;
pub mod schemes;
pub mod setup;
pub mod sight;
pub mod smart_stops;
pub mod snapshot;
pub mod speed;
pub mod spend;
pub mod spirits;
pub mod spotlight;
pub mod spotlight_aim;
pub mod stack;
pub mod stack_forecast;
mod stale;
pub mod standing;
pub mod state;
pub mod take_back;
pub mod text_change;
pub mod tokens;
pub mod triggers;
pub mod turn;
mod turn_log;
#[cfg(test)]
mod turn_log_tests;
mod turn_summary;
pub mod un33_attractions;
pub mod un34_stickers;
pub mod w11d_dungeon;
pub mod w15a_initiative;
pub mod w17b_statics;
pub mod w6b_emblems;
pub mod zones;

mod ce8_dealt;
mod ce8_graves;
pub mod r109_combat_damage;
mod r110_after_first_combat;
mod r110_cost_taps;
mod r111_lent;
mod r111_plot_top;
mod r111_triggering;
mod r111_way_riders;
mod r112_spells_gain;
mod r112_untap_type;
mod r1136j_zones;
mod r702185_warped;
mod rul5_world;
#[cfg(test)]
mod w9c_saturation;

pub use announce::{AnnouncedStep, Announcement, Announcing, StepChoice};
pub use caps::caps;
pub use characteristics::{Characteristics, characteristics};
pub use day_night::DayNight;
pub use decision::{Answer, Decision, DecisionKind, FaceOption};
pub use engine::anyway::LeftOut;
pub use engine::reading::Reading;
pub use engine::{Checkpoint, Engine, replay};
pub use error::{EngineError, PreviewError};
pub use events::Event;
pub use faces::KeptReadings;
pub use fold::apply_event;
pub use mana_ability::mana_ways;
pub use play_on::deal_on;
pub use r281_mana_at_priority::{mana_announced, payment_mana, r281_at_priority};
pub use setup::{GameSetup, PlayerSetup, PresetPermanent, Start};
pub use snapshot::{Snapshot, snapshot};
pub use state::{GameResult, GameState};
#[cfg(test)]
mod r376_nearest_tests;
