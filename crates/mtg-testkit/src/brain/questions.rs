//! What a seat answers to the questions a play brings with it, beside targets, cards and modes: how an amount is shared
//! among targets, which optional costs are worth trying, in which order triggers, replacement effects and cards go, and
//! which permanent is copied or kept.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{
    CardsOptions, CostsChoice, CostsOptions, DivideOptions, ModeOptions, OrderChoice, OrderOptions,
    ReplacementChoice, ReplacementOptions, Target, TargetChoice, TargetOptions, TriggersChoice,
    TriggersOptions,
};
use mtg_engine::decision::Answer;
use mtg_engine::keywords::gift;
use mtg_engine::zones::Zone;

use super::aim;
use super::eval::permanent_value;
use super::knobs::{Rule, follows};
use super::needs::Needs;
use super::seen::Seen;
use super::targets::{rank_targets, worth};
use super::threat;

/// The most targets whose every set is looked at for a shared amount.
const SHARED: usize = 9;

/// Shares of an amount, one entry a target.
type Shares = Vec<(Target, u32)>;

/// The set of `foes` (a target, what kills it, what it is worth) that `total` kills and is worth most, at most `most` of
/// them, with exactly what kills each; the cheaper one on a tie.
fn kills(foes: &[(Target, u32, f64)], total: u32, most: usize) -> Shares {
    let foes = &foes[..foes.len().min(SHARED)];
    let mut best: (f64, u32, Shares) = (0.0, 0, Vec::new());
    for set in 1_usize..1 << foes.len() {
        let picked = foes
            .iter()
            .enumerate()
            .filter(|(at, _)| set & (1 << at) != 0)
            .map(|(_, foe)| foe);
        let spent: u32 = picked.clone().map(|(_, dies, _)| dies).sum();
        let gained: f64 = picked.clone().map(|(_, _, worth)| worth).sum();
        if spent > total || set.count_ones() as usize > most {
            continue;
        }
        let ahead = gained > best.0 + 1e-9 || ((gained - best.0).abs() <= 1e-9 && spent < best.1);
        if ahead {
            best = (
                gained,
                spent,
                picked.map(|(foe, dies, _)| (*foe, *dies)).collect(),
            );
        }
    }
    best.2
}

/// `shares` with all of `total` given out: what is left goes to `face` while another target may be taken, else to the
/// first target.
fn given_out(mut shares: Shares, total: u32, most: usize, face: Option<Target>) -> Shares {
    let spent: u32 = shares.iter().map(|(_, share)| share).sum();
    let left = total.saturating_sub(spent);
    if left == 0 {
        return shares;
    }
    match face {
        Some(face) if shares.len() < most => shares.push((face, left)),
        _ => {
            if let Some((_, share)) = shares.first_mut() {
                *share += left;
            }
        }
    }
    shares
}

/// `total` as even as it gets over the first `n` of `targets`, the first ones getting more.
fn evenly(targets: &[Target], n: usize, total: u32) -> Shares {
    let n = n
        .min(targets.len())
        .min(usize::try_from(total).unwrap_or(usize::MAX));
    let Some(count) = u32::try_from(n).ok().filter(|count| *count > 0) else {
        return Vec::new();
    };
    let more = total % count;
    targets
        .iter()
        .take(n)
        .zip(0..count)
        .map(|(target, at)| (*target, total / count + u32::from(at < more)))
        .collect()
}

