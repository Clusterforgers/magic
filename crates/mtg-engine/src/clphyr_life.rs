//! What a cost takes more when 2 life pays a Phyrexian symbol (CR 601.2b, 601.2f): life is announced for the symbol before
//! the total is worked out, so a limit on the total ("can't reduce the mana in that cost to less than one mana", "costs
//! three mana to cast") counts only the mana left. The payment carries the generic mana that adds for each number of
//! symbols (`Spend::clphyr_more`).

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaSymbol, PHYREXIAN_LIFE, Resolution};

use crate::state::GameState;

/// The generic mana a payment adds for each number of symbols paid with life, 0 symbols first; empty when it never adds
/// any. `before` is the cost no modifier has changed, with `own` Phyrexian symbols that no rule gave it, and `total` makes
/// the total of one.
pub(crate) fn more(before: &ManaCost, own: u32, total: impl Fn(ManaCost) -> ManaCost) -> Vec<u32> {
    if own == 0 {
        return Vec::new();
    }
    let whole = total(before.clone());
    let own = own.min(whole.life_symbols());
    let extra = |by_life: u32| {
        let left = whole.mana_value().saturating_sub(by_life);
        total(without(before, by_life))
            .mana_value()
            .saturating_sub(left)
    };
    let extras: Vec<u32> = (1..=own).map(extra).collect();
    if extras.iter().all(|extra| *extra == 0) {
        return Vec::new();
    }
    std::iter::once(0).chain(extras).collect()
}

/// How many symbols of `cost`, which `player` may pay for the spell `spell`, are paid with life before the total is known. The
/// rules that let life pay any symbol of a color do so after it: a way of casting carries those the rules gave it too (`ways.rs`).
pub(crate) fn own(state: &GameState, player: PlayerId, spell: ObjectId, cost: &ManaCost) -> u32 {
    let symbols = cost.life_symbols();
    if symbols == 0 || !crate::rules::life_for_symbols(state, player) {
        return symbols;
    }
    // The life a Defiler asks is an additional cost announced with the others, so its symbol is paid before the total too.
    let announced = state
        .object(spell)
        .and_then(|object| object.card().mana_cost.clone())
        .map(|printed| crate::rules::r284_life_for_one(state, player, Some(spell), printed))
        .map_or(0, |cost| cost.life_symbols());
    symbols.min(announced)
}

/// `more` for the cost `asked`, in which a rule may let life pay symbols the cost had without one ("for each {B} in a cost,
/// you may pay 2 life"): those are paid so after the total and add nothing, so they count first.
pub(crate) fn asked_as(more: Vec<u32>, asked: &ManaCost) -> Vec<u32> {
    if more.is_empty() {
        return more;
    }
    let symbols = usize::try_from(asked.life_symbols()).unwrap_or(0);
    let given = (symbols + 1).saturating_sub(more.len());
    std::iter::repeat_n(0, given).chain(more).collect()
}

/// `cost` without `count` of the symbols life pays.
fn without(cost: &ManaCost, count: u32) -> ManaCost {
    let mut left = count;
    ManaCost::from_symbols(cost.symbols().iter().copied().filter(|symbol| {
        let gone = left > 0 && symbol.can_pay_life();
        left -= u32::from(gone);
        !gone
    }))
}

