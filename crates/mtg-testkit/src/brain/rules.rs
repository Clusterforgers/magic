//! What a rule of a card costs, waits for and does, read off its types: every effect it holds, those inside another's
//! choice, condition or later trigger included.

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::cost::CostItem;
use mtg_cards::effect::{Effect, TokenRef, branches};
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::{GameRule, Modification};
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::trigger::{ReplaceBy, TriggerPattern};
use mtg_core::card::CardType;
use mtg_engine::abilities::{AbilityRef, AbilitySource};

use super::seen::Seen;

/// Whether `look` holds for one of `effects`, an effect inside one, or what they give away: the abilities of a token or an
/// emblem they make or of a permanent they change.
pub fn any(effects: &[Effect], look: &dyn Fn(&Effect) -> bool) -> bool {
    effects.iter().any(|effect| {
        look(effect)
            || inside(effect).into_iter().any(|effects| any(effects, look))
            || given(effect).iter().any(|rule| any(rule.effects(), look))
    })
}

/// The abilities `effect` gives to what it makes or changes.
fn given(effect: &Effect) -> Vec<&Ability> {
    match effect {
        Effect::CreateToken {
            token: TokenRef::Custom(token) | TokenRef::Sized { token, .. },
            ..
        } => token.abilities.iter().collect(),
        Effect::CreateEmblem { abilities, .. } => abilities.iter().collect(),
        Effect::Continuous { mods, .. } => {
            let mut granted = Vec::new();
            for change in mods {
                if let Modification::GrantAbility(rule) = change {
                    granted.push(rule.as_ref());
                }
            }
            granted
        }
        _ => Vec::new(),
    }
}

/// `effects` and every effect inside one, in the order they are written.
pub fn each(effects: &[Effect]) -> Vec<&Effect> {
    let mut found = Vec::new();
    for effect in effects {
        found.push(effect);
        for inner in inside(effect) {
            found.extend(each(inner));
        }
    }
    found
}

/// The lists of effects inside `effect`: its branches, and what it leaves to a later trigger or in place of an event.
fn inside(effect: &Effect) -> Vec<&[Effect]> {
    match effect {
        Effect::DelayedTrigger { effects, .. } | Effect::Reflexive { effects, .. } => vec![effects],
        Effect::Shield { by, .. } => match by {
            ReplaceBy::Instead(effects)
            | ReplaceBy::InsteadNext(effects)
            | ReplaceBy::Plus(effects)
            | ReplaceBy::PreventAnd(effects)
            | ReplaceBy::PreventNextAnd(effects)
            | ReplaceBy::PreventCountedAnd { effects, .. } => vec![effects],
            _ => Vec::new(),
        },
        effect => branches(effect),
    }
}

/// Whether `effect` lets an attack past its blockers for the turn: it taps, or says who blocks or can't be blocked.
pub fn clears_the_way(effect: &Effect) -> bool {
    match effect {
        Effect::Tap { .. } | Effect::TapOrUntap { .. } => true,
        Effect::Continuous { mods, .. } => mods.iter().any(|change| {
            matches!(
                change,
                Modification::CantBlock
                    | Modification::CantBeBlocked
                    | Modification::CantBeBlockedBy(_)
            )
        }),
        _ => false,
    }
}

/// Whether a rule of `card` does what `look` says.
pub fn card_does(card: &CardDefinition, look: &dyn Fn(&Effect) -> bool) -> bool {
    card.rules.iter().any(|rule| any(rule.effects(), look))
}

/// Whether `effect` draws cards, as the price of what follows included ("you may draw a card. If you do, discard").
pub fn draws(effect: &Effect) -> bool {
    match effect {
        Effect::Draw { .. } => true,
        Effect::Pay { cost, .. } => cost.0.iter().any(|item| matches!(item, CostItem::Draw(_))),
        _ => false,
    }
}

/// The rule of `ability` when it is printed on its card.
pub fn printed<'a>(seen: &Seen<'a>, ability: AbilityRef) -> Option<&'a Ability> {
    let card = seen.card(ability.object)?;
    (ability.source == AbilitySource::Printed)
        .then(|| card.rules.get(ability.ability))
        .flatten()
        .map(AsRef::as_ref)
}

