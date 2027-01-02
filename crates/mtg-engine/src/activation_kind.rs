//! The kind of an activated ability (`ActivationKind`) and the cost modifiers that change the cost of activating abilities
//! of a kind (CR 601.2f, 602.2b): "Equip abilities you activate cost {1} less", "Activated abilities of creatures you
//! control cost {2} less to activate. This effect can't reduce the mana in that cost to less than one mana."

use std::sync::Arc;

use mtg_cards::ability::{Ability, ActivationKind, CostChange, Limit};
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::{Ref, Selector};
use mtg_cards::value::Amount;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;

use crate::abilities::AbilityRef;
use crate::ability_reader::{
    abilities_of, definition_has_cost_modifier, each_ability_of, is_cost_modifier, keyword_adding,
    may_hold,
};
use crate::characteristics::controller_of_object;
use crate::choose::{Ce8Tax, Target};
use crate::object::ObjectRef;
use crate::resolve::Scope;
use crate::state::{GameState, Tally};
use crate::zones::Zone;

/// The most times one modifier changes a cost: a count this large is more mana than any game has.
const MOST_TIMES: i64 = 100;

/// The one specific kind the ability `rules`, which `address` names, is: a loyalty ability, the equip, cycling or
/// unearth ability; none for any other activated ability.
pub(crate) fn specific(
    state: &GameState,
    address: AbilityRef,
    rules: &Ability,
) -> Option<ActivationKind> {
    of_keyword(rules, keyword_adding(state, address).as_ref())
}

/// [`specific`] for an ability whose source has left since `was.source` was taken.
pub(crate) fn specific_as_it_was(
    state: &GameState,
    address: AbilityRef,
    rules: &Ability,
    was: crate::ability_reader::AsItWas<'_>,
) -> Option<ActivationKind> {
    of_keyword(
        rules,
        crate::ability_reader::keyword_adding_as_it_was(state, address, was).as_ref(),
    )
}

/// The kind of `rules`, which `keyword` adds when a keyword adds it.
fn of_keyword(rules: &Ability, keyword: Option<&Keyword>) -> Option<ActivationKind> {
    if matches!(rules, Ability::Loyalty { .. }) {
        return Some(ActivationKind::Loyalty);
    }
    match keyword {
        Some(Keyword::Equip(_) | Keyword::EquipTo { .. }) => Some(ActivationKind::Equip),
        Some(Keyword::Cycling(_) | Keyword::Typecycling { .. }) => Some(ActivationKind::Cycling),
        Some(Keyword::Unearth(_)) => Some(ActivationKind::Unearth),
        Some(Keyword::Craft(_)) => Some(ActivationKind::R6701Craft),
        Some(Keyword::Ninjutsu(_) | Keyword::CommanderNinjutsu(_)) => {
            Some(ActivationKind::Ninjutsu)
        }
        _ => r5506_labelled(rules),
    }
}

/// The kind of an ability the shape of its limits names: exhaust (once each game) or boast (only after its source
/// attacked, once each turn), the same reading as `Did { ActivatedExhaust }` and `Did { ActivatedBoast }`.
fn r5506_labelled(rules: &Ability) -> Option<ActivationKind> {
    use mtg_cards::did::Action;
    Action::activation_kinds(rules)
        .into_iter()
        .find_map(|action| match action {
            Action::ActivatedExhaust => Some(ActivationKind::Exhaust),
            Action::ActivatedBoast => Some(ActivationKind::Boast),
            Action::ActivatedPowerUp => Some(ActivationKind::PowerUp),
            _ => None,
        })
}

/// Whether an ability whose specific kind is `own` is of the kind `wanted`.
pub(crate) fn is_kind(wanted: ActivationKind, own: Option<ActivationKind>) -> bool {
    // Unlocking, turning face up and buyback are no abilities: only a change of their own costs applies to them.
    let special = |kind: ActivationKind| {
        matches!(
            kind,
            ActivationKind::Unlock
                | ActivationKind::Morph
                | ActivationKind::Buyback
                | ActivationKind::R110Foretell
        )
    };
    if own.is_some_and(special) || special(wanted) {
        return own == Some(wanted);
    }
    match wanted {
        ActivationKind::Every => true,
        ActivationKind::Any => own != Some(ActivationKind::Mana),
        ActivationKind::AnyButLoyalty => {
            own != Some(ActivationKind::Mana) && own != Some(ActivationKind::Loyalty)
        }
        _ => Some(wanted) == own,
    }
}

