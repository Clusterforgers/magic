//! Goal: a bot aims a card that helps its target at its own side and one that harms it at an opponent's, at every level
//! and with a clock that has run out, over every Aura and every single-target spell of the corpus and the drafts.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::assemble::assemble;
use mtg_cards::card::Card;
use mtg_cards::effect::Effect;
use mtg_cards::keyword::Keyword;
use mtg_core::card::CardType;
use mtg_core::house::HouseRules;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::choose::{Target, TargetChoice, TargetOptions, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::phases::{BossPhase, PhaseStart};
use mtg_engine::turn::Step;
use mtg_engine::w6b_emblems::emblem_definition;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, PresetPermanent};
use mtg_import::scryfall::cards;
use mtg_testkit::brain::aim::{self, Aim};
use mtg_testkit::brain::clock::{Stop, stopping};
use mtg_testkit::brain::targets::rank_targets;
use mtg_testkit::brain::{Level, Search, SeatBrain, Seen, Settings, brain};
use mtg_testkit::cards::{forest, island, keyworded, mountain, plains, swamp};
use mtg_testkit::corpus::{card, corpus, printed_card};
use mtg_testkit::scenario::attached_to;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;
use serde_json::{Value, json};

use crate::common::pid;

/// The folder of the drafts.
fn drafts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cli/drafts")
}

/// Every draft of an Aura, an instant or a sorcery as the engine plays it.
fn draft_cards() -> Vec<Arc<CardDefinition>> {
    let mut slugs: Vec<PathBuf> = fs::read_dir(drafts())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    slugs.sort();
    let caps = mtg_engine::caps();
    over(&slugs, |path| {
        let record = drafts().join("fixtures").join(path.file_name().unwrap());
        let record = fs::read_to_string(record).unwrap();
        if !["Aura", "Instant", "Sorcery"]
            .iter()
            .any(|kind| record.contains(kind))
        {
            return Vec::new();
        }
        let rules: Card = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        let record = cards(format!("[{record}]").as_bytes())
            .next()
            .unwrap()
            .unwrap();
        let assembled = assemble(&printed_card(&record), Some(&rules), &caps);
        vec![Arc::new(assembled.definition)]
    })
}

/// Whether `card` is an Aura.
fn is_aura(card: &CardDefinition) -> bool {
    card.rules.iter().any(|rule| {
        matches!(
            rule.as_ref(),
            Ability::Keyword(Keyword::Enchant(_) | Keyword::EnchantPlayer { .. })
        )
    })
}

/// What `card` does to its target: an Aura, or a spell with one target; `None` for any other card.
fn aim_of(card: &CardDefinition) -> Option<Aim> {
    if is_aura(card) {
        return Some(aim::of_attached(card));
    }
    if !card.types.contains(&CardType::Instant) && !card.types.contains(&CardType::Sorcery) {
        return None;
    }
    let spell = card
        .rules
        .iter()
        .find(|rule| matches!(rule.as_ref(), Ability::Spell { .. }))?;
    (spell.targets().len() == 1).then(|| aim::of_ability(card, spell, None, 0))
}

/// Every Aura and single-target spell of the corpus and the drafts, by name, with its aim.
fn pool() -> &'static [(Arc<CardDefinition>, Aim)] {
    static POOL: OnceLock<Vec<(Arc<CardDefinition>, Aim)>> = OnceLock::new();
    POOL.get_or_init(|| {
        let corpus = corpus().unwrap();
        let held = corpus.names().map(|name| corpus.card(name).unwrap());
        let mut pool: BTreeMap<String, (Arc<CardDefinition>, Aim)> = BTreeMap::new();
        for card in held.chain(draft_cards()) {
            if let Some(aim) = aim_of(&card) {
                pool.entry(card.name.clone()).or_insert((card, aim));
            }
        }
        pool.into_values().collect()
    })
}

/// The boards the sweep plays on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Board {
    /// Both sides have the same creature.
    Equal,
    /// The opponent's creature is far better.
    TheirsBetter,
    /// Only the opponent has a creature.
    OnlyTheirs,
    /// Only the seat has a creature.
    OnlyOurs,
}

/// A creature, an artifact and an enchantment of `side`, the creature `size`/`size`.
fn things(side: &str, body: i32, keys: &[Keyword]) -> Vec<PresetPermanent> {
    let of = |kind: CardType| {
        let mut card = (*keyworded(&format!("{side} {kind:?}"), 0, 0, &[])).clone();
        card.types = [kind].into();
        card.power = None;
        card.toughness = None;
        ready(Arc::new(card))
    };
    vec![
        ready(keyworded(&format!("{side} creature"), body, body, keys)),
        of(CardType::Artifact),
        of(CardType::Enchantment),
    ]
}

