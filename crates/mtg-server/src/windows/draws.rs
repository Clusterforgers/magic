//! Goal: a seat whose only answer to another seat's object is an ability of its board that brings it cards (a draw, a scry, a look at the top of the library, a search for lands that come tapped or to the hand) is passed for after the same dwell as a seat with none, and asked where waiting loses the draw (the object takes its source, its mana or its game, or its outcome is open; what its player does with their own cards alone, a scry, a draw or a search for lands, takes nothing), the same while another seat attacks it or a third one, a seat nobody attacks is asked about the combat once, after blocks, except when the damage would take its game, its attacked source or when it holds a card it can cast, at the end step before its own turn with an empty hand alone, or whatever it holds when a permanent could fetch a land or look at the library, and always by its own stop; an ability for mana and {T} that would act on each of a set that holds nothing is no reason to ask either, nor one whose number is not reached (a hideaway land), and one that finds something, costs more or does more is; so is a land that comes untapped, a search for another card, a land that a permanent hears and a card to cycle; an ability by which a land stores a counter for mana on itself waits like a scry and is offered at the end step before its player's turn, unless a permanent names counters; nor is an ability that matters in combat alone, at a spell outside combat on anybody's turn, unless the spell asks for power, takes the source or the mana, a trigger hears the ability or it does more, and the combat asks about it; the reference rule of the testkit says the same.
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::{Ability, Activators, Timing};
use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::effect::Effect;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::{Duration, Modification};
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::trigger::TriggerPattern;
use mtg_cards::value::{Amount, Cmp, StatKind};
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::turn::Step;
use mtg_protocol::{Stop, StopSide};
use mtg_testkit::cards::{cost, creature, damage, draw, forest, free_creature, gain_life, instant};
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

/// Its player may do `effects`.
fn perhaps(effects: Vec<Effect>) -> Effect {
    Effect::May {
        who: Ref::You,
        effects,
        bind: None,
    }
}

