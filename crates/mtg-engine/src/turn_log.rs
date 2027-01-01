//! The turn's log of what was done: damage, attacks, blocks, activations and counters put, as records of references that the
//! fold appends in event order and `Pred::DidThisTurn`, `Amount::Tally` and `Amount::DamageToFromSources` read. It lives one
//! turn and is derived from events.
//!
//! A record names an object only while the object is public (a permanent, a spell, a card in a graveyard or in exile face up).
//! A hidden object leaves a record with no object: it counts, and no filter on a characteristic selects it.

use std::sync::Arc;

use mtg_cards::refs::{Pred, Ref, Selector};
use mtg_cards::value::TallyEvent;
use mtg_core::card::{CardType, CardTypes};
use mtg_core::ids::{ObjectId, PlayerId};

use crate::choose::Target;
use crate::object::{GameObject, ObjectRef};
use crate::resolve::Scope;
use crate::snapshot::Snapshot;
use crate::state::GameState;
use crate::zones::Zone;

/// One thing that was done this turn.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Record {
    /// The kind of event.
    pub(crate) event: TallyEvent,
    /// The player it counts for; none when no spell or ability caused it.
    pub(crate) player: Option<PlayerId>,
    /// The object that did it, when it is public.
    pub(crate) subject: Option<ObjectRef>,
    /// The subject as it was when the record was made, which a filter judges (CR 608.2h).
    pub(crate) shot: Option<Arc<Snapshot>>,
    /// What it was done to, when that is a player or a public object.
    pub(crate) other: Option<Target>,
    /// The object it was done to as it was when the record was made (the attacker a creature blocked).
    pub(crate) other_shot: Option<Arc<Snapshot>>,
    /// How much: the damage dealt, the counters put; 1 for the rest.
    pub(crate) amount: u32,
    /// Whether it is combat damage (CR 120.2a); false for every other kind.
    pub(crate) combat: bool,
}

impl GameState {
    /// The object as a reference when anyone may see it: on the battlefield, on the stack, in a graveyard or in exile face up.
    fn public_object(&self, id: ObjectId) -> Option<ObjectRef> {
        let object = self.source_object(id)?;
        let public = match object.zone() {
            Zone::Battlefield | Zone::Stack | Zone::Graveyard(_) | Zone::Command(_) => true,
            Zone::Exile => object.face_down().is_none(),
            _ => false,
        };
        public.then(|| object.reference())
    }

    /// Adds a record to the turn's log. Nothing is logged for an amount of nothing.
    pub(crate) fn record(
        &mut self,
        event: TallyEvent,
        player: Option<PlayerId>,
        (subject, other): (ObjectId, Option<Target>),
        amount: u32,
    ) {
        if amount == 0 {
            return;
        }
        let other = other.and_then(|target| match target {
            Target::Object(object) => self.public_object(object.id).map(Target::Object),
            player @ Target::Player(_) => Some(player),
        });
        let other_shot = match other {
            Some(Target::Object(object)) => crate::snapshot::snapshot(self, object.id),
            _ => None,
        };
        let shot = self
            .public_object(subject)
            .and_then(|_| crate::snapshot::snapshot(self, subject));
        let subject = self.public_object(subject);
        let combat = event == TallyEvent::Damaged && crate::replace::in_combat_damage(self);
        self.tallies.records.push(Record {
            event,
            player,
            subject,
            shot: shot.map(Arc::new),
            other,
            other_shot: other_shot.map(Arc::new),
            amount,
            combat,
        });
    }

    /// Records the activation of an ability that uses the stack, with its source as it was before the costs were paid: a
    /// card that exiled itself from a graveyard was activated there (CR 602.2b, 608.2h).
    pub(crate) fn clread25_record_activated(&mut self, put: &crate::abilities::PutOnStack) {
        let before = self.tallies.records.len();
        let event = TallyEvent::Activated;
        self.record(event, Some(put.controller), (put.source.id, None), 1);
        // A token that left as its own cost has no record of its own any more.
        let moved = |record: &&mut Record| {
            (record.shot.as_ref()).is_none_or(|shot| shot.counter != put.snapshot.counter)
        };
        if let Some(record) = self.tallies.records.get_mut(before).filter(moved) {
            record.shot = Some(Arc::new(put.snapshot.clone()));
        }
    }

