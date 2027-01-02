//! Goal: what sees a permanent leave the battlefield sees it leave the game with its owner too (CR 603.6c, 800.4a): each
//! such trigger of every card, the card's own and those that watch others, fires when the owner of a marked permanent
//! leaves the game if it fires when the permanent is exiled.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::refs::{Pred, ZoneKind};
use mtg_cards::trigger::TriggerPattern;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::abilities::AbilitySource;
use mtg_engine::choose::Target;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::{Engine, Event};
use mtg_testkit::cards::{forest, island, mountain, plains, swamp};
use mtg_testkit::scenario::attached_to;
use mtg_testkit::{RandomBot, Scenario, ready};
use rstest::rstest;

use crate::boards::{in_play, is_permanent};
use crate::pool::{PARTS, part, report};
use crate::walk::answer;
use crate::ways::{free, marks, named, until};

/// A trigger on a permanent that leaves the battlefield wherever it goes.
struct Leaving {
    ability: usize,
    own: bool,
}

/// Whether the trigger names a permanent that leaves for any zone: with no zone named, or hand, exile and library each by
/// its name ("leaves the battlefield without dying").
fn leaves_anywhere(when: &TriggerPattern) -> Option<bool> {
    match when {
        TriggerPattern::ZoneChange {
            what,
            from: None | Some(ZoneKind::Battlefield),
            to: None,
        } => Some(what.0.contains(&Pred::This)),
        TriggerPattern::AnyOf(several) => {
            let goes = |zone: ZoneKind| {
                several.iter().find_map(|one| match one {
                    TriggerPattern::ZoneChange {
                        what,
                        from: Some(ZoneKind::Battlefield),
                        to,
                    } if *to == Some(zone) => Some(what.0.contains(&Pred::This)),
                    _ => None,
                })
            };
            goes(ZoneKind::Hand)?;
            goes(ZoneKind::Library)?;
            goes(ZoneKind::Exile)
        }
        _ => None,
    }
}

/// The triggers of `card` on a permanent that leaves for any zone.
fn leavings(card: &CardDefinition) -> Vec<Leaving> {
    let rules = card.rules.iter().enumerate();
    rules
        .filter_map(|(ability, rule)| match rule.as_ref() {
            Ability::Triggered {
                when,
                intervening_if: None,
                ..
            } => leaves_anywhere(when).map(|own| Leaving { ability, own }),
            _ => None,
        })
        .collect()
}

