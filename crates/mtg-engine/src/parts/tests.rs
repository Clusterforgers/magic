//! Goal: a cost is read into the parts the engine pays (life, counters removed from the source, sacrifices, discards, exiles from a graveyard, taps and returns to hand) with fixed amounts, and the name of the part is given for an amount it cannot count; each pick offers exactly the objects of its zone that the payer controls or holds, match its filter and are untapped for a tap, never the objects barred; each part pays with the event the engine already logs for it; a part is payable only with the life, the counters and the candidates it needs.
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use rstest::rstest;

use super::*;
use crate::counters::CountersChanged;
use crate::events::ZoneCause;
use crate::fixtures::{creature, setup};
use crate::zones::Zone;

const ME: PlayerId = PlayerId(0);

fn item(json: &str) -> CostItem {
    serde_json::from_str(json).unwrap()
}

fn artifact(name: &str) -> Arc<CardDefinition> {
    Arc::new(CardDefinition::new(name).with_type(CardType::Artifact))
}

/// Seat 0 holds a Bear and a Relic, controls the Source (with three charge counters), a Wolf, an Ogre (tapped) and a
/// Relic, and has a Bear and an Elk in the graveyard; seat 1 controls a Giant.
fn game() -> GameState {
    let mut game = setup(
        vec![
            vec![creature("Held Bear", 2, 2), artifact("Held Relic")],
            vec![],
        ],
        vec![
            vec![
                creature("Source", 1, 1),
                creature("Wolf", 2, 2),
                creature("Ogre", 3, 3),
                artifact("Relic"),
            ],
            vec![creature("Giant", 5, 5)],
        ],
    );
    game.players[0].battlefield[0].counters = vec![(CounterKind::Charge, 3)];
    game.players[0].battlefield[2].tapped = true;
    game.players[0].graveyard = vec![creature("Dead Bear", 2, 2), creature("Dead Elk", 1, 1)];
    GameState::from_setup(&game).unwrap()
}

fn named(game: &GameState, name: &str) -> ObjectId {
    game.objects()
        .find(|object| object.card().name == name)
        .map(crate::object::GameObject::id)
        .unwrap()
}

fn names(game: &GameState, ids: &[ObjectId]) -> Vec<String> {
    let mut found: Vec<String> = ids
        .iter()
        .map(|id| game.object(*id).unwrap().card().name.clone())
        .collect();
    found.sort();
    found
}

fn payer<'a>(game: &'a GameState, barred: &'a [ObjectId]) -> Payer<'a> {
    Payer {
        state: game,
        player: ME,
        source: named(game, "Source"),
        barred,
        granter: None,
        pays: crate::r4707_pay_costs::PaysFor::Cost,
    }
}

fn part(json: &str) -> Part {
    Part::read(&item(json)).unwrap().unwrap()
}

#[rstest]
#[case::life(r#"{"PayLife":2}"#, Part::Life(2))]
#[case::counters(
    r#"{"RemoveCounters":{"counter":"charge","count":2}}"#,
    Part::Counters { counter: CounterKind::Charge, count: 2 }
)]
#[case::one_sacrifice(
    r#"{"Sacrifice":{"filter":[{"Type":"Creature"}]}}"#,
    Part::Pick(Pick { kind: Kind::Sacrifice, filter: Selector(vec![mtg_cards::refs::Pred::Type(CardType::Creature)]), count: 1, reads_x: false, alike: None, up_to: false, r6702_total: false, r122_crew: false, })
)]
#[case::two_discards(
    r#"{"Discard":{"count":2}}"#,
    Part::Pick(Pick { kind: Kind::Discard, filter: Selector::default(), count: 2, reads_x: false, alike: None, up_to: false, r6702_total: false, r122_crew: false, })
)]
fn a_part_is_read_with_its_fixed_amount(#[case] json: &str, #[case] expected: Part) {
    assert_eq!(Part::read(&item(json)), Ok(Some(expected)));
}

#[rstest]
#[case::mana(r#"{"Mana":"{1}"}"#)]
#[case::tap(r#""Tap""#)]
#[case::sacrificing_the_source(r#""SacrificeSelf""#)]
fn what_is_not_a_part_is_not_read_as_one(#[case] json: &str) {
    assert_eq!(Part::read(&item(json)), Ok(None));
}

