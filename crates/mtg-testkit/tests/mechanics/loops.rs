//! Goal: loops at tables of two to four seats with corpus cards (CR 104.4b, 732): a loop of mandatory actions that never ends is a draw for everyone still in the game, one that ends (a life drain) runs to the end of the game, a drain at a player who stays in the game without life is a draw, by itself or on the word of whoever aims it once no target was a way out, a loop driven by a choice ("may", a target, an activation, an attack with every creature of a name) is offered to its driver, who runs N iterations in one batch summed up by one event, a player who could respond is asked about a mandatory loop and may let it be a draw, a loop whose only choices are between equals (the order of equal triggers, which of equal legends stays) is a draw however they are made, and a third player can still respond once the batch is over; a loop offer survives a rebuild of the engine from the log, and a game taken up from its log anywhere in a loop comes to the same offer or the same draw.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use common::{name_of, pid};
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::Target;
use mtg_engine::choose::{CardsChoice, OptionChoice, TargetChoice, TriggersChoice, YesNoChoice};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, Decision, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::loops::{LoopAnswer, LoopOptions, LoopSummary};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event, GameResult, replay};
use mtg_testkit::cards::land;
use mtg_testkit::corpus::card;
use mtg_testkit::scenario::attached_to;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

/// Answers the table's questions with `policy`, passively where it has none, until a loop is offered, the game ends or
/// `limit` answers are given; returns the loop offer if one came.
fn play(
    driver: &mut Driver,
    limit: usize,
    mut policy: impl FnMut(&Driver, &Decision) -> Option<Answer>,
) -> Result<Option<(PlayerId, LoopOptions)>, ScriptError> {
    for _ in 0..limit {
        if driver.state().result().is_some() {
            return Ok(None);
        }
        let decision = driver.decision()?.clone();
        if let DecisionKind::Loop(options) = &decision.kind {
            return Ok(Some((decision.player, options.clone())));
        }
        let answer = policy(driver, &decision).unwrap_or_else(|| Driver::passive_answer(&decision));
        driver.answer(answer)?;
    }
    Ok(None)
}

fn tokens_named(driver: &Driver, name: &str) -> usize {
    let state = driver.state();
    state
        .zone(Zone::Battlefield)
        .iter()
        .filter(|id| name_of(state, **id) == name)
        .count()
}

fn summaries(events: &[Event]) -> Vec<LoopSummary> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::LoopRepeated(summary) => Some((**summary).clone()),
            _ => None,
        })
        .collect()
}

fn forests(count: usize) -> Vec<mtg_engine::PresetPermanent> {
    (0..count).map(|_| ready(land(Color::Green))).collect()
}

/// Seat 0 casts Polyraptor beside `damager` (Aether Flash deals 2 to each creature that enters; Where Ancients Tread
/// may deal 5 to any target); `responder` holds a Lightning Bolt with a Mountain.
fn polyraptor_table(seats: usize, damager: &str, responder: Option<usize>) -> Driver {
    let mut permanents = forests(8);
    permanents.push(ready(card(damager).unwrap()));
    let mut scenario = Scenario::new(seats)
        .hand(0, [card("Polyraptor").unwrap()])
        .battlefield(0, permanents);
    if let Some(seat) = responder {
        scenario = scenario
            .hand(seat, [card("Lightning Bolt").unwrap()])
            .battlefield(seat, [ready(land(Color::Red))]);
    }
    let mut driver = Driver::from_scenario(scenario).unwrap();
    driver.cast("Polyraptor").unwrap();
    driver
}

#[rstest]
fn a_mandatory_loop_that_never_ends_is_a_draw_for_everyone_still_in_the_game(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = polyraptor_table(seats, "Aether Flash", None);
    let offer = play(&mut driver, 400, |_, _| None)?;
    assert_eq!(offer, None, "no one has a choice, so no one is asked");
    assert_eq!(driver.state().result(), Some(GameResult::Draw));
    assert!(
        driver
            .state()
            .loop_draw()
            .is_some_and(|cards| cards.iter().any(|c| c == "Polyraptor"))
    );
    assert!((0..seats).all(|seat| driver.state().is_alive(pid(seat))));
    assert!(
        tokens_named(&driver, "Polyraptor") < 8,
        "found within a few cycles"
    );
    let events = driver.engine().events();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::LoopDrawn { .. }))
    );
    let replayed = replay(driver.engine().setup(), events).unwrap();
    assert_eq!(replayed.state_hash(), driver.state().state_hash());
    Ok(())
}