#[cfg(test)]
thread_local! {
    /// How many times `modified_as` walked the battlefield on this thread: the work a test bounds.
    pub(crate) static WALKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The mana of an activation with the cost modifiers in play applied: the increases first, then the reductions, and no
/// reduction takes the cost below the most `least` any applying reduction names. `targeted` is what the activation targets
/// once announced; `None` before.
pub(crate) fn modified(
    state: &GameState,
    (player, source, address, rules): (PlayerId, ObjectId, AbilityRef, &Ability),
    mana: ManaCost,
    targeted: Option<&[ObjectRef]>,
) -> ManaCost {
    let mana = r5515_power_up_reduced(state, source, rules, mana);
    modified_as(
        state,
        (Some(player), source),
        specific(state, address, rules),
        mana,
        targeted.map_or(Aimed::Open(rules), Aimed::At),
    )
}

/// Whether an activation by `player` is one of those a cost modifier is for: of the players `by` names, or anybody's.
fn activates(scope: &Scope<'_>, by: Option<&Ref>, player: PlayerId) -> bool {
    by.is_none_or(|who| {
        scope
            .players(who)
            .is_ok_and(|players| players.contains(&player))
    })
}

/// What an activation targets as its cost is judged.
#[derive(Clone, Copy)]
enum Aimed<'a> {
    /// These objects, as announced.
    At(&'a [ObjectRef]),
    /// Nothing yet: whatever this ability may target.
    Open(&'a Ability),
}

/// The mana of a power-up ability of `source`, reduced by the source's mana cost while it entered the battlefield this
/// turn (CR 118.7: a colored symbol the cost lacks takes one generic mana); any other ability's mana as it is.
fn r5515_power_up_reduced(
    state: &GameState,
    source: ObjectId,
    rules: &Ability,
    mana: ManaCost,
) -> ManaCost {
    let Ability::Activated {
        limit: Some(Limit::PowerUp),
        ..
    } = rules
    else {
        return mana;
    };
    let Some(object) = state.object(source) else {
        return mana;
    };
    let entered = state.object_tallied(object.reference(), None, Tally::Entered) > 0;
    match object.mana_cost() {
        Some(own) if entered && object.zone() == Zone::Battlefield => {
            crate::r301_offering::r301_reduced_by(&mana, own)
        }
        _ => mana,
    }
}

/// Whether an activation of `source` aimed at `aimed` has a target `selector` selects. Before the announcement the
/// activation is judged at its cheapest, so it is offered whenever some target makes it affordable: a reduction
/// (`reduces`) applies while something the ability may target matches, an increase does not apply.
fn targets_one(
    scope: &Scope<'_>,
    selector: &Selector,
    (source, aimed): (ObjectId, Aimed<'_>),
    reduces: bool,
) -> bool {
    let picks = |object: ObjectRef| scope.selects(selector, object).unwrap_or(false);
    match aimed {
        Aimed::At(targeted) => targeted.iter().copied().any(picks),
        Aimed::Open(rules) if !reduces => {
            let state = scope.state;
            // An increase counts beforehand when a required target can be nothing else ("cost {2} more").
            crate::choose::modal_of(rules).is_none()
                && crate::characteristics::controller_of(state, source).is_some_and(|player| {
                    rules.targets().iter().any(|spec| {
                        let needed = matches!(spec.bounds.min, Amount::Fixed(least) if least > 0);
                        let legal = if needed {
                            crate::choose::legal_targets(state, spec, source, player)
                        } else {
                            Vec::new()
                        };
                        !legal.is_empty()
                            && (legal.into_iter()).all(|target| target.object().is_some_and(picks))
                    })
                })
        }
        Aimed::Open(rules) => {
            let state = scope.state;
            let Some(player) = crate::characteristics::controller_of(state, source) else {
                return false;
            };
            rules.targets().iter().any(|spec| {
                crate::choose::legal_targets(state, spec, source, player)
                    .into_iter()
                    .filter_map(crate::choose::Target::object)
                    .any(picks)
            })
        }
    }
}

/// Calls `found` with each cost modifier in play that makes activations with some targets cost more, and the permanent it
/// is of.
fn ce8_each_tax(state: &GameState, mut found: impl FnMut(ObjectRef, &Arc<Ability>)) {
    if !state.possible.costs {
        return;
    }
    for id in state.zone(Zone::Battlefield).iter().copied() {
        let Some(holder) = state.object(id).filter(|holder| {
            may_hold(
                state,
                holder,
                definition_has_cost_modifier,
                is_cost_modifier,
            )
        }) else {
            continue;
        };
        if !state.is_alive(controller_of_object(state, holder)) {
            continue;
        }
        for (_, ability) in abilities_of(state, id) {
            if matches!(
                &*ability,
                Ability::CostModifier {
                    change: CostChange::Increase,
                    activating: Some(_),
                    targeting: Some(_),
                    ..
                }
            ) {
                found(holder.reference(), &ability);
            }
        }
    }
}

/// Whether something makes an activation cost more by what it targets ("abilities that target this cost {2} more").
pub(crate) fn ce8_taxes_targets(state: &GameState) -> bool {
    let mut any = false;
    ce8_each_tax(state, |_, _| any = true);
    any
}

/// What makes the activation of `address` cost more by the targets of `legal`: each modifier once, with the targets that
/// bring it.
pub(crate) fn ce8_taxes(
    state: &GameState,
    (player, address): (PlayerId, AbilityRef),
    rules: Option<&Ability>,
    legal: &[Target],
) -> Vec<Ce8Tax> {
    let (Some(source), Some(rules)) = (state.object(address.object), rules) else {
        return Vec::new();
    };
    let own = specific(state, address, rules);
    let mut taxes = Vec::new();
    ce8_each_tax(state, |holder, ability| {
        let Ability::CostModifier {
            applies_to,
            mana,
            per,
            condition,
            activating: Some(kind),
            by,
            targeting: Some(wanted),
            ..
        } = &**ability
        else {
            return;
        };
        let Some(controller) = crate::characteristics::controller_of(state, holder.id) else {
            return;
        };
        let scope = Scope::announcing(state, controller, holder);
        if !is_kind(*kind, own)
            || !activates(&scope, by.as_ref(), player)
            || !scope
                .selects(applies_to, source.reference())
                .unwrap_or(false)
            || (condition.as_ref()).is_some_and(|held| !scope.holds(held).unwrap_or(false))
        {
            return;
        }
        let times = scope.amount(per).unwrap_or(0).clamp(0, MOST_TIMES);
        let on: Vec<Target> = (legal.iter().copied())
            .filter(|target| {
                (target.object()).is_some_and(|it| scope.selects(wanted, it).unwrap_or(false))
            })
            .collect();
        if !on.is_empty() {
            taxes.push(Ce8Tax {
                mana: (mana.rest().mana_value()).saturating_mul(u32::try_from(times).unwrap_or(0)),
                life: 0,
                on,
            });
        }
    });
    taxes
}

/// The mana of a mana ability of `source` with the cost modifiers of mana abilities and of every activated ability
/// applied (CR 601.2f, 605.3a): "Enchanted creature's activated abilities cost {3} more to activate".
pub(crate) fn mana_modified(state: &GameState, source: ObjectId, mana: ManaCost) -> ManaCost {
    modified_as(
        state,
        (None, source),
        Some(ActivationKind::Mana),
        mana,
        Aimed::At(&[]),
    )
}

/// The life the cost modifiers in play add to each activation of a mana ability of `source` ("Mana abilities of this land
/// cost an additional 1 life to activate.", CR 601.2f, 605.3a).
pub(crate) fn r5514_mana_life(state: &GameState, source: ObjectId) -> u32 {
    if !state.possible.costs {
        return 0;
    }
    let Some(target) = state
        .object(source)
        .map(crate::object::GameObject::reference)
    else {
        return 0;
    };
    let mut life = 0u32;
    for id in state.zone(Zone::Battlefield).iter().copied() {
        let Some(holder) = state.object(id) else {
            continue;
        };
        let mut modifiers = Vec::new();
        each_ability_of(state, holder, |_, ability| {
            if matches!(&**ability, Ability::CostModifier { .. }) {
                modifiers.push(Arc::clone(ability));
            }
        });
        if modifiers.is_empty() {
            continue;
        }
        let controller = controller_of_object(state, holder);
        if !state.is_alive(controller) {
            continue;
        }
        for ability in modifiers {
            let Ability::CostModifier {
                applies_to,
                change: CostChange::Increase,
                per,
                condition,
                activating: Some(ActivationKind::Mana),
                life: added @ 1..,
                ..
            } = &*ability
            else {
                continue;
            };
            let scope = Scope::announcing(state, controller, holder.reference());
            if !scope.selects(applies_to, target).unwrap_or(false)
                || condition
                    .as_ref()
                    .is_some_and(|held| !scope.holds(held).unwrap_or(false))
            {
                continue;
            }
            let times =
                u32::try_from(scope.amount(per).unwrap_or(0).clamp(0, MOST_TIMES)).unwrap_or(0);
            life = life.saturating_add(added.saturating_mul(times));
        }
    }
    life
}

/// The mana of unlocking a door of the Room `room` with the changes of unlock costs in play applied ("Unlock costs you
/// pay cost {1} less").
pub(crate) fn r402_unlock_modified(state: &GameState, room: ObjectId, mana: ManaCost) -> ManaCost {
    modified_as(
        state,
        (None, room),
        Some(ActivationKind::Unlock),
        mana,
        Aimed::At(&[]),
    )
}

/// The mana of turning the face-down permanent `id` face up for its morph or megamorph cost with the changes of morph
/// costs in play applied ("All morph costs cost {2} more").
pub(crate) fn r402_morph_modified(state: &GameState, id: ObjectId, mana: ManaCost) -> ManaCost {
    modified_as(
        state,
        (None, id),
        Some(ActivationKind::Morph),
        mana,
        Aimed::At(&[]),
    )
}

/// The mana of foretelling the card `id` with the changes of foretelling costs in play applied ("Foretelling cards from
/// your hand costs {1} less").
pub(crate) fn r110_foretell_modified(state: &GameState, id: ObjectId, mana: ManaCost) -> ManaCost {
    modified_as(
        state,
        (None, id),
        Some(ActivationKind::R110Foretell),
        mana,
        Aimed::At(&[]),
    )
}

/// The mana of the buyback cost of the spell `spell` with the changes of buyback costs in play applied ("Buyback costs
/// cost {2} less").
pub(crate) fn r5506_buyback_modified(
    state: &GameState,
    spell: ObjectId,
    mana: ManaCost,
) -> ManaCost {
    modified_as(
        state,
        (None, spell),
        Some(ActivationKind::Buyback),
        mana,
        Aimed::At(&[]),
    )
}

/// The mana of an activation of an ability of the specific kind `own` with the cost modifiers in play applied. The player
/// who activates is the controller of the source where none is named.
fn modified_as(
    state: &GameState,
    (player, source): (Option<PlayerId>, ObjectId),
    own: Option<ActivationKind>,
    mana: ManaCost,
    aimed: Aimed<'_>,
) -> ManaCost {
    // No cost modifier exists in the game, so the walk over the battlefield would find none.
    if !state.possible.costs {
        return mana;
    }
    #[cfg(test)]
    WALKS.with(|walks| walks.set(walks.get() + 1));
    let Some(target) = state.object(source) else {
        return mana;
    };
    let in_play = target.zone() == Zone::Battlefield;
    let player = player.unwrap_or_else(|| controller_of_object(state, target));
    let target = target.reference();
    let (mut more, mut less, mut floor) = (ManaCost::ZERO, ManaCost::ZERO, 0u32);
    for id in state.zone(Zone::Battlefield).iter().copied() {
        let Some(holder) = state.object(id) else {
            continue;
        };
        if !may_hold(
            state,
            holder,
            definition_has_cost_modifier,
            is_cost_modifier,
        ) {
            continue;
        }
        let controller = controller_of_object(state, holder);
        if !state.is_alive(controller) {
            continue;
        }
        for (_, ability) in abilities_of(state, id) {
            let Ability::CostModifier {
                applies_to,
                change,
                mana: unit,
                per,
                condition,
                activating: Some(kind),
                by,
                least,
                life: 0,
                targeting,
            } = &*ability
            else {
                continue;
            };
            if !is_kind(*kind, own)
                || (!in_play && crate::prohibit::rul5_names_permanents(applies_to))
            {
                continue;
            }
            let scope = Scope::announcing(state, controller, holder.reference());
            if !scope.selects(applies_to, target).unwrap_or(false)
                || !activates(&scope, by.as_ref(), player)
                || condition
                    .as_ref()
                    .is_some_and(|held| !scope.holds(held).unwrap_or(false))
                || targeting.as_ref().is_some_and(|wanted| {
                    !targets_one(
                        &scope,
                        wanted,
                        (source, aimed),
                        *change != CostChange::Increase,
                    )
                })
            {
                continue;
            }
            let times = scope.amount(per).unwrap_or(0).clamp(0, MOST_TIMES);
            let part = match change {
                CostChange::Increase => &mut more,
                CostChange::Reduce
                | CostChange::ReduceColored
                | CostChange::R122ReduceOrGeneric => {
                    floor = floor.max(*least);
                    &mut less
                }
            };
            for _ in 0..times {
                *part = unit
                    .rest()
                    .symbols()
                    .iter()
                    .fold(part.clone(), |cost, symbol| cost.with(*symbol));
            }
        }
    }
    let raised = more
        .symbols()
        .iter()
        .fold(mana, |cost, symbol| cost.with(*symbol));
    let cut = crate::announce::c11a_reduced(&raised, &less);
    crate::announce::floored(&raised, cut, floor)
}

#[cfg(test)]
mod r301_tests {
    //! Goal: the ability a keyword adds is of that keyword's specific kind (equip, cycling, unearth, ninjutsu), a loyalty ability is a loyalty ability whatever adds it, and any other keyword's ability has no specific kind.
    use mtg_cards::ability::{Ability, ActivationKind};
    use mtg_cards::cost::Cost;
    use mtg_cards::keyword::Keyword;
    use rstest::rstest;

    use super::of_keyword;

    fn activated() -> Ability {
        serde_json::from_str(r#"{"Activated":{"cost":"{1}","effects":[{"Draw":{}}]}}"#).unwrap()
    }

    #[rstest]
    #[case::equip(Keyword::Equip(Cost::default()), Some(ActivationKind::Equip))]
    #[case::cycling(Keyword::Cycling(Cost::default()), Some(ActivationKind::Cycling))]
    #[case::unearth(Keyword::Unearth(Cost::default()), Some(ActivationKind::Unearth))]
    #[case::r301_ninjutsu(Keyword::Ninjutsu(Cost::default()), Some(ActivationKind::Ninjutsu))]
    #[case::r5511_commander_ninjutsu(
        Keyword::CommanderNinjutsu(Cost::default()),
        Some(ActivationKind::Ninjutsu)
    )]
    #[case::scavenge_has_none(Keyword::Scavenge(Cost::default()), None)]
    fn the_kind_of_a_keyword_ability(
        #[case] keyword: Keyword,
        #[case] kind: Option<ActivationKind>,
    ) {
        assert_eq!(of_keyword(&activated(), Some(&keyword)), kind);
        assert_eq!(of_keyword(&activated(), None), None);
    }
}

#[cfg(test)]
mod r5506_tests {
    //! Goal: an ability's limits name its kind when no keyword adds it: once each game is exhaust, only after its source
    //! attacked and once each turn is boast, and a near miss of either has no kind; a buyback change reaches buyback only.
    use mtg_cards::ability::{Ability, ActivationKind};
    use rstest::rstest;

    use super::{is_kind, of_keyword};

    const ATTACKED: &str =
        r#""condition":{"Matches":{"subject":"This","selector":["AttackedThisTurn"]}}"#;

    #[rstest]
    #[case::exhaust(r#""limit":"OncePerGame""#, Some(ActivationKind::Exhaust))]
    #[case::boast(&format!(r#"{ATTACKED},"limit":"OncePerTurn""#), Some(ActivationKind::Boast))]
    #[case::attacked_without_the_limit(ATTACKED, None)]
    #[case::once_each_turn_alone(r#""limit":"OncePerTurn""#, None)]
    #[case::no_limit(r#""timing":"Sorcery""#, None)]
    fn r5506_the_kind_of_a_labelled_ability(
        #[case] rest: &str,
        #[case] kind: Option<ActivationKind>,
    ) {
        let json =
            format!(r#"{{"Activated":{{"cost":"{{1}}",{rest},"effects":[{{"Draw":{{}}}}]}}}}"#);
        let ability: Ability = serde_json::from_str(&json).unwrap();
        assert_eq!(of_keyword(&ability, None), kind);
    }

    #[rstest]
    #[case::buyback_itself(ActivationKind::Buyback, Some(ActivationKind::Buyback), true)]
    #[case::any_skips_buyback(ActivationKind::Any, Some(ActivationKind::Buyback), false)]
    #[case::buyback_skips_abilities(ActivationKind::Buyback, None, false)]
    #[case::any_covers_exhaust(ActivationKind::Any, Some(ActivationKind::Exhaust), true)]
    #[case::boast_skips_exhaust(ActivationKind::Boast, Some(ActivationKind::Exhaust), false)]
    fn r5506_which_changes_reach_a_kind(
        #[case] wanted: ActivationKind,
        #[case] own: Option<ActivationKind>,
        #[case] reached: bool,
    ) {
        assert_eq!(is_kind(wanted, own), reached);
    }
}
