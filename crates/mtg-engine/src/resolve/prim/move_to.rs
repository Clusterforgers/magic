//! `Effect::Move`: objects change zones, to a hand, a graveyard, a library or the battlefield.

use std::sync::Arc;

use mtg_cards::definition::Layout;
use mtg_cards::effect::{Destination, Effect, Order, Place};
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};

use super::{unsupported, wrong_effect};
use crate::attach::{self, Host};
use crate::battle;
use crate::choose::{ChoiceOption, Questions, Stop, Target};
use crate::counters::CountersChanged;
use crate::events::{Event, ZoneCause};
use crate::loyalty;
use crate::mulligan::shuffled;
use crate::object::{GameObject, ObjectKind, ObjectRef};
use crate::resolve::{Cx, Next, R4007_ARRIVED, RK2_ITSELF, ResolveError, Run, Scope, named_card};
use crate::saga;
use crate::snapshot::{Snapshot, snapshot};
use crate::state::GameState;
use crate::wording;
use crate::zones::Zone;

/// The objects the reference stands for that are still the ones it named, once each, in the order named. An ability
/// or a spell on the stack does not move by this effect, nor does a permanent that is phased out: it is treated as
/// though it does not exist (CR 702.26b).
fn movers<'a>(
    cx: &'a Cx<'_>,
    what: &mtg_cards::refs::Ref,
    stack_ok: bool,
) -> Result<Vec<&'a GameObject>, ResolveError> {
    let state = cx.state();
    let mut found: Vec<&GameObject> = Vec::new();
    for named in cx.scope.objects(what)? {
        // A triggered ability that moves "this card" after it left the battlefield finds the card in the graveyard or exile
        // its own event put it into, one zone change on (CR 400.7e).
        let followed = (matches!(what, Ref::This)
            && cx.scope.cause.is_some()
            && cx.scope.cls2_found_again(named).is_some())
            || exiled_before(cx, what, named);
        // A spell that moves itself as it resolves ("shuffle ~ into its owner's library") and the spell a cast trigger names
        // ("return that spell to its owner's hand") leave the stack; a copy of a spell another effect moves goes too and
        // ceases to exist there (CR 707.10a), one that moves itself does so as it resolves.
        let spell_by_name = stack_ok
            && match what {
                Ref::This => named.id == cx.resolving.object(),
                Ref::Triggering | Ref::Target(_) => true,
                _ => false,
            };
        let object = state.object(named.id).filter(|object| {
            (object.counter() == named.counter || followed)
                && object.kind() != ObjectKind::Ability
                && match object.zone() {
                    Zone::Stack => {
                        spell_by_name
                            && (object.kind() == ObjectKind::Card || !matches!(what, Ref::This))
                    }
                    Zone::PhasedOut => false,
                    _ => true,
                }
        });
        if let Some(object) = object
            && !found.iter().any(|seen| seen.id() == object.id())
        {
            found.push(object);
        }
    }
    // "That card" after a permanent left the battlefield is the card it became.
    for card in cx.scope.followed_cards(what) {
        if !found.iter().any(|seen| seen.id() == card.id())
            && !matches!(card.zone(), Zone::Stack | Zone::PhasedOut)
        {
            found.push(card);
        }
    }
    Ok(found)
}

/// The objects a move of what `from` names would find.
pub(super) fn clw_movable(cx: &Cx<'_>, from: &Ref) -> Result<Vec<ObjectId>, ResolveError> {
    Ok(movers(cx, from, true)?.iter().map(|one| one.id()).collect())
}

/// Whether an earlier step of this resolution exiled the permanent the reference names and it still lies there: "exile
/// target creature, then return that card to the battlefield" finds the card it became (CR 400.7j).
fn exiled_before(cx: &Cx<'_>, what: &Ref, named: ObjectRef) -> bool {
    matches!(what, Ref::Target(_) | Ref::Bound(_))
        && (cx.state().object(named.id))
            .is_some_and(|now| now.zone() == Zone::Exile && now.counter() == named.counter + 1)
        && (cx.resolving.snapshots().iter())
            .any(|shot| shot.reference() == named && shot.zone == Zone::Battlefield)
}

/// The move of one object into `to`, and what it was: a later step of the effect still reads a revealed card it has put into
/// a hand by the name it had in the library (CR 608.2h). What enters the battlefield is read as it is there, and a card put from a hand into a
/// library was seen by nobody.
fn moved(state: &GameState, object: ObjectId, from: Zone, to: Zone) -> (Event, Option<Snapshot>) {
    let unseen = matches!((from, to), (Zone::Hand(_), Zone::Library(_)));
    let shot = (from == Zone::Battlefield || (to != Zone::Battlefield && !unseen))
        .then(|| snapshot(state, object))
        .flatten();
    let event = Event::ZoneChanged {
        object,
        from,
        to,
        cause: ZoneCause::Moved,
    };
    (event, shot)
}

/// The player an object enters the battlefield under when the effect names one; `None` leaves it to its owner.
fn entering_under(cx: &Cx<'_>, under: Option<&Ref>) -> Result<Option<PlayerId>, ResolveError> {
    let Some(who) = under else {
        return Ok(None);
    };
    match cx.scope.players(who)?.as_slice() {
        [] => Ok(None),
        [player] => Ok(Some(*player)),
        _ => Err(ResolveError::Invalid(
            "a permanent enters under the control of one player".into(),
        )),
    }
}

/// Whether the move puts cards onto the battlefield under a target player who is no legal target any more: that player
/// puts nothing there (CR 608.2b).
fn lost_its_player(cx: &Cx<'_>, to: &Destination) -> Result<bool, ResolveError> {
    let (Destination::Battlefield { under, .. }
    | Destination::BattlefieldFaceDown { under }
    | Destination::BattlefieldAttached { under, .. }
    | Destination::R6502BattlefieldAs { under, .. }) = to
    else {
        return Ok(false);
    };
    match under {
        Some(who @ Ref::Target(_)) => Ok(cx.scope.players(who)?.is_empty()),
        _ => Ok(false),
    }
}

