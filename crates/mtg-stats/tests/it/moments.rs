//! Goal: tables of small logs pin each kind of moment with its near miss: what must happen for it, whose it is, against whom, how much, by which card and from which step; a loss found one step after its hit tells of that hit once; over bot games of every table the end is always there, the stretches lie inside the replay and in order, no kind crowds out the others, a moment weighs more by each person who reacted to it and by no press beside it, the facts of the shared fold are those of a plain one, and no face-down card is named.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::vanilla::creature;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::ids::{EffectId, ObjectId};
use mtg_core::teams::TeamMode;
use mtg_engine::combat::{AttackTarget, DamageForm, DamageTarget};
use mtg_engine::effects::{ContinuousEffect, Duration, Modification, Selector};
use mtg_engine::events::{DeathCause, ResolutionOutcome, ZoneCause};
use mtg_engine::object::ObjectRef;
use mtg_engine::player::LossReason;
use mtg_engine::state::GameResult;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Event, GameSetup, GameState};
use mtg_protocol::chat::{ChatPerson, ChatWho};
use mtg_protocol::rest::{MomentKind, ReplayMoment, ReplayReaction};
use mtg_stats::{MOST_MOMENTS, Table, cut, facts_and_moments, fold, moments, moments_reacted};
use rstest::rstest;

use crate::common::games;
use crate::small_logs::{out, p, step, turn, won};

/// A table whose seats each hold a Titan (mana value 6), a Cub of two, a Bolt, a Sweep and eight Rats.
struct Board {
    setup: GameSetup,
    state: GameState,
}

fn deck() -> Vec<Arc<CardDefinition>> {
    let mut deck = vec![
        creature("Titan", 5, &[Color::Green], 6, 6),
        creature("Cub", 1, &[Color::Green], 2, 2),
        Arc::new(CardDefinition::new("Bolt").with_type(CardType::Instant)),
        Arc::new(CardDefinition::new("Sweep").with_type(CardType::Sorcery)),
    ];
    deck.extend((0..8).map(|at| creature(&format!("Rat {at}"), 0, &[Color::Black], 1, 1)));
    deck
}

impl Board {
    fn new(seats: usize, mode: Option<TeamMode>) -> Board {
        let setup = crate::small_logs::setup_of(&deck(), seats, mode);
        let state = GameState::from_setup(&setup).unwrap();
        Board { setup, state }
    }

    fn id(&self, seat: usize, card: &str) -> ObjectId {
        let mut objects = self.state.objects();
        let found = objects
            .find(|object| object.owner() == p(seat) && object.whole_card().name == card)
            .unwrap();
        found.id()
    }

    /// The moments of a log that ends with a win of seat 0 in a step of its own, without that end.
    fn found(&self, events: Vec<Event>) -> Vec<ReplayMoment> {
        let mut found = self.all(&[events, vec![priority(), won(0)]].concat());
        assert_eq!(found.pop().unwrap().kind, MomentKind::End);
        found
    }

    fn all(&self, events: &[Event]) -> Vec<ReplayMoment> {
        moments(&Table::from_setup(&self.setup).unwrap(), events)
    }

    fn moves(&self, seat: usize, card: &str, from: Zone, to: Zone, cause: ZoneCause) -> Event {
        Event::ZoneChanged {
            object: self.id(seat, card),
            from,
            to,
            cause,
        }
    }

    fn enters(&self, seat: usize, card: &str) -> Event {
        let from = Zone::Library(p(seat));
        self.moves(seat, card, from, Zone::Battlefield, ZoneCause::Moved)
    }

    fn destroyed(&self, seat: usize, card: &str) -> Event {
        let to = Zone::Graveyard(p(seat));
        self.moves(seat, card, Zone::Battlefield, to, ZoneCause::Destroyed)
    }

    fn rats(
        &self,
        seat: usize,
        count: usize,
        event: fn(&Board, usize, &str) -> Event,
    ) -> Vec<Event> {
        (0..count)
            .map(|at| event(self, seat, &format!("Rat {at}")))
            .collect()
    }

    fn cast(&self, seat: usize, card: &str) -> Event {
        Event::SpellCast {
            player: p(seat),
            object: self.id(seat, card),
            choices: mtg_engine::choose::Choices::default(),
        }
    }

