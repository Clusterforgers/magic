//! How much mana a player can make now and where it comes from: the number a seat shows, worked out with the options and
//! the solver of the payments, so it agrees with what a payment can reach.
//!
//! Every permanent is open to every player, so the count of a seat is the same for everybody. What only a hand would
//! add (a Spirit Guide, a cost that exiles or discards a card from the hand) is left out for each seat alike.

use std::collections::BTreeMap;
use std::rc::Rc;

use mtg_cards::spend::SpendOn;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaSymbol, ManaType};

use crate::abilities::AbilityRef;
use crate::characteristics::{characteristics, controller_of_object};
use crate::mana::{ManaOption, ManaPool, auto_payment, can_afford, usable};
use crate::mana_bonus::Bonuses;
use crate::object::GameObject;
use crate::spend::Spend;
use crate::state::GameState;
use crate::zones::Zone;

/// The most mana the solver is asked for beyond what the sources without a price make.
const MOST_ASKED: u32 = 64;

/// One way to tap a source for mana with the changes other permanents make to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Traced {
    /// The option as a payment offers it.
    pub option: ManaOption,
    /// The mana the source makes of its own.
    pub own: Vec<ManaType>,
    /// The permanents and emblems that change the amount, each with how much more (or less) it makes of it.
    pub changed: Vec<(ObjectId, i32)>,
    /// The permanents and emblems that add mana to the tap, each with that mana.
    pub added: Vec<(ObjectId, Vec<ManaType>)>,
}

impl Traced {
    /// An option nothing has changed yet.
    pub(crate) fn new(option: ManaOption) -> Self {
        Traced {
            own: option.made(),
            option,
            changed: Vec::new(),
            added: Vec::new(),
        }
    }

    /// Notes that `source` replaced the mana, which was `before` in number.
    pub(crate) fn changed(&mut self, source: ObjectId, before: u32) {
        let more = signed(self.option.amount()) - signed(before);
        if more != 0 {
            self.changed.push((source, more));
        }
    }

    /// Notes that `source` added `mana`.
    pub(crate) fn adds(&mut self, source: ObjectId, mana: Vec<ManaType>) {
        if !mana.is_empty() {
            self.added.push((source, mana));
        }
    }

    /// The mana one use leaves its player with, its own cost paid.
    fn net(&self) -> i32 {
        signed(self.option.amount()) - signed(self.option.cost.mana_value())
    }
}

/// A count as a signed number.
fn signed(count: u32) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

/// Where a part of the mana comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManaFrom {
    /// Mana floating in the pool.
    Pool,
    /// Lands that make one mana each.
    Lands,
    /// Creatures that make one mana each.
    Creatures,
    /// Permanents of one name, by one of them.
    Named(ObjectId),
    /// What a permanent or an emblem adds to the mana of others.
    Bonus(ObjectId),
}

/// A part of the mana a player can make now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManaPart {
    /// Where it comes from.
    pub from: ManaFrom,
    /// How many sources it stands for; 0 for the pool and for a bonus.
    pub count: u32,
    /// How much mana that is; less than 0 for a rule that takes mana away.
    pub mana: i32,
    /// What it may be spent on; empty for anything, and then it is part of the total.
    pub only: Vec<SpendOn>,
}

/// The mana a player can make now, that in their pool included.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ManaNow {
    /// The most mana one payment could spend on anything.
    pub total: u32,
    /// The most of each kind, in the order of `ManaPool.counts`; a source of two kinds counts for both.
    pub kinds: [u32; 6],
    /// What the total is made of, then the mana that pays for some things alone.
    pub parts: Vec<ManaPart>,
}

/// What `player` can make now, worked out once for each kept reading of `state`.
pub fn mana_now(state: &GameState, player: PlayerId) -> ManaNow {
    crate::faces::remembered(state, crate::faces::tally_table, player, || {
        tally(state, player)
    })
}

