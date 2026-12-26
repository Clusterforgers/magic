//! zm1: spells cast with a quality the cast writers do not word, and events a spell or ability causes, as the card
//! prints them around the steps of a stand-in event (`zm1_events`). A spell's qualities: "kicked", "that has convoke",
//! "from your graveyard", "with a single target", "that targets only ~", "with the same name as a card in your
//! graveyard", "that's one or more colors", and "if mana from a Treasure was spent to cast it" (CR 601.2h); a spell you
//! control is one you cast (CR 112.2). Causes (CR 603.2, `TriggerPattern::Caused`): "Whenever you tap an untapped
//! creature an opponent controls", "Whenever you put a +1/+1 counter on a creature", "Whenever you turn a permanent
//! face up", "Whenever a spell or ability you control counters a spell", "Whenever a spell or ability causes a
//! player to shuffle their library" and "Whenever a spell or ability an opponent controls causes you to discard a
//! card".

use crate::seek::Seek as _;
use mtg_core::card::{CardType, Subtype};

use crate::ability::{Ability, Limit};
use crate::did::Action;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::spend::SpendFilter;
use crate::trigger::TriggerPattern;

use super::selectors::{Form, phrase_text};
use super::zm1_events::{Zm1Plan, zm1_stand_heads, zm1_with_conditions};

/// The plan of a cast or a caused event only this module words.
pub(super) fn zm1_cast_plan(
    when: &TriggerPattern,
    zone: ZoneKind,
    limit: Option<Limit>,
    written: fn(&Ability) -> Vec<String>,
) -> Option<Zm1Plan> {
    match when {
        // A trigger on its own card's cast with a quality is written to work from the stack (CR 113.6j).
        TriggerPattern::SpellCast { what, .. } if what.0.contains(&Pred::This) => {
            (zone == ZoneKind::Stack).then_some(())?;
            zm1_own_cast(what, written)
        }
        TriggerPattern::SpellCast { what, by } if zone == ZoneKind::Battlefield => {
            zm1_spell_cast(what, by, written)
        }
        // The card's own discard triggers in the graveyard it was discarded to (CR 113.6j).
        TriggerPattern::Caused {
            inner,
            by: Some(Ref::Opponents),
            source,
        } if source.is_empty() && zone == ZoneKind::Graveyard => zm1a_own_discard(
            inner,
            "a spell or ability an opponent controls causes you to discard",
        ),
        TriggerPattern::Discarded { .. } if zone == ZoneKind::Graveyard => {
            zm1a_own_discard(when, "you discard")
        }
        TriggerPattern::Caused { inner, by, source }
            if source.is_empty() && zone == ZoneKind::Battlefield =>
        {
            zm1_caused(inner, by.as_ref(), limit)
        }
        _ => None,
    }
}

/// "When you cast ~, if it was kicked," and "When you cast ~ from your hand,": the card's own cast with a quality.
fn zm1_own_cast(what: &Selector, written: fn(&Ability) -> Vec<String>) -> Option<Zm1Plan> {
    let rest: Vec<&Pred> = what
        .0
        .iter()
        .filter(|pred| **pred != Pred::This && **pred != Pred::OwnedBy(Ref::You))
        .collect();
    let stand_in = TriggerPattern::SpellCast {
        what: Selector::this(),
        by: Ref::You,
    };
    let stands = zm1_stand_heads(&stand_in, ZoneKind::Stack, written);
    let heads = match rest.as_slice() {
        [Pred::Kicked] => zm1_with_conditions(&stands, &["it was kicked".to_owned()]),
        [
            Pred::WasCast {
                by: Some(Ref::You),
                from: Some(ZoneKind::Hand),
            },
        ] if what.0.contains(&Pred::OwnedBy(Ref::You)) => stands
            .iter()
            .filter_map(|head| head.strip_suffix(", "))
            .map(|event| format!("{event} from your hand, "))
            .collect(),
        _ => return None,
    };
    Some(Zm1Plan {
        stand_in,
        zone: ZoneKind::Stack,
        heads,
    })
}

