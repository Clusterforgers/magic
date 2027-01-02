//! What an entering permanent is to the effects of others about entering permanents: they judge it as it would exist on the
//! battlefield, under the player it enters under, as the copy it enters as and with what static abilities make of it (CR
//! 614.12, 616.1b, 616.1c). Its own effects about its entering are those it would still have there.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::modify::Modification;
use mtg_cards::refs::{Ref, Selector};
use mtg_cards::trigger::ReplaceWhen;
use mtg_core::ids::{ObjectId, PlayerId};

use super::{Item, Pass, Unit, clread27_own_entering, entering, enters_face_down, is_self};
use crate::abilities::{AbilityRef, AbilitySource, Grant};
use crate::ability_reader::{abilities_of, cle3_without_changes};
use crate::characteristics::controller_of_object;
use crate::copies::BecameCopy;
use crate::error::EngineError;
use crate::events::Event;
use crate::fold::apply_event;
use crate::object::{Chosen, GameObject, ObjectRef};
use crate::resolve::{Bindings, Scope};
use crate::state::GameState;

/// An ability with its address, and whether it is one of the copied values.
type Own = (AbilityRef, Arc<Ability>, bool);

/// Whether `when` is about a group of permanents that enter and `source`, which prints it, is the one entering: an
/// effect of the entering permanent applies only when it is about that permanent alone (CR 614.12).
pub(super) fn mp6_own_group(source: ObjectId, when: &ReplaceWhen, unit: &Unit) -> bool {
    matches!(unit, Unit::Enter { object, .. } if *object == source)
        && matches!(when, ReplaceWhen::Enters { .. })
        && !is_self(when)
}

/// Whether the ability makes its own land the type chosen as the land enters: until that choice it takes nothing away, so
/// the choice and what is asked with it are still there to be made.
fn cle3_waits_for_type(rules: &Ability) -> bool {
    matches!(rules, Ability::Static { affected: Ref::This, mods, .. }
    if mods.iter().any(|change| matches!(
        change,
        Modification::SetLandTypesChosen(_)
            | Modification::SetLandTypesNthChosen(_)
            | Modification::AddChosenSubtype
    )))
}

/// Judges the entered `object` of `after` without what makes it the chosen type; what other cards do to it stays.
fn cle3_without_chosen_type(after: &mut GameState, object: ObjectId) -> Option<()> {
    let held = after.object(object)?;
    let of = held.reference();
    let values = cle3_without_changes(held.card(), cle3_waits_for_type);
    let copy = BecameCopy {
        object,
        of,
        definition: Arc::new(values),
        until_end_of_turn: false,
        until_next_turn_of: None,
        attached_by: None,
        r6104_while_tapped: None,
        ce8_until_left: None,
        r115_until_face_down: false,
        r513_until_end_step: false,
        r707_static: None,
    };
    apply_event(after, &Event::BecameCopy(copy)).ok()
}

/// How a permanent enters: what the state it is judged in hangs on.
#[derive(PartialEq)]
struct Way {
    object: ObjectId,
    enters: Option<Event>,
    under: PlayerId,
    chosen: Option<Chosen>,
    copy: Option<BecameCopy>,
}

/// A state with a permanent on the battlefield before it enters ([`Pass::mp6_as_entered`]).
pub(super) struct Judged {
    way: Way,
    after: GameState,
}