#[test]
fn a_counter_of_any_kind_from_the_source_is_a_pick() {
    let part = Part::read(&item(r#"{"RemoveCounters":{"count":2}}"#)).unwrap();
    assert!(
        matches!(part, Some(Part::Pick(pick)) if pick.kind == Kind::Counter && pick.count == 2)
    );
}

#[rstest]
#[case::life(r#"{"PayLife":{"Life":"You"}}"#, "Cost.PayLife.Counted")]
#[case::energy(r#"{"PayEnergy":{"Life":"You"}}"#, "Cost.PayEnergy.Counted")]
#[case::counters(
    r#"{"RemoveCounters":{"counter":"charge","count":{"Life":"You"}}}"#,
    "Cost.RemoveCounters.Counted"
)]
#[case::sacrifice(
    r#"{"Sacrifice":{"filter":[],"count":{"Life":"You"}}}"#,
    "Cost.Sacrifice.Counted"
)]
#[case::negative(r#"{"PayLife":-1}"#, "Cost.PayLife.Counted")]
fn an_amount_that_is_not_a_fixed_number_is_named(#[case] json: &str, #[case] name: &str) {
    assert_eq!(Part::read(&item(json)), Err(name));
}

#[rstest]
#[case::creatures_you_control(r#"{"Sacrifice":{"filter":[{"Type":"Creature"}]}}"#, &[], &["Ogre", "Source", "Wolf"])]
#[case::not_the_source(r#"{"Sacrifice":{"filter":[{"Type":"Creature"}]}}"#, &["Source"], &["Ogre", "Wolf"])]
#[case::an_artifact(r#"{"Sacrifice":{"filter":[{"Type":"Artifact"}]}}"#, &[], &["Relic"])]
#[case::cards_of_the_hand(r#"{"Discard":{}}"#, &[], &["Held Bear", "Held Relic"])]
#[case::a_creature_card_of_the_hand(
    r#"{"Discard":{"filter":[{"Type":"Creature"}]}}"#,
    &[],
    &["Held Bear"]
)]
#[case::the_graveyard(r#"{"ExileFromGraveyard":{"filter":[]}}"#, &[], &["Dead Bear", "Dead Elk"])]
#[case::only_untapped_permanents(
    r#"{"TapPermanents":{"filter":[{"Type":"Creature"}]}}"#,
    &[],
    &["Source", "Wolf"]
)]
#[case::untapped_and_not_barred(
    r#"{"TapPermanents":{"filter":[{"Type":"Creature"}]}}"#,
    &["Source"],
    &["Wolf"]
)]
#[case::untapped_creatures_for_their_power(
    r#"{"TapPower":{"filter":[{"Type":"Creature"}],"power":2}}"#,
    &[],
    &["Source", "Wolf"]
)]
#[case::c11c_a_permanent_with_the_counter(
    r#"{"RemoveCounters":{"counter":"charge","from":[]}}"#,
    &[],
    &["Source"]
)]
#[case::c11c_a_creature_with_the_counter(
    r#"{"RemoveCounters":{"counter":"charge","from":[{"Type":"Creature"}]}}"#,
    &[],
    &["Source"]
)]
#[case::c11c_not_the_barred(
    r#"{"RemoveCounters":{"counter":"charge","from":[]}}"#,
    &["Source"],
    &[]
)]
#[case::c11c_no_artifact_with_the_counter(
    r#"{"RemoveCounters":{"counter":"charge","from":[{"Type":"Artifact"}]}}"#,
    &[],
    &[]
)]
#[case::w2f_a_creature_with_any_counter(r#"{"RemoveCounters":{"from":[{"Type":"Creature"}]}}"#, &[], &["Source"])]
#[case::w2f_no_artifact_with_any_counter(r#"{"RemoveCounters":{"from":[{"Type":"Artifact"}]}}"#, &[], &[])]
#[case::the_tapped_creature_to_untap(r#"{"UntapPermanents":{"filter":[{"Type":"Creature"}]}}"#, &[], &["Ogre"])]
#[case::a_land_to_return(r#"{"ReturnToHand":{"filter":[{"Type":"Artifact"}]}}"#, &[], &["Relic"])]
fn a_pick_offers_what_the_player_may_take(
    #[case] json: &str,
    #[case] barred: &[&str],
    #[case] expected: &[&str],
) {
    let game = game();
    let barred: Vec<ObjectId> = barred.iter().map(|name| named(&game, name)).collect();
    let Part::Pick(pick) = part(json) else {
        panic!("a pick was expected");
    };
    assert_eq!(
        names(&game, &pick.candidates(&payer(&game, &barred))),
        expected
    );
}

