//! What the mana abilities of a payment take ("Sacrifice a creature", "Forage"), asked of the payer once they laid the
//! payment out by hand (CR 601.2g, 601.2h, 605.3a: the player who activates a mana ability chooses how its cost is paid).
//!
//! The question stands between the payment and its events and lives outside the state, like the announcement it pays for:
//! each answer narrows what the sources of the payment may take (`ManaOption::takes`), and the payment is made with the
//! narrowed sources once nothing is left to ask. Any other answer (Undo, Back) is one to the payment itself. A payment
//! the player leaves to the game (`PayChoice::Auto`, `Complete`) asks nothing: `mana_takes::assignment` picks.

use mtg_core::ids::{ObjectId, PlayerId};

use crate::choose::{CardsChoice, CardsOptions, check_cards};
use crate::decision::{Answer, Decision, DecisionKind, PayChoice, PayOptions};
use crate::error::IllegalAnswer;
use crate::mana::{ManaOption, Payment, Take};
use crate::mana_ability::picks_of;
use crate::mana_takes::{assignment, sources_of, without_taken};
use crate::parts::{Kind, Payer, Pick};
use crate::state::GameState;

/// One part of a mana ability's cost: the permanent whose ability it is, the first of the alike ways the part is asked
/// with ([`alike`]) and its place among the ability's takes.
type Place = (ObjectId, usize, usize);

/// A payment laid out by hand whose mana abilities still ask what they take.
#[derive(Debug, Clone)]
pub(crate) struct Taking {
    /// The payment decision, its sources narrowed to what was chosen so far.
    pub(crate) payment: Decision,
    /// The payment the player laid out.
    paid: Payment,
    /// The parts that are settled.
    settled: Vec<Place>,
    /// The part the question is about and its pick.
    asked: (Place, Pick),
    /// The question.
    question: CardsOptions,
}

impl Taking {
    /// The question `answer` to the payment `decision` leaves open, or `None` when nothing is there to choose.
    pub(crate) fn begin(state: &GameState, decision: &Decision, answer: &Answer) -> Option<Taking> {
        let (DecisionKind::PayMana(options), Answer::PayMana(PayChoice::Manual(paid))) =
            (&decision.kind, answer)
        else {
            return None;
        };
        // Most payments take nothing: their sources are not looked at again.
        if sources_of(&options.sources, &paid.taps)
            .iter()
            .all(|option| option.takes.is_empty())
        {
            return None;
        }
        next(state, decision.clone(), paid.clone(), Vec::new())
    }

    /// The question as the payer is asked it.
    pub(crate) fn decision(&self) -> Decision {
        Decision {
            player: self.payment.player,
            kind: DecisionKind::ChooseCards(self.question.clone()),
        }
    }

    /// The answer to the payment itself, its sources narrowed to every choice.
    pub(crate) fn paid(self) -> (Decision, Answer) {
        (self.payment, Answer::PayMana(PayChoice::Manual(self.paid)))
    }

    /// Takes `choice` for the part that was asked: the next question, or the payment with nothing left to ask.
    pub(crate) fn choose(
        self,
        state: &GameState,
        choice: &CardsChoice,
    ) -> Result<Result<Taking, (Decision, Answer)>, IllegalAnswer> {
        check_cards(&self.question, &choice.0)?;
        let (place, pick) = &self.asked;
        if let Some(why) = pick.weak(state, &choice.0) {
            return Err(why);
        }
        let mut payment = self.payment.clone();
        let mut paid = self.paid.clone();
        if let DecisionKind::PayMana(options) = &mut payment.kind {
            follow(&options.sources, &mut paid, *place, &choice.0);
            narrow(state, &mut options.sources, *place, pick, &choice.0);
            if assigned(options, &paid).is_none() {
                return Err(IllegalAnswer::NotOffered("permanents to take"));
            }
        }
        let mut settled = self.settled.clone();
        settled.push(*place);
        Ok(match next(state, payment.clone(), paid.clone(), settled) {
            Some(taking) => Ok(taking),
            None => Err(Taking {
                payment,
                paid,
                ..self
            }
            .paid()),
        })
    }
}

