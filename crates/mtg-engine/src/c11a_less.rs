//! The changes an activated ability prints of its own cost (CR 601.2f, 602.2b): "This ability costs {1} less to
//! activate for each artifact you control.", "This ability costs {1} more to activate for each card in your hand." They
//! are read as the ability is activated, by its controller: the increases are added first, then the reductions take
//! their mana off the way a spell's cost reductions do.

use mtg_cards::ability::{Ability, CostChange};
use mtg_cards::cost::CostItem;
use mtg_cards::refs::Targetable;
use mtg_cards::value::Amount;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;

use crate::abilities::AbilityRef;
use crate::announce::c11a_reduced;
use crate::choose::{Choices, Target};
use crate::object::{GameObject, ObjectRef};
use crate::price::Price;
use crate::resolve::Scope;
use crate::state::{GameState, Tally};
use crate::zones::Zone;

/// The most times one change applies: a count this large is more mana than any cost has.
const C11A_MOST_TIMES: i64 = 100;

/// The mana of `price` with the changes of the ability applied, activated by `player` from `source`; `announced` is what
/// the activation announced once it has targets (`None` before).
pub(crate) fn c11a_mana(
    state: &GameState,
    player: PlayerId,
    (source, address, rules): (ObjectId, AbilityRef, &Ability),
    price: &Price,
    announced: Option<&Choices>,
) -> Option<ManaCost> {
    // A cost without mana still takes the mana a modifier adds ("activated abilities cost {2} more").
    let own = c11a_own(
        state,
        (player, source, Some(rules)),
        price,
        price.mana.clone().unwrap_or(ManaCost::ZERO),
        announced,
    );
    let targeted = announced.map(Choices::targeted_objects);
    let total = crate::activation_kind::modified(
        state,
        (player, source, address, rules),
        own,
        targeted.as_deref(),
    );
    (price.mana.is_some() || total != ManaCost::ZERO).then_some(total)
}

/// The mana a cost modifier adds to the activation of the loyalty ability `rules` (the cost itself is counters, CR 606.4)
/// and the price whose sources pay it; none while no modifier adds any.
pub(crate) fn loyalty_mana(
    state: &GameState,
    player: PlayerId,
    (source, address, rules): (ObjectId, AbilityRef, &Ability),
    targeted: Option<&[ObjectRef]>,
) -> Option<(ManaCost, Price)> {
    let price = Price::announced_in(
        &mtg_cards::cost::Cost(Vec::new()),
        state,
        player,
        source,
        None,
    )
    .ok()?;
    let total = crate::activation_kind::modified(
        state,
        (player, source, address, rules),
        ManaCost::ZERO,
        targeted,
    );
    (total != ManaCost::ZERO).then_some((total, price))
}

/// The mana of `price` with the changes it prints of itself applied, as `player` pays it for `source`; `rules` is the
/// activated ability whose targets a count may read, none for a cost that announces nothing (a disguise cost).
pub(crate) fn c11a_own(
    state: &GameState,
    (player, source, rules): (PlayerId, ObjectId, Option<&Ability>),
    price: &Price,
    mana: ManaCost,
    announced: Option<&Choices>,
) -> ManaCost {
    let Some(object) = state.object(source).filter(|_| !price.changes.is_empty()) else {
        return mana;
    };
    let scope = Scope::announcing(state, player, object.reference());
    let (mut more, mut less) = (ManaCost::ZERO, ManaCost::ZERO);
    for item in &price.changes {
        let CostItem::Changed {
            change,
            mana: unit,
            per,
            condition,
        } = item
        else {
            continue;
        };
        if condition
            .as_ref()
            .is_some_and(|held| !scope.holds(held).unwrap_or(false))
        {
            continue;
        }
        let reduces = *change != CostChange::Increase;
        let times = c11a_times(&scope, rules, per, announced, reduces);
        let part = if reduces { &mut less } else { &mut more };
        for _ in 0..times {
            *part = c11a_joined(part.clone(), unit.rest());
        }
    }
    c11a_reduced(&c11a_joined(mana, &more), &less)
}

/// How many times a change applies, `per` read with the announced targets ("for each color of the creature it
/// targets", CR 601.2f comes after 601.2c). Before the announcement the activation is judged at its cheapest: the most
/// times a reduction or the fewest an increase applies for any object the first target specification of `rules` picks,
/// so it is offered whenever some target makes it affordable.
fn c11a_times(
    scope: &Scope<'_>,
    rules: Option<&Ability>,
    per: &Amount,
    announced: Option<&Choices>,
    reduces: bool,
) -> i64 {
    let read = |choices: &Choices| {
        Scope {
            choices,
            ..Scope::announcing(scope.state, scope.controller, scope.source)
        }
        .amount(per)
        .unwrap_or(0)
        .clamp(0, C11A_MOST_TIMES)
    };
    if let Some(choices) = announced {
        return read(choices);
    }
    let unaimed = read(&Choices::default());
    let first = rules.and_then(|rules| rules.targets().first());
    let Some(Targetable::Object(selector)) = first.map(|spec| &spec.what) else {
        return unaimed;
    };
    let each = scope
        .state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| scope.state.object(*id))
        .map(GameObject::reference)
        .filter(|object| scope.selects(selector, *object).unwrap_or(false))
        .map(|object| {
            read(&Choices {
                targets: vec![vec![Target::Object(object)]],
                ..Choices::default()
            })
        });
    let cheapest = if reduces { each.max() } else { each.min() };
    cheapest.unwrap_or(unaimed)
}

/// `cost` with every symbol of `more` added.
fn c11a_joined(cost: ManaCost, more: &ManaCost) -> ManaCost {
    more.symbols()
        .iter()
        .fold(cost, |cost, symbol| cost.with(*symbol))
}

/// Counts the kinds of a spell that is cast, as it is on the stack: the Adventure half of a creature card is an instant or
/// a sorcery (CR 715.3b), a bestowed Aura no creature (CR 702.103b) and a spell cast face down a creature (CR 708.4).
pub(crate) fn c11a_tally_kinds(state: &mut GameState, player: PlayerId, object: ObjectId) {
    let Some(spell) = crate::characteristics::characteristics(state, object) else {
        return;
    };
    let is = |kind| spell.types.contains(kind);
    for (counts, tally) in [
        (
            is(CardType::Instant) || is(CardType::Sorcery),
            Tally::CastInstantOrSorcery,
        ),
        (!is(CardType::Creature), Tally::C10AnyNoncreatureCast),
        (is(CardType::Creature), Tally::C11aCreatureCast),
        (is(CardType::Artifact), Tally::C11aArtifactCast),
    ] {
        if counts {
            state.tally(player, tally);
        }
    }
}
