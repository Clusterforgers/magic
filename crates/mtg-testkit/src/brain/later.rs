//! What comes later and shows on no table: a turn a player takes on top, skips or has of another, a game they lose at a
//! step to come, what a trigger that waits will do, and the abilities of a permanent that wait for a state of its own
//! (the level of a Class, a stone that is harnessed, a Case solved, the charge of a Spacecraft, quest counters), and what a
//! player holds beside permanents (the monarch, the initiative, emblems, energy, experience).

use std::collections::BTreeSet;

use mtg_cards::ability::Ability;
use mtg_cards::effect::{Destination, Effect};
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::{Duration, Prohibited};
use mtg_cards::refs::{Pred, Ref};
use mtg_cards::trigger::TriggerPattern;
use mtg_cards::value::{Amount, Cmp, Condition, CounterKind};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::abilities::AbilitySource;
use mtg_engine::characteristics::goaded_by;
use mtg_engine::choose::Target;
use mtg_engine::decision::PriorityAction;
use mtg_engine::object::PermanentState;
use mtg_engine::rules::{Rule as GameRule, RuleEffect};
use mtg_engine::state::GameState;
use mtg_engine::triggers::Delayed;
use mtg_engine::turn::Step;
use mtg_engine::w6b_emblems::W6B_EMBLEM_NAME;
use mtg_engine::zones::Zone;

use super::aim;
use super::eval::permanent_value;
use super::knobs::{Rule, follows};
use super::rules;
use super::seen::{Body, Seen};

/// What a turn is worth: the card drawn, what its mana puts into play and its attack.
const TURN: f64 = 7.0;
/// What a loss costs that is set for a step to come: more than any position, less than the loss itself, since the game
/// may be won before.
const SET_LOSS: f64 = 200.0;
/// The share of its worth a permanent on its way back has: it misses the turn, and enters again.
const RETURNS: f64 = 0.9;
/// The turns an ability that waits for a state of its permanent counts for once it works, when it does something in each,
/// and when it does so now and then.
const EACH_TURN: f64 = 3.0;
const NOW_AND_THEN: f64 = 2.0;
/// The least an ability brings each time: one that reads as nothing still does something.
const LEAST: f64 = 0.5;
/// What an ability that always works is worth when no table shows what it does.
const STANDING: f64 = 3.0;
/// What the crown or the initiative is worth: two cards, until another player takes it.
const CROWN: f64 = 4.4;
/// What a counter of the player is worth, one that is spent and one that stays, up to this many.
const ENERGY: f64 = 0.25;
const EXPERIENCE: f64 = 0.6;
const COUNTERS: u32 = 12;
/// The most one state of a permanent, or one trigger, counts for: no reading of a card is sure enough for more.
const MOST: f64 = 10.0;

/// What `player` has coming adds to a position's worth for them: turns, a loss, what the triggers that wait do, and what
/// they hold beside permanents.
pub fn worth(seen: &Seen<'_>, player: PlayerId) -> f64 {
    turns(seen.state(), player) + waiting(seen, player) + held(seen, player)
}

/// What the crown, the initiative, emblems and counters are worth to `player` over the next turns.
fn held(seen: &Seen<'_>, player: PlayerId) -> f64 {
    if !follows(Rule::Holds) {
        return 0.0;
    }
    let state = seen.state();
    let mut worth = 0.0;
    if state.monarch() == Some(player) {
        worth += CROWN;
    }
    if state.w15a_initiative() == Some(player) {
        worth += CROWN;
    }
    for id in state.zone(Zone::Command(player)) {
        let emblem = state.object(*id).map(mtg_engine::object::GameObject::card);
        if let Some(emblem) = emblem.filter(|card| card.name == W6B_EMBLEM_NAME)
            && !state.emblem_ends_with_the_turn(*id)
        {
            let rules = emblem.rules.iter();
            worth += rules
                .map(|rule| over_the_turns(rule, 1.0).min(MOST))
                .sum::<f64>();
        }
    }
    let counters = state.players().get(player.index()).into_iter();
    for (kind, number) in counters.flat_map(mtg_engine::player::Player::counters) {
        let each = match kind {
            CounterKind::Other(name) if name == "energy" => ENERGY,
            CounterKind::Other(name) if name == "experience" => EXPERIENCE,
            _ => 0.0,
        };
        worth += each * f64::from(number.min(COUNTERS));
    }
    worth
}

