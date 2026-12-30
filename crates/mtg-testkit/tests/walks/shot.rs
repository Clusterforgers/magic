//! Goal: what one step of a game changed, in words that name no object that is new (this is not a test module itself):
//! two games that branched are compared by what the same ability did in each.

use std::collections::BTreeMap;

use mtg_core::card::Supertype;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, GameState, characteristics};

/// A game at one moment: the fields of each permanent and each player, and the cards of each zone by name.
#[derive(Debug, Clone, Default)]
pub struct Shot {
    /// Each permanent by its number: its fields.
    permanents: BTreeMap<ObjectId, Vec<(&'static str, String)>>,
    /// Each player's fields.
    players: BTreeMap<String, i64>,
    /// How many cards of a name lie in a zone.
    cards: BTreeMap<String, i64>,
}

impl Shot {
    /// The game a line each: every permanent, every player's fields and the cards of each zone.
    pub fn lines(&self) -> Vec<String> {
        let permanents = (self.permanents.iter()).map(|(id, fields)| format!("{id:?} {fields:?}"));
        let counted = self.players.iter().chain(&self.cards);
        permanents
            .chain(counted.map(|(what, count)| format!("{what} {count}")))
            .collect()
    }
}

/// The fields of the permanent `id`; a number is read as one, so that two changes compare by their size.
fn fields(state: &GameState, id: ObjectId) -> Vec<(&'static str, String)> {
    let Some(object) = state.object(id) else {
        return Vec::new();
    };
    let is = characteristics(state, id);
    let permanent = object.permanent();
    let mut counters: Vec<String> = permanent.map_or_default(|permanent| {
        permanent
            .counters()
            .filter(|(_, count)| *count > 0)
            .map(|(kind, count)| format!("{kind:?}*{count}"))
            .collect()
    });
    counters.sort();
    let card = object.card();
    let added = is.iter().flat_map(|is| &is.subtypes);
    let mut kinds: Vec<String> = card
        .subtypes
        .iter()
        .chain(added)
        .map(|subtype| subtype.0.clone())
        .chain(
            mtg_engine::characteristics::has_supertype(state, id, Supertype::Legendary)
                .then(|| "Legendary".to_owned()),
        )
        .collect();
    kinds.sort();
    // A comma parts the fields of a new permanent, so none stands within one.
    let mut keywords: Vec<String> = mtg_engine::keywords::keywords_of(state, id)
        .into_iter()
        .map(|keyword| format!("{keyword:?}").replace(',', ";"))
        .collect();
    keywords.sort();
    vec![
        ("name", object.card().name.clone()),
        (
            "controller",
            format!(
                "{:?}",
                mtg_engine::characteristics::controller_of(state, id)
            ),
        ),
        (
            "power",
            is.as_ref().and_then(|is| is.power).unwrap_or(0).to_string(),
        ),
        (
            "toughness",
            is.as_ref()
                .and_then(|is| is.toughness)
                .unwrap_or(0)
                .to_string(),
        ),
        ("types", format!("{:?}", is.as_ref().map(|is| is.types))),
        ("kinds", kinds.join(" ")),
        ("keywords", keywords.join(" ")),
        ("colors", format!("{:?}", is.as_ref().map(|is| is.colors))),
        (
            "abilities",
            is.as_ref().map_or(0, |is| is.abilities.len()).to_string(),
        ),
        (
            "tapped",
            permanent
                .is_some_and(mtg_engine::object::PermanentState::tapped)
                .to_string(),
        ),
        (
            "damage",
            permanent
                .map_or(0, mtg_engine::object::PermanentState::damage)
                .to_string(),
        ),
        ("counters", counters.join(" ")),
        ("token", object.is_token().to_string()),
        (
            "attached",
            permanent
                .is_some_and(|permanent| permanent.attached_to().is_some())
                .to_string(),
        ),
    ]
}

/// The game of `engine` now, without anything of the card called `but`.
pub fn shot(engine: &Engine, but: &str) -> Shot {
    let state = engine.state();
    let named = |id: &ObjectId| {
        state
            .object(*id)
            .map(|object| object.own_card().name.clone())
    };
    let mut found = Shot::default();
    for id in state.zone(Zone::Battlefield) {
        if named(id).is_some_and(|name| name != but) {
            found.permanents.insert(*id, fields(state, *id));
        }
    }
    for player in state.players() {
        let seat = player.id();
        let mut field = |name: &str, value: i64| {
            found.players.insert(format!("{seat:?} {name}"), value);
        };
        field("life", i64::from(player.life()));
        field("in game", i64::from(player.is_in_game()));
        field("library", count(state, Zone::Library(seat), but));
        field(
            "extra turns",
            i64::try_from(state.extra_turns().len()).unwrap_or(0),
        );
        for (kind, counted) in player.counters() {
            field(&format!("{kind:?}"), i64::from(counted));
        }
        for (zone, of) in [
            (Zone::Hand(seat), "hand"),
            (Zone::Graveyard(seat), "graveyard"),
            (Zone::Exile, "exile"),
        ] {
            for name in state.zone(zone).iter().filter_map(named) {
                if name != but && (zone != Zone::Exile || seat == PlayerId(0)) {
                    *found
                        .cards
                        .entry(format!("{seat:?} {of} {name}"))
                        .or_default() += 1;
                }
            }
        }
    }
    found
}

/// How many cards not called `but` lie in `zone`.
fn count(state: &GameState, zone: Zone, but: &str) -> i64 {
    let cards = state.zone(zone).iter().filter(|id| {
        state
            .object(**id)
            .is_some_and(|object| object.own_card().name != but)
    });
    i64::try_from(cards.count()).unwrap_or(0)
}

/// What the game did from `before` to `after`, a line each, sorted.
pub fn changes(before: &Shot, after: &Shot) -> Vec<String> {
    let mut lines = Vec::new();
    for (id, was) in &before.permanents {
        let name = &was[0].1;
        let Some(is) = after.permanents.get(id) else {
            lines.push(format!("{name} {id:?} left"));
            continue;
        };
        for ((field, was), (_, is)) in was.iter().zip(is) {
            if was == is {
                continue;
            }
            lines.push(match (was.parse::<i64>(), is.parse::<i64>()) {
                (Ok(was), Ok(is)) => format!("{name} {id:?} {field} {:+}", is - was),
                _ => format!("{name} {id:?} {field} {is}"),
            });
        }
    }
    for (id, is) in &after.permanents {
        if !before.permanents.contains_key(id) {
            let of: Vec<String> = is
                .iter()
                .map(|(field, value)| format!("{field}={value}"))
                .collect();
            lines.push(format!("new {}", of.join(",")));
        }
    }
    for (was, is) in [
        (&before.players, &after.players),
        (&before.cards, &after.cards),
    ] {
        let mut keys: Vec<&String> = was.keys().chain(is.keys()).collect();
        keys.sort();
        keys.dedup();
        for key in keys {
            let change = is.get(key).unwrap_or(&0) - was.get(key).unwrap_or(&0);
            if change != 0 {
                lines.push(format!("{key} {change:+}"));
            }
        }
    }
    lines.sort();
    lines
}
