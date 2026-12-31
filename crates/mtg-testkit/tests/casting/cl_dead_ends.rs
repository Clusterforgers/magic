//! Goal: among targets that depend on each other, exactly the ones after which the later ones can still be chosen are offered and the others are barred with a reason, whatever the chain asks (another one, the same controller, the same name, up to one) and whatever lies on the table, so that no choice offered ends the cast (CR 601.2c); a board of hundreds of creatures is judged whole in no more than a moment.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_engine::Answer;
use mtg_engine::choose::{Target, TargetChoice, TargetOptions};
use mtg_engine::decision::{DecisionKind, PayChoice};
use mtg_engine::rng::GameRng;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::free_creature;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

use crate::common::spell;

/// One creature a spell targets, and what of the targets before it it is about.
#[derive(Clone, Copy, Default)]
struct Wanted {
    /// An opponent controls it.
    theirs: bool,
    /// It is none of these targets.
    besides: &'static [usize],
    /// The controller of that target controls it.
    with: Option<usize>,
    /// It has the name of that target.
    named: Option<usize>,
    /// "Up to one".
    up_to: bool,
}

const ANY: Wanted = Wanted {
    theirs: false,
    besides: &[],
    with: None,
    named: None,
    up_to: false,
};
const THEIRS: Wanted = Wanted {
    theirs: true,
    ..ANY
};
const UP_TO: Wanted = Wanted { up_to: true, ..ANY };

/// The creature another one of the same controller is asked beside.
const BESIDE: Wanted = Wanted {
    besides: &[0],
    with: Some(0),
    ..ANY
};

