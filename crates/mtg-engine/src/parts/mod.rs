//! The parts of an ability's cost beyond `{T}`, mana and losing the source: life, counters removed from the source, and
//! the permanents and cards the player picks (CR 118.3, 601.2b, 601.2h).
//!
//! A cost is read into [`Part`]s as the ability is announced. The picks are asked then, with `ChooseCards`
//! (`announce/parts.rs`), and every part is paid with its events as the ability goes on the stack (`cast.rs`).

mod among;
mod behold;
mod blight;
mod bounce;
mod c11c_counter_picks;
mod counters;
mod damage;
mod discard;
mod draw;
pub(crate) mod energy;
mod evidence;
mod exile;
mod exile_hand;
mod exile_top;
mod exiled;
pub(crate) mod forage;
mod lc4_unattach;
mod life;
pub(crate) mod mill;
pub(crate) mod r109_opponent_life;
mod r110_reveal_chosen;
mod r300_random_shots;
mod r303c_sacrifice_all;
mod r5511_card_types;
mod r5512_exile_spell;
mod r6012_choose;
mod random;
mod rmt5_top_shots;
pub(crate) use r300_random_shots::r300_random_shots;
pub(crate) use rmt5_top_shots::rmt5_top_shots;
mod r5518_alike;
mod reveal;
mod sacrifice;
mod source;
mod spend;
mod tap;
mod to_library;
mod unattach;
mod untap;

pub(crate) use counters::after_removal;

use mtg_cards::cost::{Alike, CostItem};
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::value::{Amount, CounterKind};
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::choose::{CardsTotal, CountersOn};
use crate::error::IllegalAnswer;
use crate::events::Event;
use crate::object::ObjectRef;
use crate::resolve::Scope;
use crate::snapshot::{Snapshot, snapshot};
use crate::state::GameState;

/// What kind of object a pick takes and what paying does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A permanent the payer controls is sacrificed.
    Sacrifice,
    /// A card in the payer's hand is discarded.
    Discard,
    /// A card in the payer's graveyard is exiled.
    Exile,
    /// A card in the payer's hand is exiled.
    ExileHand,
    /// A card in the payer's hand is shown to every player and stays there.
    Reveal,
    /// An untapped permanent the payer controls is tapped.
    Tap,
    /// Any number of untapped permanents the payer controls are tapped, with total power at least `Pick.count`.
    TapPower,
    /// A tapped permanent the payer controls is untapped.
    Untap,
    /// A permanent the payer controls returns to its owner's hand.
    Return,
    /// A permanent the payer controls is exiled.
    ExilePermanent,
    /// A spell on the stack the payer controls is exiled.
    ExileSpell,
    /// A permanent the payer controls loses a counter of the kind its filter names.
    Counter,
    /// A card in any player's graveyard is exiled.
    ExileAny,
    /// Cards in the payer's graveyard are exiled, with total mana value at least `Pick.count` (CR 701.59).
    Evidence,
    /// Cards in the payer's graveyard are exiled, with at least `Pick.count` card types among them.
    R5511CardTypes,
    /// Cards of the filter in the payer's graveyard are exiled, with total mana value at least `Pick.count`, or with at least that many mana symbols of the color among their mana costs.
    R6703TotalValue(Option<mtg_core::color::Color>),
    /// A creature the payer controls gets that many -1/-1 counters.
    Blight(u32),
    /// A permanent the payer controls is chosen, or a card in their hand is revealed; then exiled when the flag is set.
    Behold(bool),
    /// Cards of any graveyard go to the bottom of their owner's library ("from a single graveyard" with the same-owner
    /// rule of the pick).
    R113BottomAny,
    /// Cards of a zone of the payer go on top of their library, or at the bottom of it when the flag is set.
    ToLibrary(ZoneKind, bool),
    /// One Food the payer controls is sacrificed, or three cards of their graveyard are exiled.
    Forage,
    /// Permanents the payer controls and/or cards in their graveyard are exiled (craft, CR 702.167).
    Craft,
    /// A card in exile, of any owner, goes to its owner's graveyard.
    ExiledToGraveyard,
    /// A permanent the payer controls or a card they own in exile is chosen, and stays as it is (`CostItem::R6012ChooseOrExiled`).
    R6012Choose,
    /// A permanent the filter names is unattached from what it is attached to (`CostItem::Lc4UnattachFrom`).
    Lc4Unattach,
}

/// A part of the cost that takes objects the player picks.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // independent flags of one part of a cost
pub(crate) struct Pick {
    /// What is taken.
    pub(crate) kind: Kind,
    /// Which objects may be picked.
    pub(crate) filter: Selector,
    /// How many; the least total power for a pick of [`Kind::TapPower`].
    pub(crate) count: usize,
    /// The filter reads the X announced ("a red card with mana value X"): the part waits for X, then picks by it.
    pub(crate) reads_x: bool,
    /// What the picked cards have in common as a set ("with the same name", "that share a color").
    pub(crate) alike: Option<Alike>,
    /// Any number up to `count` is picked, none included ("Sacrifice up to three permanents").
    pub(crate) up_to: bool,
    /// One or more are picked whose mana values add up to exactly `count` ("Exile one or more other artifacts you
    /// control with total mana value X").
    pub(crate) r6702_total: bool,
    /// A crew cost: a creature that crews as though its power were greater counts for more (`CostItem::TapPower`).
    pub(crate) r122_crew: bool,
}

/// One part of a cost the engine pays besides `{T}`, mana and the loss of the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Part {
    /// Life paid (CR 119.4).
    Life(u32),
    /// Counters removed from the source.
    Counters {
        /// The kind of counter.
        counter: CounterKind,
        /// How many.
        count: u32,
    },
    /// Damage the source deals to the payer.
    Damage(u32),
    /// Each other player gains this much life.
    OthersGainLife(u32),
    /// An opponent the payer chooses gains this much life (`CostTaken::players`).
    OpponentGainsLife(u32),
    /// The payer gets this many poison counters.
    Poison(u32),
    /// The source stops being attached.
    Unattach,
    /// The source reveals the value it chose secretly.
    R110RevealChosen,
    /// The source's controller draws this many cards, which the payer has them do.
    R110ControllerDraws(u32),
    /// The payer discards every card in their hand ("Discard your hand"): nothing to choose, an empty hand pays it.
    DiscardHand,
    /// The payer reveals every card in their hand ("reveal your hand"): nothing to choose, an empty hand pays it.
    RevealHand,
    /// The payer sacrifices every permanent they control that matches ("sacrifice all permanents you control"): nothing
    /// to choose, none pays it.
    SacrificeAll(Selector),
    /// Cards exiled from the top of the payer's library.
    ExileTop(u32),
    /// Counters put on the source.
    PutCounters {
        /// The kind of counter.
        counter: CounterKind,
        /// How many.
        count: u32,
    },
    /// The source is exerted (CR 701.43).
    Exert,
    /// Counters removed in all from among the permanents the payer controls that match.
    Among {
        /// The kind of counter; any kind when absent.
        counter: Option<CounterKind>,
        /// The permanents the counters come from.
        filter: Selector,
        /// How many counters in all.
        count: u32,
    },
    /// Energy counters paid (CR 107.14).
    Energy(u32),
    /// Counters of a kind the payer spends from themselves ("Spend 3 ectoplasm").
    Spend {
        /// The kind of counter.
        counter: CounterKind,
        /// How many.
        count: u32,
    },
    /// Cards milled from the top of the payer's library (CR 701.17).
    Mill(u32),
    /// Cards drawn (CR 121).
    Draw(u32),
    /// Cards discarded from the payer's hand at random (CR 701.9b).
    DiscardRandom(u32),
    /// Objects picked at the announcement.
    Pick(Pick),
    /// A part whose amount is the X announced with the ability, held here as it stands for X = 0; `Part::at` counts it.
    X(Box<Part>),
}

/// The name `Caps` gives a part whose amount is neither a fixed number nor X, which nothing counts yet.
const fn counted(item: &CostItem) -> &'static str {
    match item {
        CostItem::PayLife(_) => "Cost.PayLife.Counted",
        CostItem::PayEnergy(_) => "Cost.PayEnergy.Counted",
        CostItem::SpendCounters { .. } => "Cost.SpendCounters.Counted",
        CostItem::Mill(_) => "Cost.Mill.Counted",
        CostItem::Draw(_) => "Cost.Draw.Counted",
        CostItem::DiscardRandom(_) => "Cost.DiscardRandom.Counted",
        CostItem::DamageToYou(_) => "Cost.DamageToYou.Counted",
        CostItem::ExileTop(_) => "Cost.ExileTop.Counted",
        CostItem::Blight(_) => "Cost.Blight.Counted",
        CostItem::Behold { .. } => "Cost.Behold.Counted",
        CostItem::ExiledToGraveyard { .. } => "Cost.ExiledToGraveyard.Counted",
        CostItem::ToLibrary { .. } => "Cost.ToLibrary.Counted",
        CostItem::RemoveCounters { .. } => "Cost.RemoveCounters.Counted",
        CostItem::PutCounters { .. } => "Cost.PutCounters.Counted",
        CostItem::UntapPermanents { .. } => "Cost.UntapPermanents.Counted",
        CostItem::RemoveCountersAmong { .. } => "Cost.RemoveCountersAmong.Counted",
        CostItem::Sacrifice { .. } => "Cost.Sacrifice.Counted",
        CostItem::Discard { .. } => "Cost.Discard.Counted",
        CostItem::ExileFromGraveyard { .. } => "Cost.ExileFromGraveyard.Counted",
        CostItem::ExileFromHand { .. } => "Cost.ExileFromHand.Counted",
        CostItem::Craft { .. } => "Cost.Craft.Counted",
        CostItem::RevealFromHand { .. } => "Cost.RevealFromHand.Counted",
        CostItem::TapPermanents { .. } => "Cost.TapPermanents.Counted",
        CostItem::ReturnToHand { .. } => "Cost.ReturnToHand.Counted",
        CostItem::ExilePermanents { .. } => "Cost.ExilePermanents.Counted",
        _ => "Cost",
    }
}