#[rstest]
fn a_player_who_could_respond_is_asked_and_may_let_the_loop_be_a_draw(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let responder = seats - 1;
    let mut driver = polyraptor_table(seats, "Aether Flash", Some(responder));
    let (asked, options) = play(&mut driver, 400, |_, _| None)?.expect("the responder is asked");
    assert_eq!(asked, pid(responder));
    assert!(options.mandatory && options.can_draw && !options.bounded);
    assert_eq!(options.asked, 0);
    driver.answer(Answer::Loop(LoopAnswer::Stop))?;
    // Played on by hand, the loop comes round again and is offered again.
    let (again, options) = play(&mut driver, 400, |_, _| None)?.expect("asked again");
    assert_eq!((again, options.asked), (pid(responder), 1));
    driver.answer(Answer::Loop(LoopAnswer::Draw))?;
    assert_eq!(driver.state().result(), Some(GameResult::Draw));
    Ok(())
}

/// The newest Polyraptor is Where Ancients Tread's target; its "may" is yes while `yes` holds.
fn tread(driver: &Driver, decision: &Decision, yes: bool) -> Option<Answer> {
    match &decision.kind {
        DecisionKind::ChooseTargets(options) => {
            let newest = options
                .legal
                .iter()
                .filter_map(|target| match target {
                    Target::Object(object)
                        if name_of(driver.state(), object.id) == "Polyraptor" =>
                    {
                        Some(*target)
                    }
                    _ => None,
                })
                .max_by_key(|target| match target {
                    Target::Object(object) => object.id,
                    Target::Player(_) => ObjectId(0),
                })?;
            Some(Answer::ChooseTargets(TargetChoice::Targets(vec![newest])))
        }
        DecisionKind::YesNo(_) => Some(Answer::YesNo(YesNoChoice(yes))),
        _ => None,
    }
}

#[rstest]
fn a_may_loop_is_offered_to_its_driver_and_runs_the_number_chosen_in_one_batch(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = polyraptor_table(seats, "Where Ancients Tread", None);
    let (asked, options) = play(&mut driver, 400, |d, decision| tread(d, decision, true))?
        .expect("the driver is asked");
    assert_eq!(asked, pid(0));
    assert!(!options.mandatory && !options.can_draw && !options.bounded);
    for name in ["Polyraptor", "Where Ancients Tread"] {
        assert!(options.cards.iter().any(|card| card == name), "{name}");
    }
    assert!(options.max >= 1000);
    let before = driver.engine().events().len();
    let events = driver.answer(Answer::Loop(LoopAnswer::Repeat(1000)))?;
    let summary = summaries(&events).pop().expect("one summary");
    assert_eq!(summary.player, Some(pid(0)));
    assert_eq!(
        summary.iterations, 1000,
        "a loop that stays small runs the thousand"
    );
    let made: u32 = summary
        .total
        .tokens
        .iter()
        .filter(|t| t.name == "Polyraptor")
        .map(|t| t.count)
        .sum();
    assert_eq!(made, 1000);
    assert_eq!(
        summary.events as usize,
        driver.engine().events().len() - before - 1
    );
    // Normal play resumes at the loop's start; the driver says no and the loop ends.
    let offer = play(&mut driver, 40, |d, decision| tread(d, decision, false))?;
    assert_eq!(offer, None);
    assert_eq!(driver.state().stack(), &[] as &[ObjectId]);
    assert_eq!(tokens_named(&driver, "Polyraptor"), 1);
    let replayed = replay(driver.engine().setup(), driver.engine().events()).unwrap();
    assert_eq!(replayed.state_hash(), driver.state().state_hash());
    Ok(())
}

