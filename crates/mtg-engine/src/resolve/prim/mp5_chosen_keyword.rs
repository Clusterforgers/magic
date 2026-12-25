//! A keyword or a restriction whose quality a resolution chose ("creatures you control gain protection from the color of your choice",
//! "gains landwalk of the chosen type"): the value is written in as the effect begins, since the keyword is read after the
//! resolution that chose it is over (CR 611.2c).

use mtg_cards::keyword::Keyword;
use mtg_cards::refs::{Pred, Ref, Selector};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::resolve::{ResolveError, Scope};

/// The keyword with each value the resolution chose (`Pred::ChosenAs`) written into its quality as what was chosen; a
/// keyword that names none, as it is.
pub(super) fn written(scope: &Scope<'_>, keyword: Keyword) -> Keyword {
    if quality(&keyword).is_some_and(names_chosen) {
        fixed(scope, keyword)
    } else {
        keyword
    }
}

/// The selector of a restriction with the chosen values written in ("it can't be blocked by creatures of that color this
/// turn"), like [`written`].
pub(super) fn written_in(scope: &Scope<'_>, selector: Selector) -> Selector {
    if names_chosen(&selector) {
        fixed(scope, selector)
    } else {
        selector
    }
}

/// The words with the chosen values written in; as they are when one was not chosen.
fn fixed<T: Serialize + DeserializeOwned>(scope: &Scope<'_>, words: T) -> T {
    let Ok(mut value) = serde_json::to_value(&words) else {
        return words;
    };
    if !super::rule::fix(scope, &mut value) {
        return words;
    }
    serde_json::from_value(value).unwrap_or(words)
}

/// The keyword a resolution gives with what only this resolution knows written into its quality: "protection from each of
/// that permanent's colors" is from the colors it has as the effect begins or last had (CR 611.2c, 608.2h), and
/// "protection from that player" from that seat. What a static ability names stays live, so it does not come here.
pub(super) fn clread22_begun(scope: &Scope<'_>, keyword: Keyword) -> Result<Keyword, ResolveError> {
    let fix = |quality: Selector| -> Result<Selector, ResolveError> {
        let preds: Result<_, _> = quality
            .0
            .into_iter()
            .map(|pred| clread22_begun_pred(scope, pred))
            .collect();
        preds.map(Selector)
    };
    Ok(match keyword {
        Keyword::Protection(quality) => Keyword::Protection(fix(quality)?),
        Keyword::ProtectionSparing { from, spares } => Keyword::ProtectionSparing {
            from: fix(from)?,
            spares,
        },
        Keyword::HexproofFrom(quality) => Keyword::HexproofFrom(fix(quality)?),
        other => other,
    })
}

/// One predicate of the quality, fixed as [`clread22_begun`] says; colors of nothing colored are no colors.
fn clread22_begun_pred(scope: &Scope<'_>, pred: Pred) -> Result<Pred, ResolveError> {
    Ok(match pred {
        Pred::SharesColor(named) => Pred::AnyOf(
            scope
                .clread22_colors_of(&named)?
                .into_iter()
                .map(Pred::Color)
                .collect(),
        ),
        Pred::ControlledBy(ref who @ (Ref::Target(_) | Ref::Bound(_) | Ref::TriggeringPlayer)) => {
            match scope.players(who).as_deref() {
                Ok([player]) => super::continuous::r110_seat_of(*player)
                    .map_or(pred, |seat| Pred::ControlledBy(Ref::R110Seat(seat))),
                _ => pred,
            }
        }
        other => other,
    })
}

/// What the keyword is against or counts, for the keywords that take a quality.
const fn quality(keyword: &Keyword) -> Option<&Selector> {
    match keyword {
        Keyword::Protection(quality)
        | Keyword::ProtectionSparing { from: quality, .. }
        | Keyword::HexproofFrom(quality)
        | Keyword::Landwalk(quality)
        | Keyword::Affinity(quality) => Some(quality),
        _ => None,
    }
}

/// Whether the selector names a value a resolution chose, itself or inside "or" and "not".
fn names_chosen(selector: &Selector) -> bool {
    selector.0.iter().any(names)
}

fn names(pred: &Pred) -> bool {
    match pred {
        Pred::ChosenAs(_) => true,
        Pred::AnyOf(any) => any.iter().any(names),
        Pred::Not(inner) => names(inner),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a keyword whose quality names a value a resolution chose is found, alone and inside "or" and "not".
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::protection(r#"{"Protection":[{"ChosenAs":"chosen"}]}"#, true)]
    #[case::hexproof(r#"{"HexproofFrom":[{"ChosenAs":"chosen"}]}"#, true)]
    #[case::landwalk(r#"{"Landwalk":[{"Supertype":"Snow"},{"ChosenAs":"chosen"}]}"#, true)]
    #[case::either(
        r#"{"Protection":[{"AnyOf":[{"Color":"Red"},{"ChosenAs":"chosen"}]}]}"#,
        true
    )]
    #[case::not(r#"{"Protection":[{"Not":{"ChosenAs":"chosen"}}]}"#, true)]
    #[case::a_fixed_color(r#"{"Protection":[{"Color":"Red"}]}"#, false)]
    #[case::no_quality(r#""Flying""#, false)]
    fn a_chosen_quality_is_found(#[case] keyword: &str, #[case] chosen: bool) {
        let keyword: Keyword = serde_json::from_str(keyword).unwrap();
        assert_eq!(quality(&keyword).is_some_and(names_chosen), chosen);
    }
}