/// A fixed amount, or X (`true`, counted as 0 until it is announced); the name of the part otherwise.
fn amount(amount: &Amount, item: &CostItem) -> Result<(u32, bool), &'static str> {
    match amount {
        Amount::Fixed(number) => u32::try_from(*number)
            .map(|number| (number, false))
            .map_err(|_| counted(item)),
        Amount::X => Ok((0, true)),
        _ => Err(counted(item)),
    }
}

/// A behold, exiling what it beholds when the cost says so.
fn behold_pick(item: &CostItem) -> Result<(Part, bool), &'static str> {
    let CostItem::Behold {
        filter,
        count,
        exile,
    } = item
    else {
        return Err("Cost.Behold");
    };
    pick(Kind::Behold(*exile), filter, count, item)
}

fn pick(
    kind: Kind,
    filter: &Selector,
    count: &Amount,
    item: &CostItem,
) -> Result<(Part, bool), &'static str> {
    let (count, x) = amount(count, item)?;
    let count = usize::try_from(count).unwrap_or(usize::MAX);
    let reads_x = !x && filter.r301_reads_x();
    Ok((
        Part::Pick(Pick {
            kind,
            filter: filter.clone(),
            count,
            reads_x,
            alike: None,
            up_to: false,
            r6702_total: false,
            r122_crew: false,
        }),
        x || reads_x,
    ))
}

/// The pick of cards alike as a set (`CostItem::AlikeFromHand`): a discard or a reveal from the hand that keeps `alike`.
fn r5518_alike_part(item: &CostItem) -> Result<(Part, bool), &'static str> {
    let CostItem::AlikeFromHand {
        discard,
        filter,
        count,
        alike,
    } = item
    else {
        return Err("not a pick of cards alike");
    };
    let kind = if *discard {
        Kind::Discard
    } else {
        Kind::Reveal
    };
    let (part, x) = pick(kind, filter, count, item)?;
    let part = match part {
        Part::Pick(pick) => Part::Pick(Pick {
            alike: Some(*alike),
            ..pick
        }),
        other => other,
    };
    Ok((part, x))
}

/// The pick of permanents alike as a set to tap (`CostItem::Clread23TapAlike`).
fn clread23_tap_alike(
    filter: &Selector,
    count: &Amount,
    alike: Alike,
    item: &CostItem,
) -> Result<(Part, bool), &'static str> {
    let (mut part, x) = pick(Kind::Tap, filter, count, item)?;
    if let Part::Pick(picked) = &mut part {
        picked.alike = Some(alike);
    }
    Ok((part, x))
}

/// The parts of the cost items beyond the common picks: damage, unattaching, exiling the top, evidence, blight, behold,
/// a move into the library and forage.
#[allow(clippy::too_many_lines)]
fn read_more(item: &CostItem) -> Result<Option<(Part, bool)>, &'static str> {
    Ok(Some(match item {
        CostItem::ExileSpell { filter } => pick(Kind::ExileSpell, filter, &Amount::one(), item)?,
        CostItem::AlikeFromHand { .. } => r5518_alike_part(item)?,
        CostItem::Clread23TapAlike {
            filter,
            count,
            alike,
        } => clread23_tap_alike(filter, count, *alike, item)?,
        CostItem::DamageToYou(count) => {
            let (number, x) = amount(count, item)?;
            (Part::Damage(number), x)
        }
        CostItem::ExileTop(count) => {
            let (number, x) = amount(count, item)?;
            (Part::ExileTop(number), x)
        }
        CostItem::Draw(count) => {
            let (number, x) = amount(count, item)?;
            (Part::Draw(number), x)
        }
        CostItem::DiscardRandom(count) => {
            let (number, x) = amount(count, item)?;
            (Part::DiscardRandom(number), x)
        }
        CostItem::Unattach => (Part::Unattach, false),
        CostItem::R110RevealChosen => (Part::R110RevealChosen, false),
        CostItem::R110ControllerDraws(count) => (Part::R110ControllerDraws(*count), false),
        CostItem::OthersGainLife(amount) => (Part::OthersGainLife(*amount), false),
        CostItem::OpponentGainsLife(amount) => (Part::OpponentGainsLife(*amount), false),
        CostItem::GetPoison(amount) => (Part::Poison(*amount), false),
        CostItem::TapPower {
            filter,
            power,
            r122_crew,
        } => {
            let count = usize::try_from(*power).unwrap_or(usize::MAX);
            let kind = Kind::TapPower;
            let filter = filter.clone();
            (
                Part::Pick(Pick {
                    kind,
                    filter,
                    count,
                    reads_x: false,
                    alike: None,
                    up_to: false,
                    r6702_total: false,
                    r122_crew: *r122_crew,
                }),
                false,
            )
        }
        CostItem::R6702ExileTotalX { filter } => (
            Part::Pick(Pick {
                kind: Kind::ExilePermanent,
                filter: filter.clone(),
                count: 0,
                reads_x: false,
                alike: None,
                up_to: false,
                r6702_total: true,
                r122_crew: false,
            }),
            true,
        ),
        CostItem::R6702SacrificeUpTo { filter, most } => (
            Part::Pick(Pick {
                kind: Kind::Sacrifice,
                filter: filter.clone(),
                count: usize::try_from(*most).unwrap_or(usize::MAX),
                reads_x: false,
                alike: None,
                up_to: true,
                r6702_total: false,
                r122_crew: false,
            }),
            false,
        ),
        CostItem::R6702CollectEvidenceX => (
            Part::Pick(Pick {
                kind: Kind::Evidence,
                filter: Selector::default(),
                count: 0,
                reads_x: false,
                alike: None,
                up_to: false,
                r6702_total: false,
                r122_crew: false,
            }),
            true,
        ),
        CostItem::CollectEvidence(value) => {
            let count = usize::try_from(*value).unwrap_or(usize::MAX);
            let filter = Selector::default();
            let kind = Kind::Evidence;
            (
                Part::Pick(Pick {
                    kind,
                    filter,
                    count,
                    reads_x: false,
                    alike: None,
                    up_to: false,
                    r6702_total: false,
                    r122_crew: false,
                }),
                false,
            )
        }
        CostItem::ExileTotalValue {
            filter,
            total,
            symbols,
        } => (
            Part::Pick(Pick {
                kind: Kind::R6703TotalValue(*symbols),
                filter: filter.clone(),
                count: usize::try_from(*total).unwrap_or(usize::MAX),
                reads_x: false,
                alike: None,
                up_to: false,
                r6702_total: false,
                r122_crew: false,
            }),
            false,
        ),
        CostItem::ExileCardTypes(types) => (
            Part::Pick(Pick {
                kind: Kind::R5511CardTypes,
                filter: Selector::default(),
                count: usize::try_from(*types).unwrap_or(usize::MAX),
                reads_x: false,
                alike: None,
                up_to: false,
                r6702_total: false,
                r122_crew: false,
            }),
            false,
        ),
        CostItem::Blight(count) => {
            // "Blight X" waits for the X announced (CR 601.2b); the counters still go on one creature.
            let (number, x) = amount(count, item)?;
            let filter = Selector(vec![Pred::Type(CardType::Creature)]);
            let kind = Kind::Blight(number);
            (
                Part::Pick(Pick {
                    kind,
                    filter,
                    count: 1,
                    reads_x: false,
                    alike: None,
                    up_to: false,
                    r6702_total: false,
                    r122_crew: false,
                }),
                x,
            )
        }
        CostItem::Behold { .. } => behold_pick(item)?,
        CostItem::R6012ChooseOrExiled { filter, exiled } => {
            r6012_choose::r6012_pick(filter, exiled)
        }
        CostItem::Lc4UnattachFrom { filter } => lc4_unattach::lc4_pick(filter),
        CostItem::ExiledToGraveyard { filter, count } => {
            pick(Kind::ExiledToGraveyard, filter, count, item)?
        }
        CostItem::ToLibrary {
            from,
            filter,
            count,
            bottom,
        } => {
            if !to_library::supported(*from) {
                return Err("Cost.ToLibrary.Zone");
            }
            pick(Kind::ToLibrary(*from, *bottom), filter, count, item)?
        }
        CostItem::Craft {
            filter,
            count,
            least,
            alike,
        } => {
            let (mut part, x) = pick(Kind::Craft, filter, count, item)?;
            if let Part::Pick(pick) = &mut part {
                pick.alike = *alike;
            }
            // Before X is announced the part stands for the fewest materials it may take, so a cost with fewer than
            // that is never offered (CR 702.167a).
            if x && let Part::Pick(pick) = &mut part {
                pick.count = usize::try_from(least.unwrap_or(1)).unwrap_or(1);
            }
            (part, x)
        }
        CostItem::Forage => {
            let filter = Selector::default();
            let kind = Kind::Forage;
            (
                Part::Pick(Pick {
                    kind,
                    filter,
                    count: 1,
                    reads_x: false,
                    alike: None,
                    up_to: false,
                    r6702_total: false,
                    r122_crew: false,
                }),
                false,
            )
        }
        _ => return Ok(None),
    }))
}

