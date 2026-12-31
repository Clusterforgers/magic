//! The printed line of a card that holds an ability no writer has words for: a delayed trigger, an ability a card gives
//! another object, a room of a dungeon.

use mtg_cards::ability::Ability;
use mtg_cards::trigger::{Step, TriggerPattern};
use mtg_cards::w11d_dungeon::w11d_dungeons;
use mtg_core::ids::ObjectId;
use mtg_engine::abilities::{AbilityRef, AbilitySource, Grant};
use mtg_engine::state::GameState;

use super::super::decks::fact;
use super::Scribe;

/// Words of which the line of an ability has one, the surest first.
fn marks(when: &TriggerPattern) -> &'static [&'static str] {
    match when {
        TriggerPattern::StepBegins { step, .. } => match step {
            Step::End => &["end step", "end of turn", "end of that turn"],
            Step::Cleanup => &["cleanup step", "end of turn"],
            Step::EndCombat => &["end of combat"],
            Step::BeginCombat => &["beginning of combat", "beginning of the next combat"],
            Step::Upkeep => &["upkeep"],
            Step::Draw => &["draw step"],
            Step::Main1 | Step::Main2 => &["main phase"],
            _ => &["step", "combat"],
        },
        // A reflexive trigger waits for no event (CR 603.12).
        TriggerPattern::AnyOf(any) => any.first().map_or(&["when you do", "when"], marks),
        TriggerPattern::Batch(one) | TriggerPattern::AllPlayers(one) => marks(one),
        TriggerPattern::ZoneChange { .. } => &[
            "dies or is exiled",
            "earthbend",
            "when it dies",
            "dies",
            "leaves the battlefield",
            "graveyard",
            "enters",
            "when",
        ],
        TriggerPattern::SpellCast { .. } => &["cast", "play a card"],
        TriggerPattern::R110ThatCombatBegins(_) => &["beginning of that combat"],
        TriggerPattern::Attacks { .. } => &["attacks"],
        TriggerPattern::DealsDamage { .. } => &["deals combat damage", "deals damage", "damage"],
        _ => &["when", "the next time"],
    }
}

/// The Ring's abilities at the levels 2 to 4 (CR 701.54c).
const RING: [&str; 3] = [
    "Whenever your Ring-bearer attacks, draw a card, then discard a card.",
    "Whenever your Ring-bearer becomes blocked by a creature, that creature's controller sacrifices it at end of combat.",
    "Whenever your Ring-bearer deals combat damage to a player, each opponent loses 3 life.",
];

/// What being the monarch and having the initiative do (CR 725.2, 726.2).
const TITLES: [(&str, &str, &str); 4] = [
    (
        "The Monarch",
        "DealsDamage",
        "Whenever a creature deals combat damage to the monarch, its controller becomes the monarch.",
    ),
    (
        "The Monarch",
        "StepBegins",
        "At the beginning of the monarch's end step, that player draws a card.",
    ),
    (
        "The Initiative",
        "DealsDamage",
        "Whenever one or more creatures a player controls deal combat damage to the player who has the initiative, the \
         controller of those creatures takes the initiative.",
    ),
    (
        "The Initiative",
        "",
        "Whenever a player takes the initiative and at the beginning of the upkeep of the player who has it, that player \
         ventures into Undercity.",
    ),
];

/// The names a way to cast binds its permanent to, with the way: what happens to it at the next end step is the way's.
const WAYS: [(&str, &str); 3] = [("warped", "warp"), ("dashed", "dash"), ("blitzed", "blitz")];

/// How surely the printed `line` holds the ability `rules`, the surest as 0; none when it can't.
fn holds(line: &str, rules: &Ability) -> Option<usize> {
    let line = line.to_lowercase();
    match rules {
        Ability::Triggered { when, .. } => marks(when).iter().position(|mark| line.contains(mark)),
        Ability::Activated { .. } => line.contains(':').then_some(0),
        _ => Some(0),
    }
}

