//! `ChooseCards`: a player picks cards from a list (discard, sacrifice; search and reveal follow).
//!
//! An effect asks through [`pick_cards`]: a player with no more cards to choose from than they must take takes them
//! all and is not asked; any other is asked, the answer is logged as `ChoiceMade` and the step runs again and reads
//! it from the journal (`docs/cards-dsl.md`, Execution).

use std::collections::BTreeMap;

use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use super::Choice;
use crate::answers::Outcome;
use crate::decision::{Decision, DecisionKind};
use crate::error::{EngineError, IllegalAnswer};
use crate::events::Event;
use crate::resolve::{Cx, ResolveError};

/// The cards a player may choose from and how many.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CardsOptions {
    /// The object whose effect asks.
    pub source: ObjectId,
    /// The cards that may be chosen.
    pub from: Vec<ObjectId>,
    /// The fewest to choose.
    pub min: u32,
    /// The most to choose.
    pub max: u32,
    /// What the choice is for, in the words of a card ("Discard a card."); empty when the engine gave none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<String>", optional))]
    pub text: String,
    /// Whether the cast or activation may still be backed out of by answering with no cards: nothing is logged until
    /// it is paid for. Asked only for an announcement, whose questions take at least one card.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub can_cancel: bool,
    /// No two cards chosen may share a name ("with different names", CR 201.3).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub one_per_name: bool,
    /// The values of the cards chosen add up to at most a most ("with total power 4 or less").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub total: Option<Box<CardsTotal>>,
    /// The group of each card of `from`, in its order: no two cards chosen may be of one group ("with different
    /// powers"); no such rule when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<u32>>", optional))]
    pub groups: Vec<u32>,
    /// What each card of `from` can stand for, in its order, as the bits of a number: every card chosen stands for a kind
    /// of its own ("an artifact, a creature and a land"); no such rule when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<u32>>", optional))]
    pub kinds: Vec<u32>,
    /// The cards of `from` already chosen as targets of the spell or ability whose cost asks, when taking them moves
    /// them: such a target is a new object by then and the spell or ability will not reach it (CR 400.7, 608.2b).
    #[serde(default, skip_serializing_if = "crate::choose::none_listed")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub targeted: Box<Vec<ObjectId>>,
}

/// The most the values of the cards chosen may add up to, or the total they must make, and the value of each card
/// offered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CardsTotal {
    /// The most the values may add up to; with `exact`, what they must add up to.
    pub most: i32,
    /// The values must add up to exactly `most` ("other artifacts you control with total mana value X"). Left out
    /// means at most.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub exact: bool,
    /// The values must add up to `most` or more ("creatures with total power 12 or greater").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub least: bool,
    /// No card at all is an answer too, and nothing between it and the total ("exactly two cards").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub or_none: bool,
    /// The value (power or mana value) of each card, in the order of `from`; a negative power subtracts. Empty when `kinds`
    /// counts instead.
    pub values: Vec<i32>,
    /// What each card of `from` counts for, in its order, as the bits of a number, when the total is how many different ones
    /// the cards chosen have among them ("four or more card types among them").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<u32>>", optional))]
    pub kinds: Vec<u32>,
    /// What the values are, in words ("power", "mana value", "cards", "card types").
    pub stat: String,
}

impl CardsTotal {
    /// What the cards at `places` of the offer make together.
    fn made(&self, places: impl Iterator<Item = usize>) -> i64 {
        if self.kinds.is_empty() {
            return places
                .filter_map(|at| self.values.get(at))
                .map(|value| i64::from(*value))
                .sum();
        }
        let among = places
            .filter_map(|at| self.kinds.get(at))
            .fold(0, |all, kinds| all | kinds);
        i64::from(among.count_ones())
    }

    /// Why a set that makes `sum` falls short of the least total, by what it counts.
    fn too_little(&self, sum: i64) -> IllegalAnswer {
        let needed = u32::try_from(self.most).unwrap_or(0);
        let got = u32::try_from(sum.max(0)).unwrap_or(u32::MAX);
        match self.stat.as_str() {
            "power" => IllegalAnswer::TooLittlePower { needed, got },
            "mana value" => IllegalAnswer::TooLittleValue { needed, got },
            "card types" => IllegalAnswer::TooFewCardTypes { needed, got },
            _ => IllegalAnswer::WrongPick("cards of at least the total asked"),
        }
    }
}

impl CardsOptions {
    /// The place of each of `cards` in the offer.
    fn places<'a>(&'a self, cards: &'a [ObjectId]) -> impl Iterator<Item = usize> + 'a {
        (cards.iter()).filter_map(|card| self.from.iter().position(|offered| offered == card))
    }

    /// `cards` when they are a set the total allows, else that set filled up from the others offered, one of each group,
    /// until it makes the total; `None` when no set does.
    fn making_total(&self, total: &CardsTotal, cards: &[ObjectId]) -> Option<Vec<ObjectId>> {
        if check(self, cards).is_ok() {
            return Some(cards.to_vec());
        }
        let most = i64::from(total.most);
        let mut taken: Vec<ObjectId> = Vec::new();
        for card in cards.iter().chain(&self.from) {
            let made = total.made(self.places(&taken));
            if made >= most {
                break;
            }
            taken.push(*card);
            let more = total.made(self.places(&taken));
            // A card adds to the set, takes it no further than an exact total, and shares no group with another.
            let fits = more > made && !(total.exact && more > most);
            let group = |card: &ObjectId| {
                let at = self.from.iter().position(|offered| offered == card)?;
                self.groups.get(at)
            };
            let (last, earlier) = taken
                .split_last()
                .map_or((None, &[][..]), |(l, e)| (Some(l), e));
            let alike = last.is_some_and(|last| {
                earlier.contains(last)
                    || group(last).is_some() && earlier.iter().any(|one| group(one) == group(last))
            });
            if !fits || alike {
                taken.pop();
            }
        }
        if check(self, &taken).is_ok() {
            Some(taken)
        } else {
            self.reaching(total, cards)
        }
    }

