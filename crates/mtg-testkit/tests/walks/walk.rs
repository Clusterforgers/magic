//! Goal: the game a walk plays a card in (this is not a test module itself): the card is cast or in play, a busy turn and
//! the next ones go by, and what waits on the stack is handed to the check each time.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::object::GameObject;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event};
use mtg_testkit::RandomBot;
use mtg_testkit::bot::{apply_answer, w11a_declaration};
use mtg_testkit::once::{Followed, Once};

use crate::boards::{bound_table, busy_table};

/// Answers one card's whole script may take.
const SCRIPT_ANSWERS: usize = 900;

/// Looks one ability gets in a script.
const LOOKS: u32 = 2;

/// What a walk checks when a player may act.
#[derive(Clone, Copy)]
pub struct Check {
    /// What on top of the stack is to be judged, by a name of its own among those of the card called so.
    pub on: fn(&Engine, &str) -> Option<String>,
    /// What is wrong with it.
    pub wrong: fn(&Engine, &str) -> Option<String>,
}

/// Answers the question of `engine`: a pass at priority, the least payment, else what `bot` picks.
pub fn answer(engine: &mut Engine, bot: &mut RandomBot) -> Option<Vec<Event>> {
    let decision = engine.decision()?.clone();
    let given = match &decision.kind {
        DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
        DecisionKind::PayMana(options) if options.auto_available => {
            Answer::PayMana(PayChoice::Auto)
        }
        _ => match bot.choose_in(&decision, engine.state()) {
            Answer::PayMana(PayChoice::Cancel) => Answer::PayMana(PayChoice::Auto),
            other => other,
        },
    };
    apply_answer(engine, &decision, given).ok()
}

/// The game of a card: what waits on the stack is checked as it goes.
struct Walk<'a> {
    name: &'a str,
    engine: Engine,
    bot: RandomBot,
    check: Check,
    found: BTreeMap<String, String>,
    seen: BTreeMap<String, u32>,
    least: BTreeMap<Step, BTreeSet<String>>,
    left: usize,
    once: Option<Once>,
    asked: Option<Asked>,
}

/// What a walk asks of every question of a game, and what it found.
struct Asked {
    look: fn(&Engine) -> Option<String>,
    found: BTreeSet<String>,
}

/// The step `engine` is in when it asks something no player's priority came before: a question of the step's own.
fn own_question(engine: &Engine) -> Option<Step> {
    let acted = |event: &&Event| {
        matches!(
            event,
            Event::StepBegan { .. }
                | Event::PriorityPassed { .. }
                | Event::ManualAction { .. }
                | Event::ResolutionBegan { .. }
        )
    };
    match engine.events().iter().rev().find(acted)? {
        Event::StepBegan { step, .. } => Some(*step),
        _ => None,
    }
}

