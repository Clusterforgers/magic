//! "You may cast this spell as though it had flash if ..." and "This spell has flash as long as ...": what a card says of
//! its own timing holds in every zone it may be cast from, for whoever casts it (CR 113.6d, 601.3b, 702.8a). The card data
//! says it for the hand, where the rules in force and the layers read it; this reads it everywhere else.

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::{CastPermission, GameRule, Modification};
use mtg_cards::refs::{Pred, Ref, ZoneKind};
use mtg_cards::value::Condition;
use mtg_core::ids::{EffectId, ObjectId, PlayerId};

use crate::ability_reader::printed_rules;
use crate::object::{GameObject, ObjectRef};
use crate::resolve::Scope;
use crate::rules::{Rule, lower_rule};
use crate::state::GameState;
use crate::zones::Zone;

/// Whether the ability is the card's permission to be cast as though it had flash, written for its owner's hand.
pub(crate) fn permits(ability: &Ability) -> bool {
    matches!(
        ability,
        Ability::Rule {
            rule: GameRule::MayCast(CastPermission {
                what,
                from: None,
                free: false,
                flash: true,
                rather: None,
                ..
            }),
            from: ZoneKind::Hand,
            ..
        } if what.0.as_slice() == [Pred::This]
    )
}

/// Gives `found` the permission a card outside a hand has to be cast as though it had flash, once for each player it is
/// open to: "you" is the player who casts it.
pub(crate) fn gather(
    state: &GameState,
    card: &GameObject,
    (rule, condition): (&GameRule, Option<&Condition>),
    found: &mut impl FnMut(&Rule, PlayerId, Option<ObjectRef>, Option<EffectId>),
) {
    for caster in state.players().iter().map(crate::player::Player::id) {
        if !state.is_alive(caster) {
            continue;
        }
        let scope = Scope::announcing(state, caster, card.reference());
        if condition.is_none_or(|condition| scope.holds(condition).unwrap_or(false))
            && let Ok(lowered) = lower_rule(&scope, rule)
        {
            found(&lowered, caster, Some(card.reference()), None);
        }
    }
}

/// Whether the card has flash by its own words where it is, outside a hand ("This spell has flash as long as ...").
pub(crate) fn has(state: &GameState, id: ObjectId) -> bool {
    let Some(card) = state.object(id) else {
        return false;
    };
    if matches!(card.zone(), Zone::Hand(_) | Zone::Battlefield | Zone::Stack) {
        return false;
    }
    printed_rules(card.card()).any(|ability| says_flash(state, card, ability))
}

/// Whether the ability gives the card itself flash in a hand and its condition holds now.
fn says_flash(state: &GameState, card: &GameObject, ability: &Ability) -> bool {
    let Ability::Static {
        affected,
        mods,
        condition,
        from: ZoneKind::Hand,
        ..
    } = ability
    else {
        return false;
    };
    let itself = match affected {
        Ref::This => true,
        Ref::Each(filter) => {
            matches!(filter.0.as_slice(), [Pred::In(ZoneKind::Hand), Pred::This])
        }
        _ => false,
    };
    itself
        && mods
            .iter()
            .any(|change| matches!(change, Modification::AddKeyword(Keyword::Flash)))
        && condition.as_ref().is_none_or(|condition| {
            Scope::announcing(state, card.owner(), card.reference())
                .holds(condition)
                .unwrap_or(false)
        })
}