/// Each object the reference names goes to its owner's hand or graveyard, or into its owner's library on top, on
/// the bottom or shuffled in, or onto the battlefield. Cards put into one library together are put in the order the
/// owner of the library chooses (CR 401.4), or the controller when the move says `Order::Chosen` ("in any order"), asked as an `OrderCards` per library unless there is one card, and the first
/// of them is nearest the top; a shuffle needs no order.
/// An object already where it would go stays. Moves from the battlefield carry a snapshot of the object as it was.
/// A card put onto the battlefield is one `ZoneChanged`, so what triggers on entering sees it, and an `Entered` after
/// it when the card comes in tapped or under a player other than its owner; an instant or a sorcery card stays where it
/// is (CR 304.4, 307.4). A random order is not played yet; `Caps` keeps those cards out.
#[allow(clippy::too_many_lines)]
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::Move { what, to, .. } = effect else {
        return Err(wrong_effect("Move"));
    };
    let state = cx.state();
    let objects = if lost_its_player(cx, to)? {
        Vec::new()
    } else {
        movers(
            cx,
            what,
            matches!(
                to,
                Destination::Hand | Destination::Graveyard | Destination::Library { .. }
            ),
        )?
    };
    let mut events = Vec::new();
    let mut snapshots = Vec::new();
    match to {
        Destination::Hand | Destination::Graveyard | Destination::Command => {
            for object in objects {
                let owner = object.owner();
                let there = match to {
                    Destination::Hand => Zone::Hand(owner),
                    Destination::Command => Zone::Command(owner),
                    _ => Zone::Graveyard(owner),
                };
                if object.zone() != there {
                    let (event, shot) = moved(state, object.id(), object.zone(), there);
                    events.push(event);
                    snapshots.extend(shot);
                }
            }
        }
        Destination::Library {
            order: Some(Order::Random),
            place: Place::Below(_),
        } => return unsupported("Effect.Move.Random.Below"),
        Destination::Library { place, order } => {
            let mut owners: Vec<(PlayerId, Vec<&GameObject>)> = Vec::new();
            for object in objects {
                match owners
                    .iter_mut()
                    .find(|(owner, _)| *owner == object.owner())
                {
                    Some((_, group)) => group.push(object),
                    None => owners.push((object.owner(), vec![object])),
                }
            }
            if *place == Place::Shuffled {
                for owner in shuffling(cx, what)? {
                    if !owners.iter().any(|(known, _)| *known == owner) {
                        owners.push((owner, Vec::new()));
                    }
                }
            }
            let random = *order == Some(Order::Random)
                || (!matches!(place, Place::Below(_) | Place::Shuffled)
                    && clread13_shuffled_next(cx, effect, &owners)?);
            let by = (*order == Some(Order::Chosen)).then(|| cx.controller());
            return Stop::settle(into_libraries(cx, *place, random, by, &owners));
        }
        Destination::Battlefield {
            tapped,
            under,
            transformed,
            counters,
        } => {
            let entry = Entry {
                tapped: *tapped,
                under: entering_under(cx, under.as_ref())?,
                transformed: *transformed,
                counters,
                attached_to: None,
                only: None,
                face_down: false,
                becomes: &[],
                r122_typed: &[],
                r6008_listed: None,
            };
            return Stop::settle(onto_battlefield(cx, what, &objects, &entry));
        }
        Destination::R122BattlefieldNoted { noted } => {
            let counters = super::r122_note_counters::r122_noted(cx.scope.bindings, noted);
            let entry = Entry {
                tapped: true,
                counters: &counters,
                ..Entry::plain()
            };
            return Stop::settle(onto_battlefield(cx, what, &objects, &entry));
        }
        Destination::BattlefieldFaceDown { under } => {
            let entry = Entry::face_down(entering_under(cx, under.as_ref())?);
            return Stop::settle(onto_battlefield(cx, what, &objects, &entry));
        }
        Destination::R6008FaceDownAs {
            power,
            toughness,
            rules,
            note_name,
        } => {
            let listed = Arc::new(crate::r6008_face_down::listed_definition(
                *power, *toughness, rules,
            ));
            let entry = Entry {
                r6008_listed: Some((&listed, *note_name)),
                ..Entry::face_down(None)
            };
            return Stop::settle(onto_battlefield(cx, what, &objects, &entry));
        }
        Destination::BattlefieldAttached {
            to,
            transformed,
            under,
            or_stays,
        } => {
            let host = match cx
                .scope
                .live_objects(to)?
                .into_iter()
                .find(|object| object.zone() == Zone::Battlefield)
            {
                Some(object) => Some(Host::Object(object.id())),
                None => cx
                    .scope
                    .players(to)?
                    .into_iter()
                    .find(|player| cx.state().is_alive(*player))
                    .map(Host::Player),
            };
            let entry = Entry {
                tapped: false,
                under: entering_under(cx, under.as_ref())?,
                transformed: *transformed,
                counters: &[],
                attached_to: Some(NamedHost {
                    host,
                    or_stays: *or_stays,
                }),
                only: None,
                face_down: false,
                becomes: &[],
                r122_typed: &[],
                r6008_listed: None,
            };
            return Stop::settle(onto_battlefield(cx, what, &objects, &entry));
        }
        Destination::R6502BattlefieldAs {
            becomes,
            r110_counters,
            r122_typed_counters,
            under,
            tapped,
            face_down,
        } => {
            let becomes = super::r6502_enters_as::lowered(cx, becomes)?;
            // "with X additional +1/+1 counters on it": the counters are counted as the cards move (CR 122.6).
            let mut counters = Vec::new();
            for (kind, count) in r110_counters {
                let count = u32::try_from(cx.scope.amount(count)?.max(0)).unwrap_or(u32::MAX);
                counters.push((kind.clone(), count));
            }
            let mut typed = Vec::new();
            for (filter, kind, count) in r122_typed_counters {
                let count = u32::try_from(cx.scope.amount(count)?.max(0)).unwrap_or(u32::MAX);
                typed.push((filter.clone(), kind.clone(), count));
            }
            let entry = Entry {
                under: entering_under(cx, under.as_ref())?,
                counters: &counters,
                becomes: &becomes,
                r122_typed: &typed,
                tapped: *tapped,
                face_down: *face_down,
                ..Entry::plain()
            };
            return Stop::settle(onto_battlefield(cx, what, &objects, &entry));
        }
        Destination::BattlefieldEnchanting { only } => {
            let entry = Entry {
                only: Some(only),
                ..Entry::plain()
            };
            return Stop::settle(onto_battlefield(cx, what, &objects, &entry));
        }
    }
    Ok(Run::Done {
        events,
        bound: Vec::new(),
        snapshots,
        next: Next::Sibling,
    })
}

/// How the cards of a move onto the battlefield come in.
struct Entry<'a> {
    /// Tapped.
    tapped: bool,
    /// Under this player's control; their owner's when none.
    under: Option<PlayerId>,
    /// With the back face up.
    transformed: bool,
    /// With these counters.
    counters: &'a [(CounterKind, u32)],
    /// Attached to the permanent or player the move names, when it names one.
    attached_to: Option<NamedHost>,
    /// What an Aura may enchant this way, besides what its enchant ability allows; it enchants no player then.
    only: Option<&'a Selector>,
    /// Face down (CR 708.3): a 2/2 creature with nothing else that enters with nothing its card would bring.
    face_down: bool,
    /// What it is from the moment it enters (`Destination::R6502BattlefieldAs`).
    becomes: &'a [crate::effects::Modification],
    /// Counters each card enters with only when it matches the selector (`r122_typed_counters`), counted already.
    r122_typed: &'a [(Selector, CounterKind, u32)],
    /// The characteristics a face-down card takes as it enters, and whether its name is noted on it
    /// (`Destination::R6008FaceDownAs`).
    r6008_listed: Option<(&'a Arc<mtg_cards::CardDefinition>, bool)>,
}

impl Entry<'_> {
    /// A card put onto the battlefield untapped under its owner's control, with nothing else.
    const fn plain() -> Self {
        Entry {
            tapped: false,
            under: None,
            transformed: false,
            counters: &[],
            attached_to: None,
            only: None,
            face_down: false,
            becomes: &[],
            r122_typed: &[],
            r6008_listed: None,
        }
    }

    /// A card put onto the battlefield face down under `under`, its owner when none.
    const fn face_down(under: Option<PlayerId>) -> Self {
        Entry {
            under,
            face_down: true,
            ..Entry::plain()
        }
    }
}

/// The permanent or player a move onto the battlefield attaches its cards to.
#[derive(Clone, Copy)]
struct NamedHost {
    /// The permanent on the battlefield or the player in the game, none when the reference names neither.
    host: Option<Host>,
    /// Whether an Equipment or a Fortification that may not be attached to it stays where it is.
    or_stays: bool,
}

/// How a card put onto the battlefield attached to a named permanent comes in.
enum Entering {
    /// It stays where it is.
    Stays,
    /// It enters, attached to this permanent or player, or unattached.
    Enters(Option<Host>),
}

/// What a card put onto the battlefield "attached to" a named permanent comes in as: an Aura only attached to a permanent
/// it may enchant, otherwise it stays where it is (CR 303.4g); an Equipment or a Fortification attached when it may be
/// and unattached when it may not (CR 301.5, 301.6), unless the move says that it stays then; any other card unattached.
fn attached_entry(
    state: &GameState,
    object: &GameObject,
    controller: PlayerId,
    named: NamedHost,
) -> Entering {
    match (
        attach::hosts_when_entering(state, object, controller),
        named.host,
    ) {
        (Some(_), Some(Host::Player(player))) => {
            if attach::player_hosts_when_entering(state, object, controller).contains(&player) {
                Entering::Enters(Some(Host::Player(player)))
            } else {
                Entering::Stays
            }
        }
        (Some(hosts), Some(Host::Object(host))) if hosts.contains(&host) => {
            Entering::Enters(Some(Host::Object(host)))
        }
        (Some(_), _) => Entering::Stays,
        (None, Some(Host::Object(host)))
            if attach::legal_host_entering(state, object.id(), host) =>
        {
            Entering::Enters(Some(Host::Object(host)))
        }
        (None, _) if named.or_stays => Entering::Stays,
        (None, _) => Entering::Enters(None),
    }
}

/// The state with the card `id` as it will be once it is on the battlefield: the back face when it enters transformed.
/// What it enters with (the lore counter of a Saga, the loyalty of a planeswalker, the host of an Aura) is that
/// face's (CR 712.14a).
fn as_entering(state: &GameState, id: ObjectId, transformed: bool) -> crate::faces::Faced<'_> {
    if transformed {
        state.with_face(id, Some(1))
    } else {
        crate::faces::Faced::Same(state)
    }
}

