//! Triggered mana abilities (CR 605.1b): the mana of "Whenever you tap a land for mana, add one mana of any type that
//! land produced" and "Whenever enchanted land is tapped for mana, its controller adds an additional {G}".
//!
//! Such an ability never uses the stack (CR 605.4a) and `triggers/detect.rs` skips it. Its mana joins the mana of the tap
//! that triggers it: each option of a land that taps for mana lists it in `made`, so the payment planner and the
//! activation agree on what a tap makes. A trigger that lets the player pick (any color) gives the option one variant
//! for each pick, numbered `STRIDE` apart so every variant is a source of its own.

use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::effect::Produce;
use mtg_cards::mana_trigger::mp3_mana_trigger as mana_trigger;
use mtg_cards::refs::{Ref, ZoneKind};
use mtg_core::ids::PlayerId;
use mtg_core::mana::ManaType;

use crate::abilities::Cause;
use crate::ability_reader::each_ability_of;
use crate::characteristics::controller_of_object;
use crate::choose::Target;
use crate::mana::ManaOption;
use crate::mana_ability::split;
use crate::mana_kinds::{COLORS, combinations, mana_of};
use crate::mana_tally::Traced;
use crate::object::{Chosen, GameObject, ObjectRef, PermanentState};
use crate::resolve::Scope;
use crate::state::GameState;
use crate::triggers::Watchers;
use crate::zones::Zone;

/// The distance between the source numbers of the variants a trigger's pick makes of one option: variant `n` of the
/// option numbered `a` is `a + n * STRIDE`.
pub(crate) const STRIDE: usize = 1 << 14;

/// A triggered mana ability on the battlefield.
struct Trigger {
    /// Its source.
    source: ObjectRef,
    /// Its controller.
    controller: PlayerId,
    /// The ability.
    body: Arc<Ability>,
}

/// The triggered mana abilities of the permanents in play, in the order of the battlefield, then those of the emblems
/// in the command zones (a Delves modifier), seat by seat.
fn triggers(state: &GameState) -> Vec<Trigger> {
    let mut found = Vec::new();
    let mut hears = |object: &GameObject, home: ZoneKind, body: &Arc<Ability>| {
        let works = matches!(&**body, Ability::Triggered { from, .. } if *from == home);
        if works && mana_trigger(body).is_some() {
            found.push(Trigger {
                source: object.reference(),
                controller: controller_of_object(state, object),
                body: Arc::clone(body),
            });
        }
    };
    // A pass of the layers that asks reads the permanents as far as it has come, which is not kept.
    let so_far;
    let watching = if crate::layers::settled() {
        state.watching_permanents()
    } else {
        so_far = Watchers::permanents(state);
        &so_far
    };
    for (id, abilities) in watching.iter() {
        if let Some(object) = state.object(id) {
            for (_, body) in abilities {
                hears(object, ZoneKind::Battlefield, body);
            }
        }
    }
    for player in state.players() {
        let command = state.zone(Zone::Command(player.id())).iter();
        for emblem in command
            .filter_map(|id| state.object(*id))
            .filter(|object| object.kind() == crate::object::ObjectKind::Emblem)
        {
            each_ability_of(state, emblem, |_, body| {
                hears(emblem, ZoneKind::Command, body);
            });
        }
    }
    // "Until end of turn, whenever a player taps an Island for mana" waits as a delayed trigger (CR 605.1b, 603.7).
    found.extend(
        state
            .delayed()
            .iter()
            .filter(|waiting| mp3_delayed_mana(waiting) && !waiting.lapsed(state))
            .map(|waiting| Trigger {
                source: waiting.source(),
                controller: waiting.controller(),
                body: Arc::clone(&waiting.rules),
            }),
    );
    found
}

/// Whether the delayed trigger `waiting` is a triggered mana ability, which adds its mana with the tap and never goes on
/// the stack; one that triggers once is not, for its use would have to be kept.
pub(crate) fn mp3_delayed_mana(waiting: &crate::triggers::Delayed) -> bool {
    !waiting.once && mana_trigger(&waiting.rules).is_some()
}

