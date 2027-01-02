//! `Effect::Search`: players search a zone for cards that match and find some of them (CR 701.23).

use mtg_cards::effect::Effect;
use mtg_cards::modify::{Duration, SpendAs};
use mtg_cards::refs::{Pred, Ref, Selector, TargetSet, ZoneKind};
use mtg_core::ids::{EffectId, ObjectId, PlayerId};

use super::wrong_effect;
use crate::choose::{Picked, Selection, Target, pick_selections_within};
use crate::events::{Event, ZoneCause};
use crate::library::{CardsFound, Revealed};
use crate::object::ObjectRef;
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::rules::{Rule, RuleEffect, cant_search, own_spells_cant_search, search_top};
use crate::wording;
use crate::zones::Zone;

/// The zone of `kind` that `player` searches: their own library, hand or graveyard, or exile, which is shared.
pub(super) fn zone_of(kind: ZoneKind, player: PlayerId) -> Result<Zone, ResolveError> {
    match kind {
        ZoneKind::Library => Ok(Zone::Library(player)),
        ZoneKind::Hand => Ok(Zone::Hand(player)),
        ZoneKind::Graveyard => Ok(Zone::Graveyard(player)),
        ZoneKind::Exile => Ok(Zone::Exile),
        ZoneKind::Battlefield | ZoneKind::Stack | ZoneKind::Command | ZoneKind::Outside => {
            Err(ResolveError::Invalid(format!(
                "a search of {kind:?} is not a search the rules know"
            )))
        }
    }
}

/// Nothing is outside a Commander game (no sideboard), so the search finds nothing and asks nothing.
pub(super) fn nothing_outside(bind: &str) -> Run {
    Run::Done {
        events: Vec::new(),
        bound: vec![(bind.to_owned(), Vec::new())],
        snapshots: Vec::new(),
        next: Next::Sibling,
    }
}

/// The first card of each name, in the order chosen: "with different names" keeps one of a kind (CR 201.3).
pub(super) fn one_per_name(state: &crate::state::GameState, cards: Vec<ObjectId>) -> Vec<ObjectId> {
    let mut seen: Vec<&str> = Vec::new();
    let mut kept = Vec::new();
    for id in cards {
        let Some(name) = state.object(id).map(|card| card.card().name.as_str()) else {
            continue;
        };
        if !seen.contains(&name) {
            seen.push(name);
            kept.push(id);
        }
    }
    kept
}

/// Whether a search with `filter` may find `card`: one the same resolution has found is not found again (CR 701.23a), but
/// for a filter that picks among cards the effect names ("put one of them into your hand").
pub(super) fn findable(cx: &Cx<'_>, filter: &Selector, card: ObjectRef) -> bool {
    let names_cards = |pred: &Pred| matches!(pred, Pred::Is(Ref::Bound(_)));
    !cx.resolving.found.contains(&card) || filter.0.iter().any(names_cards)
}