    /// The card is cast in one step and does `events` in the next.
    fn resolves(&self, seat: usize, card: &str, events: Vec<Event>) -> Vec<Event> {
        let object = self.id(seat, card);
        let mut log = vec![
            self.cast(seat, card),
            priority(),
            Event::ResolutionBegan { object },
        ];
        log.extend(events);
        log.push(Event::ResolutionEnded {
            object,
            outcome: ResolutionOutcome::Resolved,
        });
        log.push(priority());
        log
    }

    fn hit(&self, seat: usize, card: &str, other: usize, amount: u32) -> Event {
        Event::DamageDealt {
            source: self.id(seat, card),
            target: DamageTarget::Player(p(other)),
            amount,
            deathtouch: false,
            form: DamageForm::Normal,
            toxic: 0,
            unpreventable: false,
        }
    }

    /// An attack declared in one step that deals its damage in the next.
    fn attack(&self, seat: usize, card: &str, other: usize, hits: Vec<Event>) -> Vec<Event> {
        let attackers = vec![(self.id(seat, card), AttackTarget::Player(p(other)))];
        let mut log = vec![
            step(Step::DeclareAttackers),
            Event::AttackersDeclared {
                player: p(seat),
                attackers,
            },
            priority(),
            step(Step::CombatDamage),
        ];
        log.extend(hits);
        log.push(priority());
        log
    }
}

fn priority() -> Event {
    Event::PriorityGranted { player: p(0) }
}

fn loses(seat: usize, amount: u32) -> Event {
    Event::LifeLost {
        player: p(seat),
        amount,
    }
}

fn gains(seat: usize, amount: u32) -> Event {
    Event::LifeGained {
        player: p(seat),
        amount,
    }
}

fn rounds(first: u32, turns: u32, seats: usize) -> Vec<Event> {
    (first..first + turns)
        .map(|number| turn(number, usize::try_from(number).unwrap() % seats))
        .collect()
}

/// What a moment says besides its weight and its card's victim.
type Said = (
    MomentKind,
    u32,
    u32,
    usize,
    Option<usize>,
    Option<u32>,
    Option<&'static str>,
);

fn said(
    one: &ReplayMoment,
) -> (
    MomentKind,
    u32,
    u32,
    usize,
    Option<usize>,
    Option<u32>,
    Option<&str>,
) {
    let against = one.against.map(mtg_core::ids::PlayerId::index);
    let card = one.card.as_deref();
    (
        one.kind,
        one.from,
        one.to,
        one.seat.index(),
        against,
        one.amount,
        card,
    )
}

#[rstest]
#[case::a_fifth_of_a_life(&[("Titan", 1, 4)], Some((MomentKind::BigHit, 1, 2, 0, Some(1), Some(4), Some("Titan"))))]
#[case::less_is_no_moment(&[("Titan", 1, 3)], None)]
#[case::two_small_ones_at_once(&[("Titan", 1, 2), ("Cub", 1, 3)], Some((MomentKind::BigHit, 1, 2, 0, Some(1), Some(5), Some("Cub"))))]
#[case::no_card_did_half(&[("Titan", 1, 2), ("Cub", 1, 2), ("Rat 1", 1, 2)], Some((MomentKind::BigHit, 1, 2, 0, Some(1), Some(6), None)))]
#[case::the_whole_table(&[("Titan", 1, 5), ("Titan", 2, 5)], Some((MomentKind::BigHit, 1, 2, 0, None, Some(10), Some("Titan"))))]
#[case::small_ones_on_many(&[("Titan", 1, 3), ("Titan", 2, 3)], None)]
fn a_big_hit_takes_a_fifth_of_a_players_life_at_once(
    #[case] hits: &[(&str, usize, u32)],
    #[case] want: Option<Said>,
) {
    let board = Board::new(3, None);
    let hits = hits
        .iter()
        .map(|(card, other, amount)| board.hit(0, card, *other, *amount))
        .collect();
    let log = [
        vec![turn(1, 0), board.enters(0, "Titan"), priority()],
        board.attack(0, "Titan", 1, hits),
    ];
    let found = board.found(log.concat());
    assert_eq!(found.first().map(said), want);
    assert_eq!(found.len(), usize::from(want.is_some()));
}