/// Seat 0's main phase with `card` in hand and mana of every colour, on `board`.
fn table(card: &Arc<CardDefinition>, board: Board) -> Engine {
    table_with(card, board, |scenario| scenario)
}

/// [`table`] with `more` set up.
fn table_with(
    card: &Arc<CardDefinition>,
    board: Board,
    more: impl FnOnce(Scenario) -> Scenario,
) -> Engine {
    let lands = |count: usize| -> Vec<PresetPermanent> {
        [plains, island, swamp, mountain, forest]
            .into_iter()
            .flat_map(|land| (0..count).map(move |_| ready(land())))
            .collect()
    };
    let (mut ours, mut theirs) = (lands(4), lands(1));
    if board != Board::OnlyTheirs {
        ours.extend(things("Our", 3, &[]));
    }
    if board == Board::TheirsBetter {
        theirs.extend(things("Their", 6, &[Keyword::Flying, Keyword::Vigilance]));
    } else if board != Board::OnlyOurs {
        theirs.extend(things("Their", 3, &[]));
    }
    let scenario = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .hand(0, [Arc::clone(card)])
        .library(0, (0..12).map(|_| island()))
        .library(1, (0..12).map(|_| island()))
        .battlefield(0, ours)
        .battlefield(1, theirs);
    more(scenario).build().unwrap()
}

/// The card in seat 0's hand.
fn in_hand(engine: &Engine) -> ObjectId {
    engine.state().zone(Zone::Hand(pid(0)))[0]
}

/// `card` being cast on `board`, at the question for its target with a side to choose; `None` when it cannot be cast
/// there or asks for no target.
fn aiming(card: &Arc<CardDefinition>, board: Board) -> Option<(Engine, Decision)> {
    asked_for_target(table(card, board))
}

/// `engine` with the card in seat 0's hand being cast, as [`aiming`] gives it.
fn asked_for_target(mut engine: Engine) -> Option<(Engine, Decision)> {
    let id = in_hand(&engine);
    engine
        .apply(Answer::Priority(PriorityAction::CastSpell(id)))
        .ok()?;
    let mut quick = Search::new(pid(0), Settings::NORMAL.untimed(), 3);
    for _ in 0..12 {
        let decision = engine.decision()?.clone();
        match &decision.kind {
            DecisionKind::ChooseTargets(options) => {
                let seen = Seen::new(engine.state(), pid(0));
                let own = options
                    .legal
                    .iter()
                    .filter(|t| aim::own(&seen, **t))
                    .count();
                let sides = 0 < own && own < options.legal.len();
                return (options.source == id && sides).then_some((engine, decision));
            }
            DecisionKind::Priority(_) => return None,
            _ => {
                let answer = quick.quick(&engine, &decision);
                engine.apply(answer).ok()?;
            }
        }
    }
    None
}

/// Whether `answer` to `options` takes nothing on the wrong side that it could have taken on the side `aim` belongs on
/// (a card that must take two targets takes the second where it finds one).
fn right_side(engine: &Engine, options: &TargetOptions, answer: &Answer, aim: Aim) -> bool {
    let seen = Seen::new(engine.state(), pid(0));
    let right = |target: &Target| Some(aim::own(&seen, *target)) == aim.wants_own();
    let Answer::ChooseTargets(TargetChoice::Targets(targets)) = answer else {
        return true;
    };
    let wrong = targets.iter().filter(|target| !right(target)).count();
    let spare = options
        .legal
        .iter()
        .filter(|target| right(target) && !targets.contains(target))
        .count();
    wrong == 0 || (spare == 0 && targets.len() <= options.min as usize)
}