    /// Records the activation of a mana ability like that of any other ability (CR 605.1a), except of a land that is
    /// nothing else: no card counts those, and a turn has many. A permanent sacrificed as the cost was activated as the
    /// permanent it was (CR 602.2b, 608.2h).
    pub(crate) fn cle2_record_mana_ability(&mut self, player: PlayerId, source: ObjectRef) {
        let sacrificed = (self.object(source.id).map(GameObject::reference) != Some(source))
            .then(|| {
                (self.tallies.logged.iter().rev())
                    .find(|(event, _, shot)| {
                        *event == TallyEvent::Sacrificed && shot.reference() == source
                    })
                    .map(|(_, _, shot)| Arc::clone(shot))
            })
            .flatten();
        if let Some(shot) = sacrificed {
            let before = self.tallies.records.len();
            self.record(TallyEvent::Activated, Some(player), (source.id, None), 1);
            if let Some(record) = self.tallies.records.get_mut(before) {
                record.shot = Some(shot);
            }
            return;
        }
        let source = source.id;
        let only_land = crate::characteristics::characteristics(self, source)
            .is_some_and(|chars| chars.types == CardTypes::default().with(CardType::Land));
        if !only_land {
            self.record(TallyEvent::Activated, Some(player), (source, None), 1);
        }
    }

    /// The player who controls the spell or ability that is resolving.
    pub(crate) fn resolving_controller(&self) -> Option<PlayerId> {
        let running = self.resolving()?;
        self.object(running.object)
            .map(|object| running.controlled_by(object))
    }

    /// Whether the object is the spell that was the `nth` spell cast this turn by any player, as it was cast.
    pub(crate) fn r283_nth_cast_is(&self, nth: u32, object: ObjectRef) -> bool {
        let Some(at) = usize::try_from(nth).ok().and_then(|nth| nth.checked_sub(1)) else {
            return false;
        };
        self.tallies
            .logged
            .iter()
            .filter(|(event, _, _)| *event == TallyEvent::SpellCast)
            .nth(at)
            .is_some_and(|(_, _, shot)| shot.id == object.id && shot.counter == object.counter)
    }

    /// Whether `earlier` was cast this turn before `spell`, both read from the turn's log of casts.
    pub(crate) fn r4703_cast_before(&self, earlier: ObjectRef, spell: ObjectRef) -> bool {
        let at = |wanted: ObjectRef| {
            self.tallies
                .logged
                .iter()
                .filter(|(event, _, _)| *event == TallyEvent::SpellCast)
                .position(|(_, _, shot)| shot.id == wanted.id && shot.counter == wanted.counter)
        };
        match (at(earlier), at(spell)) {
            (Some(first), Some(then)) => first < then,
            _ => false,
        }
    }

    /// The combat phase begins: "this combat" reads the records from here on.
    pub(crate) fn begin_combat_log(&mut self) {
        self.tallies.combat_from = self.tallies.records.len();
        self.tallies.r5522.combat_graved.clear();
    }
}

/// The kinds that count what they carry (damage, counters) instead of events.
const fn weighs(event: TallyEvent) -> bool {
    matches!(
        event,
        TallyEvent::Damaged
            | TallyEvent::R6100NoncombatDamaged
            | TallyEvent::DealtExcess
            | TallyEvent::CountersPut
            | TallyEvent::PlusOneCountersPut
    )
}

/// Whether the creatures that did it are counted rather than the times: always but for a filter that names one object,
/// whose times are counted ("for each time it has attacked this turn").
fn once_per_object(event: TallyEvent, filter: &Selector) -> bool {
    matches!(event, TallyEvent::Attacked | TallyEvent::Blocked)
        && !matches!(filter.0.as_slice(), [Pred::Is(_)])
}