impl Part {
    /// The part a cost item is, `None` for the items that are not one of these (`{T}`, mana, losing the source), or the
    /// name of the part whose amount the engine cannot count.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn read(item: &CostItem) -> Result<Option<Part>, &'static str> {
        if let Some(whole) = whole_part(item) {
            return Ok(Some(whole));
        }
        let (part, x) = match item {
            CostItem::PayLife(count) => {
                let (number, x) = amount(count, item)?;
                (Part::Life(number), x)
            }
            CostItem::PayEnergy(count) => {
                let (number, x) = amount(count, item)?;
                (Part::Energy(number), x)
            }
            CostItem::SpendCounters { counter, count } => {
                let (number, x) = amount(count, item)?;
                (
                    Part::Spend {
                        counter: counter.clone(),
                        count: number,
                    },
                    x,
                )
            }
            CostItem::Mill(count) => {
                let (number, x) = amount(count, item)?;
                (Part::Mill(number), x)
            }
            CostItem::RemoveCounters {
                counter,
                count,
                from: Some(filter),
            } => {
                let mut filter = filter.clone();
                filter.0.push(
                    counter
                        .clone()
                        .map_or(Pred::HasAnyCounter, Pred::HasCounter),
                );
                pick(Kind::Counter, &filter, count, item)?
            }
            // "Remove a counter from this creature": the payer says of which kind, as for a permanent they pick.
            CostItem::RemoveCounters {
                counter: None,
                count,
                ..
            } => {
                let filter = Selector(vec![Pred::This, Pred::HasAnyCounter]);
                pick(Kind::Counter, &filter, count, item)?
            }
            CostItem::RemoveCounters {
                counter: Some(counter),
                count,
                ..
            } => {
                let (number, x) = amount(count, item)?;
                (
                    Part::Counters {
                        counter: counter.clone(),
                        count: number,
                    },
                    x,
                )
            }
            CostItem::PutCounters { counter, count } => {
                let (number, x) = amount(count, item)?;
                (
                    Part::PutCounters {
                        counter: counter.clone(),
                        count: number,
                    },
                    x,
                )
            }
            CostItem::Exert => (Part::Exert, false),
            // Read off the card by the layers before any cost is paid: an unread one is a part nobody can pay.
            CostItem::OwnManaCost | CostItem::OwnManaValue | CostItem::OwnManaCostLess(_) => {
                return Err(own_part(item));
            }
            CostItem::ManaCostOf(_) => return Err("ManaCostOf"), // read only by an `Effect::Pay` payment
            CostItem::RemoveCountersAmong {
                counter,
                count,
                from,
            } => {
                let (number, x) = amount(count, item)?;
                let part = Part::Among {
                    counter: counter.clone(),
                    filter: from.clone(),
                    count: number,
                };
                (part, x)
            }
            CostItem::UntapPermanents { filter, count } => pick(Kind::Untap, filter, count, item)?,
            CostItem::Sacrifice { filter, count } => pick(Kind::Sacrifice, filter, count, item)?,
            CostItem::Discard { count, filter } => pick(
                Kind::Discard,
                &filter.clone().unwrap_or_default(),
                count,
                item,
            )?,
            CostItem::ExileFromGraveyard {
                filter,
                count,
                any_player,
            } => {
                let kind = if *any_player {
                    Kind::ExileAny
                } else {
                    Kind::Exile
                };
                pick(kind, filter, count, item)?
            }
            // "from a single graveyard": a pick from any graveyard whose cards share their owner.
            CostItem::R112ExileFromOneGraveyard { filter, count } => {
                let (mut part, x) = pick(Kind::ExileAny, filter, count, item)?;
                if let Part::Pick(picked) = &mut part {
                    picked.alike = Some(mtg_cards::cost::Alike::R112SameOwner);
                }
                (part, x)
            }
            CostItem::R113BottomFromOneGraveyard { filter, count } => {
                let (mut part, x) = pick(Kind::R113BottomAny, filter, count, item)?;
                if let Part::Pick(picked) = &mut part {
                    picked.alike = Some(mtg_cards::cost::Alike::R112SameOwner);
                }
                (part, x)
            }
            CostItem::ExileFromHand { filter, count } => {
                pick(Kind::ExileHand, filter, count, item)?
            }
            CostItem::RevealFromHand { filter, count } => pick(Kind::Reveal, filter, count, item)?,
            CostItem::TapPermanents { filter, count } => pick(Kind::Tap, filter, count, item)?,
            CostItem::ReturnToHand { filter, count } => pick(Kind::Return, filter, count, item)?,
            CostItem::ExilePermanents { filter, count } => {
                pick(Kind::ExilePermanent, filter, count, item)?
            }
            _ => match read_more(item)? {
                Some(found) => found,
                None => return Ok(None),
            },
        };
        Ok(Some(if x { Part::X(Box::new(part)) } else { part }))
    }

    /// The part for the X announced: a counted part takes X, any other stays as it is.
    pub(crate) fn at(&self, x: u32) -> Part {
        match self {
            Part::X(inner) => match &**inner {
                Part::Life(_) => Part::Life(x),
                Part::Energy(_) => Part::Energy(x),
                Part::Spend { counter, .. } => Part::Spend {
                    counter: counter.clone(),
                    count: x,
                },
                Part::Mill(_) => Part::Mill(x),
                Part::Draw(_) => Part::Draw(x),
                Part::DiscardRandom(_) => Part::DiscardRandom(x),
                Part::Damage(_) => Part::Damage(x),
                Part::OthersGainLife(amount) => Part::OthersGainLife(*amount),
                Part::OpponentGainsLife(amount) => Part::OpponentGainsLife(*amount),
                Part::Poison(amount) => Part::Poison(*amount),
                Part::ExileTop(_) => Part::ExileTop(x),
                Part::Unattach => Part::Unattach,
                Part::R110RevealChosen => Part::R110RevealChosen,
                Part::R110ControllerDraws(count) => Part::R110ControllerDraws(*count),
                Part::DiscardHand => Part::DiscardHand,
                Part::RevealHand => Part::RevealHand,
                Part::SacrificeAll(filter) => Part::SacrificeAll(filter.clone()),
                Part::Counters { counter, .. } => Part::Counters {
                    counter: counter.clone(),
                    count: x,
                },
                Part::PutCounters { counter, .. } => Part::PutCounters {
                    counter: counter.clone(),
                    count: x,
                },
                Part::Among {
                    counter, filter, ..
                } => Part::Among {
                    counter: counter.clone(),
                    filter: filter.clone(),
                    count: x,
                },
                Part::Exert => Part::Exert,
                Part::Pick(pick) if pick.reads_x => Part::Pick(pick.r301_at(x)),
                Part::Pick(pick) if matches!(pick.kind, Kind::Blight(_)) => Part::Pick(Pick {
                    kind: Kind::Blight(x),
                    ..pick.clone()
                }),
                Part::Pick(pick) => Part::Pick(Pick {
                    count: usize::try_from(x).unwrap_or(usize::MAX),
                    ..pick.clone()
                }),
                Part::X(_) => self.clone(),
            },
            other => other.clone(),
        }
    }

    /// Whether the amount of the part is the X announced with the ability.
    pub(crate) const fn is_counted(&self) -> bool {
        matches!(self, Part::X(_))
    }

    /// Whether the part is life of the X announced.
    pub(crate) fn is_counted_life(&self) -> bool {
        matches!(self, Part::X(inner) if matches!(**inner, Part::Life(_)))
    }

    /// Whether the part picks by the X announced ("a red card with mana value X", "with total mana value X").
    pub(crate) fn r301_picks_by_x(&self) -> bool {
        matches!(self, Part::X(inner) if matches!(&**inner, Part::Pick(pick) if pick.reads_x))
    }

    /// Whether the part collects evidence X, the X announced with the payment (CR 701.59a).
    pub(crate) fn r6702_is_counted_evidence(&self) -> bool {
        matches!(self, Part::X(inner) if matches!(&**inner, Part::Pick(pick) if pick.kind == Kind::Evidence))
    }

    /// Whether the part picks objects whose mana values add up to the X announced exactly.
    pub(crate) fn r6702_totals_x(&self) -> bool {
        matches!(self, Part::X(inner) if matches!(&**inner, Part::Pick(pick) if pick.r6702_total))
    }

    /// Whether the part is counters removed from among permanents, as many as the X announced ("remove any number of
    /// +1/+1 counters from among creatures you control").
    pub(crate) fn r4710_is_counted_among(&self) -> bool {
        matches!(self, Part::X(inner) if matches!(**inner, Part::Among { .. }))
    }

    /// Whether the part is energy of the X announced.
    pub(crate) fn is_counted_energy(&self) -> bool {
        matches!(self, Part::X(inner) if matches!(**inner, Part::Energy(_)))
    }

    /// How often in a row the player could pay this part now, `None` for a part that a second payment asks anew.
    pub(crate) fn uses(&self, payer: &Payer<'_>) -> Option<u32> {
        let (held, count) = match self {
            Part::Life(count) => (life::most(payer), *count),
            Part::Energy(count) => (energy::most(payer), *count),
            Part::Counters { counter, count } => (counters::most(payer, counter), *count),
            _ => return None,
        };
        held.checked_div(count)
    }

    /// The most X the player could pay for this part now, `None` for a part that is not counted: all their life (a player
    /// pays up to what they have, CR 119.4), the counters on the source, the energy they hold, the objects they may pick.
    pub(crate) fn most(&self, payer: &Payer<'_>) -> Option<u32> {
        let Part::X(inner) = self else { return None };
        let number = match &**inner {
            Part::Life(_) => life::most(payer),
            Part::Energy(_) => energy::most(payer),
            Part::Spend { counter, .. } => spend::most(payer, counter),
            Part::Mill(_) => mill::most(payer),
            Part::Draw(_) => draw::most(payer),
            Part::DiscardRandom(_) => random::most(payer),
            Part::Counters { counter, .. } => counters::most(payer, counter),
            Part::PutCounters { .. } | Part::Damage(_) => u32::MAX,
            Part::Among {
                counter, filter, ..
            } => among::most(payer, filter, counter.as_ref()),
            Part::Pick(pick) if pick.reads_x => pick.r301_most(payer),
            // "With total mana value X", "collect evidence X" (CR 701.59a): X reaches the mana value of every candidate
            // together.
            Part::Pick(pick) if pick.r6702_total || pick.kind == Kind::Evidence => {
                evidence::total_value(payer.state, &pick.candidates(payer))
            }
            // Any number of counters goes on one creature, which needn't survive them (the blight rulings).
            Part::Pick(pick) if matches!(pick.kind, Kind::Blight(_)) => {
                if pick.candidates(payer).is_empty() {
                    0
                } else {
                    u32::MAX
                }
            }
            // "Remove X counters from a creature you control": one permanent loses them all.
            Part::Pick(pick) if pick.kind == Kind::Counter => pick
                .candidates(payer)
                .into_iter()
                .map(|id| c11c_counter_picks::clj1d_holds(payer.state, &pick.filter, id))
                .max()
                .unwrap_or(0),
            Part::Pick(pick) => u32::try_from(pick.candidates(payer).len()).unwrap_or(u32::MAX),
            Part::ExileTop(_) => exile_top::most(payer),
            Part::Exert
            | Part::Unattach
            | Part::R110RevealChosen
            | Part::R110ControllerDraws(_)
            | Part::DiscardHand
            | Part::RevealHand
            | Part::SacrificeAll(_)
            | Part::OthersGainLife(_)
            | Part::OpponentGainsLife(_)
            | Part::Poison(_)
            | Part::X(_) => return None,
        };
        Some(number)
    }

    /// The name `Caps` and a refusal give the part.
    pub(crate) const fn name(&self) -> &'static str {
        match self {
            Part::Life(_) => "Cost.PayLife",
            Part::Energy(_) => "Cost.PayEnergy",
            Part::Spend { .. } => "Cost.SpendCounters",
            Part::Mill(_) => "Cost.Mill",
            Part::Draw(_) => "Cost.Draw",
            Part::DiscardRandom(_) => "Cost.DiscardRandom",
            Part::Damage(_) => "Cost.DamageToYou",
            Part::OthersGainLife(_) => "Cost.OthersGainLife",
            Part::OpponentGainsLife(_) => "Cost.OpponentGainsLife",
            Part::Poison(_) => "Cost.GetPoison",
            Part::Unattach => "Cost.Unattach",
            Part::R110RevealChosen => "Cost.R110RevealChosen",
            Part::R110ControllerDraws(_) => "Cost.R110ControllerDraws",
            Part::DiscardHand => "Cost.Discard",
            Part::RevealHand => "Cost.RevealFromHand",
            Part::SacrificeAll(_) => "Cost.Sacrifice",
            Part::ExileTop(_) => "Cost.ExileTop",
            Part::Counters { .. } => "Cost.RemoveCounters",
            Part::PutCounters { .. } => "Cost.PutCounters",
            Part::Exert => "Cost.Exert",
            Part::Among { .. } => "Cost.RemoveCountersAmong",
            Part::X(inner) => inner.name(),
            Part::Pick(pick) => match pick.kind {
                Kind::Sacrifice => "Cost.Sacrifice",
                Kind::Discard => "Cost.Discard",
                Kind::Exile | Kind::ExileAny => "Cost.ExileFromGraveyard",
                Kind::Evidence => "Cost.CollectEvidence",
                Kind::R5511CardTypes => "Cost.ExileCardTypes",
                Kind::R6703TotalValue(_) => "Cost.ExileTotalValue",
                Kind::Blight(_) => "Cost.Blight",
                Kind::Behold(_) => "Cost.Behold",
                Kind::R6012Choose => "Cost.R6012ChooseOrExiled",
                Kind::Lc4Unattach => "Cost.Lc4UnattachFrom",
                Kind::ToLibrary(..) => "Cost.ToLibrary",
                Kind::R113BottomAny => "Cost.R113BottomFromOneGraveyard",
                Kind::Forage => "Cost.Forage",
                Kind::Craft => "Cost.Craft",
                Kind::ExiledToGraveyard => "Cost.ExiledToGraveyard",
                Kind::ExileHand => "Cost.ExileFromHand",
                Kind::Reveal => "Cost.RevealFromHand",
                Kind::Tap => "Cost.TapPermanents",
                Kind::TapPower => "Cost.TapPower",
                Kind::Return => "Cost.ReturnToHand",
                Kind::ExilePermanent => "Cost.ExilePermanents",
                Kind::ExileSpell => "Cost.ExileSpell",
                Kind::Untap => "Cost.UntapPermanents",
                Kind::Counter => "Cost.RemoveCounters",
            },
        }
    }

    /// The part in the words of a card, for the question an effect asks: "Pay 2 life", "Pay {E}{E}", "Discard a card".
    pub(crate) fn text(&self) -> String {
        match self {
            Part::Life(amount) => format!("Pay {amount} life"),
            Part::Energy(amount) => {
                format!(
                    "Pay {}",
                    "{E}".repeat(usize::try_from(*amount).unwrap_or(0))
                )
            }
            Part::Spend { counter, count } => spend::text(counter, *count),
            Part::Damage(amount) => format!("Take {amount} damage"),
            Part::OthersGainLife(amount) => format!("Each other player gains {amount} life"),
            Part::OpponentGainsLife(amount) => format!("Have an opponent gain {amount} life"),
            Part::Poison(amount) => format!("Get {amount} poison counters"),
            Part::Unattach => "Unattach this permanent".to_owned(),
            Part::R110RevealChosen => "Reveal the choice you made secretly".to_owned(),
            Part::R110ControllerDraws(1) => "Have its controller draw a card".to_owned(),
            Part::R110ControllerDraws(count) => format!("Have its controller draw {count} cards"),
            Part::DiscardHand => "Discard your hand".to_owned(),
            Part::RevealHand => "Reveal your hand".to_owned(),
            Part::SacrificeAll(_) => "Sacrifice all of them you control".to_owned(),
            Part::ExileTop(1) => "Exile the top card of your library".to_owned(),
            Part::ExileTop(amount) => format!("Exile the top {amount} cards of your library"),
            Part::Mill(1) => "Mill a card".to_owned(),
            Part::Mill(amount) => format!("Mill {amount} cards"),
            Part::Draw(1) => "Draw a card".to_owned(),
            Part::Draw(amount) => format!("Draw {amount} cards"),
            Part::DiscardRandom(1) => "Discard a card at random".to_owned(),
            Part::DiscardRandom(amount) => format!("Discard {amount} cards at random"),
            Part::Counters { counter, count } => {
                let plural = if *count == 1 { "" } else { "s" };
                format!("Remove {count} {} counter{plural}", counter.name())
            }
            Part::PutCounters { counter, count } => {
                let plural = if *count == 1 { "" } else { "s" };
                format!(
                    "Put {count} {} counter{plural} on this permanent",
                    counter.name()
                )
            }
            Part::Exert => "Exert this permanent".to_owned(),
            Part::Among {
                counter,
                filter,
                count,
            } => among::text(filter, counter.as_ref(), *count),
            Part::Pick(pick) => pick.text().trim_end_matches('.').to_owned(),
            Part::X(inner) => match &**inner {
                Part::Life(_) => "Pay X life".to_owned(),
                Part::Energy(_) => "Pay X {E}".to_owned(),
                Part::Pick(pick) if matches!(pick.kind, Kind::Blight(_)) => "Blight X".to_owned(),
                other => other.text(),
            },
        }
    }

    /// "Choose how many to exile ...": the question of a craft that takes as many materials as its player likes.
    pub(crate) fn ce8_materials(&self) -> Option<String> {
        match self {
            Part::X(inner) => match &**inner {
                Part::Pick(pick) if pick.kind == Kind::Craft => {
                    Some(exile::ce8_how_many(&pick.filter))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether the part taps permanents.
    pub(crate) const fn taps(&self) -> bool {
        match self {
            Part::Pick(pick) => matches!(pick.kind, Kind::Tap | Kind::TapPower),
            Part::X(inner) => inner.taps(),
            _ => false,
        }
    }

    /// How many objects the part takes when any that match will do, one by one; `None` for a part that takes none, asks for
    /// a total or a set, or waits for X.
    pub(crate) fn plain_count(&self) -> Option<usize> {
        let Part::Pick(pick) = self else {
            return None;
        };
        let total = matches!(
            pick.kind,
            Kind::Evidence
                | Kind::R5511CardTypes
                | Kind::R6703TotalValue(_)
                | Kind::Forage
                | Kind::TapPower
                | Kind::Craft
        );
        let plain = !total
            && !pick.up_to
            && !pick.r6702_total
            && !pick.reads_x
            && pick.alike.is_none()
            && pick.r4709_rule().is_none();
        plain.then_some(pick.takes())
    }

    /// Whether the player could pay the part now with `barred` left alone, and the objects it would take, leaving the
    /// `spare` ones for the mana as far as it can (the player picks the real ones; this is what the check claims). A
    /// counted part is payable: X can be 0, but a player who controls no creature can't blight at all (CR 701.68b).
    pub(crate) fn payable(&self, payer: &Payer<'_>, spare: &[ObjectId]) -> Option<Vec<ObjectId>> {
        match self {
            Part::X(inner)
                if matches!(&**inner, Part::Pick(pick)
                    if matches!(pick.kind, Kind::Blight(_)) && pick.candidates(payer).is_empty()) =>
            {
                None
            }
            Part::Life(amount) => life::payable(payer, *amount).then(Vec::new),
            Part::Energy(amount) => energy::payable(payer, *amount).then(Vec::new),
            Part::Spend { counter, count } => spend::payable(payer, counter, *count).then(Vec::new),
            Part::Mill(amount) => mill::payable(payer, *amount).then(Vec::new),
            Part::Draw(amount) => draw::payable(payer, *amount).then(Vec::new),
            Part::DiscardRandom(amount) => random::payable(payer, *amount).then(Vec::new),
            Part::Damage(_) => payer.state.object(payer.source).is_some().then(Vec::new),
            Part::Unattach => unattach::payable(payer).then(Vec::new),
            Part::R110RevealChosen => r110_reveal_chosen::payable(payer).then(Vec::new),
            Part::R110ControllerDraws(_)
            | Part::DiscardHand
            | Part::RevealHand
            | Part::Poison(_) => Some(Vec::new()),
            Part::OthersGainLife(amount) => {
                r109_opponent_life::others_can_gain(payer.state, payer.player, *amount)
                    .then(Vec::new)
            }
            Part::OpponentGainsLife(amount) => {
                r109_opponent_life::one_can_gain(payer.state, payer.player, *amount).then(Vec::new)
            }
            Part::SacrificeAll(filter) => r303c_sacrifice_all::r303c_all(payer, filter),
            Part::ExileTop(amount) => exile_top::payable(payer, *amount).then(Vec::new),
            Part::Pick(pick)
                if matches!(
                    pick.kind,
                    Kind::Evidence | Kind::R5511CardTypes | Kind::R6703TotalValue(_)
                ) =>
            {
                let found = pick.candidates(payer);
                (!pick.short(payer.state, &found)).then_some(found)
            }
            Part::Pick(pick) if pick.kind == Kind::Forage => {
                if let Some(food) = forage::foods(payer).first() {
                    return Some(vec![*food]);
                }
                let cards = forage::cards(payer);
                (cards.len() >= forage::CARDS)
                    .then(|| cards.into_iter().take(forage::CARDS).collect())
            }
            Part::Counters { counter, count } => {
                counters::payable(payer, counter, *count).then(Vec::new)
            }
            Part::PutCounters { counter, .. } => (source::payable(payer)
                && source::may_put(payer.state, payer.source, counter))
            .then(Vec::new),
            Part::Exert => source::payable(payer).then(Vec::new),
            Part::Among {
                counter,
                filter,
                count,
            } => among::payable(payer, filter, counter.as_ref(), *count).then(Vec::new),
            Part::Pick(pick) if pick.kind == Kind::TapPower => {
                let power = u32::try_from(pick.count).unwrap_or(u32::MAX);
                tap::enough(
                    payer.state,
                    pick.candidates(payer),
                    power,
                    spare,
                    pick.r122_crew,
                )
            }
            // "Up to three": none is a pick too.
            Part::Pick(pick) if pick.up_to => Some(Vec::new()),
            Part::Pick(pick) => {
                let mut found = pick.candidates(payer);
                found.sort_by_key(|id| spare.contains(id));
                if pick.r6702_total {
                    return r6702_summing_to(payer.state, &found, pick.count);
                }
                if let Some(alike) = pick.alike {
                    return r5518_alike::set(payer.state, &found, pick.count, alike);
                }
                let mut groups = pick.r4709_groups(payer.state, &found).into_iter();
                let mut taken = std::collections::BTreeSet::new();
                found.retain(|_| groups.next().is_none_or(|group| taken.insert(group)));
                let least = pick.takes();
                (found.len() >= least).then(|| found.into_iter().take(least).collect())
            }
            // Craft takes at least the fewest materials its pick holds before X is announced.
            Part::X(inner) => match &**inner {
                Part::Pick(pick) if pick.kind == Kind::Craft => Part::Pick(pick.clone())
                    .payable(payer, spare)
                    .map(|_| Vec::new()),
                // Some X must leave the pick enough to take before X is announced.
                Part::Pick(pick) if pick.reads_x => (0..=R301_MOST_X)
                    .any(|x| Part::Pick(pick.r301_at(x)).payable(payer, spare).is_some())
                    .then(Vec::new),
                _ => Some(Vec::new()),
            },
        }
    }

    /// Whether the part takes counters of one kind off the permanent that gives the ability ("Remove all aim counters from
    /// Hankyu").
    pub(crate) fn takes_from_granter(&self) -> bool {
        matches!(self, Part::Among { counter: Some(_), filter, .. } if filter.0 == [Pred::Is(mtg_cards::refs::Ref::Granter)])
    }

    /// The events that pay the part; `picked` are the objects the player picked for it.
    pub(crate) fn events(
        &self,
        state: &GameState,
        player: PlayerId,
        source: ObjectId,
        picked: &[ObjectId],
    ) -> Vec<Event> {
        self.w2f_events(state, (player, source), picked, &mut Chosen::new(&[], &[]))
    }

    /// Whether the part removes counters from among several permanents, X of them or a number.
    pub(crate) fn is_among(&self) -> bool {
        match self {
            Part::Among { .. } => true,
            Part::X(inner) => inner.is_among(),
            _ => false,
        }
    }

    /// How many counters a part that removes some from among several permanents takes, the counters there are and what
    /// it asks; `None` for another part.
    pub(crate) fn among(&self, payer: &Payer<'_>) -> Option<(u32, Vec<CountersOn>, String)> {
        let Part::Among {
            counter,
            filter,
            count,
        } = self
        else {
            return None;
        };
        let held = among::held_by_all(payer, filter, counter.as_ref());
        Some((*count, held, format!("{}.", self.text())))
    }

    /// The events that pay the part with what was chosen for it besides the objects picked (`chosen`), in turn.
    pub(crate) fn w2f_events(
        &self,
        state: &GameState,
        (player, source): (PlayerId, ObjectId),
        picked: &[ObjectId],
        chosen: &mut Chosen<'_>,
    ) -> Vec<Event> {
        match self {
            Part::Life(amount) => life::events(player, *amount),
            Part::Energy(amount) => energy::events(player, *amount),
            Part::Spend { counter, count } => spend::events(player, counter, *count),
            Part::Mill(amount) => mill::events(state, player, *amount),
            Part::Draw(amount) => draw::events(state, player, *amount),
            Part::DiscardRandom(amount) => random::events(state, player, source, *amount),
            Part::Damage(amount) => damage::events(state, player, source, *amount),
            Part::OthersGainLife(amount) => r286_others_gain(state, player, *amount),
            // The opponent is chosen as the cost is paid; its life comes with the choices (`r109_opponent_gains`).
            Part::OpponentGainsLife(_) => Vec::new(),
            Part::Poison(amount) => r4705_poison(player, *amount),
            Part::Unattach => vec![unattach::event(source)],
            Part::R110RevealChosen => r110_reveal_chosen::events(state, source),
            Part::R110ControllerDraws(count) => state
                .object(source)
                .map_or_default(|object| draw::events(state, object.controller(), *count)),
            Part::SacrificeAll(filter) => r303c_sacrifice_all::r303c_events(
                &r303c_sacrifice_all::r303c_payer(state, player, source),
                filter,
            ),
            Part::DiscardHand => state
                .zone(crate::zones::Zone::Hand(player))
                .iter()
                .map(|object| discard::event(player, *object))
                .collect(),
            Part::RevealHand => reveal::hand_events(state, player, source),
            Part::ExileTop(amount) => exile_top::events(state, player, *amount),
            Part::Counters { counter, count } => counters::events(state, source, counter, *count),
            Part::PutCounters { counter, count } => source::put(state, source, counter, *count),
            Part::Exert => source::exert(player, source),
            Part::Among {
                counter: Some(counter),
                count,
                ..
            } if self.takes_from_granter() => counters::events(state, source, counter, *count),
            Part::Among {
                counter,
                filter,
                count,
            } => among::events(
                state,
                (player, source),
                filter,
                counter.as_ref(),
                *count,
                chosen.counters.next(),
            ),
            Part::Pick(pick) => {
                let mut events: Vec<Event> = picked
                    .iter()
                    .flat_map(|object| pick.events(state, player, *object, &mut chosen.kinds))
                    .collect();
                // The exile is the evidence collected (CR 701.59a); "whenever you collect evidence" waits for it.
                if pick.kind == Kind::Evidence {
                    events.push(Event::EvidenceCollected { player });
                }
                // The Food sacrificed or the cards exiled are the forage (CR 701.61a); "whenever you forage" waits for it.
                if pick.kind == Kind::Forage {
                    events.push(Event::Foraged { player });
                }
                events
            }
            Part::X(inner) => inner.w2f_events(state, (player, source), picked, chosen),
        }
    }
}

/// The objects the picks of `parts` take out of their zones (a sacrifice, a discard, an exile from the battlefield, a
/// graveyard or a hand), each as it is before the cost is paid: what "the sacrificed creature's power" reads. A tapped permanent stays
/// where it is and is read there; how it was counts once it has left (CR 608.2h). A returned one goes to a hand, where a
/// face-down permanent must stay hidden, as a face-down one that is tapped must, so neither is photographed.
pub(crate) fn photographed(
    state: &GameState,
    parts: &[Part],
    picks: &[Vec<ObjectId>],
) -> Vec<Snapshot> {
    let mut picks = picks.iter();
    let mut shots = Vec::new();
    for part in parts {
        let Part::Pick(pick) = part else { continue };
        let Some(picked) = picks.next() else { break };
        if matches!(
            pick.kind,
            Kind::Sacrifice
                | Kind::Discard
                | Kind::Exile
                | Kind::ExileAny
                | Kind::ExilePermanent
                | Kind::Evidence
                | Kind::R6703TotalValue(_)
                | Kind::R5511CardTypes
                | Kind::Forage
                | Kind::Craft
                | Kind::ExiledToGraveyard
                | Kind::ExileHand
                | Kind::Reveal
                | Kind::Behold(true)
                | Kind::R6012Choose
                | Kind::Lc4Unattach
        ) {
            shots.extend(picked.iter().filter_map(|id| snapshot(state, *id)));
        } else if pick.kind == Kind::Tap {
            shots.extend(
                picked
                    .iter()
                    .filter(|id| {
                        state
                            .object(**id)
                            .is_some_and(|tapped| tapped.face_down().is_none())
                    })
                    .filter_map(|id| snapshot(state, *id)),
            );
        }
    }
    shots
}

/// The events that pay `parts` for `source` in the order of the cost, with the objects picked for the parts that take
/// some (`picks`, one list for each such part); `None` when a pick is missing.
pub(crate) fn pay(
    state: &GameState,
    player: PlayerId,
    source: ObjectId,
    parts: &[Part],
    picks: &[Vec<ObjectId>],
    chosen: &mut Chosen<'_>,
) -> Option<Vec<Event>> {
    let mut picks = picks.iter();
    let mut events = Vec::new();
    for part in parts {
        let picked = if matches!(part, Part::Pick(_)) {
            picks.next()?.as_slice()
        } else {
            &[]
        };
        events.extend(part.w2f_events(state, (player, source), picked, chosen));
    }
    Some(events)
}

/// What the payer chose for the parts of a cost besides the objects picked, each list read in turn. A part whose choice
/// is missing takes what comes first.
pub(crate) struct Chosen<'a> {
    /// The kinds of counter for the picks that remove one of any kind (`Choices::cost_kinds`).
    kinds: std::slice::Iter<'a, CounterKind>,
    /// The counters for the parts that remove some from among several permanents (`Choices::cost_counters`).
    counters: std::slice::Iter<'a, Vec<CountersOn>>,
}

impl<'a> Chosen<'a> {
    /// What was chosen, list by list.
    pub(crate) fn new(kinds: &'a [CounterKind], counters: &'a [Vec<CountersOn>]) -> Chosen<'a> {
        Chosen {
            kinds: kinds.iter(),
            counters: counters.iter(),
        }
    }

    /// What was chosen as a spell or ability was announced.
    pub(crate) fn of(choices: &'a crate::choose::Choices) -> Chosen<'a> {
        Chosen::new(choices.cost_kinds(), choices.cost_counters())
    }
}

/// Who pays and for what: the player, the object whose ability it is, and the objects that cannot be picked because
/// the cost already takes them (the source, which the price taps or loses, and what earlier parts picked).
pub(crate) struct Payer<'a> {
    /// The game.
    pub(crate) state: &'a GameState,
    /// The player who pays.
    pub(crate) player: PlayerId,
    /// The object whose ability is activated.
    pub(crate) source: ObjectId,
    /// What cannot be picked.
    pub(crate) barred: &'a [ObjectId],
    /// The permanent whose static ability gave the ability being paid for (`Ref::Granter`).
    pub(crate) granter: Option<ObjectId>,
    /// What the payment is for: a ban on paying costs reads only costs (`r4707_pay_costs`).
    pub(crate) pays: crate::r4707_pay_costs::PaysFor,
}

impl Payer<'_> {
    /// The objects among `from` that match `filter`, are not barred and that `keep` lets through.
    fn matching(
        &self,
        from: impl Iterator<Item = ObjectId>,
        filter: &Selector,
        keep: impl Fn(ObjectId) -> bool,
    ) -> Vec<ObjectId> {
        let Some(source) = self.state.object(self.source) else {
            return Vec::new();
        };
        let scope = Scope {
            granter: self.granter,
            ..Scope::announcing(self.state, self.player, source.reference())
        };
        let (named, filter) = self.clread16_named(filter);
        from.filter(|id| !self.barred.contains(id) && keep(*id))
            .filter(|id| {
                self.state.object(*id).is_some_and(|object| {
                    let it = object.reference();
                    named.only.iter().all(|only| only.contains(&it))
                        && !named.others.iter().any(|others| others.contains(&it))
                        && scope.selects(&filter, object.reference()).unwrap_or(false)
                })
            })
            .collect()
    }

    /// The objects each name in `filter` stands for while a resolution asks for the payment ("you may exile it": the
    /// card that died), those it keeps out ("another nonland permanent"), and the rest of the filter; a cost of announcing names nothing a resolution does.
    fn clread16_named<'f>(&self, filter: &'f Selector) -> (Named, std::borrow::Cow<'f, Selector>) {
        let mut named = Named::default();
        if self.pays != crate::r4707_pay_costs::PaysFor::Effect {
            return (named, std::borrow::Cow::Borrowed(filter));
        }
        let rest: Vec<Pred> = filter
            .0
            .iter()
            .filter(|pred| {
                let (is, named_in) = match pred {
                    Pred::Not(inner) => (&**inner, &mut named.others),
                    pred => (*pred, &mut named.only),
                };
                let Pred::Is(
                    name @ (Ref::Arrived { .. }
                    | Ref::Triggering
                    | Ref::Dealer
                    | Ref::Bound(_)
                    | Ref::Target(_)),
                ) = is
                else {
                    return true;
                };
                match crate::resolve::clread16_named_now(self.state, name) {
                    Some(objects) => {
                        named_in.push(objects);
                        false
                    }
                    None => true,
                }
            })
            .cloned()
            .collect();
        if named.only.is_empty() && named.others.is_empty() {
            return (named, std::borrow::Cow::Borrowed(filter));
        }
        (named, std::borrow::Cow::Owned(Selector(rest)))
    }
}