/// What each mana ability of the permanent `id` makes as its controller uses it, whether or not it is tapped now: the
/// plain ones first (no address), then those of its rules. A card in another zone makes its own mana alone.
pub fn mana_made(state: &GameState, id: ObjectId) -> Vec<(Option<AbilityRef>, Vec<Traced>)> {
    let Some(object) = state.object(id) else {
        return Vec::new();
    };
    let plain = characteristics(state, id).map_or_default(|chars| chars.abilities);
    let printed = plain.iter().enumerate().map(|(ability, def)| {
        let mtg_cards::AbilityDef::Mana(mana) = def;
        let source = crate::mana::ManaSource {
            object: id,
            ability,
        };
        (None, vec![ManaOption::new(source, mana.produces)])
    });
    let ruled = crate::mana_ability::mana_ways(state, id)
        .into_iter()
        .map(|(address, options)| (Some(address), options));
    let traced = printed
        .chain(ruled)
        .map(|(address, options)| (address, options.into_iter().map(Traced::new).collect()));
    if object.zone() != Zone::Battlefield {
        return traced.collect();
    }
    let player = controller_of_object(state, object);
    let bonuses = bonuses(state);
    traced
        .map(|(address, options)| (address, folded(state, player, &bonuses, options)))
        .collect()
}

/// The triggered mana abilities in force, gathered once for each kept reading of `state`.
fn bonuses(state: &GameState) -> Rc<Bonuses> {
    crate::faces::remembered(state, crate::faces::bonus_table, (), || {
        Rc::new(Bonuses::of(state))
    })
}

/// `options` with what other permanents change and add, as `mana_ability::options` folds them.
fn folded(
    state: &GameState,
    player: PlayerId,
    bonuses: &Bonuses,
    options: Vec<Traced>,
) -> Vec<Traced> {
    let options = crate::mana_replace::fold_traced(state, player, options);
    bonuses.fold_traced(state, player, options)
}

/// Whether every player sees what a use of `option` takes: nothing from a hand or a library.
fn is_public(state: &GameState, option: &ManaOption) -> bool {
    option.takes.iter().flat_map(|take| &take.from).all(|id| {
        state
            .object(*id)
            .is_some_and(|object| !matches!(object.zone(), Zone::Hand(_) | Zone::Library(_)))
    })
}

/// Whether using the option asks for nothing that another source or another use could want as well.
fn needs_no_payment(option: &ManaOption) -> bool {
    !option.is_costly() && option.takes.is_empty() && option.energy == 0 && !option.repeat
}

/// `{n}`, or `n` symbols of one kind.
fn cost_of(kind: Option<ManaType>, n: u32) -> ManaCost {
    let symbol = |kind: ManaType| {
        kind.color()
            .map_or(ManaSymbol::Colorless, ManaSymbol::Colored)
    };
    match kind {
        Some(kind) => ManaCost::from_symbols((0..n).map(|_| symbol(kind))),
        None => ManaCost::from_symbols([ManaSymbol::Generic(n)]),
    }
}

/// [`mana_now`] worked out afresh.
fn tally(state: &GameState, player: PlayerId) -> ManaNow {
    let Some(seat) = state.player(player) else {
        return ManaNow::default();
    };
    let (pool, life) = (seat.mana(), seat.life());
    let mut own = crate::mana_ability::own_options(state, player);
    own.extend(crate::mana_ability::r6051_emblem_options(state, player));
    own.extend(crate::r281_mana_at_priority::on_the_board(state, player));
    let own = own
        .into_iter()
        .filter(|option| !option.priority_only && is_public(state, option))
        .map(Traced::new)
        .collect();
    let traced = folded(state, player, &bonuses(state), own);
    let spend = Spend::other();
    let options: Vec<ManaOption> = traced.iter().map(|one| one.option.clone()).collect();
    let open = usable(&options, &spend, life);
    let used = if open.iter().all(needs_no_payment) {
        best_of(
            traced
                .iter()
                .filter(|one| open.iter().any(|option| option.source == one.option.source)),
        )
    } else {
        solved(&traced, &open, pool, life, &spend)
    };
    let floating = pool.total();
    let made: i32 = used.iter().map(|one| one.net()).sum();
    let mut parts = parts_of(state, &used, floating);
    parts.extend(limited(state, pool, &traced, &spend));
    ManaNow {
        total: floating.saturating_add(u32::try_from(made).unwrap_or(0)),
        kinds: ManaType::ALL.map(|kind| most_of(kind, &open, pool, life, &spend)),
        parts,
    }
}

