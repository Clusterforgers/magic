//! Goal: the table cannot tell a seat with a play from one without by what it is sent or when, at the windows the dwell hides. In two games with the same seed that differ by one card in a hidden hand, an instant the seat can cast against one it cannot afford, an attack that ends the game and a creature spell with the ability that triggers as it enters, the other seat (able to act or idle) is sent the same kinds of message, batches and views, each batch arriving 250 to 700 ms after the one before it on a paused clock, and nothing that depends on the hand (a yield, a stop, an error); a seat that is not stopped for a draw that waits hides it the same way, and so does one with the `Answerable` stack stops that is not stopped at its own spell or ability because nothing it holds is a response; a seat that skips its idle stops (`skip_idle`) hides the same way at a lasting stop where it cannot act and at its second main phase after an attack, and is passed for at a second main phase where nothing happened since the first whatever it holds, unless it set a stop for that turn; a seat whose payments are made where nothing it holds needs the mana (`pay_settled`) hides the same way whether its hand let the table pay or had it asked; with the dwell switched off the same comparison finds the difference, and so it does in a seat's own main phase with an empty stack, which the dwell leaves alone. A seat that asks for its next window (a click on an instant while passing) is asked there whether it can act or not, and the table cannot tell that either.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use common::{Tape, Taped, game_id, kind, ms, passive, roomy, seat};
use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::refs::{Ref, Targetable};
use mtg_cards::value::Amount;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::mana::{ManaCost, ManaSymbol};
use mtg_engine::choose::{Target, TargetChoice};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{PayChoice, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::{Answer, Decision, DecisionKind, Event, GameSetup};
use mtg_protocol::{
    AutoChoices, ClientMessage, FullControlMode, ServerMessage, StackStops, StopSide,
};
use mtg_server::{Dwell, EventStore, GameConfig, MemoryStore, Pace, spawn_game_with};
use mtg_testkit::cards::{
    creature_costing, damage, forest, free_creature, gain_life, giant, instant, mountain,
};
use mtg_testkit::trigger_cards::{aimed_at, creature_with, trigger as ability, when};
use mtg_testkit::{Scenario, ready};
use rstest::rstest;
use tokio::time::Instant;

/// How long each seat's bot takes to answer, decision after decision: a person's pause, inside the dwell range.
const THINKING_MS: [[u64; 8]; 2] = [
    [450, 620, 530, 680, 360, 640, 400, 560],
    [610, 380, 660, 500, 560, 340, 690, 460],
];

/// The same for the games over the stack, where seat 0 casts: its two answers to a cast (the spell, the payment) come in
/// one batch, so together they fit the dwell range as well.
const STACK_THINKING_MS: [[u64; 8]; 2] = [[300; 8], THINKING_MS[1]];

/// Batches the first of the other seats is sent before a game that has not ended is cut.
const BATCHES: usize = 12;

/// The card in the holder's hand that the two games do not share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Card {
    /// An instant that costs nothing: the holder can cast it in any priority window.
    Castable,
    /// An instant that costs {3}{G}{G} when the holder has no lands: it can never be cast.
    Unaffordable,
}

/// The instant the holder holds.
fn trick(card: Card) -> std::sync::Arc<mtg_cards::CardDefinition> {
    match card {
        Card::Castable => instant("Trick", 0, &[]),
        Card::Unaffordable => instant("Trick", 5, &[]),
    }
}

/// Libraries that hold nothing anybody can use, and the same seed.
fn quiet() -> Scenario {
    Scenario::new(2)
        .seed(11)
        .library(0, vec![giant(); 30])
        .library(1, vec![giant(); 30])
}

/// Seat 0 attacks seat 1, who has two life and nothing to block with, in the declare attackers step of turn 2: the
/// declare attackers and declare blockers steps are where the dwell hides what the holder holds, and the damage ends
/// the game. The other seat holds a free instant, so it can act in each of its windows, or (`other_can_act` false) a
/// giant, so it cannot and is passed for after a dwell of its own like the holder without a play.
fn combat(holder: usize, card: Card, other_can_act: bool) -> GameSetup {
    let hand = |seat| {
        if seat == holder {
            trick(card)
        } else if other_can_act {
            instant("Free Trick", 0, &[])
        } else {
            giant()
        }
    };
    quiet()
        .at(2, 0, Step::DeclareAttackers)
        .battlefield(0, [ready(free_creature("Raider", 2, 2))])
        .life(1, 2)
        .hand(0, [hand(0)])
        .hand(1, [hand(1)])
        .setup()
        .unwrap()
}

/// Seat 0 holds the card in its own first main phase, with an empty stack, and nothing happens there but passing.
fn own_main(card: Card) -> GameSetup {
    quiet().hand(0, [trick(card)]).setup().unwrap()
}

/// A bot that attacks seat 1 with everything it has and passes whenever it is asked anything else.
fn attacking(decision: &Decision) -> Answer {
    match &decision.kind {
        DecisionKind::DeclareAttackers(options) => Answer::DeclareAttackers(
            options
                .attackers
                .iter()
                .map(|attacker| (attacker.object, AttackTarget::Player(seat(1))))
                .collect(),
        ),
        _ => passive(decision),
    }
}

