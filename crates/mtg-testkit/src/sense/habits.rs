//! What a seat leaves undone turn after turn, read as it passes its second main phase, and what it wears itself down
//! with: mana spent before the main phase, life paid when little is left.

use std::collections::{BTreeMap, BTreeSet};

use mtg_cards::ability::Ability;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::abilities::{AbilityRef, AbilitySource};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction, PriorityOptions};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine};

use super::Slip;
use super::read::{is_equipment, name};
use crate::brain::eval::creature_value;
use crate::brain::needs;
use crate::brain::seen::{Body, Seen};
use crate::brain::threat::{fast_interaction, traits};

/// The seat's turns in a row a chance must have stood open to be left undone.
const LEFT: u32 = 2;
/// The seat's turns an ability must have been open, never used, to be forgotten.
const FORGOTTEN: u32 = 6;
/// The life at which a seat has little left to pay with, unless it leads.
const SHORT_LIFE: i32 = 10;

/// A chance that stood open as a seat's turn ended.
struct Chance {
    seat: PlayerId,
    slip: Slip,
    what: String,
    /// The seat's turns in a row, and the last of them.
    turns: u32,
    last: u32,
}

/// The habits of every seat of a game.
#[derive(Default)]
pub(super) struct Habits {
    chances: Vec<Chance>,
    /// The seat's turns whose end was read, and the turn the last was.
    ended: BTreeMap<PlayerId, (u32, u32)>,
    /// The turn whose first main phase was read last.
    begun: u32,
    /// The abilities each seat has used, and on how many of its turns each other one was open.
    used: BTreeSet<(PlayerId, String)>,
    open: BTreeMap<(PlayerId, String), u32>,
}

/// The rule of `ability` when it is printed on its card.
fn rule<'a>(seen: &Seen<'a>, ability: AbilityRef) -> Option<&'a Ability> {
    let card = seen.card(ability.object)?;
    (ability.source == AbilitySource::Printed)
        .then(|| card.rules.get(ability.ability))
        .flatten()
        .map(AsRef::as_ref)
}

/// What a rule costs, in the words of its items.
fn cost_text(rule: &Ability) -> String {
    match rule {
        Ability::Activated { cost, .. } => format!("{cost:?}"),
        Ability::Loyalty { cost, .. } => format!("{cost:?}"),
        _ => String::new(),
    }
}

/// The key of an ability: its card and place.
fn key(engine: &Engine, ability: AbilityRef) -> String {
    format!("{} {}", name(engine, ability.object), ability.ability)
}

impl Habits {
    /// The slips `answer` completes.
    pub(super) fn read(
        &mut self,
        engine: &Engine,
        decision: &Decision,
        answer: &Answer,
    ) -> Vec<(Slip, String)> {
        let (DecisionKind::Priority(options), Answer::Priority(play)) = (&decision.kind, answer)
        else {
            return Vec::new();
        };
        let seat = decision.player;
        let seen = Seen::new(engine.state(), seat);
        let turn = seen.turn().number();
        let mut slips = Vec::new();
        if let PriorityAction::Activate(ability) = play {
            self.used.insert((seat, key(engine, *ability)));
            slips.extend(short_life(engine, &seen, *ability));
        }
        if !seen.is_active(seat) || !seen.stack().is_empty() || engine.announcing() {
            return slips;
        }
        if seen.turn().step() == Step::Main1 && self.begun != turn {
            self.begun = turn;
            slips.extend(spent_early(engine, &seen));
        }
        let over = seen.turn().step() == Step::Main2 && *play == PriorityAction::Pass;
        let held = self.ended.get(&seat).copied().unwrap_or_default();
        if over && held.1 != turn {
            self.ended.insert(seat, (held.0 + 1, turn));
            let open = chances(engine, &seen, options);
            slips.extend(self.left_undone(seat, held.0 + 1, open));
            slips.extend(self.forgotten(engine, &seen, options));
        }
        slips
    }

    /// The chances of `open` that stood open the turns before as well.
    fn left_undone(
        &mut self,
        seat: PlayerId,
        now: u32,
        open: Vec<(Slip, String)>,
    ) -> Vec<(Slip, String)> {
        let mut slips = Vec::new();
        for (slip, what) in open {
            let at = self
                .chances
                .iter()
                .position(|held| held.seat == seat && held.slip == slip && held.what == what)
                .unwrap_or_else(|| {
                    self.chances.push(Chance {
                        seat,
                        slip,
                        what: what.clone(),
                        turns: 0,
                        last: 0,
                    });
                    self.chances.len() - 1
                });
            let held = &mut self.chances[at];
            if held.last == now {
                continue;
            }
            held.turns = if held.last + 1 == now {
                held.turns + 1
            } else {
                1
            };
            held.last = now;
            if held.turns >= LEFT || slip == Slip::WalkerIdle {
                slips.push((slip, format!("{what} for {} turns", held.turns)));
            }
        }
        slips
    }

