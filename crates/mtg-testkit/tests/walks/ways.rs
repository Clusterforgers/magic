//! Goal: a trigger on a card that changes zones counts every way there is out of the one zone and into the other (CR 603.6): each such trigger of every card sees a marked card destroyed, sacrificed as a cost and by an effect, killed by damage, discarded, milled, cast from a graveyard, countered and the like, and what fires for one way between two zones fires for all.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::refs::{Pred, ZoneKind};
use mtg_cards::trigger::TriggerPattern;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;
use mtg_engine::abilities::AbilitySource;
use mtg_engine::choose::Target;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event, events::ResolutionOutcome};
use mtg_testkit::cards::{forest, island, mountain, plains, swamp};
use mtg_testkit::scenario::attached_to;
use mtg_testkit::{RandomBot, Scenario, ready};
use rstest::rstest;

use crate::boards::{in_play, is_permanent};
use crate::pool::{PARTS, part, report};
use crate::walk::answer;

/// Answers one way may take.
const MOST_ANSWERS: usize = 80;

/// A way of a card from one zone to another: its name, the zones and what does it.
struct Way {
    name: &'static str,
    from: ZoneKind,
    to: ZoneKind,
    how: How,
}

/// What moves the marked card. `MARK` stands for its name in quotes, `HERE` for the card where it lies.
#[derive(Clone, Copy)]
enum How {
    /// The effects of an ability.
    Effect(&'static str),
    /// The cost of an ability; only for a card of the acting player.
    Cost(&'static str),
    /// It is cast and resolves; only for a card of the acting player.
    Cast,
    /// It is cast and countered; only for a card of the acting player.
    Countered,
}

/// Every way walked.
const WAYS: [Way; 21] = {
    use How::{Cast, Cost, Countered, Effect};
    use ZoneKind::{Battlefield, Exile, Graveyard, Hand, Library, Stack};
    const fn way(name: &'static str, from: ZoneKind, to: ZoneKind, how: How) -> Way {
        Way {
            name,
            from,
            to,
            how,
        }
    }
    [
        way(
            "destroyed",
            Battlefield,
            Graveyard,
            Effect(r#"{"Destroy":{"what":HERE}}"#),
        ),
        way(
            "sacrificed",
            Battlefield,
            Graveyard,
            Effect(r#"{"Sacrifice":{"who":"EachPlayer","filter":[{"Named":MARK}]}}"#),
        ),
        way(
            "damaged",
            Battlefield,
            Graveyard,
            Effect(r#"{"DealDamage":{"to":HERE,"amount":99}}"#),
        ),
        way(
            "shrunk",
            Battlefield,
            Graveyard,
            Effect(
                r#"{"Continuous":{"affected":HERE,"mods":[{"ModifyPT":{"power":0,"toughness":-99}}],"duration":"UntilEndOfTurn"}}"#,
            ),
        ),
        way(
            "sacrificed as a cost",
            Battlefield,
            Graveyard,
            Cost(r#"{"Sacrifice":{"filter":[{"Named":MARK}]}}"#),
        ),
        way(
            "exiled",
            Battlefield,
            Exile,
            Effect(r#"{"Exile":{"what":HERE}}"#),
        ),
        way(
            "exiled as a cost",
            Battlefield,
            Exile,
            Cost(r#"{"ExilePermanents":{"filter":[{"Named":MARK}]}}"#),
        ),
        way(
            "returned",
            Battlefield,
            Hand,
            Effect(r#"{"Move":{"what":HERE,"to":"Hand"}}"#),
        ),
        way(
            "returned as a cost",
            Battlefield,
            Hand,
            Cost(r#"{"ReturnToHand":{"filter":[{"Named":MARK}]}}"#),
        ),
        way(
            "shuffled away",
            Battlefield,
            Library,
            Effect(r#"{"Move":{"what":HERE,"to":{"Library":{"place":"Shuffled"}}}}"#),
        ),
        way(
            "exiled from the graveyard",
            Graveyard,
            Exile,
            Effect(r#"{"Exile":{"what":HERE}}"#),
        ),
        way(
            "exiled from the graveyard as a cost",
            Graveyard,
            Exile,
            Cost(r#"{"ExileFromGraveyard":{"filter":[{"Named":MARK}]}}"#),
        ),
        way(
            "returned from the graveyard",
            Graveyard,
            Hand,
            Effect(r#"{"Move":{"what":HERE,"to":"Hand"}}"#),
        ),
        way(
            "shuffled from the graveyard",
            Graveyard,
            Library,
            Effect(r#"{"Move":{"what":HERE,"to":{"Library":{"place":"Shuffled"}}}}"#),
        ),
        way(
            "reanimated",
            Graveyard,
            Battlefield,
            Effect(r#"{"Move":{"what":HERE,"to":{"Battlefield":{}}}}"#),
        ),
        way(
            "cast from the graveyard",
            Graveyard,
            Stack,
            Effect(r#"{"CastFromZone":{"what":HERE,"free":true,"must":true}}"#),
        ),
        way(
            "discarded",
            Hand,
            Graveyard,
            Effect(r#"{"Discard":{"who":"EachPlayer","filter":[{"Named":MARK}]}}"#),
        ),
        way(
            "discarded as a cost",
            Hand,
            Graveyard,
            Cost(r#"{"Discard":{"filter":[{"Named":MARK}]}}"#),
        ),
        way(
            "milled",
            Library,
            Graveyard,
            Effect(r#"{"Mill":{"who":"EachPlayer","count":1}}"#),
        ),
        way("cast", Hand, Stack, Cast),
        way("countered", Stack, Graveyard, Countered),
    ]
};
/// The ways into play besides a cast.
const ENTRIES: [(&str, ZoneKind); 3] = [
    ("put in from the hand", ZoneKind::Hand),
    ("put in from the graveyard", ZoneKind::Graveyard),
    ("put in from the library", ZoneKind::Library),
];

/// The zones of a move as a trigger names them: the ability's place on the card, the zones it asks for and whether it
/// waits for its own card or asks for a size, which the way "shrunk" changes.
struct Watch {
    ability: usize,
    from: Option<ZoneKind>,
    to: Option<ZoneKind>,
    own: bool,
    sized: bool,
}

/// The triggers of `card` that wait for a move alone.
fn watches(card: &CardDefinition) -> Vec<Watch> {
    card.rules
        .iter()
        .enumerate()
        .filter_map(|(ability, rule)| match rule.as_ref() {
            Ability::Triggered {
                when: TriggerPattern::ZoneChange { what, from, to },
                intervening_if: None,
                ..
            } => Some(Watch {
                ability,
                from: *from,
                to: *to,
                own: what.0.contains(&Pred::This),
                sized: serde_json::to_string(what).is_ok_and(|asked| {
                    asked.contains(r#""Power""#) || asked.contains(r#""Toughness""#)
                }),
            }),
            _ => None,
        })
        .collect()
}

/// The marked cards: one that is an artifact, a creature and an enchantment of every color and creature type, a spell, a
/// land and an artifact alone.
pub fn marks() -> Vec<Arc<CardDefinition>> {
    let named = |name: &str, cost: &str, types: &[CardType]| {
        let mut made = CardDefinition::new(name);
        if !cost.is_empty() {
            made = made.with_mana_cost(ManaCost::parse(cost).unwrap());
        }
        types.iter().fold(made, |made, one| made.with_type(*one))
    };
    let changeling: Ability = serde_json::from_str(r#"{"Keyword":"Changeling"}"#).unwrap();
    vec![
        Arc::new(
            named(
                "Marked Everything",
                "{W}{U}{B}{R}{G}",
                &[
                    CardType::Artifact,
                    CardType::Enchantment,
                    CardType::Creature,
                ],
            )
            .with_power_toughness(3, 3)
            .with_rules(changeling),
        ),
        Arc::new(named(
            "Marked Spell",
            "{W}{U}{B}{R}{G}",
            &[CardType::Sorcery],
        )),
        Arc::new(named("Marked Land", "", &[CardType::Land])),
        Arc::new(named("Marked Relic", "{3}", &[CardType::Artifact])),
    ]
}

/// The artifact whose abilities are the ways, in the order of [`WAYS`] and then of [`ENTRIES`].
fn altar(mark: &str) -> CardDefinition {
    let mark = serde_json::to_string(mark).unwrap();
    let ability = |from: ZoneKind, how: How| {
        let here = format!(r#"{{"Each":[{{"Named":MARK}},{{"In":"{from:?}"}}]}}"#);
        let (cost, effect) = match how {
            How::Effect(effect) => (r#"{"Mana":"{0}"}"#, effect),
            How::Cost(cost) => (cost, r#"{"LoseLife":{"amount":1}}"#),
            How::Cast | How::Countered => (
                r#"{"Mana":"{0}"}"#,
                r#"{"Counter":{"what":{"Each":["Spell",{"Named":MARK}]}}}"#,
            ),
        };
        let text = format!(r#"{{"Activated":{{"cost":[{cost}],"effects":[{effect}]}}}}"#)
            .replace("HERE", &here)
            .replace("MARK", &mark);
        serde_json::from_str::<Ability>(&text).unwrap_or_else(|error| panic!("{text}: {error}"))
    };
    let entry = How::Effect(r#"{"Move":{"what":HERE,"to":{"Battlefield":{}}}}"#);
    WAYS.iter()
        .map(|way| ability(way.from, way.how))
        .chain(ENTRIES.iter().map(|(_, from)| ability(*from, entry)))
        .fold(
            CardDefinition::new("Altar of Ways").with_type(CardType::Artifact),
            CardDefinition::with_rules,
        )
}

/// The table: `watcher` in play for seat 0 beside the altar and lands, and `mark` in `zone` of `seat`.
fn table(
    watcher: Option<&Arc<CardDefinition>>,
    mark: &Arc<CardDefinition>,
    zone: ZoneKind,
    seat: usize,
) -> Option<Engine> {
    let bear = || {
        Arc::new(
            CardDefinition::new("Bystander")
                .with_type(CardType::Creature)
                .with_power_toughness(9, 9),
        )
    };
    let aura = |card: &CardDefinition| card.subtypes.iter().any(|one| one.0 == "Aura");
    let mut mine = vec![ready(bear())];
    let mut theirs = vec![ready(bear())];
    let own = |card: &Arc<CardDefinition>| {
        let own = in_play(card);
        if aura(card) {
            attached_to(own, 0, 0)
        } else {
            own
        }
    };
    if let Some(watcher) = watcher {
        mine.push(own(watcher));
    }
    let mut library: [Vec<Arc<CardDefinition>>; 2] = [vec![bear(); 20], vec![bear(); 20]];
    let mut hands: [Vec<Arc<CardDefinition>>; 2] = [Vec::new(), Vec::new()];
    let mut graves: [Vec<Arc<CardDefinition>>; 2] = [Vec::new(), Vec::new()];
    match zone {
        ZoneKind::Battlefield => [&mut mine, &mut theirs][seat].push(own(mark)),
        ZoneKind::Library => library[seat].insert(0, Arc::clone(mark)),
        ZoneKind::Graveyard => graves[seat].push(Arc::clone(mark)),
        _ => hands[seat].push(Arc::clone(mark)),
    }
    mine.push(ready(Arc::new(altar(&mark.name))));
    for land in [plains, island, swamp, mountain, forest] {
        mine.extend((0..3).map(|_| ready(land())));
    }
    let [library, their_library] = library;
    let [hand, their_hand] = hands;
    let [grave, their_grave] = graves;
    Scenario::new(2)
        .seed(11)
        .life(0, 200)
        .life(1, 200)
        .hand(0, hand)
        .hand(1, their_hand)
        .library(0, library)
        .library(1, their_library)
        .graveyard(0, grave)
        .graveyard(1, their_grave)
        .battlefield(0, mine)
        .battlefield(1, theirs)
        .at(6, 0, Step::Main1)
        .build()
        .ok()
}

/// Whether seat 0 is asked what to do with nothing on the stack.
pub fn free(engine: &Engine) -> bool {
    engine.state().stack().is_empty()
        && engine.state().resolving().is_none()
        && engine.decision().is_some_and(|asked| {
            asked.player == PlayerId(0) && matches!(asked.kind, DecisionKind::Priority(_))
        })
}

/// Answers until `there`.
pub fn until(
    engine: &mut Engine,
    bot: &mut RandomBot,
    there: impl Fn(&Engine) -> bool,
) -> Option<()> {
    for _ in 0..MOST_ANSWERS {
        if there(engine) {
            return Some(());
        }
        answer(engine, bot)?;
    }
    None
}

/// The card called `name` that the players brought.
pub fn named(engine: &Engine, name: &str) -> Option<ObjectId> {
    engine
        .state()
        .objects()
        .find(|object| object.own_card().name == name && object.ability().is_none())
        .map(mtg_engine::object::GameObject::id)
}

/// The kind of a zone.
const fn kind(zone: Zone) -> Option<ZoneKind> {
    Some(match zone {
        Zone::Battlefield => ZoneKind::Battlefield,
        Zone::Graveyard(_) => ZoneKind::Graveyard,
        Zone::Hand(_) => ZoneKind::Hand,
        Zone::Library(_) => ZoneKind::Library,
        Zone::Exile => ZoneKind::Exile,
        Zone::Stack => ZoneKind::Stack,
        _ => return None,
    })
}

/// How often each ability of the card called `watcher` triggered on the way at `at` of the altar with the marked card
/// between the zones; `None` when the card did not go that way.
fn fired(
    engine: &Engine,
    (watcher, mark): (&str, &str),
    (at, how): (usize, How),
    (from, to): (ZoneKind, ZoneKind),
) -> Option<BTreeMap<usize, usize>> {
    let marked = named(engine, mark)?;
    let altar = named(engine, "Altar of Ways")?;
    let mut engine = engine.clone();
    let mut bot = RandomBot::new(5, 2);
    until(&mut engine, &mut bot, free)?;
    let activate = |engine: &mut Engine| {
        let Some(DecisionKind::Priority(options)) = engine.decision().map(|asked| &asked.kind)
        else {
            return None;
        };
        let ability = options
            .abilities
            .iter()
            .find(|one| one.object == altar && one.ability == at)?;
        let action = PriorityAction::Activate(*ability);
        engine.apply(Answer::Priority(action)).ok()
    };
    let begins = engine.events().len();
    match how {
        How::Effect(_) | How::Cost(_) => {
            activate(&mut engine)?;
        }
        How::Cast | How::Countered => {
            engine
                .apply(Answer::Priority(PriorityAction::CastSpell(marked)))
                .ok()?;
            if matches!(how, How::Countered) {
                until(&mut engine, &mut bot, |engine| {
                    let state = engine.state();
                    state.stack().contains(&marked)
                        && engine.decision().is_some_and(|asked| {
                            asked.player == PlayerId(0)
                                && matches!(asked.kind, DecisionKind::Priority(_))
                        })
                })?;
                activate(&mut engine)?;
            }
        }
    }
    until(&mut engine, &mut bot, free)?;
    let log = &engine.events()[begins..];
    let went = log.iter().any(|event| {
        matches!(event, Event::ZoneChanged { object, from: a, to: b, .. }
            if *object == marked && kind(*a) == Some(from) && kind(*b) == Some(to))
            || from == ZoneKind::Stack
                && to == ZoneKind::Battlefield
                && matches!(event, Event::Entered { object, .. } if *object == marked)
            || to == ZoneKind::Stack
                && matches!(event, Event::SpellCast { object, .. } if *object == marked)
            || to == ZoneKind::Graveyard
                && match event {
                    Event::CreatureDied { object, .. } => {
                        from == ZoneKind::Battlefield && *object == marked
                    }
                    Event::CardDiscarded { object, .. } => {
                        from == ZoneKind::Hand && *object == marked
                    }
                    Event::ResolutionEnded { object, outcome } => {
                        from == ZoneKind::Stack
                            && *object == marked
                            && *outcome != ResolutionOutcome::Resolved
                    }
                    _ => false,
                }
    });
    if !went {
        return None;
    }
    let mut counted = BTreeMap::new();
    for event in log {
        if let Event::AbilityTriggered(triggered) = event
            && triggered.origin == AbilitySource::Printed
            && triggered.delayed.is_none()
            && engine
                .state()
                .object(triggered.source.id)
                .is_none_or(|object| object.own_card().name == watcher)
            && triggered
                .cause
                .subjects
                .iter()
                .any(|subject| matches!(subject, Target::Object(object) if object.id == marked))
        {
            *counted.entry(triggered.ability).or_default() += 1;
        }
    }
    Some(counted)
}

/// What a trigger of `card` does not see of the ways between the zones it names, a line each.
fn unseen(card: &Arc<CardDefinition>) -> Vec<String> {
    let watches = watches(card);
    let mut found = Vec::new();
    // The ways each ability fired for and those it did not, by the marked card and its owner.
    let mut seen: BTreeMap<(usize, String), [Vec<&'static str>; 2]> = BTreeMap::new();
    let entering = How::Effect("");
    let ways: Vec<(usize, &'static str, ZoneKind, ZoneKind, How)> = WAYS
        .iter()
        .enumerate()
        .map(|(at, way)| (at, way.name, way.from, way.to, way.how))
        .chain(ENTRIES.iter().enumerate().map(|(at, (name, from))| {
            (
                WAYS.len() + at,
                *name,
                *from,
                ZoneKind::Battlefield,
                entering,
            )
        }))
        .chain([(
            19,
            "cast and resolved",
            ZoneKind::Stack,
            ZoneKind::Battlefield,
            How::Cast,
        )])
        .collect();
    for own in [true, false] {
        let here: Vec<&Watch> = watches.iter().filter(|watch| watch.own == own).collect();
        if here.is_empty() || (!own && !is_permanent(card)) {
            continue;
        }
        let marked = if own { vec![Arc::clone(card)] } else { marks() };
        for mark in &marked {
            for seat in 0..if own { 1 } else { 2 } {
                let mut tables: BTreeMap<String, Option<Engine>> = BTreeMap::new();
                for &(at, name, from, to, how) in &ways {
                    let fits = |watch: &&Watch| {
                        watch.from.is_none_or(|zone| zone == from)
                            && watch.to.is_none_or(|zone| zone == to)
                            && !(watch.sized && name == "shrunk")
                    };
                    let mine = matches!(how, How::Effect(_)) || seat == 0;
                    if !mine || !here.iter().any(fits) {
                        continue;
                    }
                    let lies = if from == ZoneKind::Stack {
                        ZoneKind::Hand
                    } else {
                        from
                    };
                    if lies == ZoneKind::Battlefield && !is_permanent(mark) {
                        continue;
                    }
                    let Some(engine) = tables
                        .entry(format!("{lies:?}"))
                        .or_insert_with(|| table((!own).then_some(card), mark, lies, seat))
                    else {
                        continue;
                    };
                    let names = (card.name.as_str(), mark.name.as_str());
                    let Some(counted) = fired(engine, names, (at, how), (from, to)) else {
                        continue;
                    };
                    for watch in here.iter().copied().filter(fits) {
                        let key = (watch.ability, format!("{} of P{seat}", mark.name));
                        let fires = counted.contains_key(&watch.ability);
                        seen.entry(key).or_default()[usize::from(fires)].push(name);
                    }
                }
            }
        }
    }
    for ((ability, mark), [silent, loud]) in seen {
        if !silent.is_empty() && !loud.is_empty() {
            found.push(format!(
                "{}\t{ability}\t{mark}\tsilent: {}\tfires: {}",
                card.name,
                silent.join(", "),
                loud.join(", ")
            ));
        }
    }
    found
}

#[test]
fn every_way_moves_the_marked_card_and_is_seen() {
    let mark = &marks()[0];
    let entries = ENTRIES
        .iter()
        .map(|(name, from)| (*name, *from, ZoneKind::Battlefield, How::Effect("")));
    let ways = WAYS
        .iter()
        .map(|way| (way.name, way.from, way.to, way.how))
        .chain(entries);
    let mut missed = Vec::new();
    for (at, (name, from, to, how)) in ways.enumerate() {
        let rule = format!(
            r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":[{{"Named":"Marked Everything"}}],"from":"{from:?}","to":"{to:?}"}}}},"effects":[{{"GainLife":{{"amount":1}}}}]}}}}"#
        );
        let watcher = Arc::new(
            CardDefinition::new("Watcher of Ways")
                .with_type(CardType::Enchantment)
                .with_rules(serde_json::from_str(&rule).unwrap()),
        );
        let lies = if from == ZoneKind::Stack {
            ZoneKind::Hand
        } else {
            from
        };
        let engine = table(Some(&watcher), mark, lies, 0).unwrap();
        let names = ("Watcher of Ways", "Marked Everything");
        match fired(&engine, names, (at, how), (from, to)) {
            None => missed.push(format!("{name}: does not happen")),
            Some(counted) if counted.is_empty() => missed.push(format!("{name}: not seen")),
            Some(_) => {}
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

#[rstest]
fn a_trigger_on_a_move_sees_every_way_between_its_zones(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards = part(at);
    let watching: Vec<_> = cards
        .iter()
        .filter(|card| !watches(card).is_empty())
        .collect();
    let found: Vec<String> = watching.iter().flat_map(|card| unseen(card)).collect();
    report("ways", at, watching.len(), &found);
}