/// What one game showed.
struct Run {
    /// Per seat that does not hold the card: everything it was sent, with arrival times, up to the end of the game or
    /// the last batch counted.
    others: Vec<Vec<Taped>>,
    /// Everything the holder was sent.
    holder: Vec<Taped>,
    /// The event log at the end.
    log: Vec<Event>,
    /// The state hash at the end.
    hash: Option<u64>,
}

/// Whether `tape` has heard the end of the game or [`BATCHES`] batches.
fn finished(tape: &Tape) -> bool {
    let heard = tape.heard();
    heard
        .iter()
        .any(|(_, message)| matches!(message, ServerMessage::GameOver { .. }))
        || heard
            .iter()
            .filter(|(_, message)| matches!(message, ServerMessage::Events(_)))
            .count()
            >= BATCHES
}

/// Plays a game with the server's default pace but `dwell`: both seats are bots that answer after a pause (seat 0
/// attacks), and `holder` is the one the other seat is watching. It ends with the game, after [`BATCHES`] batches or
/// after a minute.
async fn play(setup: GameSetup, holder: usize, dwell: Dwell) -> Run {
    play_with(setup, holder, dwell, [attacking, passive], THINKING_MS).await
}

/// [`play`] with the answers of the two seats given (what they do with each decision they are sent) and how long each
/// takes to give them.
async fn play_with(
    setup: GameSetup,
    holder: usize,
    dwell: Dwell,
    brains: [fn(&Decision) -> Answer; 2],
    thinking: [[u64; 8]; 2],
) -> Run {
    play_requesting(setup, holder, dwell, brains, thinking, &[]).await
}

