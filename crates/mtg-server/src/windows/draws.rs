//! Goal: a seat whose only answer to another seat's object is a card-draw ability of its board is passed for after the same dwell as a seat with none, and asked where waiting loses the draw (the object takes its source, its mana or its game, or its outcome is open), the same while another seat attacks it or a third one, a seat nobody attacks is asked about the combat once, after blocks, except when the damage would take its game, its attacked source or when it holds a card it can cast, at the end step before its own turn with an empty hand alone, and always by its own stop; an ability for mana and {T} that would act on each of a set that holds nothing is no reason to ask either, and one that finds something, costs more or does more is; the reference rule of the testkit says the same.
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::{Ability, Activators, Timing};
use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::effect::Effect;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::{Duration, Modification};
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::turn::Step;
use mtg_protocol::{Stop, StopSide};
use mtg_testkit::cards::{cost, creature, damage, draw, forest, gain_life, instant};
use mtg_testkit::windows::asks as reference;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

use super::{Verdict, verdict};
use crate::stops::Stops;
use crate::yields::Yields;
use Verdict::{Ask, Dwell, Pass};

const ME: PlayerId = PlayerId(1);

/// Every permanent of the card type `kind`.
fn all(kind: CardType) -> Ref {
    Ref::Each(Selector(vec![Pred::Type(kind)]))
}

fn destroy(kind: CardType) -> Effect {
    Effect::Destroy {
        what: all(kind),
        regenerate: true,
        bind: None,
    }
}

fn tap(kind: CardType) -> Effect {
    Effect::Tap {
        what: all(kind),
        bind: None,
    }
}

fn exile(kind: CardType) -> Effect {
    Effect::Exile {
        what: all(kind),
        bind: None,
        duration: None,
    }
}

/// A free instant with these effects.
fn spell(effects: Vec<Effect>) -> Arc<CardDefinition> {
    let card = CardDefinition::new("Foe Spell")
        .with_type(CardType::Instant)
        .with_mana_cost(cost(0, &[]));
    Arc::new(card.with_rules(Ability::Spell {
        targets: Vec::new(),
        effects,
    }))
}

/// What the table does with the pending decision of a seat with these stops, after the reference rule said the same of a
/// seat without any.
fn judged(driver: &Driver, stops: &Stops) -> Verdict {
    let decision = driver.decision().unwrap();
    let seats = driver.state().players().len();
    let of = |stops: &Stops| verdict(decision, stops, &mut Yields::new(seats), driver.state());
    let bare = of(&Stops::new(seats));
    assert_eq!(bare == Ask, reference(driver.state(), decision));
    of(stops)
}

/// Seat 1 has a Mind Stone and a Forest and no card, and seat 0 casts a spell with `effects`.
fn answering(effects: Vec<Effect>) -> Driver {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(2, 0, Step::Main1)
            .hand(0, [spell(effects)])
            .library(0, [forest(), forest()])
            .library(1, [forest(), forest()])
            .battlefield(1, [ready(mind_stone()), ready(forest())]),
    )
    .unwrap();
    driver.cast("Foe Spell").unwrap();
    driver.pass().unwrap();
    assert_eq!(driver.decision().unwrap().player, ME);
    driver
}

fn mind_stone() -> Arc<CardDefinition> {
    mtg_testkit::corpus::card("Mind Stone").unwrap()
}

#[rstest]
#[case::nothing_to_do_with_it(vec![gain_life(3)], Dwell)]
#[case::damage_it_survives(vec![damage(Ref::Opponents, 3)], Dwell)]
#[case::damage_that_ends_its_game(vec![damage(Ref::Opponents, 40)], Ask)]
#[case::other_permanents_destroyed(vec![destroy(CardType::Creature)], Dwell)]
#[case::the_source_destroyed(vec![destroy(CardType::Artifact)], Ask)]
#[case::the_source_exiled(vec![exile(CardType::Artifact)], Ask)]
#[case::the_source_tapped(vec![tap(CardType::Artifact)], Ask)]
#[case::the_mana_destroyed(vec![destroy(CardType::Land)], Ask)]
#[case::the_mana_tapped(vec![tap(CardType::Land)], Ask)]
#[case::an_outcome_that_is_open(vec![draw(1)], Ask)]
fn a_draw_that_waits_is_no_reason_to_ask_and_one_that_is_lost_is(
    #[case] effects: Vec<Effect>,
    #[case] expected: Verdict,
) {
    let driver = answering(effects);
    assert_eq!(judged(&driver, &Stops::new(2)), expected);
}