/// Its player draws a card for each creature's power, all together.
fn draw_by_power() -> Effect {
    Effect::Draw {
        who: Ref::You,
        count: Amount::Total {
            of: Selector(vec![Pred::Type(CardType::Creature)]),
            stat: StatKind::Power,
        },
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
#[case::cards_its_player_draws(vec![draw(1)], Dwell)]
#[case::an_outcome_that_is_open(vec![perhaps(vec![destroy(CardType::Artifact)])], Ask)]
fn a_draw_that_waits_is_no_reason_to_ask_and_one_that_is_lost_is(
    #[case] effects: Vec<Effect>,
    #[case] expected: Verdict,
) {
    let driver = answering(effects);
    assert_eq!(judged(&driver, &Stops::new(2)), expected);
}

/// Seat 1 has `board` with four Forests and a Mountain, and `hand`, as seat 0 casts a spell with `effects`.
fn holding(board: &[&str], hand: &[&str], effects: Vec<Effect>) -> Driver {
    let card = |name: &&str| mtg_testkit::corpus::card(name).unwrap();
    let lands = ["Forest", "Forest", "Forest", "Forest", "Mountain"];
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(2, 0, Step::Main1)
            .hand(0, [spell(effects)])
            .hand(1, hand.iter().map(card))
            .library(1, vec![forest(); 12])
            .battlefield(1, board.iter().chain(&lands).map(|name| ready(card(name)))),
    )
    .unwrap();
    driver.cast("Foe Spell").unwrap();
    driver.pass().unwrap();
    assert_eq!(driver.decision().unwrap().player, ME);
    driver
}

#[rstest]
#[case::a_land_that_comes_tapped(&["Terramorphic Expanse"], &[], Dwell)]
#[case::one_that_a_creature_fetches(&["Sakura-Tribe Elder"], &[], Dwell)]
#[case::one_that_comes_untapped(&["Grasslands"], &[], Ask)]
#[case::one_that_a_permanent_hears(&["Terramorphic Expanse", "Rampaging Baloths"], &[], Ask)]
#[case::an_artifact_or_a_land(&["Moonsilver Key"], &[], Ask)]
#[case::a_scry_and_a_draw_for_counters(&["Mazemind Tome"], &[], Dwell)]
#[case::a_look_at_the_top(&["Icon of Ancestry"], &[], Dwell)]
#[case::a_card_that_cycles(&[], &["Tranquil Thicket"], Ask)]
#[case::one_that_cycles_for_a_land(&[], &["Ash Barrens"], Ask)]
#[case::a_number_not_reached(&["Spinerock Knoll"], &[], Dwell)]
#[case::all_together(&["Terramorphic Expanse", "Mazemind Tome", "Spinerock Knoll"], &[], Dwell)]
#[case::mana_stored_for_mana(&["Crucible of the Spirit Dragon"], &[], Dwell)]
#[case::mana_stored_for_a_tap(&["Fountain of Cho"], &[], Dwell)]
#[case::mana_taken_off_without_a_tap(&["Dreadship Reef"], &[], Dwell)]
#[case::a_charge_for_mana(&["Throne of Makindi"], &[], Dwell)]
#[case::stored_mana_and_a_look(&["Crucible of the Spirit Dragon", "Icon of Ancestry"], &[], Dwell)]
#[case::a_permanent_that_counts_its_own_counters(&["Crucible of the Spirit Dragon", "Mazemind Tome"], &[], Ask)]
#[case::an_artifact_that_stores_mana(&["Kyren Toy"], &[], Ask)]
#[case::a_counter_that_a_permanent_hears(&["Crucible of the Spirit Dragon", "Doubling Season"], &[], Ask)]
fn what_brings_cards_later_as_well_is_no_reason_to_ask(
    #[case] board: &[&str],
    #[case] hand: &[&str],
    #[case] expected: Verdict,
) {
    let driver = holding(board, hand, vec![gain_life(3)]);
    assert_eq!(judged(&driver, &Stops::new(2)), expected);
}

#[rstest]
#[case::its_land_is_destroyed(&["Terramorphic Expanse"], &[], vec![destroy(CardType::Land)])]
#[case::its_creature_is_destroyed(&["Sakura-Tribe Elder"], &[], vec![destroy(CardType::Creature)])]
#[case::its_artifact_is_tapped(&["Mazemind Tome"], &[], vec![tap(CardType::Artifact)])]
#[case::the_game_ends(&["Terramorphic Expanse"], &[], vec![damage(Ref::Opponents, 40)])]
#[case::the_land_that_stores_is_destroyed(&["Crucible of the Spirit Dragon"], &[], vec![destroy(CardType::Land)])]
#[case::the_land_that_stores_is_tapped(&["Fountain of Cho"], &[], vec![tap(CardType::Land)])]
fn what_the_object_takes_away_is_asked_before_it(
    #[case] board: &[&str],
    #[case] hand: &[&str],
    #[case] effects: Vec<Effect>,
) {
    let driver = holding(board, hand, effects);
    assert_eq!(judged(&driver, &Stops::new(2)), Ask);
}

/// Seat 1 has `board` as seat 0 casts a corpus card, for no mana.
fn beside_a_card(name: &str, board: Vec<Arc<CardDefinition>>) -> Driver {
    let card = (*mtg_testkit::corpus::card(name).unwrap()).clone();
    let library = || vec![forest(); 12];
    let mut driver = Driver::from_scenario(
        Scenario::new(3)
            .at(4, 0, Step::Main1)
            .hand(0, [Arc::new(card.with_mana_cost(cost(0, &[])))])
            .hand(1, [forest()])
            .library(0, library())
            .library(1, library())
            .battlefield(1, board.into_iter().map(ready)),
    )
    .unwrap();
    driver.cast(name).unwrap();
    while driver.decision().unwrap().player != ME {
        driver.pass().unwrap();
    }
    assert_eq!(driver.state().stack().len(), 1);
    driver
}

/// What another player does with their own cards has no outcome to read, and is no reason to ask all the same.
#[rstest]
#[case::looks_and_draws("Ponder", Dwell)]
#[case::scries("Preordain", Dwell)]
#[case::scries_one("Opt", Dwell)]
#[case::surveils("Consider", Dwell)]
#[case::draws("Harmonize", Dwell)]
#[case::draws_and_pays_life("Night's Whisper", Dwell)]
#[case::draws_and_discards("Faithless Looting", Dwell)]
#[case::searches_for_a_land("Rampant Growth", Dwell)]
#[case::searches_for_two("Cultivate", Dwell)]
#[case::searches_for_a_creature("Worldly Tutor", Dwell)]
#[case::everybody_draws("Windfall", Ask)]
#[case::everybody_discards("Dark Deal", Ask)]
#[case::each_opponent_discards("Syphon Mind", Ask)]
#[case::an_opponent_parts_the_cards("Fact or Fiction", Ask)]
#[case::plays_the_cards_later("Expressive Iteration", Ask)]
fn what_another_player_does_with_their_own_cards_takes_nothing(
    #[case] name: &str,
    #[case] expected: Verdict,
    #[values(false, true)] for_combat: bool,
) {
    let board = if for_combat {
        vec![fighter(one_mana(), vec![pump(1, 0)], Vec::new()), forest()]
    } else {
        vec![mind_stone(), forest()]
    };
    let driver = beside_a_card(name, board);
    assert_eq!(judged(&driver, &Stops::new(3)), expected);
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
        by: None,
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

/// Gives `affected` these changes until end of turn.
fn until_end_of_turn(affected: Ref, mods: Vec<Modification>) -> Effect {
    Effect::Continuous {
        affected,
        mods,
        duration: Duration::UntilEndOfTurn,
    }
}

fn pump(power: i32, toughness: i32) -> Modification {
    Modification::ModifyPT {
        power: Amount::Fixed(power),
        toughness: Amount::Fixed(toughness),
    }
}

/// A creature with "`costs`: it gets `mods` until end of turn" and `more` rules.
fn fighter(
    costs: Vec<CostItem>,
    mods: Vec<Modification>,
    more: Vec<Ability>,
) -> Arc<CardDefinition> {
    let mut card = CardDefinition::new("Fighter")
        .with_type(CardType::Creature)
        .with_power_toughness(3, 3)
        .with_rules(Ability::Activated {
            cost: Cost(costs),
            timing: Timing::Instant,
            condition: None,
            limit: None,
            by: Activators::Controller,
            from: ZoneKind::Battlefield,
            uncopiable: false,
            targets: Vec::new(),
            effects: vec![until_end_of_turn(Ref::This, mods)],
        });
    for rules in more {
        card = card.with_rules(rules);
    }
    Arc::new(card)
}

fn one_mana() -> Vec<CostItem> {
    vec![CostItem::Mana("{1}".parse().unwrap())]
}

/// Destroys each creature whose power compares so with `power`.
fn destroy_by_power(op: Cmp, power: i32) -> Effect {
    let stat = StatKind::Power;
    let to = Amount::Fixed(power);
    Effect::Destroy {
        what: Ref::Each(Selector(vec![
            Pred::Type(CardType::Creature),
            Pred::Compare { stat, op, to },
        ])),
        regenerate: true,
        bind: None,
    }
}

/// The spell of seat 0 with `effects` waits in the main phase `step` of `active`, with `board` on seat 1's side.
fn at_a_spell(
    active: usize,
    step: Step,
    effects: Vec<Effect>,
    board: Vec<Arc<CardDefinition>>,
) -> Driver {
    let mut driver = Driver::from_scenario(
        Scenario::new(3)
            .at(4, active, step)
            .hand(0, [spell(effects)])
            .library(1, [forest(), forest()])
            .battlefield(1, board.into_iter().map(ready)),
    )
    .unwrap();
    while driver.decision().unwrap().player != PlayerId(0) {
        driver.pass().unwrap();
    }
    driver.cast("Foe Spell").unwrap();
    while driver.decision().unwrap().player != ME {
        driver.pass().unwrap();
    }
    assert_eq!(driver.state().stack().len(), 1);
    driver
}

#[rstest]
#[case::power(one_mana(), vec![pump(1, 0)], Dwell)]
#[case::first_strike(one_mana(), vec![Modification::AddKeyword(Keyword::FirstStrike)], Dwell)]
#[case::cant_be_blocked(one_mana(), vec![Modification::CantBeBlocked], Dwell)]
#[case::power_and_trample(one_mana(), vec![pump(2, 0), Modification::AddKeyword(Keyword::Trample)], Dwell)]
#[case::haste_with_no_use_for_it(one_mana(), vec![Modification::AddKeyword(Keyword::Haste)], Dwell)]
#[case::toughness_saves_it(one_mana(), vec![pump(1, 1)], Ask)]
#[case::less_power(one_mana(), vec![pump(-1, 0)], Ask)]
#[case::hexproof_saves_it(one_mana(), vec![Modification::AddKeyword(Keyword::Hexproof)], Ask)]
#[case::flying_blocks(one_mana(), vec![Modification::AddKeyword(Keyword::Flying)], Ask)]
#[case::it_gives_itself_up(vec![CostItem::SacrificeSelf], vec![pump(1, 0)], Ask)]
#[case::it_pays_life(vec![CostItem::PayLife(Amount::one())], vec![pump(1, 0)], Ask)]
fn an_ability_for_combat_alone_is_no_reason_to_ask_outside_combat(
    #[case] costs: Vec<CostItem>,
    #[case] mods: Vec<Modification>,
    #[case] expected: Verdict,
    #[values(
        (0, Step::Upkeep), (0, Step::Main1), (0, Step::Main2), (0, Step::End), (2, Step::Main1), (2, Step::End),
        (1, Step::Upkeep), (1, Step::Draw), (1, Step::Main1), (1, Step::Main2), (1, Step::End)
    )]
    at: (usize, Step),
    #[values(false, true)] beside_a_draw: bool,
) {
    let mut board = vec![fighter(costs, mods, Vec::new()), forest()];
    if beside_a_draw {
        board.push(mind_stone());
        board.push(forest());
    }
    let driver = at_a_spell(at.0, at.1, vec![gain_life(3)], board);
    assert_eq!(judged(&driver, &Stops::new(3)), expected);
}