#[rstest]
#[case::life_it_has(r#"{"PayLife":20}"#, true)]
#[case::more_life_than_it_has(r#"{"PayLife":21}"#, false)]
#[case::counters_it_has(r#"{"RemoveCounters":{"counter":"charge","count":3}}"#, true)]
#[case::more_counters_than_it_has(r#"{"RemoveCounters":{"counter":"charge","count":4}}"#, false)]
#[case::counters_of_another_kind(r#"{"RemoveCounters":{"counter":"poison"}}"#, false)]
#[case::two_creatures_to_sacrifice(
    r#"{"Sacrifice":{"filter":[{"Type":"Creature"}],"count":3}}"#,
    true
)]
#[case::four_creatures_to_sacrifice(
    r#"{"Sacrifice":{"filter":[{"Type":"Creature"}],"count":4}}"#,
    false
)]
#[case::power_the_untapped_creatures_have(
    r#"{"TapPower":{"filter":[{"Type":"Creature"}],"power":3}}"#,
    true
)]
#[case::more_power_than_the_untapped_creatures_have(
    r#"{"TapPower":{"filter":[{"Type":"Creature"}],"power":4}}"#,
    false
)]
#[case::c11c_a_permanent_with_the_counter(
    r#"{"RemoveCounters":{"counter":"charge","from":[{"Type":"Creature"}]}}"#,
    true
)]
#[case::clj1d_a_permanent_with_that_many_counters(
    r#"{"RemoveCounters":{"counter":"charge","count":3,"from":[{"Type":"Creature"}]}}"#,
    true
)]
#[case::clj1d_no_permanent_with_that_many_counters(
    r#"{"RemoveCounters":{"counter":"charge","count":4,"from":[{"Type":"Creature"}]}}"#,
    false
)]
#[case::c11c_no_permanent_with_the_counter(
    r#"{"RemoveCounters":{"counter":"poison","from":[]}}"#,
    false
)]
#[case::w2f_a_permanent_with_any_counter(r#"{"RemoveCounters":{"from":[]}}"#, true)]
#[case::clj1d_counters_of_any_kind_on_one_permanent(
    r#"{"RemoveCounters":{"count":3,"from":[]}}"#,
    true
)]
#[case::three_cards_to_discard(r#"{"Discard":{"count":3}}"#, false)]
#[case::two_cards_to_discard(r#"{"Discard":{"count":2}}"#, true)]
#[case::counters_put_on_the_source(r#"{"PutCounters":{"counter":"charge","count":2}}"#, true)]
#[case::exerting_the_source(r#""Exert""#, true)]
#[case::untapping_the_one_tapped_creature(
    r#"{"UntapPermanents":{"filter":[{"Type":"Creature"}]}}"#,
    true
)]
#[case::untapping_two_tapped_creatures(
    r#"{"UntapPermanents":{"filter":[{"Type":"Creature"}],"count":2}}"#,
    false
)]
#[case::untapping_a_tapped_artifact(
    r#"{"UntapPermanents":{"filter":[{"Type":"Artifact"}]}}"#,
    false
)]
#[case::three_counters_among_the_creatures(
    r#"{"RemoveCountersAmong":{"counter":"charge","count":3,"from":[{"Type":"Creature"}]}}"#,
    true
)]
#[case::four_counters_among_the_creatures(
    r#"{"RemoveCountersAmong":{"counter":"charge","count":4,"from":[{"Type":"Creature"}]}}"#,
    false
)]
#[case::counters_among_the_artifacts(
    r#"{"RemoveCountersAmong":{"count":1,"from":[{"Type":"Artifact"}]}}"#,
    false
)]
fn a_part_is_payable_with_what_it_needs(#[case] json: &str, #[case] payable: bool) {
    let game = game();
    assert_eq!(
        part(json).payable(&payer(&game, &[]), &[]).is_some(),
        payable
    );
}