impl Wanted {
    /// The specification as a card writes it.
    fn written(self) -> String {
        let mut preds = vec![r#"{"Type":"Creature"}"#.to_owned()];
        if self.theirs {
            preds.push(r#"{"ControlledBy":"Opponents"}"#.to_owned());
        }
        for at in self.besides {
            preds.push(format!(r#"{{"Not":{{"Is":{{"Target":{at}}}}}}}"#));
        }
        if let Some(at) = self.with {
            preds.push(format!(
                r#"{{"ControlledBy":{{"ControllerOf":{{"Target":{at}}}}}}}"#
            ));
        }
        if let Some(at) = self.named {
            preds.push(format!(r#"{{"SharesName":{{"Target":{at}}}}}"#));
        }
        let least = u8::from(!self.up_to);
        format!(
            r#"{{"what":{{"Object":[{}]}},"bounds":{{"min":{least},"max":1}}}}"#,
            preds.join(",")
        )
    }

    /// Whether `one` may be chosen after `before`.
    fn takes(self, before: &[Option<Creature>], one: Creature) -> bool {
        let of = |at: usize| before[at];
        (!self.theirs || one.seat != 0)
            && self.besides.iter().all(|at| of(*at) != Some(one))
            && (self.with).is_none_or(|at| of(at).is_some_and(|other| other.seat == one.seat))
            && (self.named).is_none_or(|at| of(at).is_some_and(|other| other.name == one.name))
    }
}

/// A number from 0 to less than `most`.
fn below(rng: &mut GameRng, most: usize) -> usize {
    usize::try_from(rng.below(most as u64)).unwrap()
}

/// A creature on the table: its object, who controls it and which of the names it has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Creature {
    id: ObjectId,
    seat: usize,
    name: usize,
}

/// Whether the specifications after `before` can all be met, by trying every choice.
fn completes(chain: &[Wanted], table: &[Creature], before: &[Option<Creature>]) -> bool {
    let Some(next) = chain.get(before.len()) else {
        return true;
    };
    let ones = table.iter().filter(|one| next.takes(before, **one));
    let none = next.up_to.then_some(None);
    ones.map(|one| Some(*one)).chain(none).any(|taken| {
        let after: Vec<_> = before.iter().copied().chain([taken]).collect();
        completes(chain, table, &after)
    })
}

/// A sorcery with the targets of `chain`, for nothing.
fn sorcery(chain: &[Wanted]) -> Arc<CardDefinition> {
    let targets: Vec<String> = chain.iter().map(|wanted| wanted.written()).collect();
    let targets = format!("[{}]", targets.join(","));
    spell("Chain", CardType::Sorcery, &targets, "[]")
}

/// The table where seat `n` has creatures of the names in `boards[n]`, with the sorcery in the first hand.
fn table(chain: &[Wanted], boards: &[Vec<usize>]) -> (Driver, Vec<Creature>) {
    let mut scenario = Scenario::new(boards.len()).hand(0, [sorcery(chain)]);
    for (seat, names) in boards.iter().enumerate() {
        let creatures = names
            .iter()
            .map(|name| ready(free_creature(&format!("Beast {name}"), 2, 2)));
        scenario = scenario.battlefield(seat, creatures.collect::<Vec<_>>());
    }
    let driver = Driver::from_scenario(scenario).unwrap();
    let state = driver.state();
    let creatures = (state.zone(Zone::Battlefield).iter())
        .map(|id| {
            let object = state.object(*id).unwrap();
            let (_, name) = object.card().name.split_once(' ').unwrap();
            Creature {
                id: *id,
                seat: object.controller().index(),
                name: name.parse().unwrap(),
            }
        })
        .collect();
    (driver, creatures)
}

fn ids<'a>(targets: impl Iterator<Item = &'a Target>) -> Vec<ObjectId> {
    let mut ids: Vec<ObjectId> = targets
        .map(|target| match target {
            Target::Object(object) => object.id,
            Target::Player(_) => panic!("no player is a target"),
        })
        .collect();
    ids.sort_unstable();
    ids
}

fn asked(driver: &Driver) -> Option<TargetOptions> {
    match &driver.decision().unwrap().kind {
        DecisionKind::ChooseTargets(options) => Some(options.clone()),
        _ => None,
    }
}

/// Plays the sorcery on the table and holds every question against every way to go on.
fn holds(chain: &[Wanted], boards: &[Vec<usize>], rng: &mut GameRng) {
    let (mut driver, creatures) = table(chain, boards);
    let board = format!("{boards:?}");
    let castable = driver.begin_cast("Chain").is_ok();
    assert_eq!(
        castable,
        completes(chain, &creatures, &[]),
        "offer on {board}"
    );
    if !castable {
        return;
    }
    let mut before: Vec<Option<Creature>> = Vec::new();
    while let Some(options) = asked(&driver) {
        // A question nothing can answer but "none" is not asked.
        before.resize(options.spec, None);
        let wanted = chain[options.spec];
        let after = |one: Option<Creature>| {
            let next: Vec<_> = before.iter().copied().chain([one]).collect();
            completes(chain, &creatures, &next)
        };
        let may = creatures.iter().filter(|one| wanted.takes(&before, **one));
        let (open, shut): (Vec<Creature>, Vec<Creature>) = may.partition(|one| after(Some(**one)));
        let sorted = |list: &[Creature]| {
            let mut ids: Vec<_> = list.iter().map(|one| one.id).collect();
            ids.sort_unstable();
            ids
        };
        let place = format!("target {} on {board} after {before:?}", options.spec);
        assert_eq!(ids(options.legal.iter()), sorted(&open), "legal: {place}");
        let barred = options.barred.iter().map(|barred| &barred.target);
        assert_eq!(ids(barred), sorted(&shut), "barred: {place}");
        assert!(options.barred.iter().all(|barred| !barred.wants.is_empty()));
        let none = wanted.up_to && after(None);
        assert_eq!(options.min == 0, none, "none: {place}");
        for one in &shut {
            let target = options.barred.iter().find(
                |barred| matches!(barred.target, Target::Object(object) if object.id == one.id),
            );
            let answer = TargetChoice::Targets(vec![target.unwrap().target]);
            assert!(
                driver.answer(Answer::ChooseTargets(answer)).is_err(),
                "{place}"
            );
        }
        let ways = open.len() + usize::from(none);
        let pick = open.get(below(rng, ways)).copied();
        let answer = options.legal.iter().filter(|target| {
            matches!(target, Target::Object(object) if pick.is_some_and(|one| one.id == object.id))
        });
        let answer = TargetChoice::Targets(answer.copied().collect());
        driver.answer(Answer::ChooseTargets(answer)).unwrap();
        before.push(pick);
    }
    if matches!(driver.decision().unwrap().kind, DecisionKind::PayMana(_)) {
        driver.answer(Answer::PayMana(PayChoice::Auto)).unwrap();
    }
    assert_eq!(driver.state().stack().len(), 1, "the cast ended on {board}");
}

#[rstest]
#[case::another_of_the_same_player(&[THEIRS, BESIDE])]
#[case::two_others_of_the_same_player(&[
    THEIRS,
    BESIDE,
    Wanted { besides: &[0, 1], with: Some(1), ..ANY },
])]
#[case::up_to_one_and_another_of_its_player(&[UP_TO, BESIDE])]
#[case::up_to_one_beside_it(&[ANY, Wanted { up_to: true, ..BESIDE }])]
#[case::the_third_shares_a_name_with_the_first(&[
    ANY,
    Wanted { besides: &[0], ..ANY },
    Wanted { besides: &[0, 1], named: Some(0), ..ANY },
])]
#[case::the_third_shares_a_name_with_the_second(&[
    THEIRS,
    BESIDE,
    Wanted { besides: &[0, 1], named: Some(1), ..ANY },
])]
#[case::one_that_nothing_reads_between(&[
    ANY,
    Wanted { theirs: true, ..ANY },
    Wanted { besides: &[0], with: Some(0), named: Some(0), ..ANY },
])]
fn only_a_target_the_rest_can_follow_is_offered(#[case] chain: &'static [Wanted]) {
    let mut rng = GameRng::substream(11, 3);
    for _ in 0..60 {
        let seats = 2 + below(&mut rng, 3);
        let boards: Vec<Vec<usize>> = (0..seats)
            .map(|_| (0..rng.below(4)).map(|_| below(&mut rng, 3)).collect())
            .collect();
        holds(chain, &boards, &mut rng);
    }
}

