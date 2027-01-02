//! What an announcement shows and does not let be chosen (`BarredOption`, `BarredCost`; `docs/engine.md`, Announcing): why
//! a way, a face or a cost cannot be paid now, and the least mana more that would pay for it.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaSymbol};

use super::total::{self, Total};
use super::{Ctx, Needs, What, alternative, rules_of, source_of};
use crate::choose::{BarredOption, ChoiceOption, Choices};
use crate::decision::{Unplayable, Why};
use crate::faces;
use crate::mana::{ManaOption, ManaPool};
use crate::parts::Part;
use crate::price::Price;
use crate::state::GameState;
use crate::ways;

/// The most ways to leave mana out of a cost that [`least_more`] tries.
const MOST_CUTS: usize = 2048;

/// Why something cannot be chosen, with the least mana more that would pay for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Bar {
    pub(super) why: Why,
    pub(super) short: Option<ManaCost>,
}

impl From<Why> for Bar {
    fn from(why: Why) -> Self {
        Bar { why, short: None }
    }
}

/// Why the cost of `choices` cannot be paid: the first part the player lacks, else its mana.
pub(super) fn unpaid(ctx: &Ctx<'_>, choices: &Choices) -> Bar {
    let parts = Price::casting(ctx.needs.cost_parts(choices))
        .r301_at_keeping_x_picks(choices.x.unwrap_or(0))
        .parts;
    if let Some(why) = missing_part(ctx.state, ctx.player, ctx.source, &parts) {
        return why.into();
    }
    let Some(total) = total::of(ctx, choices) else {
        return Why::OtherCost.into();
    };
    match why_mana(ctx, &total) {
        Some(why) => Bar {
            why,
            short: total.mana.as_ref().and_then(|cost| {
                least_more(cost, |rest| {
                    let less = Total {
                        mana: Some(rest.clone()),
                        ..total.clone()
                    };
                    total::affordable(ctx, &less)
                })
            }),
        },
        None => Why::OtherCost.into(),
    }
}

/// The first of `parts` that `player` cannot give for `source` beside the ones before it.
pub(super) fn missing_part(
    state: &GameState,
    player: PlayerId,
    source: ObjectId,
    parts: &[Part],
) -> Option<Why> {
    (1..=parts.len())
        .find(|count| {
            Price::casting(parts[..*count].to_vec())
                .claimed(state, player, source)
                .is_none()
        })
        .map(|count| Why::Part {
            needs: parts[count - 1].text(),
        })
}

/// The mana of `total` against the mana at hand.
pub(super) fn why_mana(ctx: &Ctx<'_>, total: &Total) -> Option<Why> {
    let cost = total.mana.clone()?;
    let pool = ctx.state.player(ctx.player)?.mana();
    // The commander tax is in the total unless it is paid in life (CR 903.8).
    let tax = match ctx.what {
        What::Spell(spell)
            if crate::r5500_tax_life::r5500_tax_life(ctx.state, *spell).is_none() =>
        {
            crate::commanders::tax_for(ctx.state, *spell)
        }
        _ => 0,
    };
    Some(crate::why::mana(
        cost,
        pool,
        &total.sources,
        tax,
        &total.spend,
    ))
}

/// The least part of `cost` whose mana, given on top, leaves a rest that `pays`: the fewest symbols, generic mana before
/// mana of a kind. `None` when the cost has too many symbols to try or nothing left out pays the rest.
pub(super) fn least_more(cost: &ManaCost, pays: impl Fn(&ManaCost) -> bool) -> Option<ManaCost> {
    let mut kinds: Vec<(ManaSymbol, u32)> = Vec::new();
    for symbol in cost.symbols() {
        let (kind, count) = match symbol {
            ManaSymbol::Generic(count) => (ManaSymbol::Generic(1), *count),
            other => (*other, 1),
        };
        match kinds.iter_mut().find(|(known, _)| *known == kind) {
            Some((_, held)) => *held += count,
            None => kinds.push((kind, count)),
        }
    }
    let mut cuts: Vec<Vec<u32>> = vec![Vec::new()];
    for (_, count) in &kinds {
        cuts = cuts
            .into_iter()
            .flat_map(|cut| {
                (0..=*count).map(move |taken| {
                    let mut cut = cut.clone();
                    cut.push(taken);
                    cut
                })
            })
            .take(MOST_CUTS + 1)
            .collect();
        if cuts.len() > MOST_CUTS {
            return None;
        }
    }
    let symbols = |counts: &mut dyn Iterator<Item = u32>| {
        ManaCost::from_symbols(kinds.iter().zip(counts).flat_map(|((kind, _), count)| {
            if matches!(kind, ManaSymbol::Generic(_)) {
                vec![ManaSymbol::Generic(count); usize::from(count > 0)]
            } else {
                vec![*kind; usize::try_from(count).unwrap_or(0)]
            }
        }))
    };
    let of_a_kind = |cut: &[u32]| -> u32 {
        kinds
            .iter()
            .zip(cut)
            .filter(|((kind, _), _)| !matches!(kind, ManaSymbol::Generic(_)))
            .map(|(_, taken)| *taken)
            .sum()
    };
    cuts.sort_by_key(|cut| (cut.iter().sum::<u32>(), of_a_kind(cut)));
    cuts.into_iter()
        .skip(1)
        .find(|cut| {
            pays(&symbols(
                &mut kinds
                    .iter()
                    .zip(cut)
                    .map(|((_, count), taken)| count - taken),
            ))
        })
        .map(|cut| symbols(&mut cut.into_iter()))
}