#[test]
fn a_part_leaves_what_the_mana_may_need_when_it_can() {
    let game = game();
    let (wolf, source, ogre) = (
        named(&game, "Wolf"),
        named(&game, "Source"),
        named(&game, "Ogre"),
    );
    let one = part(r#"{"Sacrifice":{"filter":[{"Type":"Creature"}]}}"#);
    let taken = one.payable(&payer(&game, &[]), &[wolf, source]).unwrap();
    assert_eq!(taken, [ogre]);
    let all = part(r#"{"Sacrifice":{"filter":[{"Type":"Creature"}],"count":3}}"#);
    let taken = all.payable(&payer(&game, &[]), &[wolf]).unwrap();
    assert_eq!(
        taken.len(),
        3,
        "what the mana needs is given when nothing else is left"
    );
    assert_eq!(taken.last(), Some(&wolf));
}

#[test]
fn the_parts_of_a_cost_are_paid_with_the_events_the_engine_logs() {
    let game = game();
    let (source, wolf, relic) = (
        named(&game, "Source"),
        named(&game, "Wolf"),
        named(&game, "Relic"),
    );
    let (held, dead) = (named(&game, "Held Bear"), named(&game, "Dead Bear"));
    let events = |json: &str, picked: &[ObjectId]| part(json).events(&game, ME, source, picked);
    assert_eq!(
        events(r#"{"PayLife":2}"#, &[]),
        [Event::LifePaid {
            player: ME,
            amount: 2,
            beyond: 0
        }]
    );
    assert_eq!(events(r#"{"PayLife":0}"#, &[]), []);
    assert_eq!(
        events(r#"{"RemoveCounters":{"counter":"charge","count":2}}"#, &[]),
        [Event::CountersChanged(CountersChanged {
            on: crate::choose::Target::Object(game.object(source).unwrap().reference()),
            counter: CounterKind::Charge,
            delta: -2,
        })]
    );
    assert_eq!(
        events(
            r#"{"RemoveCounters":{"counter":"charge","from":[{"Type":"Creature"}]}}"#,
            &[wolf]
        ),
        [Event::CountersChanged(CountersChanged {
            on: crate::choose::Target::Object(game.object(wolf).unwrap().reference()),
            counter: CounterKind::Charge,
            delta: -1,
        })],
        "a picked permanent loses one counter of the kind"
    );
    assert_eq!(
        events(r#"{"Sacrifice":{"filter":[]}}"#, &[relic]),
        [Event::ZoneChanged {
            object: relic,
            from: Zone::Battlefield,
            to: Zone::Graveyard(ME),
            cause: ZoneCause::Sacrificed,
        }]
    );
    assert_eq!(
        events(r#"{"Discard":{}}"#, &[held]),
        [Event::CardDiscarded {
            player: ME,
            object: held
        }]
    );
    assert_eq!(
        events(r#"{"ExileFromGraveyard":{"filter":[]}}"#, &[dead]),
        [Event::ZoneChanged {
            object: dead,
            from: Zone::Graveyard(ME),
            to: Zone::Exile,
            cause: ZoneCause::Exiled,
        }]
    );
    assert_eq!(
        events(r#"{"TapPermanents":{"filter":[]}}"#, &[wolf]),
        [Event::PermanentTapped { object: wolf }]
    );
    assert_eq!(
        events(r#"{"ReturnToHand":{"filter":[]}}"#, &[relic]),
        [Event::ZoneChanged {
            object: relic,
            from: Zone::Battlefield,
            to: Zone::Hand(ME),
            cause: ZoneCause::Moved,
        }]
    );
}

#[rstest]
#[case::sacrifice(
    r#"{"Sacrifice":{"filter":[{"Type":"Creature"}]}}"#,
    "Sacrifice a creature."
)]
#[case::sacrifice_two(
    r#"{"Sacrifice":{"filter":[{"Type":"Creature"}],"count":2}}"#,
    "Sacrifice 2 creatures."
)]
#[case::discard(r#"{"Discard":{}}"#, "Discard a card.")]
#[case::exile(
    r#"{"ExileFromGraveyard":{"filter":[{"Type":"Creature"}]}}"#,
    "Exile a creature card from your graveyard."
)]
#[case::exile_any(
    r#"{"ExileFromGraveyard":{"filter":[]}}"#,
    "Exile a card from your graveyard."
)]
#[case::tap(
    r#"{"TapPermanents":{"filter":[{"Type":"Creature"}]}}"#,
    "Tap an untapped creature you control."
)]
#[case::tap_two(
    r#"{"TapPermanents":{"filter":[{"Type":"Creature"}],"count":2}}"#,
    "Tap 2 untapped creatures you control."
)]
#[case::tap_for_power(
    r#"{"TapPower":{"filter":[{"Type":"Creature"}],"power":3}}"#,
    "Tap any number of untapped creatures you control with total power 3 or more."
)]
#[case::w2f_any_counter(
    r#"{"RemoveCounters":{"from":[{"Type":"Creature"}]}}"#,
    "Remove a counter from a creature you control"
)]
#[case::return_one(
    r#"{"ReturnToHand":{"filter":[{"Type":"Land"}]}}"#,
    "Return a land you control to its owner's hand."
)]
#[case::sacrifice_up_to(
    r#"{"R6702SacrificeUpTo":{"filter":[],"most":3}}"#,
    "Sacrifice up to 3 permanents."
)]
fn a_pick_is_asked_in_the_words_of_a_card(#[case] json: &str, #[case] words: &str) {
    let Part::Pick(pick) = part(json) else {
        panic!("a pick was expected");
    };
    assert_eq!(pick.text(), words);
}

