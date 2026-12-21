//! gn1q: permissions to cast from a zone written back: "You may play lands and cast creature spells from the top of your
//! library", "Once during each of your turns, you may cast an instant or sorcery spell from your graveyard", "You may
//! cast spells from among cards exiled with ~", "Any player may cast creature spells as though they had flash", alone or
//! under the condition they hold under.

use mtg_core::card::CardType;

use super::as_long_as;
use super::selectors::{Form, phrase_text};
use super::triggers::article;
use crate::ability::Ability;
use crate::cost::{Cost, CostItem};
use crate::modify::{CastPermission, GameRule, SpendAs};
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::value::{Amount, Condition, StatKind};

/// The permission with what its zone already says left out: only the top card of a library is cast (`ways.rs`), and a
/// land is never cast, so "nonland" in a permission without land plays says nothing.
fn normal(permission: &CastPermission) -> CastPermission {
    let mut plain = permission.clone();
    let nonland = Pred::Not(Box::new(Pred::Type(CardType::Land)));
    if plain.from == Some(ZoneKind::Library) {
        plain.what.0.retain(|pred| *pred != Pred::TopOfLibrary);
    }
    if plain.what.0.contains(&nonland) {
        plain.what.0.retain(|pred| *pred != nonland);
        plain.play = false;
    }
    plain
}

/// Whether the permission waives, adds or limits nothing these sentences leave unsaid.
fn plain(permission: &CastPermission) -> bool {
    !permission.free
        && permission.only.is_none()
        && permission.additional.is_none()
        && permission.rather.is_none()
        && permission.spend_as == SpendAs::Normal
        && permission.when.is_none()
        && !permission.any_cast
        && permission.riders.is_empty()
        && permission.limit.is_none()
}

/// "creature spells", "artifact spells and colorless spells": the spells of the cards, each wording.
fn spells(preds: &[Pred]) -> Vec<String> {
    if preds.is_empty() {
        return vec!["spells".to_owned()];
    }
    let mut out = Vec::new();
    let mut with_spell = vec![Pred::Spell];
    with_spell.extend(preds.iter().cloned());
    out.extend(phrase_text(&Selector(with_spell), Form::All));
    if let [Pred::AnyOf(parts)] = preds {
        // Every permanent type but land (CR 110.4): "permanent spells".
        let permanent = [
            CardType::Artifact,
            CardType::Battle,
            CardType::Creature,
            CardType::Enchantment,
            CardType::Planeswalker,
        ];
        if parts.len() == permanent.len()
            && permanent
                .iter()
                .all(|kind| parts.contains(&Pred::Type(*kind)))
        {
            out.push("permanent spells".to_owned());
        }
        let each: Option<Vec<String>> = parts
            .iter()
            .map(|part| spells(std::slice::from_ref(part)).into_iter().next())
            .collect();
        // Either kind may be named first: "colorless spells and artifact spells".
        if let Some(mut each) = each {
            out.push(each.join(" and "));
            if each.len() == 2 {
                each.reverse();
                out.push(each.join(" and "));
            }
        }
        // "spells with flash or flying": spells with either of two keywords.
        let keywords: Option<Vec<String>> = parts
            .iter()
            .map(|part| match part {
                Pred::HasKeyword(keyword) => super::selectors::keyword_text(keyword),
                _ => None,
            })
            .collect();
        if let Some(mut keywords) = keywords.filter(|keywords| keywords.len() == 2) {
            out.push(format!("spells with {}", keywords.join(" or ")));
            keywords.reverse();
            out.push(format!("spells with {}", keywords.join(" or ")));
        }
    }
    out
}

/// "a creature spell", "an instant or sorcery spell": one spell of the cards.
fn a_spell(preds: &[Pred]) -> Option<String> {
    let mut with_spell = vec![Pred::Spell];
    with_spell.extend(preds.iter().cloned());
    let one = phrase_text(&Selector(with_spell), Form::Subject)?;
    Some(format!("{} {one}", article(&one)))
}

