//! Two statics in one sentence after one condition: "As long as you control your commander, this creature gets +2/+2 and
//! creatures you control have vigilance." is a bonus for the card and a keyword for a group, both under the condition,
//! and the sentence reads into the two abilities in order and writes back as the one sentence.

use super::amounts::counted_stats;
use super::as_long_as;
use super::effects::power_toughness;
use super::render::capitalize;
use super::statics::{leading_condition, predicate, predicate_mods, statics, subjects};
use super::tokens::Reader;
use crate::ability::Ability;
use crate::modify::Modification;
use crate::refs::{Ref, ZoneKind};

/// The two statics of the sentence, when the card gets a bonus and a group gets a bonus or a keyword.
pub(super) fn read(r: &mut Reader<'_>) -> Option<Vec<Ability>> {
    if let Some(found) = r.attempt(super::render::r6001_pair_read) {
        return Some(found);
    }
    if let Some(found) = r.attempt(super::r6400_wholes::r6400_pair_read) {
        return Some(found);
    }
    if let Some(found) = r.attempt(super::render::r6105_pair_read) {
        return Some(found);
    }
    if let Some(found) = r.attempt(super::r6703_wholes::r6703_pair_read) {
        return Some(found);
    }
    if let Some(found) = r.attempt(super::r4701_pairs::r4701_graveyard_only) {
        return Some(found);
    }
    if let Some(found) = r.attempt(super::r371_owner::r371_attacks_unsacrificed) {
        return Some(found);
    }
    if let Some(found) = r.attempt(super::r371_owner::r371_attacks_and_cant) {
        return Some(found);
    }
    if let Some(found) = r.attempt(super::c10_uc::c10_uc_enters_held) {
        return Some(found);
    }
    if let Some(found) = r.attempt(super::dk1a_attached::otherwise_read) {
        return Some(found);
    }
    let condition = leading_condition(r)?;
    r.source().then_some(())?;
    r.word("gets").then_some(())?;
    let stats = power_toughness(r)?;
    let first = vec![counted_stats(r, stats)?];
    r.word("and").then_some(())?;
    let (group, plural) = super::statics::subject(r, false)?;
    let second = predicate_mods(r, plural).filter(|_| plural)?;
    r.sentence_end().then_some(())?;
    Some(vec![
        statics(Ref::This, first, Some(condition.clone())),
        statics(group, second, Some(condition)),
    ])
}