#[rstest]
#[case::alone(&[("Titan", 1, 6)], Some("Titan"), false)]
#[case::beside_a_smaller_one(&[("Titan", 1, 4), ("Cub", 1, 2)], Some("Titan"), true)]
#[case::beside_an_equal_one(&[("Titan", 1, 3), ("Cub", 1, 3)], Some("Titan"), true)]
#[case::nobody_did_half(&[("Titan", 1, 2), ("Cub", 1, 2), ("Rat 1", 1, 2)], None, false)]
fn a_moment_says_when_others_hit_beside_its_card(
    #[case] hits: &[(&str, usize, u32)],
    #[case] card: Option<&str>,
    #[case] others: bool,
) {
    let board = Board::new(3, None);
    let hits = hits
        .iter()
        .map(|(card, other, amount)| board.hit(0, card, *other, *amount))
        .collect();
    let log = [
        vec![turn(1, 0), board.enters(0, "Titan"), priority()],
        board.attack(0, "Titan", 1, hits),
    ];
    let found = board.found(log.concat());
    let told: Vec<_> = found
        .iter()
        .map(|one| (one.card.as_deref(), one.others))
        .collect();
    assert_eq!(told, [(card, others)]);
}

#[rstest]
#[case::the_second_is_greater(5, 7, 7)]
#[case::the_first_is_greater(9, 6, 9)]
fn two_blows_of_one_attack_are_one_moment(
    #[case] first: u32,
    #[case] second: u32,
    #[case] told: u32,
) {
    let board = Board::new(2, None);
    let log = [
        vec![turn(1, 0), board.enters(0, "Titan"), priority()],
        board.attack(0, "Titan", 1, vec![board.hit(0, "Titan", 1, first)]),
        vec![priority(), board.hit(0, "Cub", 1, second), priority()],
    ];
    let found = board.found(log.concat());
    let amounts: Vec<_> = found.iter().map(|one| one.amount).collect();
    assert_eq!(amounts, [Some(told)]);
}

#[test]
fn a_drain_is_a_hit_and_paid_life_is_none() {
    let board = Board::new(2, None);
    let drain = board.resolves(0, "Bolt", vec![loses(1, 6)]);
    let found = board.found([vec![turn(1, 0)], drain].concat());
    let want = (MomentKind::BigHit, 0, 1, 0, Some(1), Some(6), Some("Bolt"));
    assert_eq!(found.iter().map(said).collect::<Vec<_>>(), [want]);

    let own = board.resolves(0, "Bolt", vec![loses(0, 6)]);
    assert_eq!(board.found([vec![turn(1, 0)], own].concat()), []);
}

#[rstest]
#[case::three_of_one(0, 3, Some((MomentKind::BoardWipe, 1, 2, 0, Some(1), Some(3), Some("Sweep"))))]
#[case::two_are_removal(0, 2, None)]
#[case::of_both_sides(2, 2, Some((MomentKind::BoardWipe, 1, 2, 0, None, Some(4), Some("Sweep"))))]
#[case::only_ones_own(4, 0, None)]
fn a_board_wipe_takes_three_that_are_not_all_ones_own(
    #[case] own: usize,
    #[case] theirs: usize,
    #[case] want: Option<Said>,
    #[values(false, true)] by_damage: bool,
) {
    let board = Board::new(2, None);
    let gone = |event: fn(&Board, usize, &str) -> Event| {
        [board.rats(0, own, event), board.rats(1, theirs, event)].concat()
    };
    let mut log = vec![turn(1, 0), turn(2, 1), turn(3, 0), board.enters(1, "Titan")];
    // One after another, so they are no swarm.
    for rat in [
        board.rats(0, own, Board::enters),
        board.rats(1, theirs, Board::enters),
    ]
    .concat()
    {
        log.push(rat);
    }
    log.push(priority());
    if by_damage {
        // The creatures die as the next step begins, after the spell is done.
        let dies = |board: &Board, seat: usize, card: &str| Event::CreatureDied {
            object: board.id(seat, card),
            cause: DeathCause::LethalDamage,
        };
        log.extend(board.resolves(0, "Sweep", vec![gains(0, 1)]));
        log.extend(gone(dies));
    } else {
        log.extend(board.resolves(0, "Sweep", gone(Board::destroyed)));
    }
    let found = board.found(log);
    let wipes: Vec<_> = found
        .iter()
        .filter(|one| one.kind == MomentKind::BoardWipe)
        .map(said)
        .collect();
    let want = want.map(|mut want| {
        want.2 += u32::from(by_damage);
        want
    });
    assert_eq!(wipes, want.into_iter().collect::<Vec<_>>());
}