/// What the player does with the cards: "cast creature spells", "play lands and cast spells", "play lands".
fn verbs(permission: &CastPermission) -> Vec<String> {
    let land = Pred::Type(CardType::Land);
    let preds = permission.what.0.as_slice();
    if permission.once {
        // One card a turn: "cast a creature spell", "play a land or cast a spell".
        let (rest, lands) = match preds {
            [Pred::AnyOf(parts)] if permission.play && parts.contains(&land) => {
                let rest: Vec<Pred> = parts
                    .iter()
                    .filter(|part| **part != land)
                    .cloned()
                    .collect();
                (
                    if rest.len() == 1 {
                        rest
                    } else {
                        vec![Pred::AnyOf(rest)]
                    },
                    true,
                )
            }
            _ if permission.play && preds.is_empty() => (Vec::new(), true),
            _ if permission.play => return Vec::new(),
            _ => (preds.to_vec(), false),
        };
        let Some(spell) = a_spell(&rest) else {
            return Vec::new();
        };
        let prefix = if lands { "play a land or " } else { "" };
        return vec![format!("{prefix}cast {spell}")];
    }
    if !permission.play {
        return spells(preds)
            .into_iter()
            .map(|spells| format!("cast {spells}"))
            .collect();
    }
    match preds {
        [] => vec!["play lands and cast spells".to_owned()],
        [one] if *one == land => vec!["play lands".to_owned()],
        [Pred::AnyOf(parts)] if parts.contains(&land) => {
            let rest: Vec<Pred> = parts
                .iter()
                .filter(|part| **part != land)
                .cloned()
                .collect();
            let rest = if rest.len() == 1 {
                rest
            } else {
                vec![Pred::AnyOf(rest)]
            };
            spells(&rest)
                .into_iter()
                .map(|spells| format!("play lands and cast {spells}"))
                .collect()
        }
        _ => Vec::new(),
    }
}

/// "from the top of your library", "from your graveyard", "from among cards exiled with ~": where the cards are, with
/// the cards' selector left once the zone has said its part.
fn place(permission: &CastPermission) -> Option<(&'static str, CastPermission)> {
    let mut rest = permission.clone();
    let words = match permission.from {
        Some(ZoneKind::Library) => "from the top of your library",
        Some(ZoneKind::Graveyard) => "from your graveyard",
        Some(ZoneKind::Exile) => {
            let exiled = Pred::ExiledWith(Ref::This);
            if !rest.what.0.contains(&exiled) {
                return None;
            }
            rest.what
                .0
                .retain(|pred| *pred != exiled && *pred != Pred::In(ZoneKind::Exile));
            "from among cards exiled with ~"
        }
        _ => return None,
    };
    Some((words, rest))
}

/// Whether the cost is life equal to the mana value of the card cast ("pay life equal to its mana value").
fn life_by_mana_value(cost: &Cost) -> bool {
    matches!(
        cost.0.as_slice(),
        [CostItem::PayLife(Amount::Stat {
            of: Ref::This,
            stat: StatKind::ManaValue,
        })]
    )
}

/// The sentences of a permission whose spells cost life equal to their mana value (CR 118.9): "You may play lands and
/// cast spells from the top of your library. If you cast a spell this way, pay life equal to its mana value rather
/// than pay its mana cost."
fn for_life(permission: &CastPermission) -> Vec<String> {
    let Some(rather) = &permission.rather else {
        return Vec::new();
    };
    if !life_by_mana_value(rather) || permission.free || permission.flash {
        return Vec::new();
    }
    let paid = CastPermission {
        rather: None,
        ..permission.clone()
    };
    let mut out = Vec::new();
    for sentence in sentences(&paid) {
        for paying in ["pay", "paying"] {
            out.push(format!(
                "{sentence}. If you cast a spell this way, pay life equal to its mana value rather than {paying} its mana cost"
            ));
        }
    }
    out
}

/// The sentences of a free cast from a hand once a turn: "Once during each of your turns, you may cast an instant or
/// sorcery spell from your hand without paying its mana cost.", "Once each turn, you may pay {0} rather than pay the
/// mana cost for a colorless spell you cast from your hand."
fn free_once(permission: &CastPermission) -> Vec<String> {
    let paid = CastPermission {
        free: false,
        ..permission.clone()
    };
    let shape = permission.free
        && permission.once
        && !permission.play
        && !permission.flash
        && permission.who == Ref::You
        && permission.from == Some(ZoneKind::Hand)
        && plain(&paid);
    if !shape {
        return Vec::new();
    }
    let Some(spell) = a_spell(&permission.what.0) else {
        return Vec::new();
    };
    if permission.any_turn {
        vec![format!(
            "Once each turn, you may pay {{0}} rather than pay the mana cost for {spell} you cast from your hand"
        )]
    } else {
        vec![format!(
            "Once during each of your turns, you may cast {spell} from your hand without paying its mana cost"
        )]
    }
}

