//! What a payment can reach with sources that ask for something themselves: the most of each kind and the taps of the
//! largest payment. The solver is asked for the most the sources could make before it is asked for less, and what it said
//! is kept by what it was asked, so a seat whose sources stay as they are is not counted again after each move.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::collections::vec_deque::VecDeque;

use mtg_core::ids::ObjectId;
use mtg_core::mana::{ManaSymbol, ManaType};

use super::{cost_of, needs_no_payment, sum_of};
use crate::mana::{ManaOption, ManaPool, ManaSource, auto_payment, can_afford};
use crate::spend::Spend;

/// The most mana the solver is asked for beyond what the sources without a price make.
const MOST_ASKED: u32 = 64;

/// How many answers a thread keeps: the seats of a few tables.
const KEPT: usize = 32;

/// What the solver is asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Asked {
    /// The options open to the player.
    pub(super) open: Vec<ManaOption>,
    /// Their floating mana.
    pub(super) pool: ManaPool,
    /// Their life.
    pub(super) life: i32,
    /// What the pool and the sources without a price make.
    pub(super) least: u32,
}

/// What a payment can reach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Reach {
    /// The most of each kind.
    pub(super) kinds: [u32; 6],
    /// The sources of the largest payment; none when the sources without a price make as much.
    pub(super) taps: Option<Vec<ManaSource>>,
}