/// How a level is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Asked {
    /// The first of the ranking.
    Ranking,
    /// The level's brain without a clock.
    Judged(&'static str),
    /// The level's brain with a clock that has run out.
    Cut(&'static str),
}

/// The level called `name`.
fn level(name: &str) -> Level {
    match name {
        "easy" => Level::Easy,
        "normal" => Level::Normal,
        "hard" => Level::Hard,
        _ => Level::VeryHard,
    }
}

/// The brain of seat 0 at the level `name`, its search cut to what a sweep over the whole pool can take.
fn seat(name: &str) -> Box<dyn SeatBrain> {
    let mut brain = brain(level(name), 11, pid(0), false);
    brain.set_budget(0.05);
    brain
}

/// What `asked` answers to `decision`.
fn answer(engine: &Engine, decision: &Decision, asked: Asked) -> Answer {
    let choose = |name: &str| seat(name).choose(decision, Some(engine));
    match (asked, &decision.kind) {
        (Asked::Ranking, DecisionKind::ChooseTargets(options)) => {
            let ranked = rank_targets(&Seen::new(engine.state(), pid(0)), options);
            let first = ranked.into_iter().take(options.min.max(1) as usize);
            Answer::ChooseTargets(TargetChoice::Targets(first.collect()))
        }
        (Asked::Ranking, _) => choose("easy"),
        (Asked::Judged(name), _) => choose(name),
        (Asked::Cut(name), _) => stopping(Stop::at(Instant::now()), || choose(name)),
    }
}

/// Whether the brain `asked` aims a card with `aim` at the right side.
fn aims_right(engine: &Engine, decision: &Decision, aim: Aim, asked: Asked) -> bool {
    let DecisionKind::ChooseTargets(options) = &decision.kind else {
        return true;
    };
    right_side(engine, options, &answer(engine, decision, asked), aim)
}

/// Whether the brain `asked` casts `card` on `board` by itself and aims it at the wrong side.
fn casts_wrong(card: &Arc<CardDefinition>, aim: Aim, board: Board, asked: Asked) -> bool {
    let mut engine = table(card, board);
    let id = in_hand(&engine);
    for _ in 0..12 {
        let Some(decision) = engine.decision().cloned() else {
            return false;
        };
        let answer = answer(&engine, &decision, asked);
        match &decision.kind {
            DecisionKind::Priority(_)
                if answer != Answer::Priority(PriorityAction::CastSpell(id)) =>
            {
                return false;
            }
            DecisionKind::ChooseTargets(options) if options.source == id => {
                let seen = Seen::new(engine.state(), pid(0));
                return match &answer {
                    Answer::ChooseTargets(TargetChoice::Targets(targets)) => targets
                        .iter()
                        .any(|target| Some(aim::own(&seen, *target)) != aim.wants_own()),
                    _ => false,
                };
            }
            _ => {}
        }
        if engine.apply(answer).is_err() {
            return false;
        }
    }
    false
}

/// Runs `check` over `items` on every core and collects what it finds, in order.
fn over<T: Sync, R: Send>(items: &[T], check: impl Fn(&T) -> Vec<R> + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let found: Mutex<Vec<(usize, Vec<R>)>> = Mutex::new(Vec::new());
    let workers = std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(at) else { break };
                    let some = check(item);
                    if !some.is_empty() {
                        found.lock().unwrap().push((at, some));
                    }
                }
            });
        }
    });
    let mut found = found.into_inner().unwrap();
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().flat_map(|(_, some)| some).collect()
}

/// The cards of the pool that `asked` brains aim at the wrong side, by brain and board, with how many were aimed.
fn wrong(boards: &[Board], asked: &[Asked]) -> (usize, Vec<(Asked, String)>) {
    let aimed = AtomicUsize::new(0);
    let faults = over(pool(), |(card, aim)| {
        let mut faults = Vec::new();
        if aim.wants_own().is_none() {
            return faults;
        }
        for board in boards {
            let Some((engine, decision)) = aiming(card, *board) else {
                continue;
            };
            aimed.fetch_add(1, Ordering::Relaxed);
            for asked in asked {
                if !aims_right(&engine, &decision, *aim, *asked) {
                    faults.push((*asked, format!("{} ({aim:?}, {board:?})", card.name)));
                }
            }
        }
        faults
    });
    (aimed.into_inner(), faults)
}

/// The cards that `asked` brains cast at the wrong side when the creatures are all there, with the brain.
fn cast_wrong(asked: &[Asked]) -> Vec<(Asked, String)> {
    over(pool(), |(card, aim)| {
        let board = match aim.wants_own() {
            Some(true) => Board::OnlyTheirs,
            Some(false) => Board::OnlyOurs,
            None => return Vec::new(),
        };
        asked
            .iter()
            .filter(|asked| **asked != Asked::Ranking)
            .filter(|asked| casts_wrong(card, *aim, board, **asked))
            .map(|asked| (*asked, format!("{} ({aim:?})", card.name)))
            .collect()
    })
}

