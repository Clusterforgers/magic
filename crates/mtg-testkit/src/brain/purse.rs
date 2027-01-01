//! Which mana sources pay ([`Rule::Purse`](super::knobs::Rule::Purse)): of the payments that take as many plain sources
//! as the game's own, one that leaves the colours of what else the seat holds.

use mtg_core::ids::ObjectId;
use mtg_core::mana::{ManaCost, ManaSymbol, ManaType};
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, PayChoice, PayOptions};
use mtg_engine::mana::{ManaOption, ManaSource, Payment};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;

use super::knobs::{Rule, follows};
use super::seen::Seen;
use crate::bot::apply_answer;

/// A permanent that taps for one mana of one of several types, and the ability for each.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Source {
    id: ObjectId,
    makes: Vec<(ManaType, ManaSource)>,
}

/// What one symbol of a cost takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Need {
    One(ManaType),
    Either(ManaType, ManaType),
}

impl Need {
    fn takes(self, mana: ManaType) -> bool {
        match self {
            Need::One(one) => one == mana,
            Need::Either(one, other) => one == mana || other == mana,
        }
    }
}

/// The coloured needs of `cost` and its generic part; none when it has a symbol paid in another way.
fn needs(cost: &ManaCost) -> Option<(Vec<Need>, usize)> {
    let (mut coloured, mut generic) = (Vec::new(), 0);
    for symbol in cost.symbols() {
        match symbol {
            ManaSymbol::Generic(n) => generic += *n as usize,
            ManaSymbol::Colored(color) => coloured.push(Need::One(ManaType::from(*color))),
            ManaSymbol::Colorless => coloured.push(Need::One(ManaType::Colorless)),
            ManaSymbol::Hybrid(a, b) => {
                coloured.push(Need::Either(ManaType::from(*a), ManaType::from(*b)));
            }
            _ => return None,
        }
    }
    Some((coloured, generic))
}

/// The sources of `from` that pay `needs`, each with its ability; none when the colours do not go round.
fn paid(needs: &[Need], from: &[&Source]) -> Option<Vec<(usize, ManaSource)>> {
    let Some((need, rest)) = needs.split_first() else {
        return Some(Vec::new());
    };
    from.iter().enumerate().find_map(|(at, source)| {
        let (_, tap) = source.makes.iter().find(|(mana, _)| need.takes(*mana))?;
        let mut left = from.to_vec();
        left.remove(at);
        let others = paid(rest, &left)?;
        let others = others
            .into_iter()
            .map(|(other, tap)| (other + usize::from(other >= at), tap));
        Some(std::iter::once((at, *tap)).chain(others).collect())
    })
}

/// The abilities with which all of `from` pay `cost` exactly.
fn taps(cost: &(Vec<Need>, usize), from: &[&Source]) -> Option<Vec<ManaSource>> {
    if from.len() != cost.0.len() + cost.1 {
        return None;
    }
    let coloured = paid(&cost.0, from)?;
    let free = (0..from.len()).filter(|at| !coloured.iter().any(|(used, _)| used == at));
    let free = free.filter_map(|at| from[at].makes.first().map(|(_, tap)| *tap));
    let mut taps: Vec<ManaSource> = coloured.iter().map(|(_, tap)| *tap).collect();
    taps.extend(free);
    Some(taps)
}

/// The mana of the dearest cost that sources pay and how many costs they do; and the coloured needs they meet.
type Reach = ((usize, usize), usize);