/// The option of each permanent that makes the most.
fn best_of<'a>(options: impl Iterator<Item = &'a Traced>) -> Vec<&'a Traced> {
    let mut best: BTreeMap<ObjectId, &Traced> = BTreeMap::new();
    for one in options {
        let kept = best.entry(one.option.source.object).or_insert(one);
        if one.net() > kept.net() {
            *kept = one;
        }
    }
    best.into_values().collect()
}

/// The uses that make the most for sources that ask for something themselves (a Signet's {1}, a creature to tap): those of
/// the largest payment of generic mana the solver finds, where it beats the sources that ask for nothing.
fn solved<'a>(
    traced: &'a [Traced],
    open: &[ManaOption],
    pool: &ManaPool,
    life: i32,
    spend: &Spend,
) -> Vec<&'a Traced> {
    let free = best_of(traced.iter().filter(|one| {
        needs_no_payment(&one.option)
            && open.iter().any(|option| option.source == one.option.source)
    }));
    let made: i32 = free.iter().map(|one| one.net()).sum();
    let least = pool
        .total()
        .saturating_add(u32::try_from(made).unwrap_or(0));
    let mut total = most(None, open, pool, life, spend);
    while total > least {
        if let Some(payment) = auto_payment(&cost_of(None, total), pool, open, life, spend) {
            return payment
                .taps
                .iter()
                .filter_map(|tap| traced.iter().find(|one| one.option.source == *tap))
                .collect();
        }
        total -= 1;
    }
    free
}

/// The most mana of `kind` the open sources make with the pool.
fn most_of(kind: ManaType, open: &[ManaOption], pool: &ManaPool, life: i32, spend: &Spend) -> u32 {
    if open.iter().all(needs_no_payment) {
        return pool.get(kind).saturating_add(sum_of(Some(kind), open));
    }
    most(Some(kind), open, pool, life, spend)
}

/// The mana one use of each source makes, of `kind` alone when it is given, whatever a use costs.
fn sum_of(kind: Option<ManaType>, options: &[ManaOption]) -> u32 {
    let mut best: BTreeMap<ObjectId, u32> = BTreeMap::new();
    for option in options {
        let made = kind.map_or_else(|| option.amount(), |kind| option.amount_of(kind));
        let kept = best.entry(option.source.object).or_default();
        *kept = (*kept).max(made);
    }
    best.values().fold(0, |sum, made| sum.saturating_add(*made))
}

/// The largest cost of `kind` (generic when none) the solver can pay, looked for upwards from what the sources without a
/// price of their own make.
fn most(
    kind: Option<ManaType>,
    open: &[ManaOption],
    pool: &ManaPool,
    life: i32,
    spend: &Spend,
) -> u32 {
    let floating = kind.map_or_else(|| pool.total(), |kind| pool.get(kind));
    let free: Vec<ManaOption> = open
        .iter()
        .filter(|one| needs_no_payment(one))
        .cloned()
        .collect();
    let least = floating.saturating_add(sum_of(kind, &free));
    if kind.is_some() && least == 0 && sum_of(kind, open) == 0 {
        return 0;
    }
    (least..least.saturating_add(MOST_ASKED))
        .find(|n| !can_afford(&cost_of(kind, n + 1), pool, open, life, spend))
        .unwrap_or(least)
}

/// The parts of the total: the pool, the lands and creatures of one mana, the rest by name, then what others add.
fn parts_of(state: &GameState, used: &[&Traced], floating: u32) -> Vec<ManaPart> {
    let mut lands = part(ManaFrom::Lands, 0, 0);
    let mut creatures = part(ManaFrom::Creatures, 0, 0);
    let mut named: Vec<(String, ManaPart)> = Vec::new();
    let mut bonuses: Vec<(String, ManaPart)> = Vec::new();
    for one in used {
        let id = one.option.source.object;
        let own = u32::try_from(one.own.len()).unwrap_or(u32::MAX);
        let own = signed(own) - signed(one.option.cost.mana_value());
        let of_type =
            |kind| characteristics(state, id).is_some_and(|chars| chars.types.contains(kind));
        if own == 1 && !one.option.sacrifice && of_type(CardType::Land) {
            join(&mut lands, own);
        } else if own == 1 && one.option.takes.is_empty() && of_type(CardType::Creature) {
            join(&mut creatures, own);
        } else {
            join(entry(&mut named, state, id, ManaFrom::Named), own);
        }
        let added = one
            .added
            .iter()
            .map(|(source, mana)| (*source, i32::try_from(mana.len()).unwrap_or(i32::MAX)));
        for (source, mana) in one.changed.iter().copied().chain(added) {
            entry(&mut bonuses, state, source, ManaFrom::Bonus).mana += mana;
        }
    }
    let pool = part(ManaFrom::Pool, 0, signed(floating));
    [lands, creatures]
        .into_iter()
        .chain(named.into_iter().map(|(_, part)| part))
        .chain(bonuses.into_iter().map(|(_, part)| part))
        .chain([pool])
        .filter(|part| part.mana != 0)
        .collect()
}

