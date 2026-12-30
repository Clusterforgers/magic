//! "An artifact, a creature, an enchantment, a land, and a planeswalker": one question over several types. Each permanent
//! chosen stands for a type of its own, and its player names as many as they can: with an artifact creature and another
//! creature they give up both (CR 608.2d, 101.3).

use mtg_core::card::CardType;

use crate::characteristics::characteristics;
use crate::choose::Selection;
use crate::choose::kinds::most_together;
use crate::resolve::Cx;

/// Gives each of the `selections` its rule: what every candidate can stand for among `types`, how many are taken and the
/// question in the words of the card.
pub(super) fn rule(cx: &Cx<'_>, types: &[CardType], selections: &mut [Selection]) {
    for selection in selections {
        let mut kinds = Vec::with_capacity(selection.from.len());
        selection.from.retain(|id| {
            let Some(values) = characteristics(cx.state(), *id) else {
                return false;
            };
            let bits = (types.iter().enumerate().take(32))
                .filter(|(_, one)| values.types.contains(**one))
                .fold(0_u32, |bits, (at, _)| bits | 1 << at);
            if bits != 0 {
                kinds.push(bits);
            }
            bits != 0
        });
        let most = most_together(&kinds).len();
        selection.min = most;
        selection.max = most;
        selection.kinds = kinds;
        selection.text = words(types);
    }
}

/// "Choose an artifact, a creature and a land."
fn words(types: &[CardType]) -> String {
    let named: Vec<String> = types
        .iter()
        .map(|one| {
            let name = format!("{one:?}").to_lowercase();
            let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            format!("{article} {name}")
        })
        .collect();
    match named.as_slice() {
        [] => String::new(),
        [one] => format!("Choose {one}."),
        [first @ .., last] => format!("Choose {} and {last}.", first.join(", ")),
    }
}