#[rstest]
fn a_life_drain_loop_is_no_draw_and_ends_with_the_game(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut permanents: Vec<_> = (0..3).map(|_| ready(land(Color::White))).collect();
    permanents.push(ready(card("Sanguine Bond").unwrap()));
    permanents.push(ready(card("Exquisite Blood").unwrap()));
    let mut scenario = Scenario::new(seats)
        .hand(0, [card("Renewed Faith").unwrap()])
        .battlefield(0, permanents);
    for seat in 1..seats {
        scenario = scenario.life(seat, 300);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("Renewed Faith")?;
    let mut offers = 0;
    while driver.state().result().is_none() {
        match play(&mut driver, 2000, |_, _| None)? {
            Some((asked, options)) => {
                assert_eq!(asked, pid(0), "the controller chooses the targets");
                assert!(options.bounded && !options.can_draw && !options.mandatory);
                offers += 1;
                driver.answer(Answer::Loop(LoopAnswer::Repeat(options.max)))?;
            }
            None => break,
        }
    }
    assert_eq!(driver.state().result(), Some(GameResult::Winner(pid(0))));
    assert!(driver.state().loop_draw().is_none());
    let ran = summaries(driver.engine().events());
    assert!(!ran.is_empty(), "the loop runs as a shortcut");
    if seats == 2 {
        assert_eq!(
            offers, 0,
            "one opponent: every target is forced, so the loop runs by itself"
        );
        assert_eq!(ran[0].player, None);
    } else {
        assert!(offers >= 1);
    }
    Ok(())
}

/// Seat 0 gains life with a drain that feeds itself; seat 1 has `keeper`, which keeps its player in the game without life.
fn drain_table(seats: usize, keeper: &str) -> Driver {
    let mut permanents: Vec<_> = (0..3).map(|_| ready(land(Color::White))).collect();
    permanents.push(ready(card("Sanguine Bond").unwrap()));
    permanents.push(ready(card("Exquisite Blood").unwrap()));
    let scenario = Scenario::new(seats)
        .hand(0, [card("Renewed Faith").unwrap()])
        .battlefield(0, permanents)
        .battlefield(1, [ready(card(keeper).unwrap())]);
    let mut driver = Driver::from_scenario(scenario).unwrap();
    driver.cast("Renewed Faith").unwrap();
    driver
}

/// Aims every target at `seat`.
fn aimed(seat: usize) -> impl FnMut(&Driver, &Decision) -> Option<Answer> {
    move |_, decision| match &decision.kind {
        DecisionKind::ChooseTargets(_) => Some(Answer::ChooseTargets(TargetChoice::Targets(vec![
            Target::Player(pid(seat)),
        ]))),
        _ => None,
    }
}

#[rstest]
fn a_life_drain_loop_at_a_player_who_cannot_lose_is_a_draw(
    #[values("Herald of Eternal Dawn", "Darksteel Angel", "Phyrexian Unlife")] keeper: &str,
) -> Result<(), ScriptError> {
    let mut driver = drain_table(2, keeper);
    let offer = play(&mut driver, 4000, |_, _| None)?;
    assert_eq!(offer, None, "no one has a choice, so no one is asked");
    assert!(driver.state().player(pid(1)).unwrap().life() <= 0);
    assert_eq!(driver.state().result(), Some(GameResult::Draw));
    assert!(driver.engine().events().len() < 2_000, "found soon");
    let replayed = replay(driver.engine().setup(), driver.engine().events()).unwrap();
    assert_eq!(replayed.state_hash(), driver.state().state_hash());
    Ok(())
}

#[rstest]
#[case::goes_on(false)]
#[case::stops(true)]
fn a_drain_aimed_only_at_a_player_who_cannot_lose_may_be_called_a_draw(
    #[values(3, 4)] seats: usize,
    #[values("Herald of Eternal Dawn", "Phyrexian Unlife")] keeper: &str,
    #[case] stops: bool,
) -> Result<(), ScriptError> {
    let mut driver = drain_table(seats, keeper);
    for _ in 0..20 {
        let (asked, options) = play(&mut driver, 4000, aimed(1))?.expect("the driver is asked");
        assert_eq!(asked, pid(0));
        if options.can_draw {
            assert!(!options.bounded && options.asked >= 5, "{options:?}");
            driver.answer(Answer::Loop(LoopAnswer::Draw))?;
            assert_eq!(driver.state().result(), Some(GameResult::Draw));
            return Ok(());
        }
        let times = if options.bounded {
            100.min(options.max)
        } else {
            1
        };
        driver.answer(Answer::Loop(if stops {
            LoopAnswer::Stop
        } else {
            LoopAnswer::Repeat(times)
        }))?;
    }
    panic!("no draw was offered");
}

#[rstest]
fn a_drain_first_aimed_at_those_who_can_lose_ends_in_a_draw_with_the_one_who_cannot(
    #[values(3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = drain_table(seats, "Herald of Eternal Dawn");
    for target in (2..seats).chain([1]) {
        while driver.state().is_alive(pid(target)) && driver.state().result().is_none() {
            let Some((_, options)) = play(&mut driver, 4000, |d, decision| {
                d.state()
                    .is_alive(pid(target))
                    .then(|| aimed(target)(d, decision))?
            })?
            else {
                break;
            };
            let all = options.max.max(1);
            driver.answer(Answer::Loop(LoopAnswer::Repeat(all)))?;
        }
    }
    assert!((2..seats).all(|seat| !driver.state().is_alive(pid(seat))));
    assert!(driver.state().is_alive(pid(1)));
    assert_eq!(driver.state().result(), Some(GameResult::Draw));
    Ok(())
}

/// Seat 0 activates Kiki-Jiki at an empty stack, copying `creature`, whose copy untaps Kiki-Jiki.
fn kiki(kiki: ObjectId, creature: ObjectId) -> impl FnMut(&Driver, &Decision) -> Option<Answer> {
    move |driver, decision| match &decision.kind {
        DecisionKind::Priority(options)
            if decision.player == pid(0) && driver.state().stack().is_empty() =>
        {
            options
                .abilities
                .iter()
                .find(|ability| ability.object == kiki)
                .map(|ability| Answer::Priority(PriorityAction::Activate(*ability)))
        }
        DecisionKind::ChooseTargets(options) => {
            let wanted = if options.source == kiki {
                creature
            } else {
                kiki
            };
            options
                .legal
                .iter()
                .find(|target| matches!(target, Target::Object(object) if object.id == wanted))
                .map(|target| Answer::ChooseTargets(TargetChoice::Targets(vec![*target])))
        }
        DecisionKind::YesNo(_) => Some(Answer::YesNo(YesNoChoice(true))),
        // Pestermite untaps.
        DecisionKind::ChooseOption(_) => Some(Answer::ChooseOption(OptionChoice(1))),
        _ => None,
    }
}

fn kiki_table(seats: usize, creature: &str, bolt: Option<usize>) -> (Driver, ObjectId, ObjectId) {
    let mut scenario = Scenario::new(seats).battlefield(
        0,
        [
            ready(card("Kiki-Jiki, Mirror Breaker").unwrap()),
            ready(card(creature).unwrap()),
        ],
    );
    if let Some(seat) = bolt {
        scenario = scenario
            .hand(seat, [card("Lightning Bolt").unwrap()])
            .battlefield(seat, [ready(land(Color::Red))]);
    }
    let driver = Driver::from_scenario(scenario).unwrap();
    let kiki = driver.id_of("Kiki-Jiki, Mirror Breaker").unwrap();
    let copied = driver.id_of(creature).unwrap();
    (driver, kiki, copied)
}

#[rstest]
fn the_controller_of_kiki_jiki_chooses_how_many_copies(
    #[values(2, 3, 4)] seats: usize,
    #[values("Pestermite", "Zealous Conscripts")] creature: &str,
) -> Result<(), ScriptError> {
    let (mut driver, kiki_id, copied) = kiki_table(seats, creature, None);
    let (asked, options) =
        play(&mut driver, 400, kiki(kiki_id, copied))?.expect("the controller is asked");
    assert_eq!(asked, pid(0));
    assert!(!options.mandatory && !options.bounded && !options.can_draw);
    let made: u32 = options.per_iteration.tokens.iter().map(|t| t.count).sum();
    assert_eq!(made, 1, "one copy an iteration");
    let before = tokens_named(&driver, creature);
    let events = driver.answer(Answer::Loop(LoopAnswer::Repeat(50)))?;
    assert_eq!(summaries(&events).pop().map(|s| s.iterations), Some(50));
    assert_eq!(tokens_named(&driver, creature), before + 50);
    // The batch ends at the start of the loop with priority, where the controller stops.
    assert!(matches!(driver.decision()?.kind, DecisionKind::Priority(_)));
    assert_eq!(driver.decision()?.player, pid(0));
    // Out of range: no iterations, more than the cap.
    let options = play(&mut driver, 400, kiki(kiki_id, copied))?
        .expect("offered again")
        .1;
    assert_eq!(options.asked, 1);
    for wrong in [0, options.max + 1] {
        assert!(
            driver
                .answer(Answer::Loop(LoopAnswer::Repeat(wrong)))
                .is_err()
        );
    }
    assert!(
        driver.answer(Answer::Loop(LoopAnswer::Draw)).is_err(),
        "a loop with a driver is no draw"
    );
    driver.answer(Answer::Loop(LoopAnswer::Stop))?;
    assert!(matches!(driver.decision()?.kind, DecisionKind::Priority(_)));
    let replayed = replay(driver.engine().setup(), driver.engine().events()).unwrap();
    assert_eq!(replayed.state_hash(), driver.state().state_hash());
    Ok(())
}

#[rstest]
fn a_third_player_responds_after_the_batch_and_breaks_the_loop(
    #[values(3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let (mut driver, kiki_id, pestermite) = kiki_table(seats, "Pestermite", Some(2));
    let (asked, _) =
        play(&mut driver, 400, kiki(kiki_id, pestermite))?.expect("the controller is asked");
    assert_eq!(
        asked,
        pid(0),
        "the driver is asked, not the player who could respond"
    );
    driver.answer(Answer::Loop(LoopAnswer::Repeat(10)))?;
    let mut policy = kiki(kiki_id, pestermite);
    let mut bolted = false;
    let offer = play(&mut driver, 400, |d, decision| {
        if let DecisionKind::PayMana(_) = &decision.kind
            && decision.player == pid(2)
        {
            return Some(Answer::PayMana(PayChoice::Auto));
        }
        if decision.player == pid(2)
            && !d.state().stack().is_empty()
            && !bolted
            && let DecisionKind::Priority(options) = &decision.kind
        {
            bolted = true;
            return options
                .castable
                .first()
                .map(|spell| Answer::Priority(PriorityAction::CastSpell(*spell)));
        }
        if let DecisionKind::ChooseTargets(_) = &decision.kind
            && decision.player == pid(2)
        {
            return Some(Answer::ChooseTargets(TargetChoice::Targets(vec![
                Target::Object(d.state().object(kiki_id).unwrap().reference()),
            ])));
        }
        if d.state().turn().number() > 1 {
            return None;
        }
        policy(d, decision)
    })?;
    assert!(
        offer.is_none(),
        "the loop is broken, so it is not offered again"
    );
    assert!(bolted);
    assert!(
        driver
            .state()
            .object(kiki_id)
            .is_none_or(|kiki| kiki.zone() != Zone::Battlefield)
    );
    Ok(())
}

/// A loop that makes a permanent each cycle runs to the work a shortcut may do (past 400 iterations of Kiki-Jiki with
/// Pestermite) and stops short of more, at two and four seats; the shortcut asks the passes along the way with a pass
/// alone, and the priority decision it ends on offers every option again.
#[rstest]
fn a_growing_loop_stops_at_the_work_a_shortcut_may_do(
    #[values(2, 4)] seats: usize,
    #[values(400, 1000)] asked: u32,
) -> Result<(), ScriptError> {
    let (mut driver, kiki_id, pestermite) = kiki_table(seats, "Pestermite", None);
    play(&mut driver, 400, kiki(kiki_id, pestermite))?.expect("the controller is asked");
    let before = tokens_named(&driver, "Pestermite");
    let events = driver.answer(Answer::Loop(LoopAnswer::Repeat(asked)))?;
    let ran = summaries(&events).pop().expect("one summary").iterations;
    if asked == 400 {
        assert_eq!(ran, 400);
    } else {
        assert!((400..asked).contains(&ran), "{ran} iterations");
    }
    assert_eq!(tokens_named(&driver, "Pestermite"), before + ran as usize);
    let DecisionKind::Priority(options) = &driver.decision()?.kind else {
        panic!("priority after the batch");
    };
    // Kiki-Jiki is named among the abilities, offered or held back, as only a full decision names it.
    let named = options
        .abilities
        .iter()
        .any(|ability| ability.object == kiki_id)
        || options
            .inactive
            .iter()
            .any(|held| held.ability.object == kiki_id);
    assert!(named, "{options:?}");
    Ok(())
}

/// An engine rebuilt from the log while a loop offer waits (a server restart) asks the same question, and each answer
/// runs on it as on the engine that never stopped; once answered, a rebuild asks it no more.
#[rstest]
fn lp1_a_loop_offer_survives_a_rebuild_from_the_log(
    #[values(2, 3, 4)] seats: usize,
    #[values(LoopAnswer::Repeat(7), LoopAnswer::Stop)] answer: LoopAnswer,
) -> Result<(), ScriptError> {
    let (mut driver, kiki_id, pestermite) = kiki_table(seats, "Pestermite", None);
    play(&mut driver, 400, kiki(kiki_id, pestermite))?.expect("the controller is asked");
    let setup = driver.engine().setup().clone();
    let mut rebuilt = Engine::resume(setup.clone(), driver.engine().events().to_vec()).unwrap();
    assert_eq!(rebuilt.decision(), driver.engine().decision());
    assert_eq!(rebuilt.state_hash(), driver.state().state_hash());
    let ran = driver.answer(Answer::Loop(answer.clone()))?;
    assert_eq!(rebuilt.apply(Answer::Loop(answer)).unwrap(), ran);
    assert_eq!(rebuilt.state_hash(), driver.state().state_hash());
    let again = Engine::resume(setup, driver.engine().events().to_vec()).unwrap();
    assert!(matches!(
        again.decision().map(|decision| &decision.kind),
        Some(DecisionKind::Priority(_))
    ));
    assert_eq!(again.decision(), driver.engine().decision());
    Ok(())
}

/// A game taken up from its log in the middle of a loop starts the record of its rounds anew, so the shortcut comes some
/// rounds later (CR 732.2a names no point for it): it is the same offer to the same player, and a loop that nobody can
/// stop is a draw all the same (CR 104.4b).
#[rstest]
fn a_game_taken_up_from_its_log_in_the_middle_of_a_loop_comes_to_the_same_end(
    #[values(2, 3)] seats: usize,
    #[values(true, false)] responds: bool,
    #[values(4, 6, 9, 13)] cut: usize,
) -> Result<(), ScriptError> {
    let responder = responds.then_some(seats - 1);
    let mut whole = polyraptor_table(seats, "Aether Flash", responder);
    let offer = play(&mut whole, 400, |_, _| None)?;
    let mut start = polyraptor_table(seats, "Aether Flash", responder);
    assert_eq!(
        play(&mut start, cut, |_, _| None)?,
        None,
        "cut before the end"
    );
    assert_eq!(start.state().result(), None);
    let log = start.engine().events().to_vec();
    let mut resumed = Driver::new(Engine::resume(start.engine().setup().clone(), log).unwrap())?;
    let again = play(&mut resumed, 400, |_, _| None)?;
    let said = |offer: Option<(PlayerId, LoopOptions)>| {
        offer.map(|(player, options)| {
            let LoopOptions {
                mandatory,
                bounded,
                can_draw,
                mut cards,
                ..
            } = options;
            cards.sort();
            (player, mandatory, bounded, can_draw, cards)
        })
    };
    assert_eq!(said(again), said(offer));
    assert_eq!(resumed.state().result(), whole.state().result());
    assert!(responds || resumed.state().result() == Some(GameResult::Draw));
    Ok(())
}

/// What a table of rings has beside them.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Beside {
    Nothing,
    /// A creature a ring may take instead: then nothing comes back.
    AnotherTarget,
    /// A last player who could answer with an instant.
    AnInstant,
}

