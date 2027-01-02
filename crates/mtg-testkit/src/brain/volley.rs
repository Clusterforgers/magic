//! Burn in hand counted together: what the seat's burn spells deal a player in one turn, the spells that kill one, and
//! the player each of them goes at.

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::refs::{Ref, Targetable};
use mtg_cards::value::Amount;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::choose::{Target, TargetOptions};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;

use super::aim;
use super::knobs::{Rule, follows};
use super::seen::Seen;
use super::sim::{Horizon, Search};
use super::threat;

/// A burn spell in the seat's hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bolt {
    /// The card.
    pub id: ObjectId,
    /// The damage it deals the player it is aimed at.
    pub damage: i32,
    /// Its mana value.
    pub cost: u32,
}

/// Whether a target of `what` may be an opposing player.
fn hits_players(what: &Targetable) -> bool {
    match what {
        Targetable::AnyTarget | Targetable::Player | Targetable::Opponent => true,
        Targetable::Either(kinds) => kinds.iter().any(hits_players),
        _ => false,
    }
}

/// The damage the spell `card` deals one player it is aimed at, when its rules name a number.
pub fn face_damage(card: &CardDefinition) -> Option<i32> {
    let spell = card.rules.iter().find_map(|rule| match rule.as_ref() {
        Ability::Spell {
            targets, effects, ..
        } => Some((targets, effects)),
        _ => None,
    });
    let (targets, effects) = spell?;
    let dealt = effects.iter().filter_map(|effect| match effect {
        Effect::DealDamage {
            to: Ref::Target(at),
            amount: Amount::Fixed(amount),
            ..
        } if targets
            .get(usize::from(*at))
            .is_some_and(|target| hits_players(&target.what)) =>
        {
            Some(*amount)
        }
        _ => None,
    });
    Some(dealt.max().unwrap_or(0)).filter(|damage| *damage > 0)
}

/// The burn spells among `castable` in the seat's hand, the most damage for its mana first.
pub fn bolts(seen: &Seen<'_>, castable: &[ObjectId]) -> Vec<Bolt> {
    let mut bolts: Vec<Bolt> = castable
        .iter()
        .filter_map(|id| {
            Some(Bolt {
                id: *id,
                damage: face_damage(seen.card(*id)?)?,
                cost: seen.mana_value(*id),
            })
        })
        .collect();
    bolts.sort_by(|a, b| {
        let rate = |bolt: &Bolt| f64::from(bolt.damage) / f64::from(bolt.cost.max(1));
        rate(b).total_cmp(&rate(a)).then(a.id.cmp(&b.id))
    });
    bolts
}

/// The fewest of `bolts` that `mana` pays for and that deal `life` together; none when they do not reach it.
pub fn enough(bolts: &[Bolt], mut mana: u32, life: i32) -> Option<Vec<Bolt>> {
    let (mut dealt, mut used) = (0, Vec::new());
    for bolt in bolts {
        if dealt >= life {
            break;
        }
        if bolt.cost <= mana {
            mana -= bolt.cost;
            dealt += bolt.damage;
            used.push(*bolt);
        }
    }
    (dealt >= life).then_some(used)
}

/// The opponent the seat's burn in `castable` kills this turn with the spells that do it, the likeliest winner of
/// several.
pub fn kill(seen: &Seen<'_>, castable: &[ObjectId]) -> Option<(PlayerId, Vec<Bolt>)> {
    reach(seen, &bolts(seen, castable), 0, 0)
}

/// The opponent that `dealt` damage and the seat's `bolts` kill with the mana it has beside `spent`, and the spells that
/// do it.
fn reach(seen: &Seen<'_>, bolts: &[Bolt], dealt: i32, spent: u32) -> Option<(PlayerId, Vec<Bolt>)> {
    if bolts.is_empty() && dealt == 0 {
        return None;
    }
    let bodies = seen.bodies();
    let pool = seen.state().player(seen.seat());
    let mana = threat::open_mana(seen, &bodies) + pool.map_or(0, |player| player.mana().total());
    let mana = mana.saturating_sub(spent);
    let mut reached: Vec<(f64, PlayerId, Vec<Bolt>)> = seen
        .opponents()
        .into_iter()
        .filter(|player| seen.is_alive(*player))
        .filter_map(|player| {
            let used = enough(bolts, mana, seen.life(player) - dealt)?;
            Some((threat::aim_worth(seen, player, &bodies), player, used))
        })
        .collect();
    reached.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    reached
        .into_iter()
        .next()
        .map(|(_, player, used)| (player, used))
}

