//! The detail of why a card or ability cannot be played now ([`Why`], `docs/engine.md`, Refusals): each part is read
//! off the check that decided the reason, so the detail never disagrees with it.

use std::collections::BTreeMap;

use mtg_cards::ability::Ability;
use mtg_cards::refs::Ref;
use mtg_cards::value::{Amount, CastWay, Cmp, Condition};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaSymbol, ManaType};

use crate::decision::{HostBy, ShortMana, Why};
use crate::mana::{ManaOption, ManaPool, usable};
use crate::object::{GameObject, ObjectRef};
use crate::spend::Spend;
use crate::state::GameState;
use crate::zones::Zone;

/// The target of `rules`, a spell or ability of `source`, that has no legal choice for `player`, in words; `None` when
/// every target can be chosen.
pub(crate) fn target(
    state: &GameState,
    player: PlayerId,
    source: ObjectId,
    rules: &Ability,
) -> Option<Why> {
    let spec = crate::choose::unmet_target(state, player, source, rules)?;
    let (needs, zone) = crate::wording::target_need(spec);
    Some(Why::Target { needs, zone })
}

/// The condition of an ability of `object` that does not hold: the counters it still asks for, else only that it has one.
pub(crate) fn condition(object: &GameObject, condition: &Condition) -> Why {
    if let Condition::Compare {
        left: Amount::Counters {
            on: Ref::This,
            counter,
        },
        op,
        right: Amount::Fixed(at_least),
    } = condition
        && let Some(permanent) = object.permanent()
        && let Some(least) = match op {
            Cmp::Ge => Some(*at_least),
            Cmp::Gt => at_least.checked_add(1),
            _ => None,
        }
        && let Ok(needs) = u32::try_from(least)
    {
        return Why::Counters {
            counter: counter.name().to_owned(),
            needs,
            has: permanent.counters_of(counter),
        };
    }
    Why::OwnCondition
}

/// The condition that keeps the way `way` of casting `card` closed, in words; `None` for a way that sets none.
pub(crate) fn way_condition(card: &GameObject, way: CastWay) -> Option<Why> {
    let needs = match way {
        CastWay::Spectacle => "an opponent lost life this turn".to_owned(),
        CastWay::Freerunning => {
            "an Assassin or commander you control dealt combat damage to a player this turn"
                .to_owned()
        }
        CastWay::Prowl => {
            "a creature of its kind you control dealt combat damage to a player this turn"
                .to_owned()
        }
        CastWay::Surge => "you or a teammate cast another spell this turn".to_owned(),
        CastWay::Sneak => "it's your declare blockers step".to_owned(),
        _ => crate::ability_reader::printed_rules(card.card()).find_map(|rule| match &**rule {
            Ability::FreeCast { condition, .. } if way == CastWay::Free => {
                match condition.as_ref()? {
                    Condition::Not(turn) if **turn == Condition::YourTurn => {
                        Some("it's not your turn".to_owned())
                    }
                    // The card says what the writer has no words for.
                    other => mtg_cards::compile::condition_text(other).or_else(|| {
                        let printed = card.card().printed.other_price_if();
                        printed.map(str::to_owned)
                    }),
                }
            }
            Ability::AltCast {
                way: own,
                condition,
                ..
            } if *own == way => mtg_cards::compile::condition_text(condition.as_ref()?),
            _ => None,
        })?,
    };
    Some(Why::Unmet { needs })
}

/// The rule found by [`crate::prohibit::forbidder`], named by the object that put it in force while every player can
/// see that object: a face-up permanent, a spell or ability on the stack, or an object in the command zone.
pub(crate) fn forbidden_by(state: &GameState, source: Option<ObjectRef>) -> Why {
    named_ban(state, source, None)
}

/// [`forbidden_by`] for the prohibition `ban`, with the number of spells it lets a player cast each turn when it limits
/// them (One Voice, Rule of Law).
pub(crate) fn forbidden_by_ban(state: &GameState, ban: &crate::prohibit::Banned) -> Why {
    named_ban(state, ban.source, ban.cast_limit())
}

/// The rule of `source`, named while every player can see it, and its limit.
fn named_ban(state: &GameState, source: Option<ObjectRef>, limit: Option<u32>) -> Why {
    let seen = source
        .and_then(|source| state.object(source.id))
        .filter(|object| {
            object.face_down().is_none()
                && matches!(
                    object.zone(),
                    Zone::Battlefield | Zone::Stack | Zone::Command(_)
                )
        });
    Why::ForbiddenBy {
        source: seen.map(GameObject::id),
        name: seen.map(|object| object.card().name.clone()),
        limit,
    }
}

/// The spell with split second on the stack, if one is there (CR 702.61a).
pub(crate) fn split_second(state: &GameState) -> Option<Why> {
    let spell = crate::keywords::split_second_spell(state)?;
    Some(Why::SplitSecond {
        spell,
        name: state
            .object(spell)
            .map_or_default(|object| object.card().name.clone()),
    })
}