/// "When a spell or ability an opponent controls causes you to discard ~," and "When you discard ~,": the card's own
/// discard by its owner, worded around the steps of its cycling, which finds the card in the same graveyard.
fn zm1a_own_discard(discarded: &TriggerPattern, verb: &str) -> Option<Zm1Plan> {
    let TriggerPattern::Discarded { what, by } = discarded else {
        return None;
    };
    (*what == Selector::this() && matches!(by, Ref::You | Ref::EachPlayer)).then_some(())?;
    Some(Zm1Plan {
        stand_in: TriggerPattern::Cycled {
            what: Selector::this(),
            by: Ref::You,
        },
        zone: ZoneKind::Graveyard,
        heads: vec![format!("When {verb} ~, ")],
    })
}

/// The qualities of a spell said around the words of its kind: an adjective before it, words after it, and a condition
/// after the event.
#[derive(Default)]
struct Zm1Said {
    /// "kicked".
    adjective: Option<&'static str>,
    /// " that has convoke", " from your graveyard".
    after: Vec<String>,
    /// "mana from a Treasure was spent to cast it".
    condition: Option<String>,
}

/// "Whenever you cast a kicked spell", "Whenever you cast a spell from your graveyard", "Whenever you cast a spell, if
/// mana from a Treasure was spent to cast it,": the qualities no cast writer words, after the words of the rest.
fn zm1_spell_cast(
    what: &Selector,
    by: &Ref,
    written: fn(&Ability) -> Vec<String>,
) -> Option<Zm1Plan> {
    let caster = by;
    let mut by = by.clone();
    let mut kept: Vec<Pred> = Vec::new();
    let mut said = Zm1Said::default();
    let owned = what.0.contains(&Pred::OwnedBy(Ref::You));
    for pred in &what.0 {
        match pred {
            // A spell is what is cast; the caster of a spell controls it; "your graveyard" says the owner.
            Pred::Spell | Pred::OwnedBy(Ref::You) => {}
            Pred::ControlledBy(caster) if by == Ref::EachPlayer => by = caster.clone(),
            Pred::Kicked if said.adjective.is_none() => said.adjective = Some("kicked"),
            Pred::HasKeyword(crate::keyword::Keyword::Convoke) => {
                said.after.push(" that has convoke".to_owned());
            }
            Pred::WasCast {
                by: caster,
                from: Some(zone),
            } if caster.as_ref().is_none_or(|caster| *caster == by) => {
                said.after.push(zm1_cast_from(*zone, owned)?);
            }
            Pred::SpentFrom { from, least } if said.condition.is_none() => {
                said.condition = Some(zm1_spent_from(from, *least)?);
            }
            // "Targets only a single creature" holds for several targets that are that creature, so it is not one target.
            Pred::SingleTarget
                if what
                    .0
                    .iter()
                    .any(|other| matches!(other, Pred::Targeting(_))) =>
            {
                return None;
            }
            Pred::SingleTarget => said.after.push(" with a single target".to_owned()),
            Pred::R114TargetsOnlyOne(targeted) => {
                said.after.push(clread12_only_one(targeted)?);
            }
            Pred::Targeting(targeted) => said.after.push(zm1_targets(targeted)?),
            Pred::SharesName(names) => said.after.push(zm1_same_name(names)?),
            Pred::Not(inner) if **inner == Pred::Colorless => {
                said.after.push(" that's one or more colors".to_owned());
            }
            other => kept.push(other.clone()),
        }
    }
    let changed = said.adjective.is_some() || !said.after.is_empty() || said.condition.is_some();
    let stand_in = TriggerPattern::SpellCast {
        what: Selector(kept),
        by,
    };
    if !changed {
        if stand_in
            == (TriggerPattern::SpellCast {
                what: what.clone(),
                by: caster.clone(),
            })
        {
            return None;
        }
        // The same spells without a redundant "spell" or with the caster named as the spell's controller.
        let stands = zm1_stand_heads(&stand_in, ZoneKind::Battlefield, written);
        return Some(Zm1Plan {
            stand_in,
            zone: ZoneKind::Battlefield,
            heads: stands,
        });
    }
    let mut heads = Vec::new();
    for head in zm1_stand_heads(&stand_in, ZoneKind::Battlefield, written) {
        let Some(event) = head.strip_suffix(", ") else {
            continue;
        };
        let Some(event) = zm1_with_adjective(event, said.adjective) else {
            continue;
        };
        let event = format!("{event}{}", said.after.concat());
        match &said.condition {
            Some(condition) => heads.push(format!("{event}, if {condition}, ")),
            None => heads.push(format!("{event}, ")),
        }
    }
    let (with, that) = (" with the same name as ", " that has the same name as ");
    let same: Vec<String> = heads
        .iter()
        .filter(|head| head.contains(with))
        .map(|head| head.replacen(with, that, 1))
        .collect();
    heads.extend(same);
    Some(Zm1Plan {
        stand_in,
        zone: ZoneKind::Battlefield,
        heads,
    })
}

