//! What each spell and ability of a card came to in the games of the smoke gate, read from the log of the game and the
//! rules seen on the stack: the report names those that resolve again and again and never do anything, and the steps that
//! are handed something and never do anything with it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_core::ids::ObjectId;
use mtg_engine::effects::Selector;
use mtg_engine::events::ResolutionOutcome;
use mtg_engine::fold::apply_event;
use mtg_engine::object::ObjectRef;
use mtg_engine::resolve::{effect_on_card, stack_rules, step_on_card};
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event, GameState};
use serde_json::Value;

/// Times a spell, an ability or a step has to come to nothing before the report names it: with fewer the games may just
/// not have held what it needs.
pub const OFTEN: usize = 8;

/// How the engine names the marks of players who take the passes of a repeated step in turn.
const PASSES: &str = "~pass:";

/// How the engine names whether the step at a place did what it says; the name stands for a player when it did.
const PERFORMED: &str = "?performed ";

/// The zone of the cards outside the game, where a Commander game has none (CR 903.11): what looks there finds nothing.
const OUTSIDE: &str = "\"Outside\"";

/// What a step reads that the bots seldom make in time: what happened earlier in the turn. A price is
/// none of them: one that nobody ever pays may be one that nobody can.
const SELDOM: [&str; 3] = ["ThisTurn\"", "\"ArrivedFrom\"", "\"Tally\""];

/// The parts of a step that name what it acts on.
const ACTS_ON: [&str; 6] = ["what", "to", "on", "from", "over", "affected"];

/// The steps that take counters off, which are handed things without any.
const COUNTERS_OFF: [&str; 3] = ["RemoveCounters", "RemoveAllCounters", "MoveCounters"];

/// What one step came to over the games.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct StepUse {
    /// Times it changed something, showed something or named something.
    did: usize,
    /// Times it was handed something, by an earlier step or as a target, and changed nothing.
    vain: usize,
}

/// What one spell or ability came to over the games.
#[derive(Debug, Clone, PartialEq)]
struct AbilityUse {
    /// Its rules as it stood on the stack.
    rules: Arc<Ability>,
    /// Times it resolved.
    resolved: usize,
    /// Times it resolved and one of its steps changed something.
    did: usize,
    /// Its steps, by their place in the rules.
    steps: BTreeMap<Vec<usize>, StepUse>,
}

/// The spells and abilities of one card that resolved in the games, by their rules.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Idle {
    abilities: BTreeMap<String, AbilityUse>,
}

/// A spell or ability of a card, or one of its steps, that came to nothing in every game.
#[derive(Debug, Clone, PartialEq)]
pub struct Nothing {
    /// The rules of the spell or ability.
    pub rules: Arc<Ability>,
    /// The place of the step in them; none for the whole of it.
    pub step: Option<Vec<usize>>,
    /// Times it came to nothing.
    pub times: usize,
}

impl Nothing {
    /// Whether what came to nothing reads what the bots seldom make in time, so that a right card is as likely named: what
    /// happened earlier in the turn.
    pub fn is_seldom_made(&self) -> bool {
        let written = self.to_string();
        SELDOM.iter().any(|word| written.contains(word))
    }
}

impl fmt::Display for Nothing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let step = self.step.as_deref().and_then(|path| {
            let effect = effect_on_card(self.rules.effects(), path)?;
            serde_json::to_string(effect).ok()
        });
        let words = match step {
            Some(step) => format!("the step {step} was handed something"),
            None => format!(
                "{} resolved",
                serde_json::to_string(&*self.rules).unwrap_or_default()
            ),
        };
        write!(f, "{words} {} times and never did anything", self.times)
    }
}

/// One object of the card on the stack: its rules, the modes chosen for it and whether each target slot has a target.
#[derive(Debug, Clone)]
struct OnStack {
    rules: Arc<Ability>,
    modes: Vec<usize>,
    targets: Vec<bool>,
}