/// The answers worth trying where several targets share an amount, the likeliest first: damage kills a player it can
/// reach, else the creatures worth most together with the rest at a player's face, or the one worth most, or goes at a
/// player whole; counters go on the best creature, on two and on as many as there are. Empty for any other question.
pub fn shared(seen: &Seen<'_>, options: &TargetOptions) -> Vec<Answer> {
    let Some(amount) = options.divide.as_deref() else {
        return Vec::new();
    };
    if !follows(Rule::Shares) || options.max < 2 || !options.apart.is_empty() {
        return Vec::new();
    }
    let (total, most) = (amount.total, options.max as usize);
    let ranked = rank_targets(seen, options);
    let mut found: Vec<Shares> = Vec::new();
    if amount.lethal.is_empty() {
        let own: Vec<Target> = ranked
            .iter()
            .copied()
            .filter(|target| aim::own(seen, *target))
            .collect();
        let side = if own.is_empty() { &ranked } else { &own };
        for n in [1, 2, most] {
            found.push(evenly(side, n.min(most), total));
        }
        // One each, the rest where it is worth most.
        let mut wide = evenly(side, most, u32::MAX);
        let width = u32::try_from(wide.len()).unwrap_or(u32::MAX);
        if width <= total {
            for (_, share) in &mut wide {
                *share = 1;
            }
            found.push(given_out(wide, total, 0, None));
        }
    } else {
        let foe = |target: &Target| !aim::own(seen, *target);
        let players: Vec<(Target, PlayerId)> = ranked
            .iter()
            .filter(|target| foe(target))
            .filter_map(|target| Some((*target, target.player()?)))
            .collect();
        let total_life = i32::try_from(total).unwrap_or(i32::MAX);
        let dying = players
            .iter()
            .filter(|(_, player)| seen.life(*player) <= total_life);
        found.extend(dying.map(|(target, _)| vec![(*target, total)]));
        let foes: Vec<(Target, u32, f64)> = ranked
            .iter()
            .filter(|target| foe(target) && target.player().is_none())
            .filter_map(|target| {
                let at = options.legal.iter().position(|legal| legal == target)?;
                let dies = (*amount.lethal.get(at)?)?;
                Some((*target, dies, worth(seen, *target).0))
            })
            .collect();
        let face = players.first().map(|(target, _)| *target);
        let killed = kills(&foes, total, most);
        if !killed.is_empty() {
            found.push(given_out(killed, total, most, face));
        }
        let one = kills(&foes, total, 1);
        if !one.is_empty() {
            found.push(given_out(one, total, most, face));
        }
        found.extend(face.map(|face| vec![(face, total)]));
        found.extend(
            ranked
                .iter()
                .find(|target| foe(target))
                .map(|first| vec![(*first, total)]),
        );
        if found.is_empty() {
            found.extend(ranked.first().map(|first| vec![(*first, total)]));
        }
    }
    let least = options.min as usize;
    found.retain(|shares| {
        let sum: u32 = shares.iter().map(|(_, share)| share).sum();
        !shares.is_empty() && shares.len() >= least && sum == total
    });
    let mut answers: Vec<Answer> = Vec::new();
    for shares in found {
        let answer = Answer::ChooseTargets(TargetChoice::Shares(shares));
        if !answers.contains(&answer) {
            answers.push(answer);
        }
    }
    // An effect that may leave its target alone, when nothing right is there.
    if options.min == 0
        && !answers.is_empty()
        && aim::of_options(seen, options).wants_own().is_none()
    {
        answers.push(Answer::ChooseTargets(TargetChoice::Targets(Vec::new())));
    }
    answers
}

/// An amount divided among targets already chosen: what kills each opposing creature, in the order they were named, one
/// for each of the rest, and what is left on the first.
pub fn divided(seen: &Seen<'_>, options: &DivideOptions) -> Vec<(Target, u32)> {
    if let Some(tokens) = &options.aimed {
        return aimed(seen, options, u32::try_from(tokens.power).unwrap_or(0));
    }
    let count = u32::try_from(options.among.len()).unwrap_or(u32::MAX);
    let mut shares: Shares = options.among.iter().map(|target| (*target, 1)).collect();
    let mut left = options.total.saturating_sub(count);
    for (target, share) in &mut shares {
        let body = target.object().and_then(|object| seen.body(object.id));
        let Some(body) = body.filter(|_| !aim::own(seen, *target)) else {
            continue;
        };
        let more = u32::try_from(body.toughness())
            .unwrap_or(0)
            .saturating_sub(*share);
        if more <= left {
            *share += more;
            left -= more;
        }
    }
    if let Some((_, share)) = shares.first_mut() {
        *share += left;
    }
    shares
}

