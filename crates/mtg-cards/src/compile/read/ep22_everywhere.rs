//! "Creatures you control are artifacts in addition to their other types. The same is true for creature spells you control
//! and creature cards you own that aren't on the battlefield.": a static ability over every zone (an `AnyOf` of each zone),
//! written as the sentence about the permanents and the sentence that extends it.

use crate::ability::Ability;
use crate::modify::Modification;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::seek::Seek as _;
use mtg_core::card::CardType;

/// Every zone of a game, as the selector of a static ability over all of them lists it.
pub(crate) const EVERY_ZONE: [ZoneKind; 7] = [
    ZoneKind::Battlefield,
    ZoneKind::Stack,
    ZoneKind::Hand,
    ZoneKind::Library,
    ZoneKind::Graveyard,
    ZoneKind::Exile,
    ZoneKind::Command,
];

/// "you control" on the battlefield, "you control" or "you own" in any other zone: a spell you own that another player
/// casts is one of the "cards you own that aren't on the battlefield" (CR 108.3).
pub(crate) fn yours_in_every_zone() -> [Pred; 2] {
    let controlled = || Pred::ControlledBy(Ref::You);
    [
        Pred::AnyOf(vec![controlled(), Pred::OwnedBy(Ref::You)]),
        Pred::AnyOf(vec![
            controlled(),
            Pred::Not(Box::new(Pred::In(ZoneKind::Battlefield))),
        ]),
    ]
}

/// Whether a predicate lists every zone.
pub(crate) fn every_zone(pred: &Pred) -> bool {
    matches!(pred, Pred::AnyOf(list) if list.len() == EVERY_ZONE.len()
        && EVERY_ZONE.iter().all(|zone| list.contains(&Pred::In(*zone))))
}

/// The parts with [`yours_in_every_zone`] said as "you control"; `None` when they name the controller alone, which leaves
/// out the spells of the owner (a land is never a spell).
fn said_as_yours(mut rest: Vec<Pred>) -> Option<Vec<Pred>> {
    let yours = yours_in_every_zone();
    if let Some(at) = rest.windows(2).position(|pair| pair == yours) {
        rest.splice(at..at + 2, [Pred::ControlledBy(Ref::You)]);
        return Some(rest);
    }
    let alone = rest.contains(&Pred::ControlledBy(Ref::You));
    (!alone || rest.contains(&Pred::Type(CardType::Land))).then_some(rest)
}

/// Adds the other printed wordings of ep22's writers to `texts`: "Put an additional counter of that kind on that
/// permanent" for "Give that permanent another counter of that kind", "For each flip you win, S" for "S for each coin
/// that comes up heads", and a static ability over every zone.
pub(super) fn ep22_variants(ability: &Ability, texts: &mut Vec<String>) {
    let additional: Vec<String> = texts
        .iter()
        .filter_map(|text| {
            let (head, rest) = text.cut_once(". Give that ")?;
            let (noun, tail) = rest.cut_once(" another counter of that kind")?;
            Some(format!(
                "{head}. Put an additional counter of that kind on that {noun}{tail}"
            ))
        })
        .collect();
    texts.extend(additional);
    let won: Vec<String> = texts
        .iter()
        .filter_map(|text| {
            let (before, tail) = text.cut_once(" for each coin that comes up heads")?;
            let (head, steps) = before.rsplit_once(". ")?;
            let mut chars = steps.chars();
            let steps = chars
                .next()?
                .to_lowercase()
                .chain(chars)
                .collect::<String>();
            Some(format!("{head}. For each flip you win, {steps}{tail}"))
        })
        .collect();
    texts.extend(won);
    texts.extend(self::texts(ability));
}