/// Nothing asks again before the attack once its beginning is over, so the question stays there.
#[rstest]
fn an_ability_for_combat_is_asked_about_as_combat_begins(#[values(0, 1)] active: usize) {
    let board = vec![fighter(one_mana(), vec![pump(1, 0)], Vec::new()), forest()];
    let driver = at_a_spell(active, Step::BeginCombat, vec![gain_life(3)], board);
    assert_eq!(judged(&driver, &Stops::new(3)), Ask);
}

#[rstest]
#[case::nothing_to_do_with_it(vec![gain_life(3)], Dwell)]
#[case::it_is_destroyed(vec![destroy(CardType::Creature)], Ask)]
#[case::its_mana_is_destroyed(vec![destroy(CardType::Land)], Ask)]
#[case::small_creatures_are_destroyed(vec![destroy_by_power(Cmp::Le, 3)], Ask)]
#[case::large_creatures_are_destroyed(vec![destroy_by_power(Cmp::Ge, 4)], Ask)]
#[case::cards_its_player_draws(vec![draw(1)], Dwell)]
#[case::cards_for_the_power_there_is(vec![draw_by_power()], Ask)]
#[case::an_outcome_that_is_open(vec![perhaps(vec![destroy(CardType::Land)])], Ask)]
fn what_the_spell_does_to_the_fighter_keeps_the_question(
    #[case] effects: Vec<Effect>,
    #[case] expected: Verdict,
    #[values(0, 1)] active: usize,
) {
    let board = vec![fighter(one_mana(), vec![pump(1, 0)], Vec::new()), forest()];
    let driver = at_a_spell(active, Step::Main1, effects, board);
    assert_eq!(judged(&driver, &Stops::new(3)), expected);
}