    /// The smallest set of the cards offered, no fewer than the fewest, that makes the total, one of each group, `cards`
    /// before the others; `None` when no set does.
    fn reaching(&self, total: &CardsTotal, cards: &[ObjectId]) -> Option<Vec<ObjectId>> {
        /// The most different sums and numbers of cards kept.
        const SUMS: usize = 1 << 12;
        let most = i64::from(total.most);
        let mut order: Vec<usize> = Vec::new();
        for at in self.places(cards).chain(0..self.from.len()) {
            if !order.contains(&at) {
                order.push(at);
            }
        }
        let mut apart: Vec<Vec<usize>> = Vec::new();
        for at in &order {
            let group = self.groups.get(*at);
            let alike = (apart.iter_mut()).find(|one| {
                group.is_some() && one.first().and_then(|one| self.groups.get(*one)) == group
            });
            match alike {
                Some(alike) => alike.push(*at),
                None => apart.push(vec![*at]),
            }
        }
        // The first places that make each sum, or each set of kinds, with each number of cards.
        let mut sums: BTreeMap<(usize, i64), Vec<usize>> = BTreeMap::from([((0, 0), Vec::new())]);
        let fewest = usize::try_from(self.min).unwrap_or(usize::MAX);
        let greatest = usize::try_from(self.max).unwrap_or(usize::MAX);
        let made = |places: &[usize]| total.made(places.iter().copied());
        let makes = |places: &[usize]| {
            places.len() >= fewest && (made(places) == most || !total.exact && made(places) > most)
        };
        for alike in &apart {
            for ((count, sum), places) in sums.clone() {
                if count >= greatest || !total.exact && makes(&places) {
                    continue;
                }
                for at in alike {
                    let next = if total.kinds.is_empty() {
                        let next = sum + i64::from(total.values.get(*at).copied().unwrap_or(0));
                        if total.exact { next } else { next.min(most) }
                    } else {
                        sum | i64::from(total.kinds.get(*at).copied().unwrap_or(0))
                    };
                    let key = (count + 1, next);
                    if sums.len() < SUMS && !sums.contains_key(&key) {
                        let mut more = places.clone();
                        more.push(*at);
                        sums.insert(key, more);
                    }
                }
            }
        }
        let set = sums.into_values().find(|places| makes(places))?;
        let set: Vec<ObjectId> = set.into_iter().map(|at| self.from[at]).collect();
        check(self, &set).is_ok().then_some(set)
    }

    /// `cards` with the ones of the greatest value left out until the rest fit the total, if the options have one, or the
    /// least of the cards offered where that leaves too few. A total
    /// to reach is filled up to it from the other cards offered, and `cards` stay as they are when nothing reaches it. An
    /// exact total takes a set that makes it, as many of `cards` first as it can, then other cards offered; `cards` as
    /// they are when no set of at least the fewest cards makes it. A total that no card at all answers too takes a set that
    /// makes it or none.
    pub fn within_total(&self, mut cards: Vec<ObjectId>) -> Vec<ObjectId> {
        let Some(total) = &self.total else {
            return cards;
        };
        if total.or_none {
            return self.making_total(total, &cards).unwrap_or_default();
        }
        if total.least {
            return self.making_total(total, &cards).unwrap_or(cards);
        }
        let value = |card: &ObjectId| {
            self.from
                .iter()
                .position(|offered| offered == card)
                .and_then(|at| total.values.get(at))
                .map_or(0, |value| i64::from(*value))
        };
        if total.exact {
            let mut order: Vec<ObjectId> = Vec::new();
            for card in cards.iter().chain(&self.from) {
                if self.from.contains(card) && !order.contains(card) {
                    order.push(*card);
                }
            }
            let values: Vec<i64> = order.iter().map(value).collect();
            // The set takes every zero value it can, so it is empty only when no card of value 0 is offered.
            return making(&values, i64::from(total.most))
                .map(|taken| taken.into_iter().map(|at| order[at]).collect())
                .filter(|taken: &Vec<ObjectId>| check(self, taken).is_ok())
                .or_else(|| self.reaching(total, &cards))
                .unwrap_or(cards);
        }
        while cards.iter().map(value).sum::<i64>() > i64::from(total.most) {
            let Some(at) = (0..cards.len()).max_by_key(|at| value(&cards[*at])) else {
                break;
            };
            cards.remove(at);
        }
        if check(self, &cards).is_ok() {
            return cards;
        }
        // Too few are left, or two of one group: the least of each group leave the most room.
        let mut order: Vec<usize> = (0..self.from.len()).collect();
        order.sort_by_key(|at| total.values.get(*at));
        let mut set = first_of_each(&order, |at| {
            Some(
                self.groups
                    .get(at)
                    .map_or((None, at), |group| (Some(*group), 0)),
            )
        });
        set.truncate(usize::try_from(self.min).unwrap_or(usize::MAX));
        let set: Vec<ObjectId> = set.into_iter().map(|at| self.from[at]).collect();
        if check(self, &set).is_ok() {
            set
        } else {
            cards
        }
    }

    /// The options cut to the first card of each group (the greatest for a total to reach), or to cards that stand for as
    /// many kinds as can be, so any pick of them is legal; unchanged without groups and kinds.
    #[must_use]
    pub fn one_per_group(&self) -> CardsOptions {
        if !self.kinds.is_empty() {
            return self.cut(&super::kinds::most_together(&self.kinds));
        }
        if self.groups.is_empty() {
            return self.clone();
        }
        let reach = self.total.as_ref().filter(|total| total.least);
        let worth = |at: usize| reach.map_or(0, |total| total.made(std::iter::once(at)));
        let mut kept: Vec<usize> = Vec::new();
        for (at, group) in self.groups.iter().enumerate().take(self.from.len()) {
            let alike = |one: &&mut usize| self.groups.get(**one) == Some(group);
            match kept.iter_mut().find(alike) {
                None => kept.push(at),
                Some(one) if worth(at) > worth(*one) => *one = at,
                Some(_) => {}
            }
        }
        self.cut(&kept)
    }

    /// The options with the cards at the places `kept` alone, which no group and no kind keeps apart any more.
    fn cut(&self, kept: &[usize]) -> CardsOptions {
        let from: Vec<ObjectId> = (kept.iter())
            .filter_map(|at| self.from.get(*at).copied())
            .collect();
        // The values of a total follow the cards kept.
        let total = self.total.as_ref().map(|total| {
            Box::new(CardsTotal {
                values: kept
                    .iter()
                    .filter_map(|at| total.values.get(*at).copied())
                    .collect(),
                kinds: kept
                    .iter()
                    .filter_map(|at| total.kinds.get(*at).copied())
                    .collect(),
                ..(**total).clone()
            })
        });
        let max = self.max.min(u32::try_from(from.len()).unwrap_or(u32::MAX));
        CardsOptions {
            from,
            max,
            min: self.min.min(max),
            groups: Vec::new(),
            kinds: Vec::new(),
            total,
            ..self.clone()
        }
    }
}

