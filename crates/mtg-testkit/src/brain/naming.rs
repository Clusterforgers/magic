//! What a seat names: a card, a creature type or a colour, read off the cards it sees rather than taken at random.

use std::collections::BTreeMap;

use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::ids::ObjectId;
use mtg_engine::choose::{ChoiceOption, NameOptions, OptionOptions};
use mtg_engine::zones::Zone;

use super::knobs::{Rule, follows};
use super::rules;
use super::seen::Seen;
use super::threat;

/// The cards of the seat it sees: its permanents, hand, graveyard and command zone.
fn own_cards(seen: &Seen<'_>) -> Vec<ObjectId> {
    let state = seen.state();
    let seat = seen.seat();
    let mut cards: Vec<ObjectId> = seen
        .battlefield()
        .iter()
        .copied()
        .filter(|id| seen.controller(*id) == Some(seat))
        .collect();
    for zone in [Zone::Hand(seat), Zone::Graveyard(seat), Zone::Command(seat)] {
        cards.extend(state.zone(zone));
    }
    cards
}

/// Whether the card `id` may be named by `options`.
fn nameable(seen: &Seen<'_>, options: &NameOptions, id: ObjectId) -> bool {
    seen.card(id)
        .is_some_and(|card| !options.kinds.names(card).is_empty())
}

/// The card name the seat chooses: the opposing permanent that threatens most, else a card in an opponent's graveyard,
/// a card just looked at, or its own; a card nobody plays only when it sees no card it may name.
pub fn card_name(seen: &Seen<'_>, options: &NameOptions) -> String {
    if let Some(name) = super::combo::going::name(seen, options) {
        return name;
    }
    if let Some(looked) = options.looked.last() {
        return looked.clone();
    }
    let name = |id: ObjectId| {
        let names = seen.card(id).map(|card| options.kinds.names(card));
        names.into_iter().flatten().next().unwrap_or_default()
    };
    let bodies = seen.bodies();
    let worst = bodies
        .iter()
        .filter(|body| !seen.is_teammate(body.controller) && nameable(seen, options, body.id))
        .max_by(|a, b| {
            threat::object_threat(seen, a, &bodies)
                .total_cmp(&threat::object_threat(seen, b, &bodies))
        });
    if let Some(body) = worst {
        return name(body.id);
    }
    let buried = seen
        .opponents()
        .into_iter()
        .flat_map(|player| seen.state().zone(Zone::Graveyard(player)).iter().copied());
    buried
        .chain(own_cards(seen))
        .filter(|id| nameable(seen, options, *id))
        .max_by_key(|id| seen.mana_value(*id))
        .map_or_else(|| options.kinds.absent().0, name)
}

/// The name most cards of the seat's hand share.
pub fn own_hand_name(seen: &Seen<'_>) -> Option<String> {
    let mut names: BTreeMap<&str, usize> = BTreeMap::new();
    for card in seen.own_hand().iter().filter_map(|id| seen.card(*id)) {
        *names.entry(card.name.as_str()).or_default() += 1;
    }
    names
        .into_iter()
        .max_by_key(|(_, copies)| *copies)
        .map(|(name, _)| name.to_owned())
}

/// The creature types among `options` worth choosing: the one most of the seat's own creature cards have, then the one
/// most opposing creatures have; empty when the options are no creature types it sees.
pub fn kinds(seen: &Seen<'_>, options: &OptionOptions) -> Vec<usize> {
    if !follows(Rule::Naming) || !matches!(options.options.first(), Some(ChoiceOption::Label(_))) {
        return Vec::new();
    }
    let count = |cards: &mut dyn Iterator<Item = ObjectId>| {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for id in cards {
            for kind in seen.creature_types(id) {
                *counts.entry(kind.0).or_default() += 1;
            }
        }
        options
            .options
            .iter()
            .enumerate()
            .filter_map(|(at, option)| match option {
                ChoiceOption::Label(kind) => counts.get(kind).map(|n| (*n, at)),
                _ => None,
            })
            .max_by_key(|(n, at)| (*n, std::cmp::Reverse(*at)))
            .map(|(_, at)| at)
    };
    let mut found: Vec<usize> = Vec::new();
    found.extend(count(&mut own_cards(seen).into_iter()));
    let theirs = count(&mut seen.battlefield().iter().copied().filter(|id| {
        seen.controller(*id)
            .is_some_and(|player| !seen.is_teammate(player))
    }));
    found.extend(theirs.filter(|at| !found.contains(at)));
    found
}

/// The card types a cost reduction or a bonus may name.
const TYPES: [CardType; 6] = [
    CardType::Artifact,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Instant,
    CardType::Planeswalker,
    CardType::Sorcery,
];

/// The card type most of the seat's own cards have that are no lands, when a permanent of its own asks for one as it
/// enters (Cloud Key); the pieces of a combo under way count before all others.
pub fn own_type(seen: &Seen<'_>, options: &OptionOptions) -> Option<usize> {
    if !follows(Rule::Circles) {
        return None;
    }
    let source = seen.state().source_object(options.source)?;
    if source.controller() != seen.seat() {
        return None;
    }
    let cards = own_cards(seen);
    let cards: Vec<_> = cards
        .into_iter()
        .filter(|id| *id != options.source)
        .filter_map(|id| seen.chars(id).map(|chars| (id, chars)))
        .filter(|(_, chars)| !chars.types.contains(CardType::Land))
        .collect();
    let shared = |name: &str| {
        let of = cards.iter().filter(|(_, chars)| {
            let mut types = TYPES.into_iter().filter(|kind| chars.types.contains(*kind));
            types.any(|kind| format!("{kind:?}") == name)
        });
        of.map(|(id, _)| {
            if super::combo::going::takes_part(seen, *id) {
                100
            } else {
                1
            }
        })
        .sum::<usize>()
    };
    let offered = options.options.iter().enumerate();
    let counted = offered.filter_map(|(at, option)| match option {
        ChoiceOption::Label(name) => Some((shared(name), std::cmp::Reverse(at))),
        _ => None,
    });
    let best = counted.max().filter(|(shared, _)| *shared > 0);
    best.map(|(_, std::cmp::Reverse(at))| at)
}

/// The colour most of the seat's own cards have, when a permanent of its own asks for one and no protection is at
/// stake: a mana source, a cost reduction, a pump for a colour.
pub fn own_color(seen: &Seen<'_>, options: &OptionOptions) -> Option<usize> {
    if let Some(at) = super::combo::going::color(seen, options) {
        return Some(at);
    }
    if !follows(Rule::Naming) {
        return None;
    }
    let source = seen.state().source_object(options.source)?;
    let protects = source
        .card()
        .rules
        .iter()
        .any(|rule| rules::gives_protection(rule));
    let permanent = !source.card().types.contains(&CardType::Instant)
        && !source.card().types.contains(&CardType::Sorcery);
    if protects || !permanent || source.controller() != seen.seat() {
        return None;
    }
    let cards = own_cards(seen);
    let shared = |color: Color| {
        cards
            .iter()
            .filter(|id| {
                seen.chars(**id)
                    .is_some_and(|chars| chars.colors.contains(color))
            })
            .count()
    };
    options
        .options
        .iter()
        .enumerate()
        .filter_map(|(at, option)| match option {
            ChoiceOption::Color(color) => Some((shared(*color), std::cmp::Reverse(at))),
            _ => None,
        })
        .max()
        .filter(|(shared, _)| *shared > 0)
        .map(|(_, std::cmp::Reverse(at))| at)
}