/// Whether `effect` shows cards that were hidden: the top of a library, a hand, a card face down.
pub const fn shows(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::Scry { .. }
            | Effect::Surveil { .. }
            | Effect::LookAtTop { .. }
            | Effect::PlayerLooksAtTop { .. }
            | Effect::LookAtHand { .. }
            | Effect::LookAtFaceDown { .. }
            | Effect::Reveal { .. }
    )
}

/// Whether `effect` searches a library.
pub fn searches(effect: &Effect) -> bool {
    matches!(effect, Effect::Search { .. })
}

/// Whether `effect` searches for cards that may be lands.
pub fn finds_land(effect: &Effect) -> bool {
    matches!(effect, Effect::Search { filter, .. } if lands(filter))
}

/// Whether `effect` makes tokens.
pub fn makes_tokens(effect: &Effect) -> bool {
    matches!(effect, Effect::CreateToken { .. })
}

/// What `effect` destroys, exiles or damages.
pub fn removed(effect: &Effect) -> Option<&Ref> {
    match effect {
        Effect::Destroy { what, .. }
        | Effect::Exile { what, .. }
        | Effect::DealDamage { to: what, .. } => Some(what),
        _ => None,
    }
}

/// Whether `effect` destroys, exiles or damages something.
pub fn removes(effect: &Effect) -> bool {
    removed(effect).is_some()
}

/// Whether `rule` gives up its own permanent to be used.
pub fn gives_itself_up(rule: &Ability) -> bool {
    costs(rule).contains(&CostItem::SacrificeSelf)
}

/// What an activated ability costs; nothing for any other rule.
pub fn costs(rule: &Ability) -> &[CostItem] {
    match rule {
        Ability::Activated { cost, .. } => &cost.0,
        _ => &[],
    }
}

/// The mana value of what using `rule` costs, X counted as none.
pub fn mana(rule: &Ability) -> u32 {
    let of = |item: &CostItem| match item {
        CostItem::Mana(cost) => cost.rest().mana_value(),
        _ => 0,
    };
    costs(rule).iter().map(of).sum()
}

/// Whether using `rule` spends mana.
pub fn costs_mana(rule: &Ability) -> bool {
    costs(rule)
        .iter()
        .any(|item| matches!(item, CostItem::Mana(_)))
}

/// Whether `selector` asks for a land, by its type or a basic land type.
pub fn lands(selector: &Selector) -> bool {
    const BASIC: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    asks(selector, &|pred| match pred {
        Pred::Type(kind) => *kind == CardType::Land,
        Pred::Subtype(kind) => BASIC.contains(&kind.0.as_str()),
        _ => false,
    })
}

/// Whether `look` holds for something `selector` asks for, one way of several included; what it rules out does not
/// count.
pub fn asks(selector: &Selector, look: &dyn Fn(&Pred) -> bool) -> bool {
    fn one(pred: &Pred, look: &dyn Fn(&Pred) -> bool, wanted: bool) -> bool {
        match pred {
            Pred::AnyOf(preds) | Pred::R117AllOf(preds) => {
                preds.iter().any(|pred| one(pred, look, wanted))
            }
            Pred::Not(pred) => one(pred, look, !wanted),
            pred => wanted && look(pred),
        }
    }
    selector.0.iter().any(|pred| one(pred, look, true))
}

/// Whether `look` holds for something `selector` names, what it rules out included.
pub fn names(selector: &Selector, look: &dyn Fn(&Pred) -> bool) -> bool {
    fn one(pred: &Pred, look: &dyn Fn(&Pred) -> bool) -> bool {
        match pred {
            Pred::AnyOf(preds) | Pred::R117AllOf(preds) => preds.iter().any(|pred| one(pred, look)),
            Pred::Not(pred) => one(pred, look),
            pred => look(pred),
        }
    }
    selector.0.iter().any(|pred| one(pred, look))
}

/// Whether `named` is every object of a kind or every player.
pub fn many(named: &Ref) -> bool {
    match named {
        Ref::Each(_) | Ref::EachPlayer | Ref::PlayersWhere { .. } => true,
        Ref::Union(refs) => refs.iter().any(many),
        _ => false,
    }
}

/// Whether `when` waits for something to enter the battlefield that `which` holds for.
pub fn waits_for_entry(when: &TriggerPattern, which: &dyn Fn(&Selector) -> bool) -> bool {
    match when {
        TriggerPattern::ZoneChange {
            what,
            to: Some(ZoneKind::Battlefield),
            ..
        } => which(what),
        TriggerPattern::AnyOf(patterns) => patterns.iter().any(|when| waits_for_entry(when, which)),
        TriggerPattern::Batch(when) => waits_for_entry(when, which),
        _ => false,
    }
}

