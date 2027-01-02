//! What a declaration of blockers is worth by the engine's forecast of the combat, asked once for blocks that come to
//! the same: creatures that are alike block, deal damage and die alike.

use std::collections::{BTreeMap, BTreeSet};

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::trigger::ReplaceWhen;
use mtg_cards::value::CounterKind;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::characteristics::Characteristics;
use mtg_engine::combat::{AttackTarget, Attacker};
use mtg_engine::decision::{Answer, AttackOptions, BlockOptions, BlockerOption};
use mtg_engine::effects::Selector;
use mtg_engine::keywords::keywords_of;
use mtg_engine::object::GameObject;

use super::combat::{Blocks, forecast_score, worth_in_fight};
use super::knobs::{Rule, follows};
use super::reckon::Reckoning;
use super::seen::{Body, Seen};

/// Which attackers are blocked by what: the kind of each and of its blockers in order, whichever creatures they are.
type Shape = Vec<(usize, Vec<usize>)>;

/// The blocks of one declaration and what the engine's forecast says of them to the seat that declares.
pub struct Fights<'a> {
    engine: &'a Engine,
    seen: Seen<'a>,
    reckoning: Reckoning<'a>,
    options: &'a BlockOptions,
    /// What each creature is worth in the fight.
    values: BTreeMap<ObjectId, f64>,
    kinds: BTreeMap<ObjectId, usize>,
    known: BTreeMap<Shape, Option<f64>>,
}

impl<'a> Fights<'a> {
    /// The fights `player` may choose among by `options`, the pending question of `engine`.
    pub fn of(engine: &'a Engine, player: PlayerId, options: &'a BlockOptions) -> Self {
        let seen = Seen::new(engine.state(), player);
        let bodies = seen.bodies();
        let mut values: BTreeMap<ObjectId, f64> = bodies
            .iter()
            .map(|body| (body.id, worth_in_fight(&seen, body, &bodies)))
            .collect();
        // What the seat regenerates once it blocks is not lost.
        for saved in super::clash::regrown(&seen, &bodies) {
            values.insert(saved, 0.0);
        }
        let ids =
            |option: &BlockerOption| [option.object].into_iter().chain(option.can_block.clone());
        let fighting: BTreeSet<ObjectId> = options.blockers.iter().flat_map(ids).collect();
        let kinds = kinds(
            &seen,
            bodies.iter().filter(|body| fighting.contains(&body.id)),
            &values,
        );
        let worth = |id: ObjectId| values.get(&id).copied().unwrap_or_default();
        let kind = |id: ObjectId| kind_in(&kinds, id);
        let reckoning = Reckoning::of(seen, options, &bodies, worth, kind);
        Fights {
            engine,
            seen,
            reckoning,
            options,
            values,
            kinds,
            known: BTreeMap::new(),
        }
    }