/// Seat 1 has `source` with a Forest at `life`, and a creature with power 3 of seat 0 attacks `attacked`, among `seats`.
fn attacked(seats: usize, attacked: usize, life: i32, trick: bool, step: Step) -> Driver {
    let bear = creature("Raider", 0, &[], 3, 3);
    let hand = vec![instant("Dear", 0, &[]); usize::from(trick)];
    let mut driver = Driver::from_scenario(
        Scenario::new(seats)
            .at(4, 0, Step::Main1)
            .life(1, life)
            .hand(1, hand)
            .library(1, [forest(), forest()])
            .battlefield(0, [ready(bear)])
            .battlefield(1, [ready(mind_stone()), ready(forest())]),
    )
    .unwrap();
    driver.pass_until(Step::DeclareAttackers).unwrap();
    driver.attack(&[("Raider", attacked)]).unwrap();
    while driver.state().turn().step() != step || driver.decision().unwrap().player != ME {
        driver.pass().unwrap();
    }
    driver
}

#[rstest]
#[case::it_is_attacked(2, 1, 20, false, Step::DeclareAttackers, Dwell)]
#[case::after_blocks(2, 1, 20, false, Step::DeclareBlockers, Dwell)]
#[case::another_is_attacked(4, 2, 1, false, Step::DeclareAttackers, Dwell)]
#[case::another_after_blocks(4, 3, 20, false, Step::DeclareBlockers, Dwell)]
#[case::the_attack_would_end_its_game(2, 1, 3, false, Step::DeclareAttackers, Ask)]
#[case::the_same_among_four(4, 1, 2, false, Step::DeclareBlockers, Ask)]
#[case::it_holds_a_card_to_cast(4, 1, 20, true, Step::DeclareAttackers, Ask)]
#[case::it_holds_one_and_another_is_attacked(4, 2, 20, true, Step::DeclareAttackers, Dwell)]
#[case::it_holds_one_after_those_blocks(4, 2, 20, true, Step::DeclareBlockers, Ask)]
fn an_attack_stops_a_seat_that_can_act_once_and_never_for_a_draw_that_waits(
    #[case] seats: usize,
    #[case] target: usize,
    #[case] life: i32,
    #[case] trick: bool,
    #[case] step: Step,
    #[case] expected: Verdict,
) {
    let driver = attacked(seats, target, life, trick, step);
    assert_eq!(judged(&driver, &Stops::new(seats)), expected);
}

/// Puts a +1/+1 counter on each permanent of the type `kind`.
fn grow(kind: CardType) -> Effect {
    Effect::PutCounters {
        on: all(kind),
        counter: mtg_cards::value::CounterKind::plus_one(),
        count: mtg_cards::value::Amount::one(),
    }
}

/// Changes each permanent of the type `kind` by `change` until end of turn.
fn change(kind: CardType, change: Modification) -> Effect {
    Effect::Continuous {
        affected: all(kind),
        mods: vec![change],
        duration: Duration::UntilEndOfTurn,
    }
}

