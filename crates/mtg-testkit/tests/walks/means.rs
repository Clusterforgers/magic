//! Goal: nobody is asked for what cannot be done (CR 608.2d): every "you may" of every card is asked again with the means for it gone (the hand, the graveyards, the other permanents, the counters, the source itself) while its spell or ability waits, and a yes the engine takes does something.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{Target, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::events::ResolutionOutcome;
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event};
use mtg_testkit::RandomBot;
use rstest::rstest;

use crate::pool::{PARTS, part, report};
use crate::walk::{Check, answer, walked};

/// Ways a yes is followed before it counts as one that does nothing.
const WAYS: u64 = 48;
/// Answers one resolution may take.
const MOST_ANSWERS: usize = 80;
/// Questions of one resolution that are looked at.
const MOST_ASKED: usize = 6;

/// The cards whose yes may come to nothing, by the rule that lets it be asked.
const ACCEPTED: &[(&str, &[&str])] = &[
    (
        "the player chooses a color or an opponent after the yes, and only that choice tells what comes of it (CR 608.2d)",
        &["Shyft", "Vislor Turlough"],
    ),
    (
        "a price may be paid although nothing comes of it (CR 118.12)",
        &["Elven Passage"],
    ),
    (
        "the next pass asks for its own payment, which may be refused (CR 118.12)",
        &["Forgotten Lore", "Shrouded Lore"],
    ),
    (
        "the offer is counted by who takes it, whatever the creatures on the battlefield (CR 207.2c)",
        &["Tempt with Glory"],
    ),
    (
        "its owner is offered the same land once more after its controller, who is the same player here",
        &["Pendant of Prosperity"],
    ),
    (
        "a hand without cards may be discarded, and nothing is drawn for no card or no attacked player (CR 701.9a)",
        &["Amber Gristle O'Maul", "U.S.S. Enterprise-C, Time-Tossed"],
    ),
];

/// What is taken away while the ability waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Without {
    /// Nothing: the board as it is.
    Nothing,
    /// The cards of every hand.
    Hands,
    /// The cards of every graveyard.
    Graveyards,
    /// Every permanent but the source, the targets and what the event was about.
    Others,
    /// Hands, graveyards, counters of the players and every other permanent.
    Means,
    /// The same, and what stays is tapped.
    MeansTapped,
    /// The same, and the source as well.
    Source,
    /// Everything there is, the targets too.
    Everything,
}

impl Without {
    /// Every way to be without.
    const ALL: [Without; 8] = [
        Without::Nothing,
        Without::Hands,
        Without::Graveyards,
        Without::Others,
        Without::Means,
        Without::MeansTapped,
        Without::Source,
        Without::Everything,
    ];

    /// Whether the hands and graveyards go together with the permanents.
    const fn is_bare(self) -> bool {
        !matches!(
            self,
            Without::Nothing | Without::Hands | Without::Graveyards | Without::Others
        )
    }
}

/// The spell or ability of the card called `name` on top of the stack that may ask a "may", by a name of its own.
fn waiting(engine: &Engine, name: &str) -> Option<String> {
    let state = engine.state();
    let top = state.object(*state.stack().last()?)?;
    let Some(ability) = top.ability() else {
        let card = top.own_card();
        return (card.name == name).then(|| "spell".to_owned());
    };
    let source = state.object(ability.source().id)?;
    (source.own_card().name == name && asks(&serde_json::to_string(ability.rules()).ok()?))
        .then(|| format!("{:?}#{}", ability.origin(), ability.index()))
}

/// Whether rules written so ask a player whether to do something.
fn asks(rules: &str) -> bool {
    ["\"May\"", "\"Pay", "\"CastFromZone\"", "\"Retarget"]
        .iter()
        .any(|word| rules.contains(word))
}

