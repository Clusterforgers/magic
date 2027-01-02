//! What a payment puts at stake for its payer (`docs/engine.md`, Payment): the cards and abilities they hold that one way
//! to pay leaves castable and another does not. It reads the payer's own hand, so only the payer is told of it and a seat
//! is paid for by it only behind a wait the others cannot tell from a question.

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaSymbol, ManaType};
use serde::{Deserialize, Serialize};

use crate::ability_reader;
use crate::characteristics::{characteristics, controller_of};
use crate::decision::PayOptions;
use crate::help::Help;
use crate::keywords::has_keyword;
use crate::mana::{ManaOption, ManaPool, Payment, auto_payment_with, can_afford_with};
use crate::price::Price;
use crate::resolve::zone_kind;
use crate::spend::Spend;
use crate::state::GameState;
use crate::ways;
use crate::zones::Zone;

/// The most sets of sources that are compared; past it the payment counts as one that matters.
const MOST_SETS: usize = 256;
/// The most cards and abilities of the payer that are looked at.
const MOST_WANTS: usize = 12;

/// A card or an ability of the payer's that they could still pay for after one way to pay, and not after another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AtStake {
    /// The card, or the source of the ability.
    pub object: ObjectId,
    /// What it costs, one for each way it can be cast or activated.
    pub costs: Vec<ManaCost>,
    /// Whether an ability of it is meant, not the card.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub ability: bool,
}

/// What the ways to pay a cost differ in for the payer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)] // independent facts of one payment
pub struct Stakes {
    /// What one way to pay leaves in reach and another does not, each with whether the proposed payment leaves it.
    pub wants: Vec<(AtStake, bool)>,
    /// The proposed payment takes nothing but plain mana of lands and artifacts with no other use.
    pub plain: bool,
    /// Another payment takes something else than plain mana: a creature, a Treasure, life, a card.
    pub others_give: bool,
    /// No other payment leaves the payer more of what they hold, two at a time counted too, and it is plain.
    pub settled: bool,
    /// Every payment of plain sources leaves the same of it.
    pub equal: bool,
}

/// What is at stake in the payment `options` asks of `payer`; `None` where the ways are too many to compare or the game has
/// no payment to propose.
pub(crate) fn stakes(state: &GameState, payer: PlayerId, options: &PayOptions) -> Option<Stakes> {
    let proposal = options.proposal.as_deref()?;
    let wants = wants(state, payer, options);
    let all = crate::priority::mana_options(state, payer);
    let sets = payments(state, options)?;
    let pairs: Vec<ManaCost> = wants
        .iter()
        .enumerate()
        .flat_map(|(at, one)| {
            wants[at + usize::from(!one.ability)..]
                .iter()
                .flat_map(|other| one.costs.iter().zip(&other.costs))
        })
        .map(|(one, other)| plus(one, other.symbols()))
        .collect();
    let left = |payment: &Payment| -> (Vec<bool>, Vec<bool>) {
        let rest: Vec<ManaOption> = all
            .iter()
            .filter(|option| !taps(payment, option.source.object))
            .cloned()
            .collect();
        let alone = wants
            .iter()
            .map(|want| want.costs.iter().any(|cost| pays(cost, &rest)))
            .collect();
        let both = pairs.iter().map(|cost| pays(cost, &rest)).collect();
        (alone, both)
    };
    let own = left(proposal);
    let gives = |payment: &Payment| gives(state, options, payment);
    let plain = !gives(proposal);
    let (mut settled, mut equal, mut others_give) = (plain, true, !options.help().is_empty());
    let mut kept: Vec<(bool, bool)> = own.0.iter().map(|held| (*held, !*held)).collect();
    for set in &sets {
        let more = gives(set);
        others_give |= more;
        let other = left(set);
        for (seen, held) in kept.iter_mut().zip(&other.0) {
            (seen.0, seen.1) = (seen.0 || *held, seen.1 || !*held);
        }
        let better = |one: &[bool], two: &[bool]| one.iter().zip(two).any(|(a, b)| *a && !*b);
        settled &= !better(&other.0, &own.0) && !better(&other.1, &own.1);
        equal &= more || other == own;
    }
    let at_stake = wants
        .into_iter()
        .zip(own.0)
        .zip(kept)
        .filter(|(_, (keeps, loses))| *keeps && *loses)
        .map(|(one, _)| one)
        .collect();
    Some(Stakes {
        wants: at_stake,
        plain,
        others_give,
        settled,
        equal,
    })
}

