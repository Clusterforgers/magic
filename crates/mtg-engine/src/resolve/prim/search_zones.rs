//! `Effect::Search` of several zones: "search your library, hand, and/or graveyard for a Rune card" (CR 701.23).

use mtg_cards::effect::Effect;
use mtg_cards::refs::ZoneKind;
use mtg_core::ids::{ObjectId, PlayerId};

use super::search::zone_of;
use crate::choose::{ChoiceOption, Questions, Stop, Target};
use crate::events::Event;
use crate::library::{CardsFound, Revealed};
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::rules::{cant_search, own_spells_cant_search, search_top};
use crate::state::GameState;
use crate::wording;
use crate::zones::Zone;

/// Every non-empty choice of the zones, the whole list first and then the smaller ones, each in the order the card
/// names its zones.
fn choices(zones: &[ZoneKind]) -> Vec<Vec<ZoneKind>> {
    let mut subsets: Vec<Vec<ZoneKind>> = (1u32..1 << zones.len())
        .map(|mask| {
            zones
                .iter()
                .enumerate()
                .filter(|(at, _)| mask >> at & 1 == 1)
                .map(|(_, zone)| *zone)
                .collect()
        })
        .collect();
    subsets.sort_by_key(|subset| std::cmp::Reverse(subset.len()));
    subsets
}

/// The words of a zone in a label.
fn label(zone: ZoneKind) -> &'static str {
    match zone {
        ZoneKind::Library => "library",
        ZoneKind::Hand => "hand",
        ZoneKind::Graveyard => "graveyard",
        ZoneKind::Exile => "exile",
        ZoneKind::Battlefield => "battlefield",
        ZoneKind::Stack => "stack",
        ZoneKind::Command => "command zone",
        ZoneKind::Outside => "outside the game",
    }
}

/// The label of a choice of zones: "Library, hand and graveyard".
fn labelled(subset: &[ZoneKind]) -> String {
    let names: Vec<&str> = subset.iter().map(|zone| label(*zone)).collect();
    let text = match names.as_slice() {
        [init @ .., last] if !init.is_empty() => format!("{} and {last}", init.join(", ")),
        _ => names.join(""),
    };
    let mut chars = text.chars();
    chars
        .next()
        .map_or_default(|first| first.to_uppercase().chain(chars).collect())
}

/// Whether a search of their own library could cost `player` something: they know where a card of it lies, which the
/// shuffle after the search hides, something triggers on the search or on the shuffle, or another player's rule takes
/// part in it (Opposition Agent, Aven Mindcensor).
fn library_costs(state: &GameState, player: PlayerId) -> bool {
    let library = Zone::Library(player);
    if (state.zone(library).iter()).any(|id| state.is_shown_to(player, *id))
        || state.search_controller(player).is_some()
        || !state.exile_found_by(player).is_empty()
        || search_top(state, player).is_some()
    {
        return true;
    }
    let searched = [
        Event::CardsFound(CardsFound {
            player,
            zone: library,
            cards: Vec::new(),
            goes_on: false,
        }),
        Event::LibraryShuffled {
            player,
            order: state.zone(library).to_vec(),
        },
    ];
    !crate::triggers::detect(state, &searched, state).is_empty()
}