/// The objects of the card that stood on the stack of one game.
#[derive(Debug, Clone, Default)]
pub struct Watch {
    seen: BTreeMap<ObjectId, OnStack>,
}

impl Watch {
    /// Notes the spells and abilities on the stack that come from the objects `card`.
    pub fn look(&mut self, engine: &Engine, card: &BTreeSet<ObjectId>) {
        let state = engine.state();
        for &id in state.zone(Zone::Stack) {
            // A card can be cast again with other choices; the object of an ability stands there once.
            if self.seen.contains_key(&id) && !card.contains(&id) {
                continue;
            }
            let Some(object) = state.object(id) else {
                continue;
            };
            let from = object.ability().map_or(id, |ability| ability.source().id);
            if !card.contains(&from) {
                continue;
            }
            if let Some(rules) = stack_rules(state, id) {
                let choices = object.choices();
                let seen = OnStack {
                    rules,
                    modes: choices.modes.clone(),
                    targets: choices
                        .targets
                        .iter()
                        .map(|slot| !slot.is_empty())
                        .collect(),
                };
                self.seen.insert(id, seen);
            }
        }
    }
}

/// The resolution under way in a log.
struct Under {
    object: ObjectId,
    position: Vec<usize>,
    /// Whether anything happened since the last step ended.
    did: bool,
    /// Whether an earlier step did anything.
    any: bool,
    /// The names of the resolution that stand for something.
    named: BTreeSet<String>,
    /// The place of the last step that did something: the steps of one kind after it can have been done with it (damage
    /// dealt to two targets at once).
    last: Option<Vec<usize>>,
}

impl Under {
    fn new(object: ObjectId) -> Self {
        Under {
            object,
            position: vec![0],
            did: false,
            any: false,
            named: BTreeSet::new(),
            last: None,
        }
    }
}

impl Idle {
    /// The spells and abilities that resolved at least [`OFTEN`] times and never did anything, and the steps of the
    /// others that were handed something as often and never did anything with it.
    pub fn nothing(&self) -> Vec<Nothing> {
        let mut found = Vec::new();
        for (written, ability) in &self.abilities {
            if written.contains(OUTSIDE) {
                continue;
            }
            let rules = &ability.rules;
            if ability.did == 0 {
                if ability.resolved >= OFTEN {
                    found.push(Nothing {
                        rules: Arc::clone(rules),
                        step: None,
                        times: ability.resolved,
                    });
                }
                continue;
            }
            let idle = |step: &StepUse| step.did == 0 && step.vain >= OFTEN;
            let steps = ability.steps.iter().filter(|(_, step)| idle(step));
            found.extend(steps.map(|(path, step)| Nothing {
                rules: Arc::clone(rules),
                step: Some(path.clone()),
                times: step.vain,
            }));
        }
        found
    }

    /// Counts the steps of the game that began as `state`: `events` is its log and `watch` what stood on its stack.
    pub fn count(&mut self, mut state: GameState, events: &[Event], watch: &Watch) {
        let mut under: Option<Under> = None;
        for event in events {
            match (event, &mut under) {
                (Event::ResolutionBegan { object }, _) if watch.seen.contains_key(object) => {
                    under = Some(Under::new(*object));
                }
                (Event::ResolutionEnded { object, outcome }, Some(now)) => {
                    if now.object == *object {
                        self.ended(watch, now, *outcome);
                        under = None;
                    } else {
                        // Another object of the stack ends within a resolution when it is countered.
                        now.did = true;
                    }
                }
                (
                    Event::StepDone {
                        position, bound, ..
                    },
                    Some(now),
                ) => {
                    let of_card = |name: &str| !name.starts_with(['~', '?']);
                    now.did |= (bound.iter()).any(|(name, to)| of_card(name) && !to.is_empty());
                    let did = std::mem::take(&mut now.did);
                    now.any |= did;
                    // Players who take a step by turns have it told as one that did what it says.
                    for (name, to) in bound {
                        if let Some(place) = name.strip_prefix(PERFORMED)
                            && !to.is_empty()
                        {
                            let place = place.split('.').filter_map(|at| at.parse().ok());
                            self.credit(watch, now, &place.collect::<Vec<usize>>());
                        }
                    }
                    // The marks of players who take turns are no step that ran.
                    if !bound.iter().any(|(name, _)| name.starts_with(PASSES)) {
                        self.step(watch, now, did);
                    }
                    now.position.clone_from(position);
                    for (name, to) in bound {
                        if to.is_empty() {
                            now.named.remove(name);
                        } else {
                            now.named.insert(name.clone());
                        }
                    }
                }
                (_, Some(now)) => now.did |= changes(event, &state),
                _ => {}
            }
            // A log the engine wrote folds; one that does not says nothing more of its steps.
            if apply_event(&mut state, event).is_err() {
                return;
            }
        }
    }