/// The positions of `values` that add up to exactly `total`, each taken whenever the ones after it can still make the
/// rest, so the earliest are kept; `None` when no set makes it. A negative value is never taken.
fn making(values: &[i64], total: i64) -> Option<Vec<usize>> {
    let total = usize::try_from(total).ok()?;
    let size = |value: i64| usize::try_from(value).ok();
    // `reach[at][sum]`: the values from `at` on make `sum`.
    let mut reach = vec![vec![false; total + 1]; values.len() + 1];
    reach[values.len()][0] = true;
    for at in (0..values.len()).rev() {
        for sum in 0..=total {
            let with = size(values[at])
                .and_then(|value| sum.checked_sub(value))
                .is_some_and(|rest| reach[at + 1][rest]);
            reach[at][sum] = reach[at + 1][sum] || with;
        }
    }
    if !reach[0][total] {
        return None;
    }
    let mut left = total;
    let mut taken = Vec::new();
    for (at, value) in values.iter().enumerate() {
        if let Some(rest) = size(*value).and_then(|value| left.checked_sub(value))
            && reach[at + 1][rest]
        {
            taken.push(at);
            left = rest;
        }
    }
    Some(taken)
}

/// The cards chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CardsChoice(pub Vec<ObjectId>);

/// Checks that `cards` are all among the cards offered, each once, and between `min` and `max` of them.
pub(crate) fn check(options: &CardsOptions, cards: &[ObjectId]) -> Result<(), IllegalAnswer> {
    for (at, card) in cards.iter().enumerate() {
        if cards[..at].contains(card) {
            return Err(IllegalAnswer::Duplicate("card"));
        }
        if !options.from.contains(card) {
            return Err(IllegalAnswer::NotOffered("card"));
        }
    }
    if let Some(total) = &options.total
        && !(total.or_none && cards.is_empty())
    {
        let sum = total.made(options.places(cards));
        if total.least && sum < i64::from(total.most) {
            return Err(total.too_little(sum));
        }
        if !total.least && sum > i64::from(total.most) {
            return Err(IllegalAnswer::NotOffered("cards over the total"));
        }
        if total.exact && sum != i64::from(total.most) {
            return Err(IllegalAnswer::WrongPick("cards of exactly the total asked"));
        }
    }
    if !options.groups.is_empty() {
        let group_of = |card: &ObjectId| {
            options
                .from
                .iter()
                .position(|offered| offered == card)
                .and_then(|at| options.groups.get(at))
        };
        for (at, card) in cards.iter().enumerate() {
            if cards[..at]
                .iter()
                .any(|earlier| group_of(earlier) == group_of(card))
            {
                return Err(IllegalAnswer::Duplicate("card of one kind"));
            }
        }
    }
    if !options.kinds.is_empty() {
        let kinds: Vec<u32> = (cards.iter())
            .filter_map(|card| options.from.iter().position(|offered| offered == card))
            .filter_map(|at| options.kinds.get(at).copied())
            .collect();
        if !super::kinds::stand_together(&kinds) {
            return Err(IllegalAnswer::Duplicate("card of one kind"));
        }
    }
    let count = u32::try_from(cards.len()).unwrap_or(u32::MAX);
    let expected = if count < options.min {
        options.min
    } else if count > options.max {
        options.max
    } else {
        return Ok(());
    };
    Err(IllegalAnswer::WrongCount {
        expected: usize::try_from(expected).unwrap_or(usize::MAX),
        got: cards.len(),
    })
}

/// How many different names the cards carry.
pub(crate) fn names_among(state: &crate::state::GameState, cards: &[ObjectId]) -> usize {
    let mut seen: Vec<&str> = Vec::new();
    for id in cards {
        if let Some(object) = state.object(*id) {
            let name = object.card().name.as_str();
            if !seen.contains(&name) {
                seen.push(name);
            }
        }
    }
    seen.len()
}

/// Checks that no two of the cards share a name.
pub(crate) fn check_names(
    state: &crate::state::GameState,
    cards: &[ObjectId],
) -> Result<(), IllegalAnswer> {
    if names_among(state, cards) == cards.len() {
        Ok(())
    } else {
        Err(IllegalAnswer::Duplicate("card name"))
    }
}

/// Checks the answer against the options it answers. Cards chosen while a spell or ability is announced are kept for
/// the step that asked, and no cards back out of it when the options say it may be; cards chosen by an effect are
/// logged for the step that asked.
pub(crate) fn answer(
    player: PlayerId,
    options: &CardsOptions,
    choice: CardsChoice,
    announcing: bool,
) -> Result<Outcome, EngineError> {
    if announcing && options.can_cancel && choice.0.is_empty() {
        return Ok(Outcome::CancelCast);
    }
    check(options, &choice.0)?;
    Ok(if announcing {
        Outcome::Cards(choice.0)
    } else {
        Outcome::Events(vec![Event::ChoiceMade {
            player,
            choice: Choice::Cards(choice.0),
        }])
    })
}

/// One player who takes cards from a list, and what the choice is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chooser {
    /// Who chooses; any seat.
    pub(crate) player: PlayerId,
    /// The cards they may take.
    pub(crate) from: Vec<ObjectId>,
    /// How many they take.
    pub(crate) take: usize,
    /// The question in the words of a card.
    pub(crate) text: String,
}

/// How far the choices of a step have come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Picked {
    /// Everyone has chosen or had nothing to choose: the cards each takes, in the order of the choosers.
    Done(Vec<(PlayerId, Vec<ObjectId>)>),
    /// The next player who has to choose is asked.
    Ask(Decision),
}

/// Walks the choosers in order and reads the answers already given to this step from its journal.
///
/// A chooser who takes nothing, or has no more cards than they take, takes them all and is not asked. The others
/// are asked one at a time, so a step with k questions runs k + 1 times and finds the same candidates every time.
pub(crate) fn pick_cards(cx: &Cx<'_>, choosers: &[Chooser]) -> Result<Picked, ResolveError> {
    let selections: Vec<Selection> = choosers
        .iter()
        .map(|chooser| Selection {
            one_per_name: false,
            player: chooser.player,
            from: chooser.from.clone(),
            min: chooser.take,
            max: chooser.take,
            text: chooser.text.clone(),
            groups: Vec::new(),
            kinds: Vec::new(),
        })
        .collect();
    pick_selections(cx, &selections)
}

/// One player who takes between `min` and `max` of the cards in a list, and what the choice is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Selection {
    /// No two cards taken may share a name; the most is then the number of names on offer.
    pub(crate) one_per_name: bool,
    /// The group of each card of `from`: no two cards taken may be of one group; no such rule when empty.
    pub(crate) groups: Vec<u32>,
    /// What each card of `from` can stand for, as in `CardsOptions::kinds`.
    pub(crate) kinds: Vec<u32>,
    /// Who chooses; any seat.
    pub(crate) player: PlayerId,
    /// The cards they may take.
    pub(crate) from: Vec<ObjectId>,
    /// The fewest they take.
    pub(crate) min: usize,
    /// The most they take.
    pub(crate) max: usize,
    /// The question in the words of a card.
    pub(crate) text: String,
}

