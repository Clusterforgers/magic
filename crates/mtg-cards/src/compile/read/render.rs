//! The renderer: rules data back to the oracle wording the readers read, so a reading can be
//! checked against the text it came from. An effect is a sentence of its own, or the effects of one
//! player in a row are one compound sentence; the readers take ", then" between two steps as the
//! same sequence.

mod af_steps;
mod all_graveyards;
mod and_lists;
pub(super) mod asked;
mod becomes_subtype;
mod bound;
mod c10_dice_per_player;
mod c10_uc;
mod c6_blk_aura;
mod c7_untap;
mod ce29_charm;
mod chance;
mod clread11_steps;
mod compared_to_chosen;
mod control;
mod created;
mod damage_by;
mod delayed;
mod divided;
mod dk1c5_either;
mod each_target;
mod either;
mod exiled_cast;
mod exiled_until;
mod flicker_targets;
mod free_casts;
pub(super) mod from_graveyard;
mod g10d_colors;
mod g11b_redirect;
mod g11b_unpreventable;
mod g8e_prevent;
mod gn1ct_groups;
mod graveyards;
mod group_becomes;
mod hand_returns;
mod has_counter;
mod have;
pub(super) mod if_texts;
mod instead;
mod l294_turn_window;
mod library_steps;
mod loyalty;
mod may_flicker;
mod may_have;
mod multi;
mod opponent_picks;
mod optional_return;
pub(super) mod oracle_only;
use crate::seek::Seek as _;
pub(super) use oracle_only::clread10_until_add;
pub(super) use oracle_only::r5522_read_whole;
pub(super) use oracle_only::r5523_read_whole;
pub(super) use oracle_only::{
    r6001_pair_read, r6001_pair_texts, r6001_read_whole, r6104_read_whole, r6403_read_whole,
    r6404_read_whole,
};
pub(super) use oracle_only::{r6105_pair_read, r6105_pair_texts, r6105_read_whole};
mod otherwise;
mod player_events;
mod populated;
mod put_onto;
mod r11w_batch;
mod r11w_leaves;
mod r11w_returned_as;
mod r4710_steps;
mod r7d;
mod r9w_dread;
mod r9w_manifest;
mod r9w_shields;
mod revealed;
mod rmt2_countered;
mod rmt2_divided_shield;
mod rmt2_held_down;
mod rmt2_more;
mod shuffled_in;
mod stolen;
mod switched;
mod target_counts;
mod tc34_control;
mod those;
mod together;
mod token_attach;
mod twins;
mod two_targets;
mod untapped;
mod w11c_clash;
mod w15c_clash;
mod w20c_counter;
mod w20c_owners;
mod w20c_taken;
mod w22_moves;
mod w22_shields;
mod w2b_you_and;
mod w2d_villainous;
mod w6e_control;
mod w9b_clash;
pub(super) use r7d::WHILE_TAPPED;

mod dk1d_gift_target;
mod r280_steps;
mod r287_words;
mod r301_phasing;
mod r307c_words;
mod r5501_attack_at;
mod r5501_base_equal;
mod r5502_next_combat;
mod rmt3_enters;
mod rmt3_skips;

use super::activations;
use super::amounts::{cards_text, count_word, counted_parts, points_text, stat_name};
use super::as_long_as;
use super::attackers;
use super::becomes;
use super::cast;
use super::changes;
use super::choices;
use super::clbeside_one_move::Moves;
use super::conditional;
use super::copies;
use super::copy_spells;
use super::costs;
use super::counters;
use super::create;
use super::defining;
use super::draws;
use super::effects::{dead_card, other_dead_card, returns_itself};
use super::event_wordings;
use super::exiled_kind;
use super::flicker;
use super::group_copies;
use super::group_pump;
use super::instead_pairs;
use super::joined;
use super::kicked_copies;
use super::lands;
use super::library;
use super::manifest;
use super::mass_moves;
use super::payments;
use super::prevention;
use super::pronouns;
use super::random_moves;
use super::reveal;
use super::selectors::{Form, phrase_text, spec_text};
use super::spend;
use super::spent;
use super::statics;
use super::subtypes::plural_subtype;
use super::token_binds::TOKENS;
use super::triggers::{
    article, condition_text, itself_acts, leaves_itself, pattern_text, targeted_itself,
};
use super::where_x;
use crate::ability::{Ability, Activators, Limit, Timing};
use crate::compile::classify;
use crate::compile::read::distinct::Distinct as _;
use crate::cost::{Cost, CostItem};
use crate::effect::{Destination, Effect, Mode, NewTargets, Order, Place, Produce, TokenRef};
use crate::modify::{Duration, Modification};
use crate::refs::{Bounds, Pred, Ref, Selector, TargetSet, TargetSpec, Targetable, ZoneKind};
use crate::spend::{ManaLasts, SpendOn};
use crate::trigger::TriggerPattern;
use crate::value::{Amount, Condition, CounterKind, StatKind};
use g11b_unpreventable::is as unpreventable;

/// "draws a card for each card in your hand" is also "draws X cards, where X is the number of cards in your hand".
fn where_x_draws(texts: &[String]) -> Vec<String> {
    texts
        .iter()
        .filter(|text| text.contains(" a card for each card in "))
        .map(|text| {
            text.swap_once(
                " a card for each card in ",
                " X cards, where X is the number of cards in ",
            )
        })
        .collect()
}

/// "it can't be regenerated" for one object (one target, the card, what it is attached to), else "they can't be
/// regenerated".
fn wf26_unregenerated(single: bool, what: &Ref) -> String {
    let pronoun = if single || matches!(what, Ref::This | Ref::Attached) {
        "it"
    } else {
        "they"
    };
    format!("{pronoun} can't be regenerated")
}

/// "It can't be regenerated." after the destruction of one object is also "That creature can't be regenerated.".
fn regeneration_wordings(texts: &[String]) -> Vec<String> {
    texts
        .iter()
        .filter(|text| text.contains(". It can't be regenerated"))
        .map(|text| {
            text.swap_once(
                ". It can't be regenerated",
                ". That creature can't be regenerated",
            )
        })
        .collect()
}

/// The oracle wording of an ability the readers produce, in the first way its effects can be
/// written (see [`variants`]); `None` for any other ability.
pub fn ability(ability: &Ability) -> Option<String> {
    variants(ability).into_iter().next()
}

/// "mill two cards, then incubate X": an incubate after a step of the same sentence, joined by ", then".
fn w7c_then_incubate(texts: &[String]) -> Vec<String> {
    texts
        .iter()
        .filter(|text| text.contains(". Incubate "))
        .map(|text| text.swap_once(". Incubate ", ", then incubate "))
        .collect()
}

/// Every wording of an ability the readers produce. The effects of one player in a row are one
/// sentence ("you draw a card and gain 3 life") or several ("draw a card. You gain 3 life"), and
/// the data does not say which a card used, so each way is written. Empty for any other ability.
pub fn variants(ability: &Ability) -> Vec<String> {
    super::written_memo::plain(ability, || variants_anew(ability))
}

/// [`variants`] without the table of abilities written already.
fn variants_anew(ability: &Ability) -> Vec<String> {
    if let Some(texts) = super::ce6_doubling::ce6_texts(ability, variants) {
        return texts;
    }
    if let Some(plain) = from_graveyard::without_is_there(ability) {
        let mut texts = variants(&plain);
        texts.retain(|text| text.contains("is in your graveyard, "));
        if !texts.is_empty() {
            return texts;
        }
    }
    // A permission with riders is worded only as the permission without them and its riders.
    if let Some(texts) = super::r401_riders::r401_rider_texts(ability, variants) {
        return texts;
    }
    if let Some(texts) = super::r408_pact::r408_pact_variants(ability, variants) {
        return texts;
    }
    if let Some(texts) = super::fm4_those::fm4_bound_texts(ability, variants)
        && !texts.is_empty()
    {
        return texts;
    }
    if let Ability::Activated {
        limit: Some(Limit::PowerUp),
        ..
    } = ability
    {
        return super::r5515_power_up::r5515_power_up_texts(ability, variants);
    }
    if let Ability::Rule {
        rule: crate::modify::GameRule::PowerUpAgain(_),
        ..
    } = ability
    {
        return super::r5515_power_up::r5515_power_up_again_texts(ability);
    }
    let mut texts = plain_variants(ability);
    super::r371_copy_except::r371_not_legendary_too(&mut texts);
    super::r371_copy_except::r371_that_creature_dies(ability, &mut texts);
    super::r5505_convert::r5505_convert_wordings(ability, &mut texts);
    super::their_top::possessive_wordings(&mut texts);
    super::r117_04_x_target::r117_04_sized_wordings(ability, variants, &mut texts);
    super::lx1a_exiles::lx1a_wordings(ability, &mut texts);
    super::fix23_dice::die_named_by_faces(&mut texts);
    super::t20e_payments::t20e_article_wordings(&mut texts);
    super::t20e_payments::t20e_size_and_type_wordings(&mut texts);
    super::t20e_payments::t20e_may_have_wordings(&mut texts);
    super::t20e_payments::t20e_enters_with_wordings(&mut texts);
    super::t20e_payments::t20e_while_in_graveyard_wordings(&mut texts);
    super::fm2_draw_up_to::fm2_wordings(&mut texts);
    texts
}

/// [`variants`] before the wordings every copy exception has twice.
fn plain_variants(ability: &Ability) -> Vec<String> {
    // A spell's "other" after a creation spares the tokens it created: the twin with `Other` words it, and a spell
    // whose `Other` means the spell itself has no wording.
    if let Some(twin) = super::created_other::created_other_twin(ability) {
        return unchecked_variants(&twin);
    }
    if super::created_other::other_after_creation(ability) {
        return Vec::new();
    }
    unchecked_variants(ability)
}

/// [`plain_variants`] without the check of "other" after a creation.
#[allow(clippy::too_many_lines)]
fn unchecked_variants(ability: &Ability) -> Vec<String> {
    if let Some(texts) = super::r402_copy_riders::r402_rider_variants(ability, variants) {
        return texts;
    }
    if let Some(texts) = super::r372_suspend::r372_variants(ability, variants) {
        return texts;
    }
    if let Some(texts) = super::l31d_x_color::l31d_x_color_variants(ability, variants) {
        return texts;
    }
    if let Some(texts) = super::l31d_x_color::r405_chosen_only_variants(ability, variants) {
        return texts;
    }
    if let Some(texts) = super::l31d_any_number::l31d_any_number_variants(ability, variants) {
        return texts;
    }
    // An investigation is worded as the Clue tokens it makes.
    if let Some(unlogged) = super::l31a_performed::l31a_unlogged(ability) {
        return variants(&unlogged);
    }
    if let Some(texts) = super::dk27_animate::dk27_animate_variants(ability) {
        return texts;
    }
    let mut r376 = Vec::new();
    super::r376_nearest::r376_nearest_wordings(ability, &mut r376);
    if !r376.is_empty() {
        return r376;
    }
    if let Some(texts) = super::wf25_writers::wf25_whole(ability) {
        return texts;
    }
    if let Some(texts) = super::r303b_writers::r303b_whole(ability) {
        return texts;
    }
    if !super::r5514_pieces::r5514_is_energy_sized(ability)
        && let Some(texts) = super::w20b_reflexive::w20b_variants(ability, variants)
    {
        return texts;
    }
    if let Some(texts) = super::fix16_kicked::fix16_kicked_variants(ability, variants) {
        return texts;
    }
    if let Some(texts) = super::fix16_kicked::fix16_each_target_variants(ability, variants) {
        return texts;
    }
    if let Some(texts) = super::c11a_ability_less::c11a_variants(ability) {
        return texts;
    }
    if let Some(texts) = super::w9d_exert::w9d_variants(ability) {
        return texts;
    }
    if let Some(texts) = super::r6f_flash_sacrifice::r6f_variants(ability) {
        return texts;
    }
    if let Some(texts) = c10_dice_per_player::c10_dice_variants(ability) {
        return texts;
    }
    let mut texts = ability_texts(ability);
    let kinds = super::rmt0_kinds::rmt0_kinds_before(&texts);
    texts.extend(kinds);
    let singulars: Vec<String> = texts.iter().flat_map(|text| spend::more(text)).collect();
    texts.extend(singulars);
    let t15d: Vec<String> = texts
        .iter()
        .flat_map(|text| super::t15d_spend::t15d_forms(text))
        .collect();
    texts.extend(t15d);
    texts = texts.into_iter().flat_map(cast::impulse_wordings).collect();
    let controller = create::other_wordings(&texts);
    texts.extend(controller);
    let named = copies::pronoun_wordings(&texts);
    texts.extend(named);
    let attacking = copies::attacking_wordings(&texts);
    texts.extend(attacking);
    let searches = library::other_wordings(&texts);
    texts.extend(searches);
    let rest = super::e17b_exile_until::other_wordings(&texts);
    texts.extend(rest);
    let replaced = instead_pairs::other_wordings(&texts);
    texts.extend(replaced);
    let hosts = w6e_control::w6e_wordings(&texts);
    texts.extend(hosts);
    let they = super::w7b_player_counters::w7b_they_wordings(&texts);
    texts.extend(they);
    let counted = where_x_draws(&texts);
    texts.extend(counted);
    let looked = super::w20a_look_pick::w20a_wordings(&texts);
    texts.extend(looked);
    let hand_first = super::w15c_clash::w15c_hand_first(&texts);
    texts.extend(hand_first);
    let incubated = w7c_then_incubate(&texts);
    texts.extend(incubated);
    let regenerating = regeneration_wordings(&texts);
    texts.extend(regenerating);
    let kept_down = super::r5c_order::r5c_held_wordings(&texts);
    texts.extend(kept_down);
    // A card may count the casts of "a commander" for those of "your commander" (Jirina Kudro).
    let commanders: Vec<String> = texts
        .iter()
        .filter(|text| text.contains("you've cast your commander from"))
        .map(|text| {
            text.swap_all(
                "you've cast your commander from",
                "you've cast a commander from",
            )
        })
        .collect();
    texts.extend(commanders);
    // A card may say the permanent "entered the battlefield" this turn for "entered" (Octomancer).
    let entered: Vec<String> = texts
        .iter()
        .filter(|text| text.contains(" that entered this turn"))
        .map(|text| {
            text.swap_all(
                " that entered this turn",
                " that entered the battlefield this turn",
            )
        })
        .collect();
    texts.extend(entered);
    // A card may call the token of a copy "the token" for "it" in its exceptions (Helm of the Host).
    let tokens: Vec<String> = texts
        .iter()
        .filter(|text| text.contains("except it isn't legendary"))
        .map(|text| {
            text.swap_all(
                "except it isn't legendary",
                "except the token isn't legendary",
            )
        })
        .collect();
    texts.extend(tokens);
    // A card that becomes a target may call itself "it" in the counters it puts on itself (Seedglaive Mentor).
    if matches!(ability, Ability::Triggered { when, .. } if targeted_itself(when)) {
        let pronouns: Vec<String> = texts
            .iter()
            .filter(|text| text.ends_with(" counter on ~.") || text.ends_with(" counters on ~."))
            .map(|text| text.swap_once(" on ~.", " on it."))
            .collect();
        texts.extend(pronouns);
    }
    // After an intervening "if" about the card, the card is "it" ("if ~ isn't a creature, put a charge counter on it").
    if matches!(ability, Ability::Triggered { intervening_if: Some(held), .. }
        if super::as_long_as::subject_of(held) == Some(Ref::This))
    {
        let pronouns: Vec<String> = texts
            .iter()
            .filter_map(|text| {
                let at = text.place_of(", if ~ ")? + 2;
                let after = text[at..].place_of(", ")? + at;
                let tail = text[after..].swap_once(" on ~", " on it");
                (tail != text[after..]).then(|| format!("{}{tail}", &text[..after]))
            })
            .collect();
        texts.extend(pronouns);
    }
    // A creature that attacks enchanted player is "it", and the player who controls it "its controller".
    if matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::AttacksPlayer { .. },
            ..
        }
    ) {
        let pronouns: Vec<String> = texts
            .iter()
            .filter(|text| text.contains("that permanent's controller"))
            .map(|text| text.swap_all("that permanent's controller", "its controller"))
            .collect();
        texts.extend(pronouns);
    }
    let attacker = super::c10_pa_attacks::c10_pa_wordings(ability, &texts);
    texts.extend(attacker);
    // The player attacked is "that player" in a trigger on an attack at the monarch.
    if matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::AttacksPlayer {
                at: Ref::Monarch,
                ..
            },
            ..
        }
    ) {
        let pronouns: Vec<String> = texts
            .iter()
            .filter(|text| text.contains("the monarch controls"))
            .map(|text| text.swap_all("the monarch controls", "that player controls"))
            .collect();
        texts.extend(pronouns);
    }
    // The creature that attacks a player is "it" or "that creature" (M'Baku).
    if matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::AttacksPlayer { .. },
            ..
        }
    ) {
        let named: Vec<String> = texts
            .iter()
            .filter(|text| text.contains(", it gets ") || text.contains(", it gains "))
            .map(|text| {
                text.swap_all(", it gets ", ", that creature gets ")
                    .swap_all(", it gains ", ", that creature gains ")
            })
            .collect();
        texts.extend(named);
    }
    // A card may open with "When" for the damage its commander deals (Archivist of Gondor).
    if matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::DealsDamage { source, .. },
            ..
        } if source.0.contains(&Pred::Commander) && source.0.contains(&Pred::OwnedBy(Ref::You))
    ) {
        let once: Vec<String> = texts
            .iter()
            .filter_map(|text| text.strip_prefix("Whenever your commander "))
            .map(|rest| format!("When your commander {rest}"))
            .collect();
        texts.extend(once);
    }
    texts.extend(attackers::named_draws(ability, &texts));
    texts.extend(counters::pronouns_after_none(ability, &texts));
    // The counters counted by "for each" may be those "on it" for the card.
    let pronouns: Vec<String> = texts
        .iter()
        .filter_map(|text| {
            let (head, tail) = text.split_at(text.place_of("for each ")?);
            tail.contains(" counter on ~").then(|| {
                format!(
                    "{head}{}",
                    tail.swap_once(" counter on ~", " counter on it")
                )
            })
        })
        .collect();
    texts.extend(pronouns);
    // An activated ability that opens with damage may say "It deals" for the source (Walking Ballista).
    if matches!(ability, Ability::Activated { .. }) {
        let pronouns: Vec<String> = texts
            .iter()
            .filter(|text| text.contains(": ~ deals "))
            .map(|text| text.swap_once(": ~ deals ", ": It deals "))
            .collect();
        texts.extend(pronouns);
    }
    // A trigger about the card itself entering, attacking or dying may say "it deals" for the card (Skysovereign).
    if matches!(ability, Ability::Triggered { when, .. } if itself_acts(when) || leaves_itself(when))
    {
        let pronouns: Vec<String> = texts
            .iter()
            .filter(|text| text.contains(", ~ deals "))
            .flat_map(|text| {
                // A person on the card is "she" or "he" (Saavik, Stoic Student).
                [", it deals ", ", she deals ", ", he deals "]
                    .map(|pronoun| text.swap_once(", ~ deals ", pronoun))
            })
            .collect();
        texts.extend(pronouns);
    }
    // A trigger about the card itself may say "it explores", "it connives" or "it endures" for the card (Seekers' Squire).
    if matches!(ability, Ability::Triggered { when, .. } if itself_acts(when)) {
        for verb in ["explores", "connives", "endures"] {
            let (named, pronoun) = (format!(", ~ {verb}"), format!(", it {verb}"));
            let pronouns: Vec<String> = texts
                .iter()
                .filter(|text| text.contains(&named))
                .map(|text| text.swap_once(&named, &pronoun))
                .collect();
            texts.extend(pronouns);
        }
        // A creature that is a person on its card (Kang, Ultron) connives as "he".
        let people: Vec<String> = texts
            .iter()
            .filter(|text| text.contains(", ~ connives"))
            .map(|text| text.swap_once(", ~ connives", ", he connives"))
            .collect();
        texts.extend(people);
    }
    pronouns::of_the_card(ability, &mut texts);
    pronouns::you_after_the_attached(ability, &mut texts);
    pronouns::they(ability, &mut texts);
    pronouns::of_the_group(ability, &mut texts);
    pronouns::that_creature_after_an_attach(ability, &mut texts);
    // A trigger about the damage equipped creature is dealt says "it deals" for that creature (Blazing Sunsteel).
    if matches!(
        ability,
        Ability::Triggered { when: when @ TriggerPattern::Batch(_), .. }
            if super::triggers::event_creature(when) == Some(Ref::Attached)
    ) {
        let pronouns: Vec<String> = texts
            .iter()
            .filter(|text| text.contains(", equipped creature deals "))
            .map(|text| text.swap_once(", equipped creature deals ", ", it deals "))
            .collect();
        texts.extend(pronouns);
    }
    // A trigger about damage the source deals may say "it deals" for the source (Questing Beast).
    if matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::DealsDamage { .. },
            ..
        }
    ) {
        let pronouns: Vec<String> = texts
            .iter()
            .filter(|text| text.contains(", ~ deals "))
            .map(|text| text.swap_once(", ~ deals ", ", it deals "))
            .collect();
        texts.extend(pronouns);
    }
    let more = draws::wordings(ability, &texts);
    texts.extend(more);
    let more = becomes::wordings(ability, &texts);
    texts.extend(more);
    let more = group_pump::wordings(ability, &texts);
    texts.extend(more);
    let more = changes::wordings(&texts);
    texts.extend(more);
    let more = joined::wordings(&texts);
    texts.extend(more);
    let more = super::r371_owner::r371_and_draw_wordings(&texts);
    texts.extend(more);
    let more = super::r117_01_joins::r117_join_wordings(ability);
    texts.extend(more);
    let more = super::r117_01_joins::r117_you_wordings(&texts);
    texts.extend(more);
    let more = super::w11a_joins::w11a_wordings(&texts);
    texts.extend(more);
    let more = super::w8b_then::w8b_then_wordings(&texts);
    texts.extend(more);
    let more = super::g10d_spell_costs::g10d_spell_cost_wordings(&texts);
    texts.extend(more);
    let more = super::leave_combat::wordings(&texts);
    texts.extend(more);
    let mut counted = where_x::wordings(ability);
    counted.extend(super::c10_pa_pay_x::c10_pa_wordings(ability));
    counted.extend(super::c10_pa_monstrous::c10_pa_wordings(ability));
    let pronouns = create::pronoun_wordings(&counted);
    texts.extend(counted);
    texts.extend(pronouns);
    let more = super::c7_untap::c7_untap_wordings(&texts);
    texts.extend(more);
    let more = super::c6_au_dead::c6_au_wordings(&texts);
    texts.extend(more);
    let more = super::c11c_had_counters::c11c_had_wordings(&texts);
    texts.extend(more);
    super::w13b_mill_rad::w13b_wordings(ability, &mut texts);
    graveyard_wordings(ability, &mut texts);
    produced_wordings(&mut texts);
    super::w15b_time::w15b_wordings(ability, &mut texts);
    super::fix32_animate::wordings(ability, &mut texts);
    super::w20b_reflexive::w20b_wordings(ability, &mut texts);
    super::r5a_wordings::r117_the_other(&mut texts);
    texts
}

/// The mana of the permanent a trigger is about, "that permanent produced" as well as "that land produced".
fn produced_wordings(texts: &mut Vec<String>) {
    let produced: Vec<String> = texts
        .iter()
        .filter(|text| text.contains("of any type that land produced"))
        .map(|text| {
            text.swap_all(
                "of any type that land produced",
                "of any type that permanent produced",
            )
        })
        .collect();
    texts.extend(produced);
}

