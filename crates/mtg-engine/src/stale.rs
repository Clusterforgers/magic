//! The lists the state keeps beside its objects, held to the objects there are: `GameState::stale_ids` names each entry
//! about an object, an effect or a player that is gone. Every field is named, so a new one is judged here: a list either
//! loses an id as the object leaves (`fold::zones::move_object`, `leave_game`, `tokens::cease`) or says why it keeps it.

use std::fmt::Debug;

use mtg_core::ids::{ObjectId, PlayerId};

use crate::state::{GameState, Stage};
use crate::zones::Zone;

/// What is gone, with the list that still names it.
struct Stale<'a> {
    state: &'a GameState,
    found: Vec<String>,
}

impl Stale<'_> {
    /// Each id must be an object of the game.
    fn objects<'i>(&mut self, list: &str, ids: impl IntoIterator<Item = &'i ObjectId>) {
        for id in ids {
            if self.state.object(*id).is_none() {
                self.name(list, id);
            }
        }
    }

    /// Each id must be a permanent.
    fn permanents<'i>(&mut self, list: &str, ids: impl IntoIterator<Item = &'i ObjectId>) {
        for id in ids {
            if (self.state.object(*id)).is_none_or(|object| object.zone() != Zone::Battlefield) {
                self.name(list, id);
            }
        }
    }

    /// Each player must be in the game.
    fn players(&mut self, list: &str, players: impl IntoIterator<Item = PlayerId>) {
        for player in players {
            if !self.state.is_alive(player) {
                self.name(list, &player);
            }
        }
    }

    fn name(&mut self, list: &str, gone: &impl Debug) {
        self.found
            .push(format!("{list} names {gone:?}, which is gone"));
    }
}

impl GameState {
    /// The entries of the state's lists that name an object, an effect or a player that is gone, one line each; none in a
    /// sound game whose housekeeping is done, and none asked of a game that is over (it keeps its final board).
    #[allow(clippy::too_many_lines)]
    pub fn stale_ids(&self) -> Vec<String> {
        let GameState {
            // The table and the cards, and what is worked out from the rest.
            format: _,
            house_rules: _,
            seed: _,
            conjurable: _,
            rng_index: _,
            stage,
            first_player: _,
            players,
            opening_rules: _,
            triggers_possible: _,
            statics_possible: _,
            rules_possible: _,
            possible: _,
            layers: _,
            rules_cache: _,
            checked: _,
            offered: _,
            mp6_judged: _,
            leaving: _,
            result: _,
            loop_draw: _,
            hurts: _,
            falls: _,
            loop_offer: _,
            // The objects themselves; the invariants of zones, attachments and pairs hold them.
            objects: _,
            ceased: _,
            zones: _,
            next_effect: _,
            next_timestamp: _,
            next_object: _,
            next_delayed: _,
            trigger_round: _,
            // References: an object that changed zones is another object, so an entry about it is read by nobody.
            effects: _,
            limits_spent: _,
            game_limits_spent: _,
            r5515_power_ups: _,
            cls3_text_boxes: _,
            loyalty_used: _,
            modes_ever: _,
            r6703_ignored: _,
            looked_by_hand: _,
            r5504_looked: _,
            looked_face_down: _,
            revealed_by_hand: _,
            notes: _,
            ring: _,
            // A run is found by an ability on the stack; those that left are dropped with the next run.
            trigger_runs: _,
            // What a source remembers outlives it while an ability of it may read it (`memory::forget_object`).
            memory: _,
            // The last information of what happened this turn and this game: it is about what was.
            tallies: _,
            r288_resolved_chapter: _,
            r379_votes: _,
            r379_cast_game: _,
            r5512_creature_cast_at: _,
            r6401_rolled_at: _,
            r6700_flip_sets: _,
            r379_since: _,
            seat_turns: _,
            last_turn_of: _,
            cast_names: _,
            r5522: _,
            r111: _,
            rmt8_turns: _,
            rmt8_lives: _,
            rmt8_upkeeps: _,
            r112_untap_types: _,
            spotlight: _,
            rivalry: _,
            day_night: _,
            // A designation of a player who left is read by nobody: every reader asks about a player in the game.
            citys_blessing: _,
            ce8_worlds: _,
            // A question of a player who left is asked of nobody (`ce8_graves::decision`).
            ce8_graves: _,
            enduring_story: _,
            speeds: _,
            w11d: _,
            // Facts of the cards of the game, by their ids for good (a commander is one in every zone).
            commanders: _,
            satchels: _,
            companions: _,
            commander_colors: _,
            circled: _,
            restart: _,
            // A turn or a control of a player who left is passed over as it comes up (CR 800.4).
            turn: _,
            extra_turns: _,
            player_controls: _,
            // The seat with priority and the spell or ability that resolves are held by the invariants of the turn.
            priority: _,
            resolving: _,
            combat,
            rule_effects,
            pending_triggers,
            delayed,
            r6703_countered_in,
            p158_limit_uses,
            monarch,
            ce7_monarch_object,
            un33,
            p170b,
            un34,
            w15a_initiative,
            r6051_emblems,
        } = self;
        if *stage == Stage::Finished {
            return Vec::new();
        }
        let mut stale = Stale {
            state: self,
            found: Vec::new(),
        };
        for attacker in &combat.attackers {
            stale.permanents("attackers", [&attacker.object]);
            stale.permanents("blockers", &attacker.blockers);
            let shares = attacker.assignment.iter().flatten();
            stale.permanents("damage shares", shares.map(|(blocker, _)| blocker));
        }
        for (blocker, shares) in &combat.blocker_assignments {
            stale.permanents("blockers' damage", [blocker]);
            stale.permanents("blockers' damage", shares.iter().map(|(to, _)| to));
        }
        stale.permanents("bands", combat.bands.iter().flatten());
        stale.players(
            "pending triggers",
            pending_triggers.iter().map(|t| t.trigger.controller),
        );
        stale.players("delayed triggers", delayed.iter().map(|t| t.controller));
        stale.objects("the countered spell", r6703_countered_in);
        for (effect, ..) in p158_limit_uses.keys() {
            if let Some(effect) = effect
                && !rule_effects.iter().any(|rule| rule.id == *effect)
            {
                stale.name("counted permissions", effect);
            }
        }
        stale.players("the monarch", *monarch);
        stale.objects("the monarch", ce7_monarch_object);
        stale.players(
            "the initiative",
            w15a_initiative.as_ref().map(|held| held.player),
        );
        stale.objects(
            "the initiative",
            w15a_initiative.as_ref().map(|held| &held.object),
        );
        stale.objects("Attraction decks", un33.decks.values().flatten());
        stale.objects("Contraption decks", p170b.decks.values().flatten());
        stale.objects("stickers", un34.on.keys());
        stale.objects("emblems of the turn", r6051_emblems);
        stale.objects("schemes", players.iter().filter_map(|p| p.scheme.as_ref()));
        stale.found
    }
}