impl Walk<'_> {
    /// Hands the game to the check, [`LOOKS`] times at most for each ability.
    fn look(&mut self) {
        let Some(ability) = (self.check.on)(&self.engine, self.name) else {
            return;
        };
        let looks = self.seen.entry(ability.clone()).or_default();
        *looks += 1;
        if *looks <= LOOKS
            && let Some(wrong) = (self.check.wrong)(&self.engine, self.name)
        {
            self.found.entry(ability).or_insert(wrong);
        }
    }

    /// Answers one question; `false` once the game or the script is over.
    fn step(&mut self) -> bool {
        self.left = self.left.saturating_sub(1);
        if self.left == 0 {
            return false;
        }
        if let Some(once) = &mut self.once {
            once.look(&self.engine);
        }
        if let Some(asked) = &mut self.asked {
            asked.found.extend((asked.look)(&self.engine));
        }
        if matches!(
            self.engine.decision().map(|asked| &asked.kind),
            Some(DecisionKind::Priority(_))
        ) {
            self.look();
        }
        if let Some(DecisionKind::ChooseCards(options)) =
            self.engine.decision().map(|asked| &asked.kind)
            && options.min == 0
            && !options.from.is_empty()
            && let Some(step) = own_question(&self.engine)
        {
            let texts = self.least.entry(step).or_default();
            texts.insert(options.text.clone());
        }
        let attack = match self
            .engine
            .decision()
            .map(|asked| (&asked.kind, asked.player))
        {
            Some((DecisionKind::DeclareAttackers(options), PlayerId(0))) => {
                let all: Vec<(ObjectId, AttackTarget)> = options
                    .attackers
                    .iter()
                    .filter_map(|one| Some((one.object, *one.defenders.first()?)))
                    .collect();
                options.accepts(&all).then_some(all)
            }
            _ => None,
        };
        if let Some(all) = attack {
            let decision = self.engine.decision().cloned();
            return decision.is_some_and(|decision| {
                apply_answer(
                    &mut self.engine,
                    &decision,
                    w11a_declaration(all, Vec::new()),
                )
                .is_ok()
            });
        }
        answer(&mut self.engine, &mut self.bot).is_some()
    }

    /// Answers until the stack is empty and seat 0 holds priority.
    fn settle(&mut self) -> bool {
        loop {
            let state = self.engine.state();
            let free = state.stack().is_empty() && state.resolving().is_none();
            match self.engine.decision() {
                Some(asked) if free && matches!(asked.kind, DecisionKind::Priority(_)) => {
                    return true;
                }
                Some(_) => {}
                None => return false,
            }
            if !self.step() {
                return false;
            }
        }
    }

    /// Passes to `step` of the turn `turn`.
    fn until(&mut self, turn: u32, step: Step) -> bool {
        while self.engine.state().turn().number() < turn
            || (self.engine.state().turn().number() == turn
                && self.engine.state().turn().step() != step)
        {
            if !self.step() {
                return false;
            }
        }
        self.settle()
    }

    /// Takes `action` when it is offered, and settles.
    fn act(&mut self, action: &PriorityAction) -> bool {
        if self.engine.apply(Answer::Priority(action.clone())).is_err() {
            return true;
        }
        self.settle()
    }

    /// What a player does by hand, and settles; a refusal changes nothing.
    fn by_hand(&mut self, action: &ManualAction) -> bool {
        let _ = self.engine.manual(PlayerId(0), action);
        self.settle()
    }

    /// The first permanent `wanted` picks.
    fn find(&self, wanted: impl Fn(&GameObject) -> bool) -> Option<ObjectId> {
        let state = self.engine.state();
        state
            .zone(Zone::Battlefield)
            .iter()
            .copied()
            .find(|id| state.object(*id).is_some_and(&wanted))
    }

    /// Each ability of the card that is offered, activated on a copy.
    fn activate(&mut self) {
        let Some(DecisionKind::Priority(options)) = self.engine.decision().map(|asked| &asked.kind)
        else {
            return;
        };
        let state = self.engine.state();
        let ours: Vec<PriorityAction> = options
            .abilities
            .iter()
            .filter(|ability| {
                state
                    .object(ability.object)
                    .is_some_and(|object| object.own_card().name == self.name)
            })
            .map(|ability| PriorityAction::Activate(*ability))
            .collect();
        for action in ours {
            for attempt in 0..3 {
                let mut copy = Walk {
                    name: self.name,
                    engine: self.engine.clone(),
                    bot: RandomBot::new(attempt, 3),
                    check: self.check,
                    found: BTreeMap::new(),
                    seen: BTreeMap::new(),
                    least: BTreeMap::new(),
                    left: 40,
                    once: self.once.as_ref().map(|_| Once::default()),
                    asked: self.asked.as_ref().map(|asked| Asked {
                        look: asked.look,
                        found: BTreeSet::new(),
                    }),
                };
                if copy.engine.apply(Answer::Priority(action.clone())).is_ok() {
                    while copy.seen.is_empty() && copy.step() {}
                }
                if let (Some(once), Some(copied)) = (&mut self.once, &mut copy.once) {
                    copied.end();
                    once.followed.append(&mut copied.followed);
                }
                if let (Some(asked), Some(copied)) = (&mut self.asked, &mut copy.asked) {
                    // The ability resolves too, once what it costs is paid.
                    while !copy_is_done(&copy.engine) && copy.left > 0 {
                        copied.found.extend((copied.look)(&copy.engine));
                        copy.left -= 1;
                        if answer(&mut copy.engine, &mut copy.bot).is_none() {
                            break;
                        }
                    }
                    asked.found.append(&mut copied.found);
                }
                if !copy.seen.is_empty() {
                    self.found.append(&mut copy.found);
                    break;
                }
            }
        }
    }

    /// What a turn can bring, one thing after another.
    fn busy(&mut self) -> bool {
        let creature = |of: usize| {
            move |object: &GameObject| {
                object.controller() == PlayerId::from_index(of)
                    && object.card().is_type(CardType::Creature)
                    && object.card().name.starts_with("Plain")
            }
        };
        self.activate();
        let life = |player: usize, delta: i32| ManualAction::Life {
            player: PlayerId::from_index(player),
            delta,
        };
        for action in [
            life(0, 2),
            life(0, -1),
            life(1, -1),
            ManualAction::Draw { count: 1 },
        ] {
            if !self.by_hand(&action) {
                return false;
            }
        }
        for seat in [1, 0] {
            if let Some(object) = self.find(creature(seat))
                && !self.by_hand(&ManualAction::Move {
                    object,
                    to: ManualZone::Graveyard,
                })
            {
                return false;
            }
        }
        let hand: Vec<ObjectId> = self.engine.state().zone(Zone::Hand(PlayerId(0))).to_vec();
        for card in hand {
            let land = self
                .engine
                .state()
                .object(card)
                .is_some_and(|object| object.card().is_type(CardType::Land));
            let action = if land {
                PriorityAction::PlayLand(card)
            } else {
                PriorityAction::CastSpell(card)
            };
            if !self.act(&action) {
                return false;
            }
        }
        true
    }
}

