//! pe1: the exile a permission to play the exiled cards follows, worded here when no other writer words it (checker
//! only): from the top of a player's library ("exile the top card of each player's library", "target opponent exiles
//! the top two cards of their library", "exile that many cards from the top of your library"), after a look ("look at the
//! top card of that player's library, then exile it face down", or "exile the top two cards of target opponent's library
//! face down" with "You may look at and play those cards"), a look at several cards and one exiled ("look at the top
//! four cards of target opponent's library, exile one of them face down, then put the rest on the bottom of that library
//! in a random order"), one card chosen from those exiled ("Choose one of them.") and a hand exiled and drawn again.

use super::super::super::amounts::count_word;
use super::super::super::library::top_text;
use super::super::super::selectors::{Form, phrase_text, spec_text};
use super::super::capitalize;
use crate::effect::{Destination, Effect, Order, Place};
use crate::refs::{Bounds, Pred, Ref, Selector, TargetSpec, ZoneKind};
use crate::value::Amount;

/// A run of steps at the end of the steps before a permission, and its sentences.
pub(super) struct Run {
    /// Where the run starts among the steps before the permission.
    pub start: usize,
    /// The sentences, opening in lower case, without the last period.
    pub texts: Vec<String>,
    /// The look at the exiled cards is said in the permission: "You may look at and play those cards".
    pub looks: bool,
}

/// Whether a player reference names one player.
pub(super) fn one_player(who: &Ref) -> bool {
    matches!(
        who,
        Ref::You
            | Ref::Target(_)
            | Ref::Triggering
            | Ref::TriggeringPlayer
            | Ref::ActivePlayer
            | Ref::Defending
            | Ref::ControllerOf(_)
            | Ref::OwnerOf(_)
    )
}

/// Whose library a step takes cards from, and the player as the subject of "exiles": "target opponent's library",
/// "each player's library", "that player's library".
fn libraries(who: &Ref, targets: &[TargetSpec]) -> Vec<(String, Option<String>)> {
    match who {
        Ref::You => vec![("your library".to_owned(), None)],
        Ref::Target(0) => targets
            .first()
            .and_then(spec_text)
            .map(|player| (format!("{player}'s library"), Some(player)))
            .into_iter()
            .collect(),
        Ref::Triggering | Ref::TriggeringPlayer => vec![
            (
                "that player's library".to_owned(),
                Some("that player".to_owned()),
            ),
            ("their library".to_owned(), None),
        ],
        Ref::ActivePlayer => vec![(
            "that player's library".to_owned(),
            Some("that player".to_owned()),
        )],
        Ref::Defending => vec![
            (
                "defending player's library".to_owned(),
                Some("defending player".to_owned()),
            ),
            ("their library".to_owned(), None),
        ],
        Ref::Opponents => vec![(
            "each opponent's library".to_owned(),
            Some("each opponent".to_owned()),
        )],
        Ref::EachPlayer => vec![(
            "each player's library".to_owned(),
            Some("each player".to_owned()),
        )],
        _ => Vec::new(),
    }
}

/// The library said again after a look at it: "your library", "that library", "their library".
fn library_again(who: &Ref) -> &'static [&'static str] {
    match who {
        Ref::You => &["your library"],
        Ref::Target(0) | Ref::Triggering | Ref::TriggeringPlayer | Ref::Defending => {
            &["that library", "their library"]
        }
        _ => &[],
    }
}

/// "exile the top two cards of each player's library", "target opponent exiles the top card of their library", "exile
/// that many cards from the top of your library", with " face down" for a hidden exile.
fn top_texts(who: &Ref, count: &Amount, face: &str, targets: &[TargetSpec]) -> Vec<String> {
    let top = match count {
        Amount::Triggering => None,
        _ => match top_text(count) {
            Some(top) => Some(top),
            None => return Vec::new(),
        },
    };
    let mut out = Vec::new();
    for (library, subject) in libraries(who, targets) {
        let (taken, theirs) = match &top {
            Some(top) => (
                format!("{top} of {library}"),
                format!("{top} of their library"),
            ),
            None => (
                format!("that many cards from the top of {library}"),
                "that many cards from the top of their library".to_owned(),
            ),
        };
        out.push(format!("exile {taken}{face}"));
        if let Some(subject) = &subject {
            out.push(format!("{subject} exiles {theirs}{face}"));
        }
    }
    out
}

