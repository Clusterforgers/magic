//! Draw answers: whether all a player could answer with is an ability that brings them cards and waits without loss, or
//! an ability that would change nothing.
//!
//! What draws, scries, takes a card from the top of the library or fetches a land into the hand or tapped onto the
//! battlefield gives the same later: such an ability of a permanent waits, until right before its player's next turn
//! ([`can_prepare`]). A card that is cycled does not: nobody else may learn that it is held, so no later stop could be kept for it. A land that comes tapped answers nothing now; where a permanent of the player reads lands, it may.
//!
//! A Clue or a Mind Stone draws the same card before and after another seat's spell, so the server need not stop its
//! controller for it. The question stays wherever waiting loses something: [`only_waits`] plays the top object of
//! the stack out on a copy of the state (the engine's own resolution, as the stack forecast does) and says no when one of
//! the abilities is gone or cannot be used after it (its source destroyed, exiled, tapped or taken, its mana gone, its
//! activation forbidden, its controller out of the game) and when the public state does not decide what the object does,
//! unless its rules handle its controller's own cards and life alone (`own_affairs.rs`: another player's scry, draw or
//! search). It never reads a hidden card. An attack of another seat is judged alike: the damage of the attackers as they stand is
//! played out, and the seat is asked when it would lose the draw or the game to it.
//!
//! An ability that matters in combat alone waits like a draw while another seat's object is on the stack in a main phase,
//! an upkeep, a draw step or an end step (`combat_answers.rs`).
//!
//! An ability by which a land stores mana on itself (Crucible of the Spirit Dragon: a counter that another ability of the
//! land takes off for mana) waits the same way ([`stores`]): what it stores is spent in its player's own turn.
//!
//! An ability that puts counters on, destroys or changes each of a set of objects ("each green creature that entered this turn")
//! does nothing while no object is in the set, whatever happens next: used now it would resolve first and find none. It
//! never keeps the question. Nor does one that does something only if a number of the table is reached that is not now (a
//! hideaway land whose damage was not dealt) ([`does_nothing`]).

use mtg_cards::ability::{Ability, Activators, Timing};
use mtg_cards::cost::CostItem;
use mtg_cards::effect::{Destination, Effect};
use mtg_cards::modify::Modification;
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::value::{Amount, Condition, CounterKind};
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;

use crate::abilities::AbilityRef;
use crate::ability_reader;
use crate::characteristics::{characteristics, controller_of_object};
use crate::combat_answers;
use crate::decision::PriorityOptions;
use crate::forecast;
use crate::own_affairs;
use crate::priority::abilities_now;
use crate::resolve::Scope;
use crate::stack_forecast;
use crate::state::GameState;
use crate::zones::Zone;

/// Whether everything `player` can do now does nothing, brings them cards, stores mana on a land or matters in combat alone, with abilities of their
/// own permanents, those that do something all still there to use once the object on top of the stack has resolved or, with
/// none, once the damage of the declared attackers has been dealt.
pub fn only_waits(state: &GameState, player: PlayerId, options: &PriorityOptions) -> bool {
    if !only_abilities(options) {
        return false;
    }
    let all: Vec<AbilityRef> = answers(state, options).collect();
    // A seat that can act in a way not told here is asked.
    if all.is_empty() {
        return false;
    }
    let useful: Vec<AbilityRef> = all
        .into_iter()
        .filter(|ability| !does_nothing(state, player, *ability))
        .collect();
    if useful.is_empty() {
        return true;
    }
    let later = |ability: &&AbilityRef| {
        !draws(state, player, **ability) && !stores(state, player, **ability)
    };
    let fights: Vec<AbilityRef> = useful.iter().filter(later).copied().collect();
    if combat_answers::only_for_combat(state, player, &fights).len() != fights.len() {
        return false;
    }
    let after = if state.stack().is_empty() {
        forecast::after_combat(state)
    } else {
        stack_forecast::after_top(state)
    };
    let Some(after) = after else {
        // A scry or a search has no outcome to read, and takes nothing from anybody else.
        return own_affairs::top_is_own_affair(state, player);
    };
    let (later, _) = abilities_now(&after, player);
    after.is_alive(player) && useful.iter().all(|ability| later.contains(ability))
}