/// Three players whose five "exile until this leaves" permanents hold each other: each that comes back exiles another,
/// whose card comes back in turn. Seat 0 begins with Cast Out on the Banishing Light of seat 1, which answers with its
/// own Cast Out on it, and seat 2 with a third on that.
fn ring_table(seats: usize, beside: Beside) -> Result<Driver, ScriptError> {
    let plains = || (0..4).map(|_| ready(land(Color::White)));
    let mut first: Vec<_> = plains().collect();
    if beside == Beside::AnotherTarget {
        first.push(ready(card("Grizzly Bears").unwrap()));
    }
    let mut scenario = Scenario::new(seats).hand(0, [card("Cast Out").unwrap()]);
    scenario = scenario.battlefield(0, first);
    for seat in [1, 2] {
        let mut permanents: Vec<_> = plains().collect();
        permanents.push(ready(card("Banishing Light").unwrap()));
        if beside == Beside::AnInstant && seat == seats - 1 {
            permanents.push(ready(land(Color::Red)));
        }
        scenario = scenario
            .hand(seat, [card("Cast Out").unwrap()])
            .battlefield(seat, permanents);
    }
    if beside == Beside::AnInstant {
        let last = seats - 1;
        let mut hand = vec![card("Lightning Bolt").unwrap()];
        if last == 2 {
            hand.push(card("Cast Out").unwrap());
        } else {
            scenario = scenario.battlefield(last, [ready(land(Color::Red))]);
        }
        scenario = scenario.hand(last, hand);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    for (seat, (holder, name)) in [(1, "Banishing Light"), (0, "Cast Out"), (1, "Cast Out")]
        .into_iter()
        .enumerate()
    {
        while driver.decision()?.player != pid(seat) {
            driver.pass()?;
        }
        driver.cast("Cast Out")?;
        // Until the spell has resolved and its trigger asks for a target, everyone passes.
        while !matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
            driver.pass()?;
        }
        let state = driver.state();
        let aimed = legal(driver.decision()?).into_iter().find(|target| {
            let object = target.object().and_then(|object| state.object(object.id));
            object.is_some_and(|o| o.controller() == pid(holder) && o.card().name == name)
        });
        driver.choose_targets(&[aimed.expect("the ring is in play")])?;
        // The last one stays on the stack: from there the rings turn by themselves.
        while seat < 2 && turning(&driver)? {
            let answer = ring_answer(driver.state(), driver.decision()?, 0);
            driver.answer(answer)?;
        }
    }
    Ok(driver)
}