/// Every wording the proposal checker accepts for an ability: the wordings of [`variants`], which the templates read,
/// and the wordings of the oracle text that no template reads ("you" after another player's event, "Then" opening a
/// sentence, "deals damage equal to its power").
pub fn written_variants(ability: &Ability) -> Vec<String> {
    // Judged as it is asked for, not where a writer asks for a part with the moves listed already.
    let moves = if super::written_memo::asked_from_outside() {
        super::clbeside_one_move::moves(ability)
    } else {
        Moves::None
    };
    let mut texts = match moves {
        Moves::None => super::written_memo::whole(ability, written_judged),
        Moves::Apart => return Vec::new(),
        Moves::AtOnce(listed) => {
            let mut texts = super::written_memo::whole(&listed, written_judged);
            // A card type the writers have no word for (kindred) leaves a gap, and a text with a gap is none.
            texts.retain(|text| !text.contains("  "));
            // Both forms of a long text would take more than the work a write is given.
            if texts.is_empty() {
                super::written_memo::whole(ability, written_judged)
            } else {
                texts
            }
        }
    };
    super::table_work::shown(&mut texts);
    texts
}

/// [`written_variants`] before several groups moved at once are told apart from groups moved one after another.
fn written_judged(ability: &Ability) -> Vec<String> {
    super::table_work::anew(ability, |ability| {
        if let Some(mut texts) = super::clputb_by::texts(ability, written_variants) {
            // A stored wording says for itself who puts them.
            super::nc1_wholes::nc1_add_wholes(ability, &mut texts);
            super::cle_wholes::cle_add_wholes(ability, &mut texts);
            return texts;
        }
        if let Some(texts) = super::ce6_doubling::ce6_texts(ability, written_variants) {
            return texts;
        }
        if let Some(texts) = super::rf1a_twins::texts(ability, written_variants) {
            return texts;
        }
        if let Some(texts) = super::mp1_spells::texts(ability, written_of_cards) {
            return texts;
        }
        let mut texts = written_of_cards(ability);
        super::cls3_choice_or_mode::add(ability, written_of_cards, &mut texts);
        super::cl20_that_player::add(ability, written_of_cards, &mut texts);
        super::mp1_spells::keep_cards(ability, &mut texts);
        // A writer asked for a part on its way to the whole takes every wording; what leaves the writers is judged.
        if super::written_memo::outer() {
            super::cle2_keep_if::cle2_keep(ability, written_of_cards, &mut texts);
            super::ce6_doubling::ce6_keep(ability, &mut texts);
            super::rf1a_twins::keep(ability, &mut texts);
            super::cl20_that_player::keep(ability, &mut texts);
            super::cls3_choice_or_mode::keep(ability, &mut texts);
            super::cls3_after_choice::keep(ability, written_of_cards, &mut texts);
            super::clifd_held::keep(ability, &mut texts);
        }
        texts
    })
}

/// The work of asking every writer for one ability, in wordings: about the time twenty of them take.
const ASKED: usize = 20;

/// [`written_variants`] in at most `most` work (one for each wording and [`ASKED`] for each ability written anew), and the
/// work it took; no wording when it takes more.
pub fn written_within(ability: &Ability, most: usize) -> (Vec<String>, usize) {
    let (texts, work) = super::written_memo::measured(most, ASKED, || written_variants(ability));
    (texts.unwrap_or_default(), work)
}

/// [`written_variants`] before a limit on the spell cast is told apart from one on the card.
fn written_of_cards(ability: &Ability) -> Vec<String> {
    if let Some(texts) = super::mp4_your_team::texts(ability, written_in_group) {
        return texts;
    }
    if let Some(texts) = super::each_other_player::texts(ability, written_in_group) {
        return texts;
    }
    let mut texts = written_in_group(ability);
    super::each_other_player::keep_opponents(ability, &mut texts);
    texts
}

/// [`written_variants`] before "each other player" is told apart from "each opponent".
fn written_in_group(ability: &Ability) -> Vec<String> {
    if let Some(texts) = super::fm4_those::fm4_bound_texts(ability, written_variants_checked)
        && !texts.is_empty()
    {
        return texts;
    }
    let mut texts = written_variants_checked(ability);
    super::fm4_those::fm4_keep_group(ability, &mut texts);
    texts
}

/// [`written_variants`] before "those creatures" is told apart from the group said again.
fn written_variants_checked(ability: &Ability) -> Vec<String> {
    let mut texts = written_variants_all(ability);
    super::gn1jf_riders::gn1jf_keep_riders(ability, &mut texts);
    super::fm4_discards::fm4_say_graveyard(ability, &mut texts);
    said_again(&mut texts);
    super::clread5_enters_as::clread5_keep(ability, &mut texts);
    super::clread27_returned::clread27_returned(ability, &mut texts);
    oracle_only::clread21_keep_process(ability, &mut texts);
    super::czd_joints::keep_apart(ability, &mut texts);
    texts
}

/// The wordings that only say a written one again: "that much life" for an amount said before, "put that card onto the
/// battlefield" for a card returned instead, and "they" for the player a condition named.
fn said_again(texts: &mut Vec<String>) {
    let more = [
        instead_pairs::that_much_wordings(texts),
        instead_pairs::put_instead_wordings(texts),
        super::cp2_context::cp2_they_wordings(texts),
    ]
    .concat();
    texts.add_new(more);
}

/// [`written_variants`] before the riders are checked.
#[allow(clippy::too_many_lines)]
fn written_variants_all(ability: &Ability) -> Vec<String> {
    // A choice whose chosen objects differ in a quality is worded only with that rule.
    if let Some(mut texts) = super::r4709_differ::r4709_differ_texts(ability, written_variants) {
        super::p159_wholes::p159_add_wholes(ability, &mut texts);
        super::p160w_wholes::p160w_add_wholes(ability, &mut texts);
        super::p163_wholes::p163_add_wholes(ability, &mut texts);
        super::p165_wholes::p165_add_wholes(ability, &mut texts);
        super::lc4_wholes::lc4_add_wholes(ability, &mut texts);
        super::p170_wholes::p170_add_wholes(ability, &mut texts);
        super::p166_wholes::p166_add_wholes(ability, &mut texts);
        super::p170a_wholes::p170a_add_wholes(ability, &mut texts);
        super::cx8_wholes::cx8_add_wholes(ability, &mut texts);
        super::cx8a_wholes::cx8a_add_wholes(ability, &mut texts);
        super::r123_02_wholes::r123_02_add_wholes(ability, &mut texts);
        super::un34s_wholes::un34s_add_wholes(ability, &mut texts);
        super::p158_wholes::p158_add_wholes(ability, &mut texts);
        super::p160_wholes::p160_add_wholes(ability, &mut texts);
        super::p164_wholes::p164_add_wholes(ability, &mut texts);
        super::fd1_wholes::fd1_add_wholes(ability, &mut texts);
        super::nc1_wholes::nc1_add_wholes(ability, &mut texts);
        super::p162_wholes::p162_add_wholes(ability, &mut texts);
        super::r110_02_wholes::r110_02_add_wholes(ability, &mut texts);
        return texts;
    }
    // A permission with riders is worded only as the permission without them and its riders.
    if let Some(mut texts) = super::r401_riders::r401_rider_texts(ability, written_variants) {
        oracle_only::r5523_add_whole(ability, &mut texts);
        super::r6103_wholes::r6103_add_wholes(ability, &mut texts);
        super::r6400_wholes::r6400_add_wholes(ability, &mut texts);
        super::r119_01_wholes::r119_01_add_wholes(ability, &mut texts);
        super::r120_01_wholes::r120_01_add_wholes(ability, &mut texts);
        super::r121_01_wholes::r121_01_add_wholes(ability, &mut texts);
        super::r122_01_wholes::r122_01_add_wholes(ability, &mut texts);
        super::r123_01_wholes::r123_01_add_wholes(ability, &mut texts);
        return texts;
    }
    // An investigation is worded as the Clue tokens it makes.
    if let Some(unlogged) = super::l31a_performed::l31a_unlogged(ability) {
        return written_variants(&unlogged);
    }
    // A keyword given twice is not worded as one list, only as a quoted "Cascade, cascade.".
    if matches!(ability, Ability::Static { mods, .. } if statics::repeated_keyword(mods)) {
        let mut texts = Vec::new();
        super::r5510_own_cost::r5510_wordings_twice(ability, written_variants, &mut texts);
        return texts;
    }
    let texts = super::written_memo::written(ability, |ability| {
        super::table_work::anew(ability, ep23_written_anew)
    });
    let mut texts = super::written_memo::or_last_resort(ability, texts, written_variants);
    if super::written_memo::outgrown(texts.len()) {
        return Vec::new();
    }
    super::wf27_writers::wf27_last_wordings(ability, &mut texts);
    super::r285_writers::r285_wordings(ability, &mut texts);
    super::gf1_dealt::gf1_wordings(ability, written_variants, &mut texts);
    super::r116_05_mana::r116_chosen_color_wordings(ability, &mut texts);
    super::r406_actions::r406_wordings(ability, &mut texts);
    super::r4708_actions::r4708_wordings(ability, &mut texts);
    super::r5507_prevent::r5507_wordings(ability, &mut texts);
    super::r5507_dice::r5507_wordings(ability, written_variants, &mut texts);
    super::r5504_look::r5504_wordings(ability, &mut texts);
    super::r5517_wholes::r5517_wordings(ability, &mut texts);
    super::r6008_wholes::r6008_wordings(ability, &mut texts);
    super::r6102_wholes::r6102_wordings(ability, &mut texts);
    super::r6502_wholes::r6502_wordings(ability, &mut texts);
    super::clread5_enters_as::clread5_wordings(ability, written_variants, &mut texts);
    super::r5519_wholes::r5519_whole_texts(ability, &mut texts);
    super::r6003_wholes::r6003_whole_texts(ability, &mut texts);
    super::r5516_actions::r5516_wordings(ability, &mut texts);
    super::r5516_reflexive::r5516_reflexive_wordings(ability, written_variants, &mut texts);
    super::r5514_pieces::r5514_wordings(ability, &mut texts);
    super::r4708_reveal::r4708_reveal_wordings(ability, &mut texts);
    super::r303c_writers::r303c_wordings(ability, written_variants, &mut texts);
    super::r303_forms::r303_wordings(ability, &mut texts);
    super::r302c_writers::r302c_wordings(ability, &mut texts);
    super::r305b_writers::r305b_wordings(ability, &mut texts);
    super::l290_writers::l290_wordings(ability, written_variants, &mut texts);
    super::r304b_writers::r304b_wordings(ability, written_variants, &mut texts);
    super::r116_02_writers::r116_02_wordings(ability, written_variants, &mut texts);
    super::r116_06_while::r116_06_while_wordings(ability, written_variants, &mut texts);
    super::r117_04_affected::r117_04_affected_wordings(ability, written_variants, &mut texts);
    super::r117_04_x_target::r117_04_sized_wordings(ability, written_variants, &mut texts);
    super::r117_04_creature::r117_04_creature_wordings(ability, written_variants, &mut texts);
    super::r117_04_during::r117_04_during_wordings(ability, &mut texts);
    super::r118_01_wordings::r118_01_wordings(ability, written_variants, &mut texts);
    super::r116_reminder_tokens::r116_reminder_token_wordings(
        ability,
        written_variants,
        &mut texts,
    );
    super::r300b_writers::r300b_wordings(ability, written_variants, &mut texts);
    super::r300c_writers::r300c_wordings(ability, written_variants, &mut texts);
    super::l31b_any_amount::l31b_wordings(ability, written_variants, &mut texts);
    super::l31b_any_amount::l31b_each_paid(ability, written_variants, &mut texts);
    super::l31a_events::l31a_wordings(ability, &mut texts);
    super::r374_counts::r374_wordings(ability, written_variants, &mut texts);
    super::r301b_writers::r301b_wordings(ability, written_variants, &mut texts);
    super::r301b_writers::r301b_flip_wordings(&mut texts);
    super::us38_quotes::us38_nested_wordings(&mut texts);
    let prepared = super::prepare::r405_it_becomes(&texts);
    texts.extend(prepared);
    super::r371_copy_except::r371_that_creature_dies(ability, &mut texts);
    super::r403_hooks::r403_wordings(ability, written_variants, &mut texts);
    super::r4711_drafted::r4711_wordings(ability, written_variants, &mut texts);
    super::r5510_own_cost::r5510_wordings(ability, written_variants, &mut texts);
    super::gn1ct_grants::gn1ct_grant_wordings(ability, written_variants, &mut texts);
    super::gn1ct_grants::gn1ct_joined_wordings(ability, written_variants, &mut texts);
    super::gn1ct_grants::gn1ct_dies_return_wordings(ability, &mut texts);
    super::gn1ct_instead::gn1ct_instead_wordings(ability, written_variants, &mut texts);
    super::gn1ct_own_cost::gn1ct_own_cost_wordings(ability, written_variants, &mut texts);
    super::gn1ct_evasion::gn1ct_evasion_wordings(ability, written_variants, &mut texts);
    super::gn1ct_gains_of::gn1ct_gains_of_wordings(ability, &mut texts);
    super::gn1ct_grants::gn1ct_same_name_wordings(ability, written_variants, &mut texts);
    super::gn1ct_bite::gn1ct_bite_wordings(ability, written_variants, &mut texts);
    super::gn1ct_grants::gn1ct_equipment_wordings(ability, &mut texts);
    super::gn1ct_grants::gn1ct_commander_wordings(&mut texts);
    if super::written_memo::outgrown(texts.len()) {
        return Vec::new();
    }
    super::r5510_wholes::r5510_add_wholes(ability, &mut texts);
    super::r6018_wholes::r6018_add_wholes(ability, &mut texts);
    super::r6100_wholes::r6100_add_wholes(ability, &mut texts);
    super::r6401_wholes::r6401_add_wholes(ability, &mut texts);
    super::r6701_wholes::r6701_add_wholes(ability, &mut texts);
    super::r6500_wholes::r6500_add_wholes(ability, &mut texts);
    super::r6501_wholes::r6501_add_wholes(ability, &mut texts);
    super::r6503_wholes::r6503_add_wholes(ability, &mut texts);
    super::r6600_wholes::r6600_add_wholes(ability, &mut texts);
    super::r6601_wholes::r6601_add_wholes(ability, &mut texts);
    super::r6602_wholes::r6602_add_wholes(ability, &mut texts);
    super::r6603_wholes::r6603_add_wholes(ability, &mut texts);
    super::r6700_wholes::r6700_add_wholes(ability, &mut texts);
    super::r109_04_wholes::r109_04_add_wholes(ability, &mut texts);
    super::r110_04_wholes::r110_04_add_wholes(ability, &mut texts);
    super::r111_04_wholes::r111_04_add_wholes(ability, &mut texts);
    super::r112_04_wholes::r112_04_add_wholes(ability, &mut texts);
    super::r113_04_wholes::r113_04_add_wholes(ability, &mut texts);
    super::r114_04_wholes::r114_04_add_wholes(ability, &mut texts);
    super::r115_04_wholes::r115_04_add_wholes(ability, &mut texts);
    super::r116_04_wholes::r116_04_add_wholes(ability, &mut texts);
    super::r117_03_wholes::r117_03_add_wholes(ability, &mut texts);
    super::r118_02_wholes::r118_02_add_wholes(ability, &mut texts);
    super::r119_01_wholes::r119_01_add_wholes(ability, &mut texts);
    super::r120_01_wholes::r120_01_add_wholes(ability, &mut texts);
    super::r121_01_wholes::r121_01_add_wholes(ability, &mut texts);
    super::r122_01_wholes::r122_01_add_wholes(ability, &mut texts);
    super::r123_01_wholes::r123_01_add_wholes(ability, &mut texts);
    super::r119_02_wholes::r119_02_add_wholes(ability, &mut texts);
    super::r120_02_wholes::r120_02_add_wholes(ability, &mut texts);
    super::r121_02_wholes::r121_02_add_wholes(ability, &mut texts);
    super::r122_02_wholes::r122_02_add_wholes(ability, &mut texts);
    super::p159_wholes::p159_add_wholes(ability, &mut texts);
    super::p160w_wholes::p160w_add_wholes(ability, &mut texts);
    super::p163_wholes::p163_add_wholes(ability, &mut texts);
    super::p165_wholes::p165_add_wholes(ability, &mut texts);
    super::lc4_wholes::lc4_add_wholes(ability, &mut texts);
    super::p170_wholes::p170_add_wholes(ability, &mut texts);
    super::p166_wholes::p166_add_wholes(ability, &mut texts);
    super::p170a_wholes::p170a_add_wholes(ability, &mut texts);
    super::cx8_wholes::cx8_add_wholes(ability, &mut texts);
    super::cx8a_wholes::cx8a_add_wholes(ability, &mut texts);
    super::r123_02_wholes::r123_02_add_wholes(ability, &mut texts);
    super::un34s_wholes::un34s_add_wholes(ability, &mut texts);
    super::p158_wholes::p158_add_wholes(ability, &mut texts);
    super::p160_wholes::p160_add_wholes(ability, &mut texts);
    super::p164_wholes::p164_add_wholes(ability, &mut texts);
    super::fd1_wholes::fd1_add_wholes(ability, &mut texts);
    super::nc1_wholes::nc1_add_wholes(ability, &mut texts);
    super::p162_wholes::p162_add_wholes(ability, &mut texts);
    super::lx1_wholes::lx1_add_wholes(ability, &mut texts);
    super::lx1a_exiles::lx1a_wordings(ability, &mut texts);
    super::r116_01_wholes::r116_01_add_wholes(ability, &mut texts);
    super::r110_02_wholes::r110_02_add_wholes(ability, &mut texts);
    super::r6702_wholes::r6702_add_wholes(ability, &mut texts);
    super::r6703_wholes::r6703_add_wholes(ability, &mut texts);
    super::cle_wholes::cle_add_wholes(ability, &mut texts);
    super::r109_05_wholes::r109_05_add_wholes(ability, &mut texts);
    super::r110_01_wholes::r110_01_add_wholes(ability, &mut texts);
    super::r111_01_wholes::r111_01_add_wholes(ability, &mut texts);
    super::r112_01_wholes::r112_01_add_wholes(ability, &mut texts);
    super::r113_01_wholes::r113_01_add_wholes(ability, &mut texts);
    super::r114_01_wholes::r114_01_add_wholes(ability, &mut texts);
    super::r115_01_wholes::r115_01_add_wholes(ability, &mut texts);
    super::r114_03_wholes::r114_03_add_wholes(ability, &mut texts);
    super::r115_03_wholes::r115_03_add_wholes(ability, &mut texts);
    super::r116_03_wholes::r116_03_add_wholes(ability, &mut texts);
    super::r116_02_wholes::r116_02_add_wholes(ability, &mut texts);
    super::r117_02_wholes::r117_02_add_wholes(ability, &mut texts);
    super::r6103_wholes::r6103_add_wholes(ability, &mut texts);
    super::r6400_wholes::r6400_add_wholes(ability, &mut texts);
    super::r5510_fortified::r5510_wordings(&mut texts);
    super::r5505_convert::r5505_convert_wordings(ability, &mut texts);
    super::r5506_costs::r5506_wordings(ability, &mut texts);
    super::r5521_wholes::r5521_wordings(ability, &mut texts);
    super::r109_wholes::r109_wordings(ability, &mut texts);
    super::r110_03_wholes::r110_03_wordings(ability, &mut texts);
    super::r111_03_wholes::r111_03_wordings(ability, &mut texts);
    super::r112_02_wholes::r112_02_wordings(ability, &mut texts);
    super::r113_02_wholes::r113_02_wordings(ability, &mut texts);
    super::r114_02_wholes::r114_02_wordings(ability, &mut texts);
    super::r115_02_wholes::r115_02_wordings(ability, &mut texts);
    super::r111_02_wholes::r111_02_wordings(ability, &mut texts);
    super::r112_03_wholes::r112_03_wordings(ability, &mut texts);
    super::r113_03_wholes::r113_03_wordings(ability, &mut texts);
    super::r6007_wholes::r6007_wordings(ability, &mut texts);
    super::r5523_drafted::r5523_wordings(ability, written_variants, &mut texts);
    if super::written_memo::outgrown(texts.len()) {
        return Vec::new();
    }
    // Only a triggered animation is printed on an enchantment; an activated one, on a land, keeps its room.
    if matches!(ability, Ability::Triggered { .. }) {
        let more = becomes::still_an_enchantment(&texts);
        texts.extend(more);
    }
    super::r4704_hooks::r4704_wordings(ability, &mut texts);
    // "that spell or ability's controller" has a meaning only after a trigger about what targets the card.
    texts.retain(|text| super::w19d_suffixes::w19d_targeting_controller(ability, text));
    // "the discarded card" names what the cost of an activated ability discards (gn1js).
    texts.retain(|text| super::gn1js_objects::gn1js_paid_named(ability, text));
    // A cost change in life is written only by the wording that names the life; a wording of its mana alone drops it.
    if matches!(ability, Ability::CostModifier { life, .. } if *life > 0) {
        texts.retain(|text| text.contains(" life to ") || text.contains(" life more to "));
    }
    // Steps no writer words together are worded as the steps before the last and the last naming its target again.
    super::gn1j_compose::gn1j_wordings(ability, written_variants, &mut texts);
    if super::written_memo::outgrown(texts.len()) {
        return Vec::new();
    }
    // A source and its one target named together.
    super::gn1jg_pairs::gn1jg_wordings(ability, written_variants, &mut texts);
    // Two last steps under opposite conditions, also beside the wordings of other writers.
    super::gn1js_objects::gn1js_opposite_wordings(ability, written_variants, &mut texts);
    super::gn1js_objects::gn1js_same_wordings(ability, written_variants, &mut texts);
    super::gn1js_objects::gn1js_additional_draws(ability, &mut texts);
    super::gn1js_objects::gn1js_main_phases(&mut texts);
    super::gn1js_objects::gn1js_those_counters(&mut texts);
    // An optional first step or a payment around steps the other writers word.
    super::mp1_optional::mp1_wordings(ability, written_variants, &mut texts);
    // A trigger event no event writer words, before the steps the others word for a stand-in event.
    super::zm1_events::zm1_event_wordings(ability, written_variants, &mut texts);
    // The other wordings of a move and of the card a flicker returns.
    super::zm1_moves::zm1_move_wordings(ability, &mut texts);
    if super::written_memo::outgrown(texts.len()) {
        return Vec::new();
    }
    // Token counts the writers above word one way only (dt1).
    super::dt1_tokens::dt1_token_wordings(ability, written_variants, &mut texts);
    super::dt1_instead::dt1_instead_wordings(ability, written_variants, &mut texts);
    super::dt1_damage::dt1_recipient_wordings(ability, written_variants, &mut texts);
    super::dt1_damage::dt1_their_wordings(ability, written_variants, &mut texts);
    super::dt1_damage::dt1_times_wordings(ability, written_variants, &mut texts);
    super::dt1_damage::dt1_for_each_wordings(ability, written_variants, &mut texts);
    super::dt1_damage::dt1_target_wordings(ability, written_variants, &mut texts);
    super::dt1_damage::dt1_equal_wordings(ability, &mut texts);
    // The card's own move by a trigger in the graveyard it went to names no zone.
    super::zm1_events::zm1a_own_move_wordings(ability, &mut texts);
    // Statics that set colors, delayed triggers, shields and counters no other writer words (ef1).
    oracle_only::ef1_add(ability, written_variants, &mut texts);
    // The cards a step named, said of one card as "it" or of the controller's step as "you" (gn1js3).
    super::gn1js3_named::gn1js3_named_wordings(ability, &mut texts);
    // A Case's "To solve" and "Solved" abilities.
    super::gn1js3_cases::gn1js3_case_wordings(ability, written_variants, &mut texts);
    // Wordings of one meaning the other writers say another way (gn1cte).
    super::gn1cte_wordings::gn1cte_wordings(ability, &mut texts);
    super::gn1js3_phrases::gn1js3_phrase_wordings(ability, &mut texts);
    // A target chosen before the steps that act on it (gn1js3).
    super::gn1js3_choose::gn1js3_choose_wordings(ability, &mut texts);
    // A trigger that makes the card itself a creature or an enchantment for good (bl1).
    super::bl1_animate::bl1_animate_wordings(ability, written_variants, &mut texts);
    // A comparison of a number a condition picks, written as the condition (bl1).
    super::bl1_conditions::bl1_plain_condition_wordings(ability, written_variants, &mut texts);
    // Optional steps and payments in the forms their data keeps them, and searches of your own zones (cp1).
    super::cp1_optional::cp1_wordings(ability, written_variants, &mut texts);
    // Whether no writer above words the ability: cp7 then words it beside the writers of conditions in context.
    let unwritten = texts.is_empty();
    // Conditions inside effects in the compiler's shapes, said in context or around the steps they govern (cp2).
    super::cp2_forms::cp2_wordings(ability, written_variants, &mut texts);
    // A reflexive trigger after any step and another player's refusal before any steps (cp5).
    super::cp5_reflexive::cp5_reflexive_wordings(ability, written_variants, &mut texts);
    // A continuous effect and a static ability's condition the way the print says them (cp3).
    super::cp3_continuous::cp3_wordings(ability, written_variants, &mut texts);
    // Continuous effects and static changes in the general shapes the print gives them (cp8).
    super::cp8_wordings::cp8_wordings(ability, written_variants, &mut texts);
    // The steps inside optional steps: a choice named where a step acts on it, without its links and names (cp6).
    super::cp6_inner::cp6_wordings(ability, written_variants, &mut texts);
    // Conditional steps said where the print puts their conditions, in the words of each condition (cp7).
    super::cp7_placements::cp7_placement_wordings(ability, written_variants, unwritten, &mut texts);
    // Changes of control, targets a condition picks, changes said apart and steps on what a step did (cp10).
    super::cp10_wordings::cp10_wordings(ability, written_variants, &mut texts);
    // Steps naming what their ability bound, the trigger's object or a chosen value, said as printed (cp9).
    super::cp9_named::cp9_wordings(ability, written_variants, &mut texts);
    // The general rules of the drafts that were right but read back as other text (df1).
    super::df1_wordings::df1_wordings(ability, written_variants, &mut texts);
    super::en1_wordings::en1_wordings(ability, written_variants, &mut texts);
    // The general rules of right drafts no other writer words (clw).
    super::clw_wordings::clw_wordings(ability, written_variants, &mut texts);
    // Steps worded through a plain step that stands for them (clread11).
    super::clread11_stands_for::clread11_wordings(ability, written_variants, &mut texts);
    // Keywords of a group, said of the first and carried to the others (clread13).
    super::clread13_same_is_true::clread13_same_is_true(ability, written_variants, &mut texts);
    super::clread13_until::clread13_until(ability, written_variants, &mut texts);
    super::clread14_stands_for::clread14_wordings(ability, written_variants, &mut texts);
    // The late writers worded steps the fold of two protection options has not met yet (Angelic Intervention).
    rmt2_held_down::rmt2_protection_wordings(&mut texts);
    texts
}