/// The exile from the top of a library a permission follows.
fn exile_top_texts(step: &Effect, targets: &[TargetSpec]) -> Vec<String> {
    match step {
        Effect::ExileTop {
            who,
            count,
            sealed: false,
            bottom: false,
            r406_held_by: None,
            ..
        } => top_texts(who, count, "", targets),
        _ => Vec::new(),
    }
}

/// "look at the top card of that player's library, then exile it face down": a look at the top cards of a library and the
/// exile of all of them face down, the player who exiles them allowed to look at them; with `looks`, the same exile said
/// without the look ("exile the top card of that player's library face down"), which the permission says.
fn look_exile_texts(
    look: &Effect,
    exile: &Effect,
    targets: &[TargetSpec],
    looks: bool,
) -> Vec<String> {
    let (
        Effect::LookAtTop {
            who, count, bind, ..
        },
        Effect::ExileHidden {
            what: Ref::Bound(looked),
            held: true,
            sealed: false,
            ..
        },
    ) = (look, exile)
    else {
        return Vec::new();
    };
    if looked != bind {
        return Vec::new();
    }
    if looks {
        return top_texts(who, count, " face down", targets);
    }
    let Some(top) = top_text(count) else {
        return Vec::new();
    };
    let them: &[&str] = if count.is_one() && one_player(who) {
        &["it"]
    } else {
        &["those cards", "them"]
    };
    let mut out = Vec::new();
    for (library, _) in libraries(who, targets) {
        for them in them {
            for join in [", then", " and"] {
                out.push(format!(
                    "look at {top} of {library}{join} exile {them} face down"
                ));
            }
        }
    }
    out
}

/// Whether a reference names the cards bound to `name` that are still in a library: the name, or the cards of the
/// library that are those cards.
fn names_looked(what: &Ref, name: &str) -> bool {
    match what {
        Ref::Bound(bound) => bound == name,
        Ref::Each(Selector(preds)) => {
            preds.len() == 2
                && preds.contains(&Pred::In(ZoneKind::Library))
                && preds.contains(&Pred::Is(Ref::Bound(name.to_owned())))
        }
        _ => false,
    }
}

/// The cards chosen from those looked at, and how many: "one of them", "two of them", "a creature card from among
/// them" (with `may`).
fn chosen_words(from: &Ref, count: &Bounds, looked: &str) -> Option<(Vec<String>, bool)> {
    let preds: Vec<Pred> = match from {
        Ref::Bound(bound) if bound == looked => Vec::new(),
        Ref::Each(Selector(preds)) => {
            let named = Pred::Is(Ref::Bound(looked.to_owned()));
            if !preds.contains(&named) || !preds.contains(&Pred::In(ZoneKind::Library)) {
                return None;
            }
            preds
                .iter()
                .filter(|pred| **pred != named && **pred != Pred::In(ZoneKind::Library))
                .cloned()
                .collect()
        }
        _ => return None,
    };
    let fixed = |amount: &Amount| match amount {
        Amount::Fixed(number) => u32::try_from(*number).ok(),
        _ => None,
    };
    let most = fixed(count.max.as_ref()?)?;
    let least = fixed(&count.min)?;
    if preds.is_empty() && least == most {
        let number = count_word(most)?;
        let mut out = vec![format!("{number} of them")];
        if most == 1 {
            out.push("one of those cards".to_owned());
            out.push("one".to_owned());
        }
        return Some((out, false));
    }
    if least == 0 && most == 1 && !preds.is_empty() {
        let kind = phrase_text(&Selector(preds), Form::Subject)?;
        let article = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
            "an"
        } else {
            "a"
        };
        return Some((vec![format!("{article} {kind} card from among them")], true));
    }
    None
}