/// Whether the kind is one of the turn's records rather than of the snapshot log.
pub(crate) const fn is_record(event: TallyEvent) -> bool {
    matches!(
        event,
        TallyEvent::Damaged
            | TallyEvent::Crewed
            | TallyEvent::R110TappedForCost
            | TallyEvent::R6100NoncombatDamaged
            | TallyEvent::Fought
            | TallyEvent::DealtExcess
            | TallyEvent::Attacked
            | TallyEvent::Blocked
            | TallyEvent::Activated
            | TallyEvent::KindActivated(_)
            | TallyEvent::R6024ActivatedTargeting
            | TallyEvent::CountersPut
            | TallyEvent::PlusOneCountersPut
    )
}

impl Scope<'_> {
    /// Whether the object did the event this turn (this combat), for the players `by` names and to what `to` names; what
    /// `to` describes by a selector is judged as it was then, so a creature the damage destroyed still counts. Of damage
    /// `combat` asks for combat damage, in any combat of the turn. An event of the snapshot log (cast, entered,
    /// sacrificed) names nothing it was done to and no combat.
    pub(crate) fn did_this_turn(
        &self,
        event: TallyEvent,
        (by, to): (Option<&Ref>, Option<&Ref>),
        combat: bool,
        object: ObjectRef,
    ) -> bool {
        let players = by.map(|who| self.players(who).unwrap_or_default());
        let described = match to {
            Some(Ref::Each(selector)) => Some(selector),
            _ => None,
        };
        let to = to
            .filter(|_| described.is_none())
            .map(|what| self.refs(what).unwrap_or_default());
        let log = &self.state.tallies;
        if to.is_none() && described.is_none() && !combat {
            let logged = log.logged.iter().any(|(kind, player, shot)| {
                *kind == event
                    && shot.reference() == object
                    && players
                        .as_ref()
                        .is_none_or(|players| players.contains(player))
            });
            if logged {
                return true;
            }
        }
        let damage = event == TallyEvent::Damaged;
        let from = if combat && !damage {
            log.combat_from
        } else {
            0
        };
        log.records[from.min(log.records.len())..]
            .iter()
            .any(|record| {
                record.event == event
                    && (record.combat || !(combat && damage))
                    && record.subject == Some(object)
                    && players.as_ref().is_none_or(|players| {
                        record
                            .player
                            .is_some_and(|player| players.contains(&player))
                    })
                    && to
                        .as_ref()
                        .is_none_or(|to| record.other.is_some_and(|other| to.contains(&other)))
                    && described.is_none_or(|kind| {
                        record
                            .other_shot
                            .as_ref()
                            .is_some_and(|shot| self.clread26_was(kind, shot))
                    })
            })
    }

    /// Whether the selector takes the object as it was when the snapshot was taken.
    fn clread26_was(&self, selector: &Selector, shot: &Snapshot) -> bool {
        let mut one = self.clone();
        one.as_was = true;
        one.snapshots.insert(0, shot);
        one.selects(selector, shot.reference()).unwrap_or(false)
    }

    /// The different sources that dealt damage this turn while one of the players controlled them, each object once; a
    /// record of a source no one could see counts on its own.
    pub(crate) fn r5502_sources_dealt_damage(&self, players: &[PlayerId]) -> i64 {
        let mut seen: Vec<ObjectRef> = Vec::new();
        let mut hidden = 0i64;
        for record in &self.state.tallies.records {
            if record.event != TallyEvent::Damaged
                || !record
                    .player
                    .is_some_and(|player| players.contains(&player))
            {
                continue;
            }
            match record.subject {
                Some(subject) if !seen.contains(&subject) => seen.push(subject),
                Some(_) => {}
                None => hidden += 1,
            }
        }
        i64::try_from(seen.len()).unwrap_or(i64::MAX) + hidden
    }

    /// The events of the kind this turn done to what `to` names by objects the filter selects, each as it was then
    /// (`Amount::TallyTo`).
    pub(crate) fn cle3_done_to(&self, event: TallyEvent, to: &[Target], filter: &Selector) -> i64 {
        self.state
            .tallies
            .records
            .iter()
            .filter(|record| {
                record.event == event && record.other.is_some_and(|other| to.contains(&other))
            })
            .filter(|record| self.dealt_as(record, filter))
            .map(|record| {
                if weighs(event) {
                    i64::from(record.amount)
                } else {
                    1
                }
            })
            .sum()
    }

    /// The most damage one source dealt this turn while one of `players` controlled it, its damage added up; a source
    /// that is not public is a source of its own for each record.
    pub(crate) fn r6008_most_damage_by_source(&self, players: &[PlayerId]) -> i64 {
        let mut totals: Vec<(ObjectRef, i64)> = Vec::new();
        let mut most = 0i64;
        for record in &self.state.tallies.records {
            if record.event != TallyEvent::Damaged
                || !record
                    .player
                    .is_some_and(|player| players.contains(&player))
            {
                continue;
            }
            let amount = i64::from(record.amount);
            let total = match record.subject {
                Some(subject) => {
                    if let Some((_, total)) = totals.iter_mut().find(|(seen, _)| *seen == subject) {
                        *total += amount;
                        *total
                    } else {
                        totals.push((subject, amount));
                        amount
                    }
                }
                None => amount,
            };
            most = most.max(total);
        }
        most
    }

    /// The most damage one source dealt to one permanent or player this turn, its hits of that recipient added up; a
    /// source or recipient that is not public counts on its own.
    pub(crate) fn r110_most_damage_to_one(&self) -> i64 {
        let mut totals: Vec<((ObjectRef, Target), i64)> = Vec::new();
        let mut most = 0i64;
        for record in &self.state.tallies.records {
            if record.event != TallyEvent::Damaged {
                continue;
            }
            let amount = i64::from(record.amount);
            let total = match (record.subject, record.other) {
                (Some(source), Some(hit)) => {
                    if let Some((_, total)) =
                        totals.iter_mut().find(|(pair, _)| *pair == (source, hit))
                    {
                        *total += amount;
                        *total
                    } else {
                        totals.push(((source, hit), amount));
                        amount
                    }
                }
                _ => amount,
            };
            most = most.max(total);
        }
        most
    }

    /// The damage dealt this turn to the players and objects named, as the objects were when it was dealt.
    pub(crate) fn g10c_damage_to(&self, to: &[Target]) -> i64 {
        self.state
            .tallies
            .records
            .iter()
            .filter(|record| {
                record.event == TallyEvent::Damaged
                    && record.other.is_some_and(|other| to.contains(&other))
            })
            .map(|record| i64::from(record.amount))
            .sum()
    }

    /// The damage dealt this turn, after prevention, to what `to` names by sources `by` selects, each as it was when it
    /// dealt the damage (`Amount::DamageToFromSources`): a source that has left or changed its name since is judged by the
    /// name it had then. A source no one could see matches an empty filter only.
    pub(crate) fn r378d_damage_to_from_sources(&self, to: &[Target], by: &Selector) -> i64 {
        self.state
            .tallies
            .records
            .iter()
            .filter(|record| {
                record.event == TallyEvent::Damaged
                    && record.other.is_some_and(|other| to.contains(&other))
            })
            .filter(|record| self.dealt_as(record, by))
            .map(|record| i64::from(record.amount))
            .sum()
    }

    /// Whether `by` selects the source of the damage as it was when it dealt it.
    fn dealt_as(&self, record: &Record, by: &Selector) -> bool {
        by.is_empty()
            || record.shot.as_ref().is_some_and(|shot| {
                let mut one = self.clone();
                one.as_was = true;
                one.snapshots.insert(0, shot);
                one.selects(by, shot.reference()).unwrap_or(false)
            })
    }

    /// The different sources `by` selects that dealt damage, or combat damage, this turn to what `to` names, each as it
    /// was then (`Amount::DamageDealers`); a source no one could see counts for each of its hits.
    pub(crate) fn damage_dealers(&self, to: &[Target], by: &Selector, combat: bool) -> i64 {
        let mut seen: Vec<ObjectRef> = Vec::new();
        let mut hidden = 0i64;
        for record in &self.state.tallies.records {
            if record.event != TallyEvent::Damaged
                || (combat && !record.combat)
                || !record.other.is_some_and(|other| to.contains(&other))
                || record.subject.is_some_and(|dealer| seen.contains(&dealer))
                || !self.dealt_as(record, by)
            {
                continue;
            }
            match record.subject {
                Some(dealer) => seen.push(dealer),
                None => hidden += 1,
            }
        }
        i64::try_from(seen.len()).unwrap_or(i64::MAX) + hidden
    }

    /// The records of the kind this turn that count for the players and whose object the filter selects: events counted,
    /// damage and counters by their amount, an attack or a block once per creature ("each creature that attacked this turn"
    /// counts a creature that attacked in two combats once).
    pub(crate) fn recorded(
        &self,
        event: TallyEvent,
        players: &[PlayerId],
        filter: &Selector,
    ) -> i64 {
        let mut scope = self.clone();
        scope.as_was = true;
        scope.snapshots.extend(
            self.state
                .tallies
                .records
                .iter()
                .filter_map(|record| record.shot.as_deref()),
        );
        let mut total = 0i64;
        let mut seen: Vec<ObjectRef> = Vec::new();
        for record in &self.state.tallies.records {
            if record.event != event
                || !record
                    .player
                    .is_some_and(|player| players.contains(&player))
            {
                continue;
            }
            let selected = filter.is_empty()
                || record.shot.as_ref().is_some_and(|shot| {
                    scope.cls3_judge_by(shot);
                    scope.selects(filter, shot.reference()).unwrap_or(false)
                });
            let again = once_per_object(event, filter)
                && record.subject.is_some_and(|subject| {
                    let known = seen.contains(&subject);
                    seen.push(subject);
                    known
                });
            if selected && !again {
                total += if weighs(event) {
                    i64::from(record.amount)
                } else {
                    1
                };
            }
        }
        total
    }

    /// Whether one of the players was attacked this turn by a creature `by` selects as it was when declared as an
    /// attacker; an attack on their planeswalker or battle names that permanent, not them.
    pub(crate) fn r5513_attacked_by(&self, players: &[PlayerId], by: &Selector) -> bool {
        let mut scope = self.clone();
        scope.as_was = true;
        scope.snapshots.extend(
            self.state
                .tallies
                .records
                .iter()
                .filter_map(|record| record.shot.as_deref()),
        );
        self.state.tallies.records.iter().any(|record| {
            record.event == TallyEvent::Attacked
                && matches!(record.other, Some(Target::Player(player)) if players.contains(&player))
                && record.shot.as_ref().is_some_and(|shot| {
                    by.is_empty() || scope.selects(by, shot.reference()).unwrap_or(false)
                })
        })
    }

    /// Whether the object blocked or was blocked this turn by a creature `with` selects as it was when the block was
    /// declared; by any creature when `with` is empty.
    pub(crate) fn r379_blocked_this_turn(&self, with: &Selector, object: ObjectRef) -> bool {
        let state = self.state;
        // Each block is judged by the snapshot of its own record, put first.
        let selects = |shot: Option<&Snapshot>| {
            with.is_empty()
                || shot.is_some_and(|shot| {
                    let mut one = self.clone();
                    one.as_was = true;
                    one.snapshots.insert(0, shot);
                    one.selects(with, shot.reference()).unwrap_or(false)
                })
        };
        state
            .tallies
            .records
            .iter()
            .filter(|record| record.event == TallyEvent::Blocked)
            .any(|record| {
                let attacker = match record.other {
                    Some(Target::Object(attacker)) => Some(attacker),
                    _ => None,
                };
                (record.subject == Some(object)
                    && attacker.is_some()
                    && selects(record.other_shot.as_deref()))
                    || (attacker == Some(object)
                        && record.subject.is_some()
                        && selects(record.shot.as_deref()))
            })
    }

    /// Whether the object dealt damage this turn to an object `to` selects as it was when the damage was dealt
    /// (`Pred::DealtDamageThisTurn`); damage to a player never counts.
    pub(crate) fn r5523_dealt_damage_this_turn(&self, to: &Selector, object: ObjectRef) -> bool {
        self.state
            .tallies
            .records
            .iter()
            .filter(|record| record.event == TallyEvent::Damaged && record.subject == Some(object))
            .filter(|record| matches!(record.other, Some(Target::Object(_))))
            .any(|record| {
                record
                    .other_shot
                    .as_ref()
                    .is_some_and(|shot| self.clread26_was(to, shot))
            })
    }
}
