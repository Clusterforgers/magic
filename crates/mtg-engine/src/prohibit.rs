//! Prohibitions (`GameRule::Cant`): what players or objects can't do, read in one place (`forbidden`).
//!
//! The places that offer an action (activation, land play, the candidates of a cost, the legal targets) ask `forbidden`
//! with the action they are about to offer, so a forbidden action is not offered and a stale answer is refused. The
//! replacement step drops the events an effect proposes that the rules forbid (`filter`): an effect that cannot happen
//! does not happen, and a game that needs it is never stuck. Turn flow asks for skipped steps and turns. A new
//! prohibition is one `Prohibited` entry, one `Doing` entry and one arm of `applies`.

use crate::triggers::step_matches;
use crate::turn::Step;
use mtg_cards::ability::ActivationKind;
use mtg_cards::modify::Prohibited;
use mtg_cards::refs::{Pred, Selector};
use mtg_cards::value::{Condition, CounterKind, TallyEvent};
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::characteristics::controller_of;
use crate::choose::Target;
use crate::events::{Event, ZoneCause};
use crate::object::{GameObject, ObjectRef};
use crate::resolve::Scope;
use crate::state::GameState;
use crate::zones::Zone;

/// A prohibition in force: whose it is, whom it is about and what it forbids.
#[derive(Debug, Clone)]
pub(crate) struct Banned {
    /// The controller of the effect or permanent that forbids, for the selectors' "you".
    pub(crate) controller: PlayerId,
    /// The object that forbids, for the selectors' "this"; none for a rule that no object began.
    pub(crate) source: Option<ObjectRef>,
    /// The players and objects it is about.
    pub(crate) who: Vec<Target>,
    /// What they can't do.
    pub(crate) action: Prohibited,
}

impl Banned {
    /// The prohibition of `action` for `who`, as the rule of `controller` and `source` puts it in force.
    pub(crate) fn new(
        who: &[Target],
        action: &Prohibited,
        controller: PlayerId,
        source: Option<ObjectRef>,
    ) -> Banned {
        Banned {
            controller,
            source,
            who: who.to_vec(),
            action: action.clone(),
        }
    }
}

/// Something a player or an object is about to do or have done.
#[derive(Debug, Clone)]
pub(crate) enum Doing {
    /// `player` activates an ability of `source`.
    Activate {
        player: PlayerId,
        source: ObjectId,
        /// The specific kind of the ability (`activation_kind::specific`); none for any other.
        kind: Option<ActivationKind>,
        /// Whether its cost has {T}.
        taps: bool,
    },
    /// `object` is tapped to pay a crew cost.
    Crew { object: ObjectId },
    /// `object` becomes suspected.
    BecomeSuspected { object: ObjectId },
    /// A player becomes the monarch.
    BecomeMonarch { player: PlayerId },
    /// `target` becomes the target of a spell or ability of `by`; `cast_by` is the player casting it when `by` is a card
    /// whose cast is being announced, which is no spell on the stack yet.
    BeTargeted {
        target: Target,
        by: ObjectRef,
        cast_by: Option<PlayerId>,
    },
    /// `object` is countered by the spell or ability `by`.
    BeCountered { object: ObjectId, by: ObjectRef },
    /// `object` becomes the target of a spell or ability that can target only Walls.
    BeTargetedByWallsOnly { object: ObjectId },
    /// `player` plays a land.
    PlayLand { player: PlayerId },
    /// `player` plays the land card `card`, judged where it is.
    PlayLandCard { player: PlayerId, card: ObjectId },
    /// `player` sacrifices `object`.
    Sacrifice { player: PlayerId, object: ObjectId },
    /// Counters are put on `on`.
    PutCounter { on: Target, counter: CounterKind },
    /// Counters of `counter` are removed from `on`.
    RemoveCounter { on: Target, counter: CounterKind },
    /// `object` becomes attached to `to`.
    Attach { object: ObjectId, to: Target },
    /// `player` discards `object`.
    Discard { player: PlayerId, object: ObjectId },
    /// `object` is exiled.
    Exile { object: ObjectId },
    /// `object` transforms.
    Transform { object: ObjectId },
    /// `object` phases out on its own, not with the permanent it is attached to.
    PhaseOut { object: ObjectId },
    /// `object` untaps.
    Untap { object: ObjectId },
    /// The phased-out permanent `object` phases in.
    PhaseIn { object: ObjectId },
    /// `object` moves onto the battlefield from another zone.
    EnterBattlefield { object: ObjectId },
    /// The turn of `player` skips `step`.
    SkipStep { player: PlayerId, step: Step },
    /// The turn of `player` is skipped.
    SkipTurn { player: PlayerId },
    /// `player` casts the card `card` with the X announced; `None` while X is still to be chosen, when only a rule that
    /// forbids every X forbids the cast (CR 601.3a).
    Cast {
        player: PlayerId,
        card: ObjectId,
        x: Option<u32>,
    },
    /// `object`, controlled by `player`, attacks `defender` or the planeswalker `walker` they control.
    Attack {
        player: PlayerId,
        object: ObjectId,
        defender: PlayerId,
        walker: Option<ObjectId>,
    },
    /// `player` pays life for the cost of a spell or an ability, a mana ability when `mana_ability`.
    PayLifeForCost {
        player: PlayerId,
        mana_ability: bool,
    },
    /// `player` sacrifices `object` for the cost of a spell or an ability, a mana ability when `mana_ability`.
    SacrificeForCost {
        player: PlayerId,
        object: ObjectId,
        mana_ability: bool,
    },
}

/// Whether a prohibition's subjects cover the player or the object an action is about.
pub(crate) fn covers(who: &[Target], player: Option<PlayerId>, object: Option<ObjectId>) -> bool {
    who.iter().any(|subject| match subject {
        Target::Player(p) => Some(*p) == player,
        Target::Object(o) => Some(o.id) == object,
    })
}