/// Where the rest of the cards looked at go: "on the bottom of that library in a random order", "into their graveyard".
fn rest_places(to: &Destination, who: &Ref) -> Vec<String> {
    match to {
        Destination::Library {
            place: Place::Bottom,
            order,
        } => {
            let orders: &[&str] = match order {
                Some(Order::Random) => &[" in a random order"],
                Some(Order::Chosen) | None => &[" in any order", ""],
            };
            library_again(who)
                .iter()
                .flat_map(|library| {
                    orders
                        .iter()
                        .map(move |order| format!("on the bottom of {library}{order}"))
                })
                .collect()
        }
        Destination::Graveyard => match who {
            Ref::You => vec!["into your graveyard".to_owned()],
            Ref::Target(0) | Ref::Triggering | Ref::TriggeringPlayer => {
                vec![
                    "into their graveyard".to_owned(),
                    "into that player's graveyard".to_owned(),
                ]
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// "look at the top four cards of target opponent's library, exile one of them face down, then put the rest on the
/// bottom of that library in a random order": a look, the cards chosen and exiled, and the rest put away; and whether
/// the exile is face down.
fn look_choose_texts(run: &[Effect], targets: &[TargetSpec]) -> (Vec<String>, bool) {
    let [
        Effect::LookAtTop {
            who,
            count: looked_count,
            bind: looked,
            ..
        },
        Effect::Choose {
            who: Ref::You,
            from,
            count,
            bind: chosen,
            rest_as,
            differ: None,
        },
        exile,
        Effect::Move {
            what: rest,
            to,
            bind: None,
        },
    ] = run
    else {
        return (Vec::new(), false);
    };
    let face = match exile {
        Effect::Exile {
            what: Ref::Bound(name),
            duration: None,
            ..
        } if name == chosen => "",
        Effect::ExileHidden {
            what: Ref::Bound(name),
            held: true,
            sealed: false,
            ..
        } if name == chosen => " face down",
        _ => return (Vec::new(), false),
    };
    let rest_named = names_looked(rest, looked)
        || rest_as
            .as_ref()
            .is_some_and(|name| *rest == Ref::Bound(name.clone()));
    let Some(top) = top_text(looked_count) else {
        return (Vec::new(), false);
    };
    let Some((chosen_words, may)) = chosen_words(from, count, looked) else {
        return (Vec::new(), false);
    };
    if !rest_named || !one_player(who) {
        return (Vec::new(), false);
    }
    let places = rest_places(to, who);
    let two = *looked_count == Amount::Fixed(2) && count.is_one();
    let mut out = Vec::new();
    for (library, _) in libraries(who, targets) {
        let look = format!("look at {top} of {library}");
        for words in &chosen_words {
            for place in &places {
                if may {
                    out.push(format!(
                        "{look}. You may exile {words}{face}. Put the rest {place}"
                    ));
                    continue;
                }
                out.push(format!(
                    "{look}, exile {words}{face}, then put the rest {place}"
                ));
                out.push(format!(
                    "{look}. {} and put the rest {place}",
                    capitalize(&format!("exile {words}{face}"))
                ));
                if two {
                    out.push(format!(
                        "{look}. Exile {words}{face} and put the other {place}"
                    ));
                }
            }
        }
    }
    (out, !face.is_empty())
}

/// "exile the top three cards of your library": a look at the top cards of a library and the exile of all of them face up,
/// which is the same exile.
fn look_all_exiled_texts(look: &Effect, exile: &Effect, targets: &[TargetSpec]) -> Vec<String> {
    match (look, exile) {
        (
            Effect::LookAtTop {
                who, count, bind, ..
            },
            Effect::Exile {
                what,
                duration: None,
                ..
            },
        ) if names_looked(what, bind) => top_texts(who, count, "", targets),
        _ => Vec::new(),
    }
}

/// "exile all cards from your hand, then draw that many cards": a hand exiled and as many cards drawn again.
fn hand_redrawn_texts(exile: &Effect, draw: &Effect) -> Vec<String> {
    let (
        Effect::Exile {
            what: Ref::Each(Selector(preds)),
            bind: Some(bind),
            duration: None,
            ..
        },
        Effect::Draw {
            who,
            count: Amount::Bound(drawn),
            bind: None,
        },
    ) = (exile, draw)
    else {
        return Vec::new();
    };
    if *drawn != format!("{bind}~moved") || preds.len() != 2 {
        return Vec::new();
    }
    let owner = preds.iter().find_map(|pred| match pred {
        Pred::OwnedBy(owner) => Some(owner),
        _ => None,
    });
    if owner != Some(who) || !preds.contains(&Pred::In(ZoneKind::Hand)) {
        return Vec::new();
    }
    let (hand, draw_words): (&str, &str) = match who {
        Ref::You => ("your hand", "draw"),
        Ref::Triggering | Ref::TriggeringPlayer | Ref::Defending => {
            ("that player's hand", "they draw")
        }
        _ => return Vec::new(),
    };
    ["all cards", "all the cards"]
        .iter()
        .map(|cards| format!("exile {cards} from {hand}, then {draw_words} that many cards"))
        .collect()
}

/// "Choose one of them.", "then choose a card exiled this way": one card chosen from the cards a step exiled.
fn choose_texts(step: &Effect, exiled: &str) -> Vec<String> {
    let Effect::Choose {
        who: Ref::You,
        from: Ref::Each(Selector(preds)),
        count,
        rest_as: None,
        differ: None,
        ..
    } = step
    else {
        return Vec::new();
    };
    let named = Pred::Is(Ref::Bound(exiled.to_owned()));
    if !count.is_one() || !preds.contains(&named) || !preds.contains(&Pred::In(ZoneKind::Exile)) {
        return Vec::new();
    }
    let rest: Vec<Pred> = preds
        .iter()
        .filter(|pred| **pred != named && **pred != Pred::In(ZoneKind::Exile))
        .cloned()
        .collect();
    if rest.is_empty() {
        return vec![
            "choose one of them".to_owned(),
            "choose one of those cards".to_owned(),
            "choose one".to_owned(),
            "choose a card exiled this way".to_owned(),
        ];
    }
    phrase_text(&Selector(rest), Form::Subject)
        .map(|kind| format!("choose a {kind} card exiled this way"))
        .into_iter()
        .collect()
}

/// The name a step binds the cards it exiles.
fn exiled_name(step: &Effect) -> Option<&str> {
    match step {
        Effect::ExileTop { bind, .. } => Some(bind),
        Effect::Exile { bind, .. } | Effect::ExileHidden { bind, .. } => bind.as_deref(),
        _ => None,
    }
}

/// The runs at the end of the steps before a permission that these sentences say.
pub(super) fn exile_runs(before: &[Effect], targets: &[TargetSpec]) -> Vec<Run> {
    let mut runs = Vec::new();
    let len = before.len();
    let mut push = |start: usize, texts: Vec<String>, looks: bool| {
        if !texts.is_empty() {
            runs.push(Run {
                start,
                texts,
                looks,
            });
        }
    };
    if let Some(step) = before.last() {
        push(len - 1, exile_top_texts(step, targets), false);
    }
    if let [.., first, second] = before {
        push(
            len - 2,
            look_exile_texts(first, second, targets, false),
            false,
        );
        push(
            len - 2,
            look_exile_texts(first, second, targets, true),
            true,
        );
        push(len - 2, hand_redrawn_texts(first, second), false);
        push(
            len - 2,
            look_all_exiled_texts(first, second, targets),
            false,
        );
        // An exile and the one card chosen from it: "Exile the top two cards of your library. Choose one of them."
        if let Some(exiled) = exiled_name(first) {
            let chosen = choose_texts(second, exiled);
            let exiles = exile_top_texts(first, targets);
            let mut texts = Vec::new();
            for exiling in &exiles {
                for choice in &chosen {
                    texts.push(format!("{exiling}. {}", capitalize(choice)));
                    texts.push(format!("{exiling}, then {choice}"));
                }
            }
            push(len - 2, texts, false);
        }
    }
    if len >= 4 {
        let (texts, hidden) = look_choose_texts(&before[len - 4..], targets);
        if hidden {
            push(len - 4, texts.clone(), true);
        }
        push(len - 4, texts, false);
    }
    runs
}