/// [`play_with`] where the holder sends `requests` in the lobby, before the seats say they are ready.
async fn play_requesting(
    setup: GameSetup,
    holder: usize,
    dwell: Dwell,
    brains: [fn(&Decision) -> Answer; 2],
    thinking: [[u64; 8]; 2],
    requests: &[ClientMessage],
) -> Run {
    let since = Instant::now();
    let store = MemoryStore::new();
    let config = GameConfig {
        pace: Pace {
            dwell,
            ..Pace::default()
        },
        ..roomy()
    };
    let handle = spawn_game_with(game_id(1), setup, store.clone(), config).unwrap();
    let mut tapes = Vec::new();
    for (n, think) in thinking.iter().enumerate() {
        let inbox = handle.join(seat(n)).await.unwrap();
        let think = think
            .iter()
            .map(|pause| Duration::from_millis(*pause))
            .collect();
        tapes.push(Tape::play(
            inbox,
            since,
            handle.clone(),
            seat(n),
            think,
            brains[n],
        ));
    }
    for request in requests {
        handle.send(seat(holder), request.clone()).await.unwrap();
    }
    for n in 0..2 {
        handle.send(seat(n), ClientMessage::Ready).await.unwrap();
    }
    let watcher = 1 - holder;
    while since.elapsed() < Duration::from_mins(1) && !finished(&tapes[watcher]) {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let status = handle.status().await.unwrap();
    let mut others = Vec::new();
    let mut held = Vec::new();
    for (n, tape) in tapes.into_iter().enumerate() {
        let heard = tape.heard();
        tape.stop();
        if n == holder {
            held = heard;
        } else {
            others.push(cut(heard));
        }
    }
    Run {
        others,
        holder: held,
        log: store.load(game_id(1)).await.unwrap(),
        hash: status.state_hash,
    }
}

/// `heard` up to the end of the game, or up to and including its [`BATCHES`]th batch.
fn cut(heard: Vec<Taped>) -> Vec<Taped> {
    let mut batches = 0;
    let mut kept = Vec::new();
    for (at, message) in heard {
        let over = matches!(message, ServerMessage::GameOver { .. });
        batches += usize::from(matches!(message, ServerMessage::Events(_)));
        kept.push((at, message));
        if over || batches == BATCHES {
            break;
        }
    }
    kept
}

/// The messages of `heard` as they are on the wire, without when they arrived.
///
/// The turn times are wall time at the send, as the arrival is, so they go with it (`gaps` holds the arrival).
fn told(heard: &[Taped]) -> Vec<ServerMessage> {
    heard
        .iter()
        .map(|(_, message)| common::without_turn_time(message.clone()))
        .collect()
}

/// The kinds of message in `heard`, in order.
fn kinds(heard: &[Taped]) -> Vec<String> {
    heard.iter().map(|(_, message)| kind(message)).collect()
}

/// Where each batch in `heard` starts in the log, how many events it holds and where the game stood after it.
fn boundaries(heard: &[Taped]) -> Vec<(u64, usize, (u32, Step))> {
    heard
        .iter()
        .filter_map(|(_, message)| match message {
            ServerMessage::Events(batch) => Some((
                batch.from_seq,
                batch.events.len(),
                (batch.table.turn.number, batch.table.turn.step),
            )),
            _ => None,
        })
        .collect()
}

/// Milliseconds between each batch in `heard` and the one before it.
fn gaps(heard: &[Taped]) -> Vec<u64> {
    let arrivals: Vec<u64> = heard
        .iter()
        .filter(|(_, message)| matches!(message, ServerMessage::Events(_)))
        .map(|(at, _)| ms(*at))
        .collect();
    arrivals.windows(2).map(|pair| pair[1] - pair[0]).collect()
}

/// The wait the server's default dwell draws from, in milliseconds: the range every batch has to arrive in.
fn dwell_range() -> std::ops::RangeInclusive<u64> {
    let (shortest, longest) = Dwell::DEFAULT.range();
    ms(shortest)..=ms(longest)
}

/// What an observer may be sent while it waits: a `Welcome`, the lobby before the game, the game's events, its end and
/// the decisions of its own (which depend on its own hand only: what it is told must be the same in both games), and the
/// presence of the other seats (public: a client that went once the game ended, the same in both games) and who the game
/// waits for (`Deciding`, the same for a seat that can act and one the table passes for). Anything else
/// (`Yielding`, `Stops`, `FullControl`, a snapshot, an error) can depend on somebody else's hand.
// `TakeBackOffer` is about the seat's own last action; the other seats' answers end it the same way in both games.
// `GoBackOffer` is about the seat's own passes and the events since; other people's passes never change it, so
// it is the same in both games.
// `DeckPictures` is told as the game starts and as cards are met; `CardsSeen` counts what everybody saw. Neither says
// where an unseen card is, and `told` holds both to the same words in both games.
const MAY_BE_SENT: [&str; 11] = [
    "Welcome",
    "Lobby",
    "Events",
    "GameOver",
    "Decision",
    "Presence",
    "Deciding",
    "TakeBackOffer",
    "GoBackOffer",
    "DeckPictures",
    "CardsSeen",
];

/// Everything that differs between what the seats that do not hold the card were sent in the two games, and everything
/// they were sent that could depend on the hand; empty when the table cannot tell the games apart.
fn differences(with_a_play: &Run, without: &Run) -> Vec<String> {
    let mut found = Vec::new();
    for (n, (a, b)) in with_a_play.others.iter().zip(&without.others).enumerate() {
        if kinds(a) != kinds(b) {
            found.push(format!(
                "seat {n}: the messages it is sent differ: {:?} against {:?}",
                kinds(a),
                kinds(b)
            ));
        }
        if boundaries(a) != boundaries(b) {
            found.push(format!(
                "seat {n}: the batches differ: {:?} against {:?}",
                boundaries(a),
                boundaries(b)
            ));
        }
        if told(a) != told(b) {
            found.push(format!("seat {n}: it is told different things"));
        }
        for (label, heard) in [("with a play", a), ("without one", b)] {
            for gap in gaps(heard) {
                if !dwell_range().contains(&gap) {
                    found.push(format!(
                        "seat {n}, {label}: a batch came {gap} ms after the one before"
                    ));
                }
            }
            for sent in kinds(heard) {
                if !MAY_BE_SENT.contains(&sent.as_str()) {
                    found.push(format!("seat {n}, {label}: it was sent a {sent}"));
                }
            }
        }
    }
    found
}

/// The windows the holder was asked about, as whether it could act at each.
fn asked(run: &Run) -> Vec<bool> {
    run.holder
        .iter()
        .filter_map(|(_, message)| match message {
            ServerMessage::Decision { decision, .. } => match &decision.kind {
                DecisionKind::Priority(options) => Some(options.can_act),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// Whether the game ended in what `run`'s other seats were sent.
fn ended(run: &Run) -> bool {
    run.others.iter().all(|heard| {
        heard
            .iter()
            .any(|(_, message)| matches!(message, ServerMessage::GameOver { .. }))
    })
}

#[rstest]
#[case::the_attacker_holds_the_card_and_the_other_seat_can_act(0, true)]
#[case::the_attacker_holds_the_card_and_the_other_seat_is_idle(0, false)]
#[case::the_defender_holds_the_card_and_the_other_seat_can_act(1, true)]
#[case::the_defender_holds_the_card_and_the_other_seat_is_idle(1, false)]
#[tokio::test(start_paused = true)]
async fn the_table_cannot_tell_a_seat_with_a_play_from_one_without_in_combat(
    #[case] holder: usize,
    #[case] other_can_act: bool,
) {
    assert!(
        THINKING_MS
            .iter()
            .flatten()
            .all(|pause| dwell_range().contains(pause)),
        "the bots think as long as a dwell lasts, or the pause alone would give them away"
    );
    let hands = |card| combat(holder, card, other_can_act);
    let with_a_play = play(hands(Card::Castable), holder, Dwell::DEFAULT).await;
    let without = play(hands(Card::Unaffordable), holder, Dwell::DEFAULT).await;

    // What the other seat can see of the two games is nothing that tells them apart...
    assert_eq!(differences(&with_a_play, &without), Vec::<String>::new());

    // ...though the games differ in one hidden card and in nothing the log says...
    assert_eq!(with_a_play.log, without.log);
    assert_ne!(with_a_play.hash, without.hash);
    // ...so that the holder is asked in both of its windows (declare attackers and declare blockers) in one game and in
    // none in the other, and both games ran to the end.
    assert_eq!(asked(&with_a_play), [true, true]);
    assert_eq!(asked(&without), Vec::<bool>::new());
    assert!(
        ended(&with_a_play) && ended(&without),
        "the attack is lethal"
    );
    assert!(
        with_a_play.others[0]
            .iter()
            .filter(|(_, message)| matches!(message, ServerMessage::Events(_)))
            .count()
            >= 5,
        "the other seat was sent a batch for the attack and for each of the four windows"
    );
}

#[rstest]
#[case::the_attacker_holds_the_card(0)]
#[case::the_defender_holds_the_card(1)]
#[tokio::test(start_paused = true)]
async fn with_the_dwell_switched_off_the_same_comparison_finds_the_tell(#[case] holder: usize) {
    // MTG_DWELL_MS=0: an idle window is passed for at once, in the batch of the step before it.
    let with_a_play = play(combat(holder, Card::Castable, false), holder, Dwell::OFF).await;
    let without = play(
        combat(holder, Card::Unaffordable, false),
        holder,
        Dwell::OFF,
    )
    .await;

    let found = differences(&with_a_play, &without);
    assert!(
        found
            .iter()
            .any(|difference| difference.contains("batches differ")),
        "the pace tells the games apart without a dwell: {found:?}"
    );
    assert!(
        found
            .iter()
            .any(|difference| difference.contains("messages it is sent differ")),
        "and so does the stream of messages: {found:?}"
    );
}

/// A bot that casts whatever it can (at seat 1 when it can aim there, else at the first target, paying automatically)
/// and answers passively otherwise.
fn casting(decision: &Decision) -> Answer {
    match &decision.kind {
        DecisionKind::Priority(options) => Answer::Priority(match options.castable.first() {
            Some(spell) => PriorityAction::CastSpell(*spell),
            None => PriorityAction::Pass,
        }),
        DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
        DecisionKind::ChooseTargets(options) => {
            let foe = options
                .legal
                .iter()
                .copied()
                .find(|target| matches!(target, Target::Player(p) if p.index() == 1));
            let first = options.legal.iter().copied().take(options.min as usize);
            Answer::ChooseTargets(TargetChoice::Targets(
                foe.map_or_else(|| first.collect(), |foe| vec![foe]),
            ))
        }
        _ => passive(decision),
    }
}

/// Seat 0 casts, in its first main phase of turn 2, a spell that makes its opponent lose the three life it has (with
/// `trigger`, a creature whose ability deals three damage to an opponent as it enters). The spell and, with `trigger`,
/// then the ability it sets off wait on the stack in the windows of seat 1, and the last of them ends the game. Seat 1
/// holds the card the two games differ by.
fn stack_game(card: Card, trigger: bool) -> GameSetup {
    let spell = if trigger {
        let enters = aimed_at(
            ability(when::this_enters(), vec![damage(Ref::Target(0), 3)]),
            Targetable::Opponent,
        );
        creature_with("Drifter", vec![enters])
    } else {
        Arc::new(
            CardDefinition::new("Doom")
                .with_type(CardType::Instant)
                .with_mana_cost(ManaCost::default())
                .with_rules(Ability::Spell {
                    targets: Vec::new(),
                    effects: vec![Effect::LoseLife {
                        who: Ref::Opponents,
                        amount: Amount::Fixed(3),
                    }],
                }),
        )
    };
    quiet()
        .at(2, 0, Step::Main1)
        .hand(0, [spell])
        .hand(1, [trick(card)])
        .life(1, 3)
        .setup()
        .unwrap()
}

#[rstest]
#[case::a_spell_waits_on_the_stack(false, 1)]
#[case::a_spell_and_then_its_trigger_wait_on_the_stack(true, 2)]
#[tokio::test(start_paused = true)]
async fn the_table_cannot_tell_a_seat_with_a_play_from_one_without_while_a_spell_or_a_trigger_waits_on_the_stack(
    #[case] trigger: bool,
    #[case] windows: usize,
) {
    let brains: [fn(&Decision) -> Answer; 2] = [casting, passive];
    let with_a_play = play_with(
        stack_game(Card::Castable, trigger),
        1,
        Dwell::DEFAULT,
        brains,
        STACK_THINKING_MS,
    )
    .await;
    let without = play_with(
        stack_game(Card::Unaffordable, trigger),
        1,
        Dwell::DEFAULT,
        brains,
        STACK_THINKING_MS,
    )
    .await;

    // Seat 0, which cast the spell, cannot tell what seat 1 held in the windows over the stack...
    assert_eq!(differences(&with_a_play, &without), Vec::<String>::new());
    // ...though the games differ in one hidden card and in nothing the log says...
    assert_eq!(with_a_play.log, without.log);
    assert_ne!(with_a_play.hash, without.hash);
    // ...so that seat 1 is asked in each of its windows over the spell or the trigger in one game and in none in the
    // other.
    assert_eq!(asked(&with_a_play), vec![true; windows]);
    assert_eq!(asked(&without), Vec::<bool>::new());
    let cast = with_a_play
        .log
        .iter()
        .any(|e| matches!(e, Event::SpellCast { .. }));
    let triggered = with_a_play
        .log
        .iter()
        .any(|e| matches!(e, Event::AbilityPutOnStack(put) if put.cause.is_some()));
    assert!(cast && triggered == trigger, "the games used the stack");
}

/// Seat 1 can draw a card with its Mind Stone in both games and loses nothing by waiting, so with the card it cannot
/// cast it is passed for at the spell of seat 0, after the wait it would take to answer with the one it can.
#[tokio::test(start_paused = true)]
async fn a_seat_that_is_not_stopped_for_its_waiting_draw_looks_like_one_that_thinks() {
    let game = |card| {
        let healing = CardDefinition::new("Balm")
            .with_type(CardType::Instant)
            .with_mana_cost(ManaCost::default())
            .with_rules(Ability::Spell {
                targets: Vec::new(),
                effects: vec![gain_life(3)],
            });
        let stone = mtg_testkit::corpus::card("Mind Stone").unwrap();
        quiet()
            .at(2, 0, Step::Main1)
            .hand(0, [Arc::new(healing)])
            .hand(1, [trick(card)])
            .battlefield(1, [ready(stone), ready(forest())])
            .setup()
            .unwrap()
    };
    let brains: [fn(&Decision) -> Answer; 2] = [casting, passive];
    let run = |card| play_with(game(card), 1, Dwell::DEFAULT, brains, STACK_THINKING_MS);
    let with_a_play = run(Card::Castable).await;
    let without = run(Card::Unaffordable).await;
    assert_eq!(differences(&with_a_play, &without), Vec::<String>::new());
    assert_eq!(asked(&with_a_play).len(), asked(&without).len() + 1);
}

/// What the caster of [`own_spell_game`] holds beside the spell it casts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// A free instant that counters a spell.
    Response,
    /// A free instant that gains life: a play, and no response to its own spell.
    Play,
    /// A card it cannot cast.
    Nothing,
}

/// Seat 0 casts, in its first main phase of turn 2, a sorcery that takes the last life of seat 1 or, with `trigger`, a
/// creature whose ability does so as it enters, and holds `held` and a creature that is castable over an empty stack.
fn own_spell_game(held: Held, trigger: bool) -> GameSetup {
    let free = |name: &str, kind, targets, effects| {
        let card = CardDefinition::new(name)
            .with_type(kind)
            .with_mana_cost(ManaCost::default());
        Arc::new(card.with_rules(Ability::Spell { targets, effects }))
    };
    let doom = Effect::LoseLife {
        who: Ref::Opponents,
        amount: Amount::Fixed(3),
    };
    let spell = if trigger {
        creature_with("Drifter", vec![ability(when::this_enters(), vec![doom])])
    } else {
        free("Doom", CardType::Sorcery, Vec::new(), vec![doom])
    };
    let held = match held {
        Held::Response => {
            // Under the name of the other cards: deck lists are open, so another name would tell the games apart.
            let mut pact = (*mtg_testkit::corpus::card("Pact of Negation").unwrap()).clone();
            pact.name = "Trick".into();
            Arc::new(pact)
        }
        Held::Play => free("Trick", CardType::Instant, Vec::new(), vec![gain_life(3)]),
        Held::Nothing => trick(Card::Unaffordable),
    };
    quiet()
        .at(2, 0, Step::Main1)
        .hand(0, [spell, free_creature("Idler", 1, 1), held])
        .life(1, 3)
        .setup()
        .unwrap()
}

/// A bot that casts its first card over an empty stack, where its creature can be cast as well, and passes over its own
/// spell or ability.
fn casting_once(decision: &Decision) -> Answer {
    match &decision.kind {
        DecisionKind::Priority(options) if options.castable.len() < 2 => {
            Answer::Priority(PriorityAction::Pass)
        }
        _ => casting(decision),
    }
}

/// The games of [`own_spell_game`] with these two hands, the caster with this level of stack stops.
async fn own_spell_games(
    hands: [Held; 2],
    trigger: bool,
    level: StackStops,
    dwell: Dwell,
) -> [Run; 2] {
    let choices = AutoChoices {
        stack_stops: level,
        ..AutoChoices::default()
    };
    let requests = [ClientMessage::AutoChoices { choices }];
    let brains: [fn(&Decision) -> Answer; 2] = [casting_once, passive];
    let play = |held| {
        let setup = own_spell_game(held, trigger);
        play_requesting(setup, 0, dwell, brains, STACK_THINKING_MS, &requests)
    };
    [play(hands[0]).await, play(hands[1]).await]
}

/// How often the holder was asked over its own spell or ability: every priority question but the one it cast at.
fn asked_over_its_own(run: &Run) -> usize {
    asked(run).len() - 1
}

#[rstest]
#[tokio::test(start_paused = true)]
async fn the_table_cannot_tell_who_has_no_response_to_an_own_spell_or_ability(
    #[values(
        [Held::Response, Held::Play],
        [Held::Response, Held::Nothing],
        [Held::Play, Held::Nothing]
    )]
    hands: [Held; 2],
    #[values(false, true)] trigger: bool,
    #[values(StackStops::Answerable, StackStops::All)] level: StackStops,
) {
    let runs = own_spell_games(hands, trigger, level, Dwell::DEFAULT).await;
    assert_eq!(differences(&runs[0], &runs[1]), Vec::<String>::new());
    assert_eq!(runs[0].log, runs[1].log);
    assert_ne!(runs[0].hash, runs[1].hash);
    assert!(runs.iter().all(ended), "the spell ends the game");
    let windows = 1 + usize::from(trigger);
    for (run, held) in runs.iter().zip(hands) {
        let expected = match (held, level) {
            // It counters the spell and finds nothing to counter once the ability waits alone.
            (Held::Response, _) => 1,
            (Held::Play, StackStops::All) => windows,
            (Held::Play | Held::Nothing, _) => 0,
        };
        assert_eq!(asked_over_its_own(run), expected, "{held:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn with_the_dwell_switched_off_the_same_comparison_finds_who_has_no_response() {
    let hands = [Held::Response, Held::Play];
    let runs = own_spell_games(hands, false, StackStops::Answerable, Dwell::OFF).await;
    let found = differences(&runs[0], &runs[1]);
    assert!(
        found
            .iter()
            .any(|difference| difference.contains("batches differ")),
        "the pace tells the games apart without a dwell: {found:?}"
    );
}

/// `run` as far as the batch that ends turn `number`, that one included.
fn through_turn(mut run: Run, number: u32) -> Run {
    for heard in &mut run.others {
        let next = heard.iter().position(|(_, message)| {
            matches!(message, ServerMessage::Events(batch) if batch.table.turn.number > number)
        });
        heard.truncate(next.expect("the turn ends") + 1);
    }
    run
}

/// Seat 1 lives through the attack and can draw a card with its Mind Stone after it as well, so with the card it
/// cannot cast it is passed for until the turn is over, after the wait it would take to answer with the one it can.
#[tokio::test(start_paused = true)]
async fn a_seat_that_is_not_stopped_at_an_attack_for_its_waiting_draw_looks_like_one_that_thinks() {
    let game = |card| {
        let stone = mtg_testkit::corpus::card("Mind Stone").unwrap();
        quiet()
            .at(2, 0, Step::DeclareAttackers)
            .battlefield(0, [ready(free_creature("Raider", 2, 2))])
            .hand(1, [trick(card)])
            .battlefield(1, [ready(stone), ready(forest())])
            .setup()
            .unwrap()
    };
    let with_a_play = play(game(Card::Castable), 1, Dwell::DEFAULT).await;
    let without = play(game(Card::Unaffordable), 1, Dwell::DEFAULT).await;
    assert!(asked(&with_a_play).len() > asked(&without).len());
    let [with_a_play, without] = [with_a_play, without].map(|run| through_turn(run, 2));
    assert_eq!(differences(&with_a_play, &without), Vec::<String>::new());
}

#[rstest]
#[case::a_spell_waits_on_the_stack(false)]
#[case::a_spell_and_then_its_trigger_wait_on_the_stack(true)]
#[tokio::test(start_paused = true)]
async fn with_the_dwell_switched_off_the_same_comparison_finds_the_tell_over_the_stack(
    #[case] trigger: bool,
) {
    let brains: [fn(&Decision) -> Answer; 2] = [casting, passive];
    let with_a_play = play_with(
        stack_game(Card::Castable, trigger),
        1,
        Dwell::OFF,
        brains,
        STACK_THINKING_MS,
    )
    .await;
    let without = play_with(
        stack_game(Card::Unaffordable, trigger),
        1,
        Dwell::OFF,
        brains,
        STACK_THINKING_MS,
    )
    .await;
    let found = differences(&with_a_play, &without);
    assert!(
        found
            .iter()
            .any(|difference| difference.contains("batches differ")),
        "the pace tells the games apart without a dwell: {found:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_seats_own_main_phase_with_an_empty_stack_is_not_hidden() {
    // A seat that can act is asked there, so the other seat waits for it; one that cannot is passed for at once. The
    // dwell leaves that window alone: a land or a spell played there is in plain sight anyway.
    let with_a_play = play(own_main(Card::Castable), 0, Dwell::DEFAULT).await;
    let without = play(own_main(Card::Unaffordable), 0, Dwell::DEFAULT).await;

    let found = differences(&with_a_play, &without);
    assert!(
        found
            .iter()
            .any(|difference| difference.contains("batches differ")),
        "the hand shows in the pace of the own main phase: {found:?}"
    );
}

#[rstest]
#[case::the_attacker_clicks_and_the_other_seat_can_act(0, true)]
#[case::the_attacker_clicks_and_the_other_seat_is_idle(0, false)]
#[case::the_defender_clicks_and_the_other_seat_can_act(1, true)]
#[case::the_defender_clicks_and_the_other_seat_is_idle(1, false)]
#[tokio::test(start_paused = true)]
async fn a_click_on_an_instant_while_passing_asks_the_seat_whether_it_can_act_or_not_and_the_table_cannot_tell(
    #[case] holder: usize,
    #[case] other_can_act: bool,
) {
    // The web client asks for the next window (`NextWindow`) when an instant in hand is clicked with no decision open.
    let click = [ClientMessage::FullControl {
        mode: FullControlMode::NextWindow,
    }];
    let brains = [attacking, passive];
    let game = |card| combat(holder, card, other_can_act);
    let with_a_play = play_requesting(
        game(Card::Castable),
        holder,
        Dwell::DEFAULT,
        brains,
        THINKING_MS,
        &click,
    )
    .await;
    let without = play_requesting(
        game(Card::Unaffordable),
        holder,
        Dwell::DEFAULT,
        brains,
        THINKING_MS,
        &click,
    )
    .await;

    assert_eq!(differences(&with_a_play, &without), Vec::<String>::new());
    assert_eq!(with_a_play.log, without.log);
    // The click asks the holder at its next window in both games, a card it can cast or not; after that pass the
    // default windows rule again.
    assert_eq!(asked(&with_a_play), [true, true]);
    assert_eq!(asked(&without), [false]);
    assert!(ended(&with_a_play) && ended(&without));
}

/// A stop `seat 0` sets at its own second main phase.
fn second_main(keep: bool) -> ClientMessage {
    stop(StopSide::Own, Step::Main2, keep)
}

fn stop(side: StopSide, step: Step, keep: bool) -> ClientMessage {
    ClientMessage::SetStop {
        side,
        step,
        on: true,
        keep,
    }
}

/// The wish to skip stops with nothing new to do.
fn skips() -> ClientMessage {
    ClientMessage::AutoChoices {
        choices: AutoChoices {
            skip_idle: true,
            ..AutoChoices::default()
        },
    }
}

/// An attack seat 1 lives through: the second main phase of seat 0 comes after something happened.
fn attack_and_after(holder: usize, card: Card) -> GameSetup {
    quiet()
        .at(2, 0, Step::DeclareAttackers)
        .battlefield(0, [ready(free_creature("Raider", 2, 2))])
        .hand(holder, [trick(card)])
        .setup()
        .unwrap()
}

/// With the choice on, a lasting stop asks a seat that can act and waits out the dwell for one that cannot.
#[rstest]
#[case::its_second_main_phase(0, StopSide::Own, Step::Main2)]
#[case::its_combat_damage(0, StopSide::Own, Step::CombatDamage)]
#[case::the_end_step_of_another_turn(1, StopSide::Opponent, Step::End)]
#[tokio::test(start_paused = true)]
async fn the_table_cannot_tell_who_could_act_at_a_lasting_stop_that_is_skipped(
    #[case] holder: usize,
    #[case] side: StopSide,
    #[case] step: Step,
) {
    let requests = [skips(), stop(side, step, true)];
    let game = |card, dwell| {
        let setup = attack_and_after(holder, card);
        let brains: [fn(&Decision) -> Answer; 2] = [attacking, passive];
        play_requesting(setup, holder, dwell, brains, THINKING_MS, &requests)
    };
    let with_a_play = game(Card::Castable, Dwell::DEFAULT).await;
    let without = game(Card::Unaffordable, Dwell::DEFAULT).await;
    assert!(asked(&with_a_play).iter().all(|can_act| *can_act));
    assert!(
        asked(&with_a_play).len() >= 3,
        "two of the combat and the stop"
    );
    assert_eq!(asked(&without), Vec::<bool>::new());
    // The batch that ends the turn comes as late as any, and runs on into a main phase, which hides nothing.
    let [with_a_play, without] = [with_a_play, without].map(|run| {
        let mut run = through_turn(run, 2);
        for heard in &mut run.others {
            assert!(gaps(heard).iter().all(|gap| dwell_range().contains(gap)));
            heard.pop();
        }
        run
    });
    assert_eq!(differences(&with_a_play, &without), Vec::<String>::new());

    let bare = [
        game(Card::Castable, Dwell::OFF).await,
        game(Card::Unaffordable, Dwell::OFF).await,
    ];
    assert!(
        !differences(&bare[0], &bare[1]).is_empty(),
        "the dwell hides it"
    );
}

/// Seat 0 holds a free instant from its first main phase on and only passes. Its questions of that turn, by what it set.
#[rstest]
#[case::a_lasting_stop(&[], true, false, 2)]
#[case::the_choice_passes_the_quiet_one(&[skips()], true, false, 1)]
#[case::a_stop_for_this_turn_asks(&[skips()], false, false, 2)]
#[case::an_attack_held_back_asks(&[skips()], true, true, 2)]
#[tokio::test(start_paused = true)]
async fn a_quiet_second_main_phase_is_asked_for_by_a_stop_for_this_turn(
    #[case] choices: &[ClientMessage],
    #[case] keep: bool,
    #[case] creature: bool,
    #[case] questions: usize,
) {
    let mut setup = quiet()
        .at(2, 0, Step::Main1)
        .hand(0, [trick(Card::Castable)]);
    if creature {
        setup = setup.battlefield(0, [ready(free_creature("Raider", 2, 2))]);
    }
    let requests: Vec<_> = choices.iter().cloned().chain([second_main(keep)]).collect();
    let brains: [fn(&Decision) -> Answer; 2] = [passive, passive];
    let run = play_requesting(
        setup.setup().unwrap(),
        0,
        Dwell::DEFAULT,
        brains,
        THINKING_MS,
        &requests,
    )
    .await;
    let mains = run
        .holder
        .iter()
        .take_while(|(_, message)| {
            !matches!(message, ServerMessage::Events(batch) if batch.table.turn.number > 2)
        })
        .filter(|(_, message)| {
            matches!(message, ServerMessage::Decision { decision, .. }
                if matches!(decision.kind, DecisionKind::Priority(_)))
        })
        .count();
    assert_eq!(mains, questions);
}

/// Seat 0 casts a 2/2 for {G} or {R} from a Forest and a Mountain with a {G} instant beside it, and a second one: for {R},
/// so that either land costs it a card, or for {W}, which it cannot cast at all.
fn payment_game(hangs: bool) -> GameSetup {
    let either = creature_costing(
        "Bear",
        &[ManaSymbol::Hybrid(Color::Red, Color::Green)],
        2,
        2,
    );
    let second = if hangs { Color::Red } else { Color::White };
    quiet()
        .at(2, 0, Step::Main1)
        .battlefield(0, [ready(forest()), ready(mountain())])
        .hand(
            0,
            [
                either,
                instant("Growth", 0, &[Color::Green]),
                instant("Second", 0, &[second]),
            ],
        )
        .setup()
        .unwrap()
}

/// The two games of [`payment_game`] up to the batch that holds the cast, and how long the other seat waited for it from
/// the moment the payment was all that was missing: in the first the seat is asked, in the second the table pays.
async fn payments(dwell: Dwell) -> [(Vec<Taped>, u64, usize); 2] {
    let choices = AutoChoices {
        pay_settled: true,
        ..AutoChoices::default()
    };
    let requests = [ClientMessage::AutoChoices { choices }];
    let brains: [fn(&Decision) -> Answer; 2] = [casting, passive];
    let mut games = Vec::new();
    for hangs in [true, false] {
        let setup = payment_game(hangs);
        let run = play_requesting(setup, 0, dwell, brains, STACK_THINKING_MS, &requests).await;
        let mut heard = run.others.into_iter().next().unwrap();
        let cast = heard.iter().position(|(_, message)| {
            matches!(message, ServerMessage::Events(_))
                && serde_json::to_string(message)
                    .unwrap()
                    .contains("SpellCast")
        });
        heard.truncate(cast.expect("the spell was cast") + 1);
        let waits = heard.iter().rev().find_map(|(at, message)| match message {
            ServerMessage::Deciding { seats } if seats.iter().any(|one| one.seat == seat(0)) => {
                Some(ms(*at))
            }
            _ => None,
        });
        // Who decides is told at the priority before the cast, which seat 0 answers after its first thinking time.
        let since = waits.expect("the table is told who decides") + STACK_THINKING_MS[0][0];
        let wait = ms(heard.last().unwrap().0) - since;
        let asked = run
            .holder
            .iter()
            .take_while(|(at, _)| *at <= heard.last().unwrap().0);
        let asked = asked.filter(|(_, message)| {
            matches!(message, ServerMessage::Decision { decision, .. } if matches!(decision.kind, DecisionKind::PayMana(_)))
        });
        let asked = asked.count();
        games.push((heard, wait, asked));
    }
    games.try_into().unwrap()
}

/// A hand that hangs on the payment has the seat asked, and one that does not has the table pay: the other seat is told
/// the same and waits as long as a person takes, either way.
#[tokio::test(start_paused = true)]
async fn the_table_cannot_tell_whether_a_hand_hung_on_a_payment() {
    let [hung, free] = payments(Dwell::DEFAULT).await;
    assert_eq!(
        (hung.2, free.2),
        (1, 0),
        "asked in one game, paid for in the other"
    );
    assert_eq!(kinds(&hung.0), kinds(&free.0));
    assert_eq!(boundaries(&hung.0), boundaries(&free.0));
    for wait in [hung.1, free.1] {
        assert!(dwell_range().contains(&wait), "paid after {wait} ms");
    }
    let [_, bare] = payments(Dwell::OFF).await;
    assert!(!dwell_range().contains(&bare.1), "the dwell hides it");
}
