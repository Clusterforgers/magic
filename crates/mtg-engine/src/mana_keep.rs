//! The payment the game proposes keeps the payer's next spell in reach (`docs/engine.md`, Payment): among payments that
//! take no more than the first one found, the one that leaves the most cards of the hand and the command zone castable,
//! and never the land an Aura spell targets while another would do. Only the payer is shown a proposal; whether a
//! payment is asked at all (`mana_best`) never reads a hand.

use std::cmp::Reverse;

use mtg_cards::keyword::Keyword;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaSymbol, ManaType};

use crate::ce7_spend_wishes::no_worse;
use crate::choose::{Choices, Target};
use crate::decision::PayOptions;
use crate::help::Help;
use crate::keywords::has_keyword;
use crate::mana::{ManaOption, ManaPool, Payment, plain_payment};
use crate::object::GameObject;
use crate::spend::Spend;
use crate::state::GameState;
use crate::zones::Zone;

/// The most different costs of the payer's next spells that are looked at.
const MOST_NEXT: usize = 8;

/// The mana costs a card the payer may cast next can be cast for, one for each of its faces.
type Next = Vec<ManaCost>;

/// The payment to propose instead of the one `options` holds; `None` when that one is as good as any other found.
pub(crate) fn keeping(
    state: &GameState,
    payer: PlayerId,
    options: &PayOptions,
    choices: &Choices,
) -> Option<Payment> {
    let base = options.proposal.as_deref()?;
    if options.asked.is_some() || !options.spend.ce7_wishes.is_empty() || base.taps.is_empty() {
        return None;
    }
    // Only an Aura leaves its target where it is with more to give; a land about to be returned or untapped pays first.
    let targets: Vec<ObjectId> = choices
        .targets
        .iter()
        .flatten()
        .filter(|_| enchants(state, options.spell))
        .filter_map(|target| match target {
            Target::Object(object) => Some(object.id),
            Target::Player(_) => None,
        })
        .collect();
    let mut payments = vec![base.clone()];
    if base.taps.iter().any(|tap| targets.contains(&tap.object)) {
        let others = |option: &ManaOption| !targets.contains(&option.source.object);
        payments.extend(pay(options, &options.cost, others));
    }
    let next = next_costs(state, payer, options.spell);
    let first = payments.last().unwrap_or(base).clone();
    let kept = in_reach(options, &first, &next);
    if kept.iter().any(|held| !held) {
        let free = |option: &ManaOption| !targets.contains(&option.source.object);
        payments.extend(unneeded(options, &next, free));
        // Again without what the first payment spares: one that takes an artifact for it is turned down below.
        let spares = |test: fn(&ManaOption) -> bool| {
            !(options.sources.iter()).any(|o| test(o) && base.taps.contains(&o.source))
        };
        let (no_use, lands) = (spares(|o| o.other_use), spares(|o| o.nonland));
        payments.extend(unneeded(options, &next, |option| {
            free(option) && !(no_use && option.other_use) && !(lands && option.nonland)
        }));
        for cost in next
            .iter()
            .zip(&kept)
            .filter(|(_, held)| !**held)
            .flat_map(|(costs, _)| costs)
        {
            payments.extend(beside(options, cost, free));
        }
    }
    let score = |payment: &Payment| {
        let spared = !payment.taps.iter().any(|tap| targets.contains(&tap.object));
        let held = in_reach(options, payment, &next);
        let mana: u32 = next
            .iter()
            .zip(&held)
            .filter(|(_, held)| **held)
            .filter_map(|(costs, _)| costs.iter().map(ManaCost::mana_value).max())
            .fold(0, u32::saturating_add);
        (spared, held.iter().filter(|held| **held).count(), mana)
    };
    let mut best = (score(base), base);
    for payment in &payments {
        let found = score(payment);
        if found > best.0 && gives_no_more(payment, base, &options.sources) {
            best = (found, payment);
        }
    }
    (best.1 != base).then(|| best.1.clone())
}

/// Whether what is paid for is an Aura spell.
fn enchants(state: &GameState, paid: ObjectId) -> bool {
    state
        .object(paid)
        .is_some_and(|spell| spell.card().subtypes.iter().any(|kind| kind.0 == "Aura"))
}

/// What `payer` may cast after this spell or ability: the other spells of their hand and their commanders with the tax,
/// on another player's turn only what is cast at any time.
fn next_costs(state: &GameState, payer: PlayerId, paid: ObjectId) -> Vec<Next> {
    let own_turn = state.active_player() == Some(payer);
    let any_time = |id: ObjectId, card: &GameObject| {
        card.base_types().contains(CardType::Instant) || has_keyword(state, id, &Keyword::Flash)
    };
    let mut next: Vec<Next> = Vec::new();
    for zone in [Zone::Hand(payer), Zone::Command(payer)] {
        for id in state.zone(zone).iter().copied().filter(|id| *id != paid) {
            let Some(card) = state.object(id) else {
                continue;
            };
            if !(own_turn || any_time(id, card)) {
                continue;
            }
            let tax = match zone {
                Zone::Command(_) => state.commander_tax(id),
                _ => 0,
            };
            // A card with one face lists none.
            let printed = card.card();
            let faces = if printed.faces.is_empty() {
                std::slice::from_ref(printed)
            } else {
                &printed.faces
            };
            let costs: Next = faces
                .iter()
                .filter_map(|face| face.mana_cost.as_ref())
                .map(|cost| plus(cost, &[ManaSymbol::Generic(tax)]))
                .collect();
            if !costs.is_empty() && !next.contains(&costs) {
                next.push(costs);
            }
        }
    }
    next.truncate(MOST_NEXT);
    next
}