/// Each player the effect names who is still in the game, in turn order, searches the zones it names (a library that
/// can't be searched is not among them), or chooses which of them where a search of their library could cost them
/// something ([`library_costs`]), searches those zones for the cards that match the filter and
/// chooses between `count.min` and `count.max` of them among all of those zones; a library or a hand does not have to
/// give up cards of a stated quality (CR 701.23b), so the fewest is then 0, and `count.min` in a search for any cards. Each zone searched is one `CardsFound` for the
/// searcher, also when it held nothing that matches, and the cards found are bound to the name. A player who has just
/// one zone to search is not asked which. Nothing matching is no question. The zones of the player `of` names are all
/// searched, with no choice among them ("your library and graveyard" names the searcher).
#[allow(clippy::too_many_lines)]
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::Search {
        who,
        of,
        zone,
        also,
        filter,
        count,
        reveal,
        distinct,
        differ: None,
        bind,
    } = effect
    else {
        return Err(ResolveError::Unsupported("Effect.Search.Differ"));
    };
    let state = cx.state();
    // Another player's zones ("search its controller's graveyard, hand, and library"): every zone named is searched, so
    // nobody chooses among them; nobody left to name is nothing to search.
    let owner = match of {
        None => None,
        Some(reference) => match cx
            .scope
            .players(reference)?
            .first()
            .copied()
            .filter(|player| state.is_alive(*player))
        {
            Some(player) => Some(player),
            None => return Ok(Run::events(Vec::new())),
        },
    };
    let most = match &count.max {
        None => usize::MAX,
        Some(amount) => usize::try_from(cx.scope.amount(amount)?.max(0)).unwrap_or(usize::MAX),
    };
    let required = usize::try_from(cx.scope.amount(&count.min)?.max(0)).unwrap_or(usize::MAX);
    let goes_on = super::search::goes_on(cx, effect);
    let mut asked = Questions::new(cx);
    let mut events = Vec::new();
    let mut found: Vec<Target> = Vec::new();
    for player in cx
        .scope
        .players(who)?
        .into_iter()
        .filter(|player| state.is_alive(*player))
    {
        let named: Vec<ZoneKind> = std::iter::once(*zone)
            .chain(also.iter().copied())
            .filter(|kind| {
                *kind != ZoneKind::Library
                    || !(cant_search(state, player)
                        || (player == cx.scope.controller
                            && owner.is_none_or(|owner| owner == player)
                            && own_spells_cant_search(state, player)))
            })
            // Nothing is outside a Commander game (no sideboard): searching there finds nothing, so it is no choice.
            .filter(|kind| *kind != ZoneKind::Outside)
            .collect();
        if named.is_empty() {
            continue;
        }
        let searched = if owner.is_some() {
            named
        } else {
            match zones_searched(&mut asked, state, player, &named) {
                Ok(searched) => searched,
                Err(stop) => return Stop::settle(Err(stop)),
            }
        };
        let mut places = Vec::new();
        let mut matches: Vec<ObjectId> = Vec::new();
        for kind in &searched {
            let place = zone_of(*kind, owner.unwrap_or(player))?;
            places.push(place);
            for id in super::search::r6013_searched(state, player, place) {
                if let Some(card) = state.object(*id)
                    && super::search::findable(cx, filter, card.reference())
                    && cx.scope.selects(filter, card.reference())?
                {
                    matches.push(*id);
                }
            }
        }
        // By id, which says nothing of where the cards lie in a library.
        matches.sort_unstable();
        let hidden = searched
            .iter()
            .any(|kind| matches!(kind, ZoneKind::Library | ZoneKind::Hand));
        // Only cards of a stated quality may stay hidden (CR 701.23b): "for five cards" finds five.
        let fewest = if hidden && !filter.is_empty() {
            0
        } else {
            required
        };
        let offered = if *distinct {
            crate::choose::names_among(state, &matches)
        } else {
            matches.len()
        };
        let take = most.min(offered);
        let cards = if take == 0 {
            Vec::new()
        } else if matches.len() <= fewest {
            matches
        } else {
            let mut text = wording::search_zones(&searched, filter, required, most);
            if owner.is_some() {
                // Every zone named is searched.
                text = text.replacen(" and/or ", " and ", 1);
            }
            let text = super::search::cle2_whose(owner.filter(|whose| *whose != player), text);
            match asked.cards_named(player, matches, (fewest, take.max(fewest)), text, *distinct) {
                Ok(cards) => cards,
                Err(stop) => return Stop::settle(Err(stop)),
            }
        };
        let cards = if *distinct {
            super::search::one_per_name(state, cards)
        } else {
            cards
        };
        found.extend(
            cards
                .iter()
                .filter_map(|id| state.object(*id))
                .map(|card| Target::Object(card.reference())),
        );
        for place in places {
            let here: Vec<ObjectId> = cards
                .iter()
                .copied()
                .filter(|id| state.object(*id).is_some_and(|card| card.zone() == place))
                .collect();
            events.push(Event::CardsFound(CardsFound {
                player,
                zone: place,
                cards: here,
                goes_on,
            }));
        }
        if *reveal && !cards.is_empty() {
            events.push(Event::Revealed(Revealed { player, cards }));
        }
    }
    asked.end()?;
    Ok(Run::Done {
        events,
        bound: vec![(bind.clone(), found)],
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}

/// The zones `player` searches among those they may: all of them, or the choice they are asked for where the library
/// could cost them something. A game stored with that choice made keeps it.
fn zones_searched(
    asked: &mut Questions<'_>,
    state: &GameState,
    player: PlayerId,
    named: &[ZoneKind],
) -> Result<Vec<ZoneKind>, Stop> {
    let may_cost = named.contains(&ZoneKind::Library) && library_costs(state, player);
    if named.len() < 2 || !(may_cost || asked.holds_option()) {
        return Ok(named.to_vec());
    }
    let subsets = choices(named);
    let options = subsets
        .iter()
        .map(|subset| ChoiceOption::Label(labelled(subset)))
        .collect();
    let text = format!("Which of {} do you search?", wording::search_places(named));
    let at = asked.w9b_option(player, options, text)?;
    subsets
        .into_iter()
        .nth(at)
        .ok_or_else(|| Stop::Fail(ResolveError::Invalid("no zones were chosen".into())))
}

#[cfg(test)]
mod tests {
    //! Goal: the choice of zones to search lists every non-empty set of the zones a card names, the whole set first and the single zones last, in the order the card names them, with a label that reads as the words of the choice.
    use ZoneKind::{Graveyard, Hand, Library};
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::one(vec![Library], vec![vec![Library]])]
    #[case::two(vec![Library, Hand], vec![vec![Library, Hand], vec![Library], vec![Hand]])]
    #[case::three(
        vec![Library, Hand, Graveyard],
        vec![
            vec![Library, Hand, Graveyard],
            vec![Library, Hand],
            vec![Library, Graveyard],
            vec![Hand, Graveyard],
            vec![Library],
            vec![Hand],
            vec![Graveyard],
        ]
    )]
    #[case::another_order(
        vec![Graveyard, Library],
        vec![vec![Graveyard, Library], vec![Graveyard], vec![Library]]
    )]
    fn every_set_of_the_zones_is_a_choice(
        #[case] zones: Vec<ZoneKind>,
        #[case] expected: Vec<Vec<ZoneKind>>,
    ) {
        assert_eq!(choices(&zones), expected);
    }

    #[rstest]
    #[case::one(vec![Hand], "Hand")]
    #[case::two(vec![Library, Graveyard], "Library and graveyard")]
    #[case::three(vec![Library, Hand, Graveyard], "Library, hand and graveyard")]
    fn a_choice_reads_as_words(#[case] zones: Vec<ZoneKind>, #[case] expected: &str) {
        assert_eq!(labelled(&zones), expected);
    }
}
