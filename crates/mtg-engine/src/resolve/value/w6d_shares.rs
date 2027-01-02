//! The predicates that compare an object with the objects a reference names (a name, a card type or a color in common,
//! read from the last known information of one that left) and those of its own state: {X} in its cost, goaded, and the
//! permanents attached to it.

use crate::zones::Zone;
use mtg_cards::definition::Layout;
use mtg_cards::refs::{Pred, Ref, Selector};
use mtg_core::card::{CardType, Subtype};
use mtg_core::color::Color;
use mtg_core::ids::ObjectId;
use mtg_core::mana::ManaSymbol;

use super::{ResolveError, Scope, Seen};
use crate::characteristics::{goaded_by, goaders};
use crate::object::ObjectRef;
use crate::object::{GameObject, ObjectKind};

/// The basic land types (CR 205.3i).
const R117_BASIC_LAND_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// Every card type, in the order of the comprehensive rules.
const W6D_TYPES: [CardType; 9] = [
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Instant,
    CardType::Kindred,
    CardType::Land,
    CardType::Planeswalker,
    CardType::Sorcery,
];

/// Every name the object was seen with: both halves' of a split card that is no single half (CR 709.4a), else its one;
/// none while it lies face down.
pub(super) fn rul6_names(seen: &Seen<'_>) -> Vec<String> {
    let Some(card) = seen.face_up() else {
        return Vec::new();
    };
    if card.names().nth(1).is_none() {
        return vec![seen.chars.name_for(&card.rules_name())];
    }
    card.names().map(|name| seen.chars.name_for(name)).collect()
}