/// Whether `player` can draw a card now with an ability of a permanent they control.
pub fn can_draw(state: &GameState, player: PlayerId, options: &PriorityOptions) -> bool {
    answers(state, options).any(|ability| draws(state, player, ability))
}

/// Whether an ability of a permanent of `player` could now fetch a land, look at the library or store mana on a land for
/// them: what is worth most right before their own turn, since the land and the source then untap. Everybody sees that it
/// is so.
pub fn can_prepare(state: &GameState, player: PlayerId, options: &PriorityOptions) -> bool {
    answers(state, options).any(|ability| {
        if stores(state, player, ability) {
            return true;
        }
        draws(state, player, ability)
            && ability_reader::ability(state, ability).is_some_and(|rules| {
                matches!(&*rules, Ability::Activated { effects, .. }
                    if effects.iter().any(|effect| !matches!(effect, Effect::Draw { .. })))
            })
    })
}

/// Whether the player can do something now and nothing of it but use abilities.
fn only_abilities(options: &PriorityOptions) -> bool {
    options.can_act
        && options.playable_lands.is_empty()
        && options.castable.is_empty()
        && options.suspendable.is_empty()
        && options.foretellable.is_empty()
        && options.plottable.is_empty()
        && options.r120_discardable.is_empty()
        && options.turnable.is_empty()
        && options.unlockable.is_empty()
        && options.endable.is_empty()
        && options.r114_payable.is_empty()
        && options.ignorable.is_empty()
        && options.faces.is_empty()
        && !options.companion
}

/// The abilities offered that are answers: all but those that only add mana to a payment.
fn answers(state: &GameState, options: &PriorityOptions) -> impl Iterator<Item = AbilityRef> {
    options
        .abilities
        .iter()
        .copied()
        .filter(|ability| !crate::payment_mana(state, *ability))
}

/// Whether `ability` belongs to a permanent of `player` and does nothing but bring them cards.
fn draws(state: &GameState, player: PlayerId, ability: AbilityRef) -> bool {
    let Some(object) = state.object(ability.object) else {
        return false;
    };
    let Some(rules) = ability_reader::ability(state, ability) else {
        return false;
    };
    let Ability::Activated {
        cost,
        timing: Timing::Instant,
        by: Activators::Controller,
        targets,
        effects,
        ..
    } = &*rules
    else {
        return false;
    };
    object.zone() == Zone::Battlefield
        && controller_of_object(state, object) == player
        && waits_to_be_paid(cost)
        && targets.is_empty()
        && brings_cards(effects)
        && (!fetches(effects) || !hears(state, player, &["Land", "Search", "Shuffle"]))
}

/// Whether `ability` is one of a land of `player`, for mana and `{T}` alone, that only puts counters on the land which another
/// of its abilities takes off for mana. A land that is a creature has a use for its `{T}`, and a rule of the player's own
/// permanents that names counters may make one worth more now.
fn stores(state: &GameState, player: PlayerId, ability: AbilityRef) -> bool {
    let Some(object) = state.object(ability.object) else {
        return false;
    };
    let Some(rules) = ability_reader::ability(state, ability) else {
        return false;
    };
    let Ability::Activated {
        cost,
        timing: Timing::Instant,
        by: Activators::Controller,
        targets,
        effects,
        ..
    } = &*rules
    else {
        return false;
    };
    let [
        Effect::PutCounters {
            on: Ref::This,
            counter: stored,
            ..
        },
    ] = effects.as_slice()
    else {
        return false;
    };
    object.zone() == Zone::Battlefield
        && controller_of_object(state, object) == player
        && targets.is_empty()
        && cost.0.contains(&CostItem::Tap)
        && cost
            .0
            .iter()
            .all(|item| matches!(item, CostItem::Mana(_) | CostItem::Tap))
        && characteristics(state, ability.object)
            .is_some_and(|looks| looks.types.contains(CardType::Land) && !looks.is_creature())
        && ability_reader::abilities_of(state, ability.object)
            .iter()
            .any(|(_, other)| spends(other, stored))
        && !hears(state, player, &["Counter"])
}

