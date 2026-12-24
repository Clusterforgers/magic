//! A keyword or a restriction whose quality a resolution chose ("creatures you control gain protection from the color of your choice",
//! "gains landwalk of the chosen type"): the value is written in as the effect begins, since the keyword is read after the
//! resolution that chose it is over (CR 611.2c).

use mtg_cards::keyword::Keyword;
use mtg_cards::refs::{Pred, Selector};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::resolve::Scope;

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