/// Runs `read` on the announcement of a cast of `card` that has not begun, with its face as it stands in `state`.
fn as_announced<T>(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    read: impl FnOnce(&Ctx<'_>) -> T,
) -> T {
    let what = What::Spell(card);
    let held = rules_of(state, &what, &[], None, 0);
    let needs = Needs::of(state, player, &what, held.as_deref(), None);
    read(&Ctx {
        state,
        player,
        what: &what,
        source: source_of(&what),
        ability: held.as_deref(),
        triggered: None,
        granted: None,
        aside: None,
        needs: &needs,
    })
}

/// The faces of `card` that are cast and cannot be now, each with its place among them all and those in `usable`, the
/// faces that can.
pub(super) fn faces_barred(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    usable: &[Option<u8>],
    at_hand: (&ManaPool, &[ManaOption], i32),
) -> Vec<BarredOption> {
    let lands = faces::land_faces(state, card);
    faces::candidates(state, card)
        .into_iter()
        .filter(|face| !lands.contains(face))
        .filter(|face| {
            usable.contains(face)
                || !ways::of(&state.with_face(card, *face), player, card).is_empty()
        })
        .enumerate()
        .filter(|(_, face)| !usable.contains(face))
        .map(|(at, face)| {
            let view = state.with_face(card, face);
            let (pool, sources, life) = at_hand;
            let reason = ways::hindrance_as_is(&view, player, card, pool, sources, life)
                .unwrap_or(Unplayable::Restricted);
            let why = ways::why_as_is(&view, player, card, reason, at_hand, false)
                .unwrap_or(Why::OwnCondition);
            let bar = as_announced(&view, player, card, |ctx| match reason {
                Unplayable::Mana => alternative::nearest_mana(ctx),
                Unplayable::Cost => alternative::nearest_part(ctx),
                _ => None,
            })
            .unwrap_or_else(|| why.into());
            BarredOption {
                at,
                option: face_label(state, card, face),
                why: bar.why,
                short: bar.short,
            }
        })
        .collect()
}

/// A face as the question of the face names it: its name and its cost.
pub(crate) fn face_label(state: &GameState, card: ObjectId, face: Option<u8>) -> ChoiceOption {
    let (name, cost) = faces::describe(state, card, face);
    ChoiceOption::Label(match cost {
        Some(cost) => format!("{name} {cost}"),
        None => name,
    })
}

/// Every option of a card that cannot be cast now, when it has two or more: its faces, else the ways to cast it, each
/// with why it cannot be used.
pub(crate) fn options_of_unplayable(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    at_hand: (&ManaPool, &[ManaOption], i32),
) -> Vec<BarredOption> {
    let options = if faces::is_multi_face(state, card) {
        faces_barred(state, player, card, &[], at_hand)
    } else if ways::has_several(state, player, card) {
        as_announced(state, player, card, |ctx| {
            alternative::barred(ctx, &Choices::default(), &[])
        })
    } else {
        Vec::new()
    };
    if options.len() > 1 {
        options
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the mana a cost is short of is the least that pays for the rest, counted in generic mana as far as that is no more mana, and is none when nothing pays the rest.
    use mtg_core::color::Color;
    use mtg_core::mana::ManaType;
    use rstest::rstest;

    use super::*;

    /// Whether `pool`, mana by its letters, pays `cost`.
    fn pays(pool: &str, cost: &ManaCost) -> bool {
        let mut held = ManaPool::default();
        for letter in pool.chars() {
            held.add(match letter {
                'U' => ManaType::from(Color::Blue),
                'R' => ManaType::from(Color::Red),
                _ => ManaType::Colorless,
            });
        }
        crate::mana::can_afford(cost, &held, &[], 0, &crate::spend::Spend::default())
    }

    #[rstest]
    #[case::generic_alone("{4}", "CC", "{2}")]
    #[case::only_generic_is_missing("{2}{U}", "U", "{2}")]
    #[case::the_color_is_missing("{2}{U}", "RRR", "{U}")]
    #[case::the_color_and_some_generic("{2}{U}", "R", "{1}{U}")]
    #[case::any_mana_rather_than_a_color("{2}{U}{U}", "UU", "{2}")]
    #[case::two_colors("{U}{R}", "CC", "{U}{R}")]
    #[case::either_of_a_hybrid("{U/R}{U/R}", "U", "{U/R}")]
    #[case::nothing_at_hand("{1}{R}", "", "{1}{R}")]
    fn the_least_mana_more(#[case] cost: &str, #[case] pool: &str, #[case] short: &str) {
        let cost = ManaCost::parse(cost).unwrap();
        let more = least_more(&cost, |rest| pays(pool, rest));
        assert_eq!(more, Some(ManaCost::parse(short).unwrap()));
    }

    #[rstest]
    fn nothing_is_named_when_no_mana_helps() {
        let cost = ManaCost::parse("{3}{U}").unwrap();
        assert_eq!(least_more(&cost, |_| false), None);
    }
}