    /// The entry of the rules of an object that stood on the stack.
    fn of(&mut self, on: &OnStack) -> &mut AbilityUse {
        let key = serde_json::to_string(&*on.rules).unwrap_or_default();
        self.abilities.entry(key).or_insert_with(|| AbilityUse {
            rules: Arc::clone(&on.rules),
            resolved: 0,
            did: 0,
            steps: BTreeMap::new(),
        })
    }

    /// Notes that the step at `place` did something, and with it each step that holds it.
    fn credit(&mut self, watch: &Watch, now: &Under, place: &[usize]) {
        let Some(on) = watch.seen.get(&now.object) else {
            return;
        };
        for end in 1..=place.len() {
            if let Some(path) = step_on_card(&on.rules, &on.modes, &place[..end]) {
                self.of(on).steps.entry(path).or_default().did += 1;
            }
        }
    }

    /// Counts the step `now` stands at, which `did` something or nothing.
    fn step(&mut self, watch: &Watch, now: &mut Under, did: bool) {
        if did {
            self.credit(watch, now, &now.position);
            now.last = Some(now.position.clone());
            return;
        }
        let Some(on) = watch.seen.get(&now.object) else {
            return;
        };
        let at = |position: &[usize]| {
            let path = step_on_card(&on.rules, &on.modes, position)?;
            let effect = effect_on_card(on.rules.effects(), &path)?;
            Some((path, effect))
        };
        let Some((path, effect)) = at(&now.position) else {
            return;
        };
        let with_the_last = (now.last.as_deref().and_then(at)).is_some_and(|(_, last)| {
            std::mem::discriminant(last) == std::mem::discriminant(effect)
        });
        if !with_the_last && was_handed(effect, &now.named, &on.targets) {
            self.of(on).steps.entry(path).or_default().vain += 1;
        }
    }

    fn ended(&mut self, watch: &Watch, over: &Under, outcome: ResolutionOutcome) {
        if let Some(on) = watch.seen.get(&over.object)
            && outcome == ResolutionOutcome::Resolved
        {
            let ability = self.of(on);
            ability.resolved += 1;
            ability.did += usize::from(over.any || over.did);
        }
    }
}

/// Whether `effect` acts on something it was handed, a name of the resolution or a target, and all of it stands for
/// something.
fn was_handed(effect: &Effect, named: &BTreeSet<String>, targets: &[bool]) -> bool {
    let Ok(Value::Object(step)) = serde_json::to_value(effect) else {
        return false;
    };
    let mut any = false;
    for (kind, parts) in &step {
        if COUNTERS_OFF.contains(&kind.as_str()) {
            return false;
        }
        for part in ACTS_ON.iter().filter_map(|part| parts.get(*part)) {
            let there = if let Some(name) = part.get("Bound").and_then(Value::as_str) {
                named.contains(name)
            } else if let Some(slot) = part.get("Target").and_then(Value::as_u64) {
                usize::try_from(slot).is_ok_and(|slot| targets.get(slot) == Some(&true))
            } else {
                continue;
            };
            if !there {
                return false;
            }
            any = true;
        }
    }
    any
}