/// The cards put onto the battlefield: one `ZoneChanged` each, so what triggers on entering sees it, and an `Entered`
/// after it for a card that comes in tapped or under a player other than its owner. An Aura that is not cast enters
/// attached to a permanent its controller chooses among those it may enchant (asked unless there is one), and one with
/// nothing to enchant stays where it is (CR 303.4g). A card put there transformed comes in with its back face up, as
/// one `Transformed` after the move (CR 712.14a), and a flip card flipped, as one `Flipped` (CR 710.2); a card of any
/// other layout stays where it is.
#[allow(clippy::too_many_lines)]
fn onto_battlefield(
    cx: &Cx<'_>,
    what: &Ref,
    objects: &[&GameObject],
    entry: &Entry<'_>,
) -> Result<Run, Stop> {
    let Entry {
        tapped,
        under,
        transformed,
        counters,
        attached_to,
        only,
        face_down,
        becomes,
        r122_typed,
        r6008_listed,
    } = *entry;
    let mut made = 0u64;
    let mut questions = Questions::new(cx);
    let mut events = Vec::new();
    let mut snapshots = Vec::new();
    let mut entered = Vec::new();
    for object in objects {
        let flips = object.whole_card().layout == Layout::Flip;
        if transformed && !flips && object.whole_card().layout != Layout::Transform {
            continue;
        }
        let faced = as_entering(cx.state(), object.id(), transformed);
        let state = &*super::r6502_enters_as::as_it_enters(&faced, object, becomes);
        let Some(object) = state.object(object.id()) else {
            continue;
        };
        let spell = object.base_types().contains(CardType::Instant)
            || object.base_types().contains(CardType::Sorcery);
        // A face-down card is a 2/2 creature whatever its card is (CR 708.2a), so an instant or a sorcery enters too.
        if object.zone() == Zone::Battlefield || (spell && !face_down) {
            continue;
        }
        let controller = under.unwrap_or_else(|| object.owner());
        let host = if face_down {
            None
        } else if let Some(named) = attached_to {
            match attached_entry(state, object, controller, named) {
                Entering::Stays => continue,
                Entering::Enters(host) => host,
            }
        } else {
            match attach::hosts_when_entering(state, object, controller) {
                None => None,
                Some(hosts) => {
                    let (hosts, players) = match only {
                        Some(only) => (
                            attach::hosts_matching(state, object, controller, hosts, only),
                            Vec::new(),
                        ),
                        None => (
                            hosts,
                            attach::player_hosts_when_entering(state, object, controller),
                        ),
                    };
                    match (hosts.as_slice(), players.as_slice()) {
                        ([], []) => continue,
                        ([one], _) => Some(Host::Object(*one)),
                        ([], [one]) => Some(Host::Player(*one)),
                        ([], _) => {
                            let options =
                                players.iter().copied().map(ChoiceOption::Player).collect();
                            let at = questions.w9b_option(
                                controller,
                                options,
                                wording::ENCHANT.into(),
                            )?;
                            players.get(at).copied().map(Host::Player)
                        }
                        _ => questions
                            .cards(controller, hosts, (1, 1), wording::ENCHANT.into())?
                            .first()
                            .copied()
                            .map(Host::Object),
                    }
                }
            }
        };
        let (mut event, shot) = moved(state, object.id(), object.zone(), Zone::Battlefield);
        if face_down && let Event::ZoneChanged { cause, .. } = &mut event {
            *cause = ZoneCause::PutFaceDown { by: controller };
        }
        let since = events.len();
        events.push(event);
        if let Some((definition, note)) = r6008_listed {
            events.push(Event::R6008Listed(Box::new(
                crate::r6008_face_down::R6008Listed {
                    object: object.id(),
                    definition: Arc::clone(definition),
                    noted: note.then(|| object.whole_card().name.clone()),
                },
            )));
        }
        events.extend(super::r6502_enters_as::arriving(
            cx,
            object,
            (becomes, face_down),
            &mut made,
        ));
        snapshots.extend(shot);
        // A card that can't enter stays the object it is, and the steps after the move read it where it lies.
        if !crate::prohibit::forbidden(
            state,
            crate::prohibit::Doing::EnterBattlefield {
                object: object.id(),
            },
        ) {
            entered.push(object.id());
        }
        if transformed && flips {
            events.push(Event::Flipped {
                object: object.id(),
            });
        } else if transformed {
            events.push(Event::Transformed {
                object: object.id(),
                face: Some(1),
            });
        }
        if tapped || controller != object.owner() {
            events.push(Event::Entered {
                object: object.id(),
                tapped,
                controller,
                chosen: None,
            });
        }
        // The counters it enters with are proposed with the move too, for the new object the card becomes (CR 400.7).
        // A counter a selector names comes only to a card it matches as it will be on the battlefield (CR 614.12).
        let mut typed = Vec::new();
        if !r122_typed.is_empty() {
            let after = rul6_arrived(cx.state(), &events[since..]);
            let scope = Scope {
                state: &after,
                ..cx.scope.clone()
            };
            let arrived = ObjectRef {
                id: object.id(),
                counter: object.counter() + 1,
            };
            for (filter, kind, count) in r122_typed {
                if scope.selects(filter, arrived).map_err(Stop::from)? {
                    typed.push((kind.clone(), *count));
                }
            }
        }
        for (kind, count) in counters.iter().chain(typed.iter()) {
            if let Ok(delta) = i32::try_from(*count)
                && delta > 0
            {
                events.push(Event::CountersChanged(CountersChanged {
                    on: Target::Object(ObjectRef {
                        id: object.id(),
                        counter: object.counter() + 1,
                    }),
                    counter: kind.clone(),
                    delta,
                }));
            }
        }
        // A planeswalker comes in with its loyalty, proposed with the move so a rule that changes what enters with
        // counters can reach it (CR 306.5b).
        if !face_down {
            events.extend(loyalty::entering(state, object.id()));
            events.extend(battle::entering(state, object.id()));
            events.extend(saga::entering(state, object.id()));
        }
        events.extend(host.map(|to| to.attach(object.id())));
    }
    questions.end()?;
    Ok(Run::Done {
        events,
        bound: arrived_as(cx, what, &entered),
        snapshots,
        next: Next::Sibling,
    })
}

/// The game with one card on the battlefield as `entry`, the events of its move, puts it there: what is asked about "it"
/// as it enters is asked of the permanent, with everything that already changes it (CR 614.12).
fn rul6_arrived(state: &GameState, entry: &[Event]) -> GameState {
    let mut after = state.clone();
    for event in entry {
        if crate::fold::apply_event(&mut after, event).is_err() {
            break;
        }
    }
    after
}

/// The name that named the cards, bound again to the permanents that `entered`: a card that changes zones is a new
/// object (CR 400.7), and "that creature" in the steps after the move is the one that arrived. A name that is not the
/// reference stays as it is, and so does whatever the name held that did not enter.
fn arrived_as(cx: &Cx<'_>, what: &Ref, entered: &[ObjectId]) -> Vec<(String, Vec<Target>)> {
    // A target named again by a later step ("attached to that creature") is the permanent that arrived: the targets of
    // its specification, as they were legal when the resolution began, are bound again to the new objects.
    let (name, named) = match what {
        Ref::This => match cx.scope.refs(what) {
            Ok(named) => (RK2_ITSELF.to_owned(), named),
            Err(_) => return Vec::new(),
        },
        Ref::Bound(name) => match cx.scope.refs(what) {
            Ok(named) => (name.clone(), named),
            Err(_) => return Vec::new(),
        },
        Ref::Target(index) => {
            let name = cx.scope.legal_name(usize::from(*index));
            // The first step of a resolution has not kept them yet: the targets it names are the ones legal now.
            match cx.scope.bindings.get(&name) {
                Some(named) => (name, named.clone()),
                None => match cx.scope.refs(what) {
                    Ok(named) => (name, named),
                    Err(_) => return Vec::new(),
                },
            }
        }
        _ => return Vec::new(),
    };
    let state = cx.state();
    let renewed: Vec<Target> = named
        .iter()
        .map(|target| match *target {
            Target::Object(object)
                if entered.contains(&object.id)
                    && state
                        .object(object.id)
                        .is_some_and(|live| live.counter() == object.counter) =>
            {
                Target::Object(ObjectRef {
                    id: object.id,
                    counter: object.counter + 1,
                })
            }
            other => other,
        })
        .collect();
    if renewed == named {
        return Vec::new();
    }
    // The permanents the name follows are kept apart too, so `Arrived` of the name still finds them.
    let mut arrived = cx
        .scope
        .bindings
        .get(R4007_ARRIVED)
        .cloned()
        .unwrap_or_default();
    for target in &renewed {
        if !named.contains(target) && !arrived.contains(target) {
            arrived.push(*target);
        }
    }
    // The name still says the card: its mana value is the card's own, not that of a copy it became.
    let card = Some(named_card(&name))
        .filter(|card| matches!(what, Ref::Bound(_)) && !cx.scope.bindings.contains_key(card))
        .map(|card| (card, Vec::new()));
    [(name, renewed), (R4007_ARRIVED.to_owned(), arrived)]
        .into_iter()
        .chain(card)
        .collect()
}

/// Whether the predicate wants a card in the zones each player has for themselves: a graveyard, a hand, or either.
fn of_a_player(pred: &Pred) -> bool {
    match pred {
        Pred::In(ZoneKind::Graveyard | ZoneKind::Hand) => true,
        Pred::AnyOf(all) => all.iter().any(of_a_player),
        _ => false,
    }
}

/// The players whose library a shuffle of what the reference names shuffles though no card of theirs goes into it: the
/// owners of objects that have left (CR 701.24c), and the player whose graveyard or hand the cards come from when there
/// are none (CR 701.24d), as for "target player shuffles up to three target cards from their graveyard".
fn shuffling(cx: &Cx<'_>, what: &Ref) -> Result<Vec<PlayerId>, ResolveError> {
    let state = cx.state();
    let gone = cx.scope.objects(what)?;
    let mut owners: Vec<PlayerId> = (gone.iter())
        .filter_map(|named| state.object(named.id))
        .map(GameObject::owner)
        .collect();
    let from = match what {
        Ref::Each(selector) => Some(selector),
        Ref::Target(index) => cx.scope.target_selector(usize::from(*index)),
        _ => None,
    };
    if let Some(selector) = from {
        let named = selector.0.iter().filter_map(|pred| match pred {
            Pred::OwnedBy(who) => Some(who),
            _ => None,
        });
        if selector.0.iter().any(of_a_player) {
            for who in named {
                owners.extend(cx.scope.players(who)?);
            }
        }
        match selector.0.as_slice() {
            // "Each player shuffles their hand and graveyard into their library."
            [only] if of_a_player(only) => owners.extend(cx.scope.players(&Ref::EachPlayer)?),
            all if all.contains(&Pred::This) => {
                let own = state.object(cx.scope.source.id);
                owners.extend(own.map(GameObject::owner));
            }
            _ => {}
        }
    }
    Ok(owners)
}