#[test]
fn creatures_that_trade_in_a_fight_are_no_wipe() {
    let board = Board::new(2, None);
    let dies = |board: &Board, seat: usize, card: &str| Event::CreatureDied {
        object: board.id(seat, card),
        cause: DeathCause::LethalDamage,
    };
    let log = [
        vec![turn(1, 0)],
        board.rats(0, 4, Board::enters),
        board.attack(0, "Titan", 1, vec![board.hit(0, "Titan", 1, 1)]),
        board.rats(0, 4, dies),
    ];
    let found = board.found(log.concat());
    assert!(found.iter().all(|one| one.kind != MomentKind::BoardWipe));
}

#[rstest]
#[case::at_one(19, 0, Some((MomentKind::CloseCall, 1)))]
#[case::at_two(18, 0, Some((MomentKind::CloseCall, 2)))]
#[case::at_three(17, 0, None)]
#[case::back_to_half(16, 6, Some((MomentKind::Comeback, 4)))]
#[case::not_quite_half(16, 5, None)]
#[case::never_that_low(14, 12, None)]
fn little_life_is_a_close_call_and_life_regained_a_comeback(
    #[case] lost: u32,
    #[case] regained: u32,
    #[case] want: Option<(MomentKind, u32)>,
) {
    let board = Board::new(2, None);
    let log = [
        vec![turn(1, 0), loses(1, lost), priority()],
        rounds(2, 3, 2),
        if regained == 0 {
            Vec::new()
        } else {
            vec![gains(1, regained), priority()]
        },
        rounds(5, 2, 2),
    ];
    let found = board.found(log.concat());
    let told: Vec<_> = found
        .iter()
        .map(|one| (one.kind, one.amount.unwrap()))
        .collect();
    assert_eq!(told, want.into_iter().collect::<Vec<_>>());
    assert!(found.iter().all(|one| one.seat == p(1)));
}

#[test]
fn who_dies_before_the_round_is_over_had_no_close_call() {
    let board = Board::new(3, None);
    let close = |turns| {
        let log = [
            vec![turn(1, 0), loses(1, 19), priority()],
            rounds(2, turns, 3),
            vec![loses(1, 1), priority(), out(1, LossReason::ZeroLife)],
        ];
        let found = board.found(log.concat());
        found.iter().any(|one| one.kind == MomentKind::CloseCall)
    };
    assert!(!close(2), "two turns of a table of three");
    assert!(close(3), "a whole round");
}

#[test]
fn the_winner_wins_from_little_life_whenever_it_was() {
    let board = Board::new(2, None);
    let log = [turn(1, 0), loses(0, 19), priority(), gains(0, 1)];
    let found = board.found(log.to_vec());
    assert_eq!(found[0].kind, MomentKind::CloseCall);
    let log = [turn(1, 0), loses(1, 19), priority(), gains(1, 1)];
    assert_eq!(board.found(log.to_vec()), []);
}

#[rstest]
#[case::three(3, Some(3))]
#[case::two(2, None)]
fn a_swarm_enters_at_once(#[case] rats: usize, #[case] want: Option<u32>) {
    let board = Board::new(2, None);
    let brings = board.resolves(0, "Bolt", board.rats(0, rats, Board::enters));
    let found = board.found([vec![turn(1, 0)], brings].concat());
    let told: Vec<_> = found.iter().map(said).collect();
    let want = want.map(|count| (MomentKind::Swarm, 0, 1, 0, None, Some(count), Some("Bolt")));
    assert_eq!(told, want.into_iter().collect::<Vec<_>>());
}

#[rstest]
#[case::three(Some(1), 3, Some(3))]
#[case::two(Some(1), 2, None)]
#[case::opening_hands(None, 7, None)]
fn a_big_draw_is_drawn_at_once_in_the_game(
    #[case] first: Option<u32>,
    #[case] cards: usize,
    #[case] want: Option<u32>,
) {
    let board = Board::new(2, None);
    let draws = board.rats(0, cards, |board, seat, card| Event::CardDrawn {
        player: p(seat),
        object: board.id(seat, card),
    });
    let mut log: Vec<Event> = first.map(|number| turn(number, 0)).into_iter().collect();
    log.extend(board.resolves(0, "Bolt", draws));
    let found = board.found(log);
    let told: Vec<_> = found.iter().map(|one| (one.kind, one.amount)).collect();
    let want = want.map(|count| (MomentKind::BigDraw, Some(count)));
    assert_eq!(told, want.into_iter().collect::<Vec<_>>());
}

