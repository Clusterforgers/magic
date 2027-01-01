//! Goal: what a card does to several objects at once does not depend on the order they lie in (CR 608.2f, 120.3, 704.3):
//! each card is cast on a table and on the same table with every seat's permanents in the opposite order, among them
//! creatures with lifelink, wither and deathtouch and one that makes the others larger, and the two end alike.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::choose::{Target, TargetChoice, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Event, PresetPermanent, characteristics};
use mtg_testkit::cards::{forest, island, mountain, plains, swamp};
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

use crate::boards::{body, cards_of_each_kind};
use crate::pool::{PARTS, part, report};

/// As large as its controller has life, so that what one creature gains is seen in what the next one deals.
const LIFE_LARGE: &str = r#"[{"Static":{"affected":"This","mods":[{"SetPT":{"power":{"Life":"You"},"toughness":{"Life":"You"}}}],"defining":true}}]"#;

/// The creatures of a seat: no two alike in what they do to what is dealt damage, dies or grows beside them.
fn creatures() -> Vec<PresetPermanent> {
    let made = |name: &str, cost: &str, size: i32, rules: &str| {
        let mut card = body(name, cost, &["Human"], size);
        for rule in serde_json::from_str::<Vec<Ability>>(rules).unwrap() {
            card = card.with_rules(rule);
        }
        ready(Arc::new(card))
    };
    let keyword = |word: &str| format!(r#"[{{"Keyword":"{word}"}}]"#);
    vec![
        made("Plain Leech", "{W}", 3, &keyword("Lifelink")),
        made("Plain Blight", "{2}{B}", 2, &keyword("Wither")),
        made(
            "Plain Banner",
            "{1}{R}",
            2,
            r#"[{"Static":{"affected":{"Each":[{"Type":"Creature"},"Other"]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}]"#,
        ),
        made("Plain Adder", "{G}", 1, &keyword("Deathtouch")),
        made("Plain Rock", "{4}", 4, &keyword("Indestructible")),
        made("Plain Giant", "{5}{U}", 7, "[]"),
        made("Plain Avatar", "{4}{W}{W}", 0, LIFE_LARGE),
    ]
}

/// The table `card` is cast on, with each seat's creatures in the opposite order when it is `turned`.
fn table(card: &Arc<CardDefinition>, turned: bool) -> Option<Driver> {
    let field = || {
        let mut field = creatures();
        if turned {
            field.reverse();
        }
        field
    };
    let lands = || {
        [plains, island, swamp, mountain, forest]
            .into_iter()
            .flat_map(|land| (0..3).map(move |_| ready(land())))
    };
    let filler = || (0..3).flat_map(|_| cards_of_each_kind());
    let scenario = Scenario::new(2)
        .seed(5)
        .hand(0, [Arc::clone(card)])
        .life(0, 60)
        .life(1, 60)
        .library(0, filler())
        .library(1, filler())
        .graveyard(0, cards_of_each_kind().into_iter().take(3))
        .battlefield(0, field())
        .battlefield(0, lands())
        .battlefield(1, field())
        .battlefield(1, lands())
        .at(6, 0, Step::Main1);
    Driver::from_scenario(scenario).ok()
}

/// What a game ends as, whichever object is which: life, and the cards of every zone with what lies on them.
fn outcome(driver: &Driver) -> BTreeMap<String, usize> {
    let state = driver.state();
    let mut all = BTreeMap::new();
    for player in state.players() {
        *all.entry(format!("{:?} at {} life", player.id(), player.life()))
            .or_default() += 1;
    }
    for zone in mtg_engine::zones::Zones::all_zones(state.players().len()) {
        for object in state.zone(zone).iter().filter_map(|id| state.object(*id)) {
            let size = characteristics(state, object.id()).map(|it| (it.power, it.toughness));
            let what = object.permanent().map_or_else(String::new, |on| {
                let controller = mtg_engine::characteristics::controller_of(state, object.id());
                format!(
                    " {size:?} tapped {} damage {} counters {:?} of {controller:?}",
                    on.tapped(),
                    on.damage(),
                    on.counters().collect::<Vec<_>>()
                )
            });
            let name = &object.own_card().name;
            *all.entry(format!("{zone:?}: {name}{what}")).or_default() += 1;
        }
    }
    all
}

/// What a target is, whichever object it is: the largest permanent first, an opponent's before one's own.
fn told(driver: &Driver, target: Target) -> (bool, std::cmp::Reverse<Option<i32>>, String) {
    let state = driver.state();
    match target {
        Target::Player(player) => (
            player == PlayerId(0),
            std::cmp::Reverse(None),
            String::new(),
        ),
        Target::Object(named) => {
            let size = characteristics(state, named.id).and_then(|it| it.power);
            let controller = mtg_engine::characteristics::controller_of(state, named.id);
            let name = state.object(named.id).map(|it| it.own_card().name.clone());
            (
                controller == Some(PlayerId(0)),
                std::cmp::Reverse(size),
                name.unwrap_or_default(),
            )
        }
    }
}

/// How the game ends with `card` cast, its targets taken by what they are and every "may" done; none when a player has to choose
/// anything else or chance does.
fn end(card: &Arc<CardDefinition>, turned: bool) -> Option<BTreeMap<String, usize>> {
    let mut driver = table(card, turned)?;
    let own = *driver.state().zone(Zone::Hand(PlayerId(0))).first()?;
    let cast = if card.is_type(CardType::Land) {
        PriorityAction::PlayLand(own)
    } else {
        PriorityAction::CastSpell(own)
    };
    driver.answer(Answer::Priority(cast)).ok()?;
    for _ in 0..40 {
        let state = driver.state();
        let idle = state.stack().is_empty() && state.resolving().is_none();
        let asked = driver.decision().ok()?.clone();
        let given = match &asked.kind {
            DecisionKind::Priority(_) if idle => {
                let chance = |event: &Event| {
                    matches!(
                        event,
                        Event::ChosenAtRandom { .. }
                            | Event::PlayersChosenAtRandom { .. }
                            | Event::KindChosenAtRandom { .. }
                            | Event::LibraryShuffled { .. }
                            | Event::CoinFlipped { .. }
                            | Event::DieRolled { .. }
                    ) || matches!(event, Event::AbilityPutOnStack(it) if it.choices.random_targets > 0)
                };
                return (!driver.engine().events().iter().any(chance)).then(|| outcome(&driver));
            }
            DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
            DecisionKind::PayMana(options) if options.auto_available => {
                Answer::PayMana(PayChoice::Auto)
            }
            DecisionKind::ChooseTargets(options) => {
                let mut choosable = options.legal.clone();
                choosable.sort_by_cached_key(|target| told(&driver, *target));
                choosable.truncate(options.min.max(1).min(options.max) as usize);
                Answer::ChooseTargets(TargetChoice::Targets(choosable))
            }
            DecisionKind::YesNo(_) => Answer::YesNo(YesNoChoice(true)),
            _ => return None,
        };
        driver.answer(given).ok()?;
    }
    None
}

#[rstest]
fn the_order_things_lie_in_changes_nothing(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards = part(at);
    let mut games = 0_usize;
    let mut found = Vec::new();
    for card in &cards {
        let (Some(here), Some(there)) = (end(card, false), end(card, true)) else {
            continue;
        };
        games += 1;
        if here != there {
            let only = |one: &BTreeMap<String, usize>, other: &BTreeMap<String, usize>| {
                let differs = one.iter().filter(|(what, n)| other.get(*what) != Some(*n));
                differs
                    .map(|(what, n)| format!("{n} {what}"))
                    .collect::<Vec<_>>()
                    .join("; ")
            };
            found.push(format!(
                "{}\t{}\tturned: {}",
                card.name,
                only(&here, &there),
                only(&there, &here)
            ));
        }
    }
    println!("turned over {at}: {games} games");
    report("turned_over", at, cards.len(), &found);
}