/// How much waits for `player` that outlasts the turn: turns on top, turns of others they will control, and triggers
/// that do something for them. A turn to skip is no such gain, and what it bought may be gone as the turn ends.
pub fn set_up(state: &GameState, player: PlayerId) -> usize {
    let does = |trigger: &&Delayed| {
        trigger.controller() == player && certain(trigger) && brings(trigger.rules()) > LEAST
    };
    let triggers = state.delayed().iter().filter(does);
    let triggers = if follows(Rule::Waits) {
        triggers.count()
    } else {
        0
    };
    on_top(state, player) + led(state, player) + triggers
}

/// What a permanent has become for good that no counter shows: its level, whether it is harnessed, solved or monstrous,
/// and whether `seat` goads it. What others goad is no gain of the seat's, whoever controls it.
pub fn became(state: &GameState, id: ObjectId, seat: PlayerId) -> (u32, [bool; 3], bool) {
    let permanent = state.object(id).and_then(|object| object.permanent());
    let stages = permanent.filter(|_| follows(Rule::Stages));
    let (level, is) = stages.map_or((0, [false; 3]), |permanent| {
        let is = [
            permanent.harnessed(),
            permanent.solved(),
            permanent.monstrous(),
        ];
        (permanent.level(), is)
    });
    let goaded = follows(Rule::Goads) && goaded_by(state, id).contains(&seat);
    (level, is, goaded)
}

/// What the coming turns of `player` add to a position's worth for them.
fn turns(state: &GameState, player: PlayerId) -> f64 {
    let turns = |n: usize| TURN * f64::from(u32::try_from(n).unwrap_or(u32::MAX));
    let led = turns(led(state, player));
    if !follows(Rule::Due) {
        return led;
    }
    let skipped = state
        .rule_effects()
        .iter()
        .filter(|effect| skips(effect, player));
    let lost = if loses(state, player) { SET_LOSS } else { 0.0 };
    turns(on_top(state, player)) + led - turns(skipped.count()) - lost
}

/// How many turns on top wait for `player`.
fn on_top(state: &GameState, player: PlayerId) -> usize {
    let theirs = state
        .extra_turns()
        .iter()
        .filter(|turn| turn.player == player);
    if follows(Rule::Due) {
        theirs.count()
    } else {
        0
    }
}

/// How many turns of others `player` will control: whoever is led that way does nothing for themselves meanwhile. One
/// who gets a turn on top for it loses none.
fn led(state: &GameState, player: PlayerId) -> usize {
    let theirs = state.player_controls().iter().filter(|control| {
        let whole = !control.extra_turn && !control.combat && control.while_resolving.is_none();
        whole && control.by == player && control.player != player && control.turn.is_none()
    });
    if follows(Rule::Reins) {
        theirs.count()
    } else {
        0
    }
}

/// How far the game is off its round since turn `number` of `active` with `seats` players left. A look some turns ahead
/// goes that many turns further, so that it ends with the same seat whether a turn was added, skipped or neither.
pub fn beyond(state: &GameState, (number, active, seats): (u32, PlayerId, usize)) -> u32 {
    if state.turn().number() == number {
        return 0;
    }
    let round = state.turn_order_from(active);
    let place = round.iter().position(|id| *id == state.turn().active());
    let (true, Some(place)) = (
        follows(Rule::Due) && state.teams().is_none() && round.len() == seats,
        place,
    ) else {
        return 0;
    };
    let seats = u32::try_from(seats).unwrap_or(1).max(1);
    let place = u32::try_from(place).unwrap_or(0);
    let turns = state.turn().number().saturating_sub(number);
    (turns + seats - place) % seats
}

/// Whether the rule makes `player` skip one turn.
fn skips(effect: &RuleEffect, player: PlayerId) -> bool {
    effect.duration == Duration::UntilTurnSkipped
        && matches!(&effect.rule, GameRule::Cant { who, action }
            if **action == Prohibited::SkipTurn && who.contains(&Target::Player(player)))
}