/// Whether `selector` picks `source`, judged for the rule: an empty selector picks everything.
fn picks(
    state: &GameState,
    ban: &Banned,
    selector: &mtg_cards::refs::Selector,
    source: ObjectRef,
) -> bool {
    selector.is_empty()
        || Scope::announcing(state, ban.controller, ban.source.unwrap_or(source))
            .selects(selector, source)
            .unwrap_or(false)
}

/// Whether a description of the sources of activated abilities means permanents alone: "artifacts", "creatures" and
/// "Foods" are permanents unless it names a zone (CR 109.2); "sources with the chosen name" are objects anywhere.
pub(crate) fn rul5_names_permanents(selector: &Selector) -> bool {
    let kind = |pred: &Pred| matches!(pred, Pred::Type(_) | Pred::Subtype(_));
    let typed = |pred: &Pred| match pred {
        Pred::AnyOf(kinds) => kinds.iter().any(kind),
        other => kind(other),
    };
    selector.0.iter().any(typed)
        && !(selector.0.iter()).any(|pred| matches!(pred, Pred::In(_) | Pred::Spell))
}

/// Whether the sources a ban on activating names have `source` among them, where it is.
fn picks_source(state: &GameState, ban: &Banned, selector: &Selector, source: ObjectId) -> bool {
    state.object(source).is_some_and(|object| {
        (object.zone() == Zone::Battlefield || !rul5_names_permanents(selector))
            && picks(state, ban, selector, object.reference())
    })
}

/// The rest of `selector` to judge a card by that `caster` is casting: the card is a spell of its caster (CR 601.2c: its
/// targets are chosen with it on the stack), so what asks for a spell or its controller is settled here. None when that
/// fails.
fn as_a_spell(
    state: &GameState,
    ban: &Banned,
    selector: &Selector,
    source: ObjectRef,
    caster: PlayerId,
) -> Option<Selector> {
    let scope = Scope::announcing(state, ban.controller, ban.source.unwrap_or(source));
    let holds = |pred: &Pred| match pred {
        Pred::Spell => Some(true),
        Pred::Ability(_) => Some(false),
        Pred::ControlledBy(who) => Some(
            scope
                .players(who)
                .is_ok_and(|players| players.contains(&caster)),
        ),
        _ => None,
    };
    let mut rest = Vec::new();
    for pred in &selector.0 {
        match pred {
            Pred::AnyOf(any) if any.iter().any(|each| holds(each).is_some()) => {
                if any.iter().any(|each| holds(each) == Some(true)) {
                    continue;
                }
                let open = any.iter().filter(|each| holds(each).is_none());
                rest.push(Pred::AnyOf(open.cloned().collect()));
            }
            Pred::Not(inner) if holds(inner).is_some() => {
                if holds(inner) == Some(true) {
                    return None;
                }
            }
            other => match holds(other) {
                Some(true) => {}
                Some(false) => return None,
                None => rest.push(other.clone()),
            },
        }
    }
    Some(Selector(rest))
}

/// The player an object's action is charged to: its controller on the battlefield, its owner elsewhere.
fn holder(state: &GameState, object: ObjectId) -> Option<PlayerId> {
    controller_of(state, object).or_else(|| state.object(object).map(GameObject::owner))
}

/// Whether the subjects cover the player or object that receives counters: a player is no subject of the counters on the
/// permanents they control ("Players can't get counters" leaves a planeswalker its loyalty).
fn counters_on(who: &[Target], on: Target) -> bool {
    match on {
        Target::Player(p) => covers(who, Some(p), None),
        Target::Object(o) => covers(who, None, Some(o.id)),
    }
}

/// Whether the spell or ability resolving is a triggered ability controlled by the controller of `object`.
fn r6603_own_trigger_resolving(state: &GameState, object: ObjectId) -> bool {
    let Some(running) = state.resolving() else {
        return false;
    };
    let Some(ability) = state.object(running.object).and_then(GameObject::ability) else {
        return false;
    };
    let triggered = ability.delayed.is_some()
        || matches!(
            ability.rules(),
            mtg_cards::ability::Ability::Triggered { .. }
        );
    triggered && state.resolving_controller() == holder(state, object)
}