/// Every wording of two statics that read as one sentence, with a capital and a period; empty for any other two
/// abilities.
#[allow(clippy::too_many_lines)]
pub fn texts(first: &Ability, second: &Ability) -> Vec<String> {
    let bans = super::clread17_bans::clread17_pair_texts(first, second);
    if !bans.is_empty() {
        return bans;
    }
    let whole_pair = super::render::r6001_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r6400_wholes::r6400_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::render::r6105_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r6703_wholes::r6703_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let graveyard_only = super::r4701_pairs::r4701_pair_texts(first, second);
    if !graveyard_only.is_empty() {
        return graveyard_only;
    }
    let whole_pair = super::r4705_reads::r4705_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r110_01_wholes::r110_01_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r114_03_wholes::r114_03_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r115_03_wholes::r115_03_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r120_01_wholes::r120_01_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r121_01_wholes::r121_01_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r122_01_wholes::r122_01_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r123_01_wholes::r123_01_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r116_03_wholes::r116_03_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r116_02_wholes::r116_02_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r117_02_wholes::r117_02_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r113_01_wholes::r113_01_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r114_01_wholes::r114_01_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r115_01_wholes::r115_01_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r112_01_wholes::r112_01_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r113_04_wholes::r113_04_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r114_04_wholes::r114_04_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r116_04_wholes::r116_04_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r117_03_wholes::r117_03_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r119_02_wholes::r119_02_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r120_02_wholes::r120_02_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r121_02_wholes::r121_02_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r122_02_wholes::r122_02_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r118_02_wholes::r118_02_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r115_04_wholes::r115_04_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r116_01_wholes::r116_01_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let whole_pair = super::r111_01_wholes::r111_01_pair_texts(first, second);
    if !whole_pair.is_empty() {
        return whole_pair;
    }
    let r406 = super::r406_actions::r406_pair_texts(first, second);
    if !r406.is_empty() {
        return r406;
    }
    let printed = super::r4707_printed::r4707_pair_texts(first, second);
    if !printed.is_empty() {
        return printed;
    }
    let chosen_then_paid =
        super::r4700_writers::r4700_pair_texts(first, second, super::written_variants);
    if !chosen_then_paid.is_empty() {
        return chosen_then_paid;
    }
    let r408 = super::r408_lands::r408_pair_texts(first, second);
    if !r408.is_empty() {
        return r408;
    }
    let r408 = super::r408_lands::r408_hand_and_life_texts(first, second);
    if !r408.is_empty() {
        return r408;
    }
    let owner = super::r371_owner::r371_pair_texts(first, second);
    if !owner.is_empty() {
        return owner;
    }
    let escapes = super::r304b_writers::r304b_escapes_instead(first, second);
    if !escapes.is_empty() {
        return escapes;
    }
    let r302c = super::r302c_writers::r302c_pair_texts(first, second);
    if !r302c.is_empty() {
        return r302c;
    }
    let r285 = super::r285_writers::r285_pair_texts(first, second);
    if !r285.is_empty() {
        return r285;
    }
    let pairs305 = super::r305b_writers::r305b_pair_texts(first, second);
    if !pairs305.is_empty() {
        return pairs305;
    }
    let r303c = super::r303c_writers::r303c_pair_texts(first, second, super::written_variants);
    if !r303c.is_empty() {
        return r303c;
    }
    let combat = super::gn1q_combat::gn1q_combat_pair_texts(first, second);
    if !combat.is_empty() {
        return combat;
    }
    let held = super::gn1q_combat::gn1q_held_pair_texts(first, second);
    if !held.is_empty() {
        return held;
    }
    let looked = super::gn1q_cast::gn1q_look_pair_texts(first, second);
    if !looked.is_empty() {
        return looked;
    }
    let limits = super::gn1qb_casts::gn1qb_pair_texts(first, second);
    if !limits.is_empty() {
        return limits;
    }
    let alone = super::wf25_writers::wf25_pair_texts(first, second);
    if !alone.is_empty() {
        return alone;
    }
    let zones = super::ep26_mana::ep26_two_zones_texts(first, second);
    if !zones.is_empty() {
        return zones;
    }
    let held = super::c10_uc::c10_uc_enters_held_texts(first, second);
    if !held.is_empty() {
        return held;
    }
    let otherwise = super::dk1a_attached::otherwise_texts(first, second);
    if !otherwise.is_empty() {
        return otherwise;
    }
    let otherwise =
        super::cp3_continuous::cp3_otherwise_texts(first, second, super::written_variants);
    if !otherwise.is_empty() {
        return otherwise;
    }
    let otherwise = super::clw_otherwise::clw_pair_texts(first, second);
    if !otherwise.is_empty() {
        return otherwise;
    }
    let paid_less = super::ep22_pairs::texts(first, second);
    let paid_less = if paid_less.is_empty() {
        super::ep30_paid::ep30_paid_texts(first, second)
    } else {
        paid_less
    };
    if !paid_less.is_empty() {
        return paid_less;
    }
    let copied = super::cle6_pairs::texts(first, second);
    if !copied.is_empty() {
        return copied;
    }
    let taxes = super::g11c_taxes::g11c_pair_texts(first, second);
    if !taxes.is_empty() {
        return taxes;
    }
    let together = super::fix32_pairs::texts(first, second);
    if !together.is_empty() {
        return together;
    }
    let attacking = super::attack_pairs::texts(first, second);
    if !attacking.is_empty() {
        return attacking;
    }
    let attached = super::r6b_pairs::r6b_texts(first, second);
    if !attached.is_empty() {
        return attached;
    }
    let entering = super::r284_pairs::r284_texts(first, second);
    if !entering.is_empty() {
        return entering;
    }
    let chosen = super::c4_chosen_pairs::texts(first, second);
    if !chosen.is_empty() {
        return chosen;
    }
    let only_when = super::df1_pairs::df1_pair_texts(first, second);
    if !only_when.is_empty() {
        return only_when;
    }
    if let Some(one) = super::r6c_pairs::merged(first, second) {
        let written = super::render::written_variants(&one);
        if !written.is_empty() {
            return written;
        }
    }
    let (
        Ability::Static {
            affected: Ref::This,
            mods: first_mods,
            condition: Some(held),
            defining: false,
            from: ZoneKind::Battlefield,
        },
        Ability::Static {
            affected: group,
            mods: second_mods,
            condition: Some(same),
            defining: false,
            from: ZoneKind::Battlefield,
        },
    ) = (first, second)
    else {
        return Vec::new();
    };
    if held != same || !matches!(first_mods.as_slice(), [Modification::ModifyPT { .. }]) {
        return Vec::new();
    }
    let Some(front) = predicate(first_mods, false, true, true) else {
        return Vec::new();
    };
    let lowered = |subject: &str| {
        let mut chars = subject.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_lowercase().chain(chars).collect()
        })
    };
    let mut written = Vec::new();
    for held in as_long_as::texts(held) {
        for (subject, plural) in subjects(group, false) {
            let Some(back) = predicate(second_mods, plural, false, true).filter(|_| plural) else {
                continue;
            };
            let sentence = format!(
                "as long as {held}, ~ {front} and {} {back}",
                lowered(&subject)
            );
            written.push(format!("{}.", capitalize(&sentence)));
        }
    }
    written
}
