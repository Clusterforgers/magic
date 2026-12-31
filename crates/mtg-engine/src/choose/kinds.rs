//! Cards chosen for one of each of several kinds ("sacrifices an artifact, a creature and a land"): every card chosen
//! stands for a kind of its own, and as many are chosen as can be, so that no kind is left out that a card could stand
//! for (CR 608.2d, 101.3).

/// Which of `cards`, given by the kinds each can stand for as the bits of a number, stand together for the most kinds,
/// the first cards before later ones.
pub(crate) fn most_together(cards: &[u32]) -> Vec<usize> {
    // The card that stands for each kind.
    let mut held: [Option<usize>; 32] = [None; 32];
    (0..cards.len())
        .filter(|card| place(cards, *card, &mut held, &mut 0))
        .collect()
}

/// Whether each of `cards` can stand for a kind no other one stands for.
pub(crate) fn stand_together(cards: &[u32]) -> bool {
    most_together(cards).len() == cards.len()
}

/// Finds `card` a kind, moving the cards that hold one to another kind where that makes room.
fn place(cards: &[u32], card: usize, held: &mut [Option<usize>; 32], tried: &mut u32) -> bool {
    for kind in 0..32 {
        let bit = 1_u32 << kind;
        if cards[card] & bit == 0 || *tried & bit != 0 {
            continue;
        }
        *tried |= bit;
        let free = match held[kind] {
            None => true,
            Some(other) => place(cards, other, held, tried),
        };
        if free {
            held[kind] = Some(card);
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    //! Goal: cards stand together exactly when each can have a kind of its own, and the most that do are found, as trying every set of them finds.
    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::none(&[], &[])]
    #[case::one_of_each(&[0b001, 0b010, 0b100], &[0, 1, 2])]
    #[case::two_of_a_kind(&[0b001, 0b001], &[0])]
    #[case::the_first_makes_room(&[0b011, 0b001], &[0, 1])]
    #[case::two_for_two_kinds_and_a_third(&[0b011, 0b011, 0b001], &[0, 1])]
    #[case::a_chain(&[0b011, 0b110, 0b001], &[0, 1, 2])]
    #[case::of_no_kind(&[0, 0b1], &[1])]
    fn the_most_that_stand_together(#[case] cards: &[u32], #[case] expected: &[usize]) {
        assert_eq!(most_together(cards), expected);
    }

    proptest! {
        #[test]
        fn no_set_is_greater(cards in proptest::collection::vec(0_u32..32, 0..7)) {
            // Each kind goes to one card or to none, in every way.
            let mut best = 0;
            let ways = (cards.len() + 1).pow(5);
            for way in 0..ways {
                let mut left = way;
                let mut taken = vec![false; cards.len()];
                for kind in 0..5 {
                    let at = left % (cards.len() + 1);
                    left /= cards.len() + 1;
                    if at < cards.len() && cards[at] & (1 << kind) != 0 {
                        taken[at] = true;
                    }
                }
                best = best.max(taken.iter().filter(|taken| **taken).count());
            }
            let found = most_together(&cards);
            prop_assert_eq!(found.len(), best);
            let kept: Vec<u32> = found.iter().map(|at| cards[*at]).collect();
            prop_assert!(stand_together(&kept));
        }
    }
}