#[rstest]
#[case::a_trigger_hears_the_target(TriggerPattern::BecomesTarget { what: Selector::this(), by: Selector(Vec::new()) }, Ask)]
#[case::a_trigger_hears_the_ability(TriggerPattern::W11cCrime { who: Ref::You }, Ask)]
#[case::a_trigger_hears_something_else(TriggerPattern::SpellCast { what: Selector(Vec::new()), by: Ref::You }, Dwell)]
fn a_trigger_that_hears_the_ability_keeps_the_question(
    #[case] when: TriggerPattern,
    #[case] expected: Verdict,
) {
    let trigger = mtg_testkit::trigger_cards::trigger(when, vec![gain_life(1)]);
    let board = vec![
        fighter(one_mana(), vec![pump(1, 0)], vec![trigger]),
        forest(),
    ];
    let driver = at_a_spell(0, Step::Main1, vec![gain_life(3)], board);
    assert_eq!(judged(&driver, &Stops::new(3)), expected);
}

#[rstest]
#[case::steel_hellkite("Steel Hellkite", 0, 3)]
#[case::rogues_passage("Rogue's Passage", 0, 4)]
#[case::whirler_rogue("Whirler Rogue", 2, 0)]
fn the_cards_that_stopped_players_for_nothing_do_so_no_more(
    #[case] name: &str,
    #[case] stones: usize,
    #[case] lands: usize,
    #[values(0, 1)] active: usize,
) {
    let mut board = vec![
        mtg_testkit::corpus::card(name).unwrap(),
        free_creature("Bear", 2, 2),
    ];
    board.extend(vec![mtg_testkit::corpus::card("Sol Ring").unwrap(); stones]);
    board.extend(vec![forest(); lands]);
    let driver = at_a_spell(active, Step::Main1, vec![gain_life(3)], board);
    let decision = driver.decision().unwrap();
    assert!(matches!(&decision.kind, mtg_engine::DecisionKind::Priority(o) if o.can_act));
    assert_eq!(judged(&driver, &Stops::new(3)), Dwell, "{name}");
}