/// Whether the step right after this one shuffles every library the cards go into ("then shuffles the rest into their
/// library"): the order they are put in is never seen, so nobody is asked for it.
fn clread13_shuffled_next(
    cx: &Cx<'_>,
    effect: &Effect,
    owners: &[(PlayerId, Vec<&GameObject>)],
) -> Result<bool, ResolveError> {
    let state = cx.state();
    let Some(object) = state.object(cx.resolving.object()) else {
        return Ok(false);
    };
    let Some(rules) = crate::resolve::rules_of(state, object) else {
        return Ok(false);
    };
    let (effects, modes) = (rules.effects(), &object.choices().modes);
    let position = cx.resolving.position();
    if crate::resolve::tree::effect_at(effects, modes, position) != Some(effect) {
        return Ok(false);
    }
    let Some([Effect::Shuffle { who }, ..]) = crate::resolve::tree::later(effects, modes, position)
    else {
        return Ok(false);
    };
    let shuffling = cx.scope.players(who)?;
    Ok(owners.iter().all(|(owner, _)| shuffling.contains(owner)))
}

/// The objects `what` names go on top of their owners' libraries in the order `by` puts them.
pub(super) fn cle_put_back(cx: &Cx<'_>, by: PlayerId, what: &Ref) -> Result<Run, ResolveError> {
    let mut owners: Vec<(PlayerId, Vec<&GameObject>)> = Vec::new();
    for object in movers(cx, what, true)? {
        match owners
            .iter_mut()
            .find(|(owner, _)| *owner == object.owner())
        {
            Some((_, group)) => group.push(object),
            None => owners.push((object.owner(), vec![object])),
        }
    }
    Stop::settle(into_libraries(cx, Place::Top, false, Some(by), &owners))
}

/// The events that put each owner's cards into their library at `place`.
fn into_libraries(
    cx: &Cx<'_>,
    place: Place,
    random: bool,
    by: Option<PlayerId>,
    owners: &[(PlayerId, Vec<&GameObject>)],
) -> Result<Run, Stop> {
    let state = cx.state();
    let mut questions = Questions::new(cx);
    let mut events = Vec::new();
    let mut snapshots = Vec::new();
    let mut shuffles = 0;
    for (owner, group) in owners {
        let library = Zone::Library(*owner);
        // A token ceases to exist in the library (CR 111.7): it leaves its zone but is not put in the order.
        let (cards, tokens): (Vec<&GameObject>, Vec<&GameObject>) =
            group.iter().partition(|object| object.kind().is_card());
        let mut ids: Vec<ObjectId> = cards.iter().map(|object| object.id()).collect();
        // The other cards of a merged permanent go with it as cards of their own (CR 729.3): they are among the cards
        // ordered or shuffled.
        let apart: Vec<ObjectId> = group
            .iter()
            .flat_map(|object| crate::merged::cards_apart(object))
            .collect();
        let parted = !apart.is_empty();
        ids.extend(apart);
        let drawn = random && matches!(place, Place::Bottom | Place::Top) && ids.len() > 1;
        if drawn {
            ids = shuffled(state, shuffles, ids);
            shuffles += 1;
            // On top the order is logged as a random pick, which spends the substream as a bottoming does.
            if place == Place::Top {
                events.push(Event::ChosenAtRandom { cards: ids.clone() });
            }
        } else if place != Place::Shuffled && ids.len() > 1 {
            // Their owner puts them in any order (CR 401.4) unless the effect names the player who puts them.
            ids = questions.order(by.unwrap_or(*owner), ids, wording::library_order(place))?;
        }
        let zone_of = |id: ObjectId| {
            group
                .iter()
                .find(|object| object.id() == id)
                .map(|object| object.zone())
        };
        // The first card ends up nearest the top, so a move to the top puts it last; a card already in the library
        // stays for the bottom and for a shuffle, and goes to the top again for a move to the top.
        let putting: Vec<ObjectId> = if place == Place::Top {
            ids.iter().rev().copied().collect()
        } else {
            ids.clone()
        };
        let ceasing = tokens.iter().map(|object| object.id());
        for id in putting.into_iter().chain(ceasing) {
            if let Some(zone) = zone_of(id).filter(|zone| *zone != library || place == Place::Top) {
                let (event, shot) = moved(state, id, zone, library);
                events.push(event);
                snapshots.extend(shot);
            }
        }
        match place {
            // The cards of a merged permanent arrive together, so the order is set once all of them are there.
            Place::Top if parted && ids.len() > 1 => events.push(Event::LibraryInserted {
                player: *owner,
                cards: ids,
                below: 0,
            }),
            Place::Top => {}
            Place::Bottom | Place::Below(_) if ids.is_empty() => {}
            Place::Bottom => events.push(Event::LibraryBottomed {
                player: *owner,
                cards: ids,
                random: drawn,
            }),
            Place::Below(below) => events.push(Event::LibraryInserted {
                player: *owner,
                cards: ids,
                below,
            }),
            Place::Shuffled => {
                let mut cards = state.zone(library).to_vec();
                cards.extend(ids.iter().filter(|id| zone_of(**id) != Some(library)));
                events.push(Event::LibraryShuffled {
                    player: *owner,
                    order: shuffled(state, shuffles, cards),
                });
                shuffles += 1;
            }
        }
    }
    questions.end()?;
    Ok(Run::Done {
        events,
        bound: Vec::new(),
        snapshots,
        next: Next::Sibling,
    })
}

#[cfg(test)]
mod tests {
    //! Goal: a move sends each object named to its owner's hand or graveyard or into its owner's library on top, on the bottom or shuffled in; cards put into one library together are put in the order their owner chooses, asked only when there are two or more, and the log leaves the library in exactly that order; an object already in place stays, a stale one or a spell on the stack is passed over, a move from the battlefield carries what it was, a card put onto the battlefield enters untapped or tapped under its owner or the player named while an instant or sorcery card and a permanent already there stay, a permanent that is phased out does not move at all, and an order the engine does not play is refused by name; a transforming double-faced card put onto the battlefield transformed comes in back face up as one object with the mana value of its front face, and any other card stays where it is; each other card of a merged permanent put on the bottom or shuffled in is among the cards ordered or shuffled, a token among them ceases to exist, and the log folds back to that library.
    use rstest::rstest;

    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_core::card::Supertype;

    use super::*;
    use crate::choose::{Choice, Target};
    use crate::decision::{Decision, DecisionKind};
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::resolve::{Resolving, Scope};

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    /// Seat 0 holds A, B and C, seat 1 holds D and E; the Source and a Wolf are on the battlefield of seat 0. Each library has five cards.
    fn game() -> GameState {
        let hand = |names: &[&str]| names.iter().map(|n| creature(n, 1, 1)).collect();
        state(
            vec![hand(&["A", "B", "C"]), hand(&["D", "E"])],
            vec![
                vec![creature("Source", 1, 1), creature("Wolf", 2, 2)],
                vec![],
            ],
        )
    }

    fn hand(game: &GameState, player: PlayerId) -> Vec<ObjectId> {
        game.zone(Zone::Hand(player)).to_vec()
    }

    fn library(game: &GameState, player: PlayerId) -> Vec<ObjectId> {
        game.zone(Zone::Library(player)).to_vec()
    }