/// What the names in the filter of a payment stand for while a resolution asks for it.
#[derive(Default)]
struct Named {
    /// The objects of each name the pick must be among.
    only: Vec<Vec<ObjectRef>>,
    /// The objects of each name the pick must not be among.
    others: Vec<Vec<ObjectRef>>,
}

/// The largest X a pick whose filter reads X is tried with: more than any mana value or count a game has.
pub(crate) const R301_MOST_X: u32 = 64;

impl Kind {
    /// Whether paying moves the object to another zone, so a target it was is a new object (CR 400.7); tapping,
    /// untapping, revealing and adding or removing counters leave it where it is.
    pub(crate) const fn moves(self) -> bool {
        match self {
            Kind::Reveal
            | Kind::Tap
            | Kind::TapPower
            | Kind::Untap
            | Kind::Counter
            | Kind::Blight(_)
            | Kind::Behold(false)
            | Kind::Lc4Unattach
            | Kind::R6012Choose => false,
            Kind::Sacrifice
            | Kind::Discard
            | Kind::Exile
            | Kind::ExileHand
            | Kind::Return
            | Kind::ExilePermanent
            | Kind::ExileSpell
            | Kind::ExileAny
            | Kind::Evidence
            | Kind::R5511CardTypes
            | Kind::R6703TotalValue(_)
            | Kind::Behold(true)
            | Kind::R113BottomAny
            | Kind::ToLibrary(..)
            | Kind::Forage
            | Kind::Craft
            | Kind::ExiledToGraveyard => true,
        }
    }
}

