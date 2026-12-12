//! The abilities of the battlefield that a reading looks for on every card it judges (the static abilities that name
//! spells, the rules that let mana be spent as another type), picked once from what the layers make of the permanents
//! and kept with them until the next event drops both.

use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use mtg_cards::ability::Ability;
use mtg_core::ids::ObjectId;

use super::{EMPTY, Layers};
use crate::ability_reader::abilities_of;
use crate::object::GameObject;
use crate::state::GameState;
use crate::zones::Zone;

/// The permanents of the battlefield in zone order that have a picked ability, each with those abilities in order.
pub(crate) type Pick = Vec<(ObjectId, Vec<Arc<Ability>>)>;

/// One reading of the battlefield, which always picks with the same tests.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Reading {
    /// The static abilities that name spells (`spell_keywords`).
    SpellStatics,
    /// The rules that let mana be spent as another type (`r111_spend_as`).
    SpendRules,
}

/// The picks of one state, each made when first asked for.
#[derive(Debug)]
pub(crate) struct Picks {
    spell_statics: OnceLock<Pick>,
    spend_rules: OnceLock<Pick>,
}

impl Picks {
    /// No pick made yet.
    pub(crate) const fn new() -> Picks {
        Picks {
            spell_statics: OnceLock::new(),
            spend_rules: OnceLock::new(),
        }
    }

    fn slot(&self, reading: Reading) -> &OnceLock<Pick> {
        match reading {
            Reading::SpellStatics => &self.spell_statics,
            Reading::SpendRules => &self.spend_rules,
        }
    }
}

/// The permanents of the battlefield that `object` keeps, each with its abilities (as the layers leave them) that
/// `ability` keeps; one with none kept is left out. A reading passes the same tests every time: the pick is kept with the
/// layers of the state, and worked out afresh while there are none to keep it with (a pass under way).
pub(crate) fn picked(
    state: &GameState,
    reading: Reading,
    object: fn(&GameObject) -> bool,
    ability: fn(&Ability) -> bool,
) -> Cow<'_, [(ObjectId, Vec<Arc<Ability>>)]> {
    let layers: &Layers = state.layers();
    if std::ptr::eq(layers, &raw const EMPTY) {
        return Cow::Owned(pick(state, object, ability));
    }
    Cow::Borrowed(
        layers
            .picks
            .slot(reading)
            .get_or_init(|| pick(state, object, ability)),
    )
}

/// [`picked`] worked out now.
fn pick(state: &GameState, object: fn(&GameObject) -> bool, ability: fn(&Ability) -> bool) -> Pick {
    state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|&id| {
            state.object(id).filter(|holder| object(holder))?;
            let kept: Vec<Arc<Ability>> = abilities_of(state, id)
                .into_iter()
                .map(|(_, body)| body)
                .filter(|body| ability(body))
                .collect();
            (!kept.is_empty()).then_some((id, kept))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    //! Goal: a pick reads what a fresh walk of the battlefield reads, whether the layers derive something or nothing, it
    //! is kept between two events and the event that moves a permanent away drops it with the layers.
    #![allow(clippy::unwrap_used)]
    use mtg_cards::CardDefinition;
    use mtg_core::card::CardType;
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::events::{Event, ZoneCause};
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;

    const ME: PlayerId = PlayerId(0);
    /// Chief Engineer's static ability: it names spells.
    const ENGINEER: &str = r#"{"Static":{"affected":{"Each":["Spell",{"Type":"Artifact"},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":"Convoke"}]}}"#;
    /// Celestial Dawn's rule: mana is spent as another type.
    const DAWN: &str = r#"{"Rule":{"rule":{"R111SpendColorAs":{"who":"You","mana":"White","others_colorless":true}}}}"#;

    fn card(name: &str, ability: Option<&str>) -> Arc<CardDefinition> {
        let card = CardDefinition::new(name).with_type(CardType::Enchantment);
        Arc::new(match ability {
            Some(json) => card.with_rules(serde_json::from_str(json).unwrap()),
            None => card,
        })
    }

    fn read(game: &GameState, reading: Reading) -> Pick {
        let object: fn(&GameObject) -> bool = |_| true;
        let ability: fn(&Ability) -> bool = match reading {
            Reading::SpellStatics => |ability| matches!(ability, Ability::Static { .. }),
            Reading::SpendRules => |ability| matches!(ability, Ability::Rule { .. }),
        };
        let kept = picked(game, reading, object, ability).into_owned();
        assert_eq!(
            names(game, &kept),
            names(game, &pick(game, object, ability))
        );
        kept
    }

    fn names(game: &GameState, pick: &Pick) -> Vec<(String, usize)> {
        pick.iter()
            .map(|(id, abilities)| {
                (
                    game.object(*id).unwrap().card().name.clone(),
                    abilities.len(),
                )
            })
            .collect()
    }

    #[rstest]
    #[case::spell_statics(Reading::SpellStatics, ENGINEER)]
    #[case::spend_rules(Reading::SpendRules, DAWN)]
    fn a_pick_follows_the_battlefield_from_event_to_event(
        #[case] reading: Reading,
        #[case] ability: &str,
    ) {
        let mut game = state(
            vec![vec![], vec![]],
            vec![
                vec![creature("Bear", 2, 2), card("Source", Some(ability))],
                vec![],
            ],
        );
        let source = game
            .objects()
            .find(|o| o.card().name == "Source")
            .unwrap()
            .id();
        assert_eq!(
            names(&game, &read(&game, reading)),
            [("Source".to_owned(), 1)]
        );
        let moved = Event::ZoneChanged {
            object: source,
            from: Zone::Battlefield,
            to: Zone::Graveyard(ME),
            cause: ZoneCause::Destroyed,
        };
        apply_event(&mut game, &moved).unwrap();
        assert_eq!(names(&game, &read(&game, reading)), []);
    }

    #[test]
    fn a_state_with_nothing_to_derive_keeps_its_pick() {
        let game = state(
            vec![vec![], vec![]],
            vec![vec![card("Plain", None)], vec![]],
        );
        let walk = |game| picked(game, Reading::SpendRules, |_| true, |_| true);
        let (first, second) = (walk(&game), walk(&game));
        assert!(
            matches!((&first, &second), (Cow::Borrowed(a), Cow::Borrowed(b)) if std::ptr::eq(*a, *b))
        );
        assert_eq!(names(&game, &first.into_owned()), []);
    }
}