/// [`written_anew`] without the wordings that leave out a block the ability's tokens enter with.
fn ep23_written_anew(ability: &Ability) -> Vec<String> {
    let mut texts = written_anew(ability);
    if texts.iter().any(|text| !text.contains(" blocking "))
        && super::ep23_three::ep23_has_block(ability)
    {
        texts.retain(|text| text.contains(" blocking "));
    }
    texts
}

/// [`written_variants`] without the table of abilities written already.
#[allow(clippy::too_many_lines)]
fn written_anew(ability: &Ability) -> Vec<String> {
    let mut texts = written_ordered(ability);
    rmt3_enters::rmt3_variants(&mut texts);
    texts.extend(crate::compile::clj2_others::variants(&texts));
    super::ep22_everywhere::ep22_variants(ability, &mut texts);
    super::ep24_rules::ep24_variants(ability, &mut texts);
    // A batch reads as its steps; the plain ability has no batch left, so this recurses once.
    if let Some(plain) = r11w_batch::flat_ability(ability) {
        texts.add_new(written_variants(&plain));
    }
    // A target with a morph ability and a skip of each opponent read as a twin's words; no twin has the shape left.
    super::l292_twins::l292_twin_wordings(ability, written_variants, &mut texts);
    texts.add_new(crate::compile::linked::return_wordings(ability));
    // "S1. If C, instead S2." for a step and its replacement (r7c); the twin has no pair left, so this recurses once.
    if let Some(joined) = super::r7c_when::r7c_instead(ability) {
        texts.add_new(written_variants(&joined));
    }
    // Protection with an exception reads as plain protection and the exception's sentence; the plain twin has no
    // exception left, so this recurses once.
    if let Some((plain, sentence)) = super::e14d_sparing::e14d_plain(ability) {
        for text in written_variants(&plain) {
            let text = format!("{}. {sentence}", text.trim_end_matches('.'));
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
    }
    // A return whose card enters with counters when of a kind reads as the plain return and the counters' sentence; the
    // plain twin has no choice left, so this recurses once.
    if let Some((plain, sentences)) = super::e17b_returned::plain(ability) {
        for text in written_variants(&plain) {
            for sentence in &sentences {
                let text = format!("{}. {sentence}", text.trim_end_matches('.'));
                if !texts.contains(&text) {
                    texts.push(text);
                }
            }
        }
    }
    // A table of one row printed inline; the twin has no table left, so this recurses once.
    if let Some(inline) = super::fix23_dice::fix23_inline_roll(ability) {
        texts.add_new(written_variants(&inline));
    }
    // Numbered bookkeeping names read as the plain ones; the twin has none left, so this recurses once.
    if let Some(plain) = super::t18_binds::t18_unnumbered(ability) {
        texts.add_new(written_variants(&plain));
    }
    // Created tokens bound by the translator's name read as the writers' name; the twin has none left, so this recurses
    // once.
    if let Some(renamed) = super::wf24_token_bind::wf24_tokens_renamed(ability) {
        texts.add_new(written_variants(&renamed));
    }
    // The card that died named by the event reads as the card in the graveyard.
    if let Some(card) = super::t18_dead::t18_dead_card(ability) {
        for text in written_variants(&card) {
            let card_text = text
                .swap_all(", return it to", ", return that card to")
                .swap_all(", return that creature to", ", return that card to");
            texts.add_new([text, card_text]);
        }
    }
    // "not (not a or not b)" in a list of conditions reads as "a" and "b".
    if let Some(flat) = super::t18_demorgan::t18_flattened(ability) {
        texts.add_new(written_variants(&flat));
    }
    super::wf27_writers::wf25_to_wf27_wordings(ability, written_variants, &mut texts);
    super::l293_events::l293_won_wordings(ability, written_variants, &mut texts);
    super::l32a_paid::l32a_times_wordings(ability, written_variants, &mut texts);
    super::l32a_paid::l32a_still_wordings(ability, written_variants, &mut texts);
    super::l32a_paid::l32a_reattack_wordings(ability, written_variants, &mut texts);
    super::l32a_paid::l32a_exchange_wordings(ability, written_variants, &mut texts);
    super::r289_writers::r289_wordings(ability, written_variants, &mut texts);
    super::r375_phase::r375_wordings(ability, written_variants, &mut texts);
    super::r404_land::r404_land_wordings(ability, written_variants, &mut texts);
    super::r404_commander::r404_commander_wordings(ability, &mut texts);
    super::r4700_writers::r4700_wordings(ability, written_variants, &mut texts);
    let more = super::t18_words::t18_wordings(&texts);
    texts.add_new(more);
    super::fix23_dice::die_named_by_faces(&mut texts);
    super::lx1a_exiles::lx1a_same_name_wordings(&mut texts);
    texts
}

/// The wordings of the ability as given, else of its selectors in the readers' order and of its plain twins.
fn written_ordered(ability: &Ability) -> Vec<String> {
    let texts = written_as_given(ability);
    if !texts.is_empty() {
        return texts;
    }
    // A selector is a conjunction: the same parts in the readers' order are the same rule.
    let mut texts: Vec<String> = Vec::new();
    for ordered in super::r5c_order::r5c_reordered(ability) {
        texts.add_new(written_as_given(&ordered));
    }
    if let Some(plain) = super::r5a_order::renamed(ability) {
        texts.add_new(written_as_given(&plain));
    }
    if let Some(ordered) = super::r5a_order::canonical(ability) {
        texts.add_new(written_as_given(&ordered));
    }
    if texts.is_empty() {
        texts = super::r6d_heads::normal(ability).map_or_else(
            || super::r6d_heads::cast_wordings(ability, written_variants),
            |normal| written_variants(&normal),
        );
    }
    // A condition held as a number is the condition (r7c); the twin has none left, so this recurses once.
    if texts.is_empty()
        && let Some(plain) = super::r7c_when::r7c_unwrapped(ability)
    {
        texts = written_variants(&plain);
    }
    texts
}

/// Every wording of an ability, its selectors in the order given.
fn written_as_given(ability: &Ability) -> Vec<String> {
    if let Some(texts) = oracle_only::r300_whole(ability) {
        return texts;
    }
    if let Some(texts) = super::e15a_max_speed::e15a_variants(ability, written_variants) {
        return texts;
    }
    // The reflexive destruction of an energy payment's target is worded with the payment (`r5514_pieces`).
    if !super::r5514_pieces::r5514_is_energy_sized(ability)
        && let Some(texts) = super::w20b_reflexive::w20b_variants(ability, written_variants)
    {
        return texts;
    }
    if let Some(texts) = super::e15g_licid::e15g_licid_texts(ability, written_variants) {
        return texts;
    }
    let mut texts = variants(ability);
    oracle_only::w4a_if::w4a_keep_endings(ability, &mut texts);
    texts.extend(where_x::equal_to_wordings(ability));
    event_wordings::add(ability, &mut texts);
    super::r7e_events::r7e_add(ability, &mut texts);
    those::add(ability, &mut texts);
    super::table_work::pass(&mut texts);
    together::add(&mut texts);
    r11w_batch::add(&mut texts);
    r11w_batch::add_players(&mut texts);
    and_lists::add(ability, &mut texts);
    twins::add(ability, &mut texts);
    super::table_work::pass(&mut texts);
    super::shortened::add(&mut texts);
    oracle_only::add(ability, &mut texts);
    super::table_work::pass(&mut texts);
    oracle_only::w4a_if::w4a_keep_endings(ability, &mut texts);
    super::cp2_forms::cp2_keep_few(&mut texts);
    done_once_kept(ability, &mut texts);
    texts.extend(super::r5b_performed::variants(ability, written_variants));
    super::r5a_wordings::add(&mut texts);
    super::table_work::pass(&mut texts);
    super::r6a_wordings::add(ability, &mut texts);
    super::table_work::pass(&mut texts);
    super::r6c_wordings::add(ability, &mut texts);
    super::table_work::pass(&mut texts);
    g8e_prevent::g8e_wordings(&mut texts);
    w22_shields::w22_wordings(&mut texts);
    w22_shields::w22_goad_wordings(&mut texts);
    super::table_work::pass(&mut texts);
    rmt2_held_down::rmt2_held_down_wordings(&mut texts);
    rmt2_held_down::rmt2_protection_wordings(&mut texts);
    rmt2_held_down::rmt2_they_control_wordings(&mut texts);
    rmt2_held_down::rmt2_twice_wordings(&mut texts);
    rmt2_held_down::rmt2_dies_wordings(&mut texts);
    w22_moves::w22_graved_wordings(&mut texts);
    w22_moves::w22_library_wordings(ability, &mut texts);
    super::table_work::pass(&mut texts);
    super::r7e_events::wf24_activated_wordings(&mut texts);
    super::wf24_token_bind::wf24_and_attach(&mut texts);
    super::w19d_suffixes::add(&mut texts);
    super::r6b_wordings::add(ability, &mut texts);
    super::table_work::pass(&mut texts);
    super::r7a_wordings::add(ability, &mut texts);
    super::r7d_statics::wordings(&mut texts);
    texts.add_new(super::r7d_statics::creature_attached(
        ability,
        written_variants,
    ));
    super::r7b_wordings::add(ability, &mut texts);
    super::table_work::pass(&mut texts);
    r11w_batch::add_any_other(ability, &mut texts);
    super::r11w_tallies::add(&mut texts);
    super::g13a_wordings::add(&mut texts);
    super::table_work::pass(&mut texts);
    super::cp2_forms::cp2_keep_few(&mut texts);
    super::w14_trailing_if::add(&mut texts);
    super::e16c_attacks::add(ability, &mut texts);
    super::e17b_exile_until::add(ability, &mut texts);
    super::rmt4_wordings::add(ability, &mut texts);
    super::table_work::pass(&mut texts);
    super::r407_wordings::add(ability, &mut texts);
    super::l293_events::l293_wordings(ability, &mut texts);
    super::r307c_events::r307c_wordings(ability, &mut texts);
    super::table_work::pass(&mut texts);
    oracle_only::add_last(ability, &mut texts);
    texts
}

/// "Do this only once each turn" after a choice counts the times it is done (`Limit::done_once`): a trigger that spends its
/// limit as it triggers does not say it.
fn done_once_kept(ability: &Ability, texts: &mut Vec<String>) {
    if let Ability::Triggered {
        limit: Some(limit),
        effects,
        ..
    } = ability
        && *limit != Limit::done_once(effects)
    {
        texts.retain(|text| !text.contains("o this only once each turn"));
    }
}

/// The wordings of an ability the card has in its graveyard: it returns itself "from your graveyard to your hand", and
/// a card that goes to a graveyard from the battlefield "is put into a graveyard from the battlefield" as well as dies.
fn graveyard_wordings(ability: &Ability, texts: &mut Vec<String>) {
    match ability {
        Ability::Activated {
            from: ZoneKind::Graveyard,
            ..
        } => {
            for text in texts.iter_mut() {
                *text = text.swap_all(
                    ": Return ~ to its owner's hand",
                    ": Return ~ from your graveyard to your hand",
                );
            }
            let said: Vec<String> = texts
                .iter()
                .filter(|text| !text.contains("Activate only"))
                .map(|text| format!("{text} Activate only if ~ is in your graveyard."))
                .collect();
            texts.extend(said);
        }
        Ability::Triggered {
            when: TriggerPattern::StepBegins { .. },
            from: ZoneKind::Graveyard,
            effects,
            ..
        } if from_graveyard::pays_to_return(effects) => from_graveyard::say(texts),
        Ability::Triggered {
            from: ZoneKind::Graveyard,
            effects,
            ..
        } if from_graveyard::returns_to_hand(effects) => {
            let in_graveyard = super::w8b_milled::w8b_in_graveyard_wordings(texts);
            from_graveyard::from_your_graveyard(texts);
            texts.extend(in_graveyard);
        }
        Ability::Triggered {
            when:
                TriggerPattern::ZoneChange {
                    what,
                    from: Some(ZoneKind::Battlefield),
                    to: Some(ZoneKind::Graveyard),
                },
            ..
        } if what.0 == [Pred::This] => {
            let said: Vec<String> = texts
                .iter()
                .filter(|text| text.contains(" ~ dies, "))
                .map(|text| {
                    text.swap_once(
                        " ~ dies, ",
                        " ~ is put into a graveyard from the battlefield, ",
                    )
                })
                .collect();
            texts.extend(said);
        }
        _ => {}
    }
}

/// The line of a Saga chapter: its roman numeral, a dash and the sentences of its effects.
fn chapter_texts(number: u32, targets: &[TargetSpec], effects: &[Effect]) -> Vec<String> {
    let Some(numeral) = classify::numeral(number) else {
        return Vec::new();
    };
    alternatives(targets, effects)
        .iter()
        .map(|sentences| format!("{numeral} \u{2014} {}", spell(sentences)))
        .collect()
}

/// The ways the event of a triggered ability is worded.
fn head_wordings(head: Vec<String>, condition: Option<&Condition>) -> Vec<Vec<String>> {
    // An Equipment says "equipped creature" and an Aura "enchanted creature"; the data does not say which.
    let mut heads = vec![head.clone()];
    // A "while" condition in its other wordings ("while creatures you control have total power eight or greater").
    if let Some(Condition::AtTrigger(held)) = condition
        && let [only] = head.as_slice()
    {
        let facts = super::facts::texts(held);
        if let Some(event) = facts
            .iter()
            .find_map(|fact| only.strip_suffix(&format!(" while {fact},")))
        {
            heads.extend(
                facts
                    .iter()
                    .map(|fact| vec![format!("{event} while {fact},")])
                    .filter(|found| found != &head),
            );
        }
    }
    // A number in the condition is a word or digits ("if you gained 3 or more life this turn").
    heads.extend(condition.iter().flat_map(|held| {
        let facts = super::facts::texts(held);
        let others: Vec<Vec<String>> = facts
            .into_iter()
            .skip(1)
            .map(|fact| vec![head[0].clone(), format!("if {fact},")])
            .collect();
        others
    }));
    // Two conditions joined by "and", each in its other wordings, and a count of what you control in digits.
    heads.extend(condition.iter().flat_map(|held| {
        super::triggers::both_conditions_texts(held)
            .into_iter()
            .skip(1)
            .chain(super::statics::control_texts(held))
            .map(|both| vec![head[0].clone(), format!("if {both},")])
            .filter(|found| !head.ends_with(&found[1..]))
            .collect::<Vec<_>>()
    }));
    // The card the event is about is "it" ("Whenever ~ attacks, if there are five or more charge counters on it").
    if let Some(it) = condition
        .and_then(super::conditional::counted_if_text)
        .and_then(|counted| {
            counted
                .strip_suffix('~')
                .map(|start| format!("if {start}it,"))
        })
        && head[0].contains('~')
    {
        heads.push(vec![head[0].clone(), it]);
    }
    // The spell of a cast is "it" or "that spell" ("if no mana was spent to cast that spell").
    if let Some(spent) = condition.and_then(super::spent::amount_spent_text)
        && let Some(spell) = spent.strip_suffix(" it")
    {
        heads.push(vec![head[0].clone(), format!("if {spell} that spell,")]);
    }
    if head[0].contains("equipped creature") {
        heads.push(
            head.iter()
                .map(|part| part.swap_all("equipped creature", "enchanted creature"))
                .collect(),
        );
    }
    // An Aura says "When enchanted creature dies".
    let whens: Vec<Vec<String>> = heads
        .iter()
        .filter(|found| found[0].starts_with("Whenever enchanted creature dies"))
        .map(|found| {
            let mut when = found.clone();
            when[0] = when[0].swap_once("Whenever", "When");
            when
        })
        .collect();
    heads.extend(whens);
    // Each main phase of the player's: "At the beginning of each of your postcombat main phases".
    if let Some(phase) = head[0]
        .strip_prefix("At the beginning of your ")
        .and_then(|phase| phase.strip_suffix("main phase,"))
    {
        let mut each = head.clone();
        each[0] = format!("At the beginning of each of your {phase}main phases,");
        heads.push(each);
    }
    // A card that is targeted once says "When" ("When this creature becomes the target of a spell or ability").
    if head[0].starts_with("Whenever ~ becomes the target of a spell or ability")
        && !head[0].contains(" each turn")
    {
        let mut when = head;
        when[0] = when[0].swap_once("Whenever", "When");
        heads.insert(0, when);
    }
    heads
}

fn mana_trigger_texts(ability: &Ability) -> Vec<String> {
    let (
        Ability::Triggered {
            when,
            intervening_if,
            ..
        },
        Some(shape),
    ) = (ability, crate::mana_trigger::mana_trigger(ability))
    else {
        return Vec::new();
    };
    match (
        trigger_head(when, intervening_if.as_ref()),
        super::mana_trigger::text(&shape),
    ) {
        (Some(head), Some(effect)) => vec![[head, vec![format!("{effect}.")]].concat().join(" ")],
        _ => Vec::new(),
    }
}

/// The zone a triggered ability works from, as the wording of its event and effects implies: an event of the card itself
/// off the battlefield where it triggers (CR 113.6j).
fn written_from(when: &TriggerPattern, effects: &[Effect]) -> ZoneKind {
    if let Some(zone) = crate::r1136j_own_zone::r1136j_own_zone(when) {
        zone
    } else if matches!(when, TriggerPattern::ZoneChange { what, .. } if what.0 == [Pred::HauntedBy(Ref::This)])
    {
        // "When the creature ~ haunts dies" works from exile (CR 702.55b).
        ZoneKind::Exile
    } else if matches!(
        when,
        TriggerPattern::Did { action: crate::did::Action::Plotted, what, .. } if what.0 == [Pred::This]
    ) {
        // "When this card becomes plotted" works from exile, where plotting puts it (CR 702.170a).
        ZoneKind::Exile
    } else if super::gn1ct_grants::gn1ct_leaves_itself(when) {
        // "When ~ dies, return it to the battlefield": a leaves-the-battlefield ability looks back (CR 603.10a).
        ZoneKind::Battlefield
    } else if returns_itself(effects)
        || from_graveyard::pays_to_return(effects)
        || super::t20e_payments::t20e_from_graveyard(effects)
    {
        ZoneKind::Graveyard
    } else {
        ZoneKind::Battlefield
    }
}

/// The spell a cast trigger is about gains a keyword as "that spell" ("Whenever you cast an instant spell, that spell
/// gains rebound"): the same words with "it" named, for a cast trigger only.
fn e15g_that_spell(when: &TriggerPattern, texts: impl Iterator<Item = String>) -> Vec<String> {
    let cast = matches!(when, TriggerPattern::SpellCast { .. });
    let mut out = Vec::new();
    for text in texts {
        let named = text
            .swap_once(", it gains ", ", that spell gains ")
            .swap_once("\n• It gains ", "\n• That spell gains ");
        let more = (cast && named != text).then_some(named);
        out.push(text);
        out.extend(more);
    }
    out
}

#[allow(clippy::too_many_lines)] // one arm for each shape of ability
fn ability_texts(ability: &Ability) -> Vec<String> {
    match ability {
        Ability::Spell { targets, effects } => alternatives(targets, effects)
            .iter()
            .map(|sentences| spell(sentences))
            .collect(),
        Ability::Triggered {
            when: TriggerPattern::Chapter { number },
            intervening_if: None,
            limit: None,
            from: ZoneKind::Battlefield,
            targets,
            effects,
        } => chapter_texts(*number, targets, effects),
        Ability::Triggered {
            when: when @ (TriggerPattern::Visit {} | TriggerPattern::Prize {}),
            intervening_if: None,
            limit: None,
            from: ZoneKind::Battlefield,
            targets,
            effects,
        } => super::un33_attractions::un33_visit_texts(
            if matches!(when, TriggerPattern::Visit {}) {
                super::un33_attractions::VISIT
            } else {
                super::un33_attractions::PRIZE
            },
            &alternatives(targets, effects)
                .iter()
                .map(|sentences| spell(sentences))
                .collect::<Vec<_>>(),
        ),
        Ability::Triggered {
            when: TriggerPattern::TappedForMana { .. },
            ..
        } if crate::mana_trigger::mana_trigger(ability).is_some() => mana_trigger_texts(ability),
        Ability::Triggered {
            when,
            intervening_if,
            limit:
                limit @ (None | Some(Limit::OncePerTurn | Limit::OncePerTurnDone | Limit::OncePerGame)),
            from,
            targets,
            effects,
        } if *from == written_from(when, effects)
            || (*from == ZoneKind::Graveyard && from_graveyard::returns_to_hand(effects)) =>
        {
            let Some(head) = trigger_head(when, intervening_if.as_ref()) else {
                return Vec::new();
            };
            let heads = head_wordings(head, intervening_if.as_ref());
            alternatives(targets, effects)
                .iter()
                .flat_map(|sentences| {
                    let tail = triggered_tail(sentences, *limit);
                    heads
                        .iter()
                        .map(move |head| [head.clone(), tail.clone()].concat().join(" "))
                        .collect::<Vec<_>>()
                })
                .flat_map(|text| {
                    // An Equipment copies "equipped creature", an Aura "enchanted creature".
                    let equipped =
                        text.swap_all("copy of enchanted creature", "copy of equipped creature");
                    let others = (equipped != text).then_some(equipped);
                    e15g_that_spell(when, std::iter::once(text).chain(others))
                })
                .collect()
        }
        Ability::Activated {
            cost,
            timing,
            condition,
            limit,
            by: Activators::Controller,
            from,
            uncopiable: false,
            targets,
            effects,
        } if super::r2e_costs::r2e_from(cost, condition.as_ref()).map_or(
            matches!(from, ZoneKind::Battlefield | ZoneKind::Graveyard),
            |zone| zone == *from,
        ) =>
        {
            let Some(heads) = super::ep26_mana::ep26_cost_heads(cost, *from) else {
                return Vec::new();
            };
            let tails = match condition {
                None => restriction_texts(*timing, *limit),
                Some(condition) => {
                    let tails = activations::tails(*timing, condition, *limit);
                    if tails.is_empty() {
                        return Vec::new();
                    }
                    tails
                }
            };
            let mut texts = Vec::new();
            for head in &heads {
                for sentences in alternatives(targets, effects) {
                    let body = format!("{head}: {}", closed(&sentences, true).join(" "));
                    for tail in &tails {
                        texts.push(if tail.is_empty() {
                            body.clone()
                        } else {
                            format!("{body} {tail}")
                        });
                    }
                }
            }
            texts
        }
        Ability::Loyalty {
            cost,
            condition: None,
            targets,
            effects,
        } => loyalty::texts(*cost, targets, effects),
        // "Activate only if ..." on a loyalty ability is worded by the wholes that hold it.
        Ability::Loyalty { .. } => Vec::new(),
        Ability::AdditionalCost {
            cost,
            required,
            repeatable: false,
        } => costs::additional_texts(cost, *required),
        // "you may exile any number of ..." is written with the reduction it pays for (`ep30_paid`); mana alone stands by
        // itself.
        Ability::AdditionalCost { cost, .. } => super::ep30_paid::ep30_mana_texts(cost),
        Ability::Activated {
            by: Activators::Anyone,
            ..
        } => super::rmt7_atoms::rmt7_any_player_texts(ability, ability_texts),
        _ => statics::texts(ability),
    }
}

/// The oracle wording of one mode of a modal spell as its bullet reads, with a capital and no
/// closing period; `None` when the readers do not write the mode.
pub fn mode(mode: &Mode) -> Option<String> {
    let sentences = alternatives(&mode.targets, &mode.effects)
        .into_iter()
        .next()?;
    Some(
        sentences
            .iter()
            .map(|sentence| capitalize(sentence))
            .collect::<Vec<_>>()
            .join(". "),
    )
}

pub(super) fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The ways the effects can be written as sentences, without their first capital and period: the
/// effects of one player in a row may be joined into one sentence, in any run of them.
pub(super) fn alternatives(targets: &[TargetSpec], effects: &[Effect]) -> Vec<Vec<String>> {
    if effects.is_empty() {
        return Vec::new();
    }
    super::written_memo::sentences(targets, effects, || alternatives_anew(targets, effects))
}

/// [`alternatives`] without the table of steps written already.
#[allow(clippy::too_many_lines)] // one block for each shape of steps
fn alternatives_anew(targets: &[TargetSpec], effects: &[Effect]) -> Vec<Vec<String>> {
    if let Some(implied) = g11b_unpreventable::implied(effects) {
        return alternatives(targets, &implied);
    }
    // A batch only makes its steps one event for the triggers that look at them: it reads as its steps.
    if let Some(steps) = r11w_batch::flat(effects) {
        return alternatives(targets, &steps);
    }
    if targets.len() > 1 {
        return multi::alternatives(targets, effects);
    }
    if let Some(found) = ce29_charm::ce29_joined(targets, effects) {
        return found;
    }
    if let Some(found) = super::r5514_pieces::r5514_modal_texts(effects) {
        return found;
    }
    if let Some(found) = super::r5514_pieces::r5514_energy_sized_sentences(targets, effects) {
        return found;
    }
    if let Some(found) = super::r5514_pieces::r5514_their_turn_sentences(targets, effects, |rest| {
        alternatives(&[], rest)
    }) {
        return found;
    }
    if let [
        Effect::Modal {
            choose,
            who: crate::refs::Ref::You,
            repeat,
            modes,
            at_random,
            different_players: false,
            none_or_most: false,
            once_each_turn,
            once_ever,
            all_if,
            mode_costs,
            // Escalate's cost is the keyword line of its own, which the pairing reads beside this clause.
            extra_mode_cost: _,
            pawprints,
        },
    ] = effects
    {
        if !targets.is_empty() || modes.len() < 2 || !pawprints.is_empty() {
            return Vec::new();
        }
        let plain = !*repeat && !*at_random && !*once_each_turn && !*once_ever && all_if.is_none();
        let widened = super::mo1_modes::mo1_texts(plain, choose, modes, mode_costs);
        if !mode_costs.is_empty() {
            return widened.into_iter().map(|text| vec![text]).collect();
        }
        let flags = choices::C11dFlags {
            repeat: *repeat,
            at_random: *at_random,
            once: (*once_each_turn, *once_ever),
        };
        let one = Bounds::default();
        // "choose one. If ..., you may choose both instead.": one, or every mode while the condition holds (r5b).
        let (choose, all_if) = match (&choose.max, all_if) {
            (
                Some(Amount::When {
                    condition,
                    then,
                    otherwise,
                }),
                None,
            ) if choose.min.is_one()
                && otherwise.is_one()
                && **then == Amount::Fixed(i32::try_from(modes.len()).unwrap_or(0)) =>
            {
                (&one, Some(&**condition))
            }
            _ => (choose, all_if.as_ref()),
        };
        return choices::texts(choose, modes, flags, all_if)
            .into_iter()
            .chain(either::texts(choose, modes).into_iter().filter(|_| !repeat))
            .chain(widened)
            .map(|text| vec![text])
            .collect();
    }
    // Bit `at` of a mask joins the effect after the one at `at` to it; a long list is tried whole
    // and apart only.
    let joints = effects.len() - 1;
    let masks: Vec<u32> = if joints <= 8 {
        (0..1u32 << joints).collect()
    } else {
        vec![0, u32::MAX >> 1]
    };
    let wordings = wording_choices(effects);
    let _outer = if_texts::keep();
    let mut found: Vec<Vec<String>> = masks
        .into_iter()
        .flat_map(|mask| wordings.iter().map(move |wording| (mask, *wording)))
        .filter_map(|(mask, wording)| written(targets, effects, mask, wording))
        .flat_map(|sentences| conditional::wordings(&sentences))
        .collect();
    // A joint that is not closed words the effects the same way with or without a repeated subject.
    found.dedup();
    found
}

/// A way the data can be worded when the same effects read in more than one way.
#[derive(Clone, Copy)]
struct Wording {
    /// Tokens counted by things are worded "a token for each ...".
    per: bool,
    /// Each verb of "you" has its own subject: "you draw a card and you lose 1 life".
    again: bool,
    /// Which of the wordings of a condition is written ("three or more" or "3 or more").
    condition: usize,
    /// A group that becomes a copy of the target is worded after a sentence that chooses the target.
    chosen: bool,
}

/// "each player discards their hand, then draws seven cards": every hand emptied and the cards drawn, one sentence.
fn wheel_text(effects: &[Effect]) -> Option<(String, usize)> {
    let [
        Effect::Discard {
            who: Ref::EachPlayer,
            count: hand,
            random: false,
            filter: None,
            by: None,
            optional: false,
            bind,
        },
        Effect::Draw {
            who: Ref::EachPlayer,
            count,
            ..
        },
        ..,
    ] = effects
    else {
        return None;
    };
    (*hand == draws::hand_of(&Ref::EachPlayer)).then_some(())?;
    let cards = match bind {
        None => cards_text(count)?,
        Some(name) if name == draws::DISCARDED && *count == draws::most_discarded() => {
            draws::MOST_DISCARDED.to_owned()
        }
        Some(_) => return None,
    };
    Some((
        format!("each player discards their hand, then draws {cards}"),
        2,
    ))
}

/// The wordings to try for the effects: tokens counted by things say "for each" or "where X is", and two verbs of
/// "you" in a row share the subject or say it again.
fn wording_choices(effects: &[Effect]) -> Vec<Wording> {
    let counts_tokens = effects.iter().any(|effect| {
        matches!(
            effect,
            Effect::CreateToken {
                count: Amount::Count(_)
                    | Amount::Counters { .. }
                    | Amount::Players(_)
                    | Amount::Party(_)
                    | Amount::Times { .. }
                    | Amount::Tallied { .. }
                    | Amount::Tally { .. }
                    | Amount::Distinct { .. }
                    | Amount::CommanderCasts(_),
                ..
            }
        ) || super::dt1_tokens::dt1_counted_per(effect)
    });
    let repeats = effects.windows(2).any(|pair| {
        pair.iter()
            .all(|effect| player_of(effect) == Some(&Ref::You))
    });
    let pers: &[bool] = if counts_tokens {
        &[false, true]
    } else {
        &[false]
    };
    let agains: &[bool] = if repeats { &[false, true] } else { &[false] };
    let chosens: &[bool] = if effects
        .iter()
        .any(|effect| group_copies::is_group_copy(effect) || copies::is_target_copy(effect))
    {
        &[false, true]
    } else {
        &[false]
    };
    let conditions = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::If { condition, .. } => Some(super::gn1js_objects::gn1js_count(condition)),
            _ => None,
        })
        .max()
        .unwrap_or(1)
        .max(1);
    pers.iter()
        .flat_map(|per| agains.iter().map(move |again| (*per, *again)))
        .flat_map(|pair| chosens.iter().map(move |chosen| (pair, *chosen)))
        .flat_map(|((per, again), chosen)| {
            (0..conditions).map(move |condition| Wording {
                per,
                again,
                condition,
                chosen,
            })
        })
        .collect()
}

