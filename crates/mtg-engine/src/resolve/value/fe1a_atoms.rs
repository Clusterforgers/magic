//! The predicates over how a spell was cast, a card's place in a library, combat pairings, being targeted, the greatest
//! value of a characteristic in a group, and suspend.

use mtg_cards::keyword::Keyword;
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::value::{CastWay, StatKind};
use mtg_core::card::CardType;

use super::{ResolveError, Scope, Seen, zone_kind};
use crate::announce::payments;
use crate::choose::Target;
use crate::combat::AttackTarget;
use crate::keywords::suspend::time_counter;
use crate::keywords::{OptionalKind, keywords_of};
use crate::object::{GameObject, ObjectKind, ObjectRef};
use crate::zones::Zone;

impl Scope<'_> {
    /// What the object attacks, or was attacking as it left (CR 608.2h).
    fn mp6_attacked(&self, reference: ObjectRef, seen: &Seen<'_>) -> Option<AttackTarget> {
        let attackers = self.state.combat().attackers();
        let now = attackers.iter().find(|a| a.object() == reference.id);
        now.map(crate::combat::Attacker::target)
            .or_else(|| seen.shot.and_then(|shot| shot.attacking))
    }

    /// Whether the object attacks in the band of one of the creatures `named` names, other than that creature.
    fn l290_banded_with(&self, named: &Ref, reference: ObjectRef) -> Result<bool, ResolveError> {
        let combat = self.state.combat();
        Ok(self.objects(named)?.iter().any(|other| {
            other.id != reference.id
                && combat
                    .band_of(other.id)
                    .is_some_and(|band| band.contains(&reference.id))
        }))
    }

    /// Whether the object is blocked by one of the named objects or, with `blocks`, blocks one of them. A named object that
    /// has left the battlefield is read as it last was there (CR 608.2h): "Sacrifice this creature: Destroy target
    /// creature blocking it." still finds the blocker.
    fn fe1a_blocked(
        &self,
        named: &Ref,
        reference: ObjectRef,
        blocks: bool,
    ) -> Result<bool, ResolveError> {
        let others = self.objects(named)?;
        let named = |id| others.iter().any(|o| o.id == id);
        let combat = self.state.combat();
        let now = combat.attackers().iter().any(|attacker| {
            if blocks {
                named(attacker.object()) && attacker.blockers().contains(&reference.id)
            } else {
                attacker.object() == reference.id && attacker.blockers().iter().any(|b| named(*b))
            }
        });
        let stands = |object: &ObjectRef| {
            (self.state.object(object.id)).is_some_and(|here| {
                here.counter() == object.counter && here.zone().is_permanent_zone()
            })
        };
        Ok(now
            || stands(&reference)
                && others.iter().filter(|other| !stands(other)).any(|gone| {
                    let pair = if blocks {
                        (gone.id, reference.id)
                    } else {
                        (reference.id, gone.id)
                    };
                    combat.clread24_parted.contains(&pair)
                }))
    }

    /// Whether `seen` is an ability on the stack that the keyword `name` adds.
    fn added_by_keyword(&self, seen: &Seen<'_>, name: &str) -> bool {
        seen.card
            .and_then(GameObject::ability)
            .and_then(|ability| {
                let address = crate::abilities::AbilityRef {
                    object: ability.source().id,
                    ability: ability.index(),
                    source: ability.origin(),
                };
                let was = ability.as_it_was();
                crate::ability_reader::keyword_adding_as_it_was(self.state, address, was)
            })
            .is_some_and(|keyword| named_keyword(&keyword, name))
    }

    /// Whether the object attacks a player or a planeswalker among `who`.
    fn attacks_one_of(
        &self,
        who: &Ref,
        reference: ObjectRef,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        Ok(match self.mp6_attacked(reference, seen) {
            Some(AttackTarget::Player(player)) => self.players(who)?.contains(&player),
            Some(AttackTarget::Planeswalker(attacked)) => self
                .refs(who)?
                .iter()
                .any(|named| matches!(named, Target::Object(one) if one.id == attacked)),
            None => false,
        })
    }

    /// Whether a predicate of this module holds for the object; false for any other predicate.
    #[allow(clippy::too_many_lines)]
    pub(super) fn fe1a_pred(
        &self,
        pred: &Pred,
        reference: ObjectRef,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        Ok(match pred {
            Pred::WasCast { by, from } => {
                self.fe1a_was_cast(by.as_ref(), *from, reference, seen)?
            },
            Pred::CastWith(way) => self.cast_the_way(*way, reference, seen),
            Pred::Attacking => self.mp6_attacked(reference, seen).is_some(),
            Pred::AttackingPlayer(who) => self.attacks_one_of(who, reference, seen)?,
            Pred::AttackingPlaneswalkerOf(who) => {
                self.g13a_attacking_planeswalker_of(who, reference, seen)?
            }
            // What it was while it was in combat is what counts once it has left, whoever died with it (CR 608.2h).
            Pred::AttackingAlone => seen.shot.map_or_else(
                || self.state.combat().is_attacking_alone(reference.id),
                |shot| shot.alone && shot.attacking.is_some(),
            ),
            Pred::Clread22BlockingAlone => seen.shot.map_or_else(
                || self.state.combat().is_blocking_alone(reference.id),
                |shot| shot.alone && shot.blocking,
            ),
            Pred::AttackingPlayerOrPlaneswalker(who) => {
                self.g13d_attacking_player_or_planeswalker(who, reference, seen)?
            }
            Pred::AttackingBattle => self.rmt8_attacking_battle(reference)?,
            Pred::Blocking => seen.shot.map_or_else(
                || self.state.combat().is_blocking(reference.id),
                |shot| shot.blocking,
            ),
            Pred::Unblocked => self.state.combat().is_unblocked(self.state, reference.id),
            Pred::Blocked => self.state.combat().is_blocked(reference.id),
            Pred::TopOfLibrary => self.fe1a_library_end(reference, seen, true),
            Pred::BottomOfLibrary => self.fe1a_library_end(reference, seen, false),
            Pred::TopOfGraveyard => {
                matches!(seen.zone, Zone::Graveyard(_))
                    && self.state.zone(seen.zone).last() == Some(&reference.id)
            }
            Pred::Clread19BottomOfGraveyard => {
                matches!(seen.zone, Zone::Graveyard(_))
                    && self.state.zone(seen.zone).first() == Some(&reference.id)
            }
            Pred::TopCreatureOfGraveyard => self.top_creature_of_graveyard(reference, seen)?,
            Pred::R4700TopOfGraveyard { .. } => self.r4700_top(reference, seen, pred)?,
            Pred::BandedWith(named) => self.l290_banded_with(named, reference)?,
            Pred::BlockedBy(named) => self.fe1a_blocked(named, reference, false)?,
            Pred::BlockedThisTurnBy(named) => {
                self.r378_blocked_this_turn_by(named, reference, 0)?
            }
            Pred::Ce6BlockedThisCombatBy(named) => {
                let from = self.state.tallies.combat_from;
                self.r378_blocked_this_turn_by(named, reference, from)?
            }
            Pred::Ce6PlayedBy(by) => {
                let land = self
                    .ce6_land_played
                    .filter(|(land, _)| *land == reference.id);
                match land {
                    Some((_, player)) => self.players(by)?.contains(&player),
                    None => self.fe1a_was_cast(Some(by), None, reference, seen)?,
                }
            }
            Pred::CastBefore(named) => self.r4703_cast_before(named, reference)?,
            Pred::Blocks(named) => self.fe1a_blocked(named, reference, true)?,
            Pred::TargetedBy(named) => self.fe1a_targeted_by(named, reference)?,
            Pred::Lc4PaidWith(named) => self.lc4_paid_with(named, reference, seen)?,
            Pred::R113CopyOf(named) => self.r113_copy_of(named, reference)?,
            Pred::TargetsOnlyOnePermanentOrPlayer => self
                .r114_stack_choices(reference, seen)
                .is_some_and(|choices| {
                    let mut targets = choices.targets.iter().flatten();
                    targets.next().is_some_and(|only| {
                        targets.all(|other| other == only)
                            && match only {
                                crate::choose::Target::Player(_) => true,
                                crate::choose::Target::Object(named) => {
                                    (self.state.object(named.id)).is_some_and(|object| {
                                        object.counter() == named.counter
                                            && object.zone() == Zone::Battlefield
                                    })
                                }
                            }
                    })
                }),
            Pred::SingleTarget => {
                self.r114_stack_choices(reference, seen)
                    .is_some_and(|choices| choices.targets.iter().flatten().count() == 1)
            }
            Pred::Kicked => Self::fe1a_cast_object(seen).is_some_and(|card| {
                let paid = self.paid_as_it_was(reference, card);
                crate::announce::kicked(card.cast_card(), paid, card.choices())
            }),
            Pred::AdditionalCostPaid => Self::fe1a_cast_object(seen).is_some_and(|card| {
                let paid = self.paid_as_it_was(reference, card);
                payments(card.cast_card(), paid, OptionalKind::Additional)
                    + payments(card.cast_card(), paid, OptionalKind::Gift)
                    > 0
            }),
            Pred::GreatestAmong { stat, group } => self.fe1a_greatest(*stat, group, seen, false)?,
            // Like `HasKeyword`, an object that changed zones has the keywords its snapshot holds.
            // A macro keyword ("with modular") is named by its own table name, as players read it.
            // An ability on the stack has no keywords: the keyword that adds it names it ("a backup ability").
            Pred::HasKeywordNamed(name) if seen.card.is_some_and(|c| c.ability().is_some()) => {
                self.added_by_keyword(seen, name)
            }
            Pred::HasKeywordNamed(name) => match seen.keywords {
                Some(held) => held.iter().any(|keyword| named_keyword(keyword, name)),
                None => seen.card.is_some_and(|card| {
                    keywords_of(self.state, card.id())
                        .iter()
                        .any(|keyword| named_keyword(keyword, name))
                }),
            },
            Pred::R113HasWay(way) => seen.card.is_some_and(|card| {
                crate::ability_reader::abilities_of(self.state, card.id())
                    .iter()
                    .any(|(_, ability)| {
                        matches!(&**ability, mtg_cards::ability::Ability::AltCast { way: found, .. } if found == way)
                    })
            }),
            Pred::LeastAmong { stat, group } => self.fe1a_greatest(*stat, group, seen, true)?,
            Pred::Suspended => {
                seen.zone == Zone::Exile
                    && seen.card.is_some_and(|card| {
                        card.card_counters_of(&time_counter()) > 0
                            && keywords_of(self.state, card.id())
                                .iter()
                                .any(|keyword| matches!(keyword, Keyword::Suspend { .. }))
                    })
            }
            _ => false,
        })
    }

    /// Whether the object was cast this turn before one of the spells `named` names (`Pred::CastBefore`).
    fn r4703_cast_before(&self, named: &Ref, reference: ObjectRef) -> Result<bool, ResolveError> {
        Ok(self
            .refs(named)?
            .into_iter()
            .filter_map(crate::choose::Target::object)
            .any(|spell| self.state.r4703_cast_before(reference, spell)))
    }

    /// Whether a creature the reference names blocked the object this turn, read from the turn's log of blocks; the
    /// blocker counts as it was named, even if it has left the battlefield since.
    fn r378_blocked_this_turn_by(
        &self,
        named: &Ref,
        reference: ObjectRef,
        from: usize,
    ) -> Result<bool, ResolveError> {
        let blockers: Vec<ObjectRef> = self
            .refs(named)?
            .into_iter()
            .filter_map(crate::choose::Target::object)
            .collect();
        Ok(self.state.tallies.records.iter().skip(from).any(|record| {
            record.event == mtg_cards::value::TallyEvent::Blocked
                && record.other == Some(crate::choose::Target::Object(reference))
                && record
                    .subject
                    .is_some_and(|blocker| blockers.iter().any(|b| b.id == blocker.id))
        }))
    }

    /// The card of a spell on the stack or of a permanent, the only objects that were cast.
    pub(super) fn fe1a_cast_object<'s>(seen: &Seen<'s>) -> Option<&'s GameObject> {
        seen.card.filter(|_| {
            seen.zone == Zone::Battlefield
                || (seen.zone == Zone::Stack && seen.kind != ObjectKind::Ability)
        })
    }

    /// Whether the object was cast this way: the spell being announced the way its choices name ("Dash costs you pay cost
    /// {2} less"), and one that is no longer the object that was named the way its snapshot holds.
    fn cast_the_way(&self, way: CastWay, reference: ObjectRef, seen: &Seen<'_>) -> bool {
        if let (Some((spell, _)), Some(cast)) = (self.casting, self.cast_targets.as_ref())
            && spell == reference.id
        {
            return cast.choices.way == Some(way);
        }
        Self::fe1a_cast_object(seen).is_some_and(|card| {
            let held = self.snapshot_of(reference).map(|shot| shot.way);
            held.unwrap_or_else(|| card.cast_way()) == Some(way)
        })
    }

    /// The optional costs paid for the object: those announced while it is being cast ("The first kicked spell you cast each
    /// turn costs {1} less to cast"), and those its snapshot holds once it is no longer the object that was named.
    fn paid_as_it_was<'s>(&'s self, reference: ObjectRef, card: &'s GameObject) -> &'s [usize] {
        if let (Some((spell, _)), Some(cast)) = (self.casting, self.cast_targets.as_ref())
            && spell == reference.id
        {
            return &cast.choices.optional_costs;
        }
        self.snapshot_of(reference)
            .map_or_else(|| card.paid_costs(), |shot| shot.paid.as_slice())
    }

    /// Whether the object was cast by a player `by` names (anyone when absent) from a zone of the kind `from` (anywhere when absent).
    fn fe1a_was_cast(
        &self,
        by: Option<&Ref>,
        from: Option<ZoneKind>,
        reference: ObjectRef,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        // A spell that moved itself as it resolves ("Exile ~. If you cast this spell ...") was cast all the same.
        let moved = seen.card.filter(|card| {
            reference.id == self.source.id
                && reference.counter == card.counter()
                && self.moved_itself(card)
        });
        let Some(card) = moved.or_else(|| Self::fe1a_cast_object(seen)) else {
            return Ok(false);
        };
        // A spell still being announced has not left the zone it is cast from.
        let record = match (self.snapshot_of(reference), self.casting) {
            _ if moved.is_some() => (self.snapshots.iter().rev())
                .find(|left| left.id == reference.id && left.zone == Zone::Stack)
                .and_then(|left| left.cast.map(|cast| (cast.from, cast.by))),
            (Some(shot), _) => shot.cast.map(|cast| (cast.from, cast.by)),
            (None, Some((cast, caster))) if cast == card.id() => {
                Some((zone_kind(card.zone()), caster))
            }
            _ => card.cast_record(),
        };
        let Some((cast_from, caster)) = record else {
            return Ok(false);
        };
        if from.is_some_and(|zone| zone != cast_from) {
            return Ok(false);
        }
        match by {
            // "If you cast it from your hand": the hand is the caster's own, and a card lies in no hand but its owner's.
            Some(_) if from == Some(ZoneKind::Hand) && card.owner() != caster => Ok(false),
            Some(named) => Ok(self.players(named)?.contains(&caster)),
            None => Ok(true),
        }
    }

    /// Whether the object is the top (or the bottom) card of the library it lies in.
    fn fe1a_library_end(&self, reference: ObjectRef, seen: &Seen<'_>, top: bool) -> bool {
        let Zone::Library(_) = seen.zone else {
            return false;
        };
        let cards = self.state.zone(seen.zone);
        let end = if top { cards.last() } else { cards.first() };
        end == Some(&reference.id)
    }

    /// Whether the object is the topmost creature card of the graveyard it is in.
    fn top_creature_of_graveyard(
        &self,
        reference: ObjectRef,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        if !matches!(seen.zone, Zone::Graveyard(_)) {
            return Ok(false);
        }
        let creature = Selector(vec![Pred::Type(CardType::Creature)]);
        for id in self.state.zone(seen.zone).iter().rev() {
            let Some(object) = self.state.object(*id) else {
                continue;
            };
            if self.selects(&creature, object.reference())? {
                return Ok(*id == reference.id);
            }
        }
        Ok(false)
    }

    /// Whether the card is among the topmost `count` cards of its owner's graveyard that `among` selects.
    fn r4700_top(
        &self,
        reference: ObjectRef,
        seen: &Seen<'_>,
        pred: &Pred,
    ) -> Result<bool, ResolveError> {
        let Pred::R4700TopOfGraveyard { among, count } = pred else {
            return Ok(false);
        };
        if !matches!(seen.zone, Zone::Graveyard(_)) {
            return Ok(false);
        }
        let mut left = *count;
        for id in self.state.zone(seen.zone).iter().rev() {
            if left == 0 {
                break;
            }
            let Some(object) = self.state.object(*id) else {
                continue;
            };
            if self.selects(among, object.reference())? {
                if *id == reference.id {
                    return Ok(true);
                }
                left -= 1;
            }
        }
        Ok(false)
    }

    /// Whether the creature attacks a planeswalker one of the players the reference names controls.
    /// Whether the creature attacks a battle (CR 506.2): the permanent it attacks is a battle as the game is now.
    fn rmt8_attacking_battle(&self, reference: ObjectRef) -> Result<bool, ResolveError> {
        let battle = Selector(vec![Pred::Type(CardType::Battle)]);
        for a in self.state.combat().attackers() {
            let AttackTarget::Planeswalker(attacked) = a.target() else {
                continue;
            };
            if a.object() == reference.id
                && let Some(object) = self.state.object(attacked)
                && self.selects(&battle, object.reference())?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn g13a_attacking_planeswalker_of(
        &self,
        who: &Ref,
        reference: ObjectRef,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        let Some(AttackTarget::Planeswalker(attacked)) = self.mp6_attacked(reference, seen) else {
            return Ok(false);
        };
        let Some(object) = self.state.object(attacked) else {
            return Ok(false);
        };
        let controller = crate::characteristics::controller_of_object(self.state, object);
        Ok(self.players(who)?.contains(&controller)
            && self.selects(
                &Selector(vec![Pred::Type(CardType::Planeswalker)]),
                object.reference(),
            )?)
    }

    /// Whether the creature attacks one of the players the reference names, or a planeswalker one of them controls. A
    /// battle is attacked through its protector, not its controller (CR 506.2), so it does not count.
    fn g13d_attacking_player_or_planeswalker(
        &self,
        who: &Ref,
        reference: ObjectRef,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        if let Some(AttackTarget::Player(player)) = self.mp6_attacked(reference, seen) {
            return Ok(self.players(who)?.contains(&player));
        }
        self.g13a_attacking_planeswalker_of(who, reference, seen)
    }

    /// Whether the object is a target of a spell or ability on the stack that the reference names.
    /// Whether the object is a spell whose announced cost picked one of the objects `named` names (`Pred::Lc4PaidWith`):
    /// "becomes tapped to pay a teamwork cost".
    fn lc4_paid_with(
        &self,
        named: &Ref,
        reference: ObjectRef,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        let Some(choices) = self.r114_stack_choices(reference, seen) else {
            return Ok(false);
        };
        let paid: Vec<_> = choices.cost_picks().iter().flatten().copied().collect();
        Ok(self
            .objects(named)?
            .iter()
            .any(|object| paid.contains(&object.id)))
    }

    fn fe1a_targeted_by(&self, named: &Ref, reference: ObjectRef) -> Result<bool, ResolveError> {
        let left = &self.state.tallies.left_spells;
        Ok(self.objects(named)?.into_iter().any(|source| {
            // A spell that has left the stack is read as it last was there (CR 608.2h).
            self.state
                .object(source.id)
                .filter(|object| object.counter() == source.counter && object.zone() == Zone::Stack)
                .map(crate::object::GameObject::choices)
                .or_else(|| {
                    let kept = left.iter().rev().find(|kept| kept.of == source);
                    kept.map(|kept| &kept.choices)
                })
                .is_some_and(|choices| choices.targeted_objects().contains(&reference))
        }))
    }

    /// Whether the object is a copy on the stack of one of the spells or abilities `named` names (CR 707.10).
    fn r113_copy_of(&self, named: &Ref, reference: ObjectRef) -> Result<bool, ResolveError> {
        let Some(of) = self
            .state
            .object(reference.id)
            .filter(|object| object.zone() == Zone::Stack)
            .and_then(crate::object::GameObject::copied_from)
        else {
            return Ok(false);
        };
        Ok(self
            .objects(named)?
            .iter()
            .any(|original| original.id == of.id))
    }

    /// Whether no object the group selector matches has more (or, with `least`, less) of the characteristic than the object.
    fn fe1a_greatest(
        &self,
        stat: StatKind,
        group: &Selector,
        seen: &Seen<'_>,
        least: bool,
    ) -> Result<bool, ResolveError> {
        let Some(mine) = Self::stat(seen, stat) else {
            return Ok(false);
        };
        for other in self.matching(group)? {
            let theirs = self.seen(other).and_then(|held| Self::stat(&held, stat));
            if theirs.is_some_and(|value| if least { value < mine } else { value > mine }) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// Whether the keyword goes by the name: Scryfall's spelling, or a macro keyword's own name (`Modular`). A variant counts
/// as its keyword: hexproof from a quality is hexproof (CR 702.11), and "partner with" is partner (CR 702.124).
fn named_keyword(keyword: &Keyword, name: &str) -> bool {
    keyword.name() == name
        || matches!(
            (keyword, name),
            (Keyword::HexproofFrom(_), "Hexproof") | (Keyword::PartnerWith(_), "Partner")
        )
        || matches!(keyword, Keyword::Macro { .. }) && keyword.shown_name() == name
}