/// The names of 50 creatures from `from` on, each its own.
fn fifty(from: usize) -> Vec<usize> {
    (from..from + 50).collect()
}

/// Three targets, the last of which shares a name with the second: on a hundred creatures of a hundred names no choice of
/// the first two leaves a third, and nothing says so before each was tried.
const WORST: [Wanted; 3] = [
    ANY,
    BESIDE,
    Wanted {
        besides: &[0, 1],
        named: Some(1),
        ..ANY
    },
];

#[rstest]
#[case::no_third_for_any(&WORST, vec![fifty(0), fifty(50)])]
#[case::a_third_for_two_of_them(&WORST, vec![fifty(0), fifty(49)])]
#[case::a_third_for_one_of_each(&WORST, vec![[fifty(0), vec![7]].concat(), fifty(50)])]
#[case::a_third_for_all(&WORST, vec![vec![0; 50], vec![1; 50]])]
#[case::a_player_with_one_among_a_thousand(&[ANY, BESIDE], vec![vec![0; 600], vec![1; 600], vec![2]])]
fn a_large_board_is_judged_whole_and_in_a_moment(
    #[case] chain: &'static [Wanted],
    #[case] boards: Vec<Vec<usize>>,
) {
    let (mut driver, creatures) = table(chain, &boards);
    let open: Vec<ObjectId> = {
        let may = creatures.iter().filter(|one| chain[0].takes(&[], **one));
        let open = may.filter(|one| completes(chain, &creatures, &[Some(**one)]));
        let mut ids: Vec<_> = open.map(|one| one.id).collect();
        ids.sort_unstable();
        ids
    };
    let begun = Instant::now();
    let castable = driver.begin_cast("Chain").is_ok();
    let took = begun.elapsed();
    eprintln!("{took:?}");
    assert_eq!(castable, !open.is_empty());
    if castable {
        assert_eq!(ids(asked(&driver).unwrap().legal.iter()), open);
    }
    assert!(took < Duration::from_secs(2), "{took:?}");
}