#[cfg(test)]
mod tests {
    //! Goal: an id that outlived its object, player or effect is named, whichever list still holds it, and a game that
    //! restarts takes none of the lists along.
    #![allow(clippy::unwrap_used)]
    use mtg_core::ids::{ObjectId, PlayerId};
    use rstest::rstest;

    use crate::events::{Event, ZoneCause};
    use crate::fixtures::{creature, setup};
    use crate::fold::apply_event;
    use crate::state::GameState;
    use crate::zones::Zone;

    fn game() -> GameState {
        let bear = || creature("Bear", 2, 2);
        GameState::from_setup(&setup(
            vec![Vec::new(), vec![bear()]],
            vec![vec![bear()], vec![bear()]],
        ))
        .unwrap()
    }

    /// Puts into one list an id that no object of the game has.
    fn spoil(state: &mut GameState, list: &str) {
        enlist(state, list, PlayerId::from_index(0), ObjectId(9_000));
    }

    /// Puts the id into one list of the state, as one of `me`.
    fn enlist(state: &mut GameState, list: &str, me: PlayerId, gone: ObjectId) {
        match list {
            "emblems of the turn" => state.r6051_emblems.push(gone),
            "the countered spell" => state.r6703_countered_in = Some(gone),
            "bands" => state.combat.bands.push(vec![gone]),
            "Attraction decks" => state.un33.decks.entry(me).or_default().push(gone),
            "Contraption decks" => state.p170b.decks.entry(me).or_default().push(gone),
            "stickers" => {
                state.un34.on.insert(gone, Vec::new());
            }
            "schemes" => state.players[me.index()].scheme = Some(gone),
            "the monarch" => state.monarch = Some(PlayerId::from_index(7)),
            _ => unreachable!("{list}"),
        }
    }

    #[rstest]
    fn an_id_that_outlived_its_object_is_named_with_its_list(
        #[values(
            "emblems of the turn",
            "the countered spell",
            "bands",
            "Attraction decks",
            "Contraption decks",
            "stickers",
            "schemes",
            "the monarch"
        )]
        list: &str,
    ) {
        let mut state = game();
        assert_eq!(state.stale_ids(), Vec::<String>::new());
        spoil(&mut state, list);
        let found = state.stale_ids();
        assert!(found.len() == 1 && found[0].starts_with(list), "{found:?}");
    }

    #[rstest]
    fn a_game_that_restarts_takes_no_list_along(
        #[values(
            "emblems of the turn",
            "the countered spell",
            "bands",
            "Attraction decks",
            "Contraption decks",
            "schemes",
            "the monarch"
        )]
        list: &str,
    ) {
        let mut state = game();
        spoil(&mut state, list);
        let by = PlayerId::from_index(1);
        let kept = Vec::new();
        apply_event(&mut state, &Event::GameRestarted { by, kept }).unwrap();
        assert_eq!(state.stale_ids(), Vec::<String>::new());
    }

    #[rstest]
    fn an_object_that_leaves_with_its_player_leaves_every_list(
        #[values(
            "emblems of the turn",
            "bands",
            "Attraction decks",
            "Contraption decks",
            "stickers",
            "schemes"
        )]
        list: &str,
    ) {
        let mut state = game();
        let me = PlayerId::from_index(1);
        let id = state.zone(Zone::Battlefield)[1];
        let leaves = if list.ends_with("decks") {
            let to = Zone::Command(me);
            apply_event(
                &mut state,
                &Event::ZoneChanged {
                    object: id,
                    from: Zone::Battlefield,
                    to,
                    cause: ZoneCause::Moved,
                },
            )
            .unwrap();
            to
        } else {
            Zone::Battlefield
        };
        enlist(&mut state, list, me, id);
        assert_eq!(state.object(id).unwrap().zone(), leaves);
        assert_eq!(state.stale_ids(), Vec::<String>::new());
        apply_event(&mut state, &Event::ObjectLeftGame { object: id }).unwrap();
        assert_eq!(state.stale_ids(), Vec::<String>::new());
    }
}