/// Whether `payment` takes more than plain mana: life, help, a creature, a source with another use or one that does more
/// than add mana.
fn gives(state: &GameState, options: &PayOptions, payment: &Payment) -> bool {
    payment.life > 0
        || !(payment.convoke.is_empty() && payment.improvise.is_empty() && payment.delve.is_empty())
        || options
            .sources
            .iter()
            .filter(|option| payment.taps.contains(&option.source))
            .any(|option| {
                !crate::mana::is_plain(option)
                    || option.other_use
                    || characteristics(state, option.source.object)
                        .is_some_and(|looks| looks.is_creature())
            })
}

/// What `payer` holds beside what they pay for now: the cards they may cast and the abilities they may activate, each
/// with its costs.
fn wants(state: &GameState, payer: PlayerId, options: &PayOptions) -> Vec<AtStake> {
    let own_turn = state.active_player() == Some(payer);
    let mut found: Vec<AtStake> = Vec::new();
    let mut add = |object: ObjectId, costs: Vec<ManaCost>, ability: bool| {
        let costs: Vec<ManaCost> = costs.into_iter().filter(|c| c.mana_value() > 0).collect();
        if !costs.is_empty()
            && !found
                .iter()
                .any(|one| one.costs == costs && one.ability == ability)
        {
            found.push(AtStake {
                object,
                costs,
                ability,
            });
        }
    };
    let paid = options.ability.is_none().then_some(options.spell);
    let hand = state.zone(Zone::Hand(payer)).to_vec();
    for id in hand.iter().copied().chain(ways::elsewhere(state, payer)) {
        let Some(card) = state.object(id).filter(|_| Some(id) != paid) else {
            continue;
        };
        // What the payer has not seen is no reason of theirs.
        if matches!(card.zone(), Zone::Library(_)) || card.owner() != payer {
            continue;
        }
        let quick = card.base_types().contains(CardType::Instant)
            || has_keyword(state, id, &Keyword::Flash);
        if !(own_turn || quick) {
            continue;
        }
        let tax = match card.zone() {
            Zone::Command(_) => state.commander_tax(id),
            _ => 0,
        };
        let printed = card.card();
        let faces = if printed.faces.is_empty() {
            std::slice::from_ref(printed)
        } else {
            &printed.faces
        };
        let in_hand = matches!(card.zone(), Zone::Hand(_) | Zone::Command(_));
        let first = faces.iter().filter(|_| in_hand);
        let others = ways::of(state, payer, id);
        let costs = first
            .filter_map(|face| face.mana_cost.clone())
            .chain(others.iter().filter_map(|way| way.mana.clone()))
            .map(|cost| plus(&cost, &[ManaSymbol::Generic(tax)]));
        add(id, costs.collect(), false);
    }
    let here = state.zone(Zone::Battlefield).iter().copied();
    let own = here.filter(|id| controller_of(state, *id) == Some(payer));
    let graveyard = state.zone(Zone::Graveyard(payer)).iter().copied();
    for id in own.chain(hand.iter().copied()).chain(graveyard) {
        let Some(zone) = state.object(id).map(crate::object::GameObject::zone) else {
            continue;
        };
        for (address, rules) in ability_reader::abilities_of(state, id) {
            if rules.is_mana_ability() {
                continue;
            }
            let Ability::Activated { cost, .. } = &*rules else {
                continue;
            };
            if !ability_reader::works_in(&rules, zone_kind(zone)) {
                continue;
            }
            let Ok(price) = Price::of(cost) else {
                continue;
            };
            let now = options.ability.as_deref() == Some(&address);
            let tapped = state
                .object(id)
                .and_then(crate::object::GameObject::permanent)
                .is_some_and(|permanent| permanent.tapped);
            if price.tap && (tapped || now) || price.moves_source() && now {
                continue;
            }
            if let Some(mana) = price.mana {
                add(id, vec![mana], true);
            }
        }
    }
    found.truncate(MOST_WANTS);
    found
}