/// The sources of `paid` as the payment uses them, without what helps pay or is a card exiled for its own mana.
fn used(options: &PayOptions, paid: &Payment) -> Vec<ManaOption> {
    let sources: Vec<ManaOption> = sources_of(&options.sources, &paid.taps)
        .into_iter()
        .cloned()
        .collect();
    let helped = crate::help::Used::new(&paid.convoke, &paid.improvise, &[]);
    let exiled: Vec<ObjectId> = sources
        .iter()
        .filter(|option| option.exile)
        .map(|option| option.source.object)
        .collect();
    without_taken(&sources, &|id| helped.taps(id) || exiled.contains(&id))
}

/// What each source of `paid` would take, or `None` when they cannot all take.
fn assigned(options: &PayOptions, paid: &Payment) -> Option<Vec<Vec<Vec<ObjectId>>>> {
    assignment(&used(options, paid).iter().collect::<Vec<_>>())
}

/// The first part among the sources of `paid` that is not `settled` and leaves the payer a choice.
fn next(
    state: &GameState,
    payment: Decision,
    paid: Payment,
    mut settled: Vec<Place>,
) -> Option<Taking> {
    let DecisionKind::PayMana(options) = &payment.kind else {
        return None;
    };
    // A payment that cannot be made is refused as the payment it is.
    assigned(options, &paid)?;
    let sources = used(options, &paid);
    for option in sources.iter().filter(|option| !option.takes.is_empty()) {
        let source = option.source.object;
        let picks = picks_of(state, payment.player, option);
        for (at, (take, pick)) in option.takes.iter().zip(picks).enumerate() {
            let ways = alike(&options.sources, option, at);
            let place = place_of(&options.sources, option, at);
            if settled.contains(&place) {
                continue;
            }
            let uses = sources
                .iter()
                .filter(|other| ways.iter().any(|way| way.source == other.source))
                .count();
            let count = usize::try_from(take.count).unwrap_or(usize::MAX);
            let pick = Pick {
                count: count.saturating_mul(uses),
                ..pick
            };
            let mut take = take.clone();
            for way in &ways {
                let more = way.takes[at].from.iter().copied();
                let more: Vec<ObjectId> = more.filter(|id| !take.from.contains(id)).collect();
                take.from.extend(more);
            }
            let from = candidates(state, payment.player, &sources, option, &take, &pick);
            if pick.unasked(state, &from).is_some() {
                settled.push(place);
                continue;
            }
            if let Some(places) = all_go(state, &payment, &sources, option, &settled, &from) {
                settled.extend(places);
                continue;
            }
            let (min, max) = pick.bounds(state, &from);
            let question = CardsOptions {
                source,
                from,
                min,
                max,
                text: pick.text(),
                can_cancel: options.can_cancel,
                one_per_name: false,
                total: None,
                groups: Vec::new(),
                kinds: Vec::new(),
                targeted: Box::default(),
            };
            return Some(Taking {
                paid,
                settled,
                asked: (place, pick),
                question,
                payment,
            });
        }
    }
    None
}

/// The parts of the abilities of the permanent of `option` that together take every one of `from`, all in the same way:
/// whichever part takes which, the same cards go, so nothing is asked (Cadaverous Bloom used for {B}{B} and for {G}{G}
/// with two cards in hand).
fn all_go(
    state: &GameState,
    payment: &Decision,
    sources: &[ManaOption],
    option: &ManaOption,
    settled: &[Place],
    from: &[ObjectId],
) -> Option<Vec<Place>> {
    let DecisionKind::PayMana(options) = &payment.kind else {
        return None;
    };
    let mut same: Option<Pick> = None;
    let mut places = Vec::new();
    let object = option.source.object;
    for other in sources.iter().filter(|other| other.source.object == object) {
        let picks = picks_of(state, payment.player, other);
        for (at, (take, pick)) in other.takes.iter().zip(picks).enumerate() {
            let place = place_of(&options.sources, other, at);
            if settled.contains(&place) {
                continue;
            }
            let takes = candidates(state, payment.player, sources, other, take, &pick);
            if takes.len() != from.len() || !takes.iter().all(|id| from.contains(id)) {
                return None;
            }
            let count = same.as_ref().map_or(0, |pick| pick.count);
            let alone = Pick {
                count,
                ..pick.clone()
            };
            if same.as_ref().is_some_and(|same| *same != alone) {
                return None;
            }
            same = Some(Pick {
                count: count.saturating_add(pick.count),
                ..pick
            });
            places.push(place);
        }
    }
    same?.unasked(state, from).map(|_| places)
}