#[test]
fn a_cost_of_parts_has_the_names_a_refusal_gives() {
    let cost: Cost = serde_json::from_str(
        r#"[{"PayLife":1},{"RemoveCounters":{"counter":"charge"}},{"Sacrifice":{"filter":[]}},{"Discard":{}},{"ExileFromGraveyard":{"filter":[]}},{"TapPermanents":{"filter":[]}},{"TapPower":{"filter":[],"power":3}},{"ReturnToHand":{"filter":[]}}]"#,
    )
    .unwrap();
    let named: Vec<&str> = cost
        .0
        .iter()
        .map(|item| Part::read(item).unwrap().unwrap().name())
        .collect();
    assert_eq!(
        named,
        [
            "Cost.PayLife",
            "Cost.RemoveCounters",
            "Cost.Sacrifice",
            "Cost.Discard",
            "Cost.ExileFromGraveyard",
            "Cost.TapPermanents",
            "Cost.TapPower",
            "Cost.ReturnToHand"
        ]
    );
}

#[rstest]
#[case::w2f_the_kind_chosen(&[CounterKind::Other("shield".into())], CounterKind::Other("shield".into()))]
#[case::w2f_the_first_kind_held_when_none_was_chosen(&[], CounterKind::Charge)]
fn a_counter_of_any_kind_takes_the_kind_chosen(
    #[case] kinds: &[CounterKind],
    #[case] expected: CounterKind,
) {
    let game = game();
    let source = named(&game, "Source");
    let any = part(r#"{"RemoveCounters":{"from":[{"Type":"Creature"}]}}"#);
    assert_eq!(
        any.w2f_events(&game, (ME, source), &[source], &mut Chosen::new(kinds, &[])),
        [Event::CountersChanged(CountersChanged {
            on: crate::choose::Target::Object(game.object(source).unwrap().reference()),
            counter: expected,
            delta: -1,
        })]
    );
}

#[rstest]
#[case::damage(r#"{"DamageToYou":3}"#, "Cost.DamageToYou")]
#[case::unattach(r#""Unattach""#, "Cost.Unattach")]
#[case::exile_top(r#"{"ExileTop":2}"#, "Cost.ExileTop")]
#[case::draw(r#"{"Draw":2}"#, "Cost.Draw")]
#[case::discard_random(r#"{"DiscardRandom":1}"#, "Cost.DiscardRandom")]
#[case::evidence(r#"{"CollectEvidence":4}"#, "Cost.CollectEvidence")]
#[case::blight(r#"{"Blight":1}"#, "Cost.Blight")]
#[case::behold(r#"{"Behold":{"filter":[]}}"#, "Cost.Behold")]
#[case::to_library(r#"{"ToLibrary":{"from":"Hand","filter":[]}}"#, "Cost.ToLibrary")]
#[case::forage(r#""Forage""#, "Cost.Forage")]
#[case::any_graveyard(
    r#"{"ExileFromGraveyard":{"filter":[],"any_player":true}}"#,
    "Cost.ExileFromGraveyard"
)]
fn the_new_parts_are_read_and_named(#[case] json: &str, #[case] name: &str) {
    assert_eq!(part(json).name(), name);
}