/// The effects of an attack at the enchanted player and the same again for the opponents who attack: one sentence
/// more, which no joint splits.
fn repeating(
    targets: &[TargetSpec],
    head: &[Effect],
    mask: u32,
    wording: Wording,
) -> Option<Vec<String>> {
    if mask >> (head.len() - 1) != 0 {
        return None;
    }
    let mut sentences = written(targets, head, mask, wording)?;
    sentences.push(attackers::sentence(head).to_owned());
    Some(sentences)
}

/// Whether no joint of the mask falls inside the `used` effects from `start`, which are one sentence.
fn unsplit(mask: u32, start: usize, used: usize) -> Option<()> {
    ((mask >> start) & ((1 << used) - 1) == 0).then_some(())
}

/// The sentences of the effects with the joints of the mask closed into compound sentences.
fn written(
    targets: &[TargetSpec],
    effects: &[Effect],
    mask: u32,
    wording: Wording,
) -> Option<Vec<String>> {
    if let Some(head) = attackers::repeated(effects) {
        return repeating(targets, head, mask, wording);
    }
    let mut writer = Writer::of(targets, wording);
    let mut sentences: Vec<String> = Vec::new();
    let mut start = 0;
    while start < effects.len() {
        // An exile with time counters and the suspend the card gains are one sentence or a run of sentences.
        if let Some((text, used)) = super::r372_suspend::text(&effects[start..]) {
            unsplit(mask, start, used)?;
            sentences.push(text);
            start += used;
            continue;
        }
        // A search and what follows it, or a look at the top cards and the choice from them, are
        // one sentence, which no joint splits.
        if let Some((text, used)) = cast::sentence_text(&effects[start..])
            .or_else(|| library::sequence(&effects[start..]))
            .or_else(|| writer.then_steps(&effects[start..]))
        {
            unsplit(mask, start, used)?;
            sentences.push(text);
            start += used;
            continue;
        }
        // A list of tokens, or a draw and a token, closed into one sentence by the mask.
        if let Some((text, used)) = writer.token_steps(&effects[start..], mask >> start) {
            sentences.push(text);
            start += used;
            continue;
        }
        // A look at the top card, the reveal and what follows it are three sentences, which no joint splits.
        if let Some((condition, then, used)) = reveal::shape(&effects[start..]) {
            unsplit(mask, start, used)?;
            let tail = writer.consequence(condition, then)?;
            sentences.push(reveal::text(condition, &tail)?);
            start += used;
            continue;
        }
        // An exile and the return of what was exiled are one sentence, which no joint splits.
        if let Some((text, used)) = flicker::text(&effects[start..]) {
            unsplit(mask, start, used)?;
            sentences.push(text);
            start += used;
            continue;
        }
        // Tokens and what is done to them, a copy and its delayed exile, a permanent chosen and the target that becomes a
        // copy of it, a group that becomes a copy, an exile and what follows when the object was of a kind, a hand
        // revealed and the discard picked from it, or an effect that another replaces when a condition holds: sentences
        // that no joint splits.
        if let Some((texts, used)) = writer
            .made_then(&effects[start..])
            .or_else(|| writer.copy_group(&effects[start..], wording.chosen))
            .or_else(|| writer.exile_kind(&effects[start..]))
            .or_else(|| writer.w2d_villainous(&effects[start..]))
            .or_else(|| writer.l292_hand(&effects[start..]))
            .or_else(|| writer.chance(&effects[start..]))
            .or_else(|| writer.clashes(&effects[start..]))
            .or_else(|| writer.g10d_colors(&effects[start..]))
            .or_else(|| writer.rmt0_hand_pick(&effects[start..]))
            .or_else(|| writer.r280_random_reveal(&effects[start..]))
            .or_else(|| writer.r121_up_to(&effects[start..]))
            .or_else(|| writer.fm2_draw_up_to(&effects[start..]))
            .or_else(|| writer.mo1a_airbend(&effects[start..]))
            .or_else(|| instead::pair(targets, &effects[start..], wording))
        {
            unsplit(mask, start, used)?;
            sentences.extend(texts);
            start += used;
            continue;
        }
        // A choice of cards and the move (or the assimilate) of what was chosen are one sentence, which no joint splits.
        if let [choose, done, ..] = &effects[start..]
            && let Some(text) = chosen_pair_text(choose, done)
        {
            unsplit(mask, start, 2)?;
            sentences.push(text);
            start += 2;
            continue;
        }
        let mut end = start + 1;
        while end < effects.len() && mask & (1 << (end - 1)) != 0 {
            end += 1;
        }
        match &effects[start..end] {
            [effect] => {
                sentences.push(writer.effect(effect)?);
                if let Effect::Destroy {
                    what, regenerate, ..
                } = effect
                    && !regenerate
                {
                    sentences.push(wf26_unregenerated(writer.single(what), what));
                }
            }
            // "If C, A and B" and "you may A and B" hold B too.
            group if super::czd_joints::spreads(group) => return None,
            group => sentences.push(
                writer
                    .r11w_damage_pair(group)
                    .or_else(|| writer.damage_group(group))
                    .or_else(|| writer.mana_group(group))
                    .or_else(|| writer.compound(group))?,
            ),
        }
        start = end;
    }
    (targets.is_empty() || writer.named).then_some(sentences)
}

/// A choice of cards and what is done to the chosen ones, as one sentence: a move or an assimilate.
fn chosen_pair_text(choose: &Effect, done: &Effect) -> Option<String> {
    match (choose, done) {
        (Effect::Choose { .. }, Effect::R116Assimilate { .. }) => {
            super::r116_05_assimilate::r116_assimilate_chosen_text(choose, done)
        }
        (Effect::Choose { .. } | Effect::ChooseAtRandom { .. }, Effect::Move { .. }) => {
            chosen_move_text(choose, done)
        }
        _ => None,
    }
}

/// A choice of cards and the move of what was chosen as one sentence.
fn chosen_move_text(choose: &Effect, moved: &Effect) -> Option<String> {
    random_moves::text(choose, moved)
        .or_else(|| put_back_text(choose, moved))
        .or_else(|| hand_returns::one_text(choose, moved))
        .or_else(|| returned_text(choose, moved))
        .or_else(|| put_onto::put_onto_text(choose, moved))
        .or_else(|| put_onto::returned_to_battlefield_text(choose, moved))
}

/// "put two cards from your hand on top of your library in any order": the choice of cards of the
/// hand, bound as `back`, and the move of them.
fn put_back_text(choose: &Effect, moved: &Effect) -> Option<String> {
    let (
        Effect::Choose {
            who: Ref::You,
            from: Ref::Each(from),
            count,
            bind,
            rest_as: None,
            differ: None,
        },
        Effect::Move {
            what: Ref::Bound(name),
            to: Destination::Library { place, order },
            ..
        },
    ) = (choose, moved)
    else {
        return None;
    };
    if bind != name || from.0 != [Pred::In(ZoneKind::Hand), Pred::OwnedBy(Ref::You)] {
        return None;
    }
    let Some(Amount::Fixed(most)) = &count.max else {
        return None;
    };
    let number = u32::try_from(*most)
        .ok()
        .filter(|most| Some(*most) == count.fixed_min())?;
    let tail = match (number, order) {
        (1, None) => String::new(),
        (2.., Some(Order::Chosen)) => " in any order".to_owned(),
        _ => return None,
    };
    let cards = if number == 1 {
        "a card".to_owned()
    } else {
        format!("{} cards", count_word(number)?)
    };
    let place = match place {
        Place::Top => "top of",
        Place::Bottom => "the bottom of",
        _ => return None,
    };
    Some(format!(
        "put {cards} from your hand on {place} your library{tail}"
    ))
}

/// A choice of one permanent the player controls, bound as `returned`, and the move of it to its
/// owner's hand: "return a land you control to its owner's hand".
fn returned_text(choose: &Effect, moved: &Effect) -> Option<String> {
    let (
        Effect::Choose {
            who: Ref::You,
            from: Ref::Each(from),
            count,
            bind,
            rest_as: None,
            differ: None,
        },
        Effect::Move {
            what: Ref::Bound(name),
            to: Destination::Hand,
            ..
        },
    ) = (choose, moved)
    else {
        return None;
    };
    if bind != name {
        return None;
    }
    // Cards of another zone are returned in other words ("from your graveyard to your hand").
    if from
        .0
        .iter()
        .any(|pred| matches!(pred, Pred::In(zone) if *zone != ZoneKind::Battlefield))
    {
        return None;
    }
    if *count == (Bounds::up_to(None)) {
        let phrase = phrase_text(from, Form::All)?;
        return Some(format!(
            "you may return any number of {phrase} to their owner's hand"
        ));
    }
    let q = hand_returns::quantity(count, from)?;
    let owner = if q.plural { "their" } else { "its" };
    Some(format!(
        "{}return {} to {owner} owner's hand",
        q.lead, q.noun
    ))
}

/// The sentences with their capitals and periods; the first of a triggered ability follows the
/// comma of its event and keeps its lowercase.
fn closed(sentences: &[String], capital_first: bool) -> Vec<String> {
    sentences
        .iter()
        .enumerate()
        .map(|(at, sentence)| {
            if at == 0 && !capital_first {
                format!("{sentence}.")
            } else {
                format!("{}.", capitalize(sentence))
            }
        })
        .collect()
}

/// The sentences after the event of a triggered ability, and the one about how often it triggers.
fn triggered_tail(sentences: &[String], limit: Option<Limit>) -> Vec<String> {
    let mut tail = closed(sentences, false);
    tail.extend(limit.map(|limit| match limit {
        Limit::OncePerTurnDone => "Do this only once each turn.".to_owned(),
        Limit::OncePerGame => "This ability triggers only once.".to_owned(),
        _ => "This ability triggers only once each turn.".to_owned(),
    }));
    tail
}

/// The sentences of a spell.
fn spell(sentences: &[String]) -> String {
    closed(sentences, true).join(" ")
}

/// The event and an intervening "if" of a triggered ability, each ending in a comma.
fn trigger_head(when: &TriggerPattern, condition: Option<&Condition>) -> Option<Vec<String>> {
    if let Some(head) = super::opponent_attacks::head(when, condition) {
        return Some(vec![head]);
    }
    if let Some(head) = super::r307c_events::r307c_head(when, condition) {
        return Some(vec![head]);
    }
    if let Some(head) = super::wf24_token_bind::wf24_head(when, condition) {
        return Some(vec![head]);
    }
    if let Some(Condition::AtTrigger(held)) = condition
        && let Some(during) = super::r117_04_during::r117_04_during_text(held)
    {
        // A batch or a damage event words its subject another way after "during" ("a source you control deals").
        while_held(when).then_some(())?;
        let event = player_events::text(when).or_else(|| pattern_text(when))?;
        return Some(vec![format!("{event} {during},")]);
    }
    if let Some(Condition::AtTrigger(held)) = condition
        && let Some(held) = while_text(when, held)
    {
        let event = player_events::text(when).or_else(|| pattern_text(when))?;
        return Some(vec![format!("{event} while {held},")]);
    }
    let event = player_events::text(when).or_else(|| pattern_text(when))?;
    let mut parts = vec![format!("{event},")];
    if let Some(condition) = condition {
        let words =
            condition_text(condition).or_else(|| super::conditional::counted_if_text(condition))?;
        parts.push(format!("if {words},"));
    }
    Some(parts)
}

/// The player a verb of the compound sentences is about.
fn player_of(effect: &Effect) -> Option<&Ref> {
    match effect {
        Effect::Draw { who, .. }
        | Effect::Mill { who, .. }
        | Effect::Discard { who, .. }
        | Effect::GainLife { who, .. }
        | Effect::LoseLife { who, .. }
        | Effect::Shuffle { who }
        | Effect::Sacrifice { who, .. }
        | Effect::Incubate { who, .. }
        | Effect::CreateToken { who, .. } => Some(who),
        Effect::ExileTop { who, .. } if !matches!(who, Ref::You | Ref::Triggering) => Some(who),
        _ => None,
    }
}

/// A scry, draw, mill or discard of "you" as a verb with "you" understood: "draw a card", "discard your hand".
fn your_cards(effect: &Effect) -> Option<String> {
    Some(match effect {
        Effect::Scry {
            who: Ref::You,
            count,
        } => format!("scry {}", points_text(count)?),
        Effect::Draw {
            who: Ref::You,
            count,
            ..
        } => format!("draw {}", cards_text(count)?),
        Effect::Mill {
            who: Ref::You,
            count,
            ..
        } => format!("mill {}", cards_text(count)?),
        Effect::Discard {
            who: Ref::You,
            count,
            random,
            filter,
            by: None,
            optional: false,
            bind: None,
        } => format!(
            "discard {}{}",
            draws::discarded_filtered_text(&Ref::You, count, filter.as_ref())?,
            at_random(*random)
        ),
        _ => return None,
    })
}

/// "a", "a and b", "a, b, and c".
fn join_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [first, second] => format!("{first} and {second}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// "a creature or planeswalker", "an artifact": what a player sacrifices.
fn sacrifice_text(filter: &Selector) -> Option<String> {
    // "sacrifice that permanent": the permanent of the trigger's event.
    if filter.0 == [Pred::Is(Ref::Triggering)] {
        return Some("that permanent".to_owned());
    }
    let text = phrase_text(filter, Form::Subject)?;
    // "another permanent" has its own determiner.
    if text.starts_with("another ") {
        return Some(text);
    }
    Some(format!("{} {text}", article(&text)))
}

/// "conjure a card named Ponder into your hand" and "seek a creature card": the digital verbs of the player themselves.
fn digital_text(effect: &Effect) -> Option<String> {
    match effect {
        Effect::Conjure {
            name, zone, count, ..
        } => {
            let place = match zone {
                ZoneKind::Hand => "your hand",
                ZoneKind::Library => "your library",
                ZoneKind::Graveyard => "your graveyard",
                ZoneKind::Exile => "exile",
                _ => return None,
            };
            Some(format!(
                "conjure {} named {name} into {place}",
                cards_text(count)?
            ))
        }
        Effect::Seek { filter, count, .. } if count.is_one() => {
            let text = match filter.0.as_slice() {
                // "nonland": any card but one of the type.
                [Pred::Not(kind)] if matches!(**kind, Pred::Type(_)) => {
                    let kind = Selector(vec![(**kind).clone()]);
                    format!("non{}", phrase_text(&kind, Form::Subject)?)
                }
                _ => phrase_text(filter, Form::Subject)?,
            };
            // Only a plain card kind reads as "a creature card"; any other filter is not worded.
            text.chars().all(|c| c.is_ascii_lowercase()).then_some(())?;
            Some(format!("seek {} {text} card", article(&text)))
        }
        _ => None,
    }
}

/// Whether the effect puts energy counters on you, which a card writes "you get {E}{E}".
fn gets_energy(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::PutCounters { on: Ref::You, counter, .. }
            if *counter == CounterKind::Other("energy".to_owned())
    )
}