/// The sentences of a permission without its condition.
fn sentences(permission: &CastPermission) -> Vec<String> {
    let permission = normal(permission);
    if permission.rather.is_some() {
        return for_life(&permission);
    }
    if permission.free && permission.once {
        return free_once(&permission);
    }
    if !plain(&permission) {
        return Vec::new();
    }
    if permission.flash {
        return flash(&permission);
    }
    if permission.who != Ref::You {
        return Vec::new();
    }
    let Some((zone, rest)) = place(&permission) else {
        return Vec::new();
    };
    if rest.any_turn && !rest.once {
        return Vec::new();
    }
    let head = match (rest.once, rest.any_turn) {
        (true, false) => "Once during each of your turns, you may",
        (true, true) => "Once each turn, you may",
        _ => "You may",
    };
    let mut out: Vec<String> = verbs(&rest)
        .into_iter()
        .map(|verb| format!("{head} {verb} {zone}"))
        .collect();
    // "You may play cards from your graveyard": lands and spells alike.
    if rest.play && !rest.once && rest.what.0.is_empty() && zone == "from your graveyard" {
        out.push(format!("You may play cards {zone}"));
    }
    // "You may play the top card of your library": lands and spells alike, and only the top card is ever played.
    if rest.play && !rest.once && rest.what.0.is_empty() && zone == "from the top of your library" {
        out.push("You may play the top card of your library".to_owned());
    }
    // "You may play cards exiled with ~": lands and spells alike, the cards the card exiled.
    if rest.play && !rest.once && rest.what.0.is_empty() && zone == "from among cards exiled with ~"
    {
        out.push("You may play cards exiled with ~".to_owned());
    }
    // "You may cast spells from among cards exiled with ~. You can't cast more than one spell this way each turn."
    if rest.once && rest.any_turn && !rest.play {
        let unlimited = CastPermission {
            once: false,
            any_turn: false,
            ..rest.clone()
        };
        for verb in verbs(&unlimited) {
            out.push(format!(
                "You may {verb} {zone}. You can't cast more than one spell this way each turn"
            ));
        }
    }
    out
}

/// "You may cast sorcery spells as though they had flash.", "Any player may cast creature spells as though they had
/// flash.": spells from a hand at any time they could cast an instant.
fn flash(permission: &CastPermission) -> Vec<String> {
    if permission.from.is_some() || permission.play || permission.once || permission.any_turn {
        return Vec::new();
    }
    let who = match permission.who {
        Ref::You => "You",
        Ref::EachPlayer => "Any player",
        _ => return Vec::new(),
    };
    if permission.what.0.is_empty() {
        return Vec::new();
    }
    spells(&permission.what.0)
        .into_iter()
        .map(|spells| format!("{who} may cast {spells} as though they had flash"))
        .collect()
}

/// The text with its first letter in lower case.
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

/// Every wording of a permission to cast and its condition; empty for a permission these sentences do not say.
pub(super) fn gn1q_cast_texts(rule: &GameRule, condition: Option<&Condition>) -> Vec<String> {
    let GameRule::MayCast(permission) = rule else {
        return Vec::new();
    };
    let written = sentences(permission);
    let Some(condition) = condition else {
        return written;
    };
    let helds = as_long_as::texts(condition);
    let mut texts = Vec::new();
    for sentence in &written {
        for held in &helds {
            texts.push(format!("As long as {held}, {}", lower_first(sentence)));
            texts.push(format!("{sentence} as long as {held}"));
        }
        if *condition == Condition::YourTurn {
            texts.push(format!("During your turn, {}", lower_first(sentence)));
        }
    }
    texts
}

/// "You may look at the cards exiled with ~, and you may play lands and cast spells from among those cards.": a look at
/// the cards exiled with the card and a permission over them, in either order, as one sentence.
pub(super) fn gn1q_look_pair_texts(first: &Ability, second: &Ability) -> Vec<String> {
    let look = |ability: &Ability| {
        matches!(ability, Ability::Rule {
            rule: GameRule::LookAtExiled { who: Ref::You, what, only: None },
            condition: None,
            from: ZoneKind::Battlefield,
        } if what.0.contains(&Pred::ExiledWith(Ref::This)))
    };
    let permission = match (first, second) {
        (one, other) if look(one) => other,
        (one, other) if look(other) => one,
        _ => return Vec::new(),
    };
    let Ability::Rule {
        rule: GameRule::MayCast(permission),
        condition: None,
        from: ZoneKind::Battlefield,
    } = permission
    else {
        return Vec::new();
    };
    if permission.from != Some(ZoneKind::Exile) || permission.once {
        return Vec::new();
    }
    let Some((zone, rest)) = place(&normal(permission)) else {
        return Vec::new();
    };
    if zone != "from among cards exiled with ~" || !plain(&rest) || rest.who != Ref::You {
        return Vec::new();
    }
    let mut out = Vec::new();
    for verb in verbs(&rest) {
        for the in ["the ", ""] {
            out.push(format!(
                "You may look at {the}cards exiled with ~, and you may {verb} from among those cards."
            ));
        }
    }
    out
}