/// A selector without the types of permanents, any of which an object of it may have, and whether it named them: on the
/// battlefield everything is a permanent, so only the spells and cards elsewhere say the word.
fn without_permanent_types(mut rest: Vec<Pred>) -> (Vec<Pred>, bool) {
    let any = |pred: &Pred| {
        let Pred::AnyOf(types) = pred else {
            return false;
        };
        let has = |kind: CardType| types.contains(&Pred::Type(kind));
        let lands = rest_has_no_lands(&rest);
        [
            CardType::Artifact,
            CardType::Battle,
            CardType::Creature,
            CardType::Enchantment,
            CardType::Planeswalker,
        ]
        .into_iter()
        .all(has)
            && types.len() == 5 + usize::from(has(CardType::Land))
            && (lands || has(CardType::Land))
    };
    let at = rest.iter().position(any);
    if let Some(at) = at {
        rest.remove(at);
    }
    (rest, at.is_some())
}

/// Whether the selector leaves every land out.
fn rest_has_no_lands(rest: &[Pred]) -> bool {
    rest.iter()
        .any(|pred| matches!(pred, Pred::Not(land) if **land == Pred::Type(CardType::Land)))
}

/// The wordings of a static ability of one card type you control in every zone; empty for any other ability.
pub(super) fn texts(ability: &Ability) -> Vec<String> {
    let Ability::Static {
        affected: Ref::Each(selector),
        mods,
        condition,
        defining,
        from,
    } = ability
    else {
        return Vec::new();
    };
    if !selector.0.iter().any(every_zone) {
        return super::r5504_everywhere::r5504_texts(
            selector,
            mods,
            condition.as_ref(),
            *defining,
            *from,
        );
    }
    let rest: Vec<Pred> = selector
        .0
        .iter()
        .filter(|p| !every_zone(p))
        .cloned()
        .collect();
    let Some(rest) = said_as_yours(rest) else {
        return Vec::new();
    };
    if rest.is_empty() {
        return super::r5504_everywhere::r5504_all_texts(
            mods,
            condition.as_ref(),
            *defining,
            *from,
        );
    }
    let (rest, permanents) = without_permanent_types(rest);
    let noun = match rest.as_slice() {
        // "Nonland permanents you control": a spell is never a land, so only the cards say it.
        [Pred::Not(land), Pred::ControlledBy(Ref::You)]
            if permanents && **land == Pred::Type(CardType::Land) =>
        {
            "nonland permanent".to_owned()
        }
        // "Other creatures you control are ...": the spells and cards of the second sentence are other objects anyway.
        [Pred::Type(kind), Pred::Other, Pred::ControlledBy(Ref::You)] => {
            format!("{kind:?}").to_lowercase()
        }
        [Pred::Type(kind), Pred::ControlledBy(Ref::You)]
        | [Pred::ControlledBy(Ref::You), Pred::Type(kind)] => format!("{kind:?}").to_lowercase(),
        _ if permanents => return Vec::new(),
        _ => {
            return super::r5504_everywhere::r5504_rest_texts(
                &rest,
                mods,
                condition.as_ref(),
                *defining,
                *from,
            );
        }
    };
    let creatures = rest == [Pred::Type(CardType::Creature), Pred::ControlledBy(Ref::You)];
    let plain = Ability::Static {
        affected: Ref::Each(Selector(rest)),
        mods: mods.clone(),
        condition: condition.clone(),
        defining: *defining,
        from: *from,
    };
    let mut written = super::render::written_variants(&plain);
    if *mods == [Modification::AddAllCreatureTypes]
        && condition.is_none()
        && !*defining
        && *from == ZoneKind::Battlefield
    {
        written
            .extend(creatures.then(|| "Creatures you control are every creature type.".to_owned()));
    }
    // "Lands you control and land cards you own that aren't on the battlefield are Deserts": a land is never a spell, so
    // the land cards outside the battlefield are every other zone.
    let lands: Vec<String> = written
        .iter()
        .filter(|_| noun == "land")
        .filter_map(|text| {
            let rest = text.strip_prefix("Lands you control ")?;
            Some(format!(
                "Lands you control and land cards you own that aren't on the battlefield {rest}"
            ))
        })
        .collect();
    let spell = noun.strip_prefix("nonland ").unwrap_or(&noun);
    written
        .into_iter()
        .map(|text| {
            let text = text.strip_suffix('.').unwrap_or(&text);
            format!(
                "{text}. The same is true for {spell} spells you control and {noun} cards you own that aren't on the battlefield."
            )
        })
        .chain(lands)
        .collect()
}