/// The fewest and the most cards of `selection` that can be taken together: no two of one name or group, each for a kind of
/// its own, and within the most of `total`; a total to reach sets no most.
pub(crate) fn bounds_together(
    state: &crate::state::GameState,
    selection: &Selection,
    total: Option<&CardsTotal>,
) -> (usize, usize) {
    let limit = total.filter(|total| !total.exact && !total.least && total.kinds.is_empty());
    let value = |at: usize| {
        let value = limit.and_then(|total| total.values.get(at));
        value.copied().unwrap_or(0)
    };
    // One card of each name and of each group, the one that leaves most of the total to the others.
    let mut kept: Vec<usize> = (0..selection.from.len()).collect();
    kept.sort_by_key(|at| value(*at));
    if selection.one_per_name {
        let name = |at: usize| {
            let object = selection.from.get(at).and_then(|id| state.object(*id));
            object.map(|object| object.card().name.as_str())
        };
        kept = first_of_each(&kept, name);
    }
    if !selection.groups.is_empty() {
        kept = first_of_each(&kept, |at| selection.groups.get(at).copied());
    }
    let mut most = selection.max.min(kept.len());
    if !selection.kinds.is_empty() {
        most = most.min(super::kinds::most_together(&selection.kinds).len());
    }
    if let Some(total) = limit {
        let values: Vec<i32> = kept.iter().map(|at| value(*at)).collect();
        most = most.min(fit_together(&values, total.most));
    }
    (selection.min.min(most), most)
}

/// The first of `places` with each key; those with none are left out.
fn first_of_each<K: PartialEq>(places: &[usize], key: impl Fn(usize) -> Option<K>) -> Vec<usize> {
    let mut seen: Vec<K> = Vec::new();
    let new = |at: &usize| {
        let Some(key) = key(*at).filter(|key| !seen.contains(key)) else {
            return false;
        };
        seen.push(key);
        true
    };
    places.iter().copied().filter(new).collect()
}

/// How many of `values`, the least first, add up to at most `most`.
fn fit_together(values: &[i32], most: i32) -> usize {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let sums = sorted.iter().scan(0_i64, |sum, value| {
        *sum += i64::from(*value);
        Some(*sum)
    });
    sums.collect::<Vec<_>>()
        .iter()
        .rposition(|sum| *sum <= i64::from(most))
        .map_or(0, |at| at + 1)
}

/// [`pick_cards`] for players who take a number of cards within bounds.
///
/// A selection that takes nothing, or whose list has no more cards than the fewest to take, takes them all and is
/// not asked; the others are asked for between `min` and as many as `max` and the list allow.
pub(crate) fn pick_selections(
    cx: &Cx<'_>,
    selections: &[Selection],
) -> Result<Picked, ResolveError> {
    pick_selections_within(cx, selections, &[])
}

/// [`pick_selections`] where the selection at each index of `totals` that holds one keeps the values of its cards
/// within that total.
pub(crate) fn pick_selections_within(
    cx: &Cx<'_>,
    selections: &[Selection],
    totals: &[Option<CardsTotal>],
) -> Result<Picked, ResolveError> {
    let mut answers = cx.journal().iter();
    let mut taken = Vec::with_capacity(selections.len());
    for (at, selection) in selections.iter().enumerate() {
        let total = totals.get(at).cloned().flatten().map(Box::new);
        let (fewest, most) = bounds_together(cx.state(), selection, total.as_deref());
        if most == 0 {
            taken.push((selection.player, Vec::new()));
        } else if selection.from.len() <= fewest {
            taken.push((selection.player, selection.from.clone()));
        } else {
            let options = CardsOptions {
                source: cx.scope.source.id,
                from: selection.from.clone(),
                min: u32::try_from(fewest).unwrap_or(u32::MAX),
                max: u32::try_from(most).unwrap_or(u32::MAX),
                text: selection.text.clone(),
                can_cancel: false,
                one_per_name: selection.one_per_name,
                total,
                groups: selection.groups.clone(),
                kinds: selection.kinds.clone(),
                targeted: Box::default(),
            };
            // No set makes the total: the player takes none and is not asked.
            if options.total.as_ref().is_some_and(|total| total.or_none)
                && options.within_total(options.from.clone()).is_empty()
            {
                taken.push((selection.player, Vec::new()));
                continue;
            }
            match answers.next() {
                None => {
                    return Ok(Picked::Ask(Decision {
                        player: selection.player,
                        kind: DecisionKind::ChooseCards(options),
                    }));
                }
                Some((player, Choice::Cards(cards)))
                    if *player == selection.player && check(&options, cards).is_ok() =>
                {
                    taken.push((selection.player, cards.clone()));
                }
                Some(other) => {
                    return Err(ResolveError::Invalid(format!(
                        "{other:?} is no answer to the choice of cards of {:?}",
                        selection.player
                    )));
                }
            }
        }
    }
    if answers.next().is_some() {
        return Err(ResolveError::Invalid(
            "an answer was given to a choice of cards that was not asked".into(),
        ));
    }
    Ok(Picked::Done(taken))
}

#[cfg(test)]
mod tests {
    //! Goal: an answer to a choice of cards is accepted exactly when it names cards among those offered, each once, between the fewest and the most, and is logged as the chooser's answer; a step that asks it runs once more per question, reads the answers back in order from the journal and takes without asking when there is nothing to choose, however many players choose; under an exact total a pick is fitted to a set that makes it, the cards given kept first and zero values taken along, a pick no set fits is left as it is, and the check takes exactly the sets that make the total.
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::resolve::{Resolving, Scope};
    use crate::state::GameState;
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    fn ids(numbers: &[u64]) -> Vec<ObjectId> {
        numbers.iter().copied().map(ObjectId).collect()
    }

    fn options(from: &[u64], min: u32, max: u32) -> CardsOptions {
        CardsOptions {
            one_per_name: false,
            source: ObjectId(99),
            from: ids(from),
            min,
            max,
            text: "Discard a card.".into(),
            can_cancel: false,
            total: None,
            groups: Vec::new(),
            kinds: Vec::new(),
            targeted: Box::default(),
        }
    }

    /// By trying every set of the values.
    fn most_that_fit(values: &[i32], most: i32) -> usize {
        (0_u32..1 << values.len())
            .filter(|set| {
                let taken = values
                    .iter()
                    .enumerate()
                    .filter(|(at, _)| set >> at & 1 == 1);
                taken.map(|(_, value)| value).sum::<i32>() <= most
            })
            .map(|set| set.count_ones() as usize)
            .max()
            .unwrap_or(0)
    }

