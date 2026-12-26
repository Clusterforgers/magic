//! Payments of a triggered ability read whole. A trigger of a card in its owner's graveyard pays to return the card
//! ("you may pay {R}{R}. If you do, return this card from your graveyard to the battlefield tapped and attacking.") or
//! exiles the card from there as the payment; its words name the zone, so the ability works from the graveyard (CR
//! 113.6k). Besides: an either-or sacrifice ("another creature or a token") and the processors' exiled cards put into
//! their owners' graveyards, as costs anywhere, and the copy exception "it's 1/1 and it's a Nightmare" said as two
//! clauses, and "you may have ~ deal 3 damage" (Valakut).

use super::tokens::Reader;
use crate::cost::CostItem;
use crate::effect::{Destination, Effect};
use crate::refs::{Pred, Ref, Selector};
use crate::seek::Seek as _;
use mtg_core::card::Subtype;

/// Whether the effects ahead name the card in its graveyard: "return this card from your graveyard" or "exile this card
/// from your graveyard".
pub(super) fn t20e_names_itself_in_graveyard(r: &mut Reader<'_>) -> bool {
    r.lookahead(|r| {
        loop {
            let found = r.attempt(|r| {
                (r.word("return") || r.word("exile")).then_some(())?;
                r.source().then_some(())?;
                r.need("from your graveyard")
            });
            if found.is_some() {
                return Some(());
            }
            if r.end() {
                return None;
            }
            r.skip();
        }
    })
    .is_some()
}

/// "return this card from your graveyard to the battlefield tapped and attacking", "... with a finality counter on it",
/// and after a payment (`paid`) "return this card to your hand" and "return it to your hand": the card returns itself from
/// its graveyard, where only an ability that works from there finds it.
pub(super) fn t20e_return_itself(r: &mut Reader<'_>, paid: bool) -> Option<Vec<Effect>> {
    r.from_graveyard.then_some(())?;
    r.need("return")?;
    let itself = r.source() || (r.it == Some(Ref::This) && r.word("it"));
    itself.then_some(())?;
    let named = r.words("from your graveyard");
    // A return to the hand reads only after a payment; without one it stays with the table.
    if paid && r.words("to your hand") {
        return Some(vec![Effect::Move {
            what: Ref::This,
            to: Destination::Hand,
            bind: None,
        }]);
    }
    named.then_some(())?;
    r.need("to the battlefield")?;
    let tapped = r.word("tapped");
    let attacking = tapped && r.words("and attacking");
    let counters = if r.word("with") {
        let (counter, number) = super::counters::counters(r)?;
        r.need("on it")?;
        vec![(counter, number)]
    } else {
        Vec::new()
    };
    let mut effects = vec![Effect::Move {
        what: Ref::This,
        to: Destination::Battlefield {
            tapped,
            under: None,
            transformed: false,
            counters,
        },
        bind: None,
    }];
    if attacking {
        effects.push(Effect::JoinAttack {
            what: Ref::This,
            against: None,
        });
    }
    Some(effects)
}

/// Whether the effects are a payment that returns the card from its graveyard or exiles it from there, so the trigger
/// works from the graveyard.
pub(super) fn t20e_from_graveyard(effects: &[Effect]) -> bool {
    let [
        Effect::Pay {
            who: Ref::You,
            cost,
            paid,
            unpaid,
            ..
        },
    ] = effects
    else {
        return false;
    };
    unpaid.is_empty()
        && (matches!(cost.0.as_slice(), [CostItem::ExileSelf]) || t20e_returns_itself(paid))
}

/// Whether the steps return the card itself to the battlefield or its owner's hand, maybe into the attack.
fn t20e_returns_itself(steps: &[Effect]) -> bool {
    let returns = |step: &Effect| {
        matches!(
            step,
            Effect::Move {
                what: Ref::This,
                to: Destination::Hand
                    | Destination::Battlefield {
                        under: None,
                        transformed: false,
                        ..
                    },
                ..
            }
        )
    };
    match steps {
        [step]
        | [
            step,
            Effect::JoinAttack {
                what: Ref::This,
                against: None,
            },
        ] => returns(step),
        _ => false,
    }
}