#[rstest]
#[case::damage(r#"{"DamageToYou":{"Life":"You"}}"#, "Cost.DamageToYou.Counted")]
#[case::exile_top(r#"{"ExileTop":{"Life":"You"}}"#, "Cost.ExileTop.Counted")]
#[case::draw(r#"{"Draw":{"Life":"You"}}"#, "Cost.Draw.Counted")]
#[case::discard_random(r#"{"DiscardRandom":{"Life":"You"}}"#, "Cost.DiscardRandom.Counted")]
#[case::blight(r#"{"Blight":{"Life":"You"}}"#, "Cost.Blight.Counted")]
#[case::library_zone(r#"{"ToLibrary":{"from":"Exile","filter":[]}}"#, "Cost.ToLibrary.Zone")]
fn the_new_parts_name_what_they_cannot_count(#[case] json: &str, #[case] name: &str) {
    assert_eq!(Part::read(&item(json)), Err(name));
}

#[rstest]
#[case::draw_one(r#"{"Draw":1}"#, true)]
#[case::draw_the_whole_library(r#"{"Draw":5}"#, true)]
#[case::draw_more_than_the_library_holds(r#"{"Draw":6}"#, false)]
#[case::discard_one_at_random(r#"{"DiscardRandom":1}"#, true)]
#[case::discard_the_whole_hand(r#"{"DiscardRandom":2}"#, true)]
#[case::discard_more_than_the_hand_holds(r#"{"DiscardRandom":3}"#, false)]
fn a_draw_or_random_discard_is_payable_only_with_the_cards(#[case] json: &str, #[case] ok: bool) {
    let game = game();
    assert_eq!(part(json).payable(&payer(&game, &[]), &[]).is_some(), ok);
}