/// Takes from `game` what `without` says, the top of the stack staying there; `None` when the ability is gone with it.
#[allow(clippy::too_many_lines)]
fn strip(game: &mut Engine, without: Without) -> Option<()> {
    let state = game.state();
    let top = *state.stack().last()?;
    let object = state.object(top)?;
    let source = object.ability().map(|ability| ability.source().id);
    let about = object
        .ability()
        .and_then(|ability| ability.cause())
        .map_or(&[][..], |cause| &cause.subjects);
    let named: Vec<ObjectId> = object
        .choices()
        .targets
        .iter()
        .flatten()
        .chain(about)
        .filter_map(|target| match target {
            Target::Object(object) => Some(object.id),
            Target::Player(_) => None,
        })
        .collect();
    let everything = without == Without::Everything;
    let mut gone: Vec<(ObjectId, ManualZone)> = Vec::new();
    for seat in [PlayerId(0), PlayerId(1)] {
        if without.is_bare() || without == Without::Hands {
            let hand = state.zone(Zone::Hand(seat)).iter();
            gone.extend(hand.map(|id| (*id, ManualZone::LibraryBottom)));
        }
        if without.is_bare() || without == Without::Graveyards {
            let grave = state.zone(Zone::Graveyard(seat)).iter();
            gone.extend(
                grave
                    .filter(|id| everything || !named.contains(id) && source != Some(**id))
                    .map(|id| (*id, ManualZone::Exile)),
            );
        }
    }
    let mut stays = Vec::new();
    if without.is_bare() || without == Without::Others {
        for id in state.zone(Zone::Battlefield) {
            let own = source == Some(*id);
            let goes = match without {
                Without::Source => own || !named.contains(id),
                Without::Everything => true,
                _ => !own && !named.contains(id),
            };
            if goes {
                gone.push((*id, ManualZone::Exile));
            } else {
                stays.push(*id);
            }
        }
    }
    let counters: Vec<(PlayerId, CounterKind, u32)> = if without.is_bare() {
        state
            .players()
            .iter()
            .flat_map(|player| {
                player
                    .counters()
                    .map(move |(kind, count)| (player.id(), kind.clone(), count))
            })
            .collect()
    } else {
        Vec::new()
    };
    for (object, to) in gone {
        let owner = game
            .state()
            .object(object)
            .map(mtg_engine::object::GameObject::owner);
        // Only its owner takes a card out of a hand; what left with something else is gone.
        let _ = game.manual(
            owner.unwrap_or(PlayerId(0)),
            &ManualAction::Move { object, to },
        );
    }
    for (player, counter, count) in counters {
        let delta = -i32::try_from(count).ok()?;
        let _ = game.manual(
            player,
            &ManualAction::PlayerCounters {
                player,
                counter,
                delta,
            },
        );
    }
    if without == Without::MeansTapped {
        for object in stays {
            let _ = game.manual(PlayerId(0), &ManualAction::Tap { object });
        }
    }
    // What the leaving set off waits above; it resolves first.
    let mut bot = RandomBot::new(3, 5);
    for _ in 0..MOST_ANSWERS {
        let asked = game.decision()?;
        if !game.state().stack().contains(&top) {
            return None;
        }
        if matches!(asked.kind, DecisionKind::Priority(_))
            && game.state().stack().last() == Some(&top)
        {
            return Some(());
        }
        answer(game, &mut bot)?;
    }
    None
}

/// Whether `event` changes nothing but the record: an answer, a step gone by, a priority.
fn is_record(event: &Event) -> bool {
    matches!(
        event,
        Event::StepDone { .. }
            | Event::ChoiceMade { .. }
            | Event::OptionTaken { .. }
            | Event::ResolutionEnded {
                outcome: ResolutionOutcome::Resolved,
                ..
            }
            | Event::PriorityGranted { .. }
            | Event::PriorityPassed { .. }
            | Event::ShieldUsed { .. }
    ) || matches!(event, Event::Remembered(kept) if kept.objects.is_empty() && kept.values.is_empty())
}

/// What the rest of the resolution of `game` does once its question is answered by `yes`, an event each;
/// `None` when the answer is refused or the script runs too long.
fn follow(game: &Engine, yes: bool, seed: u64) -> Result<Vec<String>, String> {
    let mut game = game.clone();
    let start = game.events().len();
    let whole = game
        .state()
        .resolving()
        .map(mtg_engine::resolve::Resolving::object);
    game.apply(Answer::YesNo(YesNoChoice(yes)))
        .map_err(|refusal| refusal.to_string())?;
    let mut bot = RandomBot::new(seed, 3);
    for _ in 0..MOST_ANSWERS {
        if game.state().resolving().is_none() || game.decision().is_none() {
            break;
        }
        if answer(&mut game, &mut bot).is_none() {
            break;
        }
    }
    Ok(game
        .events()
        .get(start..)
        .unwrap_or(&[])
        .iter()
        .take_while(|event| !matches!(event, Event::ResolutionEnded { object, .. } if Some(*object) == whole))
        .filter(|event| !is_record(event))
        .map(|event| format!("{event:?}"))
        .collect())
}