/// Whether `ability` takes counters of the kind `stored` off its source and adds mana for them, and nothing else.
fn spends(ability: &Ability, stored: &CounterKind) -> bool {
    let Ability::Activated { cost, effects, .. } = ability else {
        return false;
    };
    let takes = cost.0.iter().any(|item| {
        matches!(item, CostItem::RemoveCounters { counter: Some(counter), from: None, .. } if counter == stored)
    });
    takes
        && !effects.is_empty()
        && effects
            .iter()
            .all(|effect| matches!(effect, Effect::AddMana { .. }))
}

/// Whether `cost` is mana, `{T}`, counters of no use elsewhere, life beside `{T}` or the source itself.
fn waits_to_be_paid(cost: &mtg_cards::cost::Cost) -> bool {
    let taps = cost.0.contains(&CostItem::Tap);
    cost.0.iter().all(|item| match item {
        CostItem::Mana(_) | CostItem::Tap | CostItem::SacrificeSelf => true,
        // Life for any number of cards is a real answer; life for one card a turn is not.
        CostItem::PayLife(_) => taps,
        CostItem::PutCounters { counter, .. }
        | CostItem::RemoveCounters {
            counter: Some(counter),
            from: None,
            ..
        } => {
            taps && !matches!(
                counter,
                CounterKind::PlusOnePlusOne | CounterKind::MinusOneMinusOne
            )
        }
        _ => false,
    })
}

/// Whether `effects` do nothing but bring their controller cards of their own library, or look at it and order it.
fn brings_cards(effects: &[Effect]) -> bool {
    let found = |what: &Ref| match what {
        Ref::Bound(_) => true,
        Ref::Union(all) => all.iter().all(|one| matches!(one, Ref::Bound(_))),
        _ => false,
    };
    let of_the_top = |from: &Ref| match from {
        Ref::Bound(_) => true,
        Ref::Each(selector) => {
            selector.0.contains(&Pred::In(ZoneKind::Library))
                && selector
                    .0
                    .iter()
                    .any(|pred| matches!(pred, Pred::Is(Ref::Bound(_))))
        }
        _ => false,
    };
    let every = |effect: &Effect| match effect {
        Effect::Draw { who, .. } | Effect::Scry { who, .. } | Effect::LookAtTop { who, .. } => {
            who.is_you()
        }
        Effect::Surveil { who, .. } | Effect::Shuffle { who } => who.is_you(),
        Effect::Choose { who, from, .. } => who.is_you() && of_the_top(from),
        Effect::Reveal { what } => found(what),
        Effect::Search {
            who,
            of: None,
            zone: ZoneKind::Library,
            also,
            filter,
            ..
        } => who.is_you() && also.is_empty() && finds_lands(filter),
        Effect::Move { what, to, .. } => {
            found(what)
                && match to {
                    Destination::Hand | Destination::Library { .. } => true,
                    // Tapped it answers nothing now; it is a land, as only lands are searched for.
                    Destination::Battlefield {
                        tapped: true,
                        under: None,
                        transformed: false,
                        counters,
                    } => counters.is_empty() && fetches(effects),
                    _ => false,
                }
        }
        _ => false,
    };
    let acts = |effect: &Effect| {
        matches!(
            effect,
            Effect::Draw { .. }
                | Effect::Scry { .. }
                | Effect::Surveil { .. }
                | Effect::LookAtTop { .. }
                | Effect::Search { .. }
        )
    };
    // A search beside a look could put what is no land onto the battlefield.
    let looks = effects
        .iter()
        .any(|effect| matches!(effect, Effect::LookAtTop { .. }));
    effects.iter().any(acts) && effects.iter().all(every) && !(looks && fetches(effects))
}

/// Whether one of `effects` searches.
fn fetches(effects: &[Effect]) -> bool {
    effects
        .iter()
        .any(|effect| matches!(effect, Effect::Search { .. }))
}