#[test]
fn a_draw_is_paid_by_drawing_the_top_cards() {
    let game = game();
    let events = part(r#"{"Draw":2}"#).events(&game, ME, named(&game, "Source"), &[]);
    assert_eq!(events.len(), 2);
    assert!(
        events
            .iter()
            .all(|event| matches!(event, Event::CardDrawn { player, .. } if *player == ME))
    );
}

#[test]
fn a_random_discard_logs_its_pick_before_the_discard_and_takes_a_card_of_the_hand() {
    let game = game();
    let source = named(&game, "Source");
    let events = part(r#"{"DiscardRandom":1}"#).events(&game, ME, source, &[]);
    let [
        Event::ChosenAtRandom { cards },
        Event::CardDiscarded { player, object },
    ] = events.as_slice()
    else {
        panic!("a pick and a discard: {events:?}");
    };
    assert_eq!((cards.as_slice(), *player), ([*object].as_slice(), ME));
    assert!(game.zone(Zone::Hand(ME)).contains(object));
    let again = part(r#"{"DiscardRandom":1}"#).events(&game, ME, source, &[]);
    assert_eq!(events, again, "the same state picks the same card");
}

#[test]
fn a_random_discard_never_takes_the_card_it_is_paid_for() {
    let game = game();
    let hand = game.zone(Zone::Hand(ME)).to_vec();
    for cast in &hand {
        let others = u32::try_from(hand.len() - 1).unwrap();
        let all = part(&format!(r#"{{"DiscardRandom":{others}}}"#));
        let events = all.events(&game, ME, *cast, &[]);
        let discarded = events.iter().filter_map(|event| match event {
            Event::CardDiscarded { object, .. } => Some(*object),
            _ => None,
        });
        let mut discarded: Vec<_> = discarded.collect();
        discarded.sort();
        let mut rest: Vec<_> = hand.iter().copied().filter(|card| card != cast).collect();
        rest.sort();
        assert_eq!(discarded, rest);
    }
}

/// The game with three ectoplasm on seat 0.
fn holding_ectoplasm() -> GameState {
    let mut game = game();
    game.players[0]
        .counters
        .insert(CounterKind::Other("ectoplasm".to_owned()), 3);
    game
}

#[rstest]
#[case::the_counters_it_holds(
    r#"{"SpendCounters":{"counter":{"Other":"ectoplasm"},"count":3}}"#,
    true
)]
#[case::one_by_default(r#"{"SpendCounters":{"counter":{"Other":"ectoplasm"}}}"#, true)]
#[case::more_than_it_holds(
    r#"{"SpendCounters":{"counter":{"Other":"ectoplasm"},"count":4}}"#,
    false
)]
#[case::counters_of_another_kind(r#"{"SpendCounters":{"counter":"poison"}}"#, false)]
#[case::none_at_all(
    r#"{"SpendCounters":{"counter":{"Other":"ectoplasm"},"count":0}}"#,
    true
)]
fn spending_counters_is_payable_only_with_the_counters_the_player_holds(
    #[case] json: &str,
    #[case] payable: bool,
) {
    let game = holding_ectoplasm();
    assert_eq!(
        part(json).payable(&payer(&game, &[]), &[]).is_some(),
        payable
    );
}