thread_local! {
    static ANSWERS: RefCell<VecDeque<(Asked, Reach)>> = const { RefCell::new(VecDeque::new()) };
    /// How often the solver was asked on this thread, for the tests.
    #[cfg(test)]
    static SOLVED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// What `asked` can reach when it pays for anything.
pub(super) fn reach(asked: Asked) -> Reach {
    let kept = ANSWERS.with_borrow_mut(|answers| {
        let at = answers.iter().position(|(before, _)| *before == asked)?;
        let found = answers.remove(at)?;
        let answer = found.1.clone();
        answers.push_front(found);
        Some(answer)
    });
    if let Some(kept) = kept {
        debug_assert_eq!(kept, worked_out(&asked, most), "kept for {asked:?}");
        return kept;
    }
    let answer = worked_out(&asked, most);
    debug_assert_eq!(answer, worked_out(&asked, upwards), "{asked:?}");
    ANSWERS.with_borrow_mut(|answers| {
        answers.truncate(KEPT - 1);
        answers.push_front((asked, answer.clone()));
    });
    answer
}

/// Looks for the largest cost of a kind (generic when none).
type Search = fn(Option<ManaType>, &Asked, &Spend) -> u32;

fn worked_out(asked: &Asked, search: Search) -> Reach {
    let spend = Spend::other();
    let mut total = search(None, asked, &spend);
    let mut taps = None;
    while total > asked.least && taps.is_none() {
        let cost = cost_of(None, total);
        taps = auto_payment(&cost, &asked.pool, &asked.open, asked.life, &spend)
            .map(|payment| payment.taps);
        total -= 1;
    }
    Reach {
        kinds: ManaType::ALL.map(|kind| search(Some(kind), asked, &spend)),
        taps,
    }
}

fn pays(kind: Option<ManaType>, n: u32, asked: &Asked, spend: &Spend) -> bool {
    #[cfg(test)]
    SOLVED.with(|count| count.set(count.get() + 1));
    can_afford(
        &cost_of(kind, n),
        &asked.pool,
        &asked.open,
        asked.life,
        spend,
    )
}

/// What the sources without a price make of `kind` with the pool; none when nothing makes it.
fn made_freely(kind: Option<ManaType>, asked: &Asked) -> Option<u32> {
    let floating = kind.map_or_else(|| asked.pool.total(), |kind| asked.pool.get(kind));
    let free: Vec<ManaOption> = (asked.open.iter())
        .filter(|one| needs_no_payment(one))
        .cloned()
        .collect();
    let least = floating.saturating_add(sum_of(kind, &free));
    (kind.is_none() || least > 0 || sum_of(kind, &asked.open) > 0).then_some(least)
}

/// The largest cost of `kind` the solver can pay, looked for upwards from what the sources without a price make.
fn upwards(kind: Option<ManaType>, asked: &Asked, spend: &Spend) -> u32 {
    let Some(least) = made_freely(kind, asked) else {
        return 0;
    };
    (least..least.saturating_add(MOST_ASKED))
        .find(|n| !pays(kind, n + 1, asked, spend))
        .unwrap_or(least)
}

/// [`upwards`], with the most the sources could make asked first: where they reach it, nothing between is asked, and
/// where they do not, nothing past it.
fn most(kind: Option<ManaType>, asked: &Asked, spend: &Spend) -> u32 {
    let Some(least) = made_freely(kind, asked) else {
        return 0;
    };
    let bound = bound(kind, asked).filter(|bound| *bound < least.saturating_add(MOST_ASKED));
    let Some(bound) = bound else {
        return upwards(kind, asked, spend);
    };
    if bound <= least || pays(kind, bound, asked, spend) {
        return bound.max(least);
    }
    (least..bound)
        .find(|n| n + 1 == bound || !pays(kind, n + 1, asked, spend))
        .unwrap_or(least)
}

/// What no payment of `kind` can pass: the pool and the best use of each source, its own price taken off, and no more than
/// the mana of that kind; none where a source may be used again or mana is kept for some things.
fn bound(kind: Option<ManaType>, asked: &Asked) -> Option<u32> {
    let open_ended = |one: &ManaOption| one.repeat || !one.r120_restricted.is_empty();
    if asked.open.iter().any(open_ended) || !asked.pool.restricted().is_empty() {
        return None;
    }
    let mut best: BTreeMap<ObjectId, u32> = BTreeMap::new();
    for option in &asked.open {
        // A symbol that life or another amount of mana can pay takes nothing off for certain.
        let plain = |symbol: &ManaSymbol| {
            matches!(
                symbol,
                ManaSymbol::Generic(_) | ManaSymbol::Colored(_) | ManaSymbol::Colorless
            )
        };
        let price = if option.cost.symbols().iter().all(plain) {
            option.cost.mana_value()
        } else {
            0
        };
        let kept = best.entry(option.source.object).or_default();
        *kept = (*kept).max(option.amount().saturating_sub(price));
    }
    let made = best
        .values()
        .fold(0u32, |sum, one| sum.saturating_add(*one));
    let any = asked.pool.total().saturating_add(made);
    // What pays for so much of one kind pays for as much of any.
    let of_kind =
        kind.map(|kind| (asked.pool.get(kind)).saturating_add(sum_of(Some(kind), &asked.open)));
    Some(of_kind.map_or(any, |of_kind| any.min(of_kind)))
}

#[cfg(test)]
mod tests {
    //! Goal: what a payment reaches with sources that ask for mana, a permanent or nothing, some usable again, beside a floating pool, is the same whether the most is asked first or each amount in turn, and the same question is not asked of the solver twice.
    use mtg_core::mana::{ManaCost, ManaSymbol};
    use proptest::prelude::*;

    use super::*;
    use crate::mana::Take;

    /// One source: its kind of ability, the mana it makes, and the source it takes when it takes one.
    type Made = (u8, usize, usize, usize);

    fn sources(made: &[Made]) -> Vec<ManaOption> {
        let mut open = Vec::new();
        for (at, (ability, first, second, takes)) in made.iter().enumerate() {
            let source = |ability| ManaSource {
                object: ObjectId(u64::try_from(at).unwrap() + 1),
                ability,
            };
            let kinds = [ManaType::ALL[*first], ManaType::ALL[*second]];
            let with = |ability, kind, count, price: Option<ManaSymbol>| {
                let mut option = ManaOption::new(source(ability), kind);
                option.count = count;
                option.cost = ManaCost::from_symbols(price);
                option
            };
            let one = Some(ManaSymbol::Generic(1));
            match ability {
                // A land of two kinds, a Treasure, a rock of two mana.
                0 | 1 => open.extend([with(0, kinds[0], 1, None), with(1, kinds[1], 1, None)]),
                2 => open.push(with(0, kinds[0], 2, None)),
                // "{1}, {T}: Add two mana", in two ways, and a filter that also taps for one.
                3 => open.extend([with(0, kinds[0], 2, one), with(1, kinds[1], 2, one)]),
                4 => open.extend([with(0, kinds[0], 1, None), with(1, kinds[1], 2, one)]),
                5 => open.push(with(
                    0,
                    kinds[0],
                    1,
                    Some(ManaSymbol::Phyrexian(mtg_core::color::Color::White)),
                )),
                // It takes another permanent, once or as often as there is one.
                _ => {
                    let mut option = with(0, kinds[0], 1, None);
                    let from = [*takes % made.len(), (*takes + 1) % made.len()];
                    let from = from.map(|at| ObjectId(u64::try_from(at).unwrap() + 1));
                    option.takes = vec![Take {
                        sacrifice: true,
                        exile: false,
                        r120_untap: false,
                        count: 1,
                        from: from.to_vec(),
                    }];
                    option.repeat = *ability == 7;
                    open.push(option);
                }
            }
        }
        open
    }

    fn asked(made: &[Made], floating: &[usize], life: i32) -> Asked {
        let mut pool = ManaPool::default();
        for kind in floating {
            pool.add(ManaType::ALL[*kind]);
        }
        let open = sources(made);
        let free: Vec<ManaOption> = open
            .iter()
            .filter(|o| needs_no_payment(o))
            .cloned()
            .collect();
        let least = pool.total() + sum_of(None, &free);
        Asked {
            open,
            pool,
            life,
            least,
        }
    }

    proptest! {
        #[test]
        fn asking_for_the_most_first_finds_what_asking_upwards_does(
            made in proptest::collection::vec((0u8..8, 0usize..6, 0usize..6, 0usize..8), 0..8),
            floating in proptest::collection::vec(0usize..6, 0..3),
            life in 1i32..5,
        ) {
            let asked = asked(&made, &floating, life);
            let one_by_one = worked_out(&asked, upwards);
            prop_assert_eq!(&worked_out(&asked, most), &one_by_one);
            prop_assert_eq!(&reach(asked.clone()), &one_by_one);
            prop_assert_eq!(&reach(asked), &one_by_one);
        }
    }

    #[test]
    fn a_hoard_asks_the_solver_a_few_times_and_not_again() {
        let mut made = vec![(1, 0, 1, 0); 12];
        made.extend([(3, 0, 1, 0); 3]);
        let hoard = asked(&made, &[], 20);
        let count = |search: Search| {
            SOLVED.with(|count| count.set(0));
            worked_out(&hoard, search);
            SOLVED.with(std::cell::Cell::get)
        };
        assert_eq!((count(upwards), count(most)), (12, 3));
        reach(hoard.clone());
        SOLVED.with(|count| count.set(0));
        ANSWERS.with_borrow(|answers| assert!(answers.iter().any(|(kept, _)| *kept == hoard)));
    }
}