impl Pick {
    /// How many objects a pick that asks for no total takes: one permanent loses all the counters of a cost.
    fn takes(&self) -> usize {
        match self.kind {
            Kind::Counter => self.count.min(1),
            _ => self.count,
        }
    }

    /// The pick once X is announced as `x`: its filter reads `x` in the place of X.
    fn r301_at(&self, x: u32) -> Pick {
        Pick {
            filter: self
                .filter
                .r301_with_x(i32::try_from(x).unwrap_or(i32::MAX)),
            reads_x: false,
            alike: None,
            ..self.clone()
        }
    }

    /// The largest X that leaves the pick enough to take; 0 when none does.
    fn r301_most(&self, payer: &Payer<'_>) -> u32 {
        (0..=R301_MOST_X)
            .rev()
            .find(|x| {
                let at = self.r301_at(*x);
                !at.short(payer.state, &at.candidates(payer))
            })
            .unwrap_or(0)
    }

    /// Whether the part removes a counter of any kind, whose kind the player picks for each permanent.
    pub(crate) fn w2f_any_kind(&self) -> bool {
        self.kind == Kind::Counter && c11c_counter_picks::c11c_kind(&self.filter).is_none()
    }

    /// The color whose mana symbols a total pick counts, if it counts symbols rather than mana value.
    pub(crate) const fn p160_symbols(&self) -> Option<mtg_core::color::Color> {
        match self.kind {
            Kind::R6703TotalValue(symbols) => symbols,
            _ => None,
        }
    }