#[rstest]
#[case::counters_on_none(vec![CostItem::Tap], vec![grow(CardType::Creature)], CardType::Artifact, Dwell)]
#[case::a_keyword_for_none(vec![CostItem::Tap], vec![change(CardType::Creature, Modification::AddKeyword(Keyword::Haste))], CardType::Artifact, Dwell)]
#[case::both_for_none(vec![CostItem::Tap], vec![grow(CardType::Creature), change(CardType::Creature, Modification::AddKeyword(Keyword::Haste))], CardType::Artifact, Dwell)]
#[case::one_of_two_finds_something(vec![CostItem::Tap], vec![grow(CardType::Creature), grow(CardType::Land)], CardType::Artifact, Ask)]
#[case::a_rule_for_those_that_come(vec![CostItem::Tap], vec![change(CardType::Creature, Modification::CantBlock)], CardType::Artifact, Ask)]
#[case::it_does_more(vec![CostItem::Tap], vec![grow(CardType::Creature), gain_life(1)], CardType::Artifact, Ask)]
#[case::it_gives_itself_up(vec![CostItem::SacrificeSelf], vec![grow(CardType::Creature)], CardType::Artifact, Ask)]
#[case::it_pays_life(vec![CostItem::PayLife(mtg_cards::value::Amount::one())], vec![grow(CardType::Creature)], CardType::Artifact, Ask)]
#[case::a_creature_that_taps(vec![CostItem::Tap], vec![grow(CardType::Planeswalker)], CardType::Creature, Ask)]
fn an_ability_that_would_do_nothing_is_no_reason_to_ask(
    #[case] costs: Vec<CostItem>,
    #[case] effects: Vec<Effect>,
    #[case] source: CardType,
    #[case] expected: Verdict,
    #[values(false, true)] beside_a_draw: bool,
) {
    let mut card = CardDefinition::new("Engine").with_type(source);
    if source == CardType::Creature {
        card = card.with_power_toughness(1, 1);
    }
    let card = card.with_rules(Ability::Activated {
        cost: Cost(costs),
        timing: Timing::Instant,
        condition: None,
        limit: None,
        by: Activators::Controller,
        from: ZoneKind::Battlefield,
        uncopiable: false,
        targets: Vec::new(),
        effects,
    });
    let mut board = vec![ready(Arc::new(card)), ready(forest())];
    if beside_a_draw {
        board.push(ready(mind_stone()));
    }
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(2, 0, Step::Main1)
            .hand(0, [spell(vec![gain_life(3)])])
            .library(1, [forest(), forest()])
            .battlefield(1, board),
    )
    .unwrap();
    driver.cast("Foe Spell").unwrap();
    driver.pass().unwrap();
    assert_eq!(driver.decision().unwrap().player, ME);
    assert_eq!(judged(&driver, &Stops::new(2)), expected);
}

#[test]
fn a_stop_of_the_seat_asks_it_whatever_its_answers_are() {
    let driver = answering(vec![gain_life(3)]);
    let mut stops = Stops::new(2);
    let stop = Stop {
        side: StopSide::Opponent,
        step: Step::Main1,
        keep: true,
    };
    stops.set(ME, stop).unwrap();
    assert_eq!(judged(&driver, &stops), Ask);
}

/// The end step of `active` among three seats, seat 1 with a Mind Stone it can pay for unless `tapped_out`.
#[rstest]
#[case::before_its_own_turn(0, 0, false, Ask)]
#[case::before_the_turn_of_another(2, 0, false, Pass)]
#[case::with_a_card_in_hand(0, 1, false, Pass)]
#[case::with_no_mana_for_it(0, 0, true, Pass)]
fn the_last_moment_to_draw_asks_a_seat_with_an_empty_hand(
    #[case] active: usize,
    #[case] hand: usize,
    #[case] tapped_out: bool,
    #[case] expected: Verdict,
) {
    let mut board = vec![ready(mind_stone())];
    if !tapped_out {
        board.push(ready(forest()));
    }
    let mut driver = Driver::from_scenario(
        Scenario::new(3)
            .at(3, active, Step::End)
            .hand(1, vec![instant("Dear", 9, &[]); hand])
            .battlefield(1, board),
    )
    .unwrap();
    while driver.decision().unwrap().player != ME {
        driver.pass().unwrap();
    }
    assert_eq!(driver.state().turn().step(), Step::End);
    assert_eq!(judged(&driver, &Stops::new(3)), expected);
}
