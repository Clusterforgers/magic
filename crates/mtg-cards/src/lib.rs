//! Card rules data: the DSL types, their loader and validation, support records, and the assembly
//! of a card definition from an imported record and its rules.
//!
//! Design record: `docs/cards-dsl.md`. A card's printed side comes from the imported record; the
//! files in `cards/` hold only rules, keyed by oracle id.

pub mod ability;
pub mod alt_riders;
pub mod assemble;
pub mod at_once;
pub mod binds;
pub mod builtin;
pub mod card;
pub mod causes;
pub mod ce6_rulebreaker;
mod ce6_token_names;
pub mod companion;
pub mod compile;
pub mod cores;
pub mod cost;
pub mod coverage;
pub mod deck;
pub mod definition;
pub mod did;
pub mod dk1c5_rooms;
pub mod draft;
pub mod effect;
pub mod frame_words;
pub mod generated;
pub(crate) mod identity;
pub mod keyword;
pub mod keyword_words;
mod library_moves;
pub mod load;
pub mod macros;
pub mod mana;
pub mod mana_trigger;
pub mod modify;
pub mod named;
pub mod pretty;
pub mod printed_lines;
pub mod proposal;
pub mod r1136j_own_zone;
pub mod r301_filter_x;
pub mod r406_actions;
pub mod r4702_names;
pub mod r4707_first_sets;
pub mod r4708_actions;
pub mod r4711_noted;
pub mod r5514_players;
pub mod r5516_learn;
pub mod read;
pub mod read_backs;
pub mod reference;
pub mod refs;
pub mod rmt7_kinds;
mod rul5_tokens_together;
pub mod same_words;
mod seek;
pub mod spend;
#[cfg(test)]
#[path = "../../mtg-testkit/src/stopwatch.rs"]
mod stopwatch;
pub mod support;
pub mod trigger;
pub mod validate;
pub mod value;
pub mod vanilla;
pub mod w11d_dungeon;
pub mod wording;

pub use assemble::{Assembled, assemble, assemble_by_hand};
pub use definition::{AbilityDef, CardDefinition, CardIdentity, ManaAbility, ManualClause, Shown};
pub use draft::{Draft, DraftRules, ReadState};
pub use identity::{has_activated_ability, pairing_keywords};
pub use support::{Caps, PrintedCard, PrintedFace};