/// The cards a level may still cast at the other side, each with why.
const EXCEPTIONS: [(&str, &str); 4] = [
    (
        "Corrupted Conscience",
        "it gives the seat's own creature infect, which the search finds worth the card",
    ),
    (
        "Unwilling Recruit",
        "it gives the seat's own attacker +X/+0, which the search finds worth the card with nothing in the way",
    ),
    (
        "Goblin Negotiation",
        "with all of twenty lands in X the damage beyond the seat's own creature makes a horde of Goblins",
    ),
    (
        "Attempted Murder",
        "with all of twenty lands in X every other die makes a flyer for the seat's one creature",
    ),
];

/// `faults` without the [`EXCEPTIONS`].
fn unexplained(faults: Vec<(Asked, String)>) -> Vec<(Asked, String)> {
    faults
        .into_iter()
        .filter(|(_, fault)| !EXCEPTIONS.iter().any(|(name, _)| fault.starts_with(name)))
        .collect()
}

#[test]
fn the_ranking_aims_every_card_at_the_right_side() {
    let (aimed, faults) = wrong(&[Board::Equal, Board::TheirsBetter], &[Asked::Ranking]);
    assert!(aimed > 3000, "only {aimed} cards were aimed");
    assert!(faults.is_empty(), "{} wrong: {faults:?}", faults.len());
}

/// Every level, judged with its clock and with one that has run out: it aims every card of the pool at the right side,
/// and holds it when only the wrong side has a target.
#[rstest]
#[case::easy("easy")]
#[case::normal("normal")]
#[case::hard("hard")]
#[case::veryhard("veryhard")]
fn no_level_gives_a_card_to_the_wrong_side(#[case] name: &'static str) {
    let asked = [Asked::Judged(name), Asked::Cut(name)];
    let (aimed, mut faults) = wrong(&[Board::Equal, Board::TheirsBetter], &asked);
    assert!(aimed > 3000, "only {aimed} cards were aimed");
    faults.extend(unexplained(cast_wrong(&asked)));
    assert!(faults.is_empty(), "{} wrong: {faults:?}", faults.len());
}

/// Easy plays at random among what it is offered: a card that could only be aimed at the wrong side is not offered.
#[rstest]
#[case::gift("Rancor", Board::OnlyTheirs, false)]
#[case::pump("Giant Growth", Board::OnlyTheirs, false)]
#[case::removal("Pacifism", Board::OnlyOurs, false)]
#[case::gift_with_a_host("Rancor", Board::Equal, true)]
#[case::removal_with_a_mark("Pacifism", Board::OnlyTheirs, true)]
fn easy_is_offered_only_plays_it_can_aim_right(
    #[case] name: &str,
    #[case] board: Board,
    #[case] offered: bool,
) {
    let engine = table(&pooled(name).0, board);
    let id = in_hand(&engine);
    let decision = engine.decision().unwrap();
    let narrowed = match aim::narrowed(&engine, decision) {
        Some(aim::Narrowed::Decision(decision)) => decision.kind.clone(),
        Some(aim::Narrowed::Answer(answer)) => panic!("answered {answer:?}"),
        None => decision.kind.clone(),
    };
    let DecisionKind::Priority(options) = narrowed else {
        panic!("seat 0 has no priority");
    };
    assert_eq!(options.castable.contains(&id), offered);
}

/// The card `name` of the pool with its aim.
fn pooled(name: &str) -> &'static (Arc<CardDefinition>, Aim) {
    pool()
        .iter()
        .find(|(card, _)| card.name == name)
        .unwrap_or_else(|| panic!("{name} is not in the pool"))
}

/// The first effect of each kind in the corpus by each field of it that `holds`.
fn fields(
    value: &Value,
    holds: &impl Fn(&Value) -> bool,
    found: &mut BTreeMap<(String, String), Value>,
) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| fields(item, holds, found)),
        Value::Object(parts) => {
            for (kind, part) in parts {
                if let (1, Value::Object(held)) = (parts.len(), part) {
                    for (field, inner) in held {
                        let at = (kind.clone(), field.clone());
                        if !found.contains_key(&at)
                            && holds(inner)
                            && serde_json::from_value::<Effect>(value.clone()).is_ok()
                        {
                            found.insert(at, value.clone());
                        }
                    }
                }
                fields(part, holds, found);
            }
        }
        _ => {}
    }
}