/// A part of the total.
const fn part(from: ManaFrom, count: u32, mana: i32) -> ManaPart {
    ManaPart {
        from,
        count,
        mana,
        only: Vec::new(),
    }
}

/// Adds one source of `mana` to `part`.
const fn join(part: &mut ManaPart, mana: i32) {
    part.count += 1;
    part.mana += mana;
}

/// The part of the permanents named as `id` is, begun with `from` when there is none.
fn entry<'a>(
    parts: &'a mut Vec<(String, ManaPart)>,
    state: &GameState,
    id: ObjectId,
    from: fn(ObjectId) -> ManaFrom,
) -> &'a mut ManaPart {
    let name = state.object(id).map_or_default(shown_name);
    let at = parts
        .iter()
        .position(|(kept, _)| *kept == name)
        .unwrap_or_else(|| {
            parts.push((name, part(from(id), 0, 0)));
            parts.len() - 1
        });
    &mut parts[at].1
}

/// The name that groups an object: its card's, and a name of its own for a face-down permanent, which tells nothing.
fn shown_name(object: &GameObject) -> String {
    if object.face_down().is_some() {
        return format!("#{}", object.id().0);
    }
    object.card().name.clone()
}

/// The mana that pays for some things alone, over what its source makes for anything: a part for each name and use.
fn limited(state: &GameState, pool: &ManaPool, traced: &[Traced], spend: &Spend) -> Vec<ManaPart> {
    let mut parts: Vec<(String, ManaPart)> = Vec::new();
    let mut add =
        |name: String, from: ManaFrom, count: u32, mana: i32, only: &[SpendOn]| match parts
            .iter_mut()
            .find(|(kept, part)| *kept == name && part.only == only)
        {
            Some((_, kept)) => {
                kept.count += count;
                kept.mana += mana;
            }
            None => parts.push((
                name,
                ManaPart {
                    from,
                    count,
                    mana,
                    only: only.to_vec(),
                },
            )),
        };
    for held in pool
        .restricted()
        .iter()
        .filter(|one| !spend.allows(&one.only))
    {
        add(String::new(), ManaFrom::Pool, 0, 1, &held.only);
    }
    let mut objects: Vec<ObjectId> = traced.iter().map(|one| one.option.source.object).collect();
    objects.dedup();
    for id in objects {
        let of = || {
            traced
                .iter()
                .filter(move |one| one.option.source.object == id)
        };
        let open = best_of(of().filter(|one| spend.allows(&one.option.only)));
        let free = open.first().map_or(0, |one| one.net());
        let lean = best_of(of().filter(|one| !spend.allows(&one.option.only)));
        if let Some(best) = lean.first().filter(|one| one.net() > free) {
            let name = state.object(id).map_or_default(shown_name);
            let more = best.net() - free;
            add(name, ManaFrom::Named(id), 1, more, &best.option.only);
        }
        let extra = open.first().or(lean.first());
        for extra in extra.iter().flat_map(|one| &one.option.r120_restricted) {
            let name = state.object(id).map_or_default(shown_name);
            let more = i32::try_from(extra.mana.len()).unwrap_or(i32::MAX);
            add(name, ManaFrom::Named(id), 1, more, &extra.only);
        }
    }
    parts.into_iter().map(|(_, part)| part).collect()
}

#[cfg(test)]
mod tests;
