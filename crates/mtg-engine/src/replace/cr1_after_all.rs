//! What is settled once every replacement effect of a batch has applied: an Aura that enters as a copy is attached to what
//! its controller chooses (CR 303.4f) and stays out with nothing to enchant (`ce6_stays_out`), and of two moves of one object only the one its controller chooses happens (CR
//! 400.6): a permanent dies in the very moment a replacement effect exiles it.

use mtg_core::ids::{ObjectId, PlayerId};

use super::{Asked, Item, Pass, Run, Slot, moving, zone_word};
use crate::attach::{self, Host};
use crate::characteristics::{characteristics, controller_of};
use crate::choose::{CardsOptions, Choice, ChoiceOption, OptionOptions, YesNoOptions};
use crate::decision::{Decision, DecisionKind};
use crate::error::EngineError;
use crate::events::Event;
use crate::exile_return::rul6_returning_aura;
use crate::state::GameState;
use crate::wording;
use crate::zones::Zone;

/// What came of attaching the Auras that enter as copies.
enum Attaching {
    /// A player chooses what one enchants.
    Ask(Decision),
    /// One had nothing to enchant and went from the stack to a graveyard.
    StaysOut,
    /// Each is attached, or did not enter.
    Done,
}

impl Pass<'_> {
    /// Asks what is left to ask once no effect applies any more, and changes the batch by the answers.
    pub(super) fn cr1_after_all(&mut self) -> Result<Run, EngineError> {
        if let Some(asked) = self.moved_once()? {
            return Ok(Run::Ask(asked));
        }
        // A spell that goes to a graveyard instead of entering is a move of its own for the effects in force.
        if self.ce6_forbidden_copies() {
            return self.run();
        }
        match self.attach_copied_auras()? {
            Attaching::Ask(decision) => Ok(Run::Ask(decision)),
            Attaching::StaysOut => self.run(),
            Attaching::Done => Ok(self.ce7_aim_added()?.map_or(Run::Done, Run::Ask)),
        }
    }

    /// Where the item takes a permanent away to, with that permanent.
    fn leaving(&self, slot: &Slot) -> Option<(ObjectId, Zone)> {
        let Item::One(event) = &slot.item else {
            return None;
        };
        moving(self.state, event)
            .filter(|(_, from, _)| *from == Zone::Battlefield)
            .map(|(object, _, to)| (object, to))
    }

    /// Leaves one move for each permanent that a replacement effect of the batch moves and another event of it moves too.
    fn moved_once(&mut self) -> Result<Option<Decision>, EngineError> {
        let mut at = 0;
        while at < self.slots.len() {
            let replaced = (!self.slots[at].applied.is_empty())
                .then(|| self.leaving(&self.slots[at]))
                .flatten();
            let other = replaced.and_then(|(object, _)| {
                (0..self.slots.len()).find(|other| {
                    *other != at
                        && self
                            .leaving(&self.slots[*other])
                            .is_some_and(|(moved, _)| moved == object)
                })
            });
            let (Some((object, to)), Some(other)) = (replaced, other) else {
                at += 1;
                continue;
            };
            let keeps = match self.leaving(&self.slots[other]) {
                Some((_, instead)) if instead != to => {
                    match self.which_move(object, to, instead)? {
                        Asked::Ask(decision) => return Ok(Some(decision)),
                        Asked::Got(keeps) => keeps,
                    }
                }
                _ => true,
            };
            self.slots.remove(if keeps { other } else { at });
            at = 0;
        }
        Ok(None)
    }

    /// Whether the controller of `object` has it go where the replacement effect puts it.
    fn which_move(
        &mut self,
        object: ObjectId,
        to: Zone,
        instead: Zone,
    ) -> Result<Asked<bool>, EngineError> {
        let Some(player) = controller_of(self.state, object) else {
            return Ok(Asked::Got(true));
        };
        match self.answer() {
            None => {
                let name = self
                    .state
                    .object(object)
                    .map_or_default(|object| object.card().name.clone());
                Ok(Asked::Ask(Decision {
                    player,
                    kind: DecisionKind::YesNo(YesNoOptions::foreign(
                        object,
                        wording::which_move(&name, zone_word(to), zone_word(instead)),
                    )),
                }))
            }
            Some((who, Choice::YesNo(yes))) if *who == player => Ok(Asked::Got(*yes)),
            Some(other) => Err(Self::invalid(format!(
                "{other:?} is no answer to where {object:?} goes"
            ))),
        }
    }

    /// Attaches each Aura that enters as a copy, or comes back as a duration ends (`exile_return`), to a permanent or
    /// player its controller chooses; with nothing to enchant it does not enter (CR 303.4g).
    fn attach_copied_auras(&mut self) -> Result<Attaching, EngineError> {
        let copies: Vec<ObjectId> = self
            .slots
            .iter()
            .filter_map(|slot| match &slot.item {
                Item::One(Event::BecameCopy(copy)) if is_aura(&copy.definition) => {
                    Some(copy.object)
                }
                Item::One(Event::ZoneChanged {
                    object,
                    from: Zone::Exile,
                    to: Zone::Battlefield,
                    ..
                }) if rul6_returning_aura(self.state, *object) => Some(*object),
                _ => None,
            })
            .collect();
        for aura in copies {
            let attached = self.slots.iter().any(|slot| {
                matches!(
                    &slot.item,
                    Item::One(
                        Event::Attached { object, .. } | Event::AttachedToPlayer { object, .. }
                    ) if *object == aura
                )
            });
            let Some(controller) = self.entering_controller(aura).filter(|_| !attached) else {
                continue;
            };
            // Nothing changes what a card is as it comes back: it is judged where it lies.
            let after = self
                .mp6_as_entered(aura)
                .unwrap_or_else(|| self.state.clone());
            // An Aura that is a creature as well enters unattached (CR 303.4d).
            if characteristics(&after, aura).is_none_or(|c| c.is_creature()) {
                continue;
            }
            match self.host_of(&after, aura, controller)? {
                Asked::Ask(decision) => return Ok(Attaching::Ask(decision)),
                Asked::Got(Some(host)) => {
                    self.slots.push(Slot::new(Item::One(host.attach(aura))));
                }
                Asked::Got(None) => {
                    if self.ce6_keep_out(aura) {
                        return Ok(Attaching::StaysOut);
                    }
                }
            }
        }
        Ok(Attaching::Done)
    }

    /// What `controller` attaches `aura` to, which `after` has on the battlefield: the only thing it can enchant, else
    /// one they choose.
    fn host_of(
        &mut self,
        after: &GameState,
        aura: ObjectId,
        controller: PlayerId,
    ) -> Result<Asked<Option<Host>>, EngineError> {
        let Some(object) = after.object(aura) else {
            return Ok(Asked::Got(None));
        };
        let mut objects =
            attach::hosts_when_entering(after, object, controller).unwrap_or_default();
        objects.retain(|host| *host != aura);
        let players = attach::player_hosts_when_entering(after, object, controller);
        let kind = match (objects.as_slice(), players.as_slice()) {
            ([], []) => return Ok(Asked::Got(None)),
            ([one], _) => return Ok(Asked::Got(Some(Host::Object(*one)))),
            ([], [one]) => return Ok(Asked::Got(Some(Host::Player(*one)))),
            ([], _) => DecisionKind::ChooseOption(OptionOptions {
                barred: Vec::new(),
                source: aura,
                options: players.iter().copied().map(ChoiceOption::Player).collect(),
                text: wording::ENCHANT.into(),
                can_cancel: false,
            }),
            _ => DecisionKind::ChooseCards(CardsOptions {
                one_per_name: false,
                source: aura,
                from: objects.clone(),
                min: 1,
                max: 1,
                text: wording::ENCHANT.into(),
                can_cancel: false,
                total: None,
                groups: Vec::new(),
                kinds: Vec::new(),
                targeted: Box::default(),
            }),
        };
        match self.answer() {
            None => Ok(Asked::Ask(Decision {
                player: controller,
                kind,
            })),
            Some((who, Choice::Cards(cards)))
                if *who == controller
                    && matches!(cards.as_slice(), [one] if objects.contains(one)) =>
            {
                Ok(Asked::Got(cards.first().copied().map(Host::Object)))
            }
            Some((who, Choice::Option(at))) if *who == controller && *at < players.len() => {
                Ok(Asked::Got(players.get(*at).copied().map(Host::Player)))
            }
            Some(other) => Err(Self::invalid(format!(
                "{other:?} is no answer to what {aura:?} enchants"
            ))),
        }
    }
}

/// Whether the copied values are those of an Aura.
fn is_aura(values: &mtg_cards::CardDefinition) -> bool {
    values
        .types
        .contains(&mtg_core::card::CardType::Enchantment)
        && values.subtypes.iter().any(|subtype| subtype.0 == "Aura")
}