#[rstest]
#[case::four_in_a_turn(&[4], Some(4))]
#[case::three(&[3], None)]
#[case::spread_over_turns(&[2, 2], None)]
fn a_storm_is_cast_in_one_turn(#[case] turns: &[usize], #[case] want: Option<u32>) {
    let board = Board::new(2, None);
    let mut log = Vec::new();
    for (at, spells) in turns.iter().enumerate() {
        log.push(turn(u32::try_from(at).unwrap() + 1, 0));
        for spell in ["Titan", "Cub", "Bolt", "Sweep"].iter().take(*spells) {
            log.extend([board.cast(0, spell), priority()]);
        }
    }
    let found = board.found(log);
    let told: Vec<_> = found.iter().map(|one| (one.kind, one.amount)).collect();
    let want = want.map(|count| (MomentKind::SpellStorm, Some(count)));
    assert_eq!(told, want.into_iter().collect::<Vec<_>>());
}

#[rstest]
#[case::a_heavy_spell("Titan", 1, true)]
#[case::a_light_one("Cub", 1, false)]
#[case::ones_own("Titan", 0, false)]
fn a_spell_that_mattered_is_denied(#[case] spell: &str, #[case] caster: usize, #[case] told: bool) {
    let board = Board::new(2, None);
    let countered = Event::ResolutionEnded {
        object: board.id(caster, spell),
        outcome: ResolutionOutcome::Countered,
    };
    let log = [
        vec![turn(1, 0), board.cast(caster, spell), priority()],
        board.resolves(0, "Bolt", vec![countered]),
    ];
    let found = board.found(log.concat());
    assert_eq!(found.len(), usize::from(told));
    if let Some(one) = found.first() {
        let want = (MomentKind::Denied, 1, 2, 0, Some(1), None, Some("Bolt"));
        assert_eq!((said(one), one.on.as_deref()), (want, Some("Titan")));
    }
}

#[rstest]
#[case::a_heavy_permanent("Titan", 1, true)]
#[case::a_light_one("Cub", 1, false)]
#[case::ones_own("Titan", 0, false)]
fn a_permanent_of_worth_is_stolen(#[case] card: &str, #[case] owner: usize, #[case] told: bool) {
    let board = Board::new(2, None);
    let taken = ObjectRef {
        id: board.id(owner, card),
        counter: 0,
    };
    let effect = ContinuousEffect::new(
        EffectId(1),
        Selector::Objects(vec![taken]),
        Modification::SetController(p(0)),
        Duration::UntilEndOfTurn,
        1,
    );
    let steals = vec![Event::EffectCreated {
        effect: effect.into(),
    }];
    let log = [
        vec![turn(1, 0), board.enters(owner, card), priority()],
        board.resolves(0, "Bolt", steals),
    ];
    let found = board.found(log.concat());
    assert_eq!(found.len(), usize::from(told));
    if let Some(one) = found.first() {
        let want = (MomentKind::Theft, 1, 2, 0, Some(1), None, Some("Bolt"));
        assert_eq!((said(one), one.on.as_deref()), (want, Some("Titan")));
    }
}

#[test]
fn a_loss_tells_of_the_hit_in_the_step_before_it_once() {
    let board = Board::new(3, None);
    let hits = |seat| board.attack(0, "Titan", seat, vec![board.hit(0, "Titan", seat, 20)]);
    let log = [
        vec![turn(1, 0), board.enters(0, "Titan"), priority()],
        hits(1),
        vec![out(1, LossReason::ZeroLife), priority(), turn(2, 0)],
        hits(2),
        vec![out(2, LossReason::ZeroLife), won(0)],
    ];
    let found = board.all(&log.concat());
    let told: Vec<_> = found.iter().map(said).collect();
    let titan = Some("Titan");
    assert_eq!(
        told,
        [
            (MomentKind::Knockout, 1, 3, 0, Some(1), Some(20), titan),
            (MomentKind::End, 4, 6, 0, Some(2), Some(20), titan),
        ]
    );
}

#[test]
fn who_gives_up_leaves_without_a_victor() {
    let board = Board::new(3, None);
    let log = vec![turn(1, 0), out(1, LossReason::Conceded), priority()];
    let found = board.found(log);
    let want = (MomentKind::Knockout, 0, 0, 1, None, None, None);
    assert_eq!(found.iter().map(said).collect::<Vec<_>>(), [want]);
}