/// What the sources of `left` may still pay of `wanted`, each cost alone: the mana of the dearest and how many; and the
/// most coloured needs of one of them they meet, which tells a step on the way.
fn reach(wanted: &[(Vec<Need>, usize)], left: &[&Source]) -> Reach {
    let payable = wanted.iter().filter(|(coloured, generic)| {
        coloured.len() + generic <= left.len() && paid(coloured, left).is_some()
    });
    let sizes: Vec<usize> = payable.map(|(c, generic)| c.len() + generic).collect();
    let met = wanted.iter().map(|(coloured, _)| {
        let mut left = left.to_vec();
        let mut met = |need: &&Need| {
            let meets = |source: &&Source| source.makes.iter().any(|(mana, _)| need.takes(*mana));
            let at = left.iter().position(meets);
            at.map(|at| left.remove(at)).is_some()
        };
        coloured.iter().filter(|need| met(need)).count()
    });
    let dearest = sizes.iter().copied().max().unwrap_or(0);
    ((dearest, sizes.len()), met.max().unwrap_or(0))
}

/// Whether `option` only taps its permanent for one mana that pays for anything.
fn plain(option: &ManaOption) -> bool {
    option.count == 1
        && !option.extra
        && !option.tapless
        && !option.sacrifice
        && !option.exile
        && !option.repeat
        && option.only.is_empty()
        && option.also.is_empty()
        && option.takes.is_empty()
        && option.cost.symbols().is_empty()
        && (option.life, option.energy) == (0, 0)
}

/// The set of as many of `sources` as `used`, found by swapping one at a time, that pays `cost` and leaves the most of
/// `wanted` payable; none when that is no more than `used` leaves.
fn better(
    cost: &(Vec<Need>, usize),
    wanted: &[(Vec<Need>, usize)],
    sources: &[Source],
    used: &[bool],
) -> Option<Vec<ManaSource>> {
    let split = |used: &[bool], side: bool| -> Vec<&Source> {
        let of = sources.iter().zip(used).filter(|(_, used)| **used == side);
        of.map(|(source, _)| source).collect()
    };
    let start = reach(wanted, &split(used, false));
    let (mut held, mut most) = (used.to_vec(), start);
    loop {
        let mut best: Option<(Reach, Vec<bool>)> = None;
        for spent in (0..held.len()).filter(|at| held[*at]) {
            for kept in (0..held.len()).filter(|at| !held[*at]) {
                if sources[spent].makes.len() == sources[kept].makes.len()
                    && (sources[spent].makes.iter().zip(&sources[kept].makes))
                        .all(|(a, b)| a.0 == b.0)
                {
                    continue;
                }
                let mut swapped = held.clone();
                (swapped[spent], swapped[kept]) = (false, true);
                let left = reach(wanted, &split(&swapped, false));
                if left > best.as_ref().map_or(most, |(most, _)| *most)
                    && taps(cost, &split(&swapped, true)).is_some()
                {
                    best = Some((left, swapped));
                }
            }
        }
        let Some((left, swapped)) = best else {
            break;
        };
        (held, most) = (swapped, left);
    }
    (most.0 > start.0)
        .then(|| taps(cost, &split(&held, true)))
        .flatten()
}

/// How the seat of `engine`'s pending payment pays: the game's own way, or other plain sources when that leaves the
/// mana for more of its hand this turn.
pub fn payment(engine: &Engine, seen: &Seen<'_>, options: &PayOptions) -> PayChoice {
    other_payment(engine, seen, options).unwrap_or(PayChoice::Auto)
}