    /// The abilities open on the seat's [`FORGOTTEN`]th turn that it has never used, named once.
    fn forgotten(
        &mut self,
        engine: &Engine,
        seen: &Seen<'_>,
        options: &PriorityOptions,
    ) -> Vec<(Slip, String)> {
        let seat = seen.seat();
        let mut slips = Vec::new();
        let mut keys = BTreeSet::new();
        for ability in &options.abilities {
            let plain = rule(seen, *ability).is_some_and(|rule| {
                matches!(rule, Ability::Activated { .. })
                    && !rule.is_mana_ability()
                    && !fetches(rule)
            });
            if plain && seen.zone(ability.object) == Some(Zone::Battlefield) {
                keys.insert(key(engine, *ability));
            }
        }
        for what in keys {
            let entry = (seat, what);
            if self.used.contains(&entry) {
                continue;
            }
            let turns = self.open.entry(entry.clone()).or_default();
            *turns += 1;
            if *turns == FORGOTTEN {
                slips.push((Slip::AbilityForgotten, entry.1));
            }
        }
        slips
    }
}

/// Whether `rule` gives up its own permanent to search for a card.
fn fetches(rule: &Ability) -> bool {
    cost_text(rule).contains("SacrificeSelf")
        && format!("{:?}", rule.effects()).contains("Search {")
}

/// What stands open to the seat as it passes its second main phase.
fn chances(engine: &Engine, seen: &Seen<'_>, options: &PriorityOptions) -> Vec<(Slip, String)> {
    let mut open = Vec::new();
    let bodies = seen.bodies();
    let holds = !fast_interaction(seen, None).is_empty();
    for id in &options.castable {
        let Some(card) = seen.card(*id) else { continue };
        let read = traits(card);
        if seen.is_commander(*id) {
            open.push((Slip::CommanderHeld, name(engine, *id)));
            continue;
        }
        let reacts =
            read.counter || read.removal || read.wipe || read.fog || read.trick || read.burn;
        if !read.permanent && !reacts && read.finds {
            open.push((Slip::CardsHeld, name(engine, *id)));
        }
        let idle = read.permanent && !read.fast && !read.wipe && !holds;
        if idle && !needs::waits(seen, *id) {
            open.push((Slip::PermanentHeld, name(engine, *id)));
        }
    }
    for ability in &options.abilities {
        let on_table = seen.zone(ability.object) == Some(Zone::Battlefield);
        if on_table && is_equipment(engine, ability.object) {
            if idle_equipment(engine, &bodies, seen, ability.object) {
                open.push((Slip::EquipmentIdle, name(engine, ability.object)));
            }
            continue;
        }
        let Some(rule) = rule(seen, *ability) else {
            continue;
        };
        // Past the lands a hand needs the search is worth little.
        if on_table && fetches(rule) && own_lands(seen, &bodies) < 8 {
            open.push((Slip::FetchIdle, name(engine, ability.object)));
        }
        if let Ability::Loyalty { .. } = rule
            && !cost_text(rule).contains('-')
            && !cost_text(rule).contains("Minus")
        {
            open.push((Slip::WalkerIdle, name(engine, ability.object)));
        }
    }
    open
}

/// The lands the seat has in play.
fn own_lands(seen: &Seen<'_>, bodies: &[Body]) -> usize {
    let own = |body: &&Body| body.controller == seen.seat() && body.is_land();
    bodies.iter().filter(own).count()
}

/// Whether the Equipment `id` lies unattached, or on a creature far worse than the seat's best.
fn idle_equipment(engine: &Engine, bodies: &[Body], seen: &Seen<'_>, id: ObjectId) -> bool {
    let best = bodies
        .iter()
        .filter(|body| body.controller == seen.seat() && body.is_creature())
        .map(creature_value)
        .fold(f64::MIN, f64::max);
    if best < 0.0 {
        return false;
    }
    let host = engine
        .state()
        .object(id)
        .and_then(|found| found.permanent()?.attached_to())
        .and_then(|host| bodies.iter().find(|body| body.id == host.id));
    host.is_none_or(|host| host.controller != seen.seat() || creature_value(host) + 8.0 < best)
}

/// Lands of the seat already tapped as its first main phase begins, with a permanent in hand they would have cast.
fn spent_early(engine: &Engine, seen: &Seen<'_>) -> Option<(Slip, String)> {
    let bodies = seen.bodies();
    let lands = |tapped: bool| {
        bodies
            .iter()
            .filter(|b| b.controller == seen.seat() && b.is_land() && (tapped || !b.tapped))
            .count()
    };
    let (all, left) = (lands(true), lands(false));
    if all < left + 2 {
        return None;
    }
    let missed = seen.own_hand().iter().find(|id| {
        let cost = seen.mana_value(**id) as usize;
        cost > left && cost <= all && seen.card(**id).is_some_and(|card| traits(card).permanent)
    })?;
    let note = format!("{} with {left} of {all} lands left", name(engine, *missed));
    Some((Slip::ManaSpentEarly, note))
}

/// An ability that costs life, used when the seat has little and less than an opponent.
fn short_life(engine: &Engine, seen: &Seen<'_>, ability: AbilityRef) -> Option<(Slip, String)> {
    let life = seen.life(seen.seat());
    let behind = seen.opponents().into_iter().any(|p| seen.life(p) > life);
    let rule = rule(seen, ability)?;
    let pays = cost_text(rule).contains("PayLife") && !rule.is_mana_ability();
    (pays && behind && life <= SHORT_LIFE).then(|| {
        let note = format!("{} at {life} life", name(engine, ability.object));
        (Slip::SpendsShortLife, note)
    })
}