/// How many of the tokens of `power` that enter attacking attack whom: as many as end each opponent through every creature
/// that may block, the one that takes the fewest first, and the rest at the greatest threat among those left.
fn aimed(seen: &Seen<'_>, options: &DivideOptions, power: u32) -> Vec<(Target, u32)> {
    let bodies = seen.bodies();
    let blockers = |player: PlayerId| {
        bodies
            .iter()
            .filter(|body| {
                body.controller == player
                    && !body.tapped
                    && !body.cant_block
                    && body.chars.is_creature()
            })
            .count()
    };
    let mut ends: Vec<(u32, usize)> = Vec::new();
    for (at, target) in options.among.iter().enumerate() {
        if let Target::Player(player) = target
            && power > 0
        {
            let life = u32::try_from(seen.life(*player)).unwrap_or(0);
            let through = u32::try_from(blockers(*player)).unwrap_or(u32::MAX);
            ends.push((life.div_ceil(power).saturating_add(through), at));
        }
    }
    ends.sort_unstable();
    let mut shares: Shares = options.among.iter().map(|target| (*target, 0)).collect();
    let mut left = options.total;
    for (need, at) in ends {
        if need <= left {
            shares[at].1 = need;
            left -= need;
        }
    }
    let threat = |target: &Target| match target {
        Target::Player(player) => threat::player_threat(seen, *player, &bodies),
        Target::Object(_) => 0.0,
    };
    let rest = (0..shares.len()).max_by(|a, b| {
        let of = |at: usize| (shares[at].1 == 0, threat(&shares[at].0));
        let ((free, worth), (other, than)) = (of(*a), of(*b));
        free.cmp(&other).then(worth.total_cmp(&than)).then(b.cmp(a))
    });
    if let Some(at) = rest {
        shares[at].1 += left;
    }
    shares
}

/// The sets of optional costs worth trying: the fewest that can be paid, each alone, all but the gifts together, and a
/// gift promised to the opponent it helps least.
pub fn cost_sets(seen: &Seen<'_>, options: &CostsOptions) -> Vec<Answer> {
    let (gifts, plain): (Vec<usize>, Vec<usize>) = options
        .optional
        .iter()
        .map(|cost| cost.index)
        .partition(|index| *index >= gift::SEAT_BASE);
    let mut sets = Vec::new();
    sets.extend(plain.iter().take(COSTS).map(|index| vec![*index]));
    let bodies = seen.bodies();
    let least = gifts.into_iter().min_by(|a, b| {
        let threat = |index: usize| {
            threat::player_threat(seen, PlayerId::from_index(index - gift::SEAT_BASE), &bodies)
        };
        threat(*a).total_cmp(&threat(*b))
    });
    sets.extend(least.map(|index| vec![index]));
    if plain.len() > 1 {
        sets.push(plain);
    }
    let answer = |set| Answer::ChooseCosts(CostsChoice::Costs(set));
    std::iter::once(Answer::ChooseCosts(options.least()))
        .chain(sets.into_iter().map(answer))
        .collect()
}

/// The most single costs tried.
const COSTS: usize = 4;

/// The optional costs a seat pays without a look: the one that takes most mana of those that take any, for mana is there
/// to be spent; none that takes something else, and no gift, as far as the cast goes without.
pub fn dearest_cost(options: &CostsOptions) -> Answer {
    let bare = options
        .totals
        .iter()
        .find(|total| total.costs.is_empty())
        .map_or(0, |total| total.mana.mana_value());
    // The totals name the costs that cannot be paid now as well.
    let payable =
        |index| index < gift::SEAT_BASE && options.optional.iter().any(|c| c.index == index);
    let dearest = options
        .totals
        .iter()
        .filter(|total| matches!(total.costs[..], [index] if payable(index)))
        .filter(|total| total.mana.mana_value() > bare)
        .max_by_key(|total| total.mana.mana_value());
    Answer::ChooseCosts(dearest.map_or_else(
        || options.least(),
        |total| CostsChoice::Costs(total.costs.clone()),
    ))
}