/// "planeswalk" and "chaos ensues".
fn c10_vp_planar_text(effect: &Effect) -> Option<String> {
    let Effect::Planechase { act } = effect else {
        return None;
    };
    Some(
        match act {
            crate::effect::PlanarAct::Planeswalk => "planeswalk",
            crate::effect::PlanarAct::ChaosEnsues => "chaos ensues",
            crate::effect::PlanarAct::RollPlanarDie => "roll the planar die",
        }
        .to_owned(),
    )
}

/// Whether the effect puts, removes, moves or multiplies counters: the writer words them together.
fn is_counters(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::PutCounters { .. }
            | Effect::RemoveCounters { .. }
            | Effect::RemoveAllCounters { .. }
            | Effect::MoveCounters { .. }
            | Effect::MultiplyCounters { .. }
            | Effect::PutCountersOf { .. }
    )
}

/// Whether the effect is written as a verb with "you" understood ("draw a card"), which "you may" can precede.
fn is_imperative(effect: &Effect) -> bool {
    !gets_energy(effect)
        && matches!(
            effect,
            Effect::Scry { who: Ref::You, .. }
                | Effect::Surveil { who: Ref::You, .. }
                | Effect::Proliferate { who: Ref::You, .. }
                | Effect::Venture { who: Ref::You, .. }
                | Effect::OpenAttraction { who: Ref::You, .. }
                | Effect::RollToVisit { who: Ref::You }
                | Effect::Incubate { who: Ref::You, .. }
                | Effect::Conjure { who: Ref::You, .. }
                | Effect::Seek { who: Ref::You, .. }
                | Effect::TimeTravel { who: Ref::You }
                | Effect::Draw { who: Ref::You, .. }
                | Effect::Mill { who: Ref::You, .. }
                | Effect::Discard { who: Ref::You, .. }
                | Effect::Shuffle { who: Ref::You }
                | Effect::Destroy {
                    regenerate: true,
                    ..
                }
                | Effect::Exile { .. }
                | Effect::Tap { .. }
                | Effect::Untap { .. }
                | Effect::TapOrUntap { .. }
                | Effect::Goad { .. }
                | Effect::Suspect { .. }
                | Effect::RemoveFromCombat { .. }
                | Effect::Regenerate { .. }
                | Effect::Counter { .. }
                | Effect::R116Assimilate { .. }
                | Effect::Move { .. }
                | Effect::CreateToken { who: Ref::You, .. }
                | Effect::PutCounters { .. }
                | Effect::RemoveCounters { .. }
                | Effect::RemoveAllCounters { .. }
                | Effect::MoveCounters { .. }
                | Effect::MultiplyCounters { .. }
                | Effect::PutCountersOf { .. }
                | Effect::Transform { .. }
                | Effect::Flip { .. }
                | Effect::TurnFaceUp { .. }
                | Effect::TurnFaceDown { .. }
                | Effect::CopySpell { .. }
                | Effect::ChangeTargets {
                    to: NewTargets::Another
                        | NewTargets::One
                        | NewTargets::AnotherPlayer
                        | NewTargets::Clread22AnotherCreature,
                    ..
                }
        )
}

/// The sentences of mana counted from the game: "for each color among permanents you control, add one mana of that
/// color", "choose a color. Add an amount of mana of that color equal to your devotion to that color"; `None` for any
/// other mana or another kind of permanent.
fn e14g_counted_mana(mana: &Produce) -> Option<String> {
    match mana {
        Produce::EachColorAmong(among) => {
            let kind = match among.0.as_slice() {
                [Pred::ControlledBy(Ref::You)] => "",
                [
                    Pred::ControlledBy(Ref::You),
                    Pred::Compare {
                        stat: StatKind::Colors,
                        op: crate::value::Cmp::Eq,
                        to: Amount::Fixed(1),
                    },
                ] => "monocolored ",
                _ => return None,
            };
            Some(format!(
                "for each color among {kind}permanents you control, add one mana of that color"
            ))
        }
        Produce::Devotion => Some(
            "choose a color. Add an amount of mana of that color equal to your devotion to that color"
                .to_owned(),
        ),
        _ => None,
    }
}

/// "{G}{G}", "one mana of any color": the mana an effect adds.
/// "add {C}{C}" and, when the mana is restricted, the sentence that says what it may be spent on.
fn add_text(
    mana: &Produce,
    times: &Amount,
    only: &[SpendOn],
    lasts: ManaLasts,
    also: &str,
) -> Option<String> {
    if let Some(text) = e14g_counted_mana(mana) {
        return (times.is_one() && only.is_empty() && lasts.is_step() && also.is_empty())
            .then_some(text);
    }
    if let Produce::AnyColor(count) = mana
        && let Some(text) = super::r116_05_mana::r116_chosen_color_text(count)
    {
        if !times.is_one() || !lasts.is_step() || !also.is_empty() {
            return None;
        }
        if only.is_empty() {
            return Some(text);
        }
        return Some(format!("{text}. {}", spend::text(only)?));
    }
    // "Add {G}. If you control four or more creatures, add {G}{G} instead."
    if let Produce::Instead {
        base,
        when,
        instead,
    } = mana
    {
        let when = as_long_as::texts(when).into_iter().next()?;
        if !times.is_one() || !only.is_empty() || !lasts.is_step() || !also.is_empty() {
            return None;
        }
        return Some(format!(
            "add {}. If {when}, add {} instead",
            mana_text(base)?,
            mana_text(instead)?
        ));
    }
    let mut added = format!("add {}", mana_text(mana)?);
    if *times == Amount::Triggering
        && let Produce::Fixed(list) = mana
        && let [one] = list.as_slice()
    {
        // "Add that much {R}."
        added = format!("add that much {{{}}}", one.symbol());
    } else if !times.is_one() {
        // "Add {R} for each Goblin you control.": once for each thing counted, never a number of times.
        if let Some((Amount::Fixed(1), tail)) = counted_parts(times) {
            added = format!("{added} {tail}");
        } else {
            // "Add an amount of {G} equal to the greatest power among creatures you control."
            let Produce::Fixed(list) = mana else {
                return None;
            };
            let [one] = list.as_slice() else {
                return None;
            };
            added = format!(
                "add an amount of {{{}}} equal to {}",
                one.symbol(),
                equal_text(times)?
            );
        }
    }
    added.push_str(also);
    if !only.is_empty() {
        added = format!("{added}. {}", spend::text(only)?);
    }
    if let Some(lasting) = lasts_text(lasts) {
        added = format!("{added}. {lasting}");
    }
    Some(added)
}

/// The sentence that keeps mana in the pool, or none for mana that is lost as the step ends.
pub(super) const fn lasts_text(lasts: ManaLasts) -> Option<&'static str> {
    match lasts {
        ManaLasts::Step => None,
        ManaLasts::Combat => Some("Until end of combat, you don't lose this mana as steps end"),
        ManaLasts::Turn => {
            Some("Until end of turn, you don't lose this mana as steps and phases end")
        }
    }
}

/// What an amount equals in "equal to ...": a characteristic of the card, or a count.
fn equal_text(amount: &Amount) -> Option<String> {
    match amount {
        Amount::Stat {
            of: Ref::This,
            stat,
        } => Some(format!("~'s {}", stat_name(*stat)?)),
        // The creature of the event, in a sentence of the trigger that names it already.
        Amount::Stat {
            of: Ref::Triggering,
            stat,
        } => Some(format!("its {}", stat_name(*stat)?)),
        other => defining::value_text(other),
    }
}

/// "{W}{U}": the symbols of mana added together.
pub(super) fn symbols_text(list: &[mtg_core::mana::ManaType]) -> String {
    let mut symbols = String::new();
    for mana in list {
        symbols.push('{');
        symbols.push(mana.symbol());
        symbols.push('}');
    }
    symbols
}

/// "two mana in any combination of colors", "three mana in any combination of {U}, {B}, and/or {R}".
pub(super) fn combination_text(
    count: &Amount,
    among: &[mtg_core::mana::ManaType],
) -> Option<String> {
    let number = match count {
        Amount::X => "X",
        Amount::Fixed(number) if *number >= 2 => count_word(u32::try_from(*number).ok()?)?,
        _ => return None,
    };
    let symbols: Vec<String> = among
        .iter()
        .map(|mana| format!("{{{}}}", mana.symbol()))
        .collect();
    let types = match symbols.as_slice() {
        [] => "colors".to_owned(),
        [_] => return None,
        [first, second] => format!("{first} and/or {second}"),
        [init @ .., last] => format!("{}, and/or {last}", init.join(", ")),
    };
    Some(format!("{number} mana in any combination of {types}"))
}

fn mana_text(mana: &Produce) -> Option<String> {
    Some(match mana {
        Produce::Fixed(list) if !list.is_empty() => symbols_text(list),
        Produce::AnyColor(count) if count.is_one() => "one mana of any color".to_owned(),
        Produce::AnyColor(Amount::X) => "X mana of any one color".to_owned(),
        Produce::AnyColor(Amount::Triggering) => "that much mana of any one color".to_owned(),
        Produce::AnyColor(Amount::Fixed(count @ 2..)) => {
            format!(
                "{} mana of any one color",
                count_word(u32::try_from(*count).ok()?)?
            )
        }
        Produce::AnyCombination { count, among } => combination_text(count, among)?,
        Produce::ChosenColor(1) => "one mana of the chosen color".to_owned(),
        Produce::ChosenColor(count) => format!("{} mana of the chosen color", count_word(*count)?),
        Produce::OrChosenColor(mana) => {
            format!("{{{}}} or one mana of the chosen color", mana.symbol())
        }
        Produce::CommanderIdentity(1) => {
            "one mana of any color in your commander's color identity".to_owned()
        }
        Produce::AnyColorAmong(among) => super::ep24_rules::ep24_color_among_text(among)?,
        Produce::ProducedBy {
            among,
            count: 1,
            colorless,
        } => {
            let kind = if *colorless { "type" } else { "color" };
            let who = match among.0.as_slice() {
                [
                    Pred::Type(mtg_core::card::CardType::Land),
                    Pred::ControlledBy(Ref::Opponents),
                ] => "an opponent controls",
                [
                    Pred::Type(mtg_core::card::CardType::Land),
                    Pred::ControlledBy(Ref::You),
                ] => "you control",
                _ => return None,
            };
            format!("one mana of any {kind} that a land {who} could produce")
        }
        Produce::OneOf(list) if list.len() > 1 => {
            let symbols: Vec<String> = list
                .iter()
                .map(|mana| format!("{{{}}}", mana.symbol()))
                .collect();
            match symbols.as_slice() {
                [first, second] => format!("{first} or {second}"),
                [init @ .., final_one] => format!("{}, or {final_one}", init.join(", ")),
                [] => return None,
            }
        }
        _ if *mana == Produce::two_different_colors() => "two mana of different colors".to_owned(),
        _ if *mana == Produce::two_pairs_of_colors() => {
            "two mana of any one color and two mana of any other color".to_owned()
        }
        Produce::OneOfLists(lists) if lists.len() > 1 => {
            let texts: Vec<String> = lists.iter().map(|list| symbols_text(list)).collect();
            match texts.as_slice() {
                [first, second] => format!("{first} or {second}"),
                [init @ .., final_one] => format!("{}, or {final_one}", init.join(", ")),
                [] => return None,
            }
        }
        _ => return None,
    })
}

/// The sentence that restricts when an ability may be activated, in every wording of it; empty
/// text for none.
fn restriction_texts(timing: Timing, limit: Option<Limit>) -> Vec<String> {
    let words = |text: &str| vec![text.to_owned()];
    match (timing, limit) {
        (Timing::Instant, None) => words(""),
        (Timing::Sorcery, None) => words("Activate only as a sorcery."),
        (Timing::AsInstant, None) => words("Activate only as an instant."),
        (Timing::Instant, Some(Limit::OncePerTurn)) => words("Activate only once each turn."),
        (Timing::Instant, Some(Limit::OncePerGame)) => words("Activate only once."),
        (Timing::Sorcery, Some(Limit::OncePerGame)) => vec![
            "Activate only as a sorcery and only once.".to_owned(),
            "Activate only once and only as a sorcery.".to_owned(),
        ],
        (Timing::Sorcery, Some(Limit::OncePerTurn)) => vec![
            "Activate only as a sorcery and only once each turn.".to_owned(),
            "Activate only once each turn and only as a sorcery.".to_owned(),
        ],
        // A limit counted as a triggered ability's choice is done, which no activation has; a power-up ability is
        // worded by its keyword (`r5515_power_up`).
        (_, Some(Limit::OncePerTurnDone | Limit::PowerUp)) | (Timing::AsInstant, Some(_)) => {
            Vec::new()
        }
        (timing, Some(Limit::TimesPerTurn(most))) => {
            let times = match most {
                2 => "twice".to_owned(),
                // "Activate no more than three times each turn."
                n => count_word(n)
                    .map_or_else(|| format!("{n} times"), |word| format!("{word} times")),
            };
            let lead = match timing {
                Timing::Sorcery => "Activate only as a sorcery and no more than",
                Timing::Instant => "Activate no more than",
                Timing::AsInstant => return Vec::new(),
            };
            vec![format!("{lead} {times} each turn.")]
        }
    }
}

/// "+1/+1" and the words that count it, " for each creature you control" (empty for a fixed change): a change of power
/// and toughness. One side may be counted when the other is zero.
pub(super) fn stats_text(power: &Amount, toughness: &Amount) -> Option<(String, String)> {
    let part = |amount: &Amount| match counted_parts(amount) {
        Some((each, tail)) => Some((signed_text(&each)?, Some(tail))),
        None => Some((signed_text(amount)?, None)),
    };
    let ((power, power_tail), (toughness, toughness_tail)) = (part(power)?, part(toughness)?);
    let tail = match (power_tail, toughness_tail) {
        (None, None) => String::new(),
        (Some(tail), None) if toughness == "+0" => format!(" {tail}"),
        (None, Some(tail)) if power == "+0" => format!(" {tail}"),
        (Some(tail), Some(other)) if tail == other => format!(" {tail}"),
        _ => return None,
    };
    Some((format!("{power}/{toughness}"), tail))
}

/// Whether the change of power and toughness leading the modifications is counted: "for each ...", X with the count
/// named after it, or a count the card says as it is.
pub(super) fn counts_stats(mods: &[Modification]) -> bool {
    let counted = |amount: &Amount| {
        counted_parts(amount).is_some()
            || *amount == Amount::X
            || defining::value_text(amount).is_some()
    };
    matches!(
        mods.first(),
        Some(Modification::ModifyPT { power, toughness }) if counted(power) || counted(toughness)
    )
}

/// "+2", "-3", "+X": a change of power or toughness.
pub(super) fn signed_text(amount: &Amount) -> Option<String> {
    match amount {
        Amount::Fixed(number) if *number >= 0 => Some(format!("+{number}")),
        Amount::Fixed(number) => Some(number.to_string()),
        Amount::X => Some("+X".to_owned()),
        Amount::Times { by: -1, of } if **of == Amount::X => Some("-X".to_owned()),
        _ => None,
    }
}

/// Whether the predicate names card types and nothing else.
pub(super) fn is_a_type(pred: &Pred) -> bool {
    match pred {
        Pred::Type(_) => true,
        Pred::AnyOf(types) => types.iter().all(is_a_type),
        _ => false,
    }
}

fn at_random(random: bool) -> &'static str {
    if random { " at random" } else { "" }
}

/// "amass Orcs 2".
fn amass_text(subtype: &mtg_core::card::Subtype, count: &Amount) -> Option<String> {
    Some(format!(
        "amass {} {}",
        plural_subtype(&subtype.0),
        points_text(count)?
    ))
}

/// Writes effects in order, remembering whether the clause's target has been named yet.
struct Writer<'a> {
    targets: &'a [TargetSpec],
    named: bool,
    /// Tokens counted by things are worded "a token for each ..." and not "X tokens, where X is the number of ...".
    per: bool,
    /// The verbs of "you" in one compound sentence each say "you": "you draw a card and you lose 1 life".
    again: bool,
    /// Which of the wordings of a condition is written.
    condition: usize,
    /// Whether the tokens the sentence being written names are one token, while that sentence acts on tokens just made.
    made: Option<bool>,
    /// Whether a copy of the target is worded after a sentence that chooses it.
    naming: Naming,
}

impl<'a> Writer<'a> {
    /// A writer of the effects of an ability with these targets, in one of its wordings.
    fn of(targets: &'a [TargetSpec], wording: Wording) -> Self {
        Writer {
            targets,
            named: false,
            per: wording.per,
            again: wording.again,
            condition: wording.condition,
            made: None,
            naming: if wording.chosen {
                Naming::ChosenFirst
            } else {
                Naming::InPlace
            },
        }
    }
}

/// Where a copy of the target names it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Naming {
    /// In the sentence that makes the copy.
    InPlace,
    /// In a sentence of its own before: "Choose target creature you control."
    ChosenFirst,
}