impl Pass<'_> {
    /// Whether `what`, as the effect of `controller` and `source` reads it, selects `object` as it will be on the
    /// battlefield; `None` for a permanent that enters as it lies now, and for one the effect is its own.
    pub(super) fn mp6_selects_entered(
        &self,
        (controller, source): (PlayerId, ObjectRef),
        bound: &Bindings,
        what: &Selector,
        object: ObjectId,
    ) -> Result<Option<bool>, EngineError> {
        if source.id == object {
            return Ok(None);
        }
        let Some(after) = self.mp6_as_entered(object) else {
            return Ok(None);
        };
        let Some(reference) = after.object(object).map(GameObject::reference) else {
            return Ok(None);
        };
        let scope = Scope {
            bindings: bound,
            ce6_land_played: self.ce6_land_played(object),
            ..Scope::announcing(&after, controller, source)
        };
        Ok(Some(scope.selects(what, reference)?))
    }

    /// The land and the player who plays it when `object` enters because it is played as a land.
    pub(super) fn ce6_land_played(&self, object: ObjectId) -> Option<(ObjectId, PlayerId)> {
        self.slots.iter().find_map(|slot| match &slot.item {
            Item::One(Event::LandPlayed {
                player,
                object: land,
                ..
            }) if *land == object => Some((object, *player)),
            _ => None,
        })
    }

    /// Gives the copy the batch makes `object` the values `values`.
    pub(super) fn mp6_change_copy(&mut self, object: ObjectId, values: CardDefinition) {
        let values = Arc::new(values);
        for slot in &mut self.slots {
            if let Item::One(Event::BecameCopy(copy)) = &mut slot.item
                && copy.object == object
            {
                copy.definition = Arc::clone(&values);
            }
        }
    }

    /// Of the abilities `own` of the entering `object`, those it has once it is on the battlefield, with the effects about
    /// its own entering that static abilities give it there.
    pub(super) fn mp6_kept(&self, object: ObjectId, own: Vec<Own>) -> Vec<Own> {
        let enters = |(_, rules, _): &Own| {
            matches!(
                &**rules,
                Ability::Replacement {
                    when: ReplaceWhen::Enters { .. },
                    ..
                }
            )
        };
        let grants = self.state.possible.clread27_grants;
        if !grants && (!self.state.possible.mp6_changes || !own.iter().any(enters)) {
            return own;
        }
        let Some(mut after) = self.mp6_as_entered(object) else {
            return own;
        };
        if own.iter().any(|(_, rules, _)| cle3_waits_for_type(rules))
            && cle3_without_chosen_type(&mut after, object).is_none()
        {
            return own;
        }
        let held = abilities_of(&after, object);
        let given: Vec<Own> = held
            .iter()
            .filter(|(address, rules)| {
                grants
                    && matches!(address.source, AbilitySource::Granted(Grant::Static { .. }))
                    && clread27_own_entering(rules)
                    && !own.iter().any(|(had, ..)| had == address)
            })
            .map(|(address, rules)| (*address, Arc::clone(rules), false))
            .collect();
        own.into_iter()
            .filter(|(address, ..)| held.iter().any(|(kept, _)| kept == address))
            .chain(given)
            .collect()
    }

    /// The state with `object` on the battlefield under the player it enters under and as the copy the batch makes it;
    /// `None` when it is judged as it lies now: no copy, face up, that player controls it already and no card of the game
    /// changes what permanents are, and nothing was chosen as it enters. One that enters face down is a 2/2 creature without a name (CR 708.2a).
    pub(super) fn mp6_as_entered(&self, object: ObjectId) -> Option<GameState> {
        let copy = self.entering_copy(object).cloned();
        let card = self.state.object(object)?;
        let under = self.entering_controller(object)?;
        // "This creature is the chosen type" counts from the choice on, which is made as the permanent enters.
        let chosen = self.slots.iter().find_map(|slot| match &slot.item {
            Item::One(Event::Entered {
                object: entered,
                chosen: Some(chosen),
                ..
            }) if *entered == object => Some(chosen.clone()),
            _ => None,
        });
        let possible = &self.state.possible;
        let changes =
            (possible.mp6_changes || possible.clread27_grants) && card.permanent().is_none();
        let face_down = card.permanent().is_none()
            && self.slots.iter().any(|slot| {
                enters_face_down(&slot.item)
                    && matches!(&slot.item, Item::One(event)
                        if entering(self.state, event).is_some_and(|(entered, _)| entered == object))
            });
        if copy.is_none()
            && !changes
            && !face_down
            && chosen.is_none()
            && controller_of_object(self.state, card) == under
        {
            return None;
        }
        let enters = if card.permanent().is_none() {
            Some(self.slots.iter().find_map(|slot| {
                match &slot.item {
                    Item::One(event)
                        if entering(self.state, event)
                            .is_some_and(|(entered, _)| entered == object) =>
                    {
                        Some(event)
                    }
                    _ => None,
                }
            })?)
        } else {
            None
        };
        let way = Way {
            object,
            enters: enters.cloned(),
            under,
            chosen: chosen.clone(),
            copy: copy.clone(),
        };
        if let Some(judged) = self.judged.borrow().as_ref().filter(|last| last.way == way) {
            return Some(judged.after.twin());
        }
        // What was worked out of this state holds on but for what the entering changes. Without that event the permanent
        // left out of its own devotion is a change made by hand.
        let mut after = match enters {
            Some(_) => self.state.twin(),
            None => self.state.clone(),
        };
        after.mp6_judged = Some(object);
        if let Some(enters) = enters {
            apply_event(&mut after, enters).ok()?;
        }
        if chosen.is_some() || controller_of_object(&after, after.object(object)?) != under {
            let entered = Event::Entered {
                object,
                tapped: false,
                controller: under,
                chosen,
            };
            apply_event(&mut after, &entered).ok()?;
        }
        if let Some(copy) = copy {
            apply_event(&mut after, &Event::BecameCopy(copy)).ok()?;
        }
        let kept = after.twin();
        *self.judged.borrow_mut() = Some(Judged { way, after: kept });
        Some(after)
    }
}