    proptest::proptest! {
        /// The question for "any number with total mana value N or less" names as many as some set of that total holds.
        #[test]
        fn no_more_are_named_than_fit_a_total(
            values in proptest::collection::vec(-2_i32..6, 0..7),
            most in 0_i32..12,
        ) {
            proptest::prop_assert_eq!(fit_together(&values, most), most_that_fit(&values, most));
        }
    }

    /// The cards are those of two decks in turn: "Bear", "Bear", "Ogre", so two names among three.
    #[rstest]
    #[case::no_rule(false, &[], None, (0, 3), (0, 3))]
    #[case::one_of_each_name(true, &[], None, (0, 3), (0, 2))]
    #[case::one_of_each_group(false, &[4, 4, 4], None, (0, 3), (0, 1))]
    #[case::within_a_total(false, &[], Some((&[2_i32, 2, 4][..], 4, false, false)), (0, 3), (0, 2))]
    #[case::an_exact_total_is_fitted_elsewhere(false, &[], Some((&[2_i32, 2, 4][..], 4, true, false)), (0, 3), (0, 3))]
    #[case::a_total_to_reach_is_no_most(false, &[], Some((&[2_i32, 2, 4][..], 4, false, true)), (0, 3), (0, 3))]
    #[case::the_fewest_come_down_with_the_most(true, &[], None, (3, 3), (2, 2))]
    #[case::more_than_there_are(false, &[], None, (4, 9), (3, 3))]
    fn a_question_names_no_more_than_can_be_taken_together(
        #[case] one_per_name: bool,
        #[case] groups: &[u32],
        #[case] total: Option<(&[i32], i32, bool, bool)>,
        #[case] (min, max): (usize, usize),
        #[case] bounds: (usize, usize),
    ) {
        let bear = || creature("Bear", 2, 2);
        let game = state(
            vec![vec![], vec![]],
            vec![vec![bear(), bear(), creature("Ogre", 3, 4)], vec![]],
        );
        let selection = Selection {
            player: ME,
            from: game.zone(Zone::Battlefield).to_vec(),
            min,
            max,
            one_per_name,
            groups: groups.to_vec(),
            kinds: Vec::new(),
            text: String::new(),
        };
        let total = total.map(|(values, most, exact, least)| CardsTotal {
            values: values.to_vec(),
            least,
            or_none: false,
            kinds: Vec::new(),
            most,
            exact,
            stat: "mana value".into(),
        });
        assert_eq!(bounds_together(&game, &selection, total.as_ref()), bounds);
    }

    #[rstest]
    #[case::exactly_one_of_three(&[1, 2, 3], 1, 1, &[2])]
    #[case::the_most_of_a_range(&[1, 2, 3], 1, 2, &[3, 1])]
    #[case::the_fewest_of_a_range(&[1, 2, 3], 1, 2, &[1])]
    #[case::none_when_none_are_needed(&[1, 2, 3], 0, 2, &[])]
    #[case::every_card(&[1, 2], 2, 2, &[2, 1])]
    fn a_legal_answer_is_logged_as_the_choosers_choice(
        #[case] from: &[u64],
        #[case] min: u32,
        #[case] max: u32,
        #[case] chosen: &[u64],
    ) {
        let outcome = answer(
            FOE,
            &options(from, min, max),
            CardsChoice(ids(chosen)),
            false,
        )
        .unwrap();
        let Outcome::Events(events) = outcome else {
            panic!("an answer to a choice is logged");
        };
        assert_eq!(
            events,
            [Event::ChoiceMade {
                player: FOE,
                choice: Choice::Cards(ids(chosen))
            }]
        );
    }

    #[rstest]
    #[case::a_card_that_was_not_offered(&[1, 2, 3], 1, 1, &[4], IllegalAnswer::NotOffered("card"))]
    #[case::one_offered_and_one_not(&[1, 2, 3], 2, 2, &[1, 9], IllegalAnswer::NotOffered("card"))]
    #[case::the_same_card_twice(&[1, 2, 3], 2, 2, &[2, 2], IllegalAnswer::Duplicate("card"))]
    #[case::a_duplicate_before_the_count_is_judged(&[1, 2, 3], 1, 1, &[2, 2], IllegalAnswer::Duplicate("card"))]
    #[case::too_few(&[1, 2, 3], 2, 3, &[1], IllegalAnswer::WrongCount { expected: 2, got: 1 })]
    #[case::nothing_when_something_is_needed(&[1, 2, 3], 1, 1, &[], IllegalAnswer::WrongCount { expected: 1, got: 0 })]
    #[case::too_many(&[1, 2, 3], 1, 2, &[1, 2, 3], IllegalAnswer::WrongCount { expected: 2, got: 3 })]
    fn an_illegal_answer_is_refused_by_name(
        #[case] from: &[u64],
        #[case] min: u32,
        #[case] max: u32,
        #[case] chosen: &[u64],
        #[case] refusal: IllegalAnswer,
    ) {
        let error = answer(
            FOE,
            &options(from, min, max),
            CardsChoice(ids(chosen)),
            false,
        )
        .unwrap_err();
        assert!(
            matches!(&error, EngineError::Illegal(got) if *got == refusal),
            "{error:?}"
        );
    }

    /// Seat 0 has a hand of three cards, seat 1 a hand of one.
    fn game() -> GameState {
        state(
            vec![
                vec![
                    creature("A", 1, 1),
                    creature("B", 1, 1),
                    creature("C", 1, 1),
                ],
                vec![creature("D", 1, 1)],
            ],
            vec![vec![creature("Source", 1, 1)], vec![]],
        )
    }

    fn chooser(game: &GameState, player: PlayerId, take: usize) -> Chooser {
        Chooser {
            player,
            from: game.zone(Zone::Hand(player)).to_vec(),
            take,
            text: "Discard a card.".into(),
        }
    }

    /// Runs `pick_cards` for the source on the battlefield with `journal` as the answers given so far.
    fn picks(
        game: &GameState,
        journal: Vec<(PlayerId, Choice)>,
        choosers: &[Chooser],
    ) -> Result<Picked, ResolveError> {
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let resolving = Resolving {
            journal,
            ..Resolving::begin(source.id())
        };
        let cx = Cx {
            scope: Scope::announcing(game, ME, source.reference()),
            resolving: &resolving,
        };
        pick_cards(&cx, choosers)
    }