impl Writer<'_> {
    /// The target, named in full the first time and never again.
    fn name_target(&mut self) -> Option<String> {
        if self.named {
            return None;
        }
        self.named = true;
        spec_text(self.targets.first()?)
    }

    /// Whether the reference is the one target and it is a single object.
    fn single(&self, what: &Ref) -> bool {
        matches!(what, Ref::Target(_))
            && self
                .targets
                .first()
                .is_some_and(|spec| spec.bounds.is_one())
    }

    /// Whether the target is of this kind.
    fn target_is(&self, wanted: impl Fn(&Targetable) -> bool) -> bool {
        // A most for the total mana value is a rule on the set (`name_target` words it), not on what each target is.
        self.targets.first().is_some_and(|spec| match &spec.what {
            Targetable::Together {
                what,
                rule:
                    TargetSet::TotalManaValueAtMost(_)
                    | TargetSet::TotalPowerAtMost(_)
                    | TargetSet::SameController,
            } => wanted(what),
            // A player a fact holds for is worded as any target player is (`name_target` writes the fact).
            Targetable::PlayerAmong(_) => wanted(&Targetable::Player),
            what => wanted(what),
        })
    }

    /// Whether the reference is the one target and it is a card in the controller's graveyard.
    fn in_your_graveyard(&self, what: &Ref) -> bool {
        *what == Ref::Target(0)
            && self.target_is(|kind| {
                matches!(kind, Targetable::Object(selector)
                    if selector.0.contains(&Pred::In(ZoneKind::Graveyard))
                        && selector.0.contains(&Pred::OwnedBy(Ref::You)))
            })
    }

    /// Whether the reference is the one target or "up to one" target.
    fn at_most_one(&self, what: &Ref) -> bool {
        let up_to_one = Bounds::up_to(Some(Amount::Fixed(1)));
        self.single(what)
            || (matches!(what, Ref::Target(_))
                && self
                    .targets
                    .first()
                    .is_some_and(|spec| spec.bounds == up_to_one))
    }

    /// Whether the reference is the one target (or "up to one") and it is a permanent: not a spell, not a card in a zone.
    fn is_a_permanent(&self, what: &Ref) -> bool {
        self.at_most_one(what)
            && self.target_is(|kind| {
                matches!(kind, Targetable::Object(selector)
                    if !selector.0.iter().any(|pred| matches!(pred, Pred::In(_) | Pred::Spell)))
            })
    }

    /// Whether the reference is one target spell on the stack ("return target spell to its owner's hand").
    fn p158_is_a_spell(&self, what: &Ref) -> bool {
        self.at_most_one(what)
            && self.target_is(|kind| {
                matches!(kind, Targetable::Object(selector)
                    if selector.0.contains(&Pred::Spell)
                        && !selector.0.iter().any(|pred| matches!(pred, Pred::In(_))))
            })
    }

    /// Whether the reference is the one target specification that takes several objects, all permanents.
    fn are_permanents(&self, what: &Ref) -> bool {
        *what == Ref::Target(0)
            && !self.at_most_one(what)
            && self.target_is(|kind| {
                matches!(kind, Targetable::Object(selector)
                    if !selector.0.iter().any(|pred| matches!(pred, Pred::In(_) | Pred::Spell)))
            })
    }

    /// Whether the counters are put on a player other than you (the energy of "you get {E}{E}" has its own wording).
    fn player_gets(&self, on: &Ref) -> bool {
        match on {
            Ref::Opponents | Ref::EachPlayer => true,
            Ref::Target(0) => {
                self.target_is(|what| matches!(what, Targetable::Player | Targetable::Opponent))
            }
            _ => false,
        }
    }
    /// A `PutCountersOf` its controller puts (no `by`), in the words of `l292_counters_of`.
    fn r115_counters_of(&mut self, effect: &Effect) -> Option<String> {
        let Effect::PutCountersOf {
            on,
            of,
            each,
            one_kind,
            per_kind,
            by: None,
            ..
        } = effect
        else {
            return None;
        };
        self.l292_counters_of(on, of, each.as_ref(), *one_kind, *per_kind)
    }

    /// "put the same number and kind of counters on ~": the counters the triggering event put (`PutCountersOf.put`).
    fn r4706_same_counters(&mut self, effect: &Effect, on: &Ref) -> Option<String> {
        let Effect::PutCountersOf {
            of: Ref::Triggering,
            each: None,
            one_kind: false,
            per_kind: None,
            by: None,
            ..
        } = effect
        else {
            return None;
        };
        Some(format!(
            "put the same number and kind of counters on {}",
            self.counter_place(on, false)?
        ))
    }

    /// The object counters are put on, taken from or moved: "~", one target, or (with `several`) "each
    /// creature you control".
    fn counter_place(&mut self, place: &Ref, several: bool) -> Option<String> {
        match place {
            Ref::This => Some("~".to_owned()),
            Ref::Attached => Some("enchanted creature".to_owned()),
            // The creature that attacks enchanted player.
            Ref::Triggering | Ref::Dealer => Some("it".to_owned()),
            Ref::Bound(name) if name == TOKENS && self.made.is_some() => Some(
                if self.made == Some(true) {
                    "it"
                } else {
                    "each of them"
                }
                .to_owned(),
            ),
            // The target an earlier step named: "tap target creature and put a stun counter on it".
            Ref::Target(0)
                if super::written_memo::last_resort()
                    && self.named
                    && self.targets.len() == 1
                    && self.target_is(|what| matches!(what, Targetable::Object(_))) =>
            {
                Some(
                    if self.at_most_one(place) {
                        "it"
                    } else {
                        "each of them"
                    }
                    .to_owned(),
                )
            }
            Ref::Target(0)
                if self.at_most_one(place)
                    && self.target_is(|what| matches!(what, Targetable::Object(_))) =>
            {
                self.name_target()
            }
            Ref::Each(selector) if several => {
                Some(format!("each {}", phrase_text(selector, Form::Each)?))
            }
            Ref::Convoked if several => Some("each creature that convoked it".to_owned()),
            // Several targets: "each of up to three target creatures".
            Ref::Target(0) if several && self.are_permanents(place) => {
                Some(format!("each of {}", self.name_target()?))
            }
            _ => None,
        }
    }

    /// "put its counters on target creature you control"; "for each kind of counter on target permanent or player, give
    /// that permanent or player another counter of that kind"; with `one_kind`, "choose a counter on target permanent.
    /// Give that permanent another counter of that kind".
    fn g12b_counters_of(
        &mut self,
        on: &Ref,
        of: &Ref,
        each: Option<&Amount>,
        one_kind: bool,
    ) -> Option<String> {
        if one_kind {
            if !(each == Some(&Amount::Fixed(1))
                && *on == Ref::Target(0)
                && *of == Ref::Target(0)
                && self.single(on))
            {
                return None;
            }
            let target = self.name_target()?;
            let noun = target.strip_prefix("target ")?.to_owned();
            return Some(format!(
                "choose a counter on {target}. Give that {noun} another counter of that kind"
            ));
        }
        match (each, on, of) {
            (None, on, of) => {
                let whose = match of {
                    Ref::This => "~'s",
                    Ref::Triggering => "its",
                    _ => return None,
                };
                Some(format!(
                    "put {whose} counters on {}",
                    self.counter_place(on, false)?
                ))
            }
            (Some(Amount::Fixed(1)), Ref::Target(0), Ref::Target(0)) if self.single(on) => {
                let target = self.name_target()?;
                let noun = target.strip_prefix("target ")?.to_owned();
                Some(format!(
                    "for each kind of counter on {target}, give that {noun} another counter of that kind"
                ))
            }
            _ => None,
        }
    }

    /// "put a +1/+1 counter on ~", "remove two charge counters from target permanent", "move a
    /// +1/+1 counter from target creature onto ~".
    #[allow(clippy::too_many_lines)]
    fn counters(&mut self, effect: &Effect) -> Option<String> {
        if let Effect::RemoveCounters { from, .. } = effect
            && let Some(lose) = super::w13b_mill_rad::w13b_loses_all_text(effect, *from != Ref::You)
        {
            return Some(format!("{} {lose}", self.player(from)?));
        }
        Some(match effect {
            // A player gets counters: "target player gets four rad counters", "each opponent gets a poison counter".
            Effect::PutCounters {
                on,
                counter,
                count,
                by: None,
            } if self.player_gets(on) => {
                let player = self.player(on)?;
                format!("{player} gets {}", counters::text(counter, count)?)
            }
            Effect::PutCounters {
                on,
                counter,
                count,
                by: None,
            } => {
                // "put a +1/+1 counter on target creature for each Elf you control"
                let (each, tail) = match counted_parts(count) {
                    Some((each, tail)) => (each, format!(" {tail}")),
                    None => (count.clone(), String::new()),
                };
                let counters = counters::text(counter, &each)?;
                format!("put {counters} on {}{tail}", self.counter_place(on, true)?)
            }
            Effect::RemoveCounters {
                from,
                counter,
                count,
                up_to,
            } => {
                let counters = super::w2f_any_counters::w2f_text(counter.as_ref(), count)?;
                let up_to = if *up_to { "up to " } else { "" };
                format!(
                    "remove {up_to}{counters} from {}",
                    self.counter_place(from, true)?
                )
            }
            Effect::RemoveAllCounters { from, counter } => {
                let kind = match counter {
                    Some(counter) => format!("{} ", counters::kind_text(counter)?),
                    None => String::new(),
                };
                format!(
                    "remove all {kind}counters from {}",
                    self.counter_place(from, true)?
                )
            }
            Effect::MultiplyCounters {
                on,
                counter,
                factor,
            } => {
                let verb = match factor {
                    2 => "double",
                    3 => "triple",
                    _ => return None,
                };
                match (counter, on) {
                    (None, Ref::You) => {
                        format!("{verb} the number of each kind of counter you have")
                    }
                    (_, Ref::You) => return None,
                    (kind, on) => {
                        let counters = match kind {
                            Some(kind) => format!("{} counters", counters::kind_text(kind)?),
                            None => "each kind of counter".to_owned(),
                        };
                        format!(
                            "{verb} the number of {counters} on {}",
                            self.counter_place(on, true)?
                        )
                    }
                }
            }
            Effect::PutCountersOf { .. } => self.r115_counters_of(effect)?,
            Effect::MoveCounters {
                from,
                to,
                counter,
                count,
                up_to,
            } => {
                let counters = if *up_to {
                    counters::ep30_any_number_text(counter.as_ref(), count, from)?
                } else {
                    counters::ep21_move_text(counter.as_ref(), count, from)?
                };
                // Several objects give them up: "from other permanents you control", "from all creatures".
                let from = match from {
                    Ref::Each(selector) if *up_to => phrase_text(selector, Form::All)?,
                    Ref::Each(selector) => format!("all {}", phrase_text(selector, Form::All)?),
                    _ => self.counter_place(from, false)?,
                };
                format!(
                    "move {counters} from {from} onto {}",
                    self.counter_place(to, false)?
                )
            }
            _ => return None,
        })
    }

    /// An effect on a library: "shuffle your library", "look at the top card of your library",
    /// "put target card from your graveyard on the bottom of your library".
    fn library(&mut self, effect: &Effect) -> Option<String> {
        Some(match effect {
            Effect::Shuffle { who: Ref::You } => "shuffle your library".to_owned(),
            Effect::LookAtTop {
                who: Ref::You,
                count,
                bind,
            } => library::look_text(count, bind)?,
            Effect::Move {
                what,
                to:
                    Destination::Library {
                        place: Place::Below(below),
                        order: None,
                    },
                ..
            } => {
                let whose = if self.in_your_graveyard(what) {
                    "your"
                } else if self.is_a_permanent(what) || self.in_another_graveyard(what) {
                    "its owner's"
                } else {
                    return None;
                };
                format!(
                    "put {} into {whose} library {}",
                    self.object(what)?,
                    library::below_text(*below)?
                )
            }
            Effect::Move {
                what,
                to: Destination::Library { place, order: None },
                ..
            } => {
                let whose = if self.in_your_graveyard(what) {
                    "your"
                } else if self.is_a_permanent(what) || self.in_another_graveyard(what) {
                    "its owner's"
                } else {
                    return None;
                };
                format!(
                    "put {} {} {whose} library",
                    self.object(what)?,
                    library::place_text(*place)?
                )
            }
            _ => return None,
        })
    }

    /// "return target card from your graveyard to your hand", "return target creature to its owner's hand".
    fn returned_to_hand(&mut self, what: &Ref) -> Option<String> {
        if *what == other_dead_card() {
            Some("return it to its owner's hand".to_owned())
        } else if *what == Ref::This || *what == dead_card() {
            Some("return ~ to its owner's hand".to_owned())
        } else if self.in_your_graveyard(what) {
            Some(format!("return {} to your hand", self.object(what)?))
        } else if self.in_another_graveyard(what) {
            Some(format!("return {} to its owner's hand", self.object(what)?))
        } else if self.is_a_permanent(what) || self.are_permanents(what) {
            let tail = if self.at_most_one(what) {
                "its owner's hand"
            } else {
                "their owners' hands"
            };
            Some(format!("return {} to {tail}", self.object(what)?))
        } else if self.p158_is_a_spell(what) {
            Some(format!("return {} to its owner's hand", self.object(what)?))
        } else {
            None
        }
    }

    /// A token that is a copy: "create a token that's a copy of target creature you control", of "it" once the target
    /// has been named; `delayed` says a later sentence acts on the copy.
    fn copy_token(&mut self, effect: &Effect, delayed: bool) -> Option<String> {
        let Effect::CreateToken {
            token: TokenRef::CopyOf { of, .. },
            ..
        } = effect
        else {
            return None;
        };
        if let Ref::Each(selector) = of {
            // The player of "creature target player controls" is the target, named by the group.
            if selector.0.contains(&Pred::ControlledBy(Ref::Target(0))) {
                self.named = true;
            }
            return if delayed {
                None
            } else {
                copies::each_text(effect, selector)
            };
        }
        let copied = match of {
            Ref::This => "~".to_owned(),
            Ref::Attached => "enchanted creature".to_owned(),
            Ref::Paid => "the sacrificed creature".to_owned(),
            // The creature that died, as it last existed: "create a token that's a copy of that creature".
            Ref::Triggering => "that creature".to_owned(),
            Ref::Target(0) if self.is_a_permanent(of) => {
                if self.named {
                    "it".to_owned()
                } else {
                    self.name_target()?
                }
            }
            _ => return None,
        };
        copies::token_text(effect, &copied, delayed)
    }

    /// Whether the copy is made of several targets, so the sentences after it name several tokens.
    fn several_copies(&self, created: &Effect) -> bool {
        self.naming == Naming::ChosenFirst
            && copies::is_target_copy(created)
            && self.are_permanents(&Ref::Target(0))
    }

    /// The sentences of a token copy: one, or (`chosen`) the sentence that chooses the target and the one that makes a
    /// token for each of them.
    fn copy_sentences(&mut self, effect: &Effect, delayed: bool) -> Option<Vec<String>> {
        let Effect::CreateToken {
            token: TokenRef::CopyOf {
                of: Ref::Target(0), ..
            },
            count,
            tapped: false,
            ..
        } = effect
        else {
            return Some(vec![self.copy_token(effect, delayed)?]);
        };
        if self.naming != Naming::ChosenFirst
            || self.named
            || *count != Amount::one()
            || !(self.is_a_permanent(&Ref::Target(0)) || self.are_permanents(&Ref::Target(0)))
        {
            return Some(vec![self.copy_token(effect, delayed)?]);
        }
        let spec = self.targets.first()?;
        let Targetable::Object(selector) = &spec.what else {
            return None;
        };
        let noun = copies::chosen_kind(selector)?;
        let several = !spec.bounds.is_one();
        let target = self.name_target()?;
        let (each, copied) = if several {
            (format!("for each of those {noun}s"), format!("that {noun}"))
        } else {
            (format!("for each {noun} chosen this way"), "it".to_owned())
        };
        let token = copies::token_text(effect, &copied, delayed)?;
        Some(vec![format!("choose {target}"), format!("{each}, {token}")])
    }

    /// A change of the targets of the one target, named the first time.
    fn ep24_retarget(&mut self, effect: &Effect) -> Option<String> {
        if self.named {
            return None;
        }
        let text = super::ep24_retarget::ep24_retarget_text(effect, self.targets.first()?)?;
        self.named = true;
        Some(text)
    }

    /// A copy of a spell or an ability, or the card that becomes a copy of the target, naming the one target the first
    /// time.
    fn copy_effect(&mut self, effect: &Effect) -> Option<String> {
        if let Effect::BecomeCopy { .. } = effect {
            if !self.is_a_permanent(&Ref::Target(0)) {
                return None;
            }
            let target = self.name_target()?;
            return copy_spells::becomes_text(effect, &target);
        }
        // The spell or ability a trigger is about has no target to name.
        if let Effect::CopySpell {
            what: Ref::Triggering | Ref::This,
            ..
        }
        | Effect::CopyAbility {
            what: Ref::Dealer, ..
        } = effect
        {
            return copy_spells::cast_text(effect);
        }
        if self.named {
            return None;
        }
        let text = copy_spells::copy_text(effect, self.targets.first()?)?;
        self.named = true;
        Some(text)
    }

    /// The sentences of a permanent chosen and the target that becomes a copy of it, of a token copy and the same copy
    /// made more times when the spell was kicked, or of a group that becomes a copy of the target (after a sentence that
    /// chooses it or not), and the number of effects they cover.
    fn copy_group(&mut self, effects: &[Effect], chosen: bool) -> Option<(Vec<String>, usize)> {
        if let [
            choose @ Effect::Choose { .. },
            copy @ Effect::BecomeCopy { .. },
            ..,
        ] = effects
        {
            return Some((self.become_copy(choose, copy)?.to_vec(), 2));
        }
        let effect = effects.first()?;
        if let Some((one, _, many)) = kicked_copies::is_kicked_copy(effect) {
            let first = self.copy_token(one, false)?;
            return Some((vec![first, kicked_copies::more_text(many)?], 1));
        }
        if group_copies::is_group_copy(effect) {
            return Some((self.group_becomes(effect, chosen)?, 1));
        }
        // A token copy of the target chosen first, with nothing done to it later.
        if chosen
            && matches!(
                effect,
                Effect::CreateToken {
                    token: TokenRef::CopyOf {
                        of: Ref::Target(0),
                        ..
                    },
                    bind: None,
                    ..
                }
            )
        {
            return Some((self.copy_sentences(effect, false)?, 1));
        }
        None
    }

    /// The sentence of a group that becomes a copy of the target, or the two of a target chosen first.
    fn group_becomes(&mut self, copy: &Effect, chosen: bool) -> Option<Vec<String>> {
        if !self.is_a_permanent(&Ref::Target(0)) {
            return None;
        }
        let target = self.name_target()?;
        let kind = &self.targets.first()?.what;
        group_copies::texts(copy, &target, kind, chosen)
    }

    /// The two sentences of a permanent chosen and a target that becomes a copy of it.
    fn become_copy(&mut self, choose: &Effect, copy: &Effect) -> Option<[String; 2]> {
        if !matches!(
            copy,
            Effect::BecomeCopy {
                what: Ref::Target(0),
                ..
            }
        ) || !self.is_a_permanent(&Ref::Target(0))
        {
            return None;
        }
        let target = self.name_target()?;
        copy_spells::become_texts(choose, copy, &target)
    }

    /// A verb that acts on objects: "destroy target creature", "tap enchanted creature", "enchanted creature fights
    /// target creature".
    fn on_objects(&mut self, effect: &Effect) -> Option<String> {
        Some(match effect {
            Effect::Destroy { what, .. } => format!("destroy {}", self.object(what)?),
            Effect::Tap { what, bind: None } => format!("tap {}", self.object(what)?),
            Effect::Untap { what } => format!("untap {}", self.object(what)?),
            Effect::Unattach { what } => format!("unattach {}", self.object(what)?),
            Effect::TapOrUntap { what } => format!("tap or untap {}", self.object(what)?),
            Effect::Goad { what } if self.named && self.single(what) => "goad it".to_owned(),
            Effect::Goad { what } => format!("goad {}", self.object(what)?),
            Effect::EndGoad { what } => format!("{} is no longer goaded", self.object(what)?),
            Effect::Suspect { what } if self.named && self.single(what) => "suspect it".to_owned(),
            Effect::Suspect { what } => format!("suspect {}", self.object(what)?),
            Effect::Fight {
                what: Ref::Triggering,
                with,
                excess_as: None,
            } => format!("that creature fights {}", self.object(with)?),
            Effect::Fight {
                what,
                with,
                excess_as: None,
            } => {
                format!("{} fights {}", self.object(what)?, self.object(with)?)
            }
            Effect::Regenerate { what, then } if then.is_empty() => {
                format!("regenerate {}", self.object(what)?)
            }
            Effect::R116Assimilate { what } => format!("assimilate {}", self.object(what)?),
            Effect::Counter { what, bind: None } => format!("counter {}", self.object(what)?),
            _ => return None,
        })
    }

    /// The sentence of a "you may" over the effects of one choice.
    fn may_effects(&mut self, effects: &[Effect]) -> Option<String> {
        Some(match effects {
            [inner] if is_imperative(inner) => format!("you may {}", self.effect(inner)?),
            [
                inner @ (Effect::GainLife { who: Ref::You, .. }
                | Effect::LoseLife { who: Ref::You, .. }),
            ] => {
                format!("you may {}", self.predicate(inner, false)?)
            }
            [choose @ Effect::Choose { .. }, moved @ Effect::Move { .. }] => {
                format!("you may {}", put_onto::put_onto_text(choose, moved)?)
            }
            _ => self
                .may_have(effects)
                .or_else(|| self.may_have_lose(effects))
                .or_else(|| self.may_do(effects))
                .or_else(|| may_flicker::text(effects))?,
        })
    }

    /// An effect as a sentence without its first capital and its period.
    #[allow(clippy::too_many_lines)]
    fn effect(&mut self, effect: &Effect) -> Option<String> {
        Some(match effect {
            Effect::DealDamage { .. } if unpreventable(effect) => self.g11b_hard(effect)?,
            Effect::ChangeTargets { .. } => self.ep24_retarget(effect)?,
            Effect::CopySpell { .. } | Effect::CopyAbility { .. } | Effect::BecomeCopy { .. } => {
                self.copy_effect(effect)?
            }
            Effect::DelayedTrigger {
                this_turn: true, ..
            } => super::w2g_next_cast::w2g_next_cast_text(effect)
                .or_else(|| self.r11w_leaves_this_turn(effect))
                .or_else(|| rmt3_enters::rmt3_next_cast_text(effect))?,
            Effect::Scry { who: Ref::You, .. }
            | Effect::Draw { who: Ref::You, .. }
            | Effect::Mill { who: Ref::You, .. }
            | Effect::Discard { who: Ref::You, .. } => your_cards(effect)?,
            Effect::Shuffle { who: Ref::You }
            | Effect::LookAtTop { .. }
            | Effect::Move {
                to: Destination::Library { .. },
                ..
            } => self.library(effect).or_else(|| self.moved(effect))?,
            Effect::Sacrifice {
                who: Ref::You,
                filter,
                count,
                ..
            } if filter.0 == [Pred::This] && count.is_one() => "sacrifice ~".to_owned(),
            Effect::Sacrifice {
                who: Ref::You,
                filter,
                count,
                ..
            } if filter.0 == [Pred::Is(Ref::Triggering)] && count.is_one() => {
                "sacrifice that permanent".to_owned()
            }
            Effect::ExileTop { who, .. } if !matches!(who, Ref::You | Ref::Triggering) => {
                let subject = self.acting(who)?;
                format!("{subject} {}", super::their_top::phrase(effect)?)
            }
            // "Target player scries 3." (Bumi, King of Three Trials); "you" scries above.
            Effect::Scry { who, count } if matches!(who, Ref::Target(_)) => {
                format!("{} scries {}", self.acting(who)?, points_text(count)?)
            }
            Effect::Draw { who, .. }
            | Effect::Mill { who, .. }
            | Effect::Discard { who, .. }
            | Effect::GainLife { who, .. }
            | Effect::LoseLife { who, .. }
            | Effect::Shuffle { who }
            | Effect::Sacrifice { who, .. } => {
                let subject = self.acting(who)?;
                format!("{subject} {}", self.predicate(effect, *who != Ref::You)?)
            }
            Effect::Move {
                what,
                to: Destination::Hand,
                ..
            } => self.returned_to_hand(what).or_else(|| self.moved(effect))?,
            Effect::AddMana { .. } => self.mana_added_by(effect)?,
            // "look at target player's hand" (wf26).
            Effect::LookAtHand { only: Some(_), .. } => return None,
            Effect::LookAtHand { of: Ref::You, .. } => "look at your hand".to_owned(),
            Effect::LookAtHand { of, .. } => format!("look at {}'s hand", self.player(of)?),
            // "look at target face-down creature" (r40-4).
            Effect::LookAtFaceDown { what } => format!("look at {}", self.object(what)?),
            Effect::RingTempts { who: Ref::You } => "the Ring tempts you".to_owned(),
            // "you get {E}{E}": energy is a counter on the player, written with its symbol.
            // "you get {TK}{TK}": tickets are counters on the player too (CR 107.17).
            Effect::PutCounters {
                on: Ref::You,
                counter: CounterKind::Other(ticket),
                count,
                by: None,
            } if ticket == super::effects::TICKET => {
                format!("you get {}", costs::tickets_text(count)?)
            }
            Effect::PutCounters { count, .. } if gets_energy(effect) => {
                format!("you get {}", costs::energy_text(count)?)
            }
            Effect::PutCounters {
                on: Ref::You | Ref::Triggering,
                counter,
                ..
            } if super::w7b_player_counters::w7b_player_kind(counter) => {
                super::w7b_player_counters::w7b_player_gets(effect)?
            }
            Effect::PutCountersOf { on, put: true, .. } => self.r4706_same_counters(effect, on)?,
            effect if is_counters(effect) => self.counters(effect)?,
            Effect::CreateToken { .. } => self.created(effect)?,
            Effect::DealDamage {
                amount: Amount::Divided,
                ..
            } => self.divided(effect)?,
            Effect::DealDamage {
                source: Some(_), ..
            } => self.damage_by(effect)?,
            Effect::DealDamage {
                source: None,
                to,
                amount,
                ..
            } => format!(
                "~ deals {} damage to {}",
                points_text(amount)?,
                self.recipient(to)?
            ),
            Effect::Destroy { .. }
            | Effect::Tap { .. }
            | Effect::Untap { .. }
            | Effect::TapOrUntap { .. }
            | Effect::Goad { .. }
            | Effect::Suspect { .. }
            | Effect::Fight { .. }
            | Effect::Regenerate { .. }
            | Effect::Unattach { .. }
            | Effect::R116Assimilate { .. }
            | Effect::Counter { .. } => self.on_objects(effect)?,
            Effect::Continuous {
                affected,
                mods,
                duration:
                    duration @ (Duration::UntilEndOfTurn
                    | Duration::UntilYourNextTurn
                    | Duration::UntilYourNextUpkeep),
            } => self.pump(affected, mods, duration)?,
            Effect::May {
                who: Ref::You,
                effects,
                bind: None,
            } => self.may_effects(effects)?,
            Effect::Pay {
                who,
                cost,
                times,
                paid,
                unpaid,
            } if times.is_one() => self.w20c_payment(who, cost, paid, unpaid)?,
            _ => return self.other_effect(effect),
        })
    }

    /// An exile with no binding: "exile target creature", and "... until ~ leaves the battlefield" with the duration.
    fn exiled(&mut self, effect: &Effect) -> Option<String> {
        match effect {
            // The card of a trigger that put it into a graveyard is "it" in what that trigger does about it.
            Effect::Exile {
                what,
                bind: None,
                duration: None,
            } if *what == dead_card() || *what == other_dead_card() => Some("exile it".to_owned()),
            // A target exiled and bound for a later step ("the mana value of the permanent exiled this way") is the same.
            Effect::Exile {
                what,
                bind,
                duration: None,
            } if bind.is_none() || matches!(what, Ref::Target(_)) => {
                Some(format!("exile {}", self.object(what)?))
            }
            Effect::Exile {
                what,
                bind: None,
                duration: Some(Duration::WhileSourceOnBattlefield),
            } => Some(format!(
                "exile {} until ~ leaves the battlefield",
                self.object(what)?
            )),
            Effect::Exile {
                what,
                bind: None,
                duration: Some(Duration::UntilOpponentBecomesMonarch),
            } => Some(format!(
                "exile {} until an opponent becomes the monarch",
                self.object(what)?
            )),
            _ => None,
        }
    }

    /// A move that is a mass move, a cast or a keyword action.
    fn moved(&mut self, effect: &Effect) -> Option<String> {
        mass_moves::text(effect)
            .or_else(|| self.hand_shuffled(effect))
            .or_else(|| hand_returns::all_text(effect))
            .or_else(|| cast::text(effect))
            .or_else(|| self.keyword_action(effect))
            .or_else(|| super::zm1_moves::zm1_move_text(effect))
    }

    /// The effects with a wording of their own: a card returned to the battlefield, the casting and the keyword actions.
    /// "remove enchanted creature from combat".
    fn left_combat(&mut self, effect: &Effect) -> Option<String> {
        let Effect::RemoveFromCombat {
            what,
            unblock: false,
        } = effect
        else {
            return None;
        };
        Some(format!("remove {} from combat", self.object(what)?))
    }

    /// "target unblocked attacking creature becomes blocked", "attacking creatures become blocked": the verb agrees
    /// with its subject.
    fn rmt1_become_blocked(&mut self, effect: &Effect) -> Option<String> {
        let Effect::BecomeBlocked { what } = effect else {
            return None;
        };
        let one = *what == Ref::This || self.single(what);
        let verb = if one {
            "becomes blocked"
        } else {
            "become blocked"
        };
        let subject = self.object(what)?;
        // "Attacking creatures become blocked.": a group is named without "all".
        let subject = match what {
            Ref::Each(_) => subject
                .strip_prefix("all ")
                .map_or(subject.clone(), str::to_owned),
            _ => subject,
        };
        Some(format!("{subject} {verb}"))
    }

    /// "put target nonland permanent into its owner's library just beneath the top X cards of that library".
    fn rmt1_beneath(&mut self, effect: &Effect) -> Option<String> {
        let Effect::PutBeneathTop {
            what,
            below: Amount::X,
        } = effect
        else {
            return None;
        };
        self.is_a_permanent(what).then_some(())?;
        Some(format!(
            "put {} into its owner's library just beneath the top X cards of that library",
            self.object(what)?
        ))
    }

    /// "that player loses all unspent mana", "you lose all unspent mana".
    fn rmt1_unspent(&mut self, effect: &Effect) -> Option<String> {
        let Effect::LoseUnspentMana { who } = effect else {
            return None;
        };
        let (subject, verb) = match who {
            Ref::You => ("you".to_owned(), "lose"),
            Ref::Target(0) if self.named => ("that player".to_owned(), "loses"),
            other => (self.object(other)?, "loses"),
        };
        Some(format!("{subject} {verb} all unspent mana"))
    }

    /// {1} paid X times is "{X}" (r5b).
    fn r5b_x_payment(&mut self, effect: &Effect) -> Option<String> {
        let Effect::Pay {
            who,
            cost,
            times: Amount::X,
            paid,
            unpaid,
        } = effect
        else {
            return None;
        };
        let [CostItem::Mana(mana)] = cost.0.as_slice() else {
            return None;
        };
        (mana.to_string() == "{1}").then_some(())?;
        let x = Cost(vec![CostItem::Mana("{X}".parse().ok()?)]);
        self.w20c_payment(who, &x, paid, unpaid)
    }

    fn other_effect(&mut self, effect: &Effect) -> Option<String> {
        if let Effect::Continuous {
            affected,
            mods,
            duration: Duration::NextUntapStep,
        } = effect
            && matches!(mods.as_slice(), [Modification::DoesntUntap])
        {
            return self.r5c_held_down(affected);
        }
        if let Some(text) = self.l294_turn_window(effect) {
            return Some(text);
        }
        self.graveyard_exile(effect)
            .or_else(|| self.r5b_x_payment(effect))
            .or_else(|| self.library_exile(effect))
            .or_else(|| self.exiled(effect))
            .or_else(|| self.left_combat(effect))
            .or_else(|| self.rmt1_become_blocked(effect))
            .or_else(|| self.rmt1_beneath(effect))
            .or_else(|| self.rmt1_unspent(effect))
            .or_else(|| self.reanimated(effect))
            .or_else(|| super::ep33_face_down::ep33_put_face_down(effect))
            .or_else(|| mass_moves::text(effect))
            .or_else(|| all_graveyards::text(effect))
            .or_else(|| cast::text(effect))
            .or_else(|| self.c11b_cast(effect))
            .or_else(|| self.keyword_action(effect))
            .or_else(|| super::wf24_token_bind::wf24_attach_to_event(effect))
            .or_else(|| self.controller_search(effect))
            .or_else(|| self.control_for_good(effect))
            .or_else(|| self.w6e_exchanged(effect))
            .or_else(|| Self::w20c_owners(effect))
            .or_else(|| self.r7d_combat(effect))
            .or_else(|| self.r7d_die_exiled(effect))
            .or_else(|| self.r7d_blocks_source(effect))
            .or_else(|| self.r7d_while_tapped(effect))
            .or_else(|| self.e10b_sealed(effect))
            .or_else(|| r11w_batch::each_player_damage(effect))
            .or_else(|| rmt3_enters::rmt3_shield_text(effect))
            .or_else(|| rmt3_enters::rmt3_spell_enters_text(effect))
            .or_else(|| self.rmt3_skip(effect))
            .or_else(|| self.r5501_attack_at(effect))
            .or_else(|| self.r5501_base_equal(effect))
            .or_else(|| Self::r280_skip_turn(effect))
            .or_else(|| rmt3_enters::rmt3_flash_text(effect))
            .or_else(|| r287_words::r287_text(effect))
            .or_else(|| r307c_words::r307c_text(effect))
            .or_else(|| super::zm1_moves::zm1_move_text(effect))
    }

    /// An exile face down that no player may look at (CR 406.3) reads as the same exile with "face down" after it: "exile
    /// all cards from your hand face down". A card hidden for a player to look at reads otherwise.
    fn e10b_sealed(&mut self, effect: &Effect) -> Option<String> {
        let Effect::ExileHidden {
            what,
            bind,
            held: false,
            sealed: true,
        } = effect
        else {
            return None;
        };
        let plain = Effect::Exile {
            what: what.clone(),
            bind: bind.clone(),
            duration: None,
        };
        Some(format!("{} face down", self.other_effect(&plain)?))
    }

    /// The cast of the target during the resolution and the exile of that spell (`c11b_cast_target`).
    fn c11b_cast(&mut self, effect: &Effect) -> Option<String> {
        let target = self.targets.first().map(|spec| &spec.what);
        super::c11b_cast_target::c11b_exile_text(effect, target)
            .or_else(|| super::c11b_cast_target::c11b_cast_text(effect, || self.name_target()))
    }

    /// A search another player may make: "its controller may search their library for a basic land card, put it onto
    /// the battlefield, then shuffle".
    fn controller_search(&mut self, effect: &Effect) -> Option<String> {
        let Effect::May {
            who,
            effects,
            bind: None,
        } = effect
        else {
            return None;
        };
        let owner = self.player(who)?;
        library::may_search_text(&owner, who, effects)
    }

    /// A card of your graveyard that returns to the battlefield: "return target creature card from your graveyard to the
    /// battlefield".
    fn reanimated(&mut self, effect: &Effect) -> Option<String> {
        let Effect::Move {
            what,
            to:
                Destination::Battlefield {
                    tapped,
                    under,
                    transformed: false,
                    counters,
                },
            ..
        } = effect
        else {
            return None;
        };
        let tapped = if *tapped { " tapped" } else { "" };
        let entering = match counters.as_slice() {
            [] => String::new(),
            [(counter, number)] => format!(
                " with {} on it",
                counters::text(counter, &Amount::Fixed(i32::try_from(*number).ok()?))?
            ),
            _ => return None,
        };
        match under {
            // The card of a creature that died returns to its owner: "return it to the battlefield tapped under its
            // owner's control".
            None if entering.is_empty() && *what == other_dead_card() => Some(format!(
                "return it to the battlefield{tapped} under its owner's control"
            )),
            None if self.in_your_graveyard(what) => Some(format!(
                "return {} to the battlefield{tapped}{entering}",
                self.object(what)?
            )),
            Some(Ref::You) if entering.is_empty() && *what == other_dead_card() => Some(format!(
                "return it to the battlefield{tapped} under your control"
            )),
            // A card of another graveyard enters under the control of the player who takes it.
            Some(Ref::You) if entering.is_empty() && self.in_another_graveyard(what) => {
                Some(format!(
                    "put {} onto the battlefield{tapped} under your control",
                    self.object(what)?
                ))
            }
            _ => None,
        }
    }

    /// Whether the reference is the one target and it is a card in a graveyard that is not the controller's, or a card
    /// exiled with the source, whoever owns it (cp6).
    fn in_another_graveyard(&self, what: &Ref) -> bool {
        *what == Ref::Target(0)
            && self.target_is(|kind| {
                matches!(kind, Targetable::Object(selector)
                    if (selector.0.contains(&Pred::In(ZoneKind::Graveyard))
                        && !selector.0.contains(&Pred::OwnedBy(Ref::You)))
                        || super::cp6_inner::cp6_is_exiled_with(&selector.0))
            })
    }

    /// The effects after a condition, as steps joined by "and": "remove all of them and transform ~".
    /// "target creature phases out", "all permanents you control phase out": the verb agrees with its subject, and a
    /// duration and "Tap that creature as it phases in this way" follow it.
    fn w7e_phase_out_text(
        &mut self,
        what: &Ref,
        duration: Option<Duration>,
        tapped: bool,
    ) -> Option<String> {
        matches!(what, Ref::This | Ref::Target(0) | Ref::Each(_)).then_some(())?;
        let one = *what == Ref::This || self.single(what);
        let verb = if one { "phases out" } else { "phase out" };
        let noun = self
            .targets
            .first()
            .filter(|_| self.single(what))
            .and_then(|spec| match &spec.what {
                Targetable::Object(selector) => super::w11b_phase::w11b_noun(selector),
                _ => None,
            });
        let tail = super::w11b_phase::w11b_phase_tail_text(duration, tapped, noun)?;
        // "Untap target creature you control. It phases out ...": a target named before is "it".
        let subject = if *what == Ref::Target(0) && self.named {
            "it".to_owned()
        } else {
            self.object(what)?
        };
        Some(format!("{subject} {verb}{tail}"))
    }

    fn consequence(&mut self, condition: &Condition, then: &[Effect]) -> Option<String> {
        // "if the gift was promised, all permanents you control phase out, and until your next turn, ...".
        if let Some((text, taken)) = super::w7e_phase::w7e_phased_and_protected_text(then)
            .or_else(|| super::w7e_phase::w7e_protected_text(then))
            && taken == then.len()
        {
            return Some(text);
        }
        let mut steps = Vec::with_capacity(then.len());
        for effect in then {
            steps.push(match conditional::remove_all_text(condition, effect) {
                Some(text) => text,
                None => self.effect(effect)?,
            });
        }
        (!steps.is_empty()).then(|| join_list(&steps))
    }

    /// "turn ~ face down", "harness ~": the keyword actions of pack rmt8 on an object.
    fn rmt8_action(&mut self, effect: &Effect, what: &Ref) -> Option<String> {
        let object = self.object(what)?;
        Some(match effect {
            Effect::TurnFaceDown { .. } => format!("turn {object} face down"),
            Effect::Harness { .. } => format!("harness {object}"),
            _ => return None,
        })
    }

    /// "surveil 2", "proliferate", "transform ~", "you become the monarch", "return ~ from your graveyard to the
    /// battlefield", "if there are five or more charge counters on ~, transform ~": a keyword action, a designation,
    /// the card returning itself or an effect on a condition.
    #[allow(clippy::too_many_lines)] // one arm for each keyword action
    fn keyword_action(&mut self, effect: &Effect) -> Option<String> {
        if let Some(text) = Self::card_returning_itself(effect) {
            return Some(text);
        }
        Some(match effect {
            Effect::WinGame { who } => format!(
                "{} {} the game",
                self.player(who)?,
                if *who == Ref::You { "win" } else { "wins" }
            ),
            // "you lose the game" is left to the writers of its own sentences (a pact's upkeep payment).
            Effect::LoseGame { who } if *who != Ref::You => {
                format!("{} loses the game", self.player(who)?)
            }
            Effect::Surveil {
                who: Ref::You,
                count,
                ..
            } => format!("surveil {}", points_text(count)?),
            Effect::Proliferate { who: Ref::You, .. } => "proliferate".to_owned(),
            Effect::Incubate { who, count } => match who {
                Ref::You => format!("incubate {}", points_text(count)?),
                _ => format!("{} {}", self.player(who)?, self.predicate(effect, true)?),
            },
            Effect::Conjure { who: Ref::You, .. } | Effect::Seek { who: Ref::You, .. } => {
                digital_text(effect)?
            }
            Effect::TimeTravel { who: Ref::You } => "time travel".to_owned(),
            Effect::Learn { who: Ref::You } => "learn".to_owned(),
            Effect::Monstrosity { count } => format!("monstrosity {}", points_text(count)?),
            Effect::Adapt { count } => format!("adapt {}", points_text(count)?),
            Effect::Bolster { count, bind: None } => format!("bolster {}", points_text(count)?),
            Effect::Empower { count } => format!("empower Jace {}", points_text(count)?),
            Effect::Amass {
                who,
                subtype,
                count,
                bind: None,
            } => match who {
                Ref::You => amass_text(subtype, count)?,
                _ => format!("{} {}", self.player(who)?, self.predicate(effect, true)?),
            },
            Effect::Explore {
                what: what @ (Ref::This | Ref::Target(0)),
            } => format!("{} explores", self.object(what)?),
            Effect::Connive {
                what: what @ (Ref::This | Ref::Target(0) | Ref::Convoked),
                count,
            } => format!("{} connives{}", self.object(what)?, connive_count(count)?),
            Effect::PhaseOut {
                what,
                duration,
                tapped,
                held: None,
                r112_visit_roll: None,
            } => self.w7e_phase_out_text(what, duration.clone(), *tapped)?,
            Effect::Attach {
                what: Ref::This,
                to: to @ Ref::Target(0),
                bind: None,
            } => format!("attach ~ to {}", self.object(to)?),
            // A target permanent attached to the source (cp6).
            Effect::Attach {
                what: what @ Ref::Target(0),
                to: Ref::This,
                bind: None,
            } if self.is_a_permanent(what) || self.are_permanents(what) => {
                format!("attach {} to ~", self.object(what)?)
            }
            Effect::Transform { what } => format!("transform {}", self.object(what)?),
            Effect::Flip { what } => format!("flip {}", self.object(what)?),
            Effect::TurnFaceUp { what } => format!("turn {} face up", self.object(what)?),
            Effect::TurnFaceDown { what } | Effect::Harness { what } => {
                self.rmt8_action(effect, what)?
            }
            Effect::EndTurn => "end the turn".to_owned(),
            Effect::R117EndCombat => "end the combat phase".to_owned(),
            Effect::LoseGame { who: Ref::You } => "you lose the game".to_owned(),
            Effect::Plot { what } => format!("exile {}. It becomes plotted", self.object(what)?),
            // The card an earlier step exiled and named is "it".
            Effect::GainSuspend {
                what: Ref::Bound(_),
                unless_has,
            } => super::r372_suspend::gain_text("it", *unless_has),
            Effect::GainSuspend { what, unless_has } => {
                super::r372_suspend::gain_text(&self.object(what)?, *unless_has)
            }
            Effect::Prepare { what } | Effect::Unprepare { what } => {
                super::prepare::becomes_prepared_text(effect, &self.object(what)?)?
            }
            Effect::If {
                condition: Condition::Not(_),
                ..
            } if spent::unless_text(effect).is_some() => spent::unless_text(effect)?,
            Effect::If {
                condition,
                then,
                otherwise,
            } if otherwise.is_empty() => {
                let texts = if_texts::of(condition, self.targets);
                let text = texts.get(self.condition).or(texts.first())?;
                format!("if {text}, {}", self.consequence(condition, then)?)
            }
            Effect::Manifest { .. } | Effect::Cloak { .. } => {
                let subject = self.player(manifest::who(effect)?)?;
                manifest::text(effect, &subject)?
            }
            Effect::BecomeDayNight { .. }
            | Effect::If {
                condition: Condition::IsDay | Condition::IsNight,
                ..
            } if super::day_night::effect_text(effect).is_some() => {
                super::day_night::effect_text(effect)?
            }
            Effect::CreateEmblem { who, abilities } => {
                let subject = self.player(who)?;
                super::w6b_emblem::w6b_text(&subject, *who == Ref::You, abilities)?
            }
            Effect::UnlockDoor { who } => super::dk1c5_rooms::dk1c5_unlock_text(who)?,
            Effect::OpenAttraction { .. }
            | Effect::RollToVisit { .. }
            | Effect::ClaimPrize { .. } => super::un33_attractions::un33_effect_text(effect)?,
            Effect::P170bAssemble { .. } => super::p170c_contraptions::p170c_assemble_text(effect)?,
            Effect::PutSticker {
                who,
                on,
                kind,
                up_to,
                r114_free_at_most,
            } => super::un34_stickers::un34_put_text(
                who,
                on,
                *kind,
                *up_to,
                r114_free_at_most.as_ref(),
            )?,
            Effect::ChooseValue {
                who: Ref::You,
                kind: crate::effect::ValueKind::Letter,
                bind,
            } if bind == super::r6101_stickers::LETTER => "choose a letter".to_owned(),
            Effect::Either { first, second } => self.dk1c5_either_text(first, second)?,
            Effect::Venture { who, undercity } => {
                let into = if *undercity {
                    "Undercity"
                } else {
                    "the dungeon"
                };
                if *who == Ref::You {
                    format!("venture into {into}")
                } else {
                    format!("{} ventures into {into}", self.player(who)?)
                }
            }
            Effect::BecomeMonarch { .. } | Effect::TakeInitiative { .. } => {
                return self.w15a_designation(effect);
            }
            _ => return self.module_effect(effect),
        })
    }

    /// "you become the monarch", "you take the initiative".
    fn w15a_designation(&mut self, effect: &Effect) -> Option<String> {
        let (who, verb, designation) = match effect {
            Effect::BecomeMonarch { who } => (who, "become", "the monarch"),
            Effect::TakeInitiative { who } => (who, "take", "the initiative"),
            _ => return None,
        };
        let s = if *who == Ref::You { "" } else { "s" };
        Some(format!("{} {verb}{s} {designation}", self.player(who)?))
    }

    /// "return ~ from your graveyard to the battlefield", "shuffle ~ into its owner's library".
    fn card_returning_itself(effect: &Effect) -> Option<String> {
        match effect {
            Effect::Move {
                what: Ref::This,
                to:
                    Destination::Battlefield {
                        tapped,
                        under: None,
                        transformed: false,
                        counters,
                    },
                ..
            } => {
                let entering = match counters.as_slice() {
                    [] => String::new(),
                    [(counter, number)] => format!(
                        " with {} on it",
                        counters::text(counter, &Amount::Fixed(i32::try_from(*number).ok()?))?
                    ),
                    _ => return None,
                };
                Some(format!(
                    "return ~ from your graveyard to the battlefield{}{entering}",
                    if *tapped { " tapped" } else { "" }
                ))
            }
            Effect::Move {
                what,
                to:
                    Destination::Library {
                        place: Place::Shuffled,
                        order: None,
                    },
                ..
            } if *what == Ref::This || *what == dead_card() => {
                Some("shuffle ~ into its owner's library".to_owned())
            }
            _ => None,
        }
    }

    /// "counter target spell unless its controller pays {2}", "you may pay {1}. If you do, draw a card".
    fn payment(
        &mut self,
        who: &Ref,
        cost: &Cost,
        paid: &[Effect],
        unpaid: &[Effect],
    ) -> Option<String> {
        match (paid, unpaid) {
            ([], [inner]) => {
                let happens = self.effect(inner)?;
                // The players are asked in turn until one pays: "unless any player pays".
                let payer = if *who == Ref::EachPlayer {
                    "any player".to_owned()
                } else {
                    self.player(who)?
                };
                let unless = payments::unless_text(&payer, who, cost)
                    .or_else(|| payments::unless_sacrifice_text(who, cost))?;
                Some(format!("{happens} {unless}"))
            }
            ([_, ..], []) if *who == Ref::You => {
                if let Some(back) = super::t20e_payments::t20e_attacking_text(paid) {
                    return payments::may_pay_text(cost, &back);
                }
                let mut texts = Vec::new();
                for effect in paid {
                    texts.push(self.effect(effect)?);
                }
                payments::may_pay_text(cost, &texts.join(", then "))
            }
            _ => None,
        }
    }

    /// "Each player shuffles their hand and graveyard into their library, then draws seven cards": a step of each player
    /// shuffling cards away and their draw, one sentence with one subject.
    fn ep31_each_shuffles_then_draws(&mut self, effects: &[Effect]) -> Option<(String, usize)> {
        let [
            first @ Effect::Move { .. },
            Effect::Draw {
                who: Ref::EachPlayer,
                count,
                ..
            },
            ..,
        ] = effects
        else {
            return None;
        };
        let moved = self.effect(first)?;
        (moved.starts_with("each player shuffles ") && !moved.contains(", then")).then_some(())?;
        Some((format!("{moved}, then draws {}", cards_text(count)?), 2))
    }

    /// Two steps that are one sentence, which no joint splits: an explore twice, or a mill and the change it counts.
    fn then_steps(&mut self, effects: &[Effect]) -> Option<(String, usize)> {
        self.explore_twice(effects)
            .or_else(|| self.g8e_shield_pair(effects))
            .or_else(|| self.w22_shields(effects))
            .or_else(|| self.mill_then_change(effects))
            .or_else(|| self.r4710_if_they_do(effects))
            .or_else(|| r4710_steps::r4710_may_put_revealed(effects))
            .or_else(|| r4710_steps::r4710_from_hand(effects))
            .or_else(|| self.move_instead(effects))
            .or_else(|| self.either_way(effects))
            .or_else(|| self.flicker_targets(effects))
            .or_else(|| self.counter_or_not(effects))
            .or_else(|| self.chosen_then_group(effects))
            .or_else(|| opponent_picks::text(effects))
            .or_else(|| self.library_steps(effects))
            .or_else(|| self.library_then_return(effects))
            .or_else(|| wheel_text(effects))
            .or_else(|| self.ep31_each_shuffles_then_draws(effects))
            .or_else(|| self.w2b_you_and_each(effects))
            .or_else(|| self.you_and_each_create(effects))
            .or_else(|| untapped::text(effects))
            .or_else(|| free_casts::text(effects))
            .or_else(|| self.opponent_exiles(effects))
            .or_else(|| self.opponent_exiles_for_the_turn(effects))
            .or_else(|| populated::text(effects))
            .or_else(|| revealed::text(effects))
            .or_else(|| self.mill_then_hand(effects))
            .or_else(|| self.w20c_untapped_taken(effects))
            .or_else(|| self.w20c_taken_changed(effects))
            .or_else(|| self.tc34_text_change(effects))
            .or_else(|| self.tc34_take_spell(effects))
            .or_else(|| Self::untapped_and_controlled(effects))
            .or_else(|| self.stolen(effects))
            .or_else(|| self.w6e_stolen(effects))
            .or_else(|| self.c10_uc_held(effects))
            .or_else(|| self.c7_untap_held(effects))
            .or_else(|| self.r7d_countered_exiled(effects))
            .or_else(|| self.rmt2_countered_into_library(effects))
            .or_else(|| super::r4703_reads::r4703_copy_all_text(effects))
            .or_else(|| Self::rmt2_destroy_either(effects))
            .or_else(|| self.r7d_tapped_held(effects))
            .or_else(|| self.taken_and_typed(effects))
            .or_else(|| self.af_steps(effects))
            .or_else(|| rmt3_enters::rmt3_flash_and_shield(effects))
            .or_else(|| self.owner_shuffles(effects))
            .or_else(|| super::w7e_phase::w7e_phased_and_protected_text(effects))
            .or_else(|| super::w7e_phase::w7e_protected_text(effects))
            .or_else(|| super::w11b_phase::w11b_untap_then_phase_out_text(effects))
            .or_else(|| self.macro_action(effects))
            // Populate is two steps and one word.
            .or_else(|| copies::is_populate(effects).then(|| ("populate".to_owned(), 2)))
    }

    /// A keyword action of the macro table; earthbend names its target without writing it.
    fn macro_action(&mut self, effects: &[Effect]) -> Option<(String, usize)> {
        let found = super::keyword_actions::text(effects, |on| self.object(on))?;
        self.named |= found.0.starts_with("earthbend");
        Some(found)
    }

    /// "~ explores, then it explores again": one creature that explores twice is one sentence, which no joint splits.
    fn explore_twice(&mut self, effects: &[Effect]) -> Option<(String, usize)> {
        let [
            Effect::Explore { what: first },
            Effect::Explore { what: second },
            ..,
        ] = effects
        else {
            return None;
        };
        if first != second || !matches!(first, Ref::This | Ref::Target(0)) {
            return None;
        }
        let subject = self.object(first)?;
        Some((format!("{subject} explores, then it explores again"), 2))
    }

    /// "mill two cards, then ~ gets +X/+X until end of turn": the change counts what the mill left, so it is one
    /// sentence, which no joint splits.
    fn mill_then_change(&mut self, effects: &[Effect]) -> Option<(String, usize)> {
        let [
            mill @ Effect::Mill { who: Ref::You, .. },
            change @ Effect::Continuous {
                affected: Ref::This,
                ..
            },
            ..,
        ] = effects
        else {
            return None;
        };
        let (mill, change) = (self.effect(mill)?, self.effect(change)?);
        Some((format!("{mill}, then {change}"), 2))
    }

    /// Tokens created: "create a Treasure token" for you, "target opponent creates a Treasure token" for another player.
    fn created(&mut self, effect: &Effect) -> Option<String> {
        match effect {
            Effect::CreateToken { who, .. } if *who != Ref::You => {
                let player = self.player(who)?;
                // A copy another player makes: "each of your teammates creates a token that's a copy of ~".
                let made = create::text(effect, self.per).or_else(|| {
                    let mut yours = effect.clone();
                    if let Effect::CreateToken { who, .. } = &mut yours {
                        *who = Ref::You;
                    }
                    self.copy_token(&yours, false)?
                        .strip_prefix("create ")
                        .map(|rest| format!("creates {rest}"))
                })?;
                Some(format!("{player} {made}"))
            }
            _ => create::text(effect, self.per).or_else(|| self.copy_token(effect, false)),
        }
    }

    /// The effects of the modules that write their own words; a player who acts is named first.
    fn module_effect(&mut self, effect: &Effect) -> Option<String> {
        if matches!(effect, Effect::ControlPlayer { .. }) {
            return self.tc34_control_player(effect);
        }
        if matches!(effect, Effect::RestartGame { .. }) {
            return Self::tc34_restart(effect);
        }
        if let Effect::ExtraTurn { who, .. } = effect {
            let subject = self.player(who)?;
            return super::turns::effect_text(effect, Some(&subject));
        }
        if super::w9c_replaced::w9c_is_shield(effect) {
            let lead = self.name_target();
            return Some(super::w9c_replaced::w9c_shield_text(lead));
        }
        if let Some(text) = self
            .w22_shields(std::slice::from_ref(effect))
            .map(|(text, _)| text)
            .or_else(|| self.w22_source_shield(effect))
            .or_else(|| self.w22_next(effect))
            .or_else(|| self.rmt2_divided_prevention(effect))
            .or_else(|| self.rmt2_no_lands(effect))
            .or_else(|| self.r4710_no_monarch(effect))
            .or_else(|| self.r301_cant_phase_out(effect))
            .or_else(|| self.r5502_attacks_next_combat(effect))
            .or_else(|| super::r6400_wholes::r6400_effect_text(effect))
            .or_else(|| super::r6702_wholes::r6702_effect_text(effect))
            .or_else(|| self.rmt2_reverberation(effect))
            .or_else(|| self.rmt2_target_spell_uncounterable(effect))
        {
            return Some(text);
        }
        if let Some(text) = self
            .g8e_shield(effect)
            .or_else(|| self.g8e_next_shield(effect))
        {
            return Some(text);
        }
        if let Some(named) = prevention::c9_fight_named_source(effect) {
            let source = self.object(named)?;
            return Some(format!("prevent all damage {source} would deal this turn"));
        }
        prevention::effect_text(effect)
            .or_else(|| Self::w22_move(effect))
            .or_else(|| lands::effect_text(effect))
            .or_else(|| super::clread27_loyalty::clread27_loyalty_effect(effect))
            .or_else(|| super::attack_tax::effect_text(effect))
            .or_else(|| super::g12f_taxes::g12f_x_tax_text(effect))
            .or_else(|| super::w14a_limits::w14a_block_limit_each_text(effect))
            .or_else(|| super::g10d_spell_costs::g10d_spell_cost_text(effect))
            .or_else(|| super::ep26_mana::ep26_next_spell_text(effect))
            .or_else(|| super::w14a_wanderer::w14a_keep_one_text(effect))
            .or_else(|| super::c7_untap::c7_untap_dies_text(effect))
            .or_else(|| super::turns::effect_text(effect, None))
            .or_else(|| super::r376_seats::r376_reverse_text(effect))
            .or_else(|| c10_vp_planar_text(effect))
            .or_else(|| super::r5514_pieces::r5514_effect_text(effect))
    }

    /// Who does something: "you", "target player", "each opponent", "its controller".
    /// The player who does what a verb says: any player `player` words, and "defending player" of an attack trigger,
    /// which the reader reads only there.
    fn acting(&mut self, who: &Ref) -> Option<String> {
        if *who == Ref::Defending {
            return Some("defending player".to_owned());
        }
        self.player(who)
    }

    fn player(&mut self, who: &Ref) -> Option<String> {
        Some(match who {
            Ref::You => "you".to_owned(),
            Ref::Opponents => "each opponent".to_owned(),
            Ref::EachPlayer => "each player".to_owned(),
            Ref::Teammates => "each of your teammates".to_owned(),
            Ref::OtherPlayers => "each other player".to_owned(),
            Ref::R6501PlayersFromYou => "each player, starting with you".to_owned(),
            Ref::Target(0)
                if self.target_is(|what| {
                    matches!(what, Targetable::Player | Targetable::Opponent)
                }) =>
            {
                self.name_target()?
            }
            Ref::ControllerOf(inner)
                if **inner == Ref::Target(0)
                    && self.named
                    && self.target_is(|what| matches!(what, Targetable::Object(_))) =>
            {
                "its controller".to_owned()
            }
            Ref::Triggering | Ref::TriggeringPlayer => "that player".to_owned(),
            Ref::PlayersWhere { .. } => super::r9w_players::r408_fewest_players(who)?,
            Ref::Seated { .. } => super::r376_seats::r376_seated_text(who)?,
            Ref::ControllerOf(inner) if **inner == Ref::Triggering => {
                "that permanent's controller".to_owned()
            }
            // The spell or ability that targeted the card ("Whenever ~ becomes the target of a spell or ability, that
            // spell or ability's controller sacrifices a land").
            Ref::ControllerOf(inner) if **inner == Ref::Dealer => {
                "that spell or ability's controller".to_owned()
            }
            _ => return None,
        })
    }

    /// "3 life", "X life", "life equal to its power": what is gained or lost.
    fn life(&self, amount: &Amount) -> Option<String> {
        if let Some(life) = r307c_words::r307c_life(amount) {
            return Some(life);
        }
        if let Amount::Stat {
            stat: crate::value::StatKind::R4700ChosenColors,
            ..
        } = amount
        {
            return Some(format!(
                "1 life for each {}",
                super::amounts::for_each_text(amount)?
            ));
        }
        Some(match amount {
            Amount::Stat { of, stat } if *of == Ref::Target(0) && self.named => {
                format!("life equal to its {}", stat_name(*stat)?)
            }
            Amount::LifeLostThisWay => "life equal to the life lost this way".to_owned(),
            Amount::DamageDealtThisWay => "life equal to the damage dealt this way".to_owned(),
            Amount::Tallied {
                who: Ref::Target(0),
                what: crate::value::TurnTally::DamageTaken,
            } => "life equal to the damage already dealt to that player this turn".to_owned(),
            Amount::Difference(power, toughness) => {
                let (
                    Amount::Stat {
                        of: Ref::Triggering,
                        stat: StatKind::Power,
                    },
                    Amount::Stat {
                        of: Ref::Triggering,
                        stat: StatKind::Toughness,
                    },
                ) = (power.as_ref(), toughness.as_ref())
                else {
                    return None;
                };
                "life equal to the difference between that creature's power and its toughness"
                    .to_owned()
            }
            Amount::Half { of, up } => {
                let Amount::Life(whose) = of.as_ref() else {
                    return None;
                };
                let own = if *whose == Ref::You { "your" } else { "their" };
                format!(
                    "half {own} life, rounded {}",
                    if *up { "up" } else { "down" }
                )
            }
            _ => match counted_parts(amount) {
                Some((each, tail)) => format!("{} life {tail}", points_text(&each)?),
                None => match points_text(amount) {
                    Some(points) => format!("{points} life"),
                    None => format!("life equal to {}", super::defining::value_text(amount)?),
                },
            },
        })
    }

    /// A player's hand revealed and the card you choose from it for them to discard, which name the target player.
    fn rmt0_hand_pick(&mut self, effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        let (text, used) = super::rmt0_hand_pick::rmt0_sequence(effects, self.targets)?;
        self.named = true;
        Some((vec![text], used))
    }

    /// The counters of another put on a holder, plain (`g12b_counters_of`) or chosen kind by kind (`per_kind`).
    fn l292_counters_of(
        &mut self,
        on: &Ref,
        of: &Ref,
        each: Option<&Amount>,
        one_kind: bool,
        per_kind: Option<crate::effect::PerKind>,
    ) -> Option<String> {
        let Some(per_kind) = per_kind else {
            return self.g12b_counters_of(on, of, each, one_kind);
        };
        (each == Some(&Amount::Fixed(1)) && !one_kind).then_some(())?;
        let target = if *on == Ref::Target(0) && self.single(on) {
            Some(self.name_target()?)
        } else {
            None
        };
        super::l292_hand_reads::l292_per_kind_text(on, of, per_kind, target.as_deref())
    }

    /// A target player's hand revealed and the card you exile from it, or a card of it revealed at random and its mana
    /// value lost as life.
    fn l292_hand(&mut self, effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        let (text, used) = super::l292_hand_reads::l292_hand_text(effects, self.targets)?;
        self.named = true;
        Some((vec![text], used))
    }

    /// An exile and the rule that lets each exiled card's owner cast it for {2} rather than its mana cost are one word:
    /// "airbend another target creature", "airbend up to two target creatures".
    fn mo1a_airbend(&mut self, effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        let [
            Effect::Exile {
                what,
                bind: Some(exiled),
                duration: None,
            },
            Effect::Rule {
                rule: crate::modify::GameRule::MayCastRather { only, cost },
                duration: Duration::Forever,
            },
            ..,
        ] = effects
        else {
            return None;
        };
        (*only == Ref::Bound(exiled.clone()) && cost.to_string() == "{2}").then_some(())?;
        let exile = self.effect(&Effect::Exile {
            what: what.clone(),
            bind: None,
            duration: None,
        })?;
        Some((
            vec![format!("airbend {}", exile.strip_prefix("exile ")?)],
            2,
        ))
    }

    /// A number chosen from none and that many counters put, as one sentence ("put up to three lore counters on it").
    fn r121_up_to(&mut self, effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        let [choose, put, ..] = effects else {
            return None;
        };
        let most = super::r121_01_up_to::r121_up_to_put(choose, put)?;
        let text = super::r121_01_up_to::r121_up_to_text(&self.effect(&most)?)?;
        Some((vec![text], 2))
    }

    /// A number chosen from none and that many cards drawn by the same player, as one sentence ("you may draw up to two
    /// cards"); a player bound earlier in the resolution, such as the controller a delayed trigger keeps, is "that player".
    fn fm2_draw_up_to(&mut self, effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        let [choose, draw, ..] = effects else {
            return None;
        };
        let (who, most) = super::fm2_draw_up_to::fm2_draws(choose, draw)?;
        let subject = match who {
            Ref::Bound(_) => "that player".to_owned(),
            who => self.acting(who)?,
        };
        Some((vec![super::fm2_draw_up_to::fm2_text(&subject, most)?], 2))
    }

    /// What a player does, without the subject: "draws a card", "sacrifice a creature"; `third` is
    /// the verb that follows "target opponent" rather than "you".
    fn predicate(&mut self, effect: &Effect, third: bool) -> Option<String> {
        let s = if third { "s" } else { "" };
        Some(match effect {
            Effect::Draw { count, .. } => format!("draw{s} {}", cards_text(count)?),
            Effect::Mill { count, .. } => format!("mill{s} {}", cards_text(count)?),
            Effect::ExileTop { .. } if third => super::their_top::phrase(effect)?,
            Effect::Discard {
                who,
                count,
                random,
                filter,
                by: None,
                optional: false,
                bind: None,
            } => {
                let cards = draws::discarded_filtered_text(who, count, filter.as_ref())?;
                format!("discard{s} {cards}{}", at_random(*random))
            }
            Effect::GainLife { amount, .. } => format!("gain{s} {}", self.life(amount)?),
            Effect::LoseLife { amount, .. } => format!("lose{s} {}", self.life(amount)?),
            Effect::Sacrifice {
                filter,
                count: Amount::Fixed(number),
                ..
            } if *number > 1 => format!(
                "sacrifice{s} {} {}",
                count_word(u32::try_from(*number).ok()?)?,
                phrase_text(filter, Form::All)?
            ),
            Effect::Sacrifice { filter, count, .. } if count.is_one() => {
                format!("sacrifice{s} {}", sacrifice_text(filter)?)
            }
            Effect::CreateToken { .. } => create::text(effect, self.per)?,
            Effect::Incubate { count, .. } => format!("incubate{s} {}", points_text(count)?),
            Effect::Shuffle { who } => {
                format!(
                    "shuffle{s} {} library",
                    if *who == Ref::You { "your" } else { "their" }
                )
            }
            _ => return None,
        })
    }

    /// Several effects as one sentence, one clause for each run of effects of one player: "target opponent discards a
    /// card and loses 3 life", "you create a Wolf token and that player mills ten cards".
    fn compound(&mut self, group: &[Effect]) -> Option<String> {
        if let Some(text) = self.r7d_changed_and_ruled(group) {
            return Some(text);
        }
        let mut clauses = Vec::new();
        let mut rest = group;
        while let Some(first) = rest.first() {
            let who = player_of(first)?;
            let run = rest
                .iter()
                .take_while(|effect| player_of(effect) == Some(who))
                .count();
            let subject = self.acting(who)?;
            let mut phrases = Vec::with_capacity(run);
            for effect in &rest[..run] {
                phrases.push(self.predicate(effect, *who != Ref::You)?);
            }
            if self.again && *who == Ref::You {
                clauses.extend(phrases.iter().map(|phrase| format!("{subject} {phrase}")));
            } else {
                clauses.push(format!("{subject} {}", join_list(&phrases)));
            }
            rest = &rest[run..];
        }
        Some(clauses.join(" and "))
    }

    /// An effect that adds mana as text; none for mana that sets something off when it is spent, which no sentence here writes.
    fn mana_added_by(&mut self, effect: &Effect) -> Option<String> {
        let Effect::AddMana {
            who,
            mana,
            times,
            only,
            lasts,
            when_spent: None,
        } = effect
        else {
            return None;
        };
        self.mana_added(who, (mana, times), only, *lasts)
    }

    /// Mana added to a pool: "add {R}{R}" for you, "target player adds one mana of any color" for another player.
    fn mana_added(
        &mut self,
        who: &Ref,
        (mana, times): (&Produce, &Amount),
        only: &[SpendOn],
        lasts: ManaLasts,
    ) -> Option<String> {
        let mut added = add_text(mana, times, only, lasts, "")?;
        // "for each card in target opponent's hand": the selector knows the owner only as the target.
        if added.contains("target opponent's hand") {
            if self.named {
                return None;
            }
            self.named = true;
            if self.target_is(|what| matches!(what, Targetable::Player)) {
                added = added.swap_all("target opponent's hand", "target player's hand");
            }
        }
        if *who == Ref::You {
            return Some(added);
        }
        // "You don't lose this mana" is said of your own.
        if matches!(mana, Produce::Instead { .. }) || !lasts.is_step() {
            return None;
        }
        let rest = added.strip_prefix("add ")?;
        Some(format!("{} adds {rest}", self.player(who)?))
    }

    /// Mana and the life gained with it as one sentence: "add {W}{W}{W} and you gain 3 life".
    fn mana_group(&mut self, group: &[Effect]) -> Option<String> {
        let [
            Effect::AddMana {
                who: Ref::You,
                mana,
                times,
                only,
                lasts,
                when_spent: None,
            },
            Effect::GainLife {
                who: Ref::You,
                amount,
            },
        ] = group
        else {
            return None;
        };
        let also = format!(" and you gain {}", self.life(amount)?);
        add_text(mana, times, only, *lasts, &also)
    }

    /// Damage to two recipients that are no targets and the life gained with it as one sentence: "~ deals 2 damage to each
    /// creature and each player", "~ deals 3 damage to any target and you gain 3 life".
    fn damage_group(&mut self, group: &[Effect]) -> Option<String> {
        let (damage, life) = match group.split_last() {
            Some((
                Effect::GainLife {
                    who: Ref::You,
                    amount,
                },
                rest,
            )) => (rest, Some(amount)),
            _ => (group, None),
        };
        let mut dealt = None;
        let mut recipients = Vec::with_capacity(damage.len());
        for effect in damage {
            let Effect::DealDamage {
                source: None,
                to,
                amount,
                unpreventable: false,
                ..
            } = effect
            else {
                return None;
            };
            if *dealt.get_or_insert(amount) != amount {
                return None;
            }
            recipients.push(to);
        }
        // One group of objects and one of players, as the reader has them.
        let objects = recipients
            .iter()
            .filter(|to| matches!(to, Ref::Each(_)))
            .count();
        if recipients.len() > 2 || (recipients.len() == 2 && objects != 1) {
            return None;
        }
        let mut to = Vec::with_capacity(2);
        for recipient in recipients {
            to.push(self.recipient(recipient)?);
        }
        let gained = match life {
            Some(life) => format!(" and you gain {}", self.life(life)?),
            None => String::new(),
        };
        Some(format!(
            "~ deals {} damage to {}{gained}",
            points_text(dealt?)?,
            to.join(" and ")
        ))
    }

    /// The objects a verb acts on: the target in full, or "all creatures".
    fn object(&mut self, what: &Ref) -> Option<String> {
        match what {
            Ref::Target(0)
                if self.target_is(|what| match what {
                    Targetable::Object(_) => true,
                    Targetable::Either(kinds) => kinds
                        .iter()
                        .all(|kind| matches!(kind, Targetable::Object(_))),
                    _ => false,
                }) =>
            {
                self.name_target()
            }
            Ref::Each(selector) => match super::lx1a_exiles::lx1a_namesakes_noun(selector) {
                Some(noun) => Some(super::lx1a_exiles::lx1a_namesakes_text(
                    &self.name_target()?,
                    noun,
                )),
                None => Some(format!("all {}", phrase_text(selector, Form::All)?)),
            },
            Ref::This => Some("~".to_owned()),
            Ref::Attached => Some("enchanted creature".to_owned()),
            Ref::Convoked => Some("each creature that convoked ~".to_owned()),
            _ => None,
        }
    }

    /// Who or what is dealt damage.
    fn recipient(&mut self, to: &Ref) -> Option<String> {
        match to {
            Ref::Target(0) => self.name_target(),
            Ref::Opponents => Some("each opponent".to_owned()),
            Ref::EachPlayer => Some("each player".to_owned()),
            Ref::You => Some("you".to_owned()),
            Ref::Triggering | Ref::TriggeringPlayer => Some("that player".to_owned()),
            Ref::Each(selector) => Some(format!("each {}", phrase_text(selector, Form::Each)?)),
            // The opponents but the one the trigger is about.
            Ref::PlayersWhere { who, test }
                if **who == Ref::Opponents
                    && **test == Condition::Not(Box::new(Condition::Among(Ref::Triggering))) =>
            {
                Some("each other opponent".to_owned())
            }
            _ => None,
        }
    }

    /// "target creature gets +2/+2 and gains flying until end of turn".
    /// "Target creature doesn't untap during its controller's next untap step", "lands you control don't untap during
    /// your next untap step": a rule that holds permanents down through the next untap step of their controller.
    fn r5c_held_down(&mut self, affected: &Ref) -> Option<String> {
        let (subject, plural, yours) = match affected {
            Ref::This => ("~".to_owned(), false, true),
            Ref::Triggering => ("that creature".to_owned(), false, false),
            Ref::Target(0) if self.target_is(|what| matches!(what, Targetable::Object(_))) => {
                let single = self.at_most_one(affected);
                let subject = if self.named && self.single(affected) {
                    "it".to_owned()
                } else {
                    self.name_target()?
                };
                (subject, !single, false)
            }
            Ref::Each(selector) if self.rmt2_target_players(selector) => {
                return self.rmt2_held_down_of_target(selector);
            }
            Ref::Each(selector) => {
                let phrase = phrase_text(selector, Form::All)?;
                let all = selector.0.iter().all(is_a_type);
                let subject = if all { format!("all {phrase}") } else { phrase };
                (
                    subject,
                    true,
                    selector.0.contains(&Pred::ControlledBy(Ref::You)),
                )
            }
            _ => return None,
        };
        let verb = if plural { "don't" } else { "doesn't" };
        let step = match (yours, plural) {
            (true, _) => "your next untap step",
            (false, false) => "its controller's next untap step",
            (false, true) => "their controllers' next untap steps",
        };
        Some(format!("{subject} {verb} untap during {step}"))
    }

    fn pump(
        &mut self,
        affected: &Ref,
        mods: &[Modification],
        duration: &Duration,
    ) -> Option<String> {
        if let Some(sentence) = self
            .r7d_land_type(affected, mods, duration)
            .or_else(|| {
                self.r7d_blocks_source(&Effect::Continuous {
                    affected: affected.clone(),
                    mods: mods.to_vec(),
                    duration: duration.clone(),
                })
            })
            .or_else(|| self.switched(affected, mods, duration))
            .or_else(|| self.control(affected, mods, duration))
        {
            return Some(sentence);
        }
        if *duration == Duration::UntilEndOfTurn
            && let Some(sentence) = becomes::text(affected, mods)
        {
            return Some(sentence);
        }
        if *duration == Duration::UntilEndOfTurn
            && let Some(doubled) = super::c9_fight_double::c9_fight_doubled(affected, mods)
        {
            let subject = self.object(affected)?;
            return Some(format!("double {subject}'s {doubled} until end of turn"));
        }
        let (subject, plural) = match affected {
            Ref::This => ("~".to_owned(), false),
            Ref::Triggering => ("it".to_owned(), false),
            Ref::Attached => ("enchanted creature".to_owned(), false),
            Ref::Bound(name) if name == TOKENS && self.made.is_some() => {
                if self.made == Some(true) {
                    ("that token".to_owned(), false)
                } else {
                    ("those tokens".to_owned(), true)
                }
            }
            // The target a sentence before named is "it" ("Put two +1/+1 counters on target creature. It gains vigilance").
            Ref::Target(0)
                if self.named
                    && self.single(affected)
                    && self.target_is(|what| matches!(what, Targetable::Object(_))) =>
            {
                ("it".to_owned(), false)
            }
            Ref::Target(0)
                if self.at_most_one(affected)
                    && self.target_is(|what| matches!(what, Targetable::Object(_))) =>
            {
                (self.name_target()?, false)
            }
            Ref::Target(0) if self.target_is(|what| matches!(what, Targetable::Object(_))) => {
                (self.name_target()?, true)
            }
            Ref::Each(selector) if let Some(subject) = self.gn1ct_shared_subject(selector) => {
                (subject, true)
            }
            Ref::Each(selector) => {
                let phrase = phrase_text(selector, Form::All)?;
                // The player of "creatures target player controls" is the target, named by the group.
                if selector.0.contains(&Pred::ControlledBy(Ref::Target(0))) {
                    self.named = true;
                }
                // "All creatures get", but "Creatures you control get" and "Attacking creatures get".
                let all = selector.0.iter().all(is_a_type);
                (if all { format!("all {phrase}") } else { phrase }, true)
            }
            _ => return None,
        };
        if let [Modification::CantBeBlocked] = mods {
            return match duration {
                Duration::UntilEndOfTurn => Some(format!("{subject} can't be blocked this turn")),
                Duration::UntilYourNextTurn => {
                    Some(format!("until your next turn, {subject} can't be blocked"))
                }
                _ => None,
            };
        }
        if *duration == Duration::UntilEndOfTurn
            && matches!(
                mods,
                [Modification::CantAttack | Modification::CantBlock]
                    | [Modification::CantAttack, Modification::CantBlock]
            )
        {
            let restriction = statics::predicate(mods, plural, false, false)?;
            return Some(format!("{subject} {restriction} this turn"));
        }
        if !plural && let Some(sentence) = becomes::animate_text(&subject, mods) {
            return Some(sentence);
        }
        if let Ref::Each(group) = affected
            && let Some(sentence) = group_becomes::text(&subject, group, mods, duration)
        {
            return Some(sentence);
        }
        if !plural
            && *duration == Duration::UntilEndOfTurn
            && *affected != Ref::This
            && let Some(sentence) = becomes::text_for(&subject, mods)
        {
            return Some(sentence);
        }
        changes::text(&subject, plural, mods, duration)
    }
}

/// Whether a trigger may say "while <condition>" after its event: not one about damage, which can itself pass the
/// monarch designation on, so that the state after it is not the one the event happened in.
pub(super) fn while_held(when: &TriggerPattern) -> bool {
    !matches!(
        when,
        TriggerPattern::DealsDamage { .. } | TriggerPattern::Batch(_) | TriggerPattern::AnyOf(_)
    )
}

/// The words after "while" for a condition checked only as the event happens: "saddled" after an attack (CR 702.171b),
/// "you're the monarch", "creatures you control have total power 8 or greater".
fn while_text(when: &TriggerPattern, held: &Condition) -> Option<String> {
    if *held == super::triggers::saddled() {
        return matches!(when, TriggerPattern::Attacks { .. }).then(|| "saddled".to_owned());
    }
    if !super::r116_06_while::r116_06_worded_while(when, held) {
        return None;
    }
    super::triggers::monarch_text(held).or_else(|| condition_text(held))
}

/// The count after "connives": nothing for one, " X" for X (the where-X writer adds what X is).
fn connive_count(count: &Amount) -> Option<&'static str> {
    match count {
        Amount::Fixed(1) => Some(""),
        Amount::X => Some(" X"),
        _ => None,
    }
}
