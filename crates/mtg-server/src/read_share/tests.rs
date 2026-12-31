//! Goal: a share is the most played open cards, ten less what the reader did this week; two readers never hold one card while the cards go round; a verdict or a pass of one reader moves nobody else's cards but the one left over; a card confirmed by another is replaced; among cards of one rank the reader's own deck goes first; and the share hangs on nothing but what is stored.
use proptest::prelude::*;
use rstest::rstest;

use super::*;

fn week() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 28).unwrap()
}

fn user(n: usize) -> Uuid {
    Uuid::from_u128(n as u128 + 1)
}

fn id(n: usize) -> OracleId {
    OracleId(Uuid::from_u128(n as u128 + 1).to_string())
}

/// Cards 0 to `count`, card 0 the most played.
fn ranked(count: usize) -> Vec<Open> {
    (0..count)
        .map(|n| Open {
            id: id(n),
            rank: u32::try_from(n + 1).ok(),
        })
        .collect()
}

/// Readers 0 to `count`, none of whom did anything yet.
fn readers(count: usize) -> Vec<Reader> {
    (0..count)
        .map(|n| Reader {
            user: user(n),
            ..Reader::default()
        })
        .collect()
}

fn shares(open: &[Open], readers: &[Reader]) -> Vec<Vec<OracleId>> {
    readers
        .iter()
        .map(|reader| share_of(week(), reader.user, open, readers))
        .collect()
}

/// Reader `at` judges `card`: nobody has to confirm it any more.
fn judge(open: &mut Vec<Open>, readers: &mut [Reader], at: usize, card: &OracleId) {
    open.retain(|other| other.id != *card);
    readers[at].done += 1;
}

#[rstest]
#[case::enough(40, 0, 10)]
#[case::some_done(40, 3, 7)]
#[case::all_done(40, 10, 0)]
#[case::more_than_a_share_done(40, 25, 0)]
#[case::few_cards_wait(4, 0, 4)]
#[case::nothing_waits(0, 0, 0)]
fn one_reader_gets_the_most_played_cards(
    #[case] cards: usize,
    #[case] done: usize,
    #[case] expected: usize,
) {
    let mut one = readers(1);
    one[0].done = done;
    let wanted: Vec<OracleId> = (0..expected).map(id).collect();
    assert_eq!(shares(&ranked(cards), &one), [wanted]);
}

#[rstest]
// Three cards of one rank and two places left for them.
#[case::a_tie(Some(7), &[], &[0, 1])]
#[case::a_tie_with_a_deck(Some(7), &[2], &[2, 0])]
#[case::no_rank(None, &[1, 2], &[1, 2])]
fn a_card_of_the_readers_decks_goes_before_one_of_equal_rank(
    #[case] rank: Option<u32>,
    #[case] held: &[usize],
    #[case] expected: &[usize],
) {
    let open: Vec<Open> = (0..3).map(|n| Open { id: id(n), rank }).collect();
    let mut one = readers(1);
    one[0].done = SHARE - 2;
    one[0].holds = held.iter().map(|&n| id(n)).collect();
    let wanted: Vec<OracleId> = expected.iter().map(|&n| id(n)).collect();
    assert_eq!(shares(&open, &one), [wanted]);
}

#[test]
fn a_card_of_the_readers_decks_does_not_pass_a_more_played_one() {
    let mut one = readers(1);
    one[0].holds = [id(12)].into();
    assert_eq!(
        shares(&ranked(20), &one),
        [(0..SHARE).map(id).collect::<Vec<_>>()]
    );
}

#[test]
fn an_account_that_is_no_reader_has_no_share() {
    assert_eq!(share_of(week(), user(9), &ranked(20), &readers(2)), []);
}