    fn hand(game: &GameState, player: PlayerId) -> Vec<ObjectId> {
        game.zone(Zone::Hand(player)).to_vec()
    }

    #[test]
    fn the_first_player_with_a_choice_is_asked_with_the_cards_and_the_count() {
        let game = game();
        let asked = picks(&game, Vec::new(), &[chooser(&game, ME, 2)]).unwrap();
        assert_eq!(
            asked,
            Picked::Ask(Decision {
                player: ME,
                kind: DecisionKind::ChooseCards(CardsOptions {
                    one_per_name: false,
                    source: game.zone(Zone::Battlefield)[0],
                    from: hand(&game, ME),
                    min: 2,
                    max: 2,
                    text: "Discard a card.".into(),
                    can_cancel: false,
                    total: None,
                    groups: Vec::new(),
                    kinds: Vec::new(),
                    targeted: Box::default(),
                }),
            })
        );
    }

    #[rstest]
    #[case::nothing_to_take(0)]
    #[case::as_many_cards_as_there_are(3)]
    #[case::more_than_there_are(7)]
    fn a_player_with_nothing_to_choose_takes_what_there_is_and_is_not_asked(#[case] take: usize) {
        let game = game();
        let all = hand(&game, ME);
        let wanted = if take == 0 { Vec::new() } else { all };
        assert_eq!(
            picks(&game, Vec::new(), &[chooser(&game, ME, take)]).unwrap(),
            Picked::Done(vec![(ME, wanted)])
        );
    }

    #[test]
    fn a_player_with_no_cards_takes_none() {
        let game = game();
        let mut empty = chooser(&game, ME, 1);
        empty.from.clear();
        assert_eq!(
            picks(&game, Vec::new(), &[empty]).unwrap(),
            Picked::Done(vec![(ME, Vec::new())])
        );
    }

    #[test]
    fn several_players_are_asked_in_order_and_their_answers_are_read_back_in_order() {
        let game = game();
        // Seat 0 must choose among three, seat 1 has only one card for the one they take.
        let choosers = [chooser(&game, ME, 1), chooser(&game, FOE, 1)];
        let first = hand(&game, ME)[1];
        let done = picks(&game, vec![(ME, Choice::Cards(vec![first]))], &choosers).unwrap();
        assert_eq!(
            done,
            Picked::Done(vec![(ME, vec![first]), (FOE, hand(&game, FOE))])
        );
        // Two players with a choice: the second is asked once the first has answered.
        let mut both = choosers.clone();
        both[1].take = 1;
        both[1].from = ids(&[40, 41]);
        let next = picks(&game, vec![(ME, Choice::Cards(vec![first]))], &both).unwrap();
        let Picked::Ask(decision) = next else {
            panic!("the second player is asked");
        };
        assert_eq!(decision.player, FOE);
        let done = picks(
            &game,
            vec![
                (ME, Choice::Cards(vec![first])),
                (FOE, Choice::Cards(ids(&[41]))),
            ],
            &both,
        )
        .unwrap();
        assert_eq!(
            done,
            Picked::Done(vec![(ME, vec![first]), (FOE, ids(&[41]))])
        );
    }

    #[test]
    fn an_answer_the_step_cannot_use_is_a_bug_named_as_one() {
        let game = game();
        let own = chooser(&game, ME, 1);
        let one = hand(&game, ME)[0];
        let wrong_player = vec![(FOE, Choice::Cards(vec![one]))];
        let wrong_cards = vec![(ME, Choice::Cards(ids(&[77])))];
        let wrong_kind = vec![(ME, Choice::YesNo(true))];
        let extra = vec![
            (ME, Choice::Cards(vec![one])),
            (ME, Choice::Cards(vec![one])),
        ];
        for journal in [wrong_player, wrong_cards, wrong_kind, extra] {
            let refused = picks(&game, journal.clone(), std::slice::from_ref(&own));
            assert!(
                matches!(refused, Err(ResolveError::Invalid(_))),
                "{journal:?}: {refused:?}"
            );
        }
    }
}

#[cfg(test)]
mod exact_tests {
    //! Goal: a choice of cards under an exact total ("with total mana value X") fits any pick to a set that makes the total, keeping the cards picked first and taking zero values along, leaves a pick no set fits as it is, and its check accepts exactly the sets that make the total, for any values and totals; cut to one card per group, the values follow the cards kept.
    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;

    /// A choice among cards 1, 2, ... of these values whose total must be exactly `total`.
    fn exact(values: &[i32], total: i32) -> CardsOptions {
        let from: Vec<ObjectId> = (1..=values.len() as u64).map(ObjectId).collect();
        CardsOptions {
            one_per_name: false,
            source: ObjectId(99),
            max: u32::try_from(from.len()).unwrap(),
            from,
            min: 1,
            text: "Exile one or more other artifacts you control with total mana value X.".into(),
            can_cancel: true,
            total: Some(Box::new(CardsTotal {
                most: total,
                exact: true,
                least: false,
                or_none: false,
                kinds: Vec::new(),
                values: values.to_vec(),
                stat: "mana value".into(),
            })),
            groups: Vec::new(),
            kinds: Vec::new(),
            targeted: Box::default(),
        }
    }

    fn ids(numbers: &[u64]) -> Vec<ObjectId> {
        numbers.iter().copied().map(ObjectId).collect()
    }

    #[test]
    fn one_card_per_group_keeps_the_values_of_the_cards_kept() {
        let mut options = exact(&[3, 2, 1, 4], 3);
        options.groups = vec![0, 0, 1, 1];
        let cut = options.one_per_group();
        assert_eq!(cut.from, ids(&[1, 3]));
        assert_eq!(cut.total.unwrap().values, vec![3, 1]);
    }

    #[rstest]
    #[case::the_first_card_alone(&[3, 2, 1], 3, &[], &[1])]
    #[case::the_cards_picked_first(&[3, 2, 1], 3, &[2, 3], &[2, 3])]
    #[case::a_card_too_big_is_left_out(&[3, 2, 1], 2, &[1], &[2])]
    #[case::zero_values_come_along(&[0, 2, 0], 2, &[1], &[1, 2, 3])]
    #[case::zero_made_by_a_zero(&[1, 0], 0, &[], &[2])]
    #[case::a_pick_no_set_fits_stays(&[2, 2], 3, &[1], &[1])]
    #[case::a_negative_value_is_never_taken(&[-1, 2, 1], 1, &[1, 2], &[3])]
    fn a_pick_is_fitted_to_a_set_that_makes_the_total(
        #[case] values: &[i32],
        #[case] total: i32,
        #[case] picked: &[u64],
        #[case] fitted: &[u64],
    ) {
        assert_eq!(exact(values, total).within_total(ids(picked)), ids(fitted));
    }