/// The ways of the ability of `option` that differ from it in nothing but what the part at `at` takes, itself included: an
/// ability that makes the mana its sacrificed land could has a way for each land (Squandered Resources), and two lands
/// alike are the payer's to choose between. The other uses of the same ability count as the same way.
fn alike<'a>(sources: &'a [ManaOption], option: &ManaOption, at: usize) -> Vec<&'a ManaOption> {
    sources
        .iter()
        .filter(|other| other.source.object == option.source.object && other.takes.len() > at)
        .filter(|other| {
            other.source == option.source
                || other.takes[at].from != option.takes[at].from
                    && other.made() == option.made()
                    && other.takes.len() == option.takes.len()
                    && other.takes[at].count == option.takes[at].count
        })
        .collect()
}

/// Moves each use of the ways asked about at `place` to the way that takes what was chosen for it.
fn follow(sources: &[ManaOption], paid: &mut Payment, place: Place, chosen: &[ObjectId]) {
    let (object, _, at) = place;
    let mut left = chosen.to_vec();
    for tap in &mut paid.taps {
        let Some(option) = sources.iter().find(|option| option.source == *tap) else {
            continue;
        };
        if tap.object != object || place_of(sources, option, at) != place {
            continue;
        }
        let ways = alike(sources, option, at);
        if ways.len() < 2 {
            continue;
        }
        let taker = left.iter().enumerate().find_map(|(index, id)| {
            let way = ways.iter().find(|way| way.takes[at].from.contains(id))?;
            Some((index, way.source))
        });
        if let Some((index, source)) = taker {
            left.remove(index);
            *tap = source;
        }
    }
}

/// Where the part at `at` of `option` stands.
fn place_of(sources: &[ManaOption], option: &ManaOption, at: usize) -> Place {
    let first = alike(sources, option, at)
        .iter()
        .map(|way| way.source.ability)
        .min();
    let ability = first.unwrap_or(option.source.ability);
    (option.source.object, ability, at)
}

/// What the part may take in this payment: what it lists, and for a forage the other way to forage too, but no permanent
/// another source of the payment makes its mana with and nothing chosen for another part.
fn candidates(
    state: &GameState,
    player: PlayerId,
    sources: &[ManaOption],
    option: &ManaOption,
    take: &Take,
    pick: &Pick,
) -> Vec<ObjectId> {
    let own = option.source.object;
    let uses = sources
        .iter()
        .filter(|other| other.source.object == own)
        .count();
    let all = if pick.kind == Kind::Forage {
        pick.candidates(&Payer {
            state,
            player,
            source: own,
            barred: &[],
            granter: None,
            pays: crate::r4707_pay_costs::PaysFor::ManaAbility,
        })
    } else {
        take.from.clone()
    };
    all.into_iter()
        .filter(|id| {
            let makes_mana = sources.iter().any(|other| other.source.object == *id);
            // The permanent itself may go only once its last use is made, and its own tap leaves nothing to tap.
            !makes_mana || (*id == own && take.from.contains(id) && uses > 0)
        })
        .collect()
}

/// Narrows the part at `place` of every source to `chosen`, and takes `chosen` out of what the other parts may take.
fn narrow(
    state: &GameState,
    sources: &mut [ManaOption],
    place: Place,
    pick: &Pick,
    chosen: &[ObjectId],
) {
    let places: Vec<Vec<Place>> = sources
        .iter()
        .map(|option| {
            (0..option.takes.len())
                .map(|at| place_of(sources, option, at))
                .collect()
        })
        .collect();
    for (option, places) in sources.iter_mut().zip(places) {
        for (take, at) in option.takes.iter_mut().zip(places) {
            if at != place {
                take.from.retain(|id| !chosen.contains(id));
                continue;
            }
            // One of several ways alike keeps what it takes; the payment uses the ways of what was chosen (`follow`).
            if take.from.iter().any(|id| chosen.contains(id)) || pick.kind == Kind::Forage {
                take.from = match take.from.as_slice() {
                    [one] if pick.kind != Kind::Forage => vec![*one],
                    _ => chosen.to_vec(),
                };
            }
            if pick.kind == Kind::Forage {
                // One Food is sacrificed, three cards are exiled (CR 701.61a).
                let sacrifice = chosen
                    .iter()
                    .all(|id| state.object(*id).is_some_and(|o| o.permanent().is_some()));
                take.sacrifice = sacrifice;
                take.exile = !sacrifice;
                take.count = u32::try_from(chosen.len()).unwrap_or(u32::MAX);
            }
        }
    }
}