/// The event with an adjective before the spell's words: "Whenever you cast a creature spell" as "Whenever you cast a
/// kicked creature spell"; the event itself without one.
fn zm1_with_adjective(event: &str, adjective: Option<&str>) -> Option<String> {
    let Some(adjective) = adjective else {
        return Some(event.to_owned());
    };
    for verb in [" cast ", " casts "] {
        for article in ["a ", "an "] {
            let head = format!("{verb}{article}");
            if let Some(at) = event.place_of(&head) {
                let (before, after) = event.split_at(at + head.len());
                let before = &before[..before.len() - article.len()];
                let article = super::triggers::article(adjective);
                return Some(format!("{before}{article} {adjective} {after}"));
            }
        }
    }
    None
}

/// " from your graveyard", " from a graveyard", " from your library", " from exile".
fn zm1_cast_from(zone: ZoneKind, owned: bool) -> Option<String> {
    Some(match (zone, owned) {
        (ZoneKind::Graveyard, true) => " from your graveyard".to_owned(),
        (ZoneKind::Graveyard, false) => " from a graveyard".to_owned(),
        (ZoneKind::Library, true) => " from your library".to_owned(),
        (ZoneKind::Exile, _) => " from exile".to_owned(),
        _ => return None,
    })
}

/// "mana from a Treasure was spent to cast it", "three or more mana from creatures was spent to cast it".
fn zm1_spent_from(from: &SpendFilter, least: u32) -> Option<String> {
    let treasure = SpendFilter {
        subtypes: vec![Subtype("Treasure".to_owned())],
        ..SpendFilter::default()
    };
    let creatures = SpendFilter {
        types: vec![CardType::Creature],
        ..SpendFilter::default()
    };
    if *from == treasure && least == 1 {
        return Some("mana from a Treasure was spent to cast it".to_owned());
    }
    if *from == creatures && least > 1 {
        let count = super::amounts::count_word(least)?;
        return Some(format!(
            "{count} or more mana from creatures was spent to cast it"
        ));
    }
    None
}

/// " that targets only a single creature you control", " that targets only ~".
fn clread12_only_one(targeted: &Selector) -> Option<String> {
    if targeted.0 == [Pred::This] {
        return Some(" that targets only ~".to_owned());
    }
    let objects = zm1_on_battlefield(targeted);
    let words = phrase_text(&objects, Form::Subject)?;
    Some(format!(" that targets only a single {words}"))
}

/// The selector without "on the battlefield", which a permanent's own words say.
fn zm1_on_battlefield(selector: &Selector) -> Selector {
    Selector(
        selector
            .0
            .iter()
            .filter(|pred| **pred != Pred::In(ZoneKind::Battlefield))
            .cloned()
            .collect(),
    )
}

/// " that targets one or more permanents", " that targets a creature you control".
fn zm1_targets(targeted: &Selector) -> Option<String> {
    if targeted.0 == [Pred::In(ZoneKind::Battlefield)] {
        return Some(" that targets one or more permanents".to_owned());
    }
    let objects = zm1_on_battlefield(targeted);
    let words = phrase_text(&objects, Form::Subject)?;
    Some(format!(
        " that targets {} {words}",
        super::triggers::article(&words)
    ))
}

/// " with the same name as a card in your graveyard", " with the same name as a card exiled with ~".
fn zm1_same_name(names: &Ref) -> Option<String> {
    let Ref::Each(cards) = names else {
        return None;
    };
    // Not "their graveyard": the cards' selector has no candidate spell to name its caster by.
    let place = if cards.0.contains(&Pred::In(ZoneKind::Graveyard)) {
        (cards.0.contains(&Pred::OwnedBy(Ref::You)) && cards.0.len() == 2).then_some(())?;
        "in your graveyard".to_owned()
    } else if cards.0.contains(&Pred::ExiledWith(Ref::This))
        && cards.0.contains(&Pred::In(ZoneKind::Exile))
        && cards.0.len() == 2
    {
        "exiled with ~".to_owned()
    } else {
        return None;
    };
    Some(format!(" with the same name as a card {place}"))
}