    #[rstest]
    #[case::one_card_of_the_total(&[1], None)]
    #[case::two_cards_of_the_total(&[2, 3], None)]
    #[case::short_of_the_total(&[2], Some(IllegalAnswer::WrongPick("cards of exactly the total asked")))]
    #[case::over_the_total(&[1, 3], Some(IllegalAnswer::NotOffered("cards over the total")))]
    fn the_check_takes_only_sets_that_make_the_total(
        #[case] chosen: &[u64],
        #[case] refused: Option<IllegalAnswer>,
    ) {
        assert_eq!(check(&exact(&[3, 2, 1], 3), &ids(chosen)).err(), refused);
    }

    proptest! {
        #[test]
        fn a_fitted_pick_makes_the_total_whenever_a_set_does(
            values in proptest::collection::vec(0i32..6, 1..8),
            total in 0i32..12,
            picked in proptest::collection::vec(1u64..8, 0..8),
        ) {
            let options = exact(&values, total);
            let picked: Vec<ObjectId> = ids(&picked).into_iter().filter(|id| options.from.contains(id)).collect();
            let makes = |cards: &[ObjectId]| check(&options, cards).is_ok();
            let some_set = (1u32..1 << values.len()).any(|set| {
                let cards: Vec<ObjectId> = (0..values.len())
                    .filter(|at| set & (1 << at) != 0)
                    .map(|at| options.from[at])
                    .collect();
                makes(&cards)
            });
            let fitted = options.within_total(picked.clone());
            if some_set {
                prop_assert!(makes(&fitted), "{fitted:?} of {values:?} for {total}");
            } else {
                prop_assert_eq!(fitted, picked);
            }
        }
    }
}

#[cfg(test)]
mod or_none_tests {
    //! Goal: a total that no card at all answers too ("exactly two cards", "total power 12 or greater", "four or more card types among them") accepts no card and the sets that make it, and nothing between; any pick is fitted to such a set, the cards picked kept first, or to none when no set makes it, for any values, kinds and groups.
    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;

    /// A choice among cards 1, 2, ... that makes `most` of `values` or of `kinds`, or takes none.
    fn asked(
        most: i32,
        exact: bool,
        values: &[i32],
        kinds: &[u32],
        groups: &[u32],
    ) -> CardsOptions {
        let count = values.len().max(kinds.len());
        CardsOptions {
            source: ObjectId(99),
            from: (1..=count as u64).map(ObjectId).collect(),
            min: 0,
            max: u32::try_from(count).unwrap(),
            text: String::new(),
            can_cancel: false,
            one_per_name: false,
            total: Some(Box::new(CardsTotal {
                most,
                exact,
                least: !exact,
                or_none: true,
                values: values.to_vec(),
                kinds: kinds.to_vec(),
                stat: "power".into(),
            })),
            groups: groups.to_vec(),
            kinds: Vec::new(),
            targeted: Box::default(),
        }
    }

    fn ids(numbers: &[u64]) -> Vec<ObjectId> {
        numbers.iter().copied().map(ObjectId).collect()
    }

    #[rstest]
    #[case::two_of_two_names(asked(2, true, &[1, 1, 1], &[], &[0, 0, 1]), &[1], &[1, 3])]
    #[case::one_name_alone(asked(2, true, &[1, 1], &[], &[0, 0]), &[1, 2], &[])]
    #[case::two_picked(asked(2, true, &[1, 1, 1], &[], &[]), &[3, 2], &[3, 2])]
    #[case::none_picked(asked(2, true, &[1, 1, 1], &[], &[]), &[], &[])]
    #[case::twelve_power(asked(12, false, &[6, 2, -1, 7], &[], &[]), &[2, 3], &[2, 1, 4])]
    #[case::too_little_power(asked(12, false, &[6, 2, 2], &[], &[]), &[1, 2, 3], &[])]
    #[case::four_types(asked(4, false, &[], &[0b11, 0b10, 0b100, 0b1000], &[]), &[2], &[2, 1, 3, 4])]
    #[case::three_types(asked(4, false, &[], &[0b11, 0b10, 0b100], &[]), &[1, 2, 3], &[])]
    fn a_pick_becomes_a_whole_set_or_none(
        #[case] options: CardsOptions,
        #[case] picked: &[u64],
        #[case] fitted: &[u64],
    ) {
        assert_eq!(options.within_total(ids(picked)), ids(fitted));
    }

    #[rstest]
    #[case::none(&[], true)]
    #[case::one(&[1], false)]
    #[case::two(&[1, 3], true)]
    #[case::three(&[1, 2, 3], false)]
    fn exactly_two_or_none(#[case] chosen: &[u64], #[case] legal: bool) {
        let options = asked(2, true, &[1, 1, 1], &[], &[]);
        assert_eq!(check(&options, &ids(chosen)).is_ok(), legal);
    }

    proptest! {
        #[test]
        fn every_pick_is_fitted_to_a_legal_answer(
            cards in proptest::collection::vec((-2i32..8, 0u32..16, 0u32..4, any::<bool>()), 1..7),
            most in 1i32..10,
            counts in any::<bool>(),
            apart in any::<bool>(),
        ) {
            let values: Vec<i32> = cards.iter().map(|card| card.0).collect();
            let kinds: Vec<u32> = cards.iter().map(|card| card.1).collect();
            let groups: Vec<u32> = cards.iter().map(|card| card.2).collect();
            let options = asked(
                most,
                false,
                if counts { &[] } else { &values },
                if counts { &kinds } else { &[] },
                if apart { &groups } else { &[] },
            );
            let picked: Vec<ObjectId> = (options.from.iter().zip(&cards))
                .filter(|(_, card)| card.3)
                .map(|(id, _)| *id)
                .collect();
            let fitted = options.within_total(picked);
            prop_assert!(check(&options, &fitted).is_ok(), "{fitted:?}");
            // None only when no set of the cards offered makes the total.
            if fitted.is_empty() && !apart {
                for set in 1u32..1 << cards.len() {
                    let some: Vec<ObjectId> = (options.from.iter().enumerate())
                        .filter(|(at, _)| set >> at & 1 == 1)
                        .map(|(_, id)| *id)
                        .collect();
                    prop_assert!(cards.iter().all(|card| !card.3) || check(&options, &some).is_err());
                }
            }
        }
    }
}