/// What the triggered mana abilities do besides adding mana as `player` taps the permanent `land` for `made`: "and this
/// enchantment deals 1 damage to the player".
pub(crate) fn mp3_more(
    state: &GameState,
    player: PlayerId,
    land: ObjectRef,
    made: &[ManaType],
) -> Result<Vec<crate::Event>, crate::resolve::ResolveError> {
    let mut events = Vec::new();
    for trigger in &triggers(state) {
        let Some(shape) = mana_trigger(&trigger.body).filter(|shape| !shape.then.is_empty()) else {
            continue;
        };
        if fires(state, trigger, player, land, made) {
            let cause = Cause {
                subjects: vec![Target::Object(land), Target::Player(player)],
                ..Cause::default()
            };
            let by = (trigger.controller, trigger.source);
            events.extend(crate::resolve::mp3_run_triggered(
                state, by, &cause, shape.then,
            )?);
        }
    }
    Ok(events)
}

/// Each way `trigger` adds its mana for a tap that makes `option`: one way for a fixed mana, one for each color of
/// "any color". A mana of a color the source never chose is none (a way of no mana).
fn ways(
    state: &GameState,
    trigger: &Trigger,
    mana: &Produce,
    made: &[ManaType],
    land: ObjectRef,
) -> Vec<Vec<ManaType>> {
    match mana {
        Produce::Instead {
            base,
            when,
            instead,
        } => {
            // "If that Island is snow, ... instead" reads the tapped permanent as the object the event is about.
            let cause = Cause {
                subjects: vec![Target::Object(land)],
                ..Cause::default()
            };
            let scope = Scope::triggered(state, trigger.controller, trigger.source, &cause);
            let chosen = if scope.holds(when).unwrap_or(false) {
                instead
            } else {
                base
            };
            ways(state, trigger, chosen, made, land)
        }
        Produce::Fixed(list) => vec![list.clone()],
        // A land that made several types gives the choice of one of them, as the rulings of Mirari's Wake say.
        Produce::OfTapped => ManaType::ALL
            .into_iter()
            .filter(|kind| made.contains(kind))
            .map(|kind| vec![kind])
            .collect(),
        Produce::AnyCombination { count, among } => count
            .fixed()
            .map_or_else(|| vec![Vec::new()], |count| combinations(among, count)),
        Produce::AnyColor(count) => COLORS
            .iter()
            .map(|color| vec![*color; count.fixed().unwrap_or(0) as usize])
            .collect(),
        Produce::ChosenColor(count) => {
            let chosen = state
                .object(trigger.source.id)
                .and_then(GameObject::permanent)
                .and_then(PermanentState::chosen);
            match chosen {
                Some(Chosen::Color(color)) => vec![vec![mana_of(*color); *count as usize]],
                _ => vec![Vec::new()],
            }
        }
        _ => vec![Vec::new()],
    }
}

/// Whether `made` holds mana of the color the permanent `source` chose as it entered; false when it chose none.
pub(crate) fn makes_chosen(state: &GameState, source: ObjectRef, made: &[ManaType]) -> bool {
    let chosen = state
        .object(source.id)
        .filter(|object| object.counter() == source.counter)
        .and_then(GameObject::permanent)
        .and_then(PermanentState::chosen);
    matches!(chosen, Some(Chosen::Color(color)) if made.contains(&mana_of(*color)))
}

/// Whether `trigger` fires as `player` taps the permanent `land` for mana that makes `made`.
fn fires(
    state: &GameState,
    trigger: &Trigger,
    player: PlayerId,
    land: ObjectRef,
    made: &[ManaType],
) -> bool {
    let Some(shape) = mana_trigger(&trigger.body) else {
        return false;
    };
    let scope = Scope::announcing(state, trigger.controller, trigger.source);
    scope
        .players(shape.by)
        .is_ok_and(|players| players.contains(&player))
        && shape.produced.is_none_or(|kind| made.contains(&kind))
        && (!shape.chosen_color || makes_chosen(state, trigger.source, made))
        && scope.selects(shape.what, land).unwrap_or(false)
        && shape
            .condition
            .is_none_or(|condition| scope.holds(condition).unwrap_or(false))
}

/// The life `then`, what `trigger` does beside adding mana, takes from the `player` who taps.
fn dealt_to(trigger: &Trigger, player: PlayerId, then: &[mtg_cards::effect::Effect]) -> u32 {
    let own = trigger.controller == player;
    let named = [Ref::TriggeringPlayer, Ref::You];
    crate::ce8_dealt::taken_from(then, if own { &named } else { &named[..1] })
}