/// Whether nothing waits on the stack and nothing resolves.
fn copy_is_done(engine: &Engine) -> bool {
    engine.state().stack().is_empty() && engine.state().resolving().is_none()
}

/// What `look` says of the questions of the two games of `card` on the board with permanents that can't be sacrificed.
pub fn asked_of_bound(
    card: &Arc<CardDefinition>,
    look: fn(&Engine) -> Option<String>,
) -> BTreeSet<String> {
    let check = Check {
        on: |_, _| None,
        wrong: |_, _| None,
    };
    let mut found = BTreeSet::new();
    for cast in [false, true] {
        let Ok(engine) = bound_table(card, cast) else {
            continue;
        };
        let mut walk = begun(card, engine, check, BTreeMap::new());
        walk.asked = Some(Asked {
            look,
            found: BTreeSet::new(),
        });
        walk.play(card, cast);
        found.extend(walk.asked.into_iter().flat_map(|asked| asked.found));
    }
    found
}

/// What `check` finds wrong with `card`, by ability: the card in play through a busy turn and the next, then cast.
pub fn walked(card: &Arc<CardDefinition>, check: Check) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for cast in [false, true] {
        if let Some(walk) = script(card, cast, check, std::mem::take(&mut found), false) {
            found = walk.found;
        }
    }
    found
}

/// A game once its script is over: the engine, and the questions its steps asked by themselves that take no card for an
/// answer.
pub struct Played {
    pub engine: Engine,
    pub least: BTreeMap<Step, BTreeSet<String>>,
}

/// The two games of `card` once their scripts are over, for a check of their logs.
pub fn played(card: &Arc<CardDefinition>) -> Vec<Played> {
    let check = Check {
        on: |_, _| None,
        wrong: |_, _| None,
    };
    [false, true]
        .into_iter()
        .filter_map(|cast| script(card, cast, check, BTreeMap::new(), false))
        .map(|walk| Played {
            engine: walk.engine,
            least: walk.least,
        })
        .collect()
}

/// The questions the two games of `card` ask in a row, and each of its abilities activated on a copy.
pub fn counted(card: &Arc<CardDefinition>) -> Vec<Followed> {
    let check = Check {
        on: |engine, name| {
            let top = engine.state().object(*engine.state().stack().last()?)?;
            let of = top
                .ability()
                .map_or(top.id(), |ability| ability.source().id);
            (engine.state().object(of)?.card().name == name).then(|| name.to_owned())
        },
        wrong: |_, _| None,
    };
    [false, true]
        .into_iter()
        .filter_map(|cast| script(card, cast, check, BTreeMap::new(), true))
        .filter_map(|walk| walk.once)
        .flat_map(|once| once.followed)
        .filter(|one| one.after.card == card.name)
        .collect()
}

/// The game of `card`, `cast` or in play from the start, with what was `found` so far.
fn script(
    card: &Arc<CardDefinition>,
    cast: bool,
    check: Check,
    found: BTreeMap<String, String>,
    count: bool,
) -> Option<Walk<'_>> {
    let mut walk = begun(card, busy_table(card, cast).ok()?, check, found);
    walk.once = count.then(Once::default);
    walk.play(card, cast);
    Some(walk)
}

/// A game of `card` before its script.
fn begun(
    card: &Arc<CardDefinition>,
    engine: Engine,
    check: Check,
    found: BTreeMap<String, String>,
) -> Walk<'_> {
    Walk {
        name: card.name.as_str(),
        engine,
        bot: RandomBot::new(17, 1),
        check,
        found,
        seen: BTreeMap::new(),
        least: BTreeMap::new(),
        left: SCRIPT_ANSWERS,
        once: None,
        asked: None,
    }
}

impl Walk<'_> {
    /// The whole script: `card` is cast from the hand, or is in play through a busy turn and the next.
    fn play(&mut self, card: &CardDefinition, cast: bool) {
        if cast {
            // The first card of the hand is the one walked.
            let hand = self.engine.state().zone(Zone::Hand(PlayerId(0)));
            if let Some(own) = hand.first().copied() {
                self.act(&if card.is_type(CardType::Land) {
                    PriorityAction::PlayLand(own)
                } else {
                    PriorityAction::CastSpell(own)
                });
            }
        } else {
            let _ = self.busy()
                && self.until(6, Step::BeginCombat)
                && self.until(6, Step::End)
                && self.until(7, Step::Main1)
                && self.until(8, Step::Main1);
        }
    }
}