#[test]
fn a_team_wins_by_the_one_of_it_that_struck_and_a_draw_by_nobody() {
    let board = Board::new(4, Some(TeamMode::TwoHeadedGiant));
    let log = [
        vec![turn(1, 0)],
        board.attack(1, "Titan", 2, vec![board.hit(1, "Titan", 2, 30)]),
        vec![
            out(2, LossReason::ZeroLife),
            out(3, LossReason::ZeroLife),
            Event::GameEnded {
                result: GameResult::Team(0),
            },
        ],
    ];
    let found = board.all(&log.concat());
    let end = found.last().unwrap();
    assert_eq!(
        said(end),
        (MomentKind::End, 0, 2, 1, None, Some(30), Some("Titan"))
    );

    let draw = Event::GameEnded {
        result: GameResult::Draw,
    };
    let found = board.all(&[turn(1, 2), draw]);
    let want = (MomentKind::End, 0, 0, 2, None, None, None);
    assert_eq!(found.iter().map(said).collect::<Vec<_>>(), [want]);
}

#[test]
fn a_face_down_card_is_not_named() {
    let board = Board::new(2, None);
    let hidden = ZoneCause::Manifested { by: p(0) };
    let from = Zone::Library(p(0));
    let log = [
        vec![
            turn(1, 0),
            board.moves(0, "Titan", from, Zone::Battlefield, hidden),
            priority(),
        ],
        board.attack(0, "Titan", 1, vec![board.hit(0, "Titan", 1, 6)]),
    ];
    let found = board.found(log.concat());
    let want = (MomentKind::BigHit, 1, 2, 0, Some(1), Some(6), None);
    assert_eq!(found.iter().map(said).collect::<Vec<_>>(), [want]);
}

#[test]
fn bot_games_tell_their_end_and_a_few_things_of_every_sort() {
    let mut most = 0;
    for game in games() {
        let table = Table::from_setup(&game.setup).unwrap();
        let (facts, found) = facts_and_moments(&table, &game.events);
        let seed = game.seed;
        assert_eq!(facts, fold(&table, &game.events), "{seed}");
        let steps = u32::try_from(cut(&game.events).len()).unwrap();
        assert!((1..=MOST_MOMENTS).contains(&found.len()), "{seed}");
        assert_eq!(found.last().unwrap().kind, MomentKind::End, "{seed}");
        assert_eq!(found.last().unwrap().to, steps - 1, "{seed}");
        assert!(found.is_sorted_by_key(|one| one.to), "{seed}");
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for one in &found {
            assert!(one.from <= one.to && one.to - one.from <= 12, "{seed}");
            assert!((1..=100).contains(&one.weight), "{seed}");
            if one.kind != MomentKind::Knockout {
                *kinds.entry(format!("{:?}", one.kind)).or_default() += 1;
            }
        }
        assert!(kinds.values().all(|count| *count <= 2), "{seed} {kinds:?}");
        most = most.max(found.len());
    }
    assert!(most >= 6, "{most}");
}

#[rstest]
#[case::nobody(&[], 0)]
#[case::one(&[(2, 1)], 1)]
#[case::one_again_and_again(&[(1, 1), (2, 1), (2, 1)], 1)]
#[case::two_a_little_later(&[(2, 1), (4, 2)], 2)]
#[case::before_it_and_long_after(&[(0, 1), (5, 2)], 0)]
#[case::who_did_it(&[(2, 0)], 0)]
#[case::no_more_than_three_count(&[(2, 1), (2, 2), (2, 3), (2, 4), (2, 5)], 3)]
fn a_moment_weighs_more_by_the_people_who_reacted_to_it(
    #[case] shown: &[(u32, usize)],
    #[case] people: u32,
) {
    let board = Board::new(3, None);
    let log = [
        vec![turn(1, 0), board.enters(0, "Titan"), priority()],
        board.attack(0, "Titan", 1, vec![board.hit(0, "Titan", 1, 4)]),
        rounds(2, 6, 3),
    ]
    .concat();
    let table = Table::from_setup(&board.setup).unwrap();
    let weight = |shown: &[(u32, usize)]| {
        let reaction = |&(step, seat): &(u32, usize)| ReplayReaction {
            step,
            emoji: "🔥".to_owned(),
            by: ChatPerson {
                who: ChatWho::Seat(p(seat)),
                name: format!("P{seat}"),
                sees_hands: false,
            },
            about: None,
        };
        let shown: Vec<_> = shown.iter().map(reaction).collect();
        let found = moments_reacted(&table, &log, &shown);
        let hit = found.iter().find(|one| one.kind == MomentKind::BigHit);
        hit.map(|one| (one.from, one.to, one.weight)).unwrap()
    };
    let (from, to, plain) = weight(&[]);
    assert_eq!((from, to), (1, 2));
    assert_eq!(weight(shown), (from, to, plain + 12 * people));
}