    /// The objects the player may pick for this part.
    pub(crate) fn candidates(&self, payer: &Payer<'_>) -> Vec<ObjectId> {
        let mut found = match self.kind {
            Kind::Sacrifice => sacrifice::candidates(payer, &self.filter),
            Kind::Discard => discard::candidates(payer, &self.filter),
            Kind::Exile | Kind::Evidence | Kind::R5511CardTypes | Kind::R6703TotalValue(_) => {
                exile::candidates(payer, &self.filter)
            }
            Kind::ExileHand => exile_hand::candidates(payer, &self.filter),
            Kind::Reveal => reveal::candidates(payer, &self.filter),
            Kind::Tap => tap::candidates(payer, &self.filter),
            Kind::TapPower => tap::crew_candidates(payer, &self.filter),
            Kind::Return | Kind::Blight(_) => bounce::candidates(payer, &self.filter),
            Kind::ExilePermanent => bounce::exile_candidates(payer, &self.filter),
            Kind::ExileSpell => r5512_exile_spell::candidates(payer, &self.filter),
            Kind::Untap => untap::candidates(payer, &self.filter),
            Kind::Counter => c11c_counter_picks::c11c_candidates(payer, &self.filter, self.count),
            Kind::ExileAny | Kind::R113BottomAny => exile::candidates_any(payer, &self.filter),
            Kind::Behold(_) => behold::candidates(payer, &self.filter),
            Kind::R6012Choose => r6012_choose::candidates(payer, &self.filter),
            Kind::Lc4Unattach => lc4_unattach::candidates(payer, &self.filter),
            Kind::ToLibrary(from, _) => to_library::candidates(payer, from, &self.filter),
            Kind::Forage => forage::candidates(payer),
            Kind::Craft => exile::craft_candidates(payer, &self.filter),
            Kind::ExiledToGraveyard => exiled::candidates(payer, &self.filter),
        };
        // A prohibition keeps an object out of the cost it forbids (`prohibit.rs`).
        found.retain(|id| match self.kind {
            Kind::Sacrifice => {
                crate::prohibit::may_sacrifice(payer.state, payer.player, *id)
                    && !crate::r4707_pay_costs::r4707_sacrifice_barred(
                        payer.state,
                        payer.player,
                        *id,
                        payer.pays,
                    )
            }
            Kind::Discard => crate::prohibit::may_discard(payer.state, payer.player, *id),
            Kind::Exile
            | Kind::R5511CardTypes
            | Kind::R6703TotalValue(_)
            | Kind::ExileHand
            | Kind::ExileAny
            | Kind::ExilePermanent
            | Kind::ExileSpell
            | Kind::Craft
            | Kind::Behold(true) => crate::prohibit::may_exile(payer.state, *id),
            Kind::Blight(_) => source::may_put(payer.state, *id, &CounterKind::MinusOneMinusOne),
            _ => true,
        });
        if let Some(alike) = self.alike {
            r5518_alike::keep_in_sets(payer.state, &mut found, self.count, alike);
        }
        found
    }