#[test]
fn a_passed_card_goes_to_another_reader_and_never_comes_back() {
    let open = ranked(3);
    let mut two = readers(2);
    for (at, reader) in two.iter_mut().enumerate() {
        reader.done = if at == 0 { 7 } else { 9 };
    }
    for card in 0..3 {
        two[0].passed = [id(card)].into();
        let [first, second] = &shares(&open, &two)[..] else {
            panic!("two shares")
        };
        assert!(!first.contains(&id(card)));
        assert_eq!(second, &[id(card)]);
    }
}

#[rstest]
#[case("2026-12-28T00:00:00Z", "2026-12-28")]
#[case("2026-12-31T12:00:00Z", "2026-12-28")]
#[case("2027-01-03T23:59:59Z", "2026-12-28")]
#[case("2027-01-04T00:00:00Z", "2027-01-04")]
fn a_week_begins_on_monday(#[case] now: &str, #[case] monday: &str) {
    let now: DateTime<Utc> = now.parse().unwrap();
    assert_eq!(monday_of(now).to_string(), monday);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// While the cards go round, everybody has a whole share and no card is in two; when they do not, a share still
    /// holds as many cards as there are.
    #[test]
    fn shares_are_whole_and_apart(
        cards in 0usize..90,
        done in prop::collection::vec(0usize..12, 1..7),
    ) {
        let open = ranked(cards);
        let mut all = readers(done.len());
        for (reader, done) in all.iter_mut().zip(&done) {
            reader.done = *done;
        }
        let shares = shares(&open, &all);
        let asked: usize = all.iter().map(Reader::quota).sum();
        for (reader, share) in all.iter().zip(&shares) {
            prop_assert_eq!(share.len(), reader.quota().min(cards));
            prop_assert!(share.is_sorted_by_key(|card| Uuid::parse_str(card.as_str()).unwrap()));
        }
        let distinct: HashSet<&OracleId> = shares.iter().flatten().collect();
        if asked <= cards {
            prop_assert_eq!(distinct.len(), asked);
            // Together they hold the most played cards.
            prop_assert_eq!(distinct, open[..asked].iter().map(|card| &card.id).collect());
        }
    }

    /// Reading through one's own share, in any order, brings no new card and moves no card of another.
    #[test]
    fn a_reader_reads_on_undisturbed(count in 1usize..6, picks in prop::collection::vec(0usize..10, SHARE)) {
        let mut open = ranked(70);
        let mut all = readers(count);
        let before = shares(&open, &all);
        let mut left = before[0].clone();
        for pick in picks {
            let card = left.remove(pick % left.len());
            judge(&mut open, &mut all, 0, &card);
            let now = shares(&open, &all);
            prop_assert_eq!(&now[0], &left);
            prop_assert_eq!(&now[1..], &before[1..]);
        }
        prop_assert_eq!(left, vec![]);
    }

    /// A card another player confirms from outside its share leaves, and one card takes its place.
    #[test]
    fn a_confirmed_card_is_replaced(count in 1usize..6, at in 0usize..SHARE) {
        let mut open = ranked(80);
        let mut all = readers(count);
        // Its reader has done a share already, so the verdict changes nobody's quota.
        all.push(Reader { user: user(99), done: SHARE, ..Reader::default() });
        let before = shares(&open, &all);
        let card = before[0][at].clone();
        judge(&mut open, &mut all, count, &card);
        let after = shares(&open, &all);
        prop_assert!(!after[0].contains(&card));
        prop_assert_eq!(after[0].len(), SHARE);
        let kept = after[0].iter().filter(|id| before[0].contains(id)).count();
        prop_assert_eq!(kept, SHARE - 1);
    }

    /// The order the database lists cards and accounts in changes nothing.
    #[test]
    fn a_share_hangs_on_no_order(
        cards in Just(ranked(50)).prop_shuffle(),
        all in Just(readers(4)).prop_shuffle(),
    ) {
        for n in 0..4 {
            prop_assert_eq!(
                share_of(week(), user(n), &cards, &all),
                share_of(week(), user(n), &ranked(50), &readers(4))
            );
        }
    }
}