/// Whether one prohibition forbids the action: the one check of each entry of `Prohibited`.
#[allow(clippy::too_many_lines)]
fn applies(state: &GameState, ban: &Banned, doing: Doing) -> bool {
    let who = &ban.who;
    match (&ban.action, doing) {
        (
            Prohibited::Activate(sources),
            Doing::Activate {
                player,
                source,
                kind,
                ..
            },
        ) => {
            kind != Some(ActivationKind::Mana)
                && covers(who, Some(player), Some(source))
                && picks_source(state, ban, sources, source)
        }
        (
            Prohibited::ActivateKind { kind, sources },
            Doing::Activate {
                player,
                source,
                kind: own,
                taps,
            },
        ) => {
            (if *kind == ActivationKind::TapCost {
                taps
            } else {
                crate::activation_kind::is_kind(*kind, own)
            }) && covers(who, Some(player), Some(source))
                && picks_source(state, ban, sources, source)
        }
        (Prohibited::BeTargetedByWallsOnly, Doing::BeTargetedByWallsOnly { object }) => {
            covers(who, None, Some(object))
        }
        (
            Prohibited::BeTargeted(by),
            Doing::BeTargeted {
                target,
                by: source,
                cast_by,
            },
        ) => {
            let (player, object) = match target {
                Target::Player(p) => (Some(p), None),
                Target::Object(o) => (None, Some(o.id)),
            };
            covers(who, player, object)
                && match cast_by {
                    Some(caster) => as_a_spell(state, ban, by, source, caster)
                        .is_some_and(|by| picks(state, ban, &by, source)),
                    None => picks(state, ban, by, source),
                }
        }
        (Prohibited::BeCountered(by), Doing::BeCountered { object, by: source }) => {
            covers(who, None, Some(object)) && picks(state, ban, by, source)
        }
        (
            Prohibited::R111CastOrPlay(cards),
            Doing::PlayLandCard { player, card } | Doing::Cast { player, card, .. },
        ) => {
            covers(who, Some(player), None)
                && state
                    .object(card)
                    .is_some_and(|o| picks(state, ban, cards, o.reference()))
        }
        (Prohibited::PlayLands(lands), Doing::PlayLandCard { player, card }) => {
            covers(who, Some(player), Some(card))
                && state
                    .object(card)
                    .is_some_and(|o| picks(state, ban, lands, o.reference()))
        }
        (Prohibited::PlayLand, Doing::PlayLand { player })
        | (Prohibited::SkipTurn, Doing::SkipTurn { player }) => covers(who, Some(player), None),
        (Prohibited::Sacrifice, Doing::Sacrifice { player, object })
        | (Prohibited::Discard, Doing::Discard { player, object }) => {
            covers(who, Some(player), Some(object))
        }
        (Prohibited::PutCounter, Doing::PutCounter { on, .. }) => counters_on(who, on),
        (Prohibited::RemoveCounterOf(kind), Doing::RemoveCounter { on, counter })
        | (Prohibited::PutCounterOf(kind), Doing::PutCounter { on, counter }) => {
            *kind == counter && counters_on(who, on)
        }
        (Prohibited::Attach, Doing::Attach { object, to }) => {
            let hosted = match to {
                Target::Player(p) => covers(who, Some(p), None),
                Target::Object(o) => covers(who, holder(state, o.id), Some(o.id)),
            };
            hosted || covers(who, holder(state, object), Some(object))
        }
        (Prohibited::BeAttachedBy(by), Doing::Attach { object, to }) => {
            let Target::Object(host) = to else {
                return false;
            };
            covers(who, holder(state, host.id), Some(host.id))
                && state
                    .object(object)
                    .is_some_and(|o| picks(state, ban, by, o.reference()))
        }
        (
            Prohibited::R6603ByOwnTriggers,
            Doing::Sacrifice { object, .. } | Doing::Exile { object },
        ) => covers(who, None, Some(object)) && r6603_own_trigger_resolving(state, object),
        (Prohibited::Exile, Doing::Exile { object }) => covers(
            who,
            state.object(object).map(GameObject::owner),
            Some(object),
        ),
        (Prohibited::Transform, Doing::Transform { object })
        | (Prohibited::PhaseOut, Doing::PhaseOut { object })
        | (Prohibited::Untap, Doing::Untap { object })
        | (Prohibited::PhaseIn, Doing::PhaseIn { object })
        | (Prohibited::Crew, Doing::Crew { object })
        | (Prohibited::BecomeSuspected, Doing::BecomeSuspected { object })
        | (Prohibited::EnterBattlefield, Doing::EnterBattlefield { object }) => {
            covers(who, holder(state, object), Some(object))
        }
        (Prohibited::SkipStep(skipped), Doing::SkipStep { player, step }) => {
            step_matches(*skipped, step) && covers(who, Some(player), None)
        }
        (Prohibited::BecomeMonarch, Doing::BecomeMonarch { player }) => {
            covers(who, Some(player), None)
        }
        (Prohibited::SkipCombat, Doing::SkipStep { player, step }) => {
            step.phase() == crate::turn::Phase::Combat && covers(who, Some(player), None)
        }
        (
            Prohibited::Cast {
                filter,
                more_than,
                unless,
            },
            Doing::Cast { player, card, x },
        ) => {
            covers(who, Some(player), Some(card))
                && casting_forbidden(
                    state,
                    ban,
                    (filter, *more_than, unless.as_ref()),
                    player,
                    (card, x),
                )
        }
        (
            Prohibited::Attack { unless },
            Doing::Attack {
                player,
                object,
                defender,
                ..
            },
        ) => {
            covers(who, Some(player), Some(object))
                && !state.object(object).is_some_and(|o| {
                    Scope::announcing(state, defender, o.reference())
                        .holds(unless)
                        .unwrap_or(false)
                })
        }
        (
            Prohibited::R111AttackPlayer { unless },
            Doing::Attack {
                player,
                object,
                defender,
                walker: None,
            },
        ) => {
            covers(who, Some(player), Some(object))
                && !state.object(object).is_some_and(|o| {
                    Scope::announcing(state, defender, o.reference())
                        .holds(unless)
                        .unwrap_or(false)
                })
        }
        (
            Prohibited::R118Attack {
                you,
                walkers,
                battles,
            },
            Doing::Attack {
                player,
                object,
                defender,
                walker,
            },
        ) => {
            covers(who, Some(player), Some(object))
                && match walker {
                    _ if !*you => true,
                    None => defender == ban.controller,
                    // Who defends a battle is its protector, not always who controls it (CR 310.8b, 508.5).
                    Some(attacked) => {
                        let kind = |kind| is_a(state, attacked, kind);
                        crate::characteristics::controller_of(state, attacked)
                            == Some(ban.controller)
                            && ((*walkers && kind(CardType::Planeswalker))
                                || (*battles && kind(CardType::Battle)))
                    }
                }
        }
        (
            Prohibited::AttackPlaneswalkers(walkers),
            Doing::Attack {
                player,
                object,
                walker: Some(walker),
                ..
            },
        ) => {
            covers(who, Some(player), Some(object))
                && state.object(walker).is_some_and(|found| {
                    picks(state, ban, walkers, found.reference()) && !walkers.is_empty()
                })
        }
        (
            Prohibited::PayCosts {
                life,
                but_mana_abilities,
                ..
            },
            Doing::PayLifeForCost {
                player,
                mana_ability,
            },
        ) => *life && !(mana_ability && *but_mana_abilities) && covers(who, Some(player), None),
        (
            Prohibited::PayCosts {
                sacrifice: Some(filter),
                but_mana_abilities,
                ..
            },
            Doing::SacrificeForCost {
                player,
                object,
                mana_ability,
            },
        ) => {
            !(mana_ability && *but_mana_abilities)
                && covers(who, Some(player), None)
                && state
                    .object(object)
                    .is_some_and(|o| picks(state, ban, filter, o.reference()))
        }
        _ => false,
    }
}

