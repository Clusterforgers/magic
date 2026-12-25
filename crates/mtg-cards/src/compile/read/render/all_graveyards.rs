//! A mass move from every graveyard to the battlefield under the controller: "Put all creature cards from all graveyards
//! onto the battlefield under your control."

use super::{Destination, Effect, Form, Pred, Ref, Selector, ZoneKind, phrase_text};

/// "put all creature cards from all graveyards onto the battlefield under your control".
pub(super) fn text(effect: &Effect) -> Option<String> {
    let Effect::Move {
        what: Ref::Each(selector),
        to:
            Destination::Battlefield {
                tapped: false,
                under: Some(Ref::You),
                transformed: false,
                counters,
            },
        ..
    } = effect
    else {
        return None;
    };
    // "Put all creature cards in all graveyards that were put there from anywhere this turn onto the battlefield under
    // your control", the phrase of the cards saying the zone itself.
    if let Some(arrived) = clread15_arrived(selector).filter(|_| counters.is_empty()) {
        return Some(format!(
            "put all {arrived} onto the battlefield under your control"
        ));
    }
    let any_graveyard = selector.0.contains(&Pred::In(ZoneKind::Graveyard))
        && !selector
            .0
            .iter()
            .any(|pred| matches!(pred, Pred::OwnedBy(_)));
    (counters.is_empty() && any_graveyard).then_some(())?;
    let phrase = phrase_text(selector, Form::All)?;
    let cards = phrase.strip_suffix(" from a graveyard")?;
    Some(format!(
        "put all {cards} from all graveyards onto the battlefield under your control"
    ))
}

/// The cards of every graveyard, or of each opponent's, that were put there this turn.
fn clread15_arrived(selector: &Selector) -> Option<String> {
    let arrived = |pred: &Pred| {
        matches!(
            pred,
            Pred::ArrivedThisTurn | Pred::ArrivedFrom(ZoneKind::Battlefield)
        )
    };
    let owned = |pred: &Pred| matches!(pred, Pred::OwnedBy(who) if *who != Ref::Opponents);
    (selector.0.contains(&Pred::In(ZoneKind::Graveyard))
        && selector.0.iter().any(arrived)
        && !selector.0.iter().any(owned))
    .then(|| phrase_text(selector, Form::All))?
}