impl Scope<'_> {
    /// Whether a predicate of this module holds for the object; false for any other predicate.
    pub(super) fn w6d_pred(
        &self,
        pred: &Pred,
        reference: ObjectRef,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        // `Ref::Candidate` alone names the object an enclosing `Pred::Test` judges ("two cards that share a color").
        if self.candidate.get().is_some()
            && matches!(
                pred,
                Pred::SharesName(Ref::Candidate)
                    | Pred::SharesType(Ref::Candidate)
                    | Pred::SharesColor(Ref::Candidate)
                    | Pred::SharesManaValue(Ref::Candidate)
                    | Pred::SharesTypeOf {
                        with: Ref::Candidate,
                        ..
                    }
            )
        {
            return self.g9a_w6d_pred(pred, seen);
        }
        // Else the objects a share names are read with the tested object as `Ref::Candidate`: "a card in its controller's
        // graveyard".
        let before = self.candidate.replace(Some(reference));
        let held = self.g9a_w6d_pred(pred, seen);
        self.candidate.set(before);
        held
    }

    fn g9a_w6d_pred(&self, pred: &Pred, seen: &Seen<'_>) -> Result<bool, ResolveError> {
        Ok(match pred {
            Pred::SharesName(named) => self.w6d_shares_name(named, seen)?,
            Pred::SharesType(named) => self.w6d_shares_type(named, seen)?,
            Pred::SharesTypeOf { with, types } => {
                self.w6d_any_named(with, seen, |mine, theirs| {
                    types.iter().any(|card_type| {
                        mine.chars.types.contains(*card_type)
                            && theirs.chars.types.contains(*card_type)
                    })
                })?
            }
            Pred::SharesColor(named) => self.w6d_shares_color(named, seen)?,
            Pred::R117SharesBasicLandType(named) => {
                // Each object as the layers leave it now: a land type an effect gave counts, one it replaced does not.
                let basics = |id: ObjectId| -> Vec<&str> {
                    let (Some(object), Some(chars)) = (
                        self.state.object(id),
                        crate::characteristics::characteristics(self.state, id),
                    ) else {
                        return Vec::new();
                    };
                    R117_BASIC_LAND_TYPES
                        .into_iter()
                        .filter(|basic| {
                            chars
                                .has_subtype(&object.card().subtypes, &Subtype((*basic).to_owned()))
                        })
                        .collect()
                };
                let mine = self
                    .candidate
                    .get()
                    .map_or_else(Vec::new, |land| basics(land.id));
                !mine.is_empty()
                    && self
                        .objects(named)?
                        .into_iter()
                        .any(|other| basics(other.id).iter().any(|basic| mine.contains(basic)))
            }
            Pred::SharesManaValue(named) => self.w6d_any_named(named, seen, |mine, theirs| {
                let value = |seen: &Seen<'_>| seen.mana_value();
                value(mine).is_some() && value(mine) == value(theirs)
            })?,
            Pred::XInCost => Self::w6d_x_in_cost(seen),
            Pred::PhyrexianInCost => Self::r407_phyrexian_in_cost(seen),
            Pred::R6008PaidBySpent => self.r6008_paid_by_spent(seen),
            Pred::GenericCost(n) => Self::generic_cost(*n, seen),
            Pred::Goaded => self.w6d_goaded(seen),
            Pred::HasAttached(attached) => self.w6d_has_attached(attached, seen)?,
            Pred::AttachedTo(host) => self.w6d_attached_to(host, seen)?,
            _ => false,
        })
    }

    /// Whether one of the objects the reference names, as it is or as it last existed, stands in `relation` to `seen`.
    fn w6d_any_named(
        &self,
        named: &Ref,
        seen: &Seen<'_>,
        relation: impl Fn(&Seen<'_>, &Seen<'_>) -> bool,
    ) -> Result<bool, ResolveError> {
        Ok(self
            .objects(named)?
            .into_iter()
            .filter_map(|other| self.seen(other))
            .any(|theirs| relation(seen, &theirs)))
    }

    /// The names of the objects the reference names, as they are or as they last existed.
    pub(crate) fn names_of(&self, named: &Ref) -> Result<Vec<String>, ResolveError> {
        Ok(self
            .objects(named)?
            .into_iter()
            .filter_map(|other| self.seen(other))
            .flat_map(|seen| rul6_names(&seen))
            .collect())
    }

    /// The colors of the objects the reference names, as they are or as they last existed, each once.
    pub(crate) fn clread22_colors_of(&self, named: &Ref) -> Result<Vec<Color>, ResolveError> {
        let mut colors = Vec::new();
        for object in self.objects(named)? {
            let Some(seen) = self.seen(object) else {
                continue;
            };
            for color in seen.chars.colors.iter() {
                if !colors.contains(&color) {
                    colors.push(color);
                }
            }
        }
        Ok(colors)
    }

    /// Whether the object has the name of one of the objects the reference names.
    fn w6d_shares_name(&self, named: &Ref, seen: &Seen<'_>) -> Result<bool, ResolveError> {
        self.w6d_any_named(named, seen, |mine, theirs| {
            let (my_names, their_names) = (rul6_names(mine), rul6_names(theirs));
            my_names.iter().any(|my_name| {
                their_names.iter().any(|their_name| {
                    crate::r2013_names::r2013_share(
                        self.state,
                        (Some(my_name), mine.chars.r2013_names.all()),
                        (Some(their_name), theirs.chars.r2013_names.all()),
                    )
                })
            })
        })
    }

    /// Whether the object shares a card type with one of the objects the reference names.
    fn w6d_shares_type(&self, named: &Ref, seen: &Seen<'_>) -> Result<bool, ResolveError> {
        self.w6d_any_named(named, seen, |mine, theirs| {
            W6D_TYPES.iter().any(|card_type| {
                mine.chars.types.contains(*card_type) && theirs.chars.types.contains(*card_type)
            })
        })
    }

    /// Whether the object shares a color with one of the objects the reference names.
    fn w6d_shares_color(&self, named: &Ref, seen: &Seen<'_>) -> Result<bool, ResolveError> {
        self.w6d_any_named(named, seen, |mine, theirs| {
            mine.chars
                .colors
                .iter()
                .any(|color| theirs.chars.colors.contains(color))
        })
    }

    /// Whether the object has {X} in its mana cost: a face-down one has no mana cost (CR 708.2a).
    fn w6d_x_in_cost(seen: &Seen<'_>) -> bool {
        // An activated ability on the stack has {X} in its activation cost when a mana part of it does (CR 107.3).
        if let Some(ability) = seen.card.filter(|card| card.kind() == ObjectKind::Ability) {
            return crate::r6104_activation_facts::r112_x_in_activation_cost(ability);
        }
        // A split card off the stack has the mana costs of both halves (CR 709.4b).
        seen.face_up().is_some_and(|card| {
            card.x_in_cost > 0
                || card.layout == Layout::Split
                    && seen.zone != Zone::Stack
                    && card.each_face().any(|half| half.x_in_cost > 0)
        })
    }

    /// Whether the object's mana cost holds a Phyrexian symbol (CR 107.4f); a face-down object has no cost.
    /// "whose mana cost could be paid by some amount of, or all of, the mana you spent on {X}": the mana of the resolving
    /// ability.
    fn r6008_paid_by_spent(&self, seen: &Seen<'_>) -> bool {
        let spent = self.mana_spent();
        seen.face_up()
            .and_then(|_| seen.mana_cost())
            .is_some_and(|cost| crate::r6008_face_down::paid_by(cost, &spent))
    }

    fn r407_phyrexian_in_cost(seen: &Seen<'_>) -> bool {
        seen.face_up()
            .and_then(|_| seen.mana_cost())
            .is_some_and(|cost| {
                cost.symbols().iter().any(|symbol| {
                    matches!(
                        symbol,
                        ManaSymbol::Phyrexian(_)
                            | ManaSymbol::HybridPhyrexian(..)
                            | ManaSymbol::ColorlessPhyrexian
                    )
                })
            })
    }

    /// Whether the object's mana cost is exactly `n` generic mana.
    fn generic_cost(n: u32, seen: &Seen<'_>) -> bool {
        // An {X} is a symbol of the cost, whatever it stands for.
        seen.face_up().is_some_and(|card| card.x_in_cost == 0)
            && seen.mana_cost().is_some_and(|cost| cost.is_generic_only(n))
    }

    /// Whether the object is a creature on the battlefield that some player goads.
    fn w6d_goaded(&self, seen: &Seen<'_>) -> bool {
        seen.card.is_some_and(|card| {
            seen.zone == Zone::Battlefield
                && seen.chars.types.contains(CardType::Creature)
                && match self.layered {
                    // While the layers are worked out, the goad effects that have applied so far.
                    Some(view) => view
                        .get(card.id())
                        .is_some_and(|held| goaders(held).next().is_some()),
                    None => !goaded_by(self.state, card.id()).is_empty(),
                }
        })
    }

    /// Whether the object is a permanent on the battlefield attached to one of the objects the reference names, or to one
    /// of the players it names; a card in a graveyard is one that was attached to a host that has left ("Aura cards that
    /// were attached to it").
    fn w6d_attached_to(&self, host: &Ref, seen: &Seen<'_>) -> Result<bool, ResolveError> {
        let in_graveyard =
            matches!(seen.zone, Zone::Graveyard(_)) && seen.kind == crate::object::ObjectKind::Card;
        let Some(card) = seen
            .card
            .filter(|_| seen.zone == Zone::Battlefield || in_graveyard)
        else {
            return Ok(false);
        };
        let named = self.objects(host)?;
        // A host that has left the battlefield is judged as it last existed (CR 608.2h): "an Equipment that was attached
        // to ~" after ~ was sacrificed, though the Equipment has since become unattached (CR 704.5n).
        let held_as_it_left = named.iter().any(|named| {
            self.state.object(named.id).is_none_or(|live| {
                live.counter() != named.counter || live.zone() != Zone::Battlefield
            }) && self.snapshots.iter().any(|shot| {
                shot.id == named.id
                    && shot.counter == named.counter
                    && shot.zone == Zone::Battlefield
                    && shot.attachments.contains(&card.id())
            })
        });
        if held_as_it_left || in_graveyard {
            return Ok(held_as_it_left);
        }
        let Some(attached_to) = self.state.host_of(card.id()) else {
            // An Aura that enchants a player is attached to that player.
            return Ok(match self.state.player_host_of(card.id()) {
                Some(player) => self.players(host)?.contains(&player),
                None => false,
            });
        };
        Ok(named.into_iter().any(|named| named.id == attached_to))
    }

    /// Whether a permanent that matches the selector is attached to the object, which is still on the battlefield.
    fn w6d_has_attached(&self, attached: &Selector, seen: &Seen<'_>) -> Result<bool, ResolveError> {
        let Some(host) = seen.card.filter(|_| seen.zone == Zone::Battlefield) else {
            return Ok(false);
        };
        // A host that has left is judged as it last existed (CR 608.2h): "if it was enchanted or equipped" of a creature
        // that died reads what was attached to it then, whatever those objects became since.
        let left = self.candidate.get().filter(|named| {
            self.state.object(named.id).is_none_or(|live| {
                live.counter() != named.counter || live.zone() != Zone::Battlefield
            })
        });
        if let Some(named) = left {
            let Some(shot) = self
                .snapshots
                .iter()
                .find(|shot| shot.id == named.id && shot.counter == named.counter)
            else {
                return Ok(false);
            };
            for id in &shot.attachments {
                match self.state.object(*id).map(GameObject::reference) {
                    Some(reference) if self.selects(attached, reference)? => return Ok(true),
                    None if attached.0.is_empty() => return Ok(true),
                    _ => {}
                }
            }
            return Ok(false);
        }
        // "Enchanted creature" of an Aura or Equipment that has left is what it was attached to (CR 113.7a, 608.2h).
        let of_source = matches!(attached.0.as_slice(), [Pred::This]);
        if of_source && self.snapshot_of(self.source).is_some() {
            return Ok(self.host().is_some_and(|named| named.id == host.id()));
        }
        for id in self.state.attachments_of(host.id()) {
            let Some(reference) = self.state.object(id).map(GameObject::reference) else {
                continue;
            };
            if self.selects(attached, reference)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