/// The wordings of a return into the attack: "return ~ from your graveyard to the battlefield tapped and attacking".
pub(super) fn t20e_attacking_text(effects: &[Effect]) -> Option<String> {
    let [
        Effect::Move {
            what: Ref::This,
            to:
                Destination::Battlefield {
                    tapped: true,
                    under: None,
                    transformed: false,
                    counters,
                },
            ..
        },
        Effect::JoinAttack {
            what: Ref::This,
            against: None,
        },
    ] = effects
    else {
        return None;
    };
    let entering = match counters.as_slice() {
        [] => String::new(),
        [(counter, number)] => format!(
            " with {} on it",
            super::counters::text(
                counter,
                &crate::value::Amount::Fixed(i32::try_from(*number).ok()?)
            )?
        ),
        _ => return None,
    };
    Some(format!(
        "return ~ from your graveyard to the battlefield tapped and attacking{entering}"
    ))
}

/// The payments after "you may" besides a plain discard or sacrifice: the card exiling itself from its graveyard, a
/// discard of a kind of card and a tap of untapped permanents, each a fixed number.
pub(super) fn t20e_may_cost(r: &Reader<'_>, cost: &crate::cost::Cost) -> bool {
    use crate::value::Amount;
    match cost.0.as_slice() {
        [CostItem::ExileSelf] => r.from_graveyard,
        [
            CostItem::Discard {
                count: Amount::Fixed(_),
                filter: Some(_),
            }
            | CostItem::ExiledToGraveyard {
                count: Amount::Fixed(_),
                ..
            },
        ] => true,
        _ => false,
    }
}

/// One kind of permanent of an either-or sacrifice: a card type, "token" or a subtype.
fn t20e_kind(r: &mut Reader<'_>) -> Option<Pred> {
    if r.word("token") {
        return Some(Pred::Token);
    }
    if let Some(card_type) = r.peek_word().and_then(super::selectors::card_type) {
        r.skip();
        return Some(Pred::Type(card_type));
    }
    super::selectors::subtype(r).map(|name| Pred::Subtype(Subtype(name)))
}

/// The words of one kind of [`t20e_kind`].
fn t20e_kind_text(pred: &Pred) -> Option<String> {
    match pred {
        Pred::Token => Some("token".to_owned()),
        Pred::Type(card_type) => Some(super::selectors::type_name(*card_type).to_owned()),
        Pred::Subtype(Subtype(name)) => Some(name.clone()),
        _ => None,
    }
}

/// "another creature or a token", "a token or a land", "a land or Lander", "another creature or artifact": one permanent
/// of either kind, the article of the second said or not.
pub(super) fn t20e_either_sacrifice(r: &mut Reader<'_>) -> Option<CostItem> {
    let other = r.word("another");
    if !other {
        (r.word("a") || r.word("an")).then_some(())?;
    }
    let first = t20e_kind(r)?;
    r.word("or").then_some(())?;
    let article = r.word("a") || r.word("an");
    let second = t20e_kind(r)?;
    // "a land or Lander": a subtype after "or" goes without its article, a card type or a token with it.
    // "another creature or token" (Ice Cream Kitty) says a token either way.
    (article != matches!(second, Pred::Subtype(_)) || second == Pred::Token).then_some(())?;
    (first != second).then_some(())?;
    // Two card types with one article are the phrase reader's; with two only after "another" (`t20e_article_wordings`).
    let types = matches!((&first, &second), (Pred::Type(_), Pred::Type(_)));
    (!types || other).then_some(())?;
    let mut filter = vec![Pred::AnyOf(vec![first, second])];
    if other {
        filter.push(Pred::Other);
    }
    Some(CostItem::Sacrifice {
        filter: Selector(filter),
        count: crate::value::Amount::one(),
    })
}

/// The words of an either-or sacrifice, without the verb: "another creature or a token", "a land or Lander".
pub(super) fn t20e_either_sacrifice_text(filter: &Selector) -> Option<String> {
    let (kinds, other) = match filter.0.as_slice() {
        [Pred::AnyOf(kinds)] => (kinds, false),
        [Pred::AnyOf(kinds), Pred::Other] => (kinds, true),
        _ => return None,
    };
    let [first, second] = kinds.as_slice() else {
        return None;
    };
    // Two card types share one article ("another creature or artifact"), which the phrase writer says.
    if matches!((first, second), (Pred::Type(_), Pred::Type(_))) {
        return None;
    }
    let plain = matches!(second, Pred::Subtype(_));
    let (first, second) = (t20e_kind_text(first)?, t20e_kind_text(second)?);
    let opening = if other {
        "another"
    } else {
        super::triggers::article(&first)
    };
    Some(if plain {
        format!("{opening} {first} or {second}")
    } else {
        format!(
            "{opening} {first} or {} {second}",
            super::triggers::article(&second)
        )
    })
}