/// Whether the permanent has this card type now.
fn is_a(state: &GameState, object: ObjectId, kind: CardType) -> bool {
    crate::characteristics::characteristics(state, object)
        .is_some_and(|chars| chars.types.contains(kind))
}

/// Whether a prohibition keeps the creature `object` from attacking `defender` or a planeswalker they control.
pub(crate) fn attack_forbidden(
    state: &GameState,
    object: ObjectId,
    defender: PlayerId,
    walker: Option<ObjectId>,
) -> bool {
    controller_of(state, object).is_some_and(|player| {
        forbidden(
            state,
            Doing::Attack {
                player,
                object,
                defender,
                walker,
            },
        )
    })
}

/// The parts of a cast prohibition: the filter, the spells a player may cast each turn and the exception.
type CastBan<'a> = (&'a Selector, Option<u32>, Option<&'a Condition>);

/// Whether a filter asks where or by whom a spell was cast ("from anywhere other than their hands"), so that the card is
/// judged as the spell being cast; any other filter reads the card in the zone it is in ("from graveyards").
fn mp3_reads_cast(pred: &Pred) -> bool {
    match pred {
        Pred::WasCast { .. } => true,
        Pred::Not(inner) => mp3_reads_cast(inner),
        Pred::AnyOf(any) => any.iter().any(mp3_reads_cast),
        _ => false,
    }
}

/// The values of X a cast is tried with while X is open: a rule about the mana value that forbids all of them forbids the
/// cast.
const TRIED_X: u32 = 20;

/// Whether the filter of a cast prohibition picks `object` cast by `player` with the X given.
fn cast_picked(
    state: &GameState,
    ban: &Banned,
    filter: &Selector,
    (player, object): (PlayerId, &GameObject),
    x: u32,
) -> bool {
    let reference = object.reference();
    filter.is_empty()
        || Scope {
            casting: filter
                .0
                .iter()
                .any(mp3_reads_cast)
                .then_some((object.id(), player)),
            cast_x: Some((object.id(), x)),
            ..Scope::announcing(state, ban.controller, ban.source.unwrap_or(reference))
        }
        .selects(filter, reference)
        .unwrap_or(false)
}

/// Whether some rule in force limits what may be cast: without one no way of a cast is judged by them.
pub(crate) fn limits_casts(state: &GameState) -> bool {
    state.rules().cants.iter().any(|ban| {
        matches!(
            ban.action,
            Prohibited::Cast { .. } | Prohibited::R111CastOrPlay(_)
        )
    })
}

/// Whether a cast prohibition forbids `player` to cast `card` with `x`: the card matches the filter, the caster has cast as many
/// such spells this turn as the limit allows (any number when there is none) and the exception does not hold for them.
fn casting_forbidden(
    state: &GameState,
    ban: &Banned,
    (filter, limit, unless): CastBan<'_>,
    player: PlayerId,
    (card, x): (ObjectId, Option<u32>),
) -> bool {
    let Some(object) = state.object(card) else {
        return false;
    };
    let picked = |x| cast_picked(state, ban, filter, (player, object), x);
    let open = x.is_none() && object.card().x_in_cost > 0;
    if !picked(x.unwrap_or(0)) || (open && !(1..=TRIED_X).all(picked)) {
        return false;
    }
    if let Some(limit) = limit {
        let scope = Scope::announcing(
            state,
            ban.controller,
            ban.source.unwrap_or(object.reference()),
        );
        let cast = scope
            .logged_for(TallyEvent::SpellCast, &[player], filter)
            .unwrap_or(0);
        if cast < i64::from(limit) {
            return false;
        }
    }
    !unless.is_some_and(|condition| {
        Scope::announcing(state, player, object.reference())
            .holds(condition)
            .unwrap_or(false)
    })
}

/// Whether a rule in force forbids `doing`: the one place every prohibition is read.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn forbidden(state: &GameState, doing: Doing) -> bool {
    forbidder(state, doing).is_some()
}

/// The first rule in force that forbids `doing`: `Some` with the object that put it in force, if any; `None` when no
/// rule forbids it. [`forbidden`] reads it, so a reason named from it never disagrees with the check.
#[allow(clippy::needless_pass_by_value, clippy::option_option)]
pub(crate) fn forbidder(state: &GameState, doing: Doing) -> Option<Option<ObjectRef>> {
    forbidding(state, doing).map(|ban| ban.source)
}

/// The first prohibition in force that forbids `doing`, whole; [`forbidder`] reads it.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn forbidding(state: &GameState, doing: Doing) -> Option<&Banned> {
    state
        .rules()
        .cants
        .iter()
        .find(|ban| applies(state, ban, doing.clone()))
}

/// Whether a prohibition in force that `counts` forbids `doing`.
pub(crate) fn forbidden_by(
    state: &GameState,
    doing: &Doing,
    counts: impl Fn(&Banned) -> bool,
) -> bool {
    state
        .rules()
        .cants
        .iter()
        .any(|ban| counts(ban) && applies(state, ban, doing.clone()))
}