/// The plan of an event a spell or ability causes.
fn zm1_caused(inner: &TriggerPattern, by: Option<&Ref>, limit: Option<Limit>) -> Option<Zm1Plan> {
    let zone = ZoneKind::Battlefield;
    let (stand_in, heads) = match (inner, by) {
        (TriggerPattern::Tapped { what }, Some(Ref::You)) => {
            let one = phrase_text(what, Form::Subject)?;
            let mut heads = vec![format!("Whenever you tap an untapped {one}, ")];
            // Once a turn, the first of the creatures tapped together triggers it.
            if matches!(limit, Some(Limit::OncePerTurn)) {
                let many = phrase_text(what, Form::All)?;
                heads.push(format!("Whenever you tap one or more untapped {many}, "));
            }
            (inner.clone(), heads)
        }
        (
            TriggerPattern::CountersPut {
                what,
                counter,
                each: false,
            },
            Some(Ref::You),
        ) => {
            let kind = match counter {
                Some(counter) => format!("{} ", super::counters::kind_text(counter)?),
                None => String::new(),
            };
            let article = super::triggers::article(if kind.is_empty() { "counter" } else { &kind });
            let subject = super::triggers::subject_text(what)?;
            (
                inner.clone(),
                vec![format!("Whenever you put {article} {kind}counter on {subject}, ")],
            )
        }
        (TriggerPattern::Batch(batched), Some(Ref::You)) => zm1_counters_together(batched)?,
        (TriggerPattern::TurnedFaceUp { what }, Some(Ref::You)) if what.is_empty() => (
            inner.clone(),
            vec!["Whenever you turn a permanent face up, ".to_owned()],
        ),
        (
            TriggerPattern::Did {
                action: Action::Countered,
                who: Ref::EachPlayer,
                what,
            },
            Some(Ref::You),
        ) if what.is_empty() || what.0 == [Pred::Spell] => (
            TriggerPattern::SpellCast {
                what: Selector::default(),
                by: Ref::You,
            },
            vec!["Whenever a spell or ability you control counters a spell, ".to_owned()],
        ),
        (
            TriggerPattern::Did {
                action: Action::Shuffled,
                who: Ref::EachPlayer,
                what,
            },
            None,
        ) if what.is_empty() => (
            inner.clone(),
            vec!["Whenever a spell or ability causes a player to shuffle their library, ".to_owned()],
        ),
        (TriggerPattern::Discarded { what, by: Ref::You }, Some(Ref::Opponents))
            if what.is_empty() =>
        {
            (
                inner.clone(),
                vec![
                    "Whenever a spell or ability an opponent controls causes you to discard a card, "
                        .to_owned(),
                ],
            )
        }
        _ => return None,
    };
    Some(Zm1Plan {
        stand_in,
        zone,
        heads,
    })
}

/// "Whenever you put one or more +1/+1 counters on a Goblin you control" (the counters on each permanent an event,
/// CR 603.2c) and "... on one or more other Heroes you control" (the batch one event): the stand-in is one put.
fn zm1_counters_together(batched: &TriggerPattern) -> Option<(TriggerPattern, Vec<String>)> {
    let TriggerPattern::CountersPut {
        what,
        counter,
        each,
    } = batched
    else {
        return None;
    };
    let kind = match counter {
        Some(counter) => format!("{} ", super::counters::kind_text(counter)?),
        None => String::new(),
    };
    let objects = zm1_on_battlefield(what);
    let on = if *each {
        super::triggers::subject_text(&objects)?
    } else {
        format!("one or more {}", phrase_text(&objects, Form::All)?)
    };
    let stand_in = TriggerPattern::CountersPut {
        what: objects,
        counter: counter.clone(),
        each: false,
    };
    Some((
        stand_in,
        vec![format!(
            "Whenever you put one or more {kind}counters on {on}, "
        )],
    ))
}