/// Whether only lands meet `filter`.
pub(crate) fn finds_lands(filter: &Selector) -> bool {
    const LANDS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let basic = |pred: &Pred| match pred {
        Pred::Type(CardType::Land) => true,
        Pred::Subtype(subtype) => LANDS.contains(&subtype.0.as_str()),
        _ => false,
    };
    filter.0.iter().any(|pred| match pred {
        Pred::AnyOf(ways) => !ways.is_empty() && ways.iter().all(basic),
        other => basic(other),
    })
}

/// Whether the rules of a permanent of `player` name one of `words` elsewhere than in what they cost or fetch: a trigger that
/// hears it, a static ability that counts it. In doubt they do.
fn hears(state: &GameState, player: PlayerId, words: &[&str]) -> bool {
    state.zone(Zone::Battlefield).iter().any(|id| {
        state
            .object(*id)
            .is_some_and(|object| controller_of_object(state, object) == player)
            && ability_reader::abilities_of(state, *id)
                .iter()
                .filter(|(_, rules)| !matches!(&**rules, Ability::Activated { .. }))
                .any(|(_, rules)| {
                    serde_json::to_string(&**rules)
                        .map_or(true, |text| words.iter().any(|word| text.contains(word)))
                })
    })
}

/// Whether `ability` is one of a permanent of `player`, for mana and `{T}` alone, whose every effect destroys, puts counters
/// on or gives keywords or power and toughness to each object of a set that holds none now. A creature's own `{T}` is a use of
/// its own, so an ability that taps a creature is left out.
fn does_nothing(state: &GameState, player: PlayerId, ability: AbilityRef) -> bool {
    let Some(source) = state.object(ability.object) else {
        return false;
    };
    if source.zone() != Zone::Battlefield || controller_of_object(state, source) != player {
        return false;
    }
    let Some(rules) = ability_reader::ability(state, ability) else {
        return false;
    };
    let Ability::Activated {
        cost,
        targets,
        effects,
        ..
    } = &*rules
    else {
        return false;
    };
    let creature = characteristics(state, ability.object).is_some_and(|looks| looks.is_creature());
    let costs_nothing_else = cost.0.iter().all(|item| match item {
        CostItem::Mana(_) => true,
        CostItem::Tap => !creature,
        _ => false,
    });
    let scope = Scope::announcing(state, player, source.reference());
    let finds_none = |what: &Ref| match what {
        Ref::Each(selector) => scope
            .matching(&whatever_x(selector))
            .is_ok_and(|found| found.is_empty()),
        _ => false,
    };
    costs_nothing_else
        && targets.is_empty()
        && !effects.is_empty()
        && effects.iter().all(|effect| match effect {
            Effect::PutCounters { on, .. } => finds_none(on),
            Effect::Destroy { what, .. } => finds_none(what),
            Effect::If {
                condition,
                then: _,
                otherwise,
            } => otherwise.is_empty() && falls_short(&scope, condition),
            // Any other change can bind objects that come later ("creatures can't block this turn", CR 611.2c).
            Effect::Continuous { affected, mods, .. } => {
                finds_none(affected)
                    && mods.iter().all(|change| {
                        matches!(
                            change,
                            Modification::AddKeyword(_) | Modification::ModifyPT { .. }
                        )
                    })
            }
            _ => false,
        })
}

/// Whether `condition` holds a number of the table or of the turn against a fixed one, and is not met now.
fn falls_short(scope: &Scope<'_>, condition: &Condition) -> bool {
    matches!(
        condition,
        Condition::Compare {
            left: Amount::Tallied { .. } | Amount::Total { .. } | Amount::Count(_),
            right: Amount::Fixed(_),
            ..
        }
    ) && scope.holds(condition).is_ok_and(|met| !met)
}

/// `selector` without what it compares with X: the objects it can find for any X ("each nonland permanent with mana
/// value X").
fn whatever_x(selector: &Selector) -> Selector {
    let compares_x = |pred: &Pred| matches!(pred, Pred::Compare { to: Amount::X, .. });
    Selector(
        selector
            .0
            .iter()
            .filter(|pred| !compares_x(pred))
            .cloned()
            .collect(),
    )
}