    /// The effect that moves the cards bound to `cards` to `to`.
    fn moving(to: &str) -> Effect {
        let json = format!(r#"{{"Move":{{"what":{{"Bound":"cards"}},"to":{to}}}}}"#);
        serde_json::from_str(&json).unwrap()
    }

    const TOP: &str = r#"{"Library":{"place":"Top"}}"#;
    const BOTTOM: &str = r#"{"Library":{"place":"Bottom"}}"#;
    const SHUFFLED: &str = r#"{"Library":{"place":"Shuffled"}}"#;

    fn named(game: &GameState, cards: &[ObjectId]) -> Vec<Target> {
        cards
            .iter()
            .map(|id| Target::Object(game.object(*id).unwrap().reference()))
            .collect()
    }

    /// Runs the effect with `targets` bound to `cards` and `journal` as the answers given so far.
    fn run_bound(
        game: &GameState,
        targets: Vec<Target>,
        journal: Vec<(PlayerId, Choice)>,
        effect: &Effect,
    ) -> Result<Run, ResolveError> {
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let mut resolving = Resolving {
            journal,
            ..Resolving::begin(source.id())
        };
        resolving.bindings.insert("cards".into(), targets);
        let cx = Cx {
            scope: Scope {
                bindings: &resolving.bindings,
                ..Scope::announcing(game, ME, source.reference())
            },
            resolving: &resolving,
        };
        run(&cx, effect)
    }

    fn run_with(
        game: &GameState,
        cards: &[ObjectId],
        journal: Vec<(PlayerId, Choice)>,
        effect: &Effect,
    ) -> Result<Run, ResolveError> {
        run_bound(game, named(game, cards), journal, effect)
    }

    fn done(run: Run) -> (Vec<Event>, Vec<Snapshot>) {
        let Run::Done {
            events,
            bound,
            snapshots,
            next,
        } = run
        else {
            panic!("the move is done");
        };
        let onto_the_battlefield = events.iter().any(|event| {
            matches!(
                event,
                Event::ZoneChanged {
                    to: Zone::Battlefield,
                    ..
                }
            )
        });
        assert!(
            (bound.is_empty() || onto_the_battlefield) && next == Next::Sibling,
            "only cards put onto the battlefield bind their name again"
        );
        (events, snapshots)
    }

    /// What a finished move binds.
    fn bound_by(run: Run) -> Vec<(String, Vec<Target>)> {
        let Run::Done { bound, .. } = run else {
            panic!("the move is done");
        };
        bound
    }

    fn asked(run: Run) -> Decision {
        let Run::Ask(decision) = run else {
            panic!("the effect asks");
        };
        decision
    }

    fn to(object: ObjectId, from: Zone, there: Zone) -> Event {
        Event::ZoneChanged {
            object,
            from,
            to: there,
            cause: ZoneCause::Moved,
        }
    }

    /// The state after the events fold onto it.
    fn after(game: &GameState, events: &[Event]) -> GameState {
        let mut game = game.clone();
        for event in events {
            apply_event(&mut game, event).unwrap();
        }
        game
    }

    #[rstest]
    #[case::shown_as_it_goes(Zone::Hand(ME), Zone::Graveyard(ME), true)]
    #[case::shown_to_everyone(Zone::Hand(ME), Zone::Exile, true)]
    #[case::seen_by_nobody(Zone::Hand(ME), Zone::Library(ME), false)]
    #[case::read_as_it_is_there(Zone::Hand(ME), Zone::Battlefield, false)]
    #[case::revealed_from_the_library(Zone::Library(ME), Zone::Hand(ME), true)]
    fn a_card_is_known_as_it_was_unless_nobody_saw_it(
        #[case] from: Zone,
        #[case] there: Zone,
        #[case] known: bool,
    ) {
        let game = game();
        let card = hand(&game, ME)[0];
        let (event, shot) = moved(&game, card, from, there);
        assert_eq!(event, to(card, from, there));
        assert_eq!(shot.is_some(), known);
    }

    #[rstest]
    #[case::to_the_graveyard(r#""Graveyard""#)]
    #[case::the_hand_is_where_they_are(r#""Hand""#)]
    fn cards_go_to_the_hand_or_graveyard_of_their_owner(#[case] zone: &str) {
        let game = game();
        let cards = [hand(&game, ME)[0], hand(&game, FOE)[0]];
        let (events, snapshots) = done(run_with(&game, &cards, Vec::new(), &moving(zone)).unwrap());
        let expected: Vec<Event> = if zone == r#""Hand""# {
            Vec::new()
        } else {
            vec![
                to(cards[0], Zone::Hand(ME), Zone::Graveyard(ME)),
                to(cards[1], Zone::Hand(FOE), Zone::Graveyard(FOE)),
            ]
        };
        assert_eq!(events, expected);
        // What left a hidden zone is known as it was there.
        let known: Vec<_> = snapshots.iter().map(|snapshot| snapshot.id).collect();
        let moved = if expected.is_empty() {
            &[][..]
        } else {
            &cards[..]
        };
        assert_eq!(known, moved);
    }

    #[rstest]
    #[case::none(r#"{"Battlefield":{}}"#, &[])]
    #[case::one_plus_counter(r#"{"Battlefield":{"counters":[["+1/+1",1]]}}"#, &[(CounterKind::PlusOnePlusOne, 1)])]
    #[case::two_minus_counters(r#"{"Battlefield":{"counters":[["-1/-1",2]]}}"#, &[(CounterKind::MinusOneMinusOne, 2)])]
    #[case::two_kinds(r#"{"Battlefield":{"counters":[["+1/+1",1],["charge",3]]}}"#, &[(CounterKind::PlusOnePlusOne, 1), (CounterKind::Charge, 3)])]
    fn a_card_put_onto_the_battlefield_enters_with_the_counters_the_move_names(
        #[case] to: &str,
        #[case] expected: &[(CounterKind, u32)],
    ) {
        let game = game();
        let card = hand(&game, ME)[0];
        let (events, _) = done(run_with(&game, &[card], Vec::new(), &moving(to)).unwrap());
        // The counters are proposed beside the move for the object the card becomes.
        let folded = after(&game, &events);
        let permanent = folded.object(card).unwrap().permanent().unwrap();
        for (kind, count) in expected {
            assert_eq!(permanent.counters_of(kind), *count, "{kind:?}");
        }
        assert_eq!(permanent.counters().count(), expected.len());
        assert_eq!(
            events.len(),
            1 + expected.len(),
            "the move and one change of counters for each kind"
        );
    }