    /// Whether `candidates` cannot pay the part: too few of them, or too little power among them.
    pub(crate) fn short(&self, state: &GameState, candidates: &[ObjectId]) -> bool {
        if self.up_to {
            return false;
        }
        if self.r6702_total {
            return r6702_summing_to(state, candidates, self.count).is_none();
        }
        if let Some(alike) = self.alike {
            return !r5518_alike::r5518_has_set(state, candidates, self.count, alike);
        }
        if self.r4709_rule().is_some() {
            let mut groups = self.r4709_groups(state, candidates);
            groups.sort_unstable();
            groups.dedup();
            return groups.len() < self.count;
        }
        match self.kind {
            Kind::TapPower => usize::try_from(tap::total_power(state, candidates, self.r122_crew))
                .is_ok_and(|total| total < self.count),
            Kind::Evidence | Kind::R6703TotalValue(_) => {
                usize::try_from(evidence::p160_total(state, candidates, self.p160_symbols()))
                    .is_ok_and(|total| total < self.count)
            }
            Kind::R5511CardTypes => {
                usize::try_from(r5511_card_types::r5511_types_among(state, candidates))
                    .is_ok_and(|among| among < self.count)
            }
            _ => candidates.len() < self.takes(),
        }
    }

    /// What the part takes without a question when the player has nothing to choose between: all of `candidates`
    /// when they are exactly as many as it takes, the one candidate for a pick by power, and nothing for 0.
    pub(crate) fn unasked(
        &self,
        state: &GameState,
        candidates: &[ObjectId],
    ) -> Option<Vec<ObjectId>> {
        // "Up to three": none is a pick too, so only an empty list goes unasked.
        if self.up_to {
            return candidates.is_empty().then(Vec::new);
        }
        if self.r6702_total {
            let alone = candidates.len() == 1
                && usize::try_from(evidence::total_value(state, candidates)).ok()
                    == Some(self.count);
            return alone.then(|| candidates.to_vec());
        }
        let alone = match self.kind {
            Kind::TapPower | Kind::R5511CardTypes => candidates.len() == 1,
            Kind::Evidence | Kind::R6703TotalValue(_) => {
                candidates.len() == 1
                    || usize::try_from(evidence::p160_total(state, candidates, self.p160_symbols()))
                        .is_ok_and(|total| total == self.count)
            }
            Kind::Forage => forage::alone(state, candidates),
            _ if self.r4709_rule().is_some() => {
                let mut groups = self.r4709_groups(state, candidates);
                groups.sort_unstable();
                groups.dedup();
                candidates.len() == self.count && groups.len() == self.count
            }
            Kind::Counter if self.count > 1 => candidates.len() == 1,
            _ => {
                candidates.len() == self.count
                    && self
                        .alike
                        .is_none_or(|alike| r5518_alike::r5518_alike(state, candidates, alike))
            }
        };
        if alone {
            Some(candidates.to_vec())
        } else if self.count == 0 {
            Some(Vec::new())
        } else {
            None
        }
    }

    /// What the objects taken must not share ("with different names"), from the filter.
    pub(crate) fn r4709_rule(&self) -> Option<&mtg_cards::refs::TargetSet> {
        self.filter.0.iter().find_map(|pred| match pred {
            mtg_cards::refs::Pred::Apart(rule) => Some(rule),
            _ => None,
        })
    }

    /// The group of each object by what the objects taken must not share, numbered in order of first sight; empty
    /// when they may share anything.
    pub(crate) fn r4709_groups(&self, state: &GameState, objects: &[ObjectId]) -> Vec<u32> {
        let Some(rule) = self.r4709_rule() else {
            return Vec::new();
        };
        let mut keys: Vec<u64> = Vec::new();
        objects
            .iter()
            .map(|id| {
                let key = crate::choose::object_key(state, rule, *id);
                let at = keys
                    .iter()
                    .position(|seen| *seen == key)
                    .unwrap_or_else(|| {
                        keys.push(key);
                        keys.len() - 1
                    });
                u32::try_from(at).unwrap_or(u32::MAX)
            })
            .collect()
    }

    /// The fewest and the most objects the question takes from `candidates`.
    pub(crate) fn bounds(&self, state: &GameState, candidates: &[ObjectId]) -> (u32, u32) {
        let offered = candidates.len();
        if matches!(
            self.kind,
            Kind::TapPower | Kind::Evidence | Kind::R5511CardTypes | Kind::R6703TotalValue(_)
        ) {
            return (1, u32::try_from(offered).unwrap_or(u32::MAX));
        }
        if self.kind == Kind::Counter {
            return (1, 1);
        }
        if self.kind == Kind::Forage {
            return forage::bounds(state, candidates);
        }
        if self.r6702_total {
            return (1, u32::try_from(offered).unwrap_or(u32::MAX));
        }
        let count = u32::try_from(self.count).unwrap_or(u32::MAX);
        if self.up_to {
            return (0, count.min(u32::try_from(offered).unwrap_or(u32::MAX)));
        }
        (count, count)
    }

    /// The total the question for this pick states, the values in the order of `candidates`, so whoever answers sees how
    /// far a set goes: the mana values that must make exactly the total ("with total mana value X"), the power, mana
    /// values or card types that must reach the least ("with total power 3 or more"); none for any other pick.
    pub(crate) fn r6702_cards_total(
        &self,
        state: &GameState,
        candidates: &[ObjectId],
    ) -> Option<Box<CardsTotal>> {
        let small = |value: u32| i32::try_from(value).unwrap_or(i32::MAX);
        let values = |of: &dyn Fn(ObjectId) -> u32| -> Vec<i32> {
            candidates.iter().map(|id| small(of(*id))).collect()
        };
        let (values, kinds, stat) = match self.kind {
            _ if self.r6702_total => (
                values(&|id| evidence::value_of(state, id)),
                Vec::new(),
                "mana value",
            ),
            Kind::TapPower => (
                values(&|id| tap::power_of(state, id, self.r122_crew)),
                Vec::new(),
                "power",
            ),
            Kind::Evidence | Kind::R6703TotalValue(_) => {
                let symbols = self.p160_symbols();
                (
                    values(&|id| evidence::p160_total(state, &[id], symbols)),
                    Vec::new(),
                    if symbols.is_some() {
                        "mana symbols"
                    } else {
                        "mana value"
                    },
                )
            }
            Kind::R5511CardTypes => (
                Vec::new(),
                candidates
                    .iter()
                    .map(|id| r5511_card_types::type_bits(state, *id))
                    .collect(),
                "card types",
            ),
            _ => return None,
        };
        Some(Box::new(CardsTotal {
            most: i32::try_from(self.count).unwrap_or(i32::MAX),
            exact: self.r6702_total,
            least: !self.r6702_total,
            or_none: false,
            kinds,
            values,
            stat: stat.to_owned(),
        }))
    }