/// The opponent the burn that chooses `options` goes at, because it and the other burn in hand kill them this turn
/// ([`Rule::Volley`]).
pub fn aimed(seen: &Seen<'_>, options: &TargetOptions) -> Option<Target> {
    if !follows(Rule::Volley) || options.min > 1 || seen.zone(options.source)? == Zone::Battlefield
    {
        return None;
    }
    let dealt = face_damage(seen.card(options.source)?)?;
    aim::burn(seen, options)?;
    let turn = seen.turn();
    let main = seen.is_active(seen.seat()) && matches!(turn.step(), Step::Main1 | Step::Main2);
    let castable: Vec<ObjectId> = seen
        .own_hand()
        .iter()
        .copied()
        .filter(|id| {
            let card = seen.card(*id);
            *id != options.source && card.is_some_and(|card| main || threat::traits(card).fast)
        })
        .collect();
    let bolts = bolts(seen, &castable);
    let (player, _) = reach(seen, &bolts, dealt, seen.mana_value(options.source))?;
    options
        .legal
        .iter()
        .copied()
        .find(|target| target.player() == Some(player))
}

/// The burn spell that begins to kill an opponent together with the others in hand, when a simulation of them all
/// leaves that opponent out of the game ([`Rule::Volley`]).
pub fn begun(
    search: &Search,
    engine: &Engine,
    seen: &Seen<'_>,
    castable: &[ObjectId],
) -> Option<PriorityAction> {
    if !follows(Rule::Volley) {
        return None;
    }
    let (player, used) = kill(seen, castable)?;
    let first = PriorityAction::CastSpell(used.first()?.id);
    let mut quick = Search::new(search.seat(), search.settings().quick(), 0x70_11E7);
    let mut table = Box::new(engine.clone());
    for bolt in &used {
        let Some(DecisionKind::Priority(options)) = table.decision().map(|asked| &asked.kind)
        else {
            return None;
        };
        if !options.castable.contains(&bolt.id) {
            return None;
        }
        let cast = Answer::Priority(PriorityAction::CastSpell(bolt.id));
        (_, table) = quick.played(&table, cast, Horizon::Settle)?;
        if !table.state().is_alive(player) {
            return Some(first);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    //! Goal: burn in hand counts together: the fewest spells the mana pays for that reach a life total, none when they
    //! fall short.
    use rstest::rstest;

    use super::*;

    /// Burn spells of (damage, cost).
    fn hand(spells: &[(i32, u32)]) -> Vec<Bolt> {
        let numbered = (1..).zip(spells);
        numbered
            .map(|(id, (damage, cost))| Bolt {
                id: ObjectId(id),
                damage: *damage,
                cost: *cost,
            })
            .collect()
    }

    #[rstest]
    #[case::two_for_five(&[(3, 1), (3, 1)], 2, 5, Some(2))]
    #[case::one_is_enough(&[(3, 1), (3, 1)], 2, 3, Some(1))]
    #[case::mana_for_one(&[(3, 1), (3, 1)], 1, 5, None)]
    #[case::short_of_it(&[(3, 1), (3, 1)], 9, 7, None)]
    #[case::past_one_too_dear(&[(3, 1), (5, 4), (2, 1)], 2, 5, Some(2))]
    #[case::nothing_held(&[], 9, 1, None)]
    fn burn_counts_together(
        #[case] spells: &[(i32, u32)],
        #[case] mana: u32,
        #[case] life: i32,
        #[case] used: Option<usize>,
    ) {
        let used_now = enough(&hand(spells), mana, life).map(|bolts| bolts.len());
        assert_eq!(used_now, used);
    }
}