/// Whether every event of `some` is one of `other` as well, as often.
fn within(some: &[String], other: &[String]) -> bool {
    let mut rest = other.to_vec();
    some.iter().all(|event| {
        rest.iter()
            .position(|left| left == event)
            .map(|at| rest.swap_remove(at))
            .is_some()
    })
}

/// What is wrong with the yes the question of `game` takes.
fn idle_yes(game: &Engine) -> Option<String> {
    let DecisionKind::YesNo(options) = &game.decision()?.kind else {
        return None;
    };
    if options.only_no || options.either.is_some() {
        return None;
    }
    // A payment of nothing may be made or not (CR 118.5): a yes that only averts what a no brings does something.
    let averts = !options.text.is_empty();
    let refused = |refusal: String| Some(format!("yes refused: {refusal}"));
    let mut never = Vec::new();
    for seed in 0..WAYS {
        never.push(match follow(game, false, seed) {
            Ok(events) => events,
            Err(refusal) => return refused(refusal),
        });
        let yes = match follow(game, true, seed) {
            Ok(events) => events,
            Err(refusal) => return refused(refusal),
        };
        if !(never.iter()).any(|no| within(&yes, no) && (!averts || within(no, &yes))) {
            return None;
        }
    }
    Some("yes does nothing".to_owned())
}

/// The questions of the top of the stack a player can say yes to although nothing comes of it, on every board without
/// something.
fn idle(engine: &Engine, _: &str) -> Option<String> {
    let mut found = Vec::new();
    for without in Without::ALL {
        let mut game = engine.clone();
        if without != Without::Nothing && strip(&mut game, without).is_none() {
            continue;
        }
        let Some(top) = game.state().stack().last().copied() else {
            continue;
        };
        let mut bot = RandomBot::new(5, 3);
        let mut asked = 0;
        for _ in 0..MOST_ANSWERS {
            if !game.state().stack().contains(&top) && game.state().resolving().is_none() {
                break;
            }
            let question = match game.decision().map(|asked| &asked.kind) {
                Some(DecisionKind::YesNo(options)) if game.state().resolving().is_some() => {
                    Some(options.text.clone())
                }
                Some(_) => None,
                None => break,
            };
            if let Some(text) = question {
                asked += 1;
                if let Some(wrong) = idle_yes(&game) {
                    found.push(format!("{without:?}: {text} {wrong}"));
                }
                if asked == MOST_ASKED || game.apply(Answer::YesNo(YesNoChoice(true))).is_err() {
                    break;
                }
                continue;
            }
            if answer(&mut game, &mut bot).is_none() {
                break;
            }
        }
    }
    (!found.is_empty()).then(|| found.join(" | "))
}

/// Whether `card` asks a player whether to do something.
fn has_may(card: &CardDefinition) -> bool {
    card.each_face().any(|face| {
        face.rules
            .iter()
            .any(|rule| serde_json::to_string(rule.as_ref()).is_ok_and(|rules| asks(&rules)))
    })
}

/// What `wrong` says of the abilities of `card`.
fn looked(card: &Arc<CardDefinition>, wrong: fn(&Engine, &str) -> Option<String>) -> Vec<String> {
    walked(card, Check { on: waiting, wrong })
        .into_iter()
        .map(|(ability, said)| format!("{}\t{ability}\t{said}", card.name))
        .collect()
}

#[rstest]
fn a_yes_does_something(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let accepted = |name: &str| ACCEPTED.iter().any(|(_, cards)| cards.contains(&name));
    let cards: Vec<_> = part(at)
        .into_iter()
        .filter(|card| has_may(card) && !accepted(&card.name))
        .collect();
    if std::env::var_os("WALK_UNSEEN").is_some() {
        for card in &cards {
            if looked(card, |_, _| Some(String::new())).is_empty() {
                eprintln!("unseen\t{}", card.name);
            }
        }
    }
    let found: Vec<String> = cards.iter().flat_map(|card| looked(card, idle)).collect();
    report("means", at, cards.len(), &found);
}