    #[test]
    fn a_permanent_leaves_the_battlefield_with_a_snapshot_of_what_it_was() {
        let game = game();
        let wolf = game.zone(Zone::Battlefield)[1];
        let (events, snapshots) =
            done(run_with(&game, &[wolf], Vec::new(), &moving(r#""Hand""#)).unwrap());
        assert_eq!(events, [to(wolf, Zone::Battlefield, Zone::Hand(ME))]);
        assert_eq!(snapshots.len(), 1);
        assert_eq!(snapshots[0].id, wolf);
        assert_eq!(snapshots[0].zone, Zone::Battlefield);
    }

    #[rstest]
    #[case::hand(r#""Hand""#)]
    #[case::graveyard(r#""Graveyard""#)]
    #[case::library(TOP)]
    #[case::battlefield(r#"{"Battlefield":{}}"#)]
    fn a_permanent_that_is_phased_out_does_not_move(#[case] there: &str) {
        let mut game = game();
        let wolf = game.zone(Zone::Battlefield)[1];
        apply_event(
            &mut game,
            &Event::PermanentPhasedOut {
                object: wolf,
                controller: ME,
                indirect: false,
                until: None,
                tapped: false,
                r112_visit: None,
            },
        )
        .unwrap();
        let (events, snapshots) =
            done(run_with(&game, &[wolf], Vec::new(), &moving(there)).unwrap());
        assert_eq!((events, snapshots.len()), (Vec::new(), 0));
    }

    #[test]
    fn one_card_goes_on_top_without_a_question() {
        let game = game();
        let card = hand(&game, ME)[1];
        let (events, _) = done(run_with(&game, &[card], Vec::new(), &moving(TOP)).unwrap());
        assert_eq!(events, [to(card, Zone::Hand(ME), Zone::Library(ME))]);
        let folded = after(&game, &events);
        assert_eq!(*folded.zone(Zone::Library(ME)).last().unwrap(), card);
    }

    #[test]
    fn several_cards_are_ordered_by_their_owner_and_the_first_ends_up_on_top() {
        let game = game();
        let cards = hand(&game, ME);
        let decision = asked(run_with(&game, &cards, Vec::new(), &moving(TOP)).unwrap());
        let DecisionKind::OrderCards(options) = decision.kind else {
            panic!("the cards are ordered");
        };
        assert_eq!(decision.player, ME);
        assert_eq!(options.cards, cards);
        assert_eq!(
            options.text,
            "Put the cards on top of your library in any order."
        );
        let chosen = vec![cards[2], cards[0], cards[1]];
        let journal = vec![(ME, Choice::Order(chosen.clone()))];
        let (events, _) = done(run_with(&game, &cards, journal, &moving(TOP)).unwrap());
        assert_eq!(events.len(), 3);
        let folded = after(&game, &events);
        let top: Vec<ObjectId> = folded
            .zone(Zone::Library(ME))
            .iter()
            .rev()
            .take(3)
            .copied()
            .collect();
        assert_eq!(top, chosen, "the first of the order is the top card");
        assert_eq!(folded.zone(Zone::Library(ME)).len(), 8);
    }

    #[test]
    fn several_cards_go_to_the_bottom_with_the_last_of_the_order_the_bottom_card() {
        let game = game();
        let cards = hand(&game, ME)[..2].to_vec();
        let decision = asked(run_with(&game, &cards, Vec::new(), &moving(BOTTOM)).unwrap());
        let DecisionKind::OrderCards(options) = decision.kind else {
            panic!("the cards are ordered");
        };
        assert_eq!(
            options.text,
            "Put the cards on the bottom of your library in any order."
        );
        let chosen = vec![cards[1], cards[0]];
        let journal = vec![(ME, Choice::Order(chosen.clone()))];
        let (events, _) = done(run_with(&game, &cards, journal, &moving(BOTTOM)).unwrap());
        assert_eq!(
            events.last(),
            Some(&Event::LibraryBottomed {
                player: ME,
                cards: chosen.clone(),
                random: false
            })
        );
        let low = library(&after(&game, &events), ME);
        assert_eq!(
            low[..2],
            [chosen[1], chosen[0]],
            "the last of the order is the bottom card"
        );
        assert_eq!(low.len(), 7);
        assert_eq!(low[2..], library(&game, ME)[..]);
    }

    #[rstest]
    #[case::second_from_the_top(1, 1)]
    #[case::third_from_the_top(2, 2)]
    #[case::the_whole_library_above(5, 5)]
    #[case::more_than_the_library_holds_goes_to_the_bottom(9, 5)]
    fn a_card_put_beneath_the_top_cards_lies_below_exactly_those(
        #[case] below: u32,
        #[case] above: usize,
    ) {
        let game = game();
        let card = hand(&game, ME)[0];
        let to = format!(r#"{{"Library":{{"place":{{"Below":{below}}}}}}}"#);
        let (events, _) = done(run_with(&game, &[card], Vec::new(), &moving(&to)).unwrap());
        assert_eq!(
            events.last(),
            Some(&Event::LibraryInserted {
                player: ME,
                cards: vec![card],
                below
            })
        );
        let before = library(&game, ME);
        let now = library(&after(&game, &events), ME);
        assert_eq!(now.len(), before.len() + 1);
        let at = now.len() - 1 - above;
        assert_eq!(now[at], card, "{above} cards stay above it");
        assert_eq!(now[at + 1..], before[before.len() - above..]);
        assert_eq!(now[..at], before[..before.len() - above]);
    }

    #[test]
    fn a_card_of_the_library_moves_down_and_several_cards_are_ordered_by_their_owner() {
        let game = game();
        let top_card = *game.zone(Zone::Library(ME)).last().unwrap();
        let to = r#"{"Library":{"place":{"Below":2}}}"#;
        let (events, _) = done(run_with(&game, &[top_card], Vec::new(), &moving(to)).unwrap());
        let now = library(&after(&game, &events), ME);
        assert_eq!(now.len(), 5);
        assert_eq!(now[now.len() - 3], top_card);
        let cards = hand(&game, ME)[..2].to_vec();
        let decision = asked(run_with(&game, &cards, Vec::new(), &moving(to)).unwrap());
        let DecisionKind::OrderCards(options) = decision.kind else {
            panic!("the cards are ordered");
        };
        assert_eq!(
            options.text,
            "Put the cards beneath the top 2 cards of your library in any order."
        );
        let chosen = vec![cards[1], cards[0]];
        let journal = vec![(ME, Choice::Order(chosen.clone()))];
        let (events, _) = done(run_with(&game, &cards, journal, &moving(to)).unwrap());
        let now = library(&after(&game, &events), ME);
        assert_eq!(now[now.len() - 4..now.len() - 2], [chosen[1], chosen[0]]);
    }

    #[test]
    fn a_random_order_beneath_the_top_is_refused_by_name() {
        let game = game();
        let card = hand(&game, ME)[0];
        let to = r#"{"Library":{"place":{"Below":1},"order":"Random"}}"#;
        let refused = run_with(&game, &[card], Vec::new(), &moving(to));
        assert!(
            matches!(refused, Err(ResolveError::Unsupported(name)) if name == "Effect.Move.Random.Below"),
        );
    }

    #[test]
    fn a_card_of_the_library_goes_to_the_bottom_or_the_top_of_it_without_leaving() {
        let game = game();
        let top_card = *game.zone(Zone::Library(ME)).last().unwrap();
        let (events, _) = done(run_with(&game, &[top_card], Vec::new(), &moving(BOTTOM)).unwrap());
        assert_eq!(
            events,
            [Event::LibraryBottomed {
                player: ME,
                cards: vec![top_card],
                random: false
            }]
        );
        assert_eq!(library(&after(&game, &events), ME)[0], top_card);
        let bottom_card = library(&game, ME)[0];
        let (events, _) = done(run_with(&game, &[bottom_card], Vec::new(), &moving(TOP)).unwrap());
        assert_eq!(
            events,
            [to(bottom_card, Zone::Library(ME), Zone::Library(ME))]
        );
        let folded = after(&game, &events);
        assert_eq!(*folded.zone(Zone::Library(ME)).last().unwrap(), bottom_card);
    }

    #[test]
    fn cards_shuffled_in_join_the_library_which_is_then_shuffled_without_an_order_asked() {
        let game = game();
        let cards = hand(&game, ME)[..2].to_vec();
        let (events, _) = done(run_with(&game, &cards, Vec::new(), &moving(SHUFFLED)).unwrap());
        assert_eq!(events.len(), 3);
        let Event::LibraryShuffled { player, order } = &events[2] else {
            panic!("the library is shuffled last");
        };
        assert_eq!(*player, ME);
        let mut want = [library(&game, ME), cards.clone()].concat();
        let mut got = order.clone();
        want.sort_unstable();
        got.sort_unstable();
        assert_eq!(got, want);
        let folded = after(&game, &events);
        assert_eq!(library(&folded, ME), *order);
        assert_eq!(folded.rng_index(), game.rng_index() + 1);
    }

    #[test]
    fn the_owner_is_asked_for_the_order_of_the_cards_of_each_library_in_turn() {
        let game = game();
        let cards = [hand(&game, ME), hand(&game, FOE)].concat();
        let first = asked(run_with(&game, &cards, Vec::new(), &moving(TOP)).unwrap());
        let DecisionKind::OrderCards(options) = &first.kind else {
            panic!("the cards are ordered");
        };
        assert_eq!((first.player, options.cards.as_slice()), (ME, &cards[..3]));
        let mine = vec![cards[1], cards[0], cards[2]];
        let journal = vec![(ME, Choice::Order(mine))];
        let second = asked(run_with(&game, &cards, journal.clone(), &moving(TOP)).unwrap());
        let DecisionKind::OrderCards(options) = &second.kind else {
            panic!("the cards are ordered");
        };
        assert_eq!(
            (second.player, options.cards.as_slice()),
            (FOE, &cards[3..])
        );
        let theirs = vec![cards[4], cards[3]];
        let journal = [journal, vec![(FOE, Choice::Order(theirs))]].concat();
        let (events, _) = done(run_with(&game, &cards, journal, &moving(TOP)).unwrap());
        assert_eq!(events.len(), 5);
        let folded = after(&game, &events);
        assert_eq!(folded.zone(Zone::Library(FOE)).len(), 7);
        assert_eq!(*folded.zone(Zone::Library(FOE)).last().unwrap(), cards[4]);
    }

    #[test]
    fn what_is_stale_or_named_twice_is_passed_over_and_a_spell_on_the_stack_does_not_move() {
        let mut game = game();
        let card = hand(&game, ME)[0];
        let stale = named(&game, &[card]);
        apply_event(
            &mut game,
            &Event::CardDiscarded {
                player: ME,
                object: card,
            },
        )
        .unwrap();
        let other = hand(&game, ME)[0];
        let targets = [stale, named(&game, &[other, other])].concat();
        let (events, _) =
            done(run_bound(&game, targets, Vec::new(), &moving(r#""Graveyard""#)).unwrap());
        assert_eq!(events, [to(other, Zone::Hand(ME), Zone::Graveyard(ME))]);
        // A card on the stack is a spell, which this effect leaves alone.
        let mut cast = game.clone();
        apply_event(
            &mut cast,
            &Event::SpellCast {
                player: ME,
                object: other,
                choices: crate::choose::Choices::default(),
            },
        )
        .unwrap();
        let (events, _) = done(
            run_bound(
                &cast,
                named(&cast, &[other]),
                Vec::new(),
                &moving(r#""Hand""#),
            )
            .unwrap(),
        );
        assert_eq!(events, []);
    }

    /// Seat 0 holds a basic land, seat 1 a sorcery; the Source is on the battlefield of seat 0.
    fn lands_and_a_spell() -> GameState {
        let land = CardDefinition::new("Forest")
            .with_type(CardType::Land)
            .with_supertype(Supertype::Basic);
        let sorcery = CardDefinition::new("Sorcery").with_type(CardType::Sorcery);
        state(
            vec![vec![Arc::new(land)], vec![Arc::new(sorcery)]],
            vec![vec![creature("Source", 1, 1)], vec![]],
        )
    }

    fn to_the_battlefield(object: ObjectId, from: Zone) -> Event {
        to(object, from, Zone::Battlefield)
    }

    /// The events of moving one card of seat 0's hand to the battlefield as `destination` says, with the name `nobody`
    /// bound to no one.
    fn entering(game: &GameState, card: ObjectId, destination: &str) -> Vec<Event> {
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let mut resolving = Resolving::begin(source.id());
        resolving
            .bindings
            .insert("cards".into(), named(game, &[card]));
        resolving.bindings.insert("nobody".into(), Vec::new());
        let cx = Cx {
            scope: Scope {
                bindings: &resolving.bindings,
                ..Scope::announcing(game, ME, source.reference())
            },
            resolving: &resolving,
        };
        let (events, snapshots) = done(run(&cx, &moving(destination)).unwrap());
        assert_eq!(snapshots, []);
        events
    }

    #[rstest]
    #[case::untapped_under_its_owner(r#"{"Battlefield":{}}"#, false, ME)]
    #[case::tapped_under_its_owner(r#"{"Battlefield":{"tapped":true}}"#, true, ME)]
    #[case::under_an_opponent(r#"{"Battlefield":{"under":"Opponents"}}"#, false, FOE)]
    #[case::tapped_under_an_opponent(
        r#"{"Battlefield":{"tapped":true,"under":"Opponents"}}"#,
        true,
        FOE
    )]
    #[case::under_the_controller(r#"{"Battlefield":{"under":"You"}}"#, false, ME)]
    #[case::under_no_one_it_is_the_owner(
        r#"{"Battlefield":{"under":{"Bound":"nobody"}}}"#,
        false,
        ME
    )]
    fn a_card_enters_the_battlefield_as_the_effect_says(
        #[case] destination: &str,
        #[case] tapped: bool,
        #[case] controller: PlayerId,
    ) {
        let game = game();
        let card = hand(&game, ME)[0];
        let events = entering(&game, card, destination);
        let moved = to_the_battlefield(card, Zone::Hand(ME));
        let entered = Event::Entered {
            object: card,
            tapped,
            controller,
            chosen: None,
        };
        let expected = if tapped || controller != ME {
            vec![moved, entered]
        } else {
            vec![moved]
        };
        assert_eq!(events, expected);
        let folded = after(&game, &events);
        let object = folded.object(card).unwrap();
        assert_eq!(
            (object.zone(), object.controller(), object.owner()),
            (Zone::Battlefield, controller, ME)
        );
        let permanent = object.permanent().unwrap();
        assert_eq!(permanent.tapped(), tapped);
        assert!(permanent.summoning_sick());
    }

    #[test]
    fn a_card_comes_to_the_battlefield_from_a_library_or_a_graveyard_as_from_a_hand() {
        let mut game = game();
        let from_hand = hand(&game, ME)[0];
        let from_library = *library(&game, FOE).last().unwrap();
        let discarded = hand(&game, ME)[1];
        apply_event(
            &mut game,
            &Event::CardDiscarded {
                player: ME,
                object: discarded,
            },
        )
        .unwrap();
        let cards = [from_hand, from_library, discarded];
        let (events, _) =
            done(run_with(&game, &cards, Vec::new(), &moving(r#"{"Battlefield":{}}"#)).unwrap());
        assert_eq!(
            events,
            [
                to_the_battlefield(from_hand, Zone::Hand(ME)),
                to_the_battlefield(from_library, Zone::Library(FOE)),
                to_the_battlefield(discarded, Zone::Graveyard(ME)),
            ]
        );
        let folded = after(&game, &events);
        assert_eq!(folded.object(from_library).unwrap().controller(), FOE);
    }

    #[test]
    fn an_instant_or_sorcery_card_and_a_permanent_already_there_stay_where_they_are() {
        let game = lands_and_a_spell();
        let (sorcery, on_the_field, land) = (
            hand(&game, FOE)[0],
            game.zone(Zone::Battlefield)[0],
            hand(&game, ME)[0],
        );
        let tapped = moving(r#"{"Battlefield":{"tapped":true}}"#);
        let (events, _) =
            done(run_with(&game, &[sorcery, on_the_field, land], Vec::new(), &tapped).unwrap());
        assert_eq!(
            events,
            [
                to_the_battlefield(land, Zone::Hand(ME)),
                Event::Entered {
                    object: land,
                    tapped: true,
                    controller: ME,
                    chosen: None
                }
            ]
        );
    }

    #[test]
    fn the_name_of_cards_put_onto_the_battlefield_names_the_permanents_that_arrived() {
        let game = game();
        let (first, second) = (hand(&game, ME)[0], hand(&game, ME)[1]);
        let on_the_field = game.zone(Zone::Battlefield)[0];
        let mut cards = named(&game, &[first, second, on_the_field]);
        let stale = ObjectRef {
            id: first,
            counter: 99,
        };
        cards.push(Target::Object(stale));
        let run = run_bound(&game, cards, Vec::new(), &moving(r#"{"Battlefield":{}}"#)).unwrap();
        let renewed = |id: ObjectId| {
            let live = game.object(id).unwrap();
            Target::Object(ObjectRef {
                id,
                counter: live.counter() + 1,
            })
        };
        let unmoved = Target::Object(game.object(on_the_field).unwrap().reference());
        assert_eq!(
            bound_by(run),
            [
                (
                    "cards".to_owned(),
                    vec![
                        renewed(first),
                        renewed(second),
                        unmoved,
                        Target::Object(stale)
                    ]
                ),
                (
                    R4007_ARRIVED.to_owned(),
                    vec![renewed(first), renewed(second)]
                ),
                (named_card("cards"), Vec::new())
            ],
            "what arrived is named again and kept as arrived, what stayed or was stale is not"
        );
        let stays = named(&game, &[on_the_field]);
        let run = run_bound(&game, stays, Vec::new(), &moving(r#"{"Battlefield":{}}"#)).unwrap();
        assert_eq!(
            bound_by(run),
            [],
            "nothing arrived, so the name is left alone"
        );
    }

    #[test]
    fn cards_moved_anywhere_else_keep_the_name_they_had() {
        let game = game();
        let card = hand(&game, ME)[0];
        for to in [r#""Graveyard""#, TOP, BOTTOM, SHUFFLED] {
            let run = run_with(&game, &[card], Vec::new(), &moving(to)).unwrap();
            assert_eq!(bound_by(run), [], "{to}");
        }
    }

    #[rstest]
    #[case::upright(r#"{"Battlefield":{"under":{"Target":0}}}"#)]
    #[case::face_down(r#"{"BattlefieldFaceDown":{"under":{"Target":0}}}"#)]
    fn a_card_entering_under_a_target_player_who_is_no_target_any_more_stays(#[case] to: &str) {
        let game = game();
        let card = hand(&game, ME)[0];
        let (events, _) = done(run_with(&game, &[card], Vec::new(), &moving(to)).unwrap());
        assert_eq!(events, []);
    }

    #[test]
    fn entering_under_several_players_is_refused() {
        let game = game();
        let card = hand(&game, ME)[0];
        let to = r#"{"Battlefield":{"under":"EachPlayer"}}"#;
        let refused = run_with(&game, &[card], Vec::new(), &moving(to));
        assert!(
            matches!(refused, Err(ResolveError::Invalid(_))),
            "{refused:?}"
        );
    }

    #[test]
    fn cards_put_on_top_in_a_random_order_are_logged_as_a_random_pick_before_they_move() {
        let game = game();
        let cards: Vec<ObjectId> = hand(&game, ME).into_iter().take(3).collect();
        let to = r#"{"Library":{"place":"Top","order":"Random"}}"#;
        let Ok(Run::Done { events, .. }) = run_with(&game, &cards, Vec::new(), &moving(to)) else {
            panic!("a random order on top asks nothing");
        };
        let Some(Event::ChosenAtRandom { cards: order }) = events.first() else {
            panic!("the order is drawn first: {events:?}");
        };
        let mut sorted = order.clone();
        sorted.sort_unstable();
        let mut wanted = cards.clone();
        wanted.sort_unstable();
        assert_eq!(sorted, wanted, "every card is in the order once");
        let moved: Vec<ObjectId> = events
            .iter()
            .filter_map(|event| match event {
                Event::ZoneChanged { object, .. } => Some(*object),
                _ => None,
            })
            .collect();
        let reversed: Vec<ObjectId> = order.iter().rev().copied().collect();
        assert_eq!(moved, reversed, "the first card drawn ends on top");
    }

    const RANDOM_BOTTOM: &str = r#"{"Library":{"place":"Bottom","order":"Random"}}"#;

    #[test]
    fn cards_put_on_the_bottom_in_a_random_order_ask_nothing_and_spend_a_substream() {
        let game = game();
        let cards = hand(&game, ME);
        let (events, _) =
            done(run_with(&game, &cards, Vec::new(), &moving(RANDOM_BOTTOM)).unwrap());
        let Some(Event::LibraryBottomed {
            cards: order,
            random,
            ..
        }) = events.last()
        else {
            panic!("the cards go to the bottom");
        };
        assert!(*random);
        let mut sorted = order.clone();
        sorted.sort();
        assert_eq!(sorted, cards);
        assert_eq!(*order, shuffled(&game, 0, cards.clone()));
        let folded = after(&game, &events);
        assert_eq!(folded.rng_index(), game.rng_index() + 1);
        assert_eq!(
            library(&folded, ME)[..3],
            order.iter().rev().copied().collect::<Vec<_>>()
        );
    }

    #[test]
    fn one_card_put_on_the_bottom_in_a_random_order_has_no_order_to_draw() {
        let game = game();
        let card = hand(&game, ME)[0];
        let (events, _) =
            done(run_with(&game, &[card], Vec::new(), &moving(RANDOM_BOTTOM)).unwrap());
        assert_eq!(
            events.last(),
            Some(&Event::LibraryBottomed {
                player: ME,
                cards: vec![card],
                random: false
            })
        );
        assert_eq!(after(&game, &events).rng_index(), game.rng_index());
    }

    #[test]
    fn a_random_order_is_no_matter_when_the_library_is_shuffled_after() {
        let game = game();
        let card = hand(&game, ME)[0];
        let to = r#"{"Library":{"place":"Shuffled","order":"Random"}}"#;
        assert!(run_with(&game, &[card], Vec::new(), &moving(to)).is_ok());
    }

    #[test]
    fn an_answer_the_step_cannot_use_is_a_bug() {
        let game = game();
        let cards = hand(&game, ME);
        for journal in [
            vec![(ME, Choice::Order(cards[..2].to_vec()))],
            vec![(FOE, Choice::Order(cards.clone()))],
            vec![(ME, Choice::Cards(cards.clone()))],
            vec![
                (ME, Choice::Order(cards.clone())),
                (ME, Choice::Order(cards.clone())),
            ],
        ] {
            let refused = run_with(&game, &cards, journal.clone(), &moving(TOP));
            assert!(
                matches!(refused, Err(ResolveError::Invalid(_))),
                "{journal:?}: {refused:?}"
            );
        }
    }

    #[test]
    fn another_effect_is_a_bug_in_the_dispatch() {
        let game = game();
        let draw = serde_json::from_str(r#"{"Draw":{}}"#).unwrap();
        let refused = run_with(&game, &[], Vec::new(), &draw);
        assert!(matches!(refused, Err(ResolveError::Invalid(_))));
    }

    /// A Saga costing {2}{W} on the front and a 3/3 creature on the back, of this layout.
    fn saga_card(layout: Layout) -> Arc<CardDefinition> {
        let front = CardDefinition::new("Tale")
            .with_type(mtg_core::card::CardType::Enchantment)
            .with_subtype("Saga")
            .with_mana_cost(mtg_core::mana::ManaCost::parse("{2}{W}").unwrap());
        let back = CardDefinition::new("Hero")
            .with_type(mtg_core::card::CardType::Creature)
            .with_power_toughness(3, 3);
        Arc::new(front.clone().with_faces(layout, vec![front, back]))
    }

    /// Seat 0 holds the card in its hand; the Source is on its battlefield.
    fn card_in_hand(layout: Layout) -> (GameState, ObjectId) {
        let game = state(
            vec![vec![saga_card(layout)], vec![]],
            vec![vec![creature("Source", 1, 1)], vec![]],
        );
        let id = hand(&game, ME)[0];
        (game, id)
    }

    const TRANSFORMED: &str = r#"{"Battlefield":{"transformed":true}}"#;

    #[test]
    fn a_transforming_card_put_onto_the_battlefield_transformed_comes_in_back_face_up() {
        let (game, card) = card_in_hand(Layout::Transform);
        let events = entering(&game, card, TRANSFORMED);
        // Only the move and the turning over: the lore counter of the Saga on the front is not proposed.
        assert_eq!(
            events,
            [
                to_the_battlefield(card, Zone::Hand(ME)),
                Event::Transformed {
                    object: card,
                    face: Some(1)
                }
            ]
        );
        let folded = after(&game, &events);
        let object = folded.object(card).unwrap();
        assert_eq!(object.face(), Some(1));
        assert_eq!(object.card().name, "Hero");
        assert_eq!(object.counter(), game.object(card).unwrap().counter() + 1);
        assert_eq!(object.permanent().unwrap().counters().count(), 0);
    }

    #[test]
    fn the_same_card_put_onto_the_battlefield_face_up_is_a_saga_with_a_lore_counter() {
        let (game, card) = card_in_hand(Layout::Transform);
        let events = entering(&game, card, r#"{"Battlefield":{}}"#);
        assert_eq!(events.len(), 2, "{events:?}");
        assert!(matches!(events[1], Event::CountersChanged(_)));
        assert_eq!(after(&game, &events).object(card).unwrap().face(), None);
    }

    #[test]
    fn a_flip_card_put_onto_the_battlefield_transformed_comes_in_flipped() {
        let (game, card) = card_in_hand(Layout::Flip);
        let events = entering(&game, card, TRANSFORMED);
        assert_eq!(
            events,
            [
                to_the_battlefield(card, Zone::Hand(ME)),
                Event::Flipped { object: card }
            ]
        );
        let folded = after(&game, &events);
        assert_eq!(folded.object(card).unwrap().face(), Some(1));
    }

    #[rstest]
    #[case::normal(Layout::Normal)]
    #[case::modal_double_faced(Layout::ModalDfc)]
    #[case::adventure(Layout::Adventure)]
    #[case::split(Layout::Split)]
    fn a_card_that_is_not_a_transforming_double_faced_card_stays_where_it_is(
        #[case] layout: Layout,
    ) {
        let (game, card) = card_in_hand(layout);
        assert_eq!(entering(&game, card, TRANSFORMED), []);
    }

    #[test]
    fn a_transformed_permanent_has_the_mana_value_of_its_front_face() {
        let (game, card) = card_in_hand(Layout::Transform);
        let events = entering(&game, card, TRANSFORMED);
        let folded = after(&game, &events);
        let object = folded.object(card).unwrap();
        assert_eq!(object.card().mana_value(), 0);
        assert_eq!(object.mana_value(), 3);
        // The same card face up and in the hand is its front face either way.
        assert_eq!(game.object(card).unwrap().mana_value(), 3);
    }

    #[test]
    fn a_card_that_is_not_there_to_be_moved_is_passed_over() {
        let (game, card) = card_in_hand(Layout::Transform);
        let on_the_field = game.zone(Zone::Battlefield)[0];
        let both = named(&game, &[card, on_the_field]);
        let run = run_bound(&game, both, Vec::new(), &moving(TRANSFORMED)).unwrap();
        let (events, _) = done(run);
        assert_eq!(events.len(), 2, "the card enters, the permanent stays");
    }

    /// The game with card A of seat 0 merged with the Wolf, over or under it, and the Wolf a token or a card.
    fn merged_wolf(over: bool, token: bool) -> (GameState, ObjectId, ObjectId) {
        let mut game = game();
        let (wolf, card) = (game.zone(Zone::Battlefield)[1], hand(&game, ME)[0]);
        if token {
            game.objects.get_mut(&wolf).unwrap().kind = ObjectKind::Token;
        }
        let cast = to(card, Zone::Hand(ME), Zone::Stack);
        let merged = Event::Mutated {
            object: wolf,
            spell: card,
            over,
            player: ME,
        };
        (after(&game, &[cast, merged]), wolf, card)
    }

    /// The events of the move of `cards` to `to`, each order asked answered as offered.
    fn settled(game: &GameState, cards: &[ObjectId], to: &str) -> Vec<Event> {
        let mut journal = Vec::new();
        loop {
            match run_with(game, cards, journal.clone(), &moving(to)).unwrap() {
                Run::Ask(decision) => {
                    let DecisionKind::OrderCards(options) = decision.kind else {
                        panic!("only an order is asked");
                    };
                    journal.push((decision.player, Choice::Order(options.cards)));
                }
                run => return done(run).0,
            }
        }
    }

    #[rstest]
    #[case::card_over_a_card_shuffled(SHUFFLED, true, false)]
    #[case::card_under_a_card_shuffled(SHUFFLED, false, false)]
    #[case::card_over_a_token_shuffled(SHUFFLED, true, true)]
    #[case::card_under_a_token_shuffled(SHUFFLED, false, true)]
    #[case::card_over_a_card_bottomed(BOTTOM, true, false)]
    #[case::card_under_a_token_bottomed(BOTTOM, false, true)]
    #[case::card_over_a_card_on_top(TOP, true, false)]
    #[case::card_under_a_token_on_top(TOP, false, true)]
    fn each_card_of_a_merged_permanent_put_into_the_library_is_in_it_and_a_token_is_not(
        #[case] place: &str,
        #[case] over: bool,
        #[case] token: bool,
    ) {
        let (game, wolf, card) = merged_wolf(over, token);
        let events = settled(&game, &[wolf], place);
        let folded = after(&game, &events);
        let mut moved = vec![card];
        if !token {
            moved.push(wolf);
        }
        let mut want = [library(&game, ME), moved.clone()].concat();
        let mut got = library(&folded, ME);
        want.sort_unstable();
        got.sort_unstable();
        assert_eq!(got, want);
        assert_eq!(folded.object(wolf).is_none(), token);
        assert!(!folded.zone(Zone::Battlefield).contains(&wolf));
        let mut ends: Vec<ObjectId> = match place {
            BOTTOM => library(&folded, ME)[..moved.len()].to_vec(),
            TOP => library(&folded, ME)[library(&game, ME).len()..].to_vec(),
            _ => moved.clone(),
        };
        ends.sort_unstable();
        moved.sort_unstable();
        assert_eq!(ends, moved, "the cards are where the move put them");
    }

    #[rstest]
    #[case::a_token_from_the_battlefield(Zone::Battlefield, true)]
    #[case::a_card_from_the_battlefield(Zone::Battlefield, false)]
    #[case::a_card_from_the_graveyard(Zone::Graveyard(ME), false)]
    fn a_shuffle_into_the_library_holds_the_cards_and_no_token(
        #[case] from: Zone,
        #[case] token: bool,
    ) {
        let mut game = game();
        let object = if from == Zone::Battlefield {
            game.zone(Zone::Battlefield)[1]
        } else {
            let card = hand(&game, ME)[0];
            game = after(&game, &[to(card, Zone::Hand(ME), from)]);
            card
        };
        if token {
            game.objects.get_mut(&object).unwrap().kind = ObjectKind::Token;
        }
        let events = settled(&game, &[object], SHUFFLED);
        let folded = after(&game, &events);
        let mut want = library(&game, ME);
        if !token {
            want.push(object);
        }
        let mut got = library(&folded, ME);
        want.sort_unstable();
        got.sort_unstable();
        assert_eq!(got, want);
        assert_eq!(folded.object(object).is_none(), token);
    }
}