/// Whether a trigger waits on the stack or for its target.
fn turning(driver: &Driver) -> Result<bool, ScriptError> {
    let asks = !matches!(driver.decision()?.kind, DecisionKind::Priority(_));
    Ok(asks || !driver.state().stack().is_empty())
}

fn legal(decision: &Decision) -> Vec<Target> {
    match &decision.kind {
        DecisionKind::ChooseTargets(options) => options.legal.clone(),
        _ => Vec::new(),
    }
}

/// A pass, or one of the rings among the legal targets, as `roll` picks.
fn ring_answer(state: &mtg_engine::GameState, decision: &Decision, roll: usize) -> Answer {
    match &decision.kind {
        DecisionKind::ChooseTargets(_) => {
            let mut rings = legal(decision);
            rings.retain(|target| {
                target
                    .object()
                    .is_some_and(|object| name_of(state, object.id) != "Grizzly Bears")
            });
            let pick = rings[roll % rings.len()];
            Answer::ChooseTargets(TargetChoice::Targets(vec![pick]))
        }
        DecisionKind::Loop(_) => Answer::Loop(LoopAnswer::Stop),
        _ => Driver::passive_answer(decision),
    }
}

/// Rings of permanents that exile each other ask for a target each round, so the rounds differ as long as the choices
/// do. No choice leads out, so the game is a draw (CR 104.4b); with another permanent to take, or a player who could
/// answer, one does, and the game goes on.
#[rstest]
fn rings_that_no_choice_can_leave_are_a_draw_whatever_is_chosen(
    #[values(3, 4)] seats: usize,
    #[values(Beside::Nothing, Beside::AnotherTarget, Beside::AnInstant)] beside: Beside,
    #[values(1, 2, 3)] seed: usize,
) -> Result<(), ScriptError> {
    let mut driver = ring_table(seats, beside)?;
    let mut roll = seed;
    for _ in 0..2000 {
        if driver.state().result().is_some() {
            break;
        }
        roll = (roll * 1_103_515_245 + 12_345) % (1 << 31);
        assert!(turning(&driver)?, "the rings turn on");
        let answer = ring_answer(driver.state(), driver.decision()?, roll >> 16);
        driver.answer(answer)?;
    }
    if beside != Beside::Nothing {
        assert_eq!(driver.state().result(), None);
        return Ok(());
    }
    assert_eq!(driver.state().result(), Some(GameResult::Draw));
    let mut cards = driver.state().loop_draw().unwrap_or_default().to_vec();
    cards.sort();
    assert_eq!(cards, ["Banishing Light", "Cast Out"]);
    let events = driver.engine().events();
    let replayed = replay(driver.engine().setup(), events).unwrap();
    assert_eq!(replayed.state_hash(), driver.state().state_hash());
    Ok(())
}

