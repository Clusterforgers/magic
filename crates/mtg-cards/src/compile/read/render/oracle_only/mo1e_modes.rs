//! mo1e: one-effect spells that modes print and no other writer words: "Your opponents can't gain life this turn.",
//! "Gain control of all permanents you own.", "Target player shuffles their graveyard into their library.", "Destroy
//! target Aura attached to a creature."

use mtg_core::card::{CardType, Subtype};

use crate::ability::Ability;
use crate::effect::{Destination, Effect, Place};
use crate::modify::{Duration, GameRule, Modification};
use crate::refs::{Bounds, Pred, Ref, Selector, TargetSpec, Targetable, ZoneKind};

/// Adds the wording of a spell of one effect these sentences say.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Ability::Spell { targets, effects } = ability else {
        return;
    };
    let [effect] = effects.as_slice() else {
        return;
    };
    let text = match targets.as_slice() {
        [] => untargeted(effect),
        [target] if target.bounds == Bounds::default() && target.divide.is_none() => {
            targeted(target, effect)
        }
        _ => None,
    };
    texts.extend(text);
}

/// The sentence of an effect without a target.
fn untargeted(effect: &Effect) -> Option<String> {
    match effect {
        Effect::Rule {
            rule: GameRule::CantGainLife(who),
            duration: Duration::UntilEndOfTurn,
        } => {
            let players = match who {
                Ref::Opponents => "Your opponents",
                Ref::EachPlayer => "Players",
                Ref::You => "You",
                _ => return None,
            };
            Some(format!("{players} can't gain life this turn."))
        }
        // CR 108.4: a permanent's owner is the owner of the card; the group is every permanent the caster owns.
        Effect::Continuous {
            affected: Ref::Each(Selector(group)),
            mods,
            duration: Duration::Forever,
        } if *group == [Pred::OwnedBy(Ref::You)]
            && *mods == [Modification::SetController(Ref::You)] =>
        {
            Some("Gain control of all permanents you own.".to_owned())
        }
        _ => None,
    }
}

/// The sentence of an effect on its one target.
fn targeted(target: &TargetSpec, effect: &Effect) -> Option<String> {
    let first = Ref::Target(0);
    match (&target.what, effect) {
        (
            Targetable::Player,
            Effect::Move {
                what: Ref::Each(Selector(cards)),
                to:
                    Destination::Library {
                        place: Place::Shuffled,
                        ..
                    },
                ..
            },
        ) if *cards == [Pred::In(ZoneKind::Graveyard), Pred::OwnedBy(first.clone())] => {
            Some("Target player shuffles their graveyard into their library.".to_owned())
        }
        (
            Targetable::Object(Selector(what)),
            Effect::Destroy {
                what: destroyed,
                regenerate: true,
                bind: None,
            },
        ) if *destroyed == first
            && *what
                == [
                    Pred::Subtype(Subtype("Aura".to_owned())),
                    Pred::AttachedTo(Ref::Each(Selector(vec![Pred::Type(CardType::Creature)]))),
                ] =>
        {
            Some("Destroy target Aura attached to a creature.".to_owned())
        }
        _ => None,
    }
}