/// Whether a trigger that waits, or the end of an extra turn, makes `player` lose the game whatever they do.
fn loses(state: &GameState, player: PlayerId) -> bool {
    let waits = state
        .delayed()
        .iter()
        .any(|trigger| trigger.controller() == player && names_a_loss(trigger.rules().effects()));
    waits
        || state.extra_turns().iter().any(|turn| {
            let end = turn.r6703_end.as_ref();
            end.is_some_and(|end| end.controller == player && names_a_loss(&end.effects))
        })
}

/// Whether the effects make their controller lose the game with nothing to pay for it, at once or by a trigger they set
/// up.
fn names_a_loss(effects: &[Effect]) -> bool {
    effects.iter().any(|effect| match effect {
        Effect::LoseGame { who } => who.is_you() || matches!(who, Ref::ControllerOf(_)),
        Effect::DelayedTrigger { effects, .. } => names_a_loss(effects),
        _ => false,
    })
}

/// Whether `trigger` waits for a step, which comes whatever the players do.
fn certain(trigger: &Delayed) -> bool {
    matches!(
        trigger.rules(),
        Ability::Triggered {
            when: TriggerPattern::StepBegins { .. },
            ..
        }
    )
}

/// What the triggers that wait for a step do for `player`: the cards they bring back to the battlefield under their
/// owner, and what the player's own do beside.
fn waiting(seen: &Seen<'_>, player: PlayerId) -> f64 {
    let state = seen.state();
    if state.delayed().is_empty() || !follows(Rule::Waits) {
        return 0.0;
    }
    let mut worth = 0.0;
    for trigger in state.delayed().iter().filter(|trigger| certain(trigger)) {
        let back = brought_back(state, trigger);
        if back.is_empty() && trigger.controller() == player {
            worth += brings(trigger.rules());
        }
        for card in back {
            let theirs = state
                .object(card)
                .is_some_and(|object| object.owner() == player);
            if theirs && let Some(body) = seen.away(card, player) {
                worth += RETURNS * permanent_value(&body);
            }
        }
    }
    worth
}

/// What a trigger set up for once brings its controller; a loss is counted apart.
fn brings(rule: &Ability) -> f64 {
    if names_a_loss(rule.effects()) {
        0.0
    } else {
        aim::use_worth(rule).clamp(0.0, MOST)
    }
}

/// The cards in exile that `trigger` puts onto the battlefield.
fn brought_back(state: &GameState, trigger: &Delayed) -> BTreeSet<ObjectId> {
    // One name for each way it comes back ("if it enters as a creature").
    let effects = rules::each(trigger.rules().effects());
    let names: BTreeSet<_> = effects
        .into_iter()
        .filter_map(onto_the_battlefield)
        .collect();
    let bound = names
        .iter()
        .filter_map(|name| trigger.bindings().get(*name));
    let mut cards = BTreeSet::new();
    for target in bound.flatten() {
        if let Target::Object(card) = target
            && state.object(card.id).is_some_and(|object| {
                object.zone() == Zone::Exile && object.counter() == card.counter
            })
        {
            cards.insert(card.id);
        }
    }
    cards
}

/// The name of the cards that `effect` puts onto the battlefield under their owners, as what they are.
fn onto_the_battlefield(effect: &Effect) -> Option<&String> {
    match effect {
        Effect::Move {
            what: Ref::Bound(name),
            to: Destination::Battlefield { under: None, .. },
            ..
        } => Some(name),
        Effect::Move {
            what: Ref::Bound(name),
            to:
                Destination::R6502BattlefieldAs {
                    becomes,
                    under: None,
                    face_down: false,
                    ..
                },
            ..
        } if becomes.is_empty() => Some(name),
        _ => None,
    }
}