/// Seat 0 casts Venser, Fervent Forger ("When Venser enters, ... create two tokens that are copies of target permanent an
/// opponent controls"); what the opponents have is another Venser and `theirs`, so with nothing else to copy each token
/// copies it again, the legend rule leaves one of them, and both of them trigger.
fn venser_table(seats: usize, theirs: Option<&str>, responder: bool) -> Driver {
    let venser = || card("Venser, Fervent Forger").unwrap();
    let there = [venser()]
        .into_iter()
        .chain(theirs.map(|name| card(name).unwrap()));
    // A permanent that can act is one more to copy, so whoever may respond is the caster, with a spell and its land.
    let bolt = responder.then(|| card("Lightning Bolt").unwrap());
    let lands = 6 + usize::from(responder);
    let scenario = Scenario::new(seats)
        .hand(0, [venser()].into_iter().chain(bolt))
        .battlefield(0, (0..lands).map(|_| ready(land(Color::Red))))
        .battlefield(1, there.map(ready));
    let mut driver = Driver::from_scenario(scenario).unwrap();
    driver.cast("Venser, Fervent Forger").unwrap();
    driver
}

/// Which of the equal legends stays and which of the equal triggers goes on top, in the `nth` choice of its kind.
fn between_equals(decision: &Decision, how: &str, nth: &mut usize) -> Option<Answer> {
    *nth += 1;
    let late = match how {
        "first" => false,
        "last" => true,
        _ => (*nth * 7 / 3).is_multiple_of(2),
    };
    match &decision.kind {
        DecisionKind::ChooseCards(options) => {
            let kept = if late {
                options.from.last()
            } else {
                options.from.first()
            };
            Some(Answer::ChooseCards(CardsChoice(vec![*kept?])))
        }
        DecisionKind::OrderTriggers(options) => {
            let places = 0..options.triggers.len();
            let order = if late {
                places.rev().collect()
            } else {
                places.collect()
            };
            Some(Answer::OrderTriggers(TriggersChoice(order)))
        }
        _ => None,
    }
}