/// Whether `rule` has or gives protection.
pub fn gives_protection(rule: &Ability) -> bool {
    let protects = |keyword: &Keyword| {
        matches!(
            keyword,
            Keyword::Protection(_) | Keyword::ProtectionSparing { .. }
        )
    };
    let given = |mods: &[Modification]| {
        mods.iter().any(|change| match change {
            Modification::AddProtectionFromChosenColor
            | Modification::AddProtectionFromChosenCardType => true,
            Modification::AddKeyword(keyword) => protects(keyword),
            _ => false,
        })
    };
    match rule {
        Ability::Keyword(keyword)
        | Ability::Rule {
            rule: GameRule::PlayersHave { keyword, .. },
            ..
        } => protects(keyword),
        Ability::Static { mods, .. } => given(mods),
        rule => any(rule.effects(), &|effect| match effect {
            Effect::Continuous { mods, .. } => given(mods),
            Effect::Rule {
                rule: GameRule::PlayersHave { keyword, .. },
                ..
            } => protects(keyword),
            _ => false,
        }),
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the readings of a rule by its types hold for every card of the corpus the words of its card file say them
    //! of, and tell apart the cards whose words mislead.
    use rstest::rstest;

    use super::*;
    use crate::corpus::{card, corpus};

    #[rstest]
    #[case::draws("Draw", draws, 200)]
    #[case::searches("Search", searches, 60)]
    #[case::makes_tokens("CreateToken", makes_tokens, 100)]
    #[case::destroys("Destroy", |effect: &Effect| matches!(effect, Effect::Destroy { .. }), 80)]
    fn a_reading_finds_what_the_card_files_say(
        #[case] word: &str,
        #[case] look: fn(&Effect) -> bool,
        #[case] least: usize,
    ) {
        let (mut read, mut apart) = (0, Vec::new());
        for name in corpus().unwrap().names() {
            let card = card(name).unwrap();
            let effects: Vec<&[Effect]> = card.rules.iter().map(|rule| rule.effects()).collect();
            let said = serde_json::to_string(&effects)
                .unwrap()
                .contains(&format!("\"{word}\":"));
            let found = card_does(&card, &look);
            read += usize::from(found);
            if said != found {
                apart.push(name);
            }
        }
        assert!(read >= least, "{read} cards");
        assert!(apart.len() * 100 <= read, "{apart:?}");
    }

    #[rstest]
    #[case::wilds("Evolving Wilds", true, false)]
    #[case::by_basic_type("Flooded Strand", true, false)]
    #[case::for_mana("Krosan Verge", true, true)]
    #[case::an_artifact("Wayfarer's Bauble", true, true)]
    #[case::a_creature("Burnished Hart", true, true)]
    #[case::stays("Thawing Glaciers", false, true)]
    #[case::a_plain_land("Command Tower", false, false)]
    fn a_search_for_a_land_is_told_by_its_cost_and_filter(
        #[case] name: &str,
        #[case] given_up: bool,
        #[case] mana: bool,
    ) {
        let card = card(name).unwrap();
        let finds = |rule: &&std::sync::Arc<Ability>| any(rule.effects(), &finds_land);
        let search = card.rules.iter().find(finds);
        assert_eq!(search.is_some(), given_up || mana, "{name}");
        if let Some(rule) = search {
            assert_eq!((gives_itself_up(rule), costs_mana(rule)), (given_up, mana));
        }
    }

    #[test]
    fn what_a_selector_rules_out_is_not_asked_for() {
        let land = Pred::Type(CardType::Land);
        let not = |pred: &Pred| Pred::Not(Box::new(pred.clone()));
        let table = [
            (vec![land.clone()], true),
            (vec![not(&land)], false),
            (vec![not(&not(&land))], true),
            (vec![Pred::AnyOf(vec![Pred::This, land.clone()])], true),
            (vec![Pred::AnyOf(vec![Pred::This, not(&land)])], false),
            (Vec::new(), false),
        ];
        for (preds, asked) in table {
            assert_eq!(lands(&Selector(preds.clone())), asked, "{preds:?}");
            let named = names(&Selector(preds.clone()), &|pred| *pred == land);
            assert_eq!(named, !preds.is_empty(), "{preds:?}");
        }
    }
}
