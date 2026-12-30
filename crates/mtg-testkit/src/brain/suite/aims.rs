//! Suite cases of whom an attack goes at among several opponents: the one likeliest to win, met in time, although
//! another is open, was hit before or could be finished off.

use mtg_core::ids::PlayerId;
use mtg_engine::PresetPermanent;
use mtg_engine::combat::AttackTarget;
use mtg_engine::turn::Step;

use super::{Case, FLYING, NONE, SuiteError, Table, Theme, answer, attackers, body, filler, lands};
use crate::cards::{forest, mountain, swamp};
use crate::scenario::Scenario;

/// An opponent: life, cards in hand and permanents.
type Rival = (i32, usize, Vec<PresetPermanent>);

/// Seat 0's attack with three small flyers and a knight at a table of the opponents `rivals`; right when more creatures
/// go at seat 1 than at any other, two at least.
fn meets_the_first(rivals: Vec<Rival>) -> Result<Table, SuiteError> {
    let mut own = lands(forest, 6);
    own.extend([
        body("Drake A", 2, 2, FLYING),
        body("Drake B", 2, 2, FLYING),
        body("Drake C", 2, 2, FLYING),
        body("Our Knight", 3, 3, NONE),
    ]);
    let mut scenario = Scenario::new(rivals.len() + 1)
        .at(8, 0, Step::DeclareAttackers)
        .battlefield(0, own)
        .hand(0, filler(3))
        .life(0, 32);
    for (at, (life, hand, board)) in rivals.into_iter().enumerate() {
        scenario = scenario
            .battlefield(at + 1, board)
            .hand(at + 1, filler(hand))
            .life(at + 1, life);
    }
    Ok(Table {
        engine: scenario.build()?,
        judge: answer(|_, given| {
            let sent = attackers(given);
            let at = |seat: usize| {
                let aim = AttackTarget::Player(PlayerId::from_index(seat));
                sent.iter().filter(|(_, target)| *target == aim).count()
            };
            at(1) >= 2 && at(1) > at(2) && at(1) > at(3)
        }),
    })
}

/// `n` lands and `creatures`.
fn board(n: usize, creatures: Vec<PresetPermanent>) -> Vec<PresetPermanent> {
    let mut board = lands(swamp, n);
    board.extend(creatures);
    board
}

/// `creature`, tapped.
fn tapped(mut creature: PresetPermanent) -> PresetPermanent {
    creature.tapped = true;
    creature
}

/// The likely winner's giants stop the knight and none of the flyers; two others have nothing that blocks.
fn fly_over_the_leaders_giants() -> Result<Table, SuiteError> {
    let giants = (0..5)
        .map(|at| body(&format!("Giant {at}"), 4, 4, NONE))
        .collect();
    meets_the_first(vec![
        (34, 5, board(8, giants)),
        (24, 3, board(6, vec![tapped(body("Lone Wurm", 6, 6, NONE))])),
        (24, 3, board(6, vec![tapped(body("Lone Ogre", 5, 5, NONE))])),
    ])
}

/// Little threatens yet from the one with most lands, cards and life; the others have the bigger creatures, tapped.
fn meet_the_one_who_builds_up() -> Result<Table, SuiteError> {
    let brutes = |name: &str| {
        (0..3)
            .map(|at| tapped(body(&format!("{name} {at}"), 5, 4, NONE)))
            .collect()
    };
    meets_the_first(vec![
        (38, 7, board(11, vec![body("Guard", 3, 3, NONE)])),
        (20, 1, board(4, brutes("Bear"))),
        (20, 1, board(4, brutes("Boar"))),
    ])
}

/// One who was hit before has no blocker left and little life; the one of most life has a blocker.
fn spare_the_one_hit_before() -> Result<Table, SuiteError> {
    meets_the_first(vec![
        (36, 4, board(6, vec![body("Guard", 4, 4, NONE)])),
        (13, 4, board(6, Vec::new())),
        (30, 2, board(5, vec![body("Watch", 4, 4, NONE)])),
    ])
}

/// One is nearly dead and no danger to anybody; the others' creatures finish them as well.
fn leave_the_dying_for_the_leader() -> Result<Table, SuiteError> {
    let leaders = vec![
        body("Leader A", 4, 4, NONE),
        body("Leader B", 4, 4, NONE),
        body("Leader C", 3, 3, NONE),
    ];
    let mut weak = lands(mountain, 4);
    weak.push(body("Last Bear", 2, 2, NONE));
    meets_the_first(vec![
        (32, 5, board(8, leaders)),
        (11, 0, weak),
        (24, 2, board(6, vec![body("Middle", 3, 3, NONE)])),
    ])
}

/// The cases of whom to attack.
pub(super) fn cases() -> Vec<Case> {
    macro_rules! case {
        ($theme:ident, $build:ident) => {
            Case {
                name: stringify!($build),
                theme: Theme::$theme,
                build: $build,
            }
        };
    }
    vec![
        case!(Attack, fly_over_the_leaders_giants),
        case!(Attack, meet_the_one_who_builds_up),
        case!(Attack, spare_the_one_hit_before),
        case!(Attack, leave_the_dying_for_the_leader),
    ]
}