/// Whether `event`, logged in the middle of a resolution as the game stands at `state`, changes the game or tells a
/// player something.
fn changes(event: &Event, state: &GameState) -> bool {
    let here = |named: &ObjectRef| {
        (state.object(named.id)).is_some_and(|object| object.reference() == *named)
    };
    match event {
        Event::ChoiceMade { .. }
        | Event::OptionTaken { .. }
        | Event::ConditionsFailed { .. }
        | Event::AbilityTriggered(_)
        | Event::PriorityGranted { .. } => false,
        Event::EffectCreated { effect } => match &effect.selector {
            Selector::Objects(objects) => objects.iter().any(here),
            _ => true,
        },
        Event::Remembered(change) => !change.objects.is_empty() || !change.values.is_empty(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the smoke gate names a spell, an ability or a step that never does anything in its games, for each way a step can come to nothing (nothing where it looks, a thing that has moved on, a value nobody keeps), and none that changes a permanent, a life total or another spell, or that merely had nothing to act on now and then.
    use mtg_cards::CardDefinition;
    use rstest::rstest;
    use serde_json::json;

    use super::super::{DEFAULT_SEEDS, smoke_card};
    use super::*;
    use crate::cards::{creature, instant};

    fn entering(effects: &Value) -> CardDefinition {
        let when = json!({"ZoneChange": {"what": ["This"], "to": "Battlefield"}});
        let rules = json!({"Triggered": {"when": when, "effects": effects}});
        let rules: Ability = serde_json::from_value(rules).unwrap();
        CardDefinition::clone(&creature("Tested", 2, &[], 2, 2)).with_rules(rules)
    }

    /// The names of what comes to nothing: the kind of the step, or `whole`.
    fn named(card: &CardDefinition) -> Vec<String> {
        let report = smoke_card(card, &DEFAULT_SEEDS);
        assert_eq!(report.failure, None);
        assert!(report.uses.resolved >= OFTEN, "{:?}", report.uses);
        let kind = |found: &Nothing| {
            assert!(found.times >= OFTEN && found.to_string().contains("never did anything"));
            let Some(path) = &found.step else {
                return "whole".to_owned();
            };
            let effect = effect_on_card(found.rules.effects(), path).unwrap();
            let Value::Object(effect) = serde_json::to_value(effect).unwrap() else {
                panic!("a step with parts: {effect:?}");
            };
            effect.keys().next().unwrap().clone()
        };
        report.idle.nothing().iter().map(kind).collect()
    }

    #[rstest]
    #[case::life(json!([{"GainLife": {"amount": 1}}]), &[])]
    #[case::a_pump(json!([{"Continuous": {"affected": "This", "mods": [{"ModifyPT": {"power": 1, "toughness": 1}}], "duration": "UntilEndOfTurn"}}]), &[])]
    #[case::looks_where_nothing_is(json!([{"Exile": {"what": {"Each": [{"In": "Graveyard"}, "BottomOfLibrary"]}}}]), &["whole"])]
    #[case::a_value_nobody_keeps(json!([{"ChooseValue": {"kind": "Color", "as": "color"}}]), &["whole"])]
    #[case::beside_a_step_that_does(json!([{"GainLife": {"amount": 1}}, {"Exile": {"what": {"Each": [{"In": "Graveyard"}, "BottomOfLibrary"]}}}]), &[])]
    #[case::handed_what_it_cannot_use(json!([{"Bind": {"what": "This", "as": "it"}}, {"Attach": {"what": {"Bound": "it"}, "to": {"Bound": "it"}}}]), &["Attach"])]
    #[case::handed_what_it_uses(json!([{"Bind": {"what": "This", "as": "it"}}, {"Tap": {"what": {"Bound": "it"}}}]), &[])]
    #[case::damage_dealt_at_once(json!([{"Bind": {"what": "This", "as": "it"}}, {"DealDamage": {"to": "Opponents", "amount": 1}}, {"DealDamage": {"to": {"Bound": "it"}, "amount": 1}}]), &[])]
    #[case::a_step_whose_own_steps_do(json!([{"Bind": {"what": "This", "as": "it"}}, {"RepeatEach": {"over": {"Bound": "it"}, "as": "each", "effects": [{"GainLife": {"amount": 1}}]}}]), &[])]
    #[case::a_conjured_card(json!([{"Conjure": {"name": "Opt", "zone": "Hand"}}]), &[])]
    #[case::a_card_from_outside(json!([{"Search": {"zone": "Outside", "filter": [{"Type": "Sorcery"}, {"OwnedBy": "You"}], "as": "found"}}, {"Move": {"what": {"Bound": "found"}, "to": "Hand"}}]), &[])]
    fn a_trigger_that_comes_to_nothing_is_named(#[case] effects: Value, #[case] names: &[&str]) {
        assert_eq!(named(&entering(&effects)), names);
    }

    #[rstest]
    #[case::earlier_this_turn(json!([{"Move": {"what": {"Each": [{"OwnedBy": "You"}, "DiscardedThisTurn", {"In": "Graveyard"}]}, "to": "Hand"}}]), true)]
    #[case::arrived_this_turn(json!([{"Exile": {"what": {"Each": [{"ArrivedFrom": "Battlefield"}, {"In": "Graveyard"}]}}}]), true)]
    #[case::a_price(json!([{"Pay": {"cost": "{5}", "paid": [{"GainLife": {"amount": 1}}]}}]), false)]
    #[case::until_the_turn_ends(json!([{"Continuous": {"affected": "This", "mods": [{"AddKeyword": "Flying"}], "duration": "UntilEndOfTurn"}}]), false)]
    #[case::the_wrong_place(json!([{"Exile": {"what": {"Each": [{"In": "Graveyard"}, "BottomOfLibrary"]}}}]), false)]
    fn what_the_bots_seldom_make_is_told_apart(#[case] effects: Value, #[case] seldom: bool) {
        let rules = json!({"Triggered": {"when": {"ZoneChange": {"what": ["This"], "to": "Battlefield"}}, "effects": effects}});
        let nothing = Nothing {
            rules: Arc::new(serde_json::from_value(rules).unwrap()),
            step: None,
            times: OFTEN,
        };
        assert_eq!(nothing.is_seldom_made(), seldom);
    }

    #[test]
    fn a_spell_that_counters_another_did_something() {
        let rules = json!({"Spell": {"targets": [{"what": {"Object": ["Spell"]}}], "effects": [{"Counter": {"what": {"Target": 0}}}]}});
        let rules: Ability = serde_json::from_value(rules).unwrap();
        let card = CardDefinition::clone(&instant("Tested", 1, &[])).with_rules(rules);
        assert_eq!(named(&card), [""; 0]);
    }

    #[rstest]
    #[case::a_name(json!({"Tap": {"what": {"Bound": "it"}}}), true)]
    #[case::a_name_of_nothing(json!({"Tap": {"what": {"Bound": "other"}}}), false)]
    #[case::a_target(json!({"Destroy": {"what": {"Target": 0}}}), true)]
    #[case::a_slot_without_a_target(json!({"Destroy": {"what": {"Target": 1}}}), false)]
    #[case::one_of_two(json!({"Attach": {"what": {"Bound": "it"}, "to": {"Bound": "other"}}}), false)]
    #[case::a_filter(json!({"Tap": {"what": {"Each": [{"Type": "Creature"}]}}}), false)]
    #[case::counters_it_may_lack(json!({"RemoveAllCounters": {"from": {"Target": 0}}}), false)]
    fn a_step_is_handed_names_and_targets_that_stand_for_something(
        #[case] effect: Value,
        #[case] handed: bool,
    ) {
        let effect: Effect = serde_json::from_value(effect).unwrap();
        let named = BTreeSet::from(["it".to_owned()]);
        assert_eq!(was_handed(&effect, &named, &[true, false]), handed);
    }
}