impl Banned {
    /// Whether it keeps `player` from casting any spell at all, with no exception: Silence, not Rule of Law.
    pub(crate) fn stops_casting(&self, player: PlayerId) -> bool {
        matches!(
            &self.action,
            Prohibited::Cast { filter, more_than: None, unless: None } if filter.is_empty()
        ) && covers(&self.who, Some(player), None)
    }

    /// The spells of its filter a player may cast each turn, for a "can't cast more than N spells each turn" ban.
    pub(crate) const fn cast_limit(&self) -> Option<u32> {
        match &self.action {
            Prohibited::Cast { more_than, .. } => *more_than,
            _ => None,
        }
    }
}

/// Whether a rule in force keeps `attachment` from being attached to `host` (`Prohibited::BeAttachedBy`): read where an
/// attachment's host is judged, so one attached already falls off by the state-based actions (CR 704.5m, 704.5n).
pub(crate) fn attach_banned(state: &GameState, attachment: ObjectId, host: ObjectRef) -> bool {
    state.rules().cants.iter().any(|ban| {
        matches!(ban.action, Prohibited::BeAttachedBy(_))
            && applies(
                state,
                ban,
                Doing::Attach {
                    object: attachment,
                    to: Target::Object(host),
                },
            )
    })
}

/// The prohibitions of triggers in force: the one place trigger detection reads them.
pub(crate) fn trigger_bans(
    state: &GameState,
) -> impl Iterator<Item = (&Banned, &mtg_cards::trigger::TriggerPattern)> {
    state
        .rules()
        .cants
        .iter()
        .filter_map(|ban| match &ban.action {
            Prohibited::Trigger(cause) => Some((ban, cause)),
            _ => None,
        })
}

/// Whether the abilities a keyword of some kind gives a permanent are kept from triggering.
pub(crate) fn clp_silences_keywords(state: &GameState) -> bool {
    let cants = &state.rules().cants;
    cants
        .iter()
        .any(|ban| matches!(ban.action, Prohibited::ClpTriggerOfKeyword(_)))
}

/// Whether an ability `keyword` gives `source` is kept from triggering ("ward abilities of those creatures don't trigger").
pub(crate) fn clp_keyword_silenced(
    state: &GameState,
    source: ObjectId,
    keyword: &mtg_cards::keyword::Keyword,
) -> bool {
    state.rules().cants.iter().any(|ban| match ban.action {
        Prohibited::ClpTriggerOfKeyword(kind) => {
            kind.covers(keyword) && covers(&ban.who, None, Some(source))
        }
        _ => false,
    })
}

/// Whether the turn of `player` skips `step`: the cleanup step never does (CR 514).
pub(crate) fn skips_step(state: &GameState, player: PlayerId, step: Step) -> bool {
    step != Step::Cleanup && forbidden(state, Doing::SkipStep { player, step })
}

/// Whether the turn `player` would take is skipped.
pub fn skips_turn(state: &GameState, player: PlayerId) -> bool {
    forbidden(state, Doing::SkipTurn { player })
}

/// The rules that make `player` skip one turn and end with it, oldest first: the turn skipped uses up the first (CR 614.10).
pub(crate) fn skipped_turn_rules(
    state: &GameState,
    player: PlayerId,
) -> Vec<mtg_core::ids::EffectId> {
    let mut found: Vec<_> = state
        .rule_effects()
        .iter()
        .filter(|effect| {
            effect.duration == mtg_cards::modify::Duration::UntilTurnSkipped
                && effect.is_active(state)
        })
        .filter(|effect| {
            matches!(&effect.rule, crate::rules::Rule::Cant { who, action }
                if **action == Prohibited::SkipTurn && covers(who, Some(player), None))
        })
        .map(|effect| effect.id)
        .collect();
    found.sort();
    found.truncate(1);
    found
}

/// Whether the object `object` can be sacrificed by `player`, as the candidates of a cost and the choices of an effect
/// ask.
pub(crate) fn may_sacrifice(state: &GameState, player: PlayerId, object: ObjectId) -> bool {
    !forbidden(state, Doing::Sacrifice { player, object })
}

/// Whether `player` can discard `object`.
pub(crate) fn may_discard(state: &GameState, player: PlayerId, object: ObjectId) -> bool {
    !forbidden(state, Doing::Discard { player, object })
}

/// Whether `object` can be exiled.
pub(crate) fn may_exile(state: &GameState, object: ObjectId) -> bool {
    !forbidden(state, Doing::Exile { object })
}