/// The modes among `options` that have a target on the right side or need none; every one when too few do.
pub fn fitting(seen: &Seen<'_>, options: &ModeOptions) -> Vec<usize> {
    let offered: Vec<usize> = options.modes.iter().map(|mode| mode.index).collect();
    let fit: Vec<usize> = offered
        .iter()
        .copied()
        .filter(|mode| !aim::mode_misaimed(seen, options.source, *mode))
        .collect();
    if fit.len() < options.min.max(1) as usize {
        offered
    } else {
        fit
    }
}

/// The orders of triggers worth trying: as they came, and the other way round when they are not all alike.
pub fn trigger_orders(options: &TriggersOptions) -> Vec<Answer> {
    let count = options.triggers.len();
    let order = |order: Vec<usize>| Answer::OrderTriggers(TriggersChoice(order));
    let mut orders = vec![order((0..count).collect())];
    let mut words = options.triggers.iter().map(|trigger| &trigger.text);
    let first = words.next();
    if words.any(|text| Some(text) != first) {
        orders.push(order((0..count).rev().collect()));
    }
    orders
}

/// The most replacement effects tried first.
const REPLACEMENTS: usize = 4;

/// Each replacement effect that may apply first.
pub fn replacements(options: &ReplacementOptions) -> Vec<Answer> {
    (0..options.candidates.len().min(REPLACEMENTS))
        .map(|at| Answer::ChooseReplacement(ReplacementChoice(at)))
        .collect()
}

/// Cards put on top of the seat's own library with the one it needs most first; any other order stays as it is.
pub fn ordered(seen: &Seen<'_>, options: &OrderOptions) -> Answer {
    let mut left = options.cards.clone();
    let own = Some(Zone::Library(seen.seat()));
    let top = options.text.contains("on top of") || options.text.contains("back in any order");
    if !top
        || !left
            .iter()
            .all(|id| seen.zone(*id) == own || seen.own_hand().contains(id))
    {
        return Answer::OrderCards(OrderChoice(left));
    }
    let mut needs = Needs::of(seen);
    let mut order: Vec<ObjectId> = Vec::new();
    while !left.is_empty() {
        let best = left
            .iter()
            .enumerate()
            .max_by(|a, b| {
                let worth = |id: ObjectId| needs.worth(seen, id);
                worth(*a.1).total_cmp(&worth(*b.1)).then(b.0.cmp(&a.0))
            })
            .map_or(0, |(at, _)| at);
        let id = left.remove(best);
        needs.take(seen, id, true);
        order.push(id);
    }
    Answer::OrderCards(OrderChoice(order))
}

/// The permanents whose worth is what the seat gains by choosing them, whoever has them: what a permanent enters as a
/// copy of, and which of two of one legend stays. `None` for any other question.
pub fn gained(seen: &Seen<'_>, options: &CardsOptions) -> Option<Vec<ObjectId>> {
    let copies = options.text.contains("for this to enter as a copy of");
    let keeps = options.text.starts_with("Legend rule:");
    if !follows(Rule::Gained) || !(copies || keeps) {
        return None;
    }
    let bodies = seen.bodies();
    // A second copy of the seat's own legend sends one of the two to the graveyard.
    let doubled = |id: ObjectId| {
        copies
            && seen.controller(id) == Some(seen.seat())
            && seen.card(id).is_some_and(|card| {
                card.supertypes
                    .contains(&mtg_core::card::Supertype::Legendary)
            })
    };
    let mut worths: Vec<(f64, ObjectId)> = options
        .from
        .iter()
        .filter(|id| !doubled(**id))
        .filter_map(|id| {
            let body = seen.body(*id)?;
            let worth = permanent_value(&body) + threat::engine_value(seen, &body, &bodies);
            Some((worth, *id))
        })
        .collect();
    worths.sort_by(|a, b| b.0.total_cmp(&a.0));
    let most = options.max as usize;
    let picked: Vec<ObjectId> = worths.into_iter().take(most).map(|(_, id)| id).collect();
    (picked.len() >= options.min as usize && !picked.is_empty()).then_some(picked)
}

