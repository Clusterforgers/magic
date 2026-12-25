//! Mana of t15d: a spell it pays for can't be countered ("..., and that spell can't be countered", "If that mana is
//! spent on an instant or sorcery spell, that spell can't be countered"), the abilities of one kind of source alone
//! ("Spend this mana only to activate abilities of land sources"), spells of a list joined by "and" ("instant and
//! sorcery spells") and a count of one mana symbol ("Add six {G}").

use crate::seek::Seek as _;
use mtg_core::mana::ManaType;

use super::amounts::{count_word, number_word};
use super::effects::mana_type;
use super::spend::{
    battlefield, one_spell_text, plain_kind_text, plural_sources, source_kind, spells, spells_text,
};
use super::tokens::Reader;
use crate::spend::{SpendFact, SpendFilter, SpendOn};

/// The words after the uses that keep the spell from being countered.
const UNCOUNTERABLE: &str = "and that spell can't be countered";

/// ", and that spell can't be countered" after the one spell the mana may be spent on: the spell's rider beside it.
pub(super) fn t15d_uncounterable(r: &mut Reader<'_>, uses: &mut Vec<SpendOn>) {
    let [SpendOn::Spell(spell)] = uses.as_slice() else {
        return;
    };
    let spell = spell.clone();
    if r.attempt(|r| {
        r.punct(',').then_some(())?;
        r.need(UNCOUNTERABLE)
    })
    .is_some()
    {
        uses.push(SpendOn::Uncounterable(spell));
    }
}

/// "If that mana is spent on an instant or sorcery spell, that spell can't be countered": a rider that restricts
/// nothing, read after the period that ends the sentence adding the mana.
pub(super) fn t15d_rider(r: &mut Reader<'_>) -> Option<Vec<SpendOn>> {
    r.attempt(|r| {
        r.need("if that mana is spent on")?;
        let spell = spells(r)?;
        r.punct(',').then_some(())?;
        r.need("that spell can't be countered")?;
        Some(vec![SpendOn::Uncounterable(spell)])
    })
}

/// "activate abilities of land sources" (of a source in any zone) or "activate abilities of artifacts" (of permanents,
/// CR 109.2) after "Spend this mana only to".
pub(super) fn t15d_abilities_of(r: &mut Reader<'_>) -> Option<Vec<SpendOn>> {
    r.attempt(|r| {
        r.need("activate")?;
        let (subtypes, types, permanents) = source_kind(r)?;
        (subtypes.is_empty() != types.is_empty()).then_some(())?;
        let facts = if permanents {
            vec![SpendFact::OnBattlefield]
        } else {
            Vec::new()
        };
        Some(vec![SpendOn::Ability(SpendFilter {
            types,
            subtypes,
            facts,
            ..SpendFilter::default()
        })])
    })
}

/// The sentence of the uses this module reads, with its capital and no period; `None` for any other uses.
pub(super) fn t15d_text(only: &[SpendOn]) -> Option<String> {
    match only {
        [SpendOn::Spell(spell), SpendOn::Uncounterable(same)] if spell == same => Some(format!(
            "Spend this mana only to cast {}, {UNCOUNTERABLE}",
            one_spell_text(spell)?
        )),
        [SpendOn::Uncounterable(spell)] => Some(format!(
            "If that mana is spent on {}, that spell can't be countered",
            one_spell_text(spell)?
        )),
        [SpendOn::Ability(source)] if source.subtypes.is_empty() != source.types.is_empty() => {
            abilities_text(source)
        }
        // "abilities of artifacts": of permanents of the kind (CR 109.2).
        [SpendOn::Spell(spell), SpendOn::Ability(source)] if *source == battlefield(spell) => {
            Some(format!(
                "Spend this mana only to cast {} or activate abilities of {}",
                spells_text(spell)?,
                plural_sources(spell)?
            ))
        }
        // "abilities of Elemental sources": of a source of the kind in any zone.
        [SpendOn::Spell(spell), SpendOn::Ability(source)]
            if spell == source && spell.facts.is_empty() && !spell.chosen_type =>
        {
            Some(format!(
                "Spend this mana only to cast {} or activate abilities of {}sources",
                spells_text(spell)?,
                plain_kind_text(spell)?
            ))
        }
        _ => None,
    }
}

/// "Spend this mana only to activate abilities of artifacts" (with `OnBattlefield`) or "... of land sources".
fn abilities_text(source: &SpendFilter) -> Option<String> {
    let kind = SpendFilter {
        types: source.types.clone(),
        subtypes: source.subtypes.clone(),
        ..SpendFilter::default()
    };
    let sources = match source.facts.as_slice() {
        [SpendFact::OnBattlefield] => plural_sources(&kind)?,
        [] => format!("{}sources", plain_kind_text(&kind)?),
        _ => return None,
    };
    let only_kind = *source
        == SpendFilter {
            facts: source.facts.clone(),
            ..kind
        };
    only_kind.then(|| format!("Spend this mana only to activate abilities of {sources}"))
}

/// The other wordings of a sentence of mana: a list of plural kinds joined by "and" ("cast instant and sorcery
/// spells", "Dwarf, Equipment, and Saga spells") and one mana symbol counted ("Add six {G}").
pub(super) fn t15d_forms(text: &str) -> Vec<String> {
    let mut found: Vec<String> = and_list(text).into_iter().collect();
    found.extend(counted_symbol(text));
    found
}

/// "cast instant and sorcery spells" for "cast instant or sorcery spells": the spells of any of the kinds.
fn and_list(text: &str) -> Option<String> {
    let (head, nouns) = text.cut_once("only to cast ")?;
    let (kinds, tail) = nouns.cut_once(" spells")?;
    let plain = kinds.contains(" or ")
        && !kinds.contains("spell")
        && !kinds.contains("and/or")
        && !kinds.starts_with("a ")
        && !kinds.starts_with("an ");
    plain.then(|| {
        format!(
            "{head}only to cast {} spells{tail}",
            kinds.swap_all(", or ", ", and ").swap_all(" or ", " and ")
        )
    })
}

/// "Add six {G}" for "Add {G}{G}{G}{G}{G}{G}": five or more of one symbol, as cards with that much mana word it.
fn counted_symbol(text: &str) -> Option<String> {
    let at = text.place_of("dd {")? + 3;
    let symbols = &text[at..];
    let end = symbols
        .find(|c: char| c != '{' && c != '}' && !c.is_ascii_uppercase())
        .unwrap_or(symbols.len());
    let run = &symbols[..end];
    let one = run.get(..3)?;
    let count = run.len() / 3;
    let same = run.len().is_multiple_of(3)
        && count >= 5
        && run
            .as_bytes()
            .chunks(3)
            .all(|chunk| chunk == one.as_bytes());
    let word = count_word(u32::try_from(count).ok()?)?;
    same.then(|| format!("{}{word} {one}{}", &text[..at], &symbols[end..]))
}

/// "six {G}" after "add": a count of five or more of one mana symbol, as the symbols it stands for.
pub(super) fn t15d_counted_mana(r: &mut Reader<'_>) -> Option<Vec<ManaType>> {
    r.attempt(|r| {
        let count = number_word(r.take_word()?).filter(|count| *count >= 5)?;
        let mana = mana_type(r.symbol()?)?;
        Some(vec![mana; usize::try_from(count).ok()?])
    })
}