/// An artifact that gives its controller the marked card, then exiles it.
fn altar(mark: &str) -> CardDefinition {
    let mark = serde_json::to_string(mark).unwrap();
    let effects = [
        r#"{"Continuous":{"affected":HERE,"mods":[{"SetController":"You"}],"duration":"Forever"}}"#,
        r#"{"Exile":{"what":HERE}}"#,
    ];
    effects.iter().fold(
        CardDefinition::new("Altar of Ways").with_type(CardType::Artifact),
        |altar, effect| {
            let text =
                format!(r#"{{"Activated":{{"cost":[{{"Mana":"{{0}}"}}],"effects":[{effect}]}}}}"#)
                    .replace("HERE", &format!(r#"{{"Each":[{{"Named":{mark}}}]}}"#));
            altar.with_rules(serde_json::from_str(&text).unwrap())
        },
    )
}

/// Three players: `watcher` and the altar in play for seat 0, the marked card for seat 1, its owner.
fn table(watcher: Option<&Arc<CardDefinition>>, mark: &Arc<CardDefinition>) -> Option<Engine> {
    let bear = || {
        Arc::new(
            CardDefinition::new("Bystander")
                .with_type(CardType::Creature)
                .with_power_toughness(9, 9),
        )
    };
    let own = |card: &Arc<CardDefinition>, seat: usize| {
        let aura = card.subtypes.iter().any(|one| one.0 == "Aura");
        let own = in_play(card);
        if aura { attached_to(own, seat, 0) } else { own }
    };
    let mut mine = vec![ready(bear())];
    mine.extend(watcher.map(|card| own(card, 0)));
    mine.push(ready(Arc::new(altar(&mark.name))));
    for land in [plains, island, swamp, mountain, forest] {
        mine.extend((0..3).map(|_| ready(land())));
    }
    (0..3)
        .fold(Scenario::new(3).seed(11), |made, seat| {
            made.life(seat, 200).library(seat, vec![bear(); 20])
        })
        .battlefield(0, mine)
        // What an Aura of the marked card is on stays when its owner leaves.
        .battlefield(2, [ready(bear())])
        .battlefield(1, [own(mark, 2)])
        .at(6, 0, Step::Main1)
        .build()
        .ok()
}

/// How the marked permanent leaves.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Leaves {
    Exiled,
    WithItsOwner,
}

/// Activates the ability of the altar at `at` and lets everything resolve.
fn activate(engine: &mut Engine, bot: &mut RandomBot, at: usize) -> Option<()> {
    let altar = named(engine, "Altar of Ways")?;
    let Some(DecisionKind::Priority(options)) = engine.decision().map(|asked| &asked.kind) else {
        return None;
    };
    let ability =
        *(options.abilities.iter()).find(|one| one.object == altar && one.ability == at)?;
    let action = PriorityAction::Activate(ability);
    engine.apply(Answer::Priority(action)).ok()?;
    until(engine, bot, free)
}

/// The abilities that trigger on the marked permanent as it leaves, taken over by seat 0 first or not.
fn fired(engine: &Engine, mark: &str, taken: bool, leaves: Leaves) -> Option<Vec<usize>> {
    let marked = named(engine, mark)?;
    let mut engine = engine.clone();
    let mut bot = RandomBot::new(5, 3);
    until(&mut engine, &mut bot, free)?;
    if taken {
        activate(&mut engine, &mut bot, 0)?;
    }
    let held_by = PlayerId::from_index(usize::from(!taken));
    if engine.state().object(marked)?.controller() != held_by {
        return None;
    }
    let begins = engine.events().len();
    match leaves {
        Leaves::Exiled => activate(&mut engine, &mut bot, 1)?,
        Leaves::WithItsOwner => {
            engine.concede(PlayerId(1)).ok()?;
            until(&mut engine, &mut bot, free)?;
        }
    }
    let names = |target: &Target| matches!(target, Target::Object(one) if one.id == marked);
    let mut found: Vec<usize> = (engine.events().get(begins..)?.iter())
        .filter_map(|event| match event {
            Event::AbilityTriggered(one)
                if one.origin == AbilitySource::Printed
                    && one.delayed.is_none()
                    && one.cause.subjects.iter().any(names) =>
            {
                Some(one.ability)
            }
            _ => None,
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    Some(found)
}

/// What the triggers of `card` do not see of a permanent that leaves with its owner, a line each.
fn unseen(card: &Arc<CardDefinition>) -> Vec<String> {
    let leavings = leavings(card);
    let mut found = Vec::new();
    for own in [true, false] {
        let here: Vec<usize> = (leavings.iter())
            .filter(|leaving| leaving.own == own)
            .map(|leaving| leaving.ability)
            .collect();
        if here.is_empty() || !is_permanent(card) {
            continue;
        }
        let marked = if own { vec![Arc::clone(card)] } else { marks() };
        for mark in marked.iter().filter(|mark| is_permanent(mark)) {
            let Some(engine) = table((!own).then_some(card), mark) else {
                continue;
            };
            // What a player controls who leaves the game triggers for nobody, so the card itself is taken over first.
            for taken in if own { vec![true] } else { vec![true, false] } {
                let exiled = fired(&engine, &mark.name, taken, Leaves::Exiled);
                let gone = fired(&engine, &mark.name, taken, Leaves::WithItsOwner);
                let (Some(exiled), Some(gone)) = (exiled, gone) else {
                    continue;
                };
                found.extend(
                    (here.iter())
                        .filter(|at| exiled.contains(at) && !gone.contains(at))
                        .map(|at| {
                            format!("{}\t{at}\t{}\ttaken over: {taken}", card.name, mark.name)
                        }),
                );
            }
        }
    }
    found
}

/// The walk sees a trigger that leaves out the game, and none that names it.
#[rstest]
#[case::any_zone(r#"{"ZoneChange":{"what":["Other"],"from":"Battlefield"}}"#, false)]
#[case::five_zones(
    r#"{"AnyOf":[ZONES,{"ZoneChange":{"what":["Other"],"from":"Battlefield","to":"Outside"}}]}"#,
    false
)]
#[case::without_the_game(r#"{"AnyOf":[ZONES]}"#, true)]
fn a_permanent_gone_with_its_owner_is_missed_only_where_it_is_not_named(
    #[case] when: &str,
    #[case] missed: bool,
) {
    let zones = ["Hand", "Library", "Exile"].map(|zone| {
        format!(r#"{{"ZoneChange":{{"what":["Other"],"from":"Battlefield","to":"{zone}"}}}}"#)
    });
    let when = when.replace("ZONES", &zones.join(","));
    let rule =
        format!(r#"{{"Triggered":{{"when":{when},"effects":[{{"GainLife":{{"amount":1}}}}]}}}}"#);
    let card = CardDefinition::new("Watcher of Leavings")
        .with_type(CardType::Enchantment)
        .with_rules(serde_json::from_str(&rule).unwrap());
    assert_eq!(!unseen(&Arc::new(card)).is_empty(), missed);
}

#[rstest]
fn what_sees_a_permanent_leave_sees_it_leave_with_its_owner(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards = part(at);
    let watching: Vec<_> = (cards.iter())
        .filter(|card| !leavings(card).is_empty())
        .collect();
    let found: Vec<String> = watching.iter().flat_map(|card| unseen(card)).collect();
    report("gone", at, watching.len(), &found);
}