#[cfg(test)]
mod tests {
    //! Goal: of the effects that apply to one entering the engine applies those of control first, then copies, then the
    //! rest, and an effect about a group never reaches the entering of its own permanent (CR 616.1, 614.12).
    use rstest::rstest;

    use super::super::{Action, Candidate, Origin, foremost};
    use super::*;
    use mtg_cards::trigger::ReplaceBy;
    use mtg_core::ids::PlayerId;

    const HERE: ObjectId = ObjectId(1);
    const THERE: ObjectId = ObjectId(2);

    #[rstest]
    #[case::a_group("[]", HERE, true)]
    #[case::a_kind(r#"[{"Type":"Creature"}]"#, HERE, true)]
    #[case::itself(r#"["This"]"#, HERE, false)]
    #[case::another_entering(r#"[{"Type":"Creature"}]"#, THERE, false)]
    fn a_group_effect_leaves_its_own_entering_alone(
        #[case] what: &str,
        #[case] object: ObjectId,
        #[case] left_out: bool,
    ) {
        let when: ReplaceWhen =
            serde_json::from_str(&format!(r#"{{"Enters":{{"what":{what}}}}}"#)).unwrap();
        let unit = Unit::Enter {
            object,
            controller: PlayerId(0),
        };
        assert_eq!(mp6_own_group(HERE, &when, &unit), left_out);
    }

    #[rstest]
    #[case::control_first(&["Untapped", "Copy", "UnderYourControl"], &[2])]
    #[case::then_copies(&["Tapped", "Copy", "Copy"], &[1, 2])]
    #[case::then_its_own(&["Tapped", "Untapped"], &[0, 1])]
    fn effects_on_an_entering_apply_in_the_order_of_the_rules(
        #[case] effects: &[&str],
        #[case] first: &[usize],
    ) {
        let candidates: Vec<Candidate> = effects
            .iter()
            .enumerate()
            .map(|(at, by)| {
                let by: ReplaceBy = serde_json::from_str(&match *by {
                    "Copy" => r#"{"AsCopy":{"of":["This"]}}"#.to_owned(),
                    plain => format!("\"{plain}\""),
                })
                .unwrap();
                Candidate {
                    origin: Origin::Ability(AbilityRef::printed(HERE, at)),
                    object: ObjectRef {
                        id: HERE,
                        counter: 0,
                    },
                    controller: PlayerId(0),
                    // Its own, copies aside, whose place in the order does not hang on it.
                    is_self: !matches!(by, ReplaceBy::AsCopy { .. }),
                    turn: crate::replace::Turn::Any,
                    action: Action::Replace(by),
                }
            })
            .collect();
        let origins: Vec<Origin> = first.iter().map(|at| candidates[*at].origin).collect();
        let found: Vec<Origin> = foremost(&candidates).iter().map(|c| c.origin).collect();
        assert_eq!(found, origins);
    }
}