    /// The seat's view of the table.
    pub fn seen(&self) -> &Seen<'a> {
        &self.seen
    }

    /// What may block what.
    pub fn options(&self) -> &'a BlockOptions {
        self.options
    }

    /// The best blocks by arithmetic ([`Reckoning`]).
    pub fn reckoned(&self) -> Blocks {
        self.reckoning.blocks()
    }

    /// Asks the forecast, `most` times, whose damage does not reach the creatures with protection or a shield of their
    /// own; how many of the times are left.
    pub fn ask_shields(&mut self, most: u32) -> u32 {
        let (mut open, mut left) = (self.shielded(), most);
        while left > 0 && !open.is_empty() && !super::clock::stopped() {
            left -= 1;
            // One question for as many of them as there are attackers, each first in the way of its own.
            let mut asked = Blocks::new();
            for (wall, at) in &open {
                if !asked.iter().any(|(held, met)| held == wall || met == at) {
                    asked.push((*wall, *at));
                }
            }
            open.retain(|pair| !asked.contains(pair));
            let blocks = self.with_needed(&asked);
            let answer = Answer::DeclareBlockers(blocks.clone());
            let forecast = self.engine.preview_forecast(self.seen.seat(), &answer);
            let Some(forecast) = forecast.ok().filter(|_| self.options.accepts(&blocks)) else {
                continue;
            };
            for (wall, at) in asked.into_iter().filter(|pair| blocks.contains(pair)) {
                self.reckoning.learn_shield(&forecast, wall, at);
            }
        }
        left
    }

    /// `blocks` with one more creature behind each that blocks what takes two, without those that have none to spare.
    fn with_needed(&self, blocks: &Blocks) -> Blocks {
        let mut all = blocks.clone();
        for (wall, at) in blocks {
            let two = self
                .options
                .min_blockers
                .iter()
                .any(|(held, least)| held == at && *least > 1);
            if !two {
                continue;
            }
            let mut spare = self.options.blockers.iter().filter(|option| {
                option.can_block.contains(at) && !all.iter().any(|(held, _)| *held == option.object)
            });
            match spare.next().map(|option| option.object) {
                Some(other) => all.push((other, *at)),
                None => all.retain(|pair| *pair != (*wall, *at)),
            }
        }
        all
    }

    /// Each creature with protection or that some damage does not reach, before each attacker it may block.
    fn shielded(&self) -> Blocks {
        let shield = |rule: &Ability| {
            matches!(
                rule,
                Ability::Replacement {
                    when: ReplaceWhen::Damage { .. },
                    ..
                }
            )
        };
        let protected = |keyword: &Keyword| {
            matches!(
                keyword,
                Keyword::Protection(_) | Keyword::ProtectionSparing { .. }
            )
        };
        let state = self.seen.state();
        let walls = self.options.blockers.iter().filter(|option| {
            let card = self.seen.card(option.object);
            card.is_some_and(|card| card.rules.iter().any(|rule| shield(rule)))
                || keywords_of(state, option.object).into_iter().any(protected)
        });
        walls
            .flat_map(|option| option.can_block.iter().map(|at| (option.object, *at)))
            .collect()
    }

    /// What arithmetic says `blocks` are worth to the seat.
    pub fn reckon(&self, blocks: &Blocks) -> f64 {
        self.reckoning.told(blocks)
    }

    /// What `blocks` are worth to the seat, for one of the forecasts left in `budget`; `None` without one, for blocks the
    /// rules refuse and once the seat has to answer.
    pub fn score(&mut self, blocks: &Blocks, budget: &mut u32) -> Option<f64> {
        if *budget == 0 || super::clock::stopped() || !self.options.accepts(blocks) {
            return None;
        }
        *budget -= 1;
        let ordered = follows(Rule::Divided)
            .then(|| self.reckoning.in_order(blocks))
            .filter(|ordered| ordered.len() == blocks.len());
        let blocks = ordered.as_ref().unwrap_or(blocks);
        let shape = self.shape(blocks);
        if let Some(known) = self.known.get(&shape) {
            return *known;
        }
        let answer = Answer::DeclareBlockers(blocks.clone());
        let forecast = self.engine.preview_forecast(self.seen.seat(), &answer).ok();
        if let Some(forecast) = forecast.as_ref().filter(|_| blocks.is_empty()) {
            self.reckoning.learn(forecast);
        }
        let worth = forecast.map(|forecast| forecast_score(&self.seen, &self.values, &forecast));
        self.known.insert(shape, worth);
        worth
    }

    fn shape(&self, blocks: &Blocks) -> Shape {
        let mut fights: Vec<(ObjectId, Vec<usize>)> = Vec::new();
        for (blocker, attacker) in blocks {
            let kind = self.kind(*blocker);
            match fights.iter_mut().find(|(held, _)| held == attacker) {
                Some((_, blockers)) => blockers.push(kind),
                None => fights.push((*attacker, vec![kind])),
            }
        }
        let mut shape: Shape = fights
            .into_iter()
            .map(|(attacker, blockers)| (self.kind(attacker), blockers))
            .collect();
        shape.sort();
        shape
    }

    /// The kind of `creature`.
    fn kind(&self, creature: ObjectId) -> usize {
        kind_in(&self.kinds, creature)
    }
}