#[test]
fn spending_counters_is_read_as_a_part_and_paid_by_taking_them_off_the_player() {
    let game = holding_ectoplasm();
    let spend = part(r#"{"SpendCounters":{"counter":{"Other":"ectoplasm"},"count":2}}"#);
    assert_eq!(
        spend,
        Part::Spend {
            counter: CounterKind::Other("ectoplasm".to_owned()),
            count: 2
        }
    );
    assert_eq!(spend.name(), "Cost.SpendCounters");
    assert_eq!(spend.text(), "Spend 2 ectoplasm");
    assert_eq!(
        spend.events(&game, ME, named(&game, "Source"), &[]),
        [Event::CountersChanged(CountersChanged {
            on: crate::choose::Target::Player(ME),
            counter: CounterKind::Other("ectoplasm".to_owned()),
            delta: -2,
        })]
    );
    let none = part(r#"{"SpendCounters":{"counter":{"Other":"ectoplasm"},"count":0}}"#);
    assert_eq!(none.events(&game, ME, named(&game, "Source"), &[]), []);
}

#[test]
fn spending_a_counted_amount_of_counters_is_named_and_x_takes_what_is_held() {
    let counted = r#"{"SpendCounters":{"counter":{"Other":"ectoplasm"},"count":{"Life":"You"}}}"#;
    assert_eq!(
        Part::read(&item(counted)),
        Err("Cost.SpendCounters.Counted")
    );
    let game = holding_ectoplasm();
    let x = part(r#"{"SpendCounters":{"counter":{"Other":"ectoplasm"},"count":"X"}}"#);
    assert!(x.is_counted());
    assert_eq!(x.most(&payer(&game, &[])), Some(3));
    assert_eq!(
        x.at(2),
        Part::Spend {
            counter: CounterKind::Other("ectoplasm".to_owned()),
            count: 2
        }
    );
}

#[rstest]
fn r6601_blight_x_puts_the_x_announced_on_one_creature(#[values(0, 1, 4)] x: u32) {
    let read = part(r#"{"Blight":"X"}"#);
    assert!(read.is_counted());
    assert!(matches!(
        read.at(x),
        Part::Pick(Pick { kind: Kind::Blight(n), count: 1, .. }) if n == x
    ));
}

#[rstest]
#[case::no_counters_at_all(r#""PutCounter""#, "charge", false)]
#[case::no_such_counters(r#"{"PutCounterOf":"-1/-1"}"#, "-1/-1", false)]
#[case::other_counters(r#"{"PutCounterOf":"-1/-1"}"#, "charge", true)]
fn counters_a_rule_forbids_are_no_payment(
    #[case] action: &str,
    #[case] counter: &str,
    #[case] payable: bool,
) {
    let rule = format!(
        r#"{{"Rule":{{"rule":{{"Cant":{{"who":{{"Each":[{{"Type":"Creature"}}]}},"action":{action}}}}}}}}}"#
    );
    let ban = CardDefinition::new("Ban")
        .with_type(CardType::Enchantment)
        .with_rules(serde_json::from_str(&rule).unwrap());
    let board = vec![creature("Source", 1, 1), Arc::new(ban)];
    let game = GameState::from_setup(&setup(vec![vec![], vec![]], vec![board, vec![]])).unwrap();
    let put = part(&format!(r#"{{"PutCounters":{{"counter":"{counter}"}}}}"#));
    assert_eq!(put.payable(&payer(&game, &[]), &[]).is_some(), payable);
}

/// `game` with the Source attached to the tapped Ogre, or to the Giant of seat 1.
fn attached_game(host: (usize, usize)) -> GameState {
    let mut game = setup(
        vec![vec![], vec![]],
        vec![
            vec![
                creature("Source", 1, 1),
                creature("Wolf", 2, 2),
                creature("Ogre", 3, 3),
            ],
            vec![creature("Giant", 5, 5)],
        ],
    );
    game.players[0].battlefield[0].attached_to = Some(host);
    game.players[0].battlefield[2].tapped = true;
    GameState::from_setup(&game).unwrap()
}

#[rstest]
#[case::tap_the_enchanted_creature(r#"{"TapPermanents":{"filter":[{"Is":"Attached"},{"Type":"Creature"}]}}"#, (0, 1), &["Wolf"])]
#[case::a_tapped_host_is_no_tap(r#"{"TapPermanents":{"filter":[{"Is":"Attached"},{"Type":"Creature"}]}}"#, (0, 2), &[])]
#[case::sacrifice_the_enchanted_creature(r#"{"Sacrifice":{"filter":[{"Is":"Attached"},{"Type":"Creature"}]}}"#, (0, 2), &["Ogre"])]
#[case::not_a_host_of_another_player(r#"{"Sacrifice":{"filter":[{"Is":"Attached"},{"Type":"Creature"}]}}"#, (1, 0), &[])]
#[case::untap_the_tapped_creatures(r#"{"UntapPermanents":{"filter":[{"Type":"Creature"}],"count":2}}"#, (0, 1), &["Ogre"])]
fn gn1k_a_pick_of_the_enchanted_permanent_is_only_that_one(
    #[case] json: &str,
    #[case] host: (usize, usize),
    #[case] expected: &[&str],
) {
    let game = attached_game(host);
    let Part::Pick(pick) = part(json) else {
        panic!("a pick was expected");
    };
    assert_eq!(names(&game, &pick.candidates(&payer(&game, &[]))), expected);
}

#[rstest]
#[case::exiled(
    r#"{"R112ExileFromOneGraveyard":{"filter":[{"Type":"Creature"}],"count":2}}"#,
    "Exile 2 creature cards from a single graveyard."
)]
#[case::put_on_the_bottom(
    r#"{"R113BottomFromOneGraveyard":{"filter":[],"count":2}}"#,
    "Put 2 cards from a single graveyard on the bottom of their owner's library."
)]
#[case::of_one_name(
    r#"{"AlikeFromHand":{"discard":true,"count":2,"filter":[],"alike":"SameName"}}"#,
    "Discard 2 cards with the same name"
)]
fn cle3_a_part_names_each_clause_once(#[case] json: &str, #[case] words: &str) {
    let Part::Pick(pick) = part(json) else {
        panic!("a pick");
    };
    assert_eq!(pick.text(), words);
}