    /// Why `picked` cannot pay the part, when they cannot: too little power or mana value for a pick by total, or not one
    /// Food or three cards for a forage.
    pub(crate) fn weak(&self, state: &GameState, picked: &[ObjectId]) -> Option<IllegalAnswer> {
        if let Some(alike) = self.alike
            && !r5518_alike::r5518_alike(state, picked, alike)
        {
            return Some(IllegalAnswer::WrongPick(match alike {
                Alike::SameName => "cards with the same name",
                Alike::ShareColor => "cards that share a color",
                Alike::R112SameOwner => "cards from a single graveyard",
                Alike::R702ShareCardType => "cards that share a card type",
                Alike::R6012ShareCreatureType => "objects that share a creature type",
            }));
        }
        if self.r4709_rule().is_some() {
            let groups = self.r4709_groups(state, picked);
            let mut apart = groups.clone();
            apart.sort_unstable();
            apart.dedup();
            if apart.len() < groups.len() {
                return Some(IllegalAnswer::Duplicate("card of one kind"));
            }
        }
        let needed = u32::try_from(self.count).unwrap_or(u32::MAX);
        if self.r6702_total && evidence::total_value(state, picked) != needed {
            return Some(IllegalAnswer::WrongPick(
                "permanents with exactly that total mana value",
            ));
        }
        match self.kind {
            Kind::TapPower => {
                let got = tap::total_power(state, picked, self.r122_crew);
                (got < needed).then_some(IllegalAnswer::TooLittlePower { needed, got })
            }
            Kind::Evidence | Kind::R6703TotalValue(_) => {
                let got = evidence::p160_total(state, picked, self.p160_symbols());
                (got < needed).then_some(IllegalAnswer::TooLittleValue { needed, got })
            }
            Kind::R5511CardTypes => {
                let got = r5511_card_types::r5511_types_among(state, picked);
                (got < needed).then_some(IllegalAnswer::TooFewCardTypes { needed, got })
            }
            Kind::Forage => (!forage::valid(state, picked)).then_some(IllegalAnswer::WrongPick(
                "one Food to sacrifice or three cards of the graveyard to exile",
            )),
            _ => None,
        }
    }

    /// What the question asks of the player, in the words of a card.
    pub(crate) fn text(&self) -> String {
        let text = self.r5518_kind_text();
        match self.alike {
            // The words name the graveyard already: "Exile 2 creature cards from a single graveyard."
            Some(Alike::R112SameOwner) => {
                text.replace("from a graveyard", "from a single graveyard")
            }
            Some(alike) => format!(
                "{}{}",
                text.trim_end_matches('.'),
                r5518_alike::r5518_words(alike)
            ),
            None => text,
        }
    }

    /// What the question asks of the player for the kind of pick, before the set's words.
    fn r5518_kind_text(&self) -> String {
        match self.kind {
            Kind::Sacrifice if self.up_to => {
                crate::wording::sacrifice_up_to(&self.filter, self.count)
            }
            Kind::Sacrifice => crate::wording::sacrifice(&self.filter, self.count),
            Kind::Discard => crate::wording::discard_matching(&self.filter, self.count),
            Kind::Exile => exile::text(&self.filter, self.count),
            Kind::ExileHand => exile_hand::text(&self.filter, self.count),
            Kind::Reveal => reveal::text(&self.filter, self.count),
            Kind::Tap => tap::text(&self.filter, self.count),
            Kind::TapPower => tap::power_text(&self.filter, self.count),
            Kind::Return => bounce::text(&self.filter, self.count),
            Kind::ExilePermanent => bounce::exile_text(&self.filter, self.count),
            Kind::ExileSpell => r5512_exile_spell::text(&self.filter),
            Kind::Untap => untap::text(&self.filter, self.count),
            Kind::Counter => c11c_counter_picks::c11c_text(&self.filter, self.count),
            Kind::ExileAny => exile::text_any(&self.filter, self.count),
            Kind::Evidence => evidence::text(self.count),
            Kind::R6703TotalValue(symbols) => {
                evidence::r6703_text(&self.filter, self.count, symbols)
            }
            Kind::R5511CardTypes => r5511_card_types::r5511_text(self.count),
            Kind::Blight(count) => blight::text(count),
            Kind::Behold(exile) => behold::text(&self.filter, self.count, exile),
            Kind::R6012Choose => r6012_choose::text(&self.filter),
            Kind::Lc4Unattach => lc4_unattach::text(&self.filter),
            Kind::ToLibrary(from, bottom) => {
                to_library::text(from, &self.filter, self.count, bottom)
            }
            Kind::R113BottomAny => to_library::r113_text_any(&self.filter, self.count),
            Kind::Forage => forage::text(),
            Kind::Craft => exile::craft_text(&self.filter, self.count),
            Kind::ExiledToGraveyard => exiled::text(self.count),
        }
    }

    /// The events that pay this part with `object`, picked for it.
    fn events(
        &self,
        state: &GameState,
        player: PlayerId,
        object: ObjectId,
        kinds: &mut std::slice::Iter<'_, CounterKind>,
    ) -> Vec<Event> {
        match self.kind {
            Kind::ToLibrary(from, bottom) => to_library::events(state, from, bottom, object),
            Kind::R113BottomAny => to_library::events(state, ZoneKind::Graveyard, true, object),
            Kind::Blight(count) => blight::events(state, object, count),
            Kind::Behold(true) => behold::exile_events(state, player, object),
            Kind::Counter => (0..self.count)
                .filter_map(|_| self.event(state, player, object, kinds))
                .collect(),
            _ => self
                .event(state, player, object, kinds)
                .into_iter()
                .collect(),
        }
    }

    /// The event that pays this part with `object`, picked for it.
    fn event(
        &self,
        state: &GameState,
        player: PlayerId,
        object: ObjectId,
        kinds: &mut std::slice::Iter<'_, CounterKind>,
    ) -> Option<Event> {
        match self.kind {
            Kind::Sacrifice => sacrifice::event(state, object),
            Kind::Discard => Some(discard::event(player, object)),
            Kind::Exile
            | Kind::ExileHand
            | Kind::Craft
            | Kind::ExilePermanent
            | Kind::ExileSpell => exile_hand::event(state, object),
            Kind::Reveal => Some(reveal::event(player, object)),
            Kind::Tap | Kind::TapPower => Some(tap::event(object)),
            Kind::Return => bounce::event(state, object),
            Kind::Untap => Some(untap::event(object)),
            Kind::Counter => c11c_counter_picks::c11c_event(state, &self.filter, object, kinds),
            Kind::ExileAny | Kind::Evidence | Kind::R5511CardTypes | Kind::R6703TotalValue(_) => {
                exile::event(state, object)
            }
            Kind::Behold(_) => behold::event(state, player, object),
            Kind::Forage => forage::event(state, object),
            Kind::ExiledToGraveyard => exiled::event(state, object),
            Kind::Lc4Unattach => Some(crate::events::Event::Unattached { object }),
            Kind::Blight(_) | Kind::ToLibrary(..) | Kind::R113BottomAny | Kind::R6012Choose => None,
        }
    }
}

#[cfg(test)]
mod tests;

/// A part that takes all of a kind the payer has, with nothing to choose: "discard your hand", "sacrifice all
/// permanents you control".
pub(crate) fn whole_part(item: &CostItem) -> Option<Part> {
    if discards_the_hand(item) {
        return Some(Part::DiscardHand);
    }
    if reveal::reveals_the_hand(item) {
        return Some(Part::RevealHand);
    }
    r303c_sacrifice_all::r303c_reads(item).map(Part::SacrificeAll)
}

/// "Discard your hand": a discard counted as every card of the payer's hand, with no filter.
fn discards_the_hand(item: &CostItem) -> bool {
    matches!(item, CostItem::Discard { count: Amount::Count(cards), filter: None }
        if cards.0 == [Pred::In(ZoneKind::Hand), Pred::OwnedBy(mtg_cards::refs::Ref::You)])
}

/// The name of a part of a cost read off the card by the layers: unread, nobody can pay it.
const fn own_part(item: &CostItem) -> &'static str {
    if matches!(item, CostItem::OwnManaCost) {
        "OwnManaCost"
    } else if matches!(item, CostItem::OwnManaCostLess(_)) {
        "OwnManaCostLess"
    } else {
        "OwnManaValue"
    }
}

/// The life each other player still in the game gains as the cost is paid; one who can't gain life gains none.
/// The payer gets `amount` poison counters ("Ward—Get five poison counters.").
fn r4705_poison(payer: PlayerId, amount: u32) -> Vec<Event> {
    i32::try_from(amount)
        .ok()
        .filter(|delta| *delta > 0)
        .map(|delta| {
            Event::CountersChanged(crate::counters::CountersChanged {
                on: crate::choose::Target::Player(payer),
                counter: CounterKind::Poison,
                delta,
            })
        })
        .into_iter()
        .collect()
}

fn r286_others_gain(state: &GameState, payer: PlayerId, amount: u32) -> Vec<Event> {
    if amount == 0 {
        return Vec::new();
    }
    state
        .turn_order_from(payer)
        .into_iter()
        .filter(|player| *player != payer && state.is_alive(*player))
        .filter(|player| !crate::rules::cant_gain_life(state, *player))
        .map(|player| Event::LifeGained { player, amount })
        .collect()
}

/// Some of `candidates`, at least one, whose mana values add up to exactly `total`, those named first if they do (a
/// subset sum); none if no choice does.
fn r6702_summing_to(
    state: &GameState,
    candidates: &[ObjectId],
    total: usize,
) -> Option<Vec<ObjectId>> {
    let mut reached: Vec<Option<Vec<ObjectId>>> = vec![None; total + 1];
    for id in candidates {
        let Ok(value) = usize::try_from(evidence::value_of(state, *id)) else {
            continue;
        };
        for at in (value..=total).rev() {
            if reached[at].is_some() {
                continue;
            }
            let mut with = if at == value {
                Vec::new()
            } else {
                let Some(before) = reached[at - value].clone() else {
                    continue;
                };
                before
            };
            with.push(*id);
            reached[at] = Some(with);
        }
    }
    reached.pop().flatten()
}