fn plus(cost: &ManaCost, more: &[ManaSymbol]) -> ManaCost {
    ManaCost::from_symbols(cost.symbols().iter().chain(more).copied())
}

fn pays(cost: &ManaCost, sources: &[ManaOption]) -> bool {
    can_afford_with(
        cost,
        &ManaPool::default(),
        sources,
        Help::NONE,
        0,
        &Spend::other(),
    )
}

fn taps(payment: &Payment, object: ObjectId) -> bool {
    payment.taps.iter().any(|tap| tap.object == object)
}

/// What tells one source from another here: each mana it makes, and what using it takes.
type Sign = Vec<(Vec<ManaType>, [bool; 7])>;

/// The payments of the cost with mana alone that tap nothing for nothing, one for each different set of sources; `None` past
/// [`MOST_SETS`].
fn payments(state: &GameState, options: &PayOptions) -> Option<Vec<Payment>> {
    let mut objects: Vec<(Sign, Vec<Vec<ManaOption>>)> = Vec::new();
    let mut by: Vec<(ObjectId, Vec<ManaOption>)> = Vec::new();
    for option in &options.sources {
        match by.iter_mut().find(|(id, _)| *id == option.source.object) {
            Some((_, held)) => held.push(option.clone()),
            None => by.push((option.source.object, vec![option.clone()])),
        }
    }
    for (id, held) in by {
        let creature = characteristics(state, id).is_some_and(|looks| looks.is_creature());
        let mut sign: Sign = held
            .iter()
            .map(|o| {
                let is = [
                    o.extra,
                    o.gives_up(),
                    o.other_use,
                    o.nonland,
                    creature,
                    o.life > 0 || o.energy > 0,
                    o.is_costly() || !o.takes.is_empty() || !o.only.is_empty(),
                ];
                (o.made(), is)
            })
            .collect();
        sign.sort();
        match objects.iter_mut().find(|(one, _)| *one == sign) {
            Some((_, same)) => same.push(held),
            None => objects.push((sign, vec![held])),
        }
    }
    let kinds: Vec<Vec<Vec<ManaOption>>> = objects.into_iter().map(|(_, held)| held).collect();
    let mut search = Search {
        options,
        kinds: &kinds,
        tries: 0,
        found: Vec::new(),
    };
    search.take(
        0,
        &mut Vec::new(),
        0,
        usize::try_from(options.pool.total()).unwrap_or(0),
    );
    (search.tries <= MOST_SETS).then_some(search.found)
}

struct Search<'a> {
    options: &'a PayOptions,
    kinds: &'a [Vec<Vec<ManaOption>>],
    tries: usize,
    found: Vec<Payment>,
}

impl Search<'_> {
    /// Adds to `taken`, which are `count` permanents that make `made` mana, every number of sources of each kind from `at`
    /// on, until they pay.
    fn take(&mut self, at: usize, taken: &mut Vec<ManaOption>, count: usize, made: usize) {
        let PayOptions {
            cost, pool, spend, ..
        } = self.options;
        let owed = usize::try_from(cost.mana_value()).unwrap_or(usize::MAX);
        if made >= owed {
            self.tries += 1;
            let paid = auto_payment_with(cost, pool, taken, Help::NONE, 0, spend);
            if let Some(payment) = paid {
                if payment.taps.len() == count {
                    self.found.push(payment);
                }
                return;
            }
        }
        for (at, kind) in self.kinds.iter().enumerate().skip(at) {
            let held = taken.len();
            for (more, one) in kind.iter().enumerate() {
                if count + more >= owed || self.tries > MOST_SETS {
                    break;
                }
                taken.extend(one.iter().cloned());
                self.take(
                    at + 1,
                    taken,
                    count + more + 1,
                    made + (more + 1) * most(one),
                );
            }
            taken.truncate(held);
        }
    }
}

/// The most mana one use of a permanent with these options makes.
fn most(options: &[ManaOption]) -> usize {
    options.iter().map(|o| o.made().len()).max().unwrap_or(0)
}