/// The attack that follows asks the seat that let the main phase go.
#[rstest]
#[case::it_is_attacked(1, Step::DeclareAttackers)]
#[case::another_is_attacked(2, Step::DeclareBlockers)]
fn the_combat_asks_about_the_ability(#[case] target: usize, #[case] step: Step) {
    let board = vec![fighter(one_mana(), vec![pump(1, 0)], Vec::new()), forest()];
    let mut driver = Driver::from_scenario(
        Scenario::new(3)
            .at(4, 0, Step::Main1)
            .battlefield(0, [ready(creature("Raider", 0, &[], 3, 3))])
            .battlefield(1, board.into_iter().map(ready)),
    )
    .unwrap();
    driver.pass_until(Step::DeclareAttackers).unwrap();
    driver.attack(&[("Raider", target)]).unwrap();
    while driver.state().turn().step() != step || driver.decision().unwrap().player != ME {
        driver.pass().unwrap();
    }
    assert_eq!(judged(&driver, &Stops::new(3)), Ask);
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

#[rstest]
#[case::a_land("Terramorphic Expanse", 0, Ask)]
#[case::a_land_from_a_creature("Sakura-Tribe Elder", 0, Ask)]
#[case::a_look_at_the_library("Mazemind Tome", 0, Ask)]
#[case::mana_to_store("Crucible of the Spirit Dragon", 0, Ask)]
#[case::mana_to_store_for_a_tap("Fountain of Cho", 0, Ask)]
#[case::mana_to_store_before_the_turn_of_another("Crucible of the Spirit Dragon", 2, Pass)]
#[case::before_the_turn_of_another("Terramorphic Expanse", 2, Pass)]
#[case::a_draw_alone("Mind Stone", 0, Pass)]
fn the_last_moment_to_fetch_or_look_asks_whatever_the_hand_holds(
    #[case] source: &str,
    #[case] active: usize,
    #[case] expected: Verdict,
    #[values(1, 3)] hand: usize,
) {
    let mut board = vec![ready(mtg_testkit::corpus::card(source).unwrap())];
    board.extend((0..4).map(|_| ready(forest())));
    let mut driver = Driver::from_scenario(
        Scenario::new(3)
            .at(3, active, Step::End)
            .hand(1, vec![instant("Dear", 9, &[]); hand])
            .library(1, vec![forest(); 6])
            .battlefield(1, board),
    )
    .unwrap();
    while driver.decision().unwrap().player != ME {
        driver.pass().unwrap();
    }
    assert_eq!(judged(&driver, &Stops::new(3)), expected);
}