/// `cost` against the mana at hand: the pool and one use of each source, and the kinds of mana the cost asks for by a
/// symbol of one kind that neither the pool nor any source makes, or makes too little of; `tax` is the commander tax
/// `cost` includes. Mana that `spend` may not use is not at hand.
pub(crate) fn mana(
    cost: ManaCost,
    pool: &ManaPool,
    sources: &[ManaOption],
    tax: u32,
    spend: &Spend,
) -> Why {
    let sources = &*usable(sources, spend, i32::MAX);
    let pool = &pool.usable_for(spend);
    let at_hand = at_hand(pool, sources, None);
    let mut asked: Vec<(ManaType, u32)> = Vec::new();
    for symbol in cost.symbols() {
        let kind = match symbol {
            ManaSymbol::Colored(color) => ManaType::from(*color),
            ManaSymbol::Colorless => ManaType::Colorless,
            _ => continue,
        };
        match asked.iter_mut().find(|(asked, _)| *asked == kind) {
            Some((_, times)) => *times += 1,
            None => asked.push((kind, 1)),
        }
    }
    let mut missing: Vec<ManaType> = Vec::new();
    let mut short: Vec<ShortMana> = Vec::new();
    for (kind, times) in asked {
        match self::at_hand(pool, sources, Some(kind)) {
            0 => missing.push(kind),
            made if made < times && made < at_hand => short.push(ShortMana {
                kind,
                at_hand: made,
            }),
            _ => {}
        }
    }
    Why::Mana {
        cost,
        at_hand,
        missing,
        short,
        tax,
    }
}

/// The most mana `pool` and one use of each of `sources` make, of the kind `kind` alone when it is given: all a tap adds,
/// what others add to it too, less the mana the use costs.
fn at_hand(pool: &ManaPool, sources: &[ManaOption], kind: Option<ManaType>) -> u32 {
    let mut best: BTreeMap<ObjectId, u32> = BTreeMap::new();
    for option in sources {
        let made = kind.map_or_else(
            || option.amount().saturating_sub(option.cost.mana_value()),
            |kind| option.amount_of(kind),
        );
        let most = best.entry(option.source.object).or_default();
        *most = (*most).max(made);
    }
    let floating = kind.map_or_else(|| pool.total(), |kind| pool.get(kind));
    floating.saturating_add(best.values().sum::<u32>())
}

/// The least X of a cost that cannot be paid at that X: `short` is its mana there against the pool and the sources when
/// the mana is what falls short, `None` when another part of the cost is.
pub(crate) fn least_x(
    least: u32,
    short: Option<(ManaCost, &ManaPool, &[ManaOption], &Spend)>,
) -> Why {
    let (cost, at_hand) = match short {
        Some((cost, pool, sources, spend)) => {
            let sources = usable(sources, spend, i32::MAX);
            let at_hand = self::at_hand(&pool.usable_for(spend), &sources, None);
            (Some(cost), Some(at_hand))
        }
        None => (None, None),
    };
    Why::LeastX {
        least,
        cost,
        at_hand,
    }
}

/// "Spend only mana of the chosen color" for an ability of `source`: the color it chose, `cost` as that color pays it
/// (`None` when no color is chosen or the cost asks for another), and the mana of that color at hand.
pub(crate) fn chosen_color(
    state: &GameState,
    source: ObjectId,
    cost: Option<ManaCost>,
    pool: &ManaPool,
    sources: &[ManaOption],
) -> Why {
    let color = match state
        .object(source)
        .and_then(GameObject::permanent)
        .and_then(crate::object::PermanentState::chosen)
    {
        Some(crate::object::Chosen::Color(color)) => Some(*color),
        _ => None,
    };
    Why::ChosenColor {
        color,
        cost: color.and(cost),
        at_hand: color.map_or(0, |color| {
            self::at_hand(pool, sources, Some(ManaType::from(color)))
        }),
    }
}

/// The host the spell `id` cast in `way` lacks, in the words of its target: an Aura's enchant ability, a bestowed creature
/// (CR 702.103b) or a mutating one (CR 702.140a); `None` when it has a host or needs none.
pub(crate) fn host(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    way: Option<CastWay>,
) -> Option<Why> {
    let words = |spec: mtg_cards::refs::TargetSpec| crate::wording::target_need(&spec).0;
    let (needs, by, met) = match way {
        Some(CastWay::Bestow) => (
            words(crate::attach::bestow_target()),
            HostBy::Bestow,
            crate::attach::bestow_announceable(state, player, id),
        ),
        // The mutate target in the words of its reminder text: the owner it names is the caster's.
        Some(CastWay::Mutate) => (
            "a non-Human creature you own on the battlefield".to_owned(),
            HostBy::Mutate,
            crate::merged::announceable(state, player, id),
        ),
        _ => (
            words(crate::attach::cast_target(state, id)?),
            HostBy::Enchant,
            crate::attach::announceable(state, player, id),
        ),
    };
    (!met).then_some(Why::Host { needs, by })
}

/// [`host`] for the first way of casting `id` that has no host, the mutate way left out for that among them.
pub(crate) fn host_of_any_way(state: &GameState, player: PlayerId, id: ObjectId) -> Option<Why> {
    let ways = crate::ways::of(state, player, id);
    let unhosted = crate::ways::hx29_unhosted_mutate(state, player, id, &ways);
    ways.iter()
        .chain(&unhosted)
        .find_map(|way| host(state, player, id, way.alternative))
}

/// The first target of `rules` that reads X, in words, for X from `least` to `most`, none of which leaves it a legal
/// choice; `None` when no target reads X.
pub(crate) fn x_target(rules: &Ability, least: u32, most: u32) -> Option<Why> {
    let modes = crate::choose::modal_of(rules);
    let spec = match &modes {
        Some(modal) => modal
            .modes
            .iter()
            .flat_map(|mode| mode.targets.iter())
            .find(|spec| crate::choose::reads_x(spec)),
        None => rules
            .targets()
            .iter()
            .find(|spec| crate::choose::reads_x(spec)),
    }?;
    let (needs, zone) = crate::wording::target_need(spec);
    Some(Why::XTarget {
        needs,
        zone,
        least,
        most,
    })
}