/// What a spell with one creature for its target and `effect` does to it, with `inner` in the `field` of the effect;
/// `None` when the field takes something else.
fn aim_with(effect: &Value, (kind, field): &(String, String), inner: Value) -> Option<Aim> {
    let mut effect = effect.clone();
    effect[kind][field] = inner;
    // For the seat itself, on the target of the spell and no other.
    let mut plain = effect.clone();
    for own in ["who", "targets"] {
        plain[kind].as_object_mut()?.remove(own);
    }
    let read = |effect: &Value| {
        let spell = json!({"Spell": {
            "targets": [{"what": {"Object": [{"Type": "Creature"}]}}],
            "effects": [effect],
        }});
        serde_json::from_value::<Ability>(spell).ok()
    };
    let spell = read(&plain).or_else(|| read(&effect))?;
    Some(aim::of_ability(
        &CardDefinition::new("Any"),
        &spell,
        None,
        0,
    ))
}

/// The rules of the corpus as they are written.
fn written() -> Vec<Value> {
    let corpus = corpus().unwrap();
    let cards = corpus.names().map(|name| corpus.card(name).unwrap());
    cards
        .flat_map(|card| {
            card.rules
                .iter()
                .map(|rule| serde_json::to_value(rule.as_ref()).unwrap())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Every list of effects an effect holds is read for what it does to the target.
#[test]
fn an_effect_inside_an_effect_is_read() {
    let effects = |value: &Value| {
        value.as_array().is_some_and(|items| {
            !items.is_empty() && serde_json::from_value::<Vec<Effect>>(value.clone()).is_ok()
        })
    };
    let mut found = BTreeMap::new();
    for rule in written() {
        fields(&rule, &effects, &mut found);
    }
    let harm = json!({"Destroy": {"what": {"Target": 0}}});
    let help = json!({"PutCounters": {"on": {"Target": 0}, "counter": "+1/+1", "count": 5}});
    let unread: Vec<String> = found
        .iter()
        .filter(|(at, effect)| {
            let many = |inner: &Value| Value::Array(vec![inner.clone(); 20]);
            [(&harm, Aim::Bad), (&help, Aim::Good)]
                .iter()
                .any(|(inner, aim)| {
                    aim_with(effect, at, many(inner)).is_some_and(|read| read != *aim)
                })
        })
        .map(|((kind, field), _)| format!("{kind}.{field}"))
        .collect();
    assert!(found.len() > 10, "{found:?}");
    assert_eq!(unread, Vec::<String>::new(), "of {:?}", found.keys());
}

/// The aim read from the rules of cards of every kind, the ones whose obvious reading is wrong among them.
#[test]
fn a_card_is_read_by_what_its_rules_do_to_the_target() {
    use Aim::{Bad, Either, Good};
    let cases = [
        // Bodies, keywords and drawbacks on a helpful card.
        ("Rancor", Good),
        ("Giant Growth", Good),
        ("Firebreathing", Good),
        ("Unstable Mutation", Good),
        ("Furor of the Bitten", Good),
        ("Maniacal Rage", Good),
        ("Fists of the Demigod", Good),
        ("Swift Reconfiguration", Bad),
        // Removal, restrictions, lost abilities, stolen or worn down.
        ("Pacifism", Bad),
        ("Arrest", Bad),
        ("Darksteel Mutation", Bad),
        ("Imprisoned in the Moon", Bad),
        ("Song of the Dryads", Bad),
        ("Control Magic", Bad),
        ("Spirit Away", Bad),
        ("Nameless Inversion", Bad),
        ("Backlash", Bad),
        // What the triggers do, and for whom.
        ("Ordeal of Heliod", Good),
        ("Curiosity", Good),
        ("Venom", Good),
        ("Charisma", Good),
        ("Druid's Call", Good),
        ("Spiteful Shadows", Bad),
        ("Mortal Wound", Bad),
        ("Stab Wound", Bad),
        ("Treacherous Link", Bad),
        // It pays its controller when the creature dies: whose creature depends on the board.
        ("Bequeathal", Either),
        ("Unholy Indenture", Either),
        ("Fool's Demise", Either),
        // Bigger, but it goads or keeps the creature off its caster.
        ("Shiny Impetus", Either),
        ("Vow of Duty", Either),
        ("Clutch of Undeath", Either),
        // Lands, artifacts and players.
        ("Wild Growth", Good),
        ("Squirrel Nest", Good),
        ("Blight", Bad),
        ("Contaminated Ground", Bad),
        ("Ensoul Artifact", Good),
        ("Paradox Haze", Good),
        ("Curse of Thirst", Bad),
        ("Curse of Opulence", Bad),
        ("Curse of Predation", Bad),
        // Spells: pumps, counters, protection, untapping, regeneration, cards and life for a player.
        ("Gods Willing", Either),
        ("Burst of Strength", Good),
        ("Regenerate", Good),
        ("Indestructible Aura", Good),
        ("Temur Battle Rage", Good),
        ("Heal", Good),
        ("Sign in Blood", Good),
        ("Time Warp", Good),
        ("Debt of Loyalty", Either),
        ("Cannibalize", Bad),
        // Either way round.
        ("Flicker", Either),
        ("Twisted Image", Either),
        ("Twincast", Either),
    ];
    let wrong: Vec<String> = cases
        .iter()
        .filter(|(name, _)| pool().iter().any(|(card, _)| card.name == *name))
        .filter(|(name, aim)| pooled(name).1 != *aim)
        .map(|(name, aim)| format!("{name}: {:?}, not {aim:?}", pooled(name).1))
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
    let held = cases
        .iter()
        .filter(|(name, _)| pool().iter().any(|(card, _)| card.name == *name));
    assert!(held.count() > 45);
}

/// Plays `engine` on until its stack is empty with seat 0 back at priority: seat 0's `brain` answers for it, the other
/// seats decide little.
fn settle(engine: &mut Engine, brain: &mut dyn SeatBrain) {
    let mut others = Search::new(pid(1), Settings::NORMAL.untimed(), 3);
    for _ in 0..60 {
        let Some(decision) = engine.decision().cloned() else {
            return;
        };
        if matches!(decision.kind, DecisionKind::Priority(_))
            && !engine.announcing()
            && engine.state().stack().is_empty()
        {
            return;
        }
        let answer = match decision.kind {
            DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
            _ if decision.player == pid(0) => brain.choose(&decision, Some(engine)),
            _ => others.quick(engine, &decision),
        };
        engine.apply(answer).unwrap();
    }
    panic!("the stack never settled");
}

/// Who controls what the permanent `name` is attached to.
fn host_side(engine: &Engine, name: &str) -> Option<PlayerId> {
    let state = engine.state();
    state.zone(Zone::Battlefield).iter().find_map(|id| {
        let object = state.object(*id)?;
        if object.card().name != name {
            return None;
        }
        let host = object.permanent()?.attached_to()?;
        state
            .object(host.id)
            .map(mtg_engine::object::GameObject::controller)
    })
}

/// A spell the seat copies or takes the choice of targets of is aimed for the seat, whoever cast it.
#[rstest]
fn a_copied_or_redirected_spell_is_aimed_for_the_seat_that_chooses(
    #[values("easy", "normal", "hard", "veryhard")] name: &'static str,
    #[values("Twincast", "Deflecting Swat")] answer: &str,
    #[values("Doom Blade", "Giant Growth")] spell: &str,
) {
    let mut engine = table_with(&card(answer).unwrap(), Board::Equal, |scenario| {
        let lands = [swamp, forest].into_iter();
        scenario
            .at(6, 1, Step::Main1)
            .hand(1, [card(spell).unwrap()])
            .battlefield(1, lands.flat_map(|land| (0..3).map(move |_| ready(land()))))
    });
    let good = pooled(spell).1 == Aim::Good;
    let mut brain = seat(name);
    let mut others = Search::new(pid(1), Settings::NORMAL.untimed(), 3);
    let held = |engine: &Engine, seat: usize| engine.state().zone(Zone::Hand(pid(seat))).to_vec();
    let (cast, reply) = (held(&engine, 1)[0], held(&engine, 0)[0]);
    let mut aimed = Vec::new();
    for _ in 0..60 {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let seen = Seen::new(engine.state(), decision.player);
        let answer = match &decision.kind {
            DecisionKind::Priority(options) => {
                let castable = &options.castable;
                let play = [cast, reply].into_iter().find(|id| castable.contains(id));
                let ready = play != Some(reply) || !engine.state().stack().is_empty();
                Answer::Priority(match play {
                    Some(id) if ready => PriorityAction::CastSpell(id),
                    _ if engine.state().stack().is_empty() => break,
                    _ => PriorityAction::Pass,
                })
            }
            DecisionKind::YesNo(_) => Answer::YesNo(YesNoChoice(true)),
            DecisionKind::ChooseTargets(options) if decision.player == pid(1) => {
                // The opponent aims as it would: the blade at seat 0's creature, the growth at its own.
                rank_targets(&seen, options).first().map_or_else(
                    || panic!("nothing to aim at"),
                    |target| Answer::ChooseTargets(TargetChoice::Targets(vec![*target])),
                )
            }
            _ if decision.player == pid(1) => others.quick(&engine, &decision),
            _ => brain.choose(&decision, Some(&engine)),
        };
        if let (DecisionKind::ChooseTargets(options), Answer::ChooseTargets(chosen)) =
            (&decision.kind, &answer)
            && decision.player == pid(0)
            && options.source != reply
            && let TargetChoice::Targets(targets) = chosen
        {
            aimed.extend(targets.iter().map(|target| aim::own(&seen, *target)));
        }
        engine.apply(answer).unwrap();
    }
    assert_eq!(aimed, [good], "{spell}");
}

/// An Aura put onto the battlefield without being cast (CR 303.4f) goes to the side its rules belong on.
#[rstest]
fn an_aura_that_enters_without_a_target_goes_to_the_right_side(
    #[values("easy", "normal", "hard", "veryhard")] name: &'static str,
    #[values(("Rancor", 0), ("Pacifism", 1), ("Shielded by Faith", 0))] aura: (&str, usize),
    #[values(Board::Equal, Board::TheirsBetter)] board: Board,
) {
    let mut engine = table_with(&card("Retether").unwrap(), board, |scenario| {
        scenario.graveyard(0, [card(aura.0).unwrap()])
    });
    let id = in_hand(&engine);
    engine
        .apply(Answer::Priority(PriorityAction::CastSpell(id)))
        .unwrap();
    settle(&mut engine, &mut *seat(name));
    assert_eq!(host_side(&engine, aura.0), Some(pid(aura.1)));
}

/// An Aura that may move itself to a creature that enters stays off the opponent's: Hunted Horror gives them two.
#[rstest]
fn an_aura_that_may_move_itself_never_moves_to_the_wrong_side(
    #[values("easy", "normal", "hard", "veryhard")] name: &'static str,
    #[values(Board::Equal, Board::TheirsBetter)] board: Board,
) {
    let mut engine = table_with(&card("Hunted Horror").unwrap(), board, |scenario| {
        // After the seat's twenty lands comes its creature.
        let aura = attached_to(ready(card("Shielded by Faith").unwrap()), 0, 20);
        scenario.battlefield(0, [aura])
    });
    let bodies = |engine: &Engine| {
        let seen = Seen::new(engine.state(), pid(1));
        let theirs = seen.bodies().into_iter();
        theirs
            .filter(|body| body.controller == pid(1) && body.is_creature())
            .count()
    };
    let before = bodies(&engine);
    let id = in_hand(&engine);
    engine
        .apply(Answer::Priority(PriorityAction::CastSpell(id)))
        .unwrap();
    settle(&mut engine, &mut *seat(name));
    assert_eq!(bodies(&engine), before + 2);
    assert_eq!(host_side(&engine, "Shielded by Faith"), Some(pid(0)));
}

/// Who the targets the ranking keeps belong to while seat 0 casts `card`, whose own side has nothing but the creature of
/// `mate`, on `scenario`; each brain in `asked` must aim right there too.
fn sides_aimed_at(scenario: Scenario, card: &str, mate: usize, asked: &[Asked]) -> Vec<PlayerId> {
    let (card, aim) = pooled(card);
    let mut scenario = scenario.at(5, 0, Step::Main1).hand(0, [Arc::clone(card)]);
    for land in [plains, swamp, forest] {
        scenario = scenario.battlefield(0, (0..3).map(|_| ready(land())));
    }
    for seat in 0..4 {
        if seat != 0 || mate == 0 {
            let size = if seat == mate { 2 } else { 5 };
            let body = keyworded(&format!("Body {seat}"), size, size, &[]);
            scenario = scenario.battlefield(seat, [ready(body)]);
        }
    }
    let (engine, decision) = asked_for_target(scenario.build().unwrap()).unwrap();
    for asked in asked {
        assert!(aims_right(&engine, &decision, *aim, *asked), "{asked:?}");
    }
    let DecisionKind::ChooseTargets(options) = &decision.kind else {
        panic!("no target was asked for");
    };
    rank_targets(&Seen::new(engine.state(), pid(0)), options)
        .into_iter()
        .map(|target| match target {
            Target::Object(object) => engine.state().object(object.id).unwrap().controller(),
            Target::Player(player) => player,
        })
        .collect()
}

/// A teammate's creature is the seat's own side, in Two-Headed Giant and in teams.
#[rstest]
#[case::two_headed(TeamMode::TwoHeadedGiant)]
#[case::teams(TeamMode::Teams)]
fn a_teammate_is_the_seats_own_side(
    #[case] mode: TeamMode,
    #[values("easy", "normal", "hard", "veryhard")] name: &'static str,
    #[values("Rancor", "Giant Growth", "Pacifism", "Doom Blade")] cast: &str,
) {
    let teams = Teams::even(mode, 2, 2);
    let same = |seat: PlayerId| teams.team_of(seat) == teams.team_of(pid(0));
    let mate = (1..4).find(|seat| same(pid(*seat))).unwrap();
    let scenario = Scenario::new(4).house_rules(HouseRules {
        teams: Some(teams.clone()),
        ..HouseRules::default()
    });
    let asked = [Asked::Judged(name), Asked::Cut(name)];
    let sides = sides_aimed_at(scenario, cast, mate, &asked);
    assert_ne!(sides, [] as [PlayerId; 0]);
    let good = pooled(cast).1 == Aim::Good;
    assert!(sides.into_iter().all(|side| same(side) == good));
}

/// A boss against three heroes keeps its gifts and aims its harm at them.
#[rstest]
fn a_boss_keeps_its_gifts_and_harms_the_heroes(
    #[values("normal", "hard", "veryhard")] name: &'static str,
    #[values("Rancor", "Giant Growth", "Pacifism", "Doom Blade")] cast: &str,
) {
    let phase = BossPhase {
        begins: PhaseStart::AtLife(20),
        emblem: Arc::new(emblem_definition("Wrath", &[])),
    };
    let scenario = Scenario::new(4)
        .house_rules(HouseRules {
            teams: Some(Teams {
                mode: TeamMode::Teams,
                seats: vec![0, 1, 1, 1],
            }),
            ..HouseRules::default()
        })
        .phases(0, [phase]);
    let asked = [Asked::Judged(name), Asked::Cut(name)];
    let sides = sides_aimed_at(scenario, cast, 0, &asked);
    assert_ne!(sides, [] as [PlayerId; 0]);
    let good = pooled(cast).1 == Aim::Good;
    assert!(sides.into_iter().all(|side| (side == pid(0)) == good));
}

/// A rollout's quick policy casts a gift with a creature of its own to take it and holds it with only an opponent's.
#[rstest]
#[case::gift("Rancor", Board::Equal, true)]
#[case::gift_held("Rancor", Board::OnlyTheirs, false)]
#[case::removal("Pacifism", Board::Equal, true)]
#[case::removal_held("Pacifism", Board::OnlyOurs, false)]
fn a_rollout_holds_a_card_it_could_only_aim_wrong(
    #[case] name: &str,
    #[case] board: Board,
    #[case] cast: bool,
    #[values(false, true)] judged: bool,
) {
    let engine = table(&pooled(name).0, board);
    let id = in_hand(&engine);
    let decision = engine.decision().unwrap().clone();
    let mut search = Search::new(pid(0), Settings::HARD.untimed(), 3).judged(judged);
    search.prime(&engine);
    let answer = search.quick(&engine, &decision);
    if cast && !judged {
        assert_eq!(answer, Answer::Priority(PriorityAction::CastSpell(id)));
    } else if !cast {
        assert_ne!(answer, Answer::Priority(PriorityAction::CastSpell(id)));
    }
}

/// Writes the measure of the sweep to the file `MTG_SIDES_OUT` names: every card with its aim, then what each brain aims
/// wrong and which cards it casts with only the wrong side to aim at.
#[test]
#[ignore = "a measure, not a check"]
fn measure() {
    let mut out = String::new();
    let started = Instant::now();
    pool();
    writeln!(out, "pool\t{:?}", started.elapsed()).unwrap();
    for (card, aim) in pool() {
        writeln!(out, "aim\t{aim:?}\t{}\t{}", is_aura(card), card.name).unwrap();
    }
    let file = std::env::var("MTG_SIDES_OUT").unwrap();
    fs::write(&file, &out).unwrap();
    let levels = std::env::var("MTG_SIDES_LEVELS").unwrap_or_else(|_| "easy,normal".into());
    let mut asked = vec![Asked::Ranking];
    for name in ["easy", "normal", "hard", "veryhard"] {
        if levels.split(',').any(|asked| asked == name) {
            asked.push(Asked::Judged(name));
            asked.push(Asked::Cut(name));
        }
    }
    let (aimed, faults) = wrong(&[Board::Equal, Board::TheirsBetter], &asked);
    writeln!(out, "aimed\t{aimed}\t{:?}", started.elapsed()).unwrap();
    for (asked, fault) in faults {
        writeln!(out, "wrong\t{asked:?}\t{fault}").unwrap();
    }
    for (asked, name) in cast_wrong(&asked) {
        writeln!(out, "cast\t{asked:?}\t{name}").unwrap();
    }
    writeln!(out, "took\t{:?}", started.elapsed()).unwrap();
    fs::write(file, out).unwrap();
}