/// The kind of `creature` among `kinds`; one that was not told apart is its own.
fn kind_in(kinds: &BTreeMap<ObjectId, usize>, creature: ObjectId) -> usize {
    let own = || usize::try_from(creature.0).unwrap_or(0) + kinds.len();
    kinds.get(&creature).copied().unwrap_or_else(own)
}

/// What a fight reads of a creature nothing else on the table points at.
#[derive(PartialEq)]
struct Look<'a> {
    controller: PlayerId,
    attacks: Option<AttackTarget>,
    worth: f64,
    chars: &'a Characteristics,
    tapped: bool,
    damage: u32,
    deathtouched: bool,
    token: bool,
    counters: Vec<(&'a CounterKind, u32)>,
    /// Last: the longest to compare.
    card: &'a CardDefinition,
}

/// A number for each of `creatures`, the same for those that are alike.
fn kinds<'b>(
    seen: &Seen<'_>,
    creatures: impl Iterator<Item = &'b Body>,
    values: &BTreeMap<ObjectId, f64>,
) -> BTreeMap<ObjectId, usize> {
    let pointed = pointed_at(seen);
    let attached = seen.state().attachment_index();
    let mut looks: Vec<Option<Look<'_>>> = Vec::new();
    let mut kinds = BTreeMap::new();
    for body in creatures {
        let object = seen.state().object(body.id);
        let look = object
            .filter(|_| {
                !attached.contains_key(&body.id) && !pointed.contains(&format!("{:?}", body.id))
            })
            .and_then(|object| look(seen, body, object, values));
        let same = look.as_ref().and_then(|look| {
            let alike = |other: &Option<Look<'_>>| other.as_ref() == Some(look);
            looks.iter().position(alike)
        });
        kinds.insert(body.id, same.unwrap_or(looks.len()));
        if same.is_none() {
            looks.push(look);
        }
    }
    kinds
}

/// The kind of each creature that may attack by `options`: those of one kind attack alike.
pub fn attacker_kinds(seen: &Seen<'_>, options: &AttackOptions) -> BTreeMap<ObjectId, usize> {
    let bodies = seen.bodies();
    let sent: Vec<&Body> = (bodies.iter())
        .filter(|body| options.attackers.iter().any(|one| one.object == body.id))
        .collect();
    let values: BTreeMap<ObjectId, f64> = (sent.iter())
        .map(|body| (body.id, worth_in_fight(seen, body, &bodies)))
        .collect();
    kinds(seen, sent.into_iter(), &values)
}

/// The [`Look`] of `object`; `None` when it is tied to another object or player.
fn look<'a>(
    seen: &Seen<'_>,
    body: &'a Body,
    object: &'a GameObject,
    values: &BTreeMap<ObjectId, f64>,
) -> Option<Look<'a>> {
    let permanent = object.permanent()?;
    let combat = seen.state().combat();
    let tied = permanent.attached_to().is_some()
        || permanent.paired_with().is_some()
        || permanent.chosen().is_some()
        || object.face_down().is_some()
        || combat.band_of(body.id).is_some();
    let attacker = combat.attackers().iter().find(|a| a.object() == body.id);
    (!tied).then(|| Look {
        controller: body.controller,
        attacks: attacker.map(Attacker::target),
        worth: values.get(&body.id).copied().unwrap_or_default(),
        chars: &body.chars,
        tapped: body.tapped,
        damage: permanent.damage(),
        deathtouched: permanent.deathtouched(),
        token: object.is_token(),
        counters: permanent.counters().collect(),
        card: object.card(),
    })
}

/// The objects the effects in force name, in words: a shield, a restriction or a pump on one creature sets it apart.
fn pointed_at(seen: &Seen<'_>) -> String {
    let effects = seen.state().effects().iter();
    let named: Vec<&Selector> = effects.map(|effect| &effect.selector).collect();
    let rules = seen.state().rule_effects();
    if named.is_empty() && rules.is_empty() {
        return String::new();
    }
    format!("{named:?}{rules:?}")
}