/// A state of a permanent that an ability of its own waits for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum State<'a> {
    /// It has reached a level.
    Level(u32),
    /// It has this many counters of a kind.
    Counters(&'a CounterKind, u32),
    /// It is harnessed, solved or monstrous.
    Is(&'a Pred),
}

impl<'a> State<'a> {
    /// The state `rule` waits for, if it does.
    fn of(rule: &'a Ability) -> Option<Self> {
        let condition = match rule {
            Ability::Activated { condition, .. }
            | Ability::Static { condition, .. }
            | Ability::Rule { condition, .. }
            | Ability::Replacement { condition, .. }
            | Ability::CostModifier { condition, .. } => condition,
            Ability::Triggered { intervening_if, .. } => intervening_if,
            _ => return None,
        };
        Self::asked(condition.as_ref()?)
    }

    /// The state `condition` asks for, among other things perhaps.
    fn asked(condition: &'a Condition) -> Option<Self> {
        match condition {
            Condition::All(parts) => parts.iter().find_map(Self::asked),
            Condition::Level {
                of: Ref::This,
                op: Cmp::Ge,
                level,
            } => Some(State::Level(*level)),
            Condition::Compare {
                left:
                    Amount::Counters {
                        on: Ref::This,
                        counter: counter @ (CounterKind::Charge | CounterKind::Other(_)),
                    },
                op: Cmp::Ge,
                right: Amount::Fixed(least),
            } => u32::try_from(*least)
                .ok()
                .filter(|least| *least > 0)
                .map(|least| State::Counters(counter, least)),
            Condition::Matches {
                subject: Ref::This,
                selector,
            } => match selector.0.as_slice() {
                [is @ (Pred::Harnessed | Pred::Solved | Pred::Monstrous)] => Some(State::Is(is)),
                _ => None,
            },
            _ => None,
        }
    }

    /// The part of the way to it `permanent` has gone: 1 once it is there.
    fn share(self, permanent: &PermanentState) -> f64 {
        let is = |there: bool| if there { 1.0 } else { 0.0 };
        match self {
            // A Class starts at the first level.
            State::Level(level) => {
                let climbed = permanent.level().min(level).saturating_sub(1);
                f64::from(climbed) / f64::from(level.saturating_sub(1).max(1))
            }
            State::Counters(kind, least) => {
                f64::from(permanent.counters_of(kind).min(least)) / f64::from(least)
            }
            State::Is(Pred::Harnessed) => is(permanent.harnessed()),
            State::Is(Pred::Solved) => is(permanent.solved()),
            State::Is(_) => is(permanent.monstrous()),
        }
    }
}

/// What the abilities of `body` that wait for a state of its own are worth to its controller, in parts as the state comes.
pub fn abilities(seen: &Seen<'_>, body: &Body) -> f64 {
    let Some(permanent) = seen.state().object(body.id).and_then(|o| o.permanent()) else {
        return 0.0;
    };
    let Some(card) = seen.card(body.id) else {
        return 0.0;
    };
    // What each state is worth, with the part of the way to it: several abilities may wait for one.
    let mut states: Vec<(State<'_>, f64, f64)> = Vec::new();
    for rule in &card.rules {
        let Some(state) = State::of(rule) else {
            continue;
        };
        let share = state.share(permanent);
        if share <= 0.0 {
            continue;
        }
        let worth = over_the_turns(rule, share);
        let standing = matches!(rule.as_ref(), Ability::Static { .. });
        match states.iter_mut().find(|(other, ..)| *other == state) {
            // A type and a keyword from one state on are one thing it becomes.
            Some((_, _, sum)) if standing => *sum = sum.max(worth),
            Some((_, _, sum)) => *sum += worth,
            None => states.push((state, share, worth)),
        }
    }
    let states = states.into_iter();
    states
        .map(|(_, share, worth)| share * worth.min(MOST))
        .sum()
}

/// What `rule` brings over the next turns once it works; `share` tells whether it does.
fn over_the_turns(rule: &Ability, share: f64) -> f64 {
    let once = || aim::use_worth(rule).max(LEAST);
    match rule {
        Ability::Triggered {
            when: TriggerPattern::BecomesLevel { .. },
            ..
        } => 0.0,
        Ability::Triggered {
            when: TriggerPattern::StepBegins { .. },
            ..
        } => EACH_TURN * once(),
        Ability::Triggered { .. } | Ability::Activated { .. } => NOW_AND_THEN * once(),
        // What the counters have made of the permanent shows on the table.
        Ability::Static { .. }
            if share >= 1.0 && matches!(State::of(rule), Some(State::Counters(..))) =>
        {
            0.0
        }
        _ => STANDING,
    }
}

/// Whether `play` stations a permanent before the attack: the creature it taps attacks first.
pub fn stations_early(seen: &Seen<'_>, play: &PriorityAction) -> bool {
    let PriorityAction::Activate(ability) = play else {
        return false;
    };
    let station = || {
        let card = seen.card(ability.object)?;
        let AbilitySource::PrintedKeyword(at) = ability.source else {
            return None;
        };
        card.rules
            .get(at)
            .map(|rule| matches!(rule.as_ref(), Ability::Keyword(Keyword::Station)))
    };
    follows(Rule::Stages) && seen.turn().step() == Step::Main1 && station() == Some(true)
}

#[cfg(test)]
mod tests {
    //! Goal: what a player holds beside permanents counts for them, in the order a player would rank it.
    #![allow(clippy::unwrap_used)]

    use mtg_engine::decision::{Answer, PayChoice};
    use rstest::rstest;

    use super::*;
    use crate::brain::eval::evaluate;
    use crate::brain::knobs::{Knobs, with_knobs};
    use crate::corpus::card;
    use crate::driver::Driver;
    use crate::{Scenario, ready};

    /// The worth of the abilities of the card called `name` over the turns to come.
    fn standing(name: &str) -> f64 {
        let card = card(name).unwrap();
        card.rules
            .iter()
            .map(|rule| over_the_turns(rule, 1.0))
            .sum()
    }

    #[rstest]
    #[case::a_card_each_turn("Phyrexian Arena", 1.5, 10.0)]
    #[case::a_creature_without_a_word("Grizzly Bears", 0.0, 0.0)]
    fn an_ability_counts_for_the_turns_to_come(
        #[case] name: &str,
        #[case] least: f64,
        #[case] most: f64,
    ) {
        let worth = with_knobs(Knobs::TUNED, || standing(name));
        assert!((least..=most).contains(&worth), "{name}: {worth}");
    }

    /// The crown is worth more than the land given up for it, and nothing without the rule.
    #[test]
    fn the_crown_is_worth_a_land() {
        let throne = card("Throne of the High City").unwrap();
        let mountains = (0..5).map(|_| card("Mountain").unwrap());
        let table = Scenario::new(2)
            .at(5, 0, Step::Main1)
            .battlefield(0, mountains.chain([throne]).map(ready));
        let mut driver = Driver::from_scenario(table).unwrap();
        let seat = PlayerId::from_index(0);
        let value = |driver: &Driver, without: f64| {
            let knobs = Knobs {
                without,
                ..Knobs::TUNED
            };
            with_knobs(knobs, || evaluate(&Seen::new(driver.state(), seat)))
        };
        let before = [0.0, 111.0].map(|without| value(&driver, without));
        driver.begin_activation("Throne of the High City").unwrap();
        driver.answer(Answer::PayMana(PayChoice::Auto)).unwrap();
        while driver.state().monarch().is_none() {
            driver.pass().unwrap();
        }
        assert!(value(&driver, 0.0) > before[0]);
        assert!(value(&driver, 111.0) < before[1]);
    }

    /// A creature that another player goads has become nothing the seat wants, one it goads itself has.
    #[test]
    fn only_the_seat_that_goads_gains_by_it() {
        let mountains = (0..4).map(|_| card("Mountain").unwrap());
        let table = Scenario::new(3)
            .at(6, 1, Step::Main1)
            .hand(1, [card("Disrupt Decorum").unwrap()])
            .battlefield(0, [ready(card("Serra Angel").unwrap())])
            .battlefield(1, mountains.map(ready));
        let mut driver = Driver::from_scenario(table).unwrap();
        let angel = driver.id_of("Serra Angel").unwrap();
        driver.cast("Disrupt Decorum").unwrap();
        while !driver.state().stack().is_empty() {
            driver.pass().unwrap();
        }
        let goaded = |seat| {
            let seat = PlayerId::from_index(seat);
            with_knobs(Knobs::TUNED, || became(driver.state(), angel, seat).2)
        };
        assert_eq!([0, 1, 2].map(goaded), [false, true, false]);
    }

    #[test]
    fn a_table_with_nothing_to_come_is_worth_nothing() {
        let engine = Scenario::new(2)
            .battlefield(0, [ready(card("Serra Angel").unwrap())])
            .build()
            .unwrap();
        let seen = Seen::new(engine.state(), PlayerId::from_index(0));
        for player in seen.alive() {
            let worth = with_knobs(Knobs::TUNED, || worth(&seen, player));
            assert!(worth.abs() < f64::EPSILON, "{worth}");
        }
    }
}