/// The return of [`t20e_return_itself`] as the whole sentence after a payment, read before the shapes that read a part
/// of it.
pub(super) fn t20e_returned(r: &mut Reader<'_>) -> Option<Vec<Effect>> {
    r.attempt(|r| {
        let found = t20e_return_itself(r, true)?;
        r.lookahead(|r| r.sentence_end().then_some(()))?;
        Some(found)
    })
}

/// After "put": "a card an opponent owns from exile into that player's graveyard", "two cards your opponents own from
/// exile into their owners' graveyards" (the processors' cost).
pub(super) fn t20e_exiled_to_graveyard(r: &mut Reader<'_>) -> Option<CostItem> {
    use crate::value::Amount;
    let count = if r.r376_text("a card an opponent owns from exile into that player's graveyard") {
        1
    } else {
        let count = super::amounts::number_word(r.take_word()?)?;
        (count > 1).then_some(())?;
        r.r376_text("cards your opponents own from exile into their owners' graveyards")
            .then_some(())?;
        count
    };
    Some(CostItem::ExiledToGraveyard {
        filter: Selector(vec![Pred::OwnedBy(Ref::Opponents)]),
        count: Amount::Fixed(i32::try_from(count).ok()?),
    })
}

/// The words of [`t20e_exiled_to_graveyard`] with the verb.
pub(super) fn t20e_exiled_to_graveyard_text(item: &CostItem) -> Option<String> {
    use crate::value::Amount;
    let CostItem::ExiledToGraveyard {
        filter,
        count: Amount::Fixed(count),
    } = item
    else {
        return None;
    };
    (filter.0 == [Pred::OwnedBy(Ref::Opponents)]).then_some(())?;
    if *count == 1 {
        return Some(
            "Put a card an opponent owns from exile into that player's graveyard".to_owned(),
        );
    }
    Some(format!(
        "Put {} cards your opponents own from exile into their owners' graveyards",
        super::amounts::count_word(u32::try_from(*count).ok().filter(|n| *n > 1)?)?
    ))
}

/// The card types an either-or sacrifice names with an article of their own.
const T20E_TYPES: [&str; 5] = [
    "artifact",
    "creature",
    "enchantment",
    "land",
    "planeswalker",
];

/// "sacrifice another creature or an artifact" beside "sacrifice another creature or artifact", and "or token" beside "or
/// a token": the second kind of an either-or sacrifice may say its article.
pub(super) fn t20e_article_wordings(texts: &mut Vec<String>) {
    let mut said = Vec::new();
    for text in texts.iter() {
        if text.contains("acrifice another ") && text.contains(" or a token") {
            said.push(text.swap_once(" or a token", " or token"));
        }
        for first in T20E_TYPES {
            for second in T20E_TYPES.iter().filter(|second| **second != first) {
                let plain = format!("acrifice another {first} or {second}");
                if text.contains(&plain) {
                    let article = super::triggers::article(second);
                    said.push(text.swap_all(
                        &plain,
                        &format!("acrifice another {first} or {article} {second}"),
                    ));
                }
            }
        }
    }
    texts.extend(said);
}

/// "except it's 1/1 and it's a Nightmare in addition to its other types" beside "except it's a 1/1 Nightmare in addition
/// to its other types": a copy exception of a size and a creature type said as two clauses (Nightmare Shepherd).
pub(super) fn t20e_size_and_type_wordings(texts: &mut Vec<String>) {
    const TAIL: &str = " in addition to its other types";
    let mut said = Vec::new();
    for text in texts.iter() {
        for opening in ["except it's a ", "except it's an "] {
            let Some(at) = text.find(opening) else {
                continue;
            };
            let rest = &text[at + opening.len()..];
            let Some(end) = rest.find(TAIL) else {
                continue;
            };
            let Some((size, kind)) = rest[..end].split_once(' ') else {
                continue;
            };
            let sized = size.split_once('/').is_some_and(|(power, toughness)| {
                [power, toughness]
                    .iter()
                    .all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            });
            if !sized || kind.is_empty() {
                continue;
            }
            let article = super::triggers::article(kind);
            said.push(format!(
                "{}except it's {size} and it's {article} {kind}{}",
                &text[..at],
                &rest[end..]
            ));
        }
    }
    texts.extend(said);
}