#[rstest]
fn a_loop_whose_only_choices_are_between_equals_is_a_draw(
    #[values(2, 4)] seats: usize,
    #[values("first", "last", "by turns")] how: &str,
) -> Result<(), ScriptError> {
    let mut driver = venser_table(seats, None, false);
    let mut nth = 0;
    let offer = play(&mut driver, 400, |_, decision| {
        between_equals(decision, how, &mut nth)
    })?;
    assert_eq!(offer, None, "no answer leaves the loop, so no one is asked");
    assert_eq!(driver.state().result(), Some(GameResult::Draw));
    assert!(nth > 0, "the legend rule and the order were asked for");
    let events = driver.engine().events();
    let replayed = replay(driver.engine().setup(), events).unwrap();
    assert_eq!(replayed.state_hash(), driver.state().state_hash());
    Ok(())
}

/// A player with another thing to copy, or a spell to cast, has a way out.
#[rstest]
#[case::something_else_to_copy(Some("Thran Dynamo"), false)]
#[case::a_spell_to_cast(None, true)]
fn a_loop_somebody_can_leave_is_no_draw_by_itself(
    #[case] theirs: Option<&str>,
    #[case] responder: bool,
    #[values("first", "last")] how: &str,
) -> Result<(), ScriptError> {
    let mut driver = venser_table(2, theirs, responder);
    let mut nth = 0;
    let offer = play(&mut driver, 400, |driver, decision| {
        if let DecisionKind::ChooseTargets(options) = &decision.kind {
            let venser = |target: &&Target| {
                let object = target.object().map(|object| object.id);
                object.is_some_and(|id| name_of(driver.state(), id).starts_with("Venser"))
            };
            let target = *options.legal.iter().find(venser)?;
            return Some(Answer::ChooseTargets(TargetChoice::Targets(vec![target])));
        }
        between_equals(decision, how, &mut nth)
    })?;
    let (asked, options) = offer.expect("the loop is offered");
    assert_eq!(asked, pid(0));
    assert!(!options.bounded);
    assert_eq!(driver.state().result(), None);
    Ok(())
}