fn plus(cost: &ManaCost, more: &[ManaSymbol]) -> ManaCost {
    ManaCost::from_symbols(cost.symbols().iter().chain(more).copied())
}

/// The plain payment of `cost` with the sources of `options` that `may` pay.
fn pay(
    options: &PayOptions,
    cost: &ManaCost,
    may: impl Fn(&ManaOption) -> bool,
) -> Option<Payment> {
    let sources: Vec<ManaOption> = options.sources.iter().filter(|o| may(o)).cloned().collect();
    plain_payment(cost, &options.pool, &sources, &options.spend)
}

/// Which of the `next` costs what `payment` leaves untapped can pay.
fn in_reach(options: &PayOptions, payment: &Payment, next: &[Next]) -> Vec<bool> {
    let left: Vec<ManaOption> = options
        .sources
        .iter()
        .filter(|option| !taps(payment, option.source.object))
        .cloned()
        .collect();
    next.iter()
        .map(|costs| costs.iter().any(|cost| pays(cost, &left)))
        .collect()
}

fn pays(cost: &ManaCost, sources: &[ManaOption]) -> bool {
    let (pool, spend) = (ManaPool::default(), Spend::other());
    crate::mana::can_afford_with(cost, &pool, sources, Help::NONE, 0, &spend)
}

fn taps(payment: &Payment, object: ObjectId) -> bool {
    payment.taps.iter().any(|tap| tap.object == object)
}

/// The payment with the sources that make no color any of the `next` spells asks for, and with as few others as pay the
/// rest, those of the most common color first: it can keep several spells castable where one kept by itself would cost another its lands.
fn unneeded(
    options: &PayOptions,
    next: &[Next],
    may: impl Fn(&ManaOption) -> bool,
) -> Option<Payment> {
    let asked = |mana: ManaType| {
        next.iter()
            .flatten()
            .flat_map(ManaCost::resolutions)
            .any(|way| way.cost.required(mana) > 0)
    };
    let wanted: Vec<ManaType> = ManaType::ALL.into_iter().filter(|m| asked(*m)).collect();
    let makes = |object: ObjectId, mana: ManaType| {
        (options.sources.iter())
            .any(|option| option.source.object == object && option.made().contains(&mana))
    };
    // How many sources make the rarest of the wanted mana this one makes.
    let spare = |object: ObjectId| {
        let made = wanted.iter().filter(|mana| makes(object, **mana));
        let sources = |mana: &ManaType| {
            let mut found: Vec<ObjectId> = (options.sources.iter())
                .filter(|option| option.made().contains(mana))
                .map(|option| option.source.object)
                .collect();
            found.sort_unstable();
            found.dedup();
            found.len()
        };
        made.map(sources).min().unwrap_or(0)
    };
    let mut others: Vec<(usize, ObjectId)> = Vec::new();
    for option in options.sources.iter().filter(|option| may(option)) {
        let object = option.source.object;
        let uses = wanted.iter().filter(|mana| makes(object, **mana)).count();
        if uses > 0 && !others.contains(&(uses, object)) {
            others.push((uses, object));
        }
    }
    others.sort_by_cached_key(|(uses, object)| (*uses, Reverse(spare(*object))));
    (0..=others.len()).find_map(|with| {
        pay(options, &options.cost, |option| {
            may(option)
                && !others
                    .iter()
                    .skip(with)
                    .any(|(_, object)| *object == option.source.object)
        })
    })
}

/// The payments that leave `next` castable: both costs are paid together, and what pays is dealt out from either side.
fn beside(
    options: &PayOptions,
    next: &ManaCost,
    may: impl Fn(&ManaOption) -> bool,
) -> Vec<Payment> {
    let both = plus(&options.cost, next.symbols());
    let Some(together) = pay(options, &both, &may) else {
        return Vec::new();
    };
    let among = |option: &ManaOption| taps(&together, option.source.object);
    let mut found: Vec<Payment> = pay(options, &options.cost, among).into_iter().collect();
    // The next spell takes its mana first, from what pays for both and then from everything.
    let of_all = |option: &ManaOption| may(option);
    for source in [&among as &dyn Fn(&ManaOption) -> bool, &of_all] {
        let sources: Vec<ManaOption> = options
            .sources
            .iter()
            .filter(|option| source(option))
            .cloned()
            .collect();
        let first = plain_payment(next, &ManaPool::default(), &sources, &Spend::other());
        if let Some(first) = first {
            found.extend(pay(options, &options.cost, |option| {
                source(option) && !taps(&first, option.source.object)
            }));
        }
    }
    found
}

/// Whether `payment` takes no more than `base` does: as few sources, and as few that are no land or have another use.
fn gives_no_more(payment: &Payment, base: &Payment, sources: &[ManaOption]) -> bool {
    let used = |of: &Payment, test: fn(&ManaOption) -> bool| {
        of.taps
            .iter()
            .filter(|tap| sources.iter().any(|o| o.source == **tap && test(o)))
            .count()
    };
    no_worse(payment, base, sources)
        && payment.restricted.len() >= base.restricted.len()
        && payment.pool.len() >= base.pool.len()
        && [(|o| o.other_use) as fn(&ManaOption) -> bool, |o| o.nonland]
            .into_iter()
            .all(|test| used(payment, test) <= used(base, test))
}