/// `option` with `added` mana joined to what it makes.
fn with(mut option: ManaOption, added: &[ManaType]) -> ManaOption {
    let mut made = option.made();
    made.extend_from_slice(added);
    if let Some((produces, count, also)) = split(&made) {
        option.produces = produces;
        option.count = count;
        option.also = also;
    }
    option
}

/// `option` with `added` mana that may be spent only on `only` made by the same tap, on anything with nothing listed; no
/// mana leaves it as it is.
fn restricted(
    mut option: ManaOption,
    added: Vec<ManaType>,
    only: &[mtg_cards::spend::SpendOn],
) -> ManaOption {
    if !added.is_empty() {
        option
            .r120_restricted
            .push(crate::mana::R120RestrictedMana {
                mana: added,
                only: only.to_vec(),
            });
    }
    option
}

/// The options one option becomes once the triggered mana abilities of the permanents in play add their mana to its tap.
fn expand(
    state: &GameState,
    player: PlayerId,
    triggers: &[Trigger],
    traced: Traced,
) -> Vec<Traced> {
    let land = state
        .object(traced.option.source.object)
        .map(GameObject::reference);
    // Only a tap for mana triggers them: an ability that does not tap its source is no tap for mana.
    let Some(land) = land.filter(|_| !traced.option.tapless) else {
        return vec![traced];
    };
    // "Whenever you tap a permanent for {C}" reads the mana of the tap itself, before any trigger adds to it.
    let made = traced.option.made();
    // Each option with its number among the variants the picks of the triggers make.
    let mut found = vec![(traced, 0)];
    for trigger in triggers
        .iter()
        .filter(|t| fires(state, t, player, land, &made))
    {
        let Some(shape) = mana_trigger(&trigger.body) else {
            continue;
        };
        found = found
            .into_iter()
            .flat_map(|(mut traced, number)| {
                traced.option.extra |= !shape.then.is_empty();
                traced.option.ce8_dealt = traced
                    .option
                    .ce8_dealt
                    .saturating_add(dealt_to(trigger, player, shape.then));
                let mut all = ways(state, trigger, shape.mana, &made, land);
                // A player who may add the mana may also add none of it.
                if shape.optional {
                    all.insert(0, Vec::new());
                }
                let width = all.len();
                all.into_iter()
                    .enumerate()
                    .map(|(pick, mana)| {
                        let mut next = traced.clone();
                        // The restriction of the tap's own mana does not go with the mana added (CR 106.6).
                        if shape.only.is_empty() && next.option.only.is_empty() {
                            next.option = with(next.option, &mana);
                            // An emblem is no source a card reads; its mana stays the tapped permanent's.
                            if state
                                .object(trigger.source.id)
                                .is_some_and(|from| from.zone() == crate::zones::Zone::Battlefield)
                            {
                                let from = mana.iter().map(|mana| (trigger.source.id, *mana));
                                next.option.cl20_from.extend(from);
                            }
                            next.adds(trigger.source.id, mana);
                        } else {
                            next.option = restricted(next.option, mana, shape.only);
                        }
                        (next, number * width + pick)
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
    }
    found
        .into_iter()
        .map(|(mut traced, number)| {
            traced.option.source.ability += number * STRIDE;
            traced
        })
        .collect()
}

/// `options`, the mana abilities `player` could use, with the mana of the triggered mana abilities their taps trigger.
pub(crate) fn fold(
    state: &GameState,
    player: PlayerId,
    options: Vec<ManaOption>,
) -> Vec<ManaOption> {
    let triggers = triggers(state);
    if triggers.is_empty() {
        return options;
    }
    options
        .into_iter()
        .flat_map(|option| expand(state, player, &triggers, Traced::new(option)))
        .map(|one| one.option)
        .collect()
}

/// The triggered mana abilities in force, gathered once for several reads of one state.
pub(crate) struct Bonuses(Vec<Trigger>);

impl Bonuses {
    /// Those in force in `state`.
    pub(crate) fn of(state: &GameState) -> Self {
        Bonuses(triggers(state))
    }

    /// [`fold`] with each trigger noted on the option it added mana to.
    pub(crate) fn fold_traced(
        &self,
        state: &GameState,
        player: PlayerId,
        options: Vec<Traced>,
    ) -> Vec<Traced> {
        if self.0.is_empty() {
            return options;
        }
        options
            .into_iter()
            .flat_map(|option| expand(state, player, &self.0, option))
            .collect()
    }
}

#[cfg(test)]
mod tests;