/// Seat 0 controls Godo with Helm of the Host, whose copies each add a combat phase the first time they attack, so every
/// combat has one Godo more; the players attacked have life enough for hundreds.
fn godo_table(seats: usize) -> Driver {
    let helm = attached_to(ready(card("Helm of the Host").unwrap()), 0, 0);
    let mut scenario = Scenario::new(seats)
        .at(5, 0, Step::Main1)
        .battlefield(0, [ready(card("Godo, Bandit Warlord").unwrap()), helm]);
    for seat in 1..seats {
        scenario = scenario.life(seat, 1_000_000);
    }
    Driver::from_scenario(scenario).unwrap()
}

/// Attacks with what `attackers` picks of those offered and turns every offer down.
fn charging(
    mut attackers: impl FnMut(&[ObjectId]) -> Vec<ObjectId>,
) -> impl FnMut(&Driver, &Decision) -> Option<Answer> {
    move |_, decision| match &decision.kind {
        DecisionKind::YesNo(_) => Some(Answer::YesNo(YesNoChoice(false))),
        DecisionKind::DeclareAttackers(options) => {
            let offered: Vec<ObjectId> = options.attackers.iter().map(|a| a.object).collect();
            let target = AttackTarget::Player(pid(1));
            let chosen = attackers(&offered).into_iter().map(|id| (id, target));
            Some(Answer::DeclareAttackers(chosen.collect()))
        }
        _ => None,
    }
}

#[rstest]
fn a_loop_of_combats_whose_attack_grows_is_offered_and_run(
    #[values(2, 3, 4)] seats: usize,
    #[values(1, 40)] times: u32,
) -> Result<(), ScriptError> {
    let mut driver = godo_table(seats);
    let (asked, options) =
        play(&mut driver, 1_000, charging(<[ObjectId]>::to_vec))?.expect("the loop is offered");
    assert_eq!(asked, pid(0));
    assert_eq!(options.per_iteration.tokens.len(), 1);
    assert_eq!(options.per_iteration.tokens[0].count, 1);
    let godos = || tokens_named(&driver, "Godo, Bandit Warlord");
    let (before, combats) = (godos(), driver.state().turn().combats());
    assert!(before < 12, "found after {before} Godos");
    let events = driver.answer(Answer::Loop(LoopAnswer::Repeat(times)))?;
    let ran: u32 = summaries(&events)
        .iter()
        .map(|summary| summary.iterations)
        .sum();
    assert_eq!(ran, times);
    let more = tokens_named(&driver, "Godo, Bandit Warlord") - before;
    assert_eq!(more, times as usize);
    assert_eq!(driver.state().turn().combats() - combats, times);
    let replayed = replay(driver.engine().setup(), driver.engine().events()).unwrap();
    assert_eq!(replayed.state_hash(), driver.state().state_hash());
    Ok(())
}

/// An attack that leaves another number of them at home each time is another choice each time.
#[rstest]
fn an_attack_that_leaves_creatures_at_home_is_no_rule(#[values(2, 3)] seats: usize) {
    let mut driver = godo_table(seats);
    // The newest one brings the next combat; of the others another half comes along each time.
    let some = |offered: &[ObjectId]| {
        let newest = offered.iter().max().copied();
        let others = offered.iter().copied().filter(|id| Some(*id) != newest);
        let others: Vec<ObjectId> = others.collect();
        let half = others.len() / 2;
        newest
            .into_iter()
            .chain(others.into_iter().take(half))
            .collect()
    };
    let offer = play(&mut driver, 300, charging(some)).unwrap();
    assert!(offer.is_none(), "{offer:?}");
}