#[cfg(test)]
mod total_tests {
    //! Goal: whatever a choice of cards asks of a total (at most, exactly, at least, that or none, a number of kinds) and of the cards beside it (one of each group, one for each kind, a fewest and a most), a pick is fitted to a legal answer exactly when some set is one, the cut to one card of each group leaves such a set whenever a total is to be reached, and the bounds a question names are those the sets have, never more; each is held against every set of the cards.
    use proptest::prelude::*;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::zones::Zone;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Asks {
        Most,
        Exact,
        Least,
        ExactOrNone,
        LeastOrNone,
    }

    fn total(asks: Asks, most: i32, values: &[i32], kinds: &[u32]) -> CardsTotal {
        CardsTotal {
            most,
            exact: matches!(asks, Asks::Exact | Asks::ExactOrNone),
            least: matches!(asks, Asks::Least | Asks::LeastOrNone),
            or_none: matches!(asks, Asks::ExactOrNone | Asks::LeastOrNone),
            values: values.to_vec(),
            kinds: kinds.to_vec(),
            stat: "power".into(),
        }
    }

    /// Every set of the places of `count` cards.
    fn sets(count: usize) -> impl Iterator<Item = Vec<usize>> {
        (0u32..1 << count).map(move |set| (0..count).filter(|at| set >> at & 1 == 1).collect())
    }

    proptest! {
        #[test]
        fn a_pick_is_fitted_exactly_when_some_set_is_legal(
            cards in proptest::collection::vec((0i32..7, 0u32..3, any::<bool>()), 1..7),
            most in 1i32..12,
            bounds in (0u32..3, 0u32..5),
            asks in prop_oneof![
                Just(Asks::Most), Just(Asks::Exact), Just(Asks::Least), Just(Asks::ExactOrNone),
                Just(Asks::LeastOrNone)
            ],
            apart in any::<bool>(),
        ) {
            let values: Vec<i32> = cards.iter().map(|card| card.0).collect();
            let options = CardsOptions {
                source: ObjectId(99),
                from: (1..=cards.len() as u64).map(ObjectId).collect(),
                min: bounds.0,
                max: bounds.0 + bounds.1,
                text: String::new(),
                can_cancel: false,
                one_per_name: false,
                total: Some(Box::new(total(asks, most, &values, &[]))),
                groups: if apart { cards.iter().map(|card| card.1).collect() } else { Vec::new() },
                kinds: Vec::new(),
                targeted: Box::default(),
            };
            let picked: Vec<ObjectId> = (options.from.iter().zip(&cards))
                .filter(|(_, card)| card.2)
                .map(|(id, _)| *id)
                .collect();
            let legal = |options: &CardsOptions| {
                sets(options.from.len()).any(|set| {
                    let cards: Vec<ObjectId> = set.iter().map(|at| options.from[*at]).collect();
                    check(options, &cards).is_ok() && (!cards.is_empty() || asks == Asks::Most)
                })
            };
            let fitted = options.within_total(picked.clone());
            let or_none = matches!(asks, Asks::ExactOrNone | Asks::LeastOrNone);
            if legal(&options) {
                prop_assert!(check(&options, &fitted).is_ok(), "{fitted:?}");
                let none = asks == Asks::Most || picked.is_empty() && or_none;
                prop_assert!(!fitted.is_empty() || none, "none of {options:?}");
            } else if asks != Asks::Most {
                prop_assert_eq!(fitted, if or_none { Vec::new() } else { picked });
            }
            // The greatest of each group reach what any of them do.
            let cut = options.one_per_group();
            if matches!(asks, Asks::Least | Asks::LeastOrNone) && cut.min == options.min {
                prop_assert_eq!(legal(&cut), legal(&options));
            }
        }

        #[test]
        fn the_bounds_are_those_of_the_sets_that_go_together(
            cards in proptest::collection::vec((0i32..6, 0u32..3, 0u32..3, 1u32..8), 0..7),
            most in 0i32..12,
            wanted in (0usize..4, 0usize..5),
            asks in prop_oneof![Just(None), Just(Some(Asks::Most)), Just(Some(Asks::Least)), Just(Some(Asks::Exact))],
            rule in 0u8..4,
        ) {
            let hand = cards.iter().map(|card| creature(&format!("Card {}", card.2), 1, 1)).collect();
            let game = state(vec![hand, vec![]], vec![vec![], vec![]]);
            let from: Vec<ObjectId> = game.zone(Zone::Hand(PlayerId(0))).to_vec();
            let selection = Selection {
                one_per_name: rule == 1,
                groups: if rule == 2 { cards.iter().map(|card| card.1).collect() } else { Vec::new() },
                kinds: if rule == 3 { cards.iter().map(|card| card.3).collect() } else { Vec::new() },
                player: PlayerId(0),
                from,
                min: wanted.0,
                max: wanted.0 + wanted.1,
                text: String::new(),
            };
            let values: Vec<i32> = cards.iter().map(|card| card.0).collect();
            let asked = asks.map(|asks| total(asks, most, &values, &[]));
            let limit = asked.clone().filter(|total| !total.exact && !total.least);
            let options = CardsOptions {
                source: ObjectId(99),
                from: selection.from.clone(),
                min: 0,
                max: u32::try_from(selection.max).unwrap(),
                text: String::new(),
                can_cancel: false,
                one_per_name: selection.one_per_name,
                total: limit.map(Box::new),
                groups: selection.groups.clone(),
                kinds: selection.kinds.clone(),
                targeted: Box::default(),
            };
            let together = sets(cards.len())
                .map(|set| set.iter().map(|at| options.from[*at]).collect::<Vec<_>>())
                .filter(|set| check(&options, set).is_ok())
                .filter(|set| !selection.one_per_name || check_names(&game, set).is_ok())
                .map(|set| set.len())
                .max()
                .unwrap_or(0);
            // A most of the total and kinds of their own are bounded apart from each other.
            let found = bounds_together(&game, &selection, asked.as_ref());
            if rule == 3 && options.total.is_some() {
                prop_assert!(found.1 >= together);
            } else {
                prop_assert_eq!(found, (selection.min.min(together), together));
            }
        }
    }

    #[test]
    fn the_values_of_a_total_follow_the_cards_that_stand_for_the_kinds() {
        let options = CardsOptions {
            source: ObjectId(99),
            from: (1..=3).map(ObjectId).collect(),
            min: 0,
            max: 3,
            text: String::new(),
            can_cancel: false,
            one_per_name: false,
            total: Some(Box::new(total(Asks::Most, 4, &[9, 1, 2], &[]))),
            groups: Vec::new(),
            kinds: vec![0, 1, 2],
            targeted: Box::default(),
        };
        let cut = options.one_per_group();
        assert_eq!(cut.from, [ObjectId(2), ObjectId(3)]);
        assert_eq!(cut.max, 2);
        assert_eq!(cut.total.unwrap().values, [1, 2]);
    }
}