/// The bare verbs "you may have" puts after another subject, with their forms after that subject alone.
// A player's life change is left out: "you may have target player lose 1 life" stays with the table.
const T20E_VERBS: [(&str, &str); 4] = [
    ("deal", "deals"),
    ("fight", "fights"),
    ("connive", "connives"),
    ("assign", "assigns"),
];

/// After "you may": "have ~ deal 3 damage to any target", "have it fight target creature you don't control": one step
/// of another subject that the controller may choose, read as the sentence "~ deals 3 damage to any target".
pub(super) fn t20e_may_have(r: &mut Reader<'_>) -> Option<Vec<Effect>> {
    use super::tokens::Token;
    r.need("have")?;
    let conjugated = |tokens: &[Token]| {
        let at = tokens.iter().position(|token| {
            matches!(token, Token::Word(word) if T20E_VERBS.iter().any(|(bare, _)| bare == word))
        })?;
        // The subject comes first: a verb right after "have" has none.
        (at > 0).then_some(())?;
        let mut edited = tokens.to_vec();
        if let Token::Word(word) = &tokens[at] {
            let (_, said) = T20E_VERBS.iter().find(|(bare, _)| bare == word)?;
            edited[at] = Token::Word((*said).to_owned());
        }
        Some(edited)
    };
    let found = r.c10_dice_rewritten(conjugated, super::effects::one_sentence)?;
    (found.len() == 1).then_some(())?;
    Some(vec![Effect::May {
        who: Ref::You,
        effects: found,
        bind: None,
    }])
}

/// "you may have ~ deal 3 damage to any target" for the "you may ~ deals 3 damage to any target" the writer puts together
/// from a choice and a step of another subject ([`t20e_may_have`]).
pub(super) fn t20e_may_have_wordings(texts: &mut Vec<String>) {
    let mut said = Vec::new();
    for text in texts.iter() {
        let Some(at) = text.place_of("you may ") else {
            continue;
        };
        let rest = &text[at + "you may ".len()..];
        let words: Vec<&str> = rest.split(' ').collect();
        let Some((verb, bare)) = words
            .iter()
            .take(5)
            .enumerate()
            .skip(1)
            .find_map(|(i, word)| {
                T20E_VERBS
                    .iter()
                    .find(|(_, form)| form == word)
                    .map(|(bare, _)| (i, *bare))
            })
        else {
            continue;
        };
        let mut had = words.clone();
        had[verb] = bare;
        said.push(format!("{}you may have {}", &text[..at], had.join(" ")));
    }
    texts.extend(said);
}

/// "As ~ enters, you may put two cards ... If you do, ~ enters with four +1/+1 counters on it." beside "If you do, put four
/// +1/+1 counters on ~.": counters put as the card enters are the counters it enters with (Ulamog's Despoiler).
pub(super) fn t20e_enters_with_wordings(texts: &mut Vec<String>) {
    let mut said = Vec::new();
    for text in texts.iter() {
        if !text.starts_with("As ~ enters, you may ") {
            continue;
        }
        let Some(at) = text.place_of(". If you do, put ") else {
            continue;
        };
        let Some(counters) = text[at + ". If you do, put ".len()..].strip_suffix(" on ~.") else {
            continue;
        };
        if counters.contains(['.', ',']) {
            continue;
        }
        said.push(format!(
            "{}. If you do, ~ enters with {counters} on it.",
            &text[..at]
        ));
    }
    texts.extend(said);
}

/// "Whenever a Dragon you control dies while ~ is in your graveyard, you may pay {1}{B}. If you do, return ~ from your
/// graveyard ...": a payment that brings the card back from its graveyard may name the zone in the event too (Boneyard
/// Scourge).
pub(super) fn t20e_while_in_graveyard_wordings(texts: &mut Vec<String>) {
    let mut said = Vec::new();
    for text in texts.iter() {
        if !(text.starts_with("When") && text.contains(" ~ from your graveyard")) {
            continue;
        }
        let Some(at) = text.place_of(", you may ") else {
            continue;
        };
        if text[..at].contains('~') || text[..at].contains(" if ") {
            continue;
        }
        said.push(format!(
            "{} while ~ is in your graveyard{}",
            &text[..at],
            &text[at..]
        ));
    }
    texts.extend(said);
}