fn other_payment(engine: &Engine, seen: &Seen<'_>, options: &PayOptions) -> Option<PayChoice> {
    let main = matches!(seen.turn().step(), Step::Main1 | Step::Main2);
    if !follows(Rule::Purse) || !main || !seen.is_active(seen.seat()) {
        return None;
    }
    let own = options.proposal.as_ref()?;
    let only_taps = Payment {
        taps: own.taps.clone(),
        ..Payment::default()
    };
    if **own != only_taps || own.taps.is_empty() {
        return None;
    }
    let cost = needs(&options.cost)?;
    let mut sources: Vec<Source> = Vec::new();
    for option in options.sources.iter().filter(|option| plain(option)) {
        let id = option.source.object;
        let makes = (option.produces, option.source);
        match sources.iter_mut().find(|source| source.id == id) {
            Some(source) => source.makes.push(makes),
            None => sources.push(Source {
                id,
                makes: vec![makes],
            }),
        }
    }
    let used: Vec<bool> = sources
        .iter()
        .map(|source| own.taps.iter().any(|tap| tap.object == source.id))
        .collect();
    // Every source the game takes is one this reads.
    if used.iter().filter(|used| **used).count() != own.taps.len() {
        return None;
    }
    let left = sources.len() - own.taps.len();
    let leaders = seen.state().zone(Zone::Command(seen.seat())).iter();
    let leaders = leaders.filter(|id| seen.is_commander(**id));
    let wanted: Vec<(Vec<Need>, usize)> = seen
        .own_hand()
        .iter()
        .chain(leaders)
        .filter(|id| **id != options.spell)
        .filter_map(|id| needs(seen.card(*id)?.mana_cost.as_ref()?))
        .filter(|(coloured, generic)| (1..=left).contains(&(coloured.len() + generic)))
        .collect();
    if wanted.is_empty() {
        return None;
    }
    let choice = PayChoice::Manual(Payment {
        taps: better(&cost, &wanted, &sources, &used)?,
        ..Payment::default()
    });
    let decision = engine.decision()?;
    let taken = Answer::PayMana(choice.clone());
    apply_answer(&mut engine.clone(), decision, taken).ok()?;
    Some(choice)
}

#[cfg(test)]
mod tests {
    //! Goal: a payment leaves the colours of what else is in hand when another choice of sources pays as well, and is
    //! the game's own when none leaves more.
    use mtg_core::color::Color;
    use rstest::rstest;

    use super::*;

    /// A source for each word, one letter a colour it makes.
    fn sources(words: &str) -> Vec<Source> {
        let named = (1..).zip(words.split(' '));
        named
            .map(|(id, colours)| Source {
                id: ObjectId(id),
                makes: colours
                    .chars()
                    .enumerate()
                    .map(|(ability, letter)| {
                        let object = ObjectId(id);
                        (mana(letter), ManaSource { object, ability })
                    })
                    .collect(),
            })
            .collect()
    }

    fn mana(letter: char) -> ManaType {
        ManaType::from(match letter {
            'W' => Color::White,
            'U' => Color::Blue,
            'B' => Color::Black,
            'R' => Color::Red,
            _ => Color::Green,
        })
    }

    /// A cost in letters and a number.
    fn cost(words: &str) -> (Vec<Need>, usize) {
        let digits: String = words.chars().filter(char::is_ascii_digit).collect();
        let letters = words.chars().filter(char::is_ascii_alphabetic);
        let coloured = letters.map(|letter| Need::One(mana(letter))).collect();
        (coloured, digits.parse().unwrap_or(0))
    }

    #[rstest]
    #[case::the_other_land("W U", "1", "W", &[0], Some(&[2][..]))]
    #[case::already_right("W U", "1", "U", &[0], None)]
    #[case::no_other_way("W U", "W", "W", &[0], None)]
    #[case::the_dual_stays("WU W W", "1W", "U", &[0, 1], Some(&[2, 3][..]))]
    #[case::two_swaps("W W U U", "2", "WW", &[0, 1], Some(&[3, 4][..]))]
    #[case::out_of_reach("W U", "1", "WU", &[0], None)]
    fn the_colours_wanted_stay_open(
        #[case] lands: &str,
        #[case] spell: &str,
        #[case] held: &str,
        #[case] used: &[usize],
        #[case] tapped: Option<&[u64]>,
    ) {
        let lands = sources(lands);
        let used: Vec<bool> = (0..lands.len()).map(|at| used.contains(&at)).collect();
        let found = better(&cost(spell), &[cost(held)], &lands, &used);
        let found = found.map(|taps| {
            let mut ids: Vec<u64> = taps.iter().map(|tap| tap.object.0).collect();
            ids.sort_unstable();
            ids
        });
        assert_eq!(found.as_deref(), tapped);
    }
}