/// The seat's own tapped permanents an effect untaps, what makes mana first; `None` for any other question and where
/// nothing of its own is tapped.
pub fn untapped(seen: &Seen<'_>, options: &CardsOptions) -> Option<Vec<ObjectId>> {
    let plays = follows(Rule::Untaps) || follows(Rule::Circles);
    if !plays || !super::needs::untaps(seen, options.source) {
        return None;
    }
    let own = |id: &ObjectId| {
        let body = seen.body(*id)?;
        (body.controller == seen.seat() && body.tapped).then_some((!body.makes_mana, *id))
    };
    let mut tapped: Vec<(bool, ObjectId)> = options.from.iter().filter_map(own).collect();
    tapped.sort();
    let most = options.max as usize;
    let picked: Vec<ObjectId> = tapped.into_iter().take(most).map(|(_, id)| id).collect();
    (picked.len() >= options.min as usize && !picked.is_empty()).then_some(picked)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    //! Goal: a shared amount is given out whole, kills the set worth most that it can pay for, and goes round evenly
    //! where it helps.

    use rstest::rstest;

    use super::*;

    fn player(at: usize) -> Target {
        Target::Player(PlayerId::from_index(at))
    }

    fn shares(list: &[(usize, u32)]) -> Shares {
        list.iter().map(|(at, n)| (player(*at), *n)).collect()
    }

    #[rstest]
    #[case::both_small_ones(&[(1, 3.0), (1, 3.0)], 2, 2, &[(0, 1), (1, 1)])]
    #[case::the_one_worth_more(&[(2, 9.0), (1, 1.0)], 2, 2, &[(0, 2)])]
    #[case::two_beat_one(&[(3, 5.0), (1, 3.0), (2, 4.0)], 3, 3, &[(1, 1), (2, 2)])]
    #[case::at_most_one(&[(1, 3.0), (1, 4.0)], 2, 1, &[(1, 1)])]
    #[case::the_cheaper_on_a_tie(&[(3, 4.0), (2, 4.0)], 3, 1, &[(1, 2)])]
    #[case::none_in_reach(&[(4, 9.0)], 3, 3, &[])]
    #[case::nobody(&[], 3, 3, &[])]
    fn damage_kills_the_set_worth_most(
        #[case] foes: &[(u32, f64)],
        #[case] total: u32,
        #[case] most: usize,
        #[case] expected: &[(usize, u32)],
    ) {
        let foes: Vec<(Target, u32, f64)> = foes
            .iter()
            .enumerate()
            .map(|(at, (dies, worth))| (player(at), *dies, *worth))
            .collect();
        assert_eq!(kills(&foes, total, most), shares(expected));
    }

    #[rstest]
    #[case::at_the_face(&[(0, 1)], 3, 2, Some(9), &[(0, 1), (9, 2)])]
    #[case::no_room_for_the_face(&[(0, 1), (1, 1)], 3, 2, Some(9), &[(0, 2), (1, 1)])]
    #[case::no_face(&[(0, 1), (1, 1)], 4, 3, None, &[(0, 3), (1, 1)])]
    #[case::nothing_left(&[(0, 1), (1, 2)], 3, 3, Some(9), &[(0, 1), (1, 2)])]
    fn what_is_left_is_given_out(
        #[case] held: &[(usize, u32)],
        #[case] total: u32,
        #[case] most: usize,
        #[case] face: Option<usize>,
        #[case] expected: &[(usize, u32)],
    ) {
        let out = given_out(shares(held), total, most, face.map(player));
        assert_eq!(out, shares(expected));
    }

    #[rstest]
    #[case::whole(3, 1, 4, &[4])]
    #[case::uneven(3, 2, 5, &[3, 2])]
    #[case::fewer_than_targets(4, 4, 2, &[1, 1])]
    #[case::nothing(3, 2, 0, &[])]
    fn counters_go_round_evenly(
        #[case] targets: usize,
        #[case] n: usize,
        #[case] total: u32,
        #[case] expected: &[u32],
    ) {
        let targets: Vec<Target> = (0..targets).map(player).collect();
        let given: Vec<u32> = evenly(&targets, n, total)
            .into_iter()
            .map(|s| s.1)
            .collect();
        assert_eq!(given, expected);
    }
}