impl Scribe {
    /// The line that holds the ability `rules` at `address`, with the card it is printed on when that is another one.
    pub(super) fn quoted(
        &self,
        state: &GameState,
        address: AbilityRef,
        rules: &Ability,
    ) -> Option<String> {
        let own = self.printed_name(address.object);
        if let Ability::Triggered {
            when: TriggerPattern::Ventured {
                room: Some(room), ..
            },
            ..
        } = rules
        {
            let dungeons = w11d_dungeons().ok()?;
            let dungeon = dungeons.iter().find(|dungeon| dungeon.name == own)?;
            let room = dungeon.rooms.get(usize::from(*room))?;
            return Some(format!("{} — {}", room.name, room.text));
        }
        if let Ability::Triggered { when, .. } = rules {
            let when = format!("{when:?}");
            let title =
                |(name, begins, _): &&(&str, &str, &str)| *name == own && when.contains(begins);
            if let Some((_, _, text)) = TITLES.iter().find(title) {
                return Some((*text).to_owned());
            }
        }
        // A line this object was told by before goes first: what it sets up is printed there too.
        let before = self.lines.borrow().get(&address.object).cloned();
        let mut lines: Vec<String> = before.into_iter().flatten().collect();
        if let Some((_, level)) = address.source.ring() {
            let level = RING.get(usize::from(level).checked_sub(2)?)?;
            lines.push(format!("the Ring: {level}"));
        }
        let given = Self::giver(state, address.source);
        let made = |id: ObjectId| self.origins.get(&id).cloned();
        for (name, gives) in [
            (given.map(|id| self.printed_name(id)), true),
            (given.and_then(made), true),
            (Some(own.clone()), false),
            (made(address.object), true),
        ] {
            let Some((name, card)) = name.and_then(|name| Some((name.clone(), fact(&name)?)))
            else {
                continue;
            };
            let of = if name == own {
                "its text".to_owned()
            } else {
                format!("text of {name}")
            };
            let mut held: Vec<&str> = card.text.lines().collect();
            if gives {
                // An ability given to something else stands in quotes.
                held.sort_by_key(|line| !line.contains('"'));
            }
            lines.extend(held.into_iter().map(|line| format!("{of}: {line}")));
        }
        let line = lines
            .into_iter()
            .filter_map(|line| Some((holds(line.split_once(": ")?.1, rules)?, line)))
            .min_by_key(|(sure, _)| *sure)
            .map(|(_, line)| line)
            .or_else(|| self.of_a_keyword(address.object, rules))?;
        self.lines
            .borrow_mut()
            .entry(address.object)
            .or_default()
            .insert(line.clone());
        Some(line)
    }

    /// The name an object's card is printed with.
    pub(super) fn printed_name(&self, id: ObjectId) -> String {
        let name = self.known(id);
        let name = name.strip_prefix("ability of ").unwrap_or(name);
        name.strip_suffix(" (token)").unwrap_or(name).to_owned()
    }

    /// That a keyword of `object` set up the delayed trigger `rules`, whose card prints the keyword alone.
    pub(super) fn of_a_keyword(&self, object: ObjectId, rules: &Ability) -> Option<String> {
        let Ability::Triggered { when, effects, .. } = rules else {
            return None;
        };
        if !matches!(when, TriggerPattern::StepBegins { .. }) {
            return None;
        }
        let effects = format!("{effects:?}");
        let way = WAYS.iter().find(|(bound, _)| effects.contains(bound));
        let keyword = way
            .map(|(_, way)| *way)
            .or_else(|| self.keyworded.get(&object).map(String::as_str))?;
        let step = marks(when).first()?;
        Some(format!("{step}: what {keyword} does with it"))
    }

    /// The object whose effect or static ability gives an ability.
    fn giver(state: &GameState, source: AbilitySource) -> Option<ObjectId> {
        let (AbilitySource::Granted(grant) | AbilitySource::GrantedKeyword(grant)) = source else {
            return None;
        };
        Some(match grant {
            Grant::Static { source, .. } => source,
            Grant::Borrowed { donor, .. } | Grant::R111Lent { donor, .. } => donor,
            Grant::Effect(effect) | Grant::R6701Nested { effect, .. } => {
                let mut effects = state.effects().iter();
                effects.find(|held| held.id == effect)?.source?.id
            }
            Grant::Ring { .. } | Grant::Mp6Counter { .. } | Grant::R114Sticker(_) => return None,
        })
    }

    /// The first line of the card of `object` that has one of `words`.
    pub(super) fn line_with(&self, object: ObjectId, words: &[&str]) -> Option<String> {
        let text = &fact(&self.printed_name(object))?.text;
        let holds = |line: &&str| words.iter().any(|word| line.to_lowercase().contains(word));
        text.lines().find(holds).map(str::to_owned)
    }
}