/// What an event does that a prohibition may forbid: the actions it carries out.
fn doings(state: &GameState, event: &Event) -> Vec<Doing> {
    let mut found = Vec::new();
    match event {
        Event::ZoneChanged {
            object, to, cause, ..
        } => {
            let player = holder(state, *object);
            match (cause, player) {
                (ZoneCause::Sacrificed, Some(player)) => {
                    found.push(Doing::Sacrifice {
                        player,
                        object: *object,
                    });
                }
                (ZoneCause::Discarded, Some(player)) => {
                    found.push(Doing::Discard {
                        player,
                        object: *object,
                    });
                }
                _ => {}
            }
            if *to == Zone::Exile {
                found.push(Doing::Exile { object: *object });
            }
            if *to == Zone::Battlefield {
                found.push(Doing::EnterBattlefield { object: *object });
            }
        }
        Event::CardDiscarded { player, object } => {
            found.push(Doing::Discard {
                player: *player,
                object: *object,
            });
        }
        Event::CountersChanged(changed) if changed.delta > 0 => {
            found.push(Doing::PutCounter {
                on: changed.on,
                counter: changed.counter.clone(),
            });
        }
        Event::CountersChanged(changed) if changed.delta < 0 => {
            found.push(Doing::RemoveCounter {
                on: changed.on,
                counter: changed.counter.clone(),
            });
        }
        Event::Attached { object, to } => {
            if let Some(host) = state.object(*to) {
                found.push(Doing::Attach {
                    object: *object,
                    to: Target::Object(host.reference()),
                });
            }
        }
        Event::AttachedToPlayer { object, player } => {
            found.push(Doing::Attach {
                object: *object,
                to: Target::Player(*player),
            });
        }
        Event::Transformed { object, .. } => found.push(Doing::Transform { object: *object }),
        Event::PermanentPhasedOut {
            object,
            indirect: false,
            ..
        } => found.push(Doing::PhaseOut { object: *object }),
        Event::PermanentUntapped { object } => found.push(Doing::Untap { object: *object }),
        Event::Suspected { object } => found.push(Doing::BecomeSuspected { object: *object }),
        Event::MonarchChanged { player, .. } => {
            found.push(Doing::BecomeMonarch { player: *player });
        }
        _ => {}
    }
    found
}

/// Whether a prohibition in force forbids what `event` does, so that it can't happen in `state`.
pub fn clw_impossible(state: &GameState, event: &Event) -> bool {
    !state.rules().cants.is_empty()
        && (doings(state, event).into_iter()).any(|doing| forbidden(state, doing))
}

/// Whether a rule in force keeps something from entering the battlefield.
pub(crate) fn ce6_bars_entering(state: &GameState) -> bool {
    state
        .rules()
        .cants
        .iter()
        .any(|ban| matches!(ban.action, Prohibited::EnterBattlefield))
}

/// Whether a rule in force keeps the token out: it is judged as it would be on the battlefield (CR 614.12), and one that
/// can't enter is not created.
fn ce6_token_barred(state: &GameState, event: &Event) -> bool {
    let Event::TokenCreated(token) = event else {
        return false;
    };
    if !ce6_bars_entering(state) {
        return false;
    }
    let mut after = state.clone();
    crate::fold::apply_event(&mut after, event).is_ok()
        && forbidden(
            &after,
            Doing::EnterBattlefield {
                object: token.object,
            },
        )
}

/// The events a batch keeps once the prohibitions in force take out those they forbid.
pub(crate) fn filter(state: &GameState, events: Vec<Event>) -> Vec<Event> {
    if state.rules().cants.is_empty() {
        return events;
    }
    // A card that may not enter stays where it is, so how it would have entered (tapped, under whom, transformed, with
    // counters, attached) goes too: those events name the permanent it would have become (CR 400.7).
    let mut stays = Vec::new();
    let mut stayed: Vec<ObjectId> = Vec::new();
    // A permanent the batch takes off the battlefield gets its counters as a card, which a prohibition about permanents
    // does not name ("exile it with a void counter on it").
    let mut left: Vec<ObjectId> = Vec::new();
    let kept: Vec<Event> = events
        .into_iter()
        .filter(|event| match event {
            Event::Entered { object, .. }
            | Event::Transformed { object, .. }
            | Event::Attached { object, .. }
            | Event::AttachedToPlayer { object, .. }
                if stays.contains(object) =>
            {
                false
            }
            Event::CountersChanged(changed)
                if matches!(changed.on, Target::Object(named) if stays.contains(&named.id)) =>
            {
                false
            }
            Event::CountersChanged(changed)
                if matches!(changed.on, Target::Object(named) if left.contains(&named.id)) =>
            {
                true
            }
            Event::TokenCreated(token) if ce6_token_barred(state, event) => {
                stays.push(token.object);
                false
            }
            _ => {
                let doings = doings(state, event);
                let banned = doings.iter().any(|doing| forbidden(state, doing.clone()));
                if banned {
                    stays.extend(doings.iter().filter_map(|doing| match doing {
                        Doing::EnterBattlefield { object } => Some(*object),
                        _ => None,
                    }));
                    if let Event::PermanentPhasedOut { object, .. } = event {
                        stayed.push(*object);
                    }
                } else if let Event::ZoneChanged { object, to, .. } = event
                    && *to != Zone::Battlefield
                {
                    left.push(*object);
                }
                !banned
            }
        })
        .collect();
    r301_attached_stay(state, kept, stayed)
}