/// Each player the effect names who is still in the game, in turn order, searches their zone for the cards that match
/// the filter and chooses between `count.min` and `count.max` of them; the cards chosen of all the players are bound to
/// the name. The searcher alone is asked and sees the matches, so nobody else learns what the zone holds. A hidden zone
/// does not have to give up cards of a stated quality (CR 701.23b), so in a library or a hand the fewest is 0 and a player
/// may find none even when cards match; a public zone, or a search for any cards, gives up as many as `count.min` asks. Nothing matching is no question.
/// Everyone chooses before anything is logged. Each search is one `CardsFound`, private to the searcher whether
/// or not a card was found, and the cards are revealed to every seat in one `Revealed` after it when the effect says so.
/// A player who can't search libraries does not search one.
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
        differ,
        bind,
    } = effect
    else {
        return Err(wrong_effect("Search"));
    };
    if !also.is_empty() {
        return super::search_zones::run(cx, effect);
    }
    let state = cx.state();
    let most = match &count.max {
        None => usize::MAX,
        Some(amount) => usize::try_from(cx.scope.amount(amount)?.max(0)).unwrap_or(usize::MAX),
    };
    let required = usize::try_from(cx.scope.amount(&count.min)?.max(0)).unwrap_or(usize::MAX);
    // Only cards of a stated quality may stay hidden (CR 701.23b): "search your library for three cards" finds three.
    let fewest = if matches!(zone, ZoneKind::Library | ZoneKind::Hand) && !filter.is_empty() {
        0
    } else {
        required
    };
    // Another player's zone: the one player `of` names; nobody left to name is nothing to search.
    let owner = match of {
        None => None,
        Some(reference) => {
            let owners = cx.scope.players(reference)?;
            match owners
                .first()
                .copied()
                .filter(|player| state.is_alive(*player))
            {
                Some(player) => Some(player),
                None => return Ok(Run::events(Vec::new())),
            }
        }
    };
    let whole = differ.as_ref() == Some(&TargetSet::AllOrNone);
    let text = if whole {
        wording::search_exactly(*zone, filter, most)
    } else {
        wording::search(*zone, filter, required, most)
    };
    let text = cle2_whose(owner, text);
    // Before anything is found, a searcher of their own library may cast the cards that allow it (Panglacial Wurm).
    if *zone == ZoneKind::Library {
        let own: Vec<PlayerId> = cx
            .scope
            .players(who)?
            .into_iter()
            .filter(|player| state.is_alive(*player) && owner.is_none_or(|owner| owner == *player))
            .filter(|player| !cant_search(state, *player))
            .collect();
        if let Some(run) = super::r7011_search_cast::r7011_cast_pass(cx, &own)? {
            return Ok(run);
        }
    }
    let mut searches: Vec<(PlayerId, Zone)> = Vec::new();
    let mut selections = Vec::new();
    let mut totals = Vec::new();
    for player in cx
        .scope
        .players(who)?
        .into_iter()
        .filter(|player| state.is_alive(*player))
    {
        // A player who can't search libraries does not search: no question and no event.
        if *zone == ZoneKind::Library && cant_search(state, player) {
            continue;
        }
        // Their own spell or ability can't make them search their own library (Ashiok, Dream Render).
        if *zone == ZoneKind::Library
            && player == cx.scope.controller
            && owner.is_none_or(|owner| owner == player)
            && own_spells_cant_search(state, player)
        {
            continue;
        }
        let place = zone_of(*zone, owner.unwrap_or(player))?;
        let mut matches: Vec<ObjectId> = Vec::new();
        for id in r6013_searched(state, player, place) {
            if let Some(card) = state.object(*id)
                && findable(cx, filter, card.reference())
                && cx.scope.selects(filter, card.reference())?
            {
                matches.push(*id);
            }
        }
        // By id, which says nothing of where the cards lie in the library.
        matches.sort_unstable();
        searches.push((player, place));
        // "Exactly two cards" finds two or none, never one.
        let found = if whole { 0 } else { fewest.min(matches.len()) };
        totals.push(match differ {
            Some(rule) if whole => cx.scope.least_or_none(rule, &matches, most)?,
            _ => cx.scope.r6003_total(filter, &matches)?,
        });
        let cards: Vec<_> = matches
            .iter()
            .filter_map(|id| Some(state.object(*id)?.reference()))
            .collect();
        let apart = if whole {
            distinct.then_some(&TargetSet::DifferentNames)
        } else {
            differ.as_ref()
        };
        let groups = apart.map_or_default(|rule| super::choose::groups(cx, rule, &matches, &cards));
        selections.push(Selection {
            one_per_name: *distinct,
            player,
            from: matches,
            min: found,
            max: most.max(found),
            text: text.clone(),
            groups,
            kinds: Vec::new(),
        });
    }
    let taken = match pick_selections_within(cx, &selections, &totals)? {
        Picked::Ask(decision) => return Ok(Run::Ask(decision)),
        Picked::Done(taken) => taken,
    };
    let goes_on = goes_on(cx, effect);
    let mut events = Vec::new();
    let mut found: Vec<Target> = Vec::new();
    for ((player, place), (_, cards)) in searches.into_iter().zip(taken) {
        let cards = if *distinct {
            one_per_name(state, cards)
        } else {
            cards
        };
        found.extend(
            cards
                .iter()
                .filter_map(|id| state.object(*id))
                .map(|card| Target::Object(card.reference())),
        );
        events.push(Event::CardsFound(CardsFound {
            player,
            zone: place,
            cards: cards.clone(),
            goes_on,
        }));
        if *reveal && !cards.is_empty() {
            events.push(Event::Revealed(Revealed {
                player,
                cards: cards.clone(),
            }));
        }
        if place == Zone::Library(player) {
            let made = events
                .iter()
                .filter(|event| matches!(event, Event::RuleCreated { .. }))
                .count();
            events.extend(exiled_as_found(state, player, &cards, made));
        }
    }
    Ok(Run::Done {
        events,
        bound: vec![(bind.clone(), found)],
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}

/// Whether the search goes on from one just before it in the same list, by the same player in the same library and with
/// no shuffle between: "search your library for a Forest card and a Plains card" searches once (CR 701.23a).
pub(super) fn goes_on(cx: &Cx<'_>, effect: &Effect) -> bool {
    let Effect::Search { who, of, zone, .. } = effect else {
        return false;
    };
    let Some((last, holder)) = cx.resolving.position().split_last() else {
        return false;
    };
    let Some(object) = cx.state().object(cx.resolving.object) else {
        return false;
    };
    let Some(rules) = crate::resolve::rules_of(cx.state(), object) else {
        return false;
    };
    for at in (0..*last).rev() {
        let before = [holder, &[at]].concat();
        match crate::resolve::tree::effect_at(rules.effects(), &object.choices().modes, &before) {
            Some(Effect::Shuffle { .. }) | None => return false,
            Some(Effect::Search {
                who: first,
                of: whose,
                zone: place,
                ..
            }) if first == who && whose == of && place == zone => return true,
            Some(_) => {}
        }
    }
    false
}

/// The question of a search, about "that player's library" when the zones are another player's.
pub(super) fn cle2_whose(owner: Option<PlayerId>, text: String) -> String {
    match owner {
        Some(_) => text.replacen("Search your ", "Search that player's ", 1),
        None => text,
    }
}

/// The cards of `place` that `player` searches: a library only from its top when a rule limits the search (Aven
/// Mindcensor, CR 614.1a), every card of any other zone.
pub(super) fn r6013_searched(
    state: &crate::state::GameState,
    player: PlayerId,
    place: Zone,
) -> &[ObjectId] {
    let cards = state.zone(place);
    match (place, search_top(state, player)) {
        (Zone::Library(_), Some(top)) => {
            let top = usize::try_from(top).unwrap_or(usize::MAX);
            &cards[cards.len().saturating_sub(top)..]
        }
        _ => cards,
    }
}

/// What a rule that exiles the cards a player finds in their library (Opposition Agent) makes of a search that found
/// `cards`: each card is exiled, and the rule's controller may play them while they stay there, spending mana as though
/// it were mana of any color. Of several such rules one takes the cards: the searcher would choose which (CR 616.1), and
/// the player who controls them during the search chooses for them, so it is that player's own. The cards the search binds
/// are the ones it found, which have left; `made` counts the rules already created in this batch.
fn exiled_as_found(
    state: &crate::state::GameState,
    player: PlayerId,
    cards: &[ObjectId],
    made: usize,
) -> Vec<Event> {
    let rules = state.exile_found_by(player);
    let chooser = state.search_controller(player);
    let rule = rules
        .iter()
        .find(|(by, _)| Some(*by) == chooser)
        .or_else(|| rules.last());
    let Some((by, source)) = rule.copied().filter(|_| !cards.is_empty()) else {
        return Vec::new();
    };
    let mut events: Vec<Event> = cards
        .iter()
        .map(|card| Event::ZoneChanged {
            object: *card,
            from: Zone::Library(player),
            to: Zone::Exile,
            cause: ZoneCause::Exiled,
        })
        .collect();
    let exiled: Vec<ObjectRef> = cards
        .iter()
        .filter_map(|id| state.object(*id))
        .map(|card| ObjectRef {
            id: card.id(),
            counter: card.counter() + 1,
        })
        .collect();
    events.push(Event::RuleCreated {
        effect: Box::new(RuleEffect {
            id: EffectId(state.next_effect + made as u64),
            rule: Rule::MayCast {
                who: vec![by],
                what: Selector(Vec::new()),
                from: Some(ZoneKind::Exile),
                free: false,
                flash: false,
                only: Some(exiled.clone()),
                play: true,
                once: false,
                any_turn: false,
                additional: None,
                rather: None,
                spend_as: SpendAs::AnyColor,
                when: None,
                any_cast: false,
                riders: Vec::new(),
                limit: None,
            },
            duration: Duration::Forever,
            source,
            controller: by,
            turn: crate::effects::began_turn(state, &Duration::Forever, by),
        }),
    });
    events
}

#[cfg(test)]
mod tests {
    //! Goal: a search asks the searcher alone for the cards of the zone that match the filter, as many as the effect allows and, in a library or a hand, none at all; it logs one private `CardsFound` for each search whether or not a card was found, reveals the cards to every seat only when the effect says so, binds exactly the cards found, asks nothing when no card matches or the zone is empty, takes the cards a public zone must give up without asking, follows the players the effect names in turn order, and refuses an answer it did not ask for and a zone that is no zone to search.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_core::card::{CardType, Supertype};
    use rstest::rstest;

    use super::*;
    use crate::choose::Choice;
    use crate::decision::{Decision, DecisionKind};
    use crate::fixtures::{creature, setup};
    use crate::resolve::{Resolving, Scope};
    use crate::state::GameState;

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    fn basic(subtype: &str) -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new(subtype)
                .with_type(CardType::Land)
                .with_supertype(Supertype::Basic)
                .with_subtype(subtype),
        )
    }

    fn dual(name: &str, subtypes: [&str; 2]) -> Arc<CardDefinition> {
        let [first, second] = subtypes;
        Arc::new(
            CardDefinition::new(name)
                .with_type(CardType::Land)
                .with_subtype(first)
                .with_subtype(second),
        )
    }

    /// Seat 0's library holds a Forest, an Island, a Forest, a Wolf and a dual land; seat 1's holds a Plains and a Wolf.
    /// The Source is on the battlefield of seat 0 and two Forests and an Elf are in its graveyard.
    fn game() -> GameState {
        let mut game = setup(
            vec![vec![], vec![]],
            vec![vec![creature("Source", 1, 1)], vec![]],
        );
        game.players[0].library = vec![
            basic("Forest"),
            basic("Island"),
            basic("Forest"),
            creature("Wolf", 2, 2),
            dual("Stomping Ground", ["Mountain", "Forest"]),
        ];
        game.players[1].library = vec![basic("Plains"), creature("Wolf", 2, 2)];
        game.players[0].graveyard = vec![basic("Forest"), basic("Forest"), creature("Elf", 1, 1)];
        match GameState::from_setup(&game) {
            Ok(state) => state,
            Err(error) => panic!("the setup is valid: {error}"),
        }
    }

    fn search(json: &str) -> Effect {
        serde_json::from_str(json).unwrap()
    }

    fn run_with(
        game: &GameState,
        journal: Vec<(PlayerId, Choice)>,
        effect: &Effect,
    ) -> Result<Run, ResolveError> {
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let resolving = Resolving {
            journal,
            ..Resolving::begin(source.id())
        };
        let cx = Cx {
            scope: Scope::announcing(game, ME, source.reference()),
            resolving: &resolving,
        };
        run(&cx, effect)
    }

    fn name(game: &GameState, id: ObjectId) -> String {
        game.object(id).unwrap().card().name.clone()
    }

    fn asked(run: Run) -> Decision {
        let Run::Ask(decision) = run else {
            panic!("the search asks");
        };
        decision
    }

    fn done(run: Run) -> (Vec<Event>, Vec<Target>) {
        let Run::Done {
            events,
            mut bound,
            snapshots,
            next,
        } = run
        else {
            panic!("the search is done");
        };
        assert!(snapshots.is_empty() && next == Next::Sibling && bound.len() == 1);
        (events, bound.remove(0).1)
    }

    fn options_of(decision: &Decision) -> &crate::choose::CardsOptions {
        let DecisionKind::ChooseCards(options) = &decision.kind else {
            panic!("the cards are chosen");
        };
        options
    }

    const BASIC_LAND: &str = r#"[{"Supertype":"Basic"},{"Type":"Land"}]"#;

    #[rstest]
    #[case::one_agent(&[1], 1)]
    #[case::the_newest_has_the_search(&[1, 2], 2)]
    #[case::two_of_one_player(&[1, 1], 1)]
    fn one_rule_that_exiles_what_is_found_takes_the_cards(
        #[case] agents: &[usize],
        #[case] plays: u64,
    ) {
        let agent = |at: usize| {
            let rules = r#"{"Rule":{"rule":{"ControlSearches":"Opponents"}}}
                {"Rule":{"rule":{"ExileFound":"Opponents"}}}"#;
            let card = CardDefinition::new(format!("Agent {at}")).with_type(CardType::Creature);
            Arc::new(rules.lines().fold(card, |card, rule| {
                card.with_rules(serde_json::from_str(rule).unwrap())
            }))
        };
        let mut boards = vec![vec![], vec![], vec![]];
        for (at, seat) in agents.iter().enumerate() {
            boards[*seat].push(agent(at));
        }
        let game = crate::fixtures::state(vec![vec![]; 3], boards);
        let found = game.zone(Zone::Library(PlayerId(0)))[..1].to_vec();
        let events = exiled_as_found(&game, PlayerId(0), &found, 0);
        let players: Vec<PlayerId> = events
            .iter()
            .filter_map(|event| match event {
                Event::RuleCreated { effect } => Some(effect.controller),
                _ => None,
            })
            .collect();
        assert_eq!(players, [PlayerId(plays)]);
    }

    #[rstest]
    #[case::a_basic_land(BASIC_LAND, "", &["Forest", "Island", "Forest"], 1, "Search your library for a basic land card.")]
    #[case::up_to_two(BASIC_LAND, r#","count":{"min":0,"max":2}"#, &["Forest", "Island", "Forest"], 2, "Search your library for up to 2 basic land cards.")]
    #[case::any_number(BASIC_LAND, r#","count":{"min":0,"max":null}"#, &["Forest", "Island", "Forest"], 3, "Search your library for any number of basic land cards.")]
    #[case::a_land_type(r#"[{"AnyOf":[{"Subtype":"Forest"},{"Subtype":"Island"}]}]"#, "", &["Forest", "Island", "Forest", "Stomping Ground"], 1, "Search your library for a Forest or Island card.")]
    #[case::a_name(r#"[{"Named":"Wolf"}]"#, "", &["Wolf"], 1, "Search your library for a card named Wolf.")]
    fn the_searcher_is_asked_for_the_matches_alone_and_may_find_none(
        #[case] filter: &str,
        #[case] count: &str,
        #[case] names: &[&str],
        #[case] max: u32,
        #[case] text: &str,
    ) {
        let game = game();
        let effect = search(&format!(
            r#"{{"Search":{{"filter":{filter}{count},"as":"found"}}}}"#
        ));
        let decision = asked(run_with(&game, Vec::new(), &effect).unwrap());
        let options = options_of(&decision);
        let mut got: Vec<String> = options.from.iter().map(|id| name(&game, *id)).collect();
        got.sort();
        let mut want: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
        want.sort();
        assert_eq!(got, want);
        assert_eq!(
            (
                decision.player,
                options.min,
                options.max,
                options.text.as_str()
            ),
            (ME, 0, max, text)
        );
        assert!(
            options.from.windows(2).all(|pair| pair[0] < pair[1]),
            "the cards are listed by id, which says nothing of their places in the library"
        );
    }

    #[rstest]
    #[case::distinct(true, &["Forest", "Island"])]
    #[case::any_names(false, &["Forest", "Island", "Forest"])]
    fn different_names_keeps_one_card_of_each_name(#[case] distinct: bool, #[case] kept: &[&str]) {
        let game = game();
        let flag = if distinct { r#","distinct":true"# } else { "" };
        let effect = search(&format!(
            r#"{{"Search":{{"filter":{BASIC_LAND},"count":{{"min":0,"max":3}}{flag},"as":"found"}}}}"#
        ));
        let decision = asked(run_with(&game, Vec::new(), &effect).unwrap());
        let options = options_of(&decision);
        // The client is told, and the most is the number of names on offer.
        assert_eq!(options.one_per_name, distinct);
        assert_eq!(options.max, if distinct { 2 } else { 3 });
        let cards = options.from.clone();
        let cards = if distinct {
            one_per_name(&game, cards)
        } else {
            cards
        };
        let journal = vec![(ME, Choice::Cards(cards))];
        let (_, found) = done(run_with(&game, journal, &effect).unwrap());
        let names: Vec<String> = found
            .iter()
            .map(|t| name(&game, t.object().unwrap().id))
            .collect();
        assert_eq!(names, kept);
    }

    #[rstest]
    #[case::none(0, false)]
    #[case::one(1, false)]
    #[case::two_revealed(2, true)]
    #[case::one_revealed(1, true)]
    fn the_cards_chosen_are_found_privately_revealed_when_the_effect_says_and_bound(
        #[case] chosen: usize,
        #[case] reveal: bool,
    ) {
        let game = game();
        let reveal_json = if reveal { r#","reveal":true"# } else { "" };
        let effect = search(&format!(
            r#"{{"Search":{{"filter":{BASIC_LAND},"count":{{"min":0,"max":2}}{reveal_json},"as":"found"}}}}"#
        ));
        let decision = asked(run_with(&game, Vec::new(), &effect).unwrap());
        let cards: Vec<ObjectId> = options_of(&decision).from[..chosen].to_vec();
        let journal = vec![(ME, Choice::Cards(cards.clone()))];
        let (events, found) = done(run_with(&game, journal, &effect).unwrap());
        let mut expected = vec![Event::CardsFound(CardsFound {
            player: ME,
            zone: Zone::Library(ME),
            cards: cards.clone(),
            goes_on: false,
        })];
        if reveal && chosen > 0 {
            expected.push(Event::Revealed(Revealed {
                player: ME,
                cards: cards.clone(),
            }));
        }
        assert_eq!(events, expected);
        let bound: Vec<ObjectId> = found.iter().map(|t| t.object().unwrap().id).collect();
        assert_eq!(bound, cards);
    }

    #[rstest]
    #[case::no_match(r#"[{"Named":"Dragon"}]"#)]
    #[case::the_wrong_zone(r#"[{"In":"Graveyard"}]"#)]
    fn nothing_that_matches_is_no_question_but_the_search_still_happened(#[case] filter: &str) {
        let game = game();
        let effect = search(&format!(
            r#"{{"Search":{{"filter":{filter},"reveal":true,"as":"found"}}}}"#
        ));
        let (events, found) = done(run_with(&game, Vec::new(), &effect).unwrap());
        assert_eq!(
            events,
            [Event::CardsFound(CardsFound {
                player: ME,
                zone: Zone::Library(ME),
                cards: Vec::new(),
                goes_on: false,
            })]
        );
        assert_eq!(found, []);
    }

    #[test]
    fn an_empty_library_is_searched_and_nothing_is_found() {
        let mut empty = setup(
            vec![vec![], vec![]],
            vec![vec![creature("Source", 1, 1)], vec![]],
        );
        empty.players[0].library.clear();
        let game = GameState::from_setup(&empty).unwrap();
        let effect = search(&format!(
            r#"{{"Search":{{"filter":{BASIC_LAND},"as":"found"}}}}"#
        ));
        let (events, found) = done(run_with(&game, Vec::new(), &effect).unwrap());
        assert_eq!(events.len(), 1);
        assert!(matches!(&events[0], Event::CardsFound(f) if f.cards.is_empty()));
        assert_eq!(found, []);
    }

    #[test]
    fn each_player_the_effect_names_searches_their_own_library_in_turn_order() {
        let game = game();
        let effect = search(&format!(
            r#"{{"Search":{{"who":"EachPlayer","filter":{BASIC_LAND},"as":"found"}}}}"#
        ));
        let first = asked(run_with(&game, Vec::new(), &effect).unwrap());
        assert_eq!(first.player, ME);
        let journal = vec![(ME, Choice::Cards(vec![options_of(&first).from[0]]))];
        let second = asked(run_with(&game, journal.clone(), &effect).unwrap());
        let theirs = options_of(&second);
        assert_eq!(second.player, FOE);
        assert_eq!(
            theirs
                .from
                .iter()
                .map(|id| name(&game, *id))
                .collect::<Vec<_>>(),
            ["Plains"]
        );
        let journal = [journal, vec![(FOE, Choice::Cards(theirs.from.clone()))]].concat();
        let (events, found) = done(run_with(&game, journal, &effect).unwrap());
        assert_eq!(events.len(), 2);
        assert!(
            matches!(&events[1], Event::CardsFound(f) if f.player == FOE && f.zone == Zone::Library(FOE))
        );
        assert_eq!(
            found.len(),
            2,
            "the cards of both players are bound together"
        );
    }

    /// A search for any cards has no stated quality to hide (CR 701.23b): the searcher finds as many as asked.
    #[rstest]
    #[case::a_card("", 1, 1)]
    #[case::three_cards(r#","count":{"min":3,"max":3}"#, 3, 3)]
    #[case::up_to_three_cards(r#","count":{"min":0,"max":3}"#, 0, 3)]
    fn a_search_for_any_cards_finds_as_many_as_asked(
        #[case] count: &str,
        #[case] min: u32,
        #[case] max: u32,
    ) {
        let game = game();
        let effect = search(&format!(
            r#"{{"Search":{{"filter":[]{count},"as":"found"}}}}"#
        ));
        let decision = asked(run_with(&game, Vec::new(), &effect).unwrap());
        let options = options_of(&decision);
        assert_eq!(options.from.len(), 5);
        assert_eq!((options.min, options.max), (min, max));
    }

    /// The graveyard of seat 0 holds two Forests and an Elf.
    #[rstest]
    #[case::one_of_two_lands_is_asked_and_must_be_found(r#"[{"Type":"Land"}]"#, 1, 1, Some((1, 1)), 0)]
    #[case::up_to_two_of_two_lands_is_asked_and_may_be_none(r#"[{"Type":"Land"}]"#, 0, 2, Some((0, 2)), 0)]
    #[case::exactly_the_two_lands_are_taken(r#"[{"Type":"Land"}]"#, 2, 2, None, 2)]
    #[case::fewer_than_asked_is_all_there_is(r#"[{"Type":"Creature"}]"#, 2, 2, None, 1)]
    fn a_public_zone_gives_up_the_cards_it_must(
        #[case] filter: &str,
        #[case] min: u32,
        #[case] max: u32,
        #[case] asked_for: Option<(u32, u32)>,
        #[case] taken: usize,
    ) {
        let game = game();
        let effect = search(&format!(
            r#"{{"Search":{{"zone":"Graveyard","filter":{filter},"count":{{"min":{min},"max":{max}}},"as":"found"}}}}"#
        ));
        let result = run_with(&game, Vec::new(), &effect).unwrap();
        if let Some(bounds) = asked_for {
            let decision = asked(result);
            let options = options_of(&decision);
            assert_eq!((options.min, options.max), bounds);
            assert_eq!(options.from.len(), 2);
        } else {
            let (events, found) = done(result);
            assert_eq!(found.len(), taken);
            assert!(
                matches!(&events[0], Event::CardsFound(f) if f.zone == Zone::Graveyard(ME) && f.cards.len() == taken)
            );
        }
    }

    #[test]
    fn answers_the_search_did_not_ask_for_are_a_bug() {
        let game = game();
        let effect = search(&format!(
            r#"{{"Search":{{"filter":{BASIC_LAND},"as":"found"}}}}"#
        ));
        let decision = asked(run_with(&game, Vec::new(), &effect).unwrap());
        let from = options_of(&decision).from.clone();
        let wolf = game
            .zone(Zone::Library(ME))
            .iter()
            .copied()
            .find(|id| name(&game, *id) == "Wolf")
            .unwrap();
        for journal in [
            vec![(ME, Choice::Cards(vec![wolf]))],
            vec![(FOE, Choice::Cards(vec![from[0]]))],
            vec![(ME, Choice::Cards(from[..2].to_vec()))],
            vec![(ME, Choice::Order(vec![from[0]]))],
            vec![
                (ME, Choice::Cards(vec![from[0]])),
                (ME, Choice::Cards(vec![from[1]])),
            ],
        ] {
            let refused = run_with(&game, journal.clone(), &effect);
            assert!(
                matches!(refused, Err(ResolveError::Invalid(_))),
                "{journal:?}: {refused:?}"
            );
        }
    }

    #[rstest]
    #[case::the_battlefield("Battlefield")]
    #[case::the_stack("Stack")]
    #[case::the_command_zone("Command")]
    fn a_zone_that_is_no_place_to_search_is_refused(#[case] zone: &str) {
        let game = game();
        let effect = search(&format!(
            r#"{{"Search":{{"zone":"{zone}","filter":[],"as":"found"}}}}"#
        ));
        let refused = run_with(&game, Vec::new(), &effect);
        assert!(
            matches!(refused, Err(ResolveError::Invalid(_))),
            "{refused:?}"
        );
    }

    #[test]
    fn another_effect_is_a_bug_in_the_dispatch() {
        let game = game();
        let refused = run_with(&game, Vec::new(), &search(r#"{"Draw":{}}"#));
        assert!(matches!(refused, Err(ResolveError::Invalid(_))));
    }
}