/// `ways` to pay a cost, each that pays life with the generic mana `more` adds for it.
pub(crate) fn raised(ways: Vec<Resolution>, more: &[u32]) -> Vec<Resolution> {
    if more.is_empty() {
        return ways;
    }
    let adds = |life: u32| {
        let symbols = usize::try_from(life / PHYREXIAN_LIFE).unwrap_or(usize::MAX);
        more.get(symbols).or(more.last()).copied().unwrap_or(0)
    };
    ways.into_iter()
        .map(|way| Resolution {
            life: way.life,
            cost: match adds(way.life) {
                0 => way.cost,
                extra => way.cost.with(ManaSymbol::Generic(extra)),
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    //! Goal: the mana a payment adds for each symbol paid with life brings the mana left up to the limit of the modifiers
    //! and no further, nothing is added without a limit or without such a symbol, and a symbol a rule lets life pay after
    //! the total adds nothing.
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::announce::{c11a_reduced, floored};
    use rstest::rstest;

    fn cost(text: &str) -> ManaCost {
        ManaCost::parse(text).unwrap()
    }

    /// `less` off the cost, no lower than `least`, and no total under `total`.
    fn change(mana: &ManaCost, less: &str, least: u32, total: u32) -> ManaCost {
        let cut = floored(mana, c11a_reduced(mana, &cost(less)), least);
        let short = total.saturating_sub(cut.mana_value());
        cut.with(ManaSymbol::Generic(short))
    }

    #[rstest]
    // Training Grounds: two generic mana and the symbol, two less, at least one.
    #[case::hex_parasite("{2}{B/P}", "{2}", 1, 0, &[0, 1])]
    #[case::one_generic_is_left("{3}{B/P}", "{2}", 1, 0, &[])]
    #[case::nothing_but_the_symbol("{B/P}", "{2}", 1, 0, &[])]
    #[case::no_limit("{2}{B/P}", "{2}", 0, 0, &[])]
    // Trinisphere.
    #[case::dismember("{1}{B/P}{B/P}", "{0}", 0, 3, &[0, 1, 2])]
    #[case::gut_shot("{R/P}", "{0}", 0, 3, &[0, 1])]
    #[case::dear_enough("{4}{R/P}", "{0}", 0, 3, &[])]
    #[case::one_symbol_is_over("{2}{B/P}{B/P}", "{0}", 0, 3, &[0, 0, 1])]
    #[case::no_symbol("{1}{B}", "{0}", 0, 3, &[])]
    fn the_limit_counts_the_mana_left(
        #[case] before: &str,
        #[case] less: &str,
        #[case] least: u32,
        #[case] total: u32,
        #[case] wanted: &[u32],
    ) {
        let before = cost(before);
        let total = |mana| change(&mana, less, least, total);
        assert_eq!(more(&before, before.life_symbols(), total), wanted);
    }

    #[test]
    fn a_symbol_given_after_the_total_adds_nothing() {
        // K'rrik turns the {B} of {1}{B}{B/P} into one more symbol that life pays, after the total is known.
        let own = more(&cost("{1}{B}{B/P}"), 1, |mana| change(&mana, "{0}", 0, 3));
        assert_eq!(asked_as(own.clone(), &cost("{1}{B/P}{B/P}")), [0, 0, 1]);
        assert_eq!(asked_as(own, &cost("{1}{B}{B/P}")), [0, 1]);
        assert_eq!(asked_as(Vec::new(), &cost("{B/P}")), [0_u32; 0]);
        // A way of casting may carry the symbol K'rrik gave it already.
        let given = more(&cost("{1}{B/P}{B/P}"), 1, |mana| change(&mana, "{0}", 0, 3));
        assert_eq!(asked_as(given, &cost("{1}{B/P}{B/P}")), [0, 0, 1]);
        assert_eq!(
            more(&cost("{B/P}"), 0, |mana| change(&mana, "{0}", 0, 3)),
            [0_u32; 0]
        );
    }

    #[test]
    fn a_way_without_life_stays_as_it_is() {
        let ways: Vec<(String, u32)> = raised(cost("{1}{B/P}{B/P}").resolutions(), &[0, 1, 2])
            .into_iter()
            .map(|way| (way.cost.to_string(), way.life))
            .collect();
        let wanted = [("{1}{B}{B}", 0), ("{2}{B}", 2), ("{3}", 4)];
        assert_eq!(ways, wanted.map(|(cost, life)| (cost.to_owned(), life)));
    }
}