/// `events` without the phasing out of what is attached, directly or through others, to a permanent in `stayed`: a
/// permanent that can't phase out keeps what would have phased out with it (CR 702.26g).
fn r301_attached_stay(
    state: &GameState,
    events: Vec<Event>,
    mut stayed: Vec<ObjectId>,
) -> Vec<Event> {
    if stayed.is_empty() {
        return events;
    }
    let host = |id: ObjectId| {
        state
            .object(id)
            .and_then(GameObject::permanent)
            .and_then(crate::object::PermanentState::attached_to)
            .map(|host| host.id)
    };
    // The indirect events follow their host in the batch, so one pass in order finds every link of a chain.
    events
        .into_iter()
        .filter(|event| match event {
            Event::PermanentPhasedOut {
                object,
                indirect: true,
                ..
            } if host(*object).is_some_and(|h| stayed.contains(&h)) => {
                stayed.push(*object);
                false
            }
            _ => true,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    //! Goal: each prohibition drops exactly the events of its action whose subject it names, for a player, for an object and for a group, and keeps every other event of the batch in its order.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use mtg_cards::value::CounterKind;
    use mtg_core::card::CardType;
    use rstest::rstest;

    use super::*;
    use crate::counters::CountersChanged;
    use crate::fixtures::{creature, state};

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    /// Seat 0 controls a Holder with the rule and a Wolf, seat 1 a Bear.
    fn game(rule: &str) -> GameState {
        let ability: Ability =
            serde_json::from_str(&format!(r#"{{"Rule":{{"rule":{rule}}}}}"#)).unwrap();
        let holder = Arc::new(
            CardDefinition::new("Holder")
                .with_type(CardType::Creature)
                .with_power_toughness(1, 1)
                .with_rules(ability),
        );
        state(
            vec![vec![], vec![]],
            vec![
                vec![holder, creature("Wolf", 2, 2)],
                vec![creature("Bear", 2, 2)],
            ],
        )
    }

    fn id(game: &GameState, name: &str) -> ObjectId {
        game.objects()
            .find(|o| o.card().name == name)
            .map(GameObject::id)
            .unwrap()
    }

    /// The event of the named action on the Bear (or between the Wolf and the Bear).
    fn event(game: &GameState, action: &str) -> Event {
        let bear = id(game, "Bear");
        let bear_ref = game.object(bear).unwrap().reference();
        let counters = |delta| {
            Event::CountersChanged(CountersChanged {
                on: Target::Object(bear_ref),
                counter: CounterKind::PlusOnePlusOne,
                delta,
            })
        };
        match action {
            "sacrifice" => Event::ZoneChanged {
                object: bear,
                from: Zone::Battlefield,
                to: Zone::Graveyard(FOE),
                cause: ZoneCause::Sacrificed,
            },
            "exile" => Event::ZoneChanged {
                object: bear,
                from: Zone::Battlefield,
                to: Zone::Exile,
                cause: ZoneCause::Exiled,
            },
            "discard" => Event::CardDiscarded {
                player: FOE,
                object: bear,
            },
            "counter" => counters(1),
            "player_counter" => Event::CountersChanged(CountersChanged {
                on: Target::Player(FOE),
                counter: CounterKind::Other("energy".to_owned()),
                delta: 1,
            }),
            "counter_removed" => counters(-1),
            "attach" => Event::Attached {
                object: id(game, "Wolf"),
                to: bear,
            },
            "transform" => Event::Transformed {
                object: bear,
                face: None,
            },
            other => panic!("unknown action {other}"),
        }
    }

    #[rstest]
    #[case::their_sacrifice(
        r#"{"Cant":{"who":"Opponents","action":"Sacrifice"}}"#,
        "sacrifice",
        true
    )]
    #[case::my_sacrifice_is_not_theirs(
        r#"{"Cant":{"who":"You","action":"Sacrifice"}}"#,
        "sacrifice",
        false
    )]
    #[case::that_permanent(r#"{"Cant":{"who":{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]},"action":"Sacrifice"}}"#, "sacrifice", true)]
    #[case::exile(
        r#"{"Cant":{"who":{"Each":[{"Type":"Creature"}]},"action":"Exile"}}"#,
        "exile",
        true
    )]
    #[case::exile_of_mine(r#"{"Cant":{"who":"You","action":"Exile"}}"#, "exile", false)]
    #[case::exile_of_theirs(r#"{"Cant":{"who":"Opponents","action":"Exile"}}"#, "exile", true)]
    #[case::discard(r#"{"Cant":{"who":"Opponents","action":"Discard"}}"#, "discard", true)]
    #[case::discard_of_mine(r#"{"Cant":{"who":"You","action":"Discard"}}"#, "discard", false)]
    #[case::counters(
        r#"{"Cant":{"who":{"Each":[{"Type":"Creature"}]},"action":"PutCounter"}}"#,
        "counter",
        true
    )]
    #[case::counters_on_a_player(
        r#"{"Cant":{"who":"Opponents","action":"PutCounter"}}"#,
        "player_counter",
        true
    )]
    #[case::counters_on_a_player_of_another_seat(
        r#"{"Cant":{"who":"You","action":"PutCounter"}}"#,
        "player_counter",
        false
    )]
    #[case::players_are_no_subjects_of_the_counters_on_their_permanents(
        r#"{"Cant":{"who":"Opponents","action":"PutCounter"}}"#,
        "counter",
        false
    )]
    #[case::each_player_leaves_the_counters_on_permanents(
        r#"{"Cant":{"who":"EachPlayer","action":"PutCounter"}}"#,
        "counter",
        false
    )]
    #[case::counters_of_that_kind(
        r#"{"Cant":{"who":{"Each":[{"Type":"Creature"}]},"action":{"PutCounterOf":"+1/+1"}}}"#,
        "counter",
        true
    )]
    #[case::counters_of_another_kind(
        r#"{"Cant":{"who":{"Each":[{"Type":"Creature"}]},"action":{"PutCounterOf":"-1/-1"}}}"#,
        "counter",
        false
    )]
    #[case::removing_counters_is_not_putting(
        r#"{"Cant":{"who":{"Each":[{"Type":"Creature"}]},"action":"PutCounter"}}"#,
        "counter_removed",
        false
    )]
    #[case::attaching_to_it(r#"{"Cant":{"who":"Opponents","action":"Attach"}}"#, "attach", true)]
    #[case::attaching_it(r#"{"Cant":{"who":"You","action":"Attach"}}"#, "attach", true)]
    #[case::attaching_for_nobody_here(
        r#"{"Cant":{"who":{"Each":[{"Type":"Land"}]},"action":"Attach"}}"#,
        "attach",
        false
    )]
    #[case::attaching_that_to_it(
        r#"{"Cant":{"who":{"Each":[{"Named":"Bear"}]},"action":{"BeAttachedBy":[{"Named":"Wolf"}]}}}"#,
        "attach",
        true
    )]
    #[case::attaching_another_to_it(
        r#"{"Cant":{"who":{"Each":[{"Named":"Bear"}]},"action":{"BeAttachedBy":[{"Named":"Holder"}]}}}"#,
        "attach",
        false
    )]
    #[case::attaching_it_to_another_host(
        r#"{"Cant":{"who":"You","action":{"BeAttachedBy":[]}}}"#,
        "attach",
        false
    )]
    #[case::transforming(
        r#"{"Cant":{"who":{"Each":[{"Type":"Creature"}]},"action":"Transform"}}"#,
        "transform",
        true
    )]
    #[case::another_action(
        r#"{"Cant":{"who":{"Each":[{"Type":"Creature"}]},"action":"Transform"}}"#,
        "exile",
        false
    )]
    fn a_prohibition_drops_the_events_of_its_action_it_covers(
        #[case] rule: &str,
        #[case] action: &str,
        #[case] dropped: bool,
    ) {
        let game = game(rule);
        let wanted = event(&game, action);
        let other = Event::LifeGained {
            player: ME,
            amount: 1,
        };
        let kept = filter(&game, vec![other.clone(), wanted.clone(), other.clone()]);
        let expected = if dropped {
            vec![other.clone(), other]
        } else {
            vec![other.clone(), wanted, other]
        };
        assert_eq!(kept, expected);
    }

    /// Grafdigger's Cage kept a card returned "tapped with two +1/+1 counters" in the graveyard, and the counters for the
    /// permanent it would have become were left in the batch for an object that never existed.
    #[rstest]
    #[case::tapped("tapped")]
    #[case::with_counters_on_the_new_object("counters")]
    #[case::transformed("transformed")]
    #[case::attached("attached")]
    #[case::attached_to_a_player("attached_to_player")]
    fn a_card_that_may_not_enter_does_not_enter_in_any_way_either(#[case] how: &str) {
        let game =
            game(r#"{"Cant":{"who":{"Each":[{"Type":"Creature"}]},"action":"EnterBattlefield"}}"#);
        let (bear, wolf) = (id(&game, "Bear"), id(&game, "Wolf"));
        let mut arriving = game.object(bear).unwrap().reference();
        arriving.counter += 1;
        let other = Event::LifeGained {
            player: ME,
            amount: 1,
        };
        let entry = match how {
            "tapped" => Event::Entered {
                object: bear,
                tapped: true,
                controller: FOE,
                chosen: None,
            },
            "counters" => Event::CountersChanged(CountersChanged {
                on: Target::Object(arriving),
                counter: CounterKind::PlusOnePlusOne,
                delta: 2,
            }),
            "transformed" => Event::Transformed {
                object: bear,
                face: Some(1),
            },
            "attached" => Event::Attached {
                object: bear,
                to: wolf,
            },
            _ => Event::AttachedToPlayer {
                object: bear,
                player: ME,
            },
        };
        let events = vec![
            Event::ZoneChanged {
                object: bear,
                from: Zone::Graveyard(FOE),
                to: Zone::Battlefield,
                cause: ZoneCause::Moved,
            },
            entry,
            other.clone(),
        ];
        assert_eq!(filter(&game, events), vec![other]);
    }

    #[rstest]
    #[case::the_bear_is_kept_out(r#"{"Cant":{"who":{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]},"action":"EnterBattlefield"}}"#, true)]
    #[case::only_my_creatures_are_kept_out(r#"{"Cant":{"who":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"action":"EnterBattlefield"}}"#, false)]
    fn a_permanent_kept_from_entering_loses_its_entry_and_no_other(
        #[case] rule: &str,
        #[case] kept_out: bool,
    ) {
        let game = game(rule);
        let (bear, wolf) = (id(&game, "Bear"), id(&game, "Wolf"));
        let entered = |object, controller| Event::Entered {
            object,
            tapped: true,
            controller,
            chosen: None,
        };
        let moved = Event::ZoneChanged {
            object: bear,
            from: Zone::Graveyard(FOE),
            to: Zone::Battlefield,
            cause: ZoneCause::Moved,
        };
        let batch = vec![moved, entered(bear, FOE), entered(wolf, ME)];
        let kept = filter(&game, batch.clone());
        let expected = if kept_out {
            vec![entered(wolf, ME)]
        } else {
            batch
        };
        assert_eq!(kept, expected);
    }

    #[rstest]
    #[case::the_cleanup_step_is_never_skipped(
        r#"{"Cant":{"who":"You","action":{"SkipStep":"Cleanup"}}}"#,
        Step::Cleanup,
        false
    )]
    #[case::my_draw(
        r#"{"Cant":{"who":"You","action":{"SkipStep":"Draw"}}}"#,
        Step::Draw,
        true
    )]
    #[case::another_step(
        r#"{"Cant":{"who":"You","action":{"SkipStep":"Draw"}}}"#,
        Step::Upkeep,
        false
    )]
    fn a_step_is_skipped_only_when_named_and_never_cleanup(
        #[case] rule: &str,
        #[case] step: Step,
        #[case] skipped: bool,
    ) {
        let game = game(rule);
        assert_eq!(skips_step(&game, ME, step), skipped);
        assert!(!skips_step(&game, FOE, step));
    }

    #[rstest]
    #[case::mine(r#"{"Cant":{"who":"You","action":"SkipTurn"}}"#, true, false)]
    #[case::theirs(r#"{"Cant":{"who":"Opponents","action":"SkipTurn"}}"#, false, true)]
    #[case::everyones(r#"{"Cant":{"who":"EachPlayer","action":"SkipTurn"}}"#, true, true)]
    fn a_turn_is_skipped_for_the_players_named(
        #[case] rule: &str,
        #[case] me: bool,
        #[case] foe: bool,
    ) {
        let game = game(rule);
        assert_eq!((skips_turn(&game, ME), skips_turn(&game, FOE)), (me, foe));
    }
}