#[cfg(test)]
mod tests {
    //! Goal: blocks that are taken for others alike are worth what a forecast of their own says, whatever sets one of
    //! two like creatures apart: its size, a counter, damage, an Equipment, whom it attacks or a shield on it alone.
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use mtg_engine::PresetPermanent;
    use mtg_engine::choose::TargetChoice;
    use mtg_engine::decision::{DecisionKind, PayChoice, PriorityAction};
    use mtg_engine::rng::GameRng;
    use mtg_engine::turn::Step;
    use rstest::rstest;

    use super::*;
    use crate::cards::{keyworded, plains};
    use crate::corpus::card;
    use crate::driver::Driver;
    use crate::scenario::{Scenario, attached_to, damaged, ready, with_counters};

    /// Power, toughness and keywords.
    type Kind = (i32, i32, &'static [Keyword]);

    const FEW: &[Kind] = &[
        (1, 1, &[]),
        (2, 3, &[Keyword::Trample]),
        (3, 3, &[Keyword::FirstStrike]),
    ];

    /// Every keyword a fight turns on.
    const MANY: &[Kind] = &[
        (2, 2, &[]),
        (4, 3, &[Keyword::Trample]),
        (3, 1, &[Keyword::FirstStrike]),
        (2, 4, &[Keyword::DoubleStrike]),
        (1, 2, &[Keyword::Deathtouch]),
        (3, 2, &[Keyword::Lifelink]),
        (2, 2, &[Keyword::Indestructible]),
        (4, 4, &[Keyword::DoubleStrike, Keyword::Trample]),
        (2, 1, &[Keyword::Deathtouch, Keyword::Trample]),
        (3, 3, &[Keyword::Menace]),
    ];

    /// Six creatures of `kinds`, some with damage or a counter, and an Equipment on the first now and then.
    fn board(rng: &mut GameRng, seat: usize, kinds: &[Kind]) -> Vec<PresetPermanent> {
        let mut board: Vec<PresetPermanent> = (0..6)
            .map(|_| {
                let at = rng.index(kinds.len());
                let (power, toughness, keywords) = kinds[at];
                let one = keyworded(&format!("Kind {at}"), power, toughness, keywords);
                match rng.below(5) {
                    0 if toughness > 1 => damaged(one, 1),
                    1 => with_counters(ready(one), CounterKind::PlusOnePlusOne, 1),
                    _ => ready(one),
                }
            })
            .collect();
        if rng.below(2) == 0 {
            board.push(attached_to(ready(card("Bonesplitter").unwrap()), seat, 0));
        }
        board
    }

    /// Seat 0 attacks with all it has, at every other seat in turn; the first of them has to block, with the cards `more`
    /// too. With `shield`, one of the attackers takes no damage this turn.
    fn attacked(
        seats: usize,
        seed: u64,
        shield: bool,
        kinds: &[Kind],
        more: &[&str],
    ) -> Option<Driver> {
        let mut rng = GameRng::substream(seed, 0xF1);
        let mut table = Scenario::new(seats).at(6, 0, Step::Main1);
        for seat in 0..seats {
            let mut board = board(&mut rng, seat, kinds);
            board.push(ready(plains()));
            if seat == 1 {
                board.extend(more.iter().map(|name| ready(card(name).unwrap())));
            }
            let life = i32::try_from(4 + rng.below(20)).unwrap();
            table = table.battlefield(seat, board).life(seat, life);
        }
        let salve = card("Shielded Passage").unwrap();
        let mut driver = Driver::from_scenario(table.hand(0, [salve])).unwrap();
        let DecisionKind::Priority(options) = &driver.decision().unwrap().kind else {
            panic!("no priority");
        };
        let cast = PriorityAction::CastSpell(options.castable[0]);
        if shield {
            driver.answer(Answer::Priority(cast)).unwrap();
        }
        for _ in 0..60 {
            let decision = driver.decision().ok()?.clone();
            let answer = match &decision.kind {
                DecisionKind::DeclareBlockers(_) => return Some(driver),
                DecisionKind::DeclareAttackers(options) => {
                    let sent = options.attackers.iter().enumerate();
                    let at = |at: usize, foes: &[AttackTarget]| foes[at % foes.len()];
                    let attack = sent.map(|(n, o)| (o.object, at(n, &o.defenders)));
                    Answer::DeclareAttackers(attack.collect())
                }
                DecisionKind::ChooseTargets(options) => {
                    Answer::ChooseTargets(TargetChoice::Targets(vec![options.legal[0]]))
                }
                DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
                _ => Driver::passive_answer(&decision),
            };
            driver.answer(answer).unwrap();
        }
        None
    }

    #[rstest]
    fn blocks_alike_are_worth_the_same(
        #[values(2, 4)] seats: usize,
        #[values(false, true)] shield: bool,
    ) {
        let (mut asked, mut forecasts) = (0, 0);
        for seed in 0..25 {
            let Some(driver) = attacked(seats, seed, shield, FEW, &[]) else {
                continue;
            };
            let engine = driver.engine();
            let decision = engine.decision().unwrap();
            let DecisionKind::DeclareBlockers(options) = &decision.kind else {
                panic!("{decision:?}");
            };
            let mut rng = GameRng::substream(seed, 0xF2);
            let mut fights = Fights::of(engine, decision.player, options);
            for _ in 0..60 {
                let blocks = some_blocks(options, &mut rng);
                let alone = Fights::of(engine, decision.player, options).score(&blocks, &mut 1);
                let told = fights.score(&blocks, &mut 1);
                let close = |(a, b): (f64, f64)| (a - b).abs() < 1e-9;
                assert!(
                    alone.is_none() && told.is_none() || alone.zip(told).is_some_and(close),
                    "seed {seed}: {blocks:?} are worth {alone:?}, told {told:?}"
                );
                asked += usize::from(alone.is_some());
            }
            forecasts += fights.known.len();
        }
        assert!(
            asked > 500 && forecasts < asked * 9 / 10,
            "{asked}, {forecasts}"
        );
    }

    /// Up to one block for each creature of `options`, at random.
    fn some_blocks(options: &BlockOptions, rng: &mut GameRng) -> Blocks {
        let mut blocks = Blocks::new();
        for option in &options.blockers {
            if rng.below(3) == 0 {
                let at = rng.index(option.can_block.len());
                blocks.push((option.object, option.can_block[at]));
            }
        }
        blocks
    }

    /// Without triggers the fights are arithmetic: what it says of any blocks is what the engine forecasts, once that has
    /// told whom which damage does not reach.
    #[rstest]
    fn arithmetic_says_what_the_forecast_says(
        #[values(2, 4)] seats: usize,
        #[values(&[], &["Guard Gomazoa", "Teysa, Envoy of Ghosts"])] more: &[&str],
    ) {
        let mut asked = 0;
        for seed in 100..160 {
            let Some(driver) = attacked(seats, seed, false, MANY, more) else {
                continue;
            };
            let engine = driver.engine();
            let decision = engine.decision().unwrap();
            let DecisionKind::DeclareBlockers(options) = &decision.kind else {
                panic!("{decision:?}");
            };
            let mut rng = GameRng::substream(seed, 0xF3);
            let mut fights = Fights::of(engine, decision.player, options);
            // The damage between the others is no matter of the blocks, and a death to first strikes ends the count early.
            let bare = Blocks::new();
            let none = fights.score(&bare, &mut 1).unwrap();
            let none = (none, fights.reckon(&bare));
            if none.0 < -400.0 {
                continue;
            }
            fights.ask_shields(12);
            for _ in 0..40 {
                let blocks = some_blocks(options, &mut rng);
                let Some(told) = fights.score(&blocks, &mut 1) else {
                    continue;
                };
                let (told, reckoned) = (told - none.0, fights.reckon(&blocks) - none.1);
                assert!(
                    (told - reckoned).abs() < 1e-6,
                    "seed {seed}: {blocks:?} are worth {told}, by arithmetic {reckoned}"
                );
                asked += 1;
            }
        }
        assert!(asked > 200, "{asked}");
    }

    /// The blocks arithmetic finds keep the rules and come out no worse than none, any one block and most random ones.
    #[rstest]
    fn reckoned_blocks_are_the_better_ones(#[values(2, 4)] seats: usize) {
        let (mut asked, mut worse) = (0, 0);
        for seed in 200..240 {
            let Some(driver) = attacked(seats, seed, false, MANY, &[]) else {
                continue;
            };
            let engine = driver.engine();
            let decision = engine.decision().unwrap();
            let DecisionKind::DeclareBlockers(options) = &decision.kind else {
                panic!("{decision:?}");
            };
            let mut rng = GameRng::substream(seed, 0xF4);
            let mut fights = Fights::of(engine, decision.player, options);
            let found = fights.reckoned();
            assert!(options.accepts(&found), "seed {seed}: {found:?}");
            let held = fights.score(&found, &mut 1).unwrap();
            if held < -400.0 {
                continue;
            }
            let one = |o: &mtg_engine::decision::BlockerOption| {
                let at = o.can_block.iter().map(|at| vec![(o.object, *at)]);
                at.collect::<Vec<_>>()
            };
            let singles = options.blockers.iter().flat_map(one);
            for blocks in singles.chain([Blocks::new()]) {
                let other = fights.score(&blocks, &mut 1).unwrap_or(f64::MIN);
                assert!(
                    other <= held + 1e-6,
                    "seed {seed}: {blocks:?} {other}, {found:?} {held}"
                );
            }
            for _ in 0..40 {
                let blocks = some_blocks(options, &mut rng);
                let other = fights.score(&blocks, &mut 1).unwrap_or(f64::MIN);
                asked += 1;
                worse += usize::from(other > held + 1e-6);
            }
        }
        assert!(asked > 800 && worse * 100 < asked, "{worse} of {asked}");
    }

    /// Every declaration of up to one block for each creature of `options`.
    fn all_blocks(options: &BlockOptions) -> Vec<Blocks> {
        options
            .blockers
            .iter()
            .fold(vec![Blocks::new()], |all, option| {
                let more = all.iter().flat_map(|blocks| {
                    option.can_block.iter().map(|at| {
                        let mut blocks = blocks.clone();
                        blocks.push((option.object, *at));
                        blocks
                    })
                });
                let more: Vec<Blocks> = more.collect();
                all.into_iter().chain(more).collect()
            })
    }

    /// Among all blocks of up to four creatures arithmetic finds the best it knows, or one hardly worse.
    #[test]
    fn the_best_blocks_of_a_small_combat_are_found() {
        let (mut asked, mut short) = (0, Vec::new());
        for seed in 300..420 {
            let Some(driver) = attacked(2, seed, false, MANY, &[]) else {
                continue;
            };
            let engine = driver.engine();
            let decision = engine.decision().unwrap();
            let DecisionKind::DeclareBlockers(options) = &decision.kind else {
                panic!("{decision:?}");
            };
            let mut few = options.clone();
            few.blockers.truncate(4);
            let fights = Fights::of(engine, decision.player, &few);
            let found = fights.reckon(&fights.reckoned());
            let all = all_blocks(&few)
                .into_iter()
                .filter(|blocks| few.accepts(blocks));
            let best = all
                .map(|blocks| fights.reckon(&blocks))
                .fold(f64::MIN, f64::max);
            asked += 1;
            if found < best - 1.0 {
                short.push((seed, best - found));
            }
        }
        assert!(asked > 60 && short.len() * 20 < asked, "{asked}: {short:?}");
    }
}
