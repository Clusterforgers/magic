//! Sources of mana that make the same: what one of them makes is worked out once for all (`own_options`).
//!
//! Two sources are alike when nothing a mana option is made from tells them apart: their abilities, their types, whether
//! they can tap and what the rules in play ask of each. An ability that reads its source or the board (a count, a
//! condition, a limit, a counter it removes, another permanent it taps) is never shared, nor a source that chose something.

use std::cell::OnceCell;
use std::ops::Range;
use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::assemble::mana_shape;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;

use super::Tappable;
use crate::ability_reader::abilities_of;
use crate::object::PermanentState;
use crate::r4707_pay_costs::{PaysFor, r4707_sacrifice_barred};
use crate::state::GameState;
use crate::zones::Zone;

/// A source whose options are worked out.
pub(super) struct Source {
    id: ObjectId,
    /// The fingerprint of its card, which rules most others out first.
    card: u64,
    can_tap: bool,
    /// Its options among those found.
    options: Range<usize>,
    /// What its options are made from, read when a second source of the same card comes; `None` when they are its own.
    made_from: OnceCell<Option<MadeFrom>>,
}

impl Source {
    /// The source with its options at `options` among those found.
    pub(super) fn new(source: &Tappable<'_>, options: Range<usize>) -> Self {
        Source {
            id: source.object.id(),
            card: source.object.def_fingerprint,
            can_tap: source.can_tap,
            options,
            made_from: OnceCell::new(),
        }
    }
}

/// Where the options of a source like `source` stand among those found, when one has been seen.
pub(super) fn known(
    state: &GameState,
    player: PlayerId,
    seen: &mut [Source],
    source: &Tappable<'_>,
) -> Option<Range<usize>> {
    let card = source.object.def_fingerprint;
    if source.borrowed.is_some() {
        return None;
    }
    let mut same = seen
        .iter()
        .filter(|one| one.card == card && one.can_tap == source.can_tap)
        .peekable();
    same.peek()?;
    let made_from = MadeFrom::of(state, player, source)?;
    let one = same.find(|one| {
        one.made_from
            .get_or_init(|| {
                let first = Tappable::of(state, player, one.id)?;
                MadeFrom::of(state, player, &first)
            })
            .as_ref()
            == Some(&made_from)
    })?;
    Some(one.options.clone())
}

/// All that the options of a source are made from but the source itself.
#[derive(PartialEq)]
struct MadeFrom {
    abilities: Vec<Arc<Ability>>,
    printed: Vec<mtg_cards::AbilityDef>,
    types: mtg_core::card::CardTypes,
    snow: bool,
    /// The mana and the life the rules in play add to its abilities.
    tax: (ManaCost, u32),
    /// Whether a rule keeps it from being sacrificed for a cost.
    kept: bool,
}

impl MadeFrom {
    /// What the options of `source` are made from, or none when one of them reads more.
    fn of(state: &GameState, player: PlayerId, source: &Tappable<'_>) -> Option<Self> {
        let (id, object) = (source.object.id(), source.object);
        let chose = object
            .permanent()
            .is_none_or(|permanent| PermanentState::chosen(permanent).is_some());
        if chose || source.borrowed.is_some() || crate::r110_sacrifice_tax::any_levies(state) {
            return None;
        }
        debug_assert_eq!(object.zone(), Zone::Battlefield);
        let abilities: Vec<Arc<Ability>> = abilities_of(state, id)
            .into_iter()
            .map(|(_, body)| body)
            .collect();
        // `is_simple` leaves what the mana may be spent on and what spending it does to be asked.
        let plain = abilities
            .iter()
            .filter_map(|body| mana_shape(body))
            .all(|shape| shape.is_simple() && shape.only.is_empty() && shape.when_spent.is_none());
        if !plain {
            return None;
        }
        Some(MadeFrom {
            abilities,
            printed: source.chars.abilities.clone(),
            types: source.chars.types,
            snow: crate::spend::snow_rider(state, id).is_some(),
            tax: (
                crate::activation_kind::mana_modified(state, id, ManaCost::ZERO),
                crate::activation_kind::r5514_mana_life(state, id),
            ),
            kept: r4707_sacrifice_barred(state, player, id, PaysFor::ManaAbility),
        })
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the mana options of a random board (Treasures, creatures, rocks that make more, that choose, that count, that
    //! take counters or cost mana; tapped or not, just arrived or not, with an ability given to them, under a tax or a ban)
    //! are those each source gives when it is asked alone, in the same order, and a hoard of sources alike is worked out once.
    use mtg_cards::CardDefinition;
    use mtg_core::card::CardType;
    use mtg_core::ids::EffectId;
    use proptest::collection::vec;
    use proptest::prelude::*;
    use rstest::rstest;

    use super::super::{ManaOption, own_options};
    use super::*;
    use crate::choose::Target;
    use crate::counters::CountersChanged;
    use crate::effects::{ContinuousEffect, Duration, Modification, Selector};
    use crate::events::Event;
    use crate::fixtures::{creature, setup};
    use crate::fold::apply_event;
    use crate::tokens::TokenCreated;

    const ME: PlayerId = PlayerId(0);

    /// What makes mana on the boards: the type of the permanent and its ability.
    const SOURCES: [(CardType, &str); 9] = [
        (
            CardType::Artifact,
            r#"{"Activated":{"cost":["Tap","SacrificeSelf"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#,
        ),
        (
            CardType::Creature,
            r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Green"]}}}]}}"#,
        ),
        (
            CardType::Artifact,
            r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Colorless","Colorless"]}}}]}}"#,
        ),
        (
            CardType::Land,
            r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Blue"]}}}]}}"#,
        ),
        (
            CardType::Land,
            r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1},"only":[{"Spell":{"multicolored":true}}]}}]}}"#,
        ),
        (
            CardType::Artifact,
            r#"{"Activated":{"cost":["Tap",{"RemoveCounters":{"counter":{"Other":"mining"}}}],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#,
        ),
        (
            CardType::Artifact,
            r#"{"Activated":{"cost":["Tap",{"TapPermanents":{"filter":[{"Type":"Creature"}]}}],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#,
        ),
        (
            CardType::Artifact,
            r#"{"Activated":{"cost":[{"Mana":"{1}"},"Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Blue","Black"]}}}]}}"#,
        ),
        (
            CardType::Creature,
            r#"{"Activated":{"cost":["Tap"],"effects":[{"GainLife":{"who":"You","amount":1}}]}}"#,
        ),
    ];

    /// What lies on the table beside them.
    const RULES: [&str; 4] = [
        r#"{"Keyword":"Vigilance"}"#,
        r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"GrantAbility":{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}}]}}"#,
        r#"{"Static":{"affected":{"Each":[{"Type":"Artifact"}]},"mods":[{"AddType":"Creature"}]}}"#,
        r#"{"Static":{"affected":{"Each":[{"Type":"Land"}]},"mods":["LoseAbilities"]}}"#,
    ];

    fn read<T: serde::de::DeserializeOwned>(text: &str) -> T {
        serde_json::from_str(text).unwrap_or_else(|error| panic!("{error}: {text}"))
    }

    /// One source: which of `SOURCES`, whether it is tapped, whether it just came, and what was done to it.
    type Made = (usize, bool, bool, u8);

    fn board(rule: usize, sources: &[Made]) -> GameState {
        let made = |(kind, ..): &Made| {
            let (card_type, ability) = SOURCES[*kind];
            let card = CardDefinition::new(format!("Source {kind}")).with_type(card_type);
            let card = card.with_rules(read(ability));
            Arc::new(match card_type {
                CardType::Creature => card.with_power_toughness(1, 1),
                _ => card,
            })
        };
        let law = CardDefinition::new("Law")
            .with_type(CardType::Enchantment)
            .with_rules(read(RULES[rule]));
        let old = sources.iter().filter(|(_, _, new, _)| !new).map(made);
        let mine = [Arc::new(law), creature("Bear", 2, 2)]
            .into_iter()
            .chain(old);
        let mut game =
            GameState::from_setup(&setup(vec![vec![], vec![]], vec![mine.collect(), vec![]]))
                .unwrap();
        let mut there: Vec<ObjectId> = game.zone(Zone::Battlefield)[2..].to_vec();
        for (made, one) in sources
            .iter()
            .filter(|(_, _, new, _)| *new)
            .map(|one| (made(one), one))
        {
            there.push(game.next_object());
            let token = Event::TokenCreated(TokenCreated {
                object: game.next_object(),
                copy_of: None,
                back_up: false,
                controller: ME,
                name: made.name.clone(),
                tapped: one.1,
                attacking: None,
                blocking: None,
                definition: made,
            });
            apply_event(&mut game, &token).unwrap();
        }
        let old = sources.iter().filter(|(_, _, new, _)| !new);
        let new = sources.iter().filter(|(_, _, new, _)| *new);
        for (at, (id, (_, tapped, new, done))) in
            (0u64..).zip(there.into_iter().zip(old.chain(new)))
        {
            if *tapped && !new {
                apply_event(&mut game, &Event::PermanentTapped { object: id }).unwrap();
            }
            let on = game.object(id).unwrap().reference();
            let event = match done {
                0 => Event::CountersChanged(CountersChanged {
                    on: Target::Object(on),
                    counter: read(r#"{"Other":"mining"}"#),
                    delta: 2,
                }),
                1 => Event::EffectCreated {
                    effect: Box::new(ContinuousEffect::new(
                        EffectId(at),
                        Selector::Objects(vec![on]),
                        given(),
                        Duration::UntilEndOfTurn,
                        500 + at,
                    )),
                },
                _ => continue,
            };
            apply_event(&mut game, &event).unwrap();
        }
        game
    }

    /// "{T}: Add {R}" given to a permanent.
    fn given() -> Modification {
        let ability =
            r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Red"]}}}]}}"#;
        Modification::GrantAbility(Arc::new(read(ability)))
    }

    /// The options of every source asked alone.
    fn one_by_one(game: &GameState) -> Vec<ManaOption> {
        let here = game.zone(Zone::Battlefield).iter();
        here.filter_map(|id| Tappable::of(game, ME, *id))
            .flat_map(|source| source.alone(game, ME))
            .collect()
    }

    proptest! {
        #[test]
        fn sources_alike_make_what_each_makes_alone(
            rule in 0..RULES.len(),
            sources in vec((0..SOURCES.len(), any::<bool>(), any::<bool>(), 0u8..6), 1..14),
        ) {
            let game = board(rule, &sources);
            prop_assert_eq!(own_options(&game, ME), one_by_one(&game));
        }
    }

    #[rstest]
    #[case::treasures(0, true)]
    #[case::elves(1, true)]
    #[case::mana_with_a_limit_on_what_it_pays(4, false)]
    #[case::a_rock_that_takes_a_counter(5, false)]
    #[case::a_rock_that_taps_a_creature(6, false)]
    fn a_hoard_is_worked_out_once_when_its_ability_reads_nothing(
        #[case] kind: usize,
        #[case] shared: bool,
    ) {
        let game = board(0, &[(kind, false, false, 0); 3]);
        let here: Vec<ObjectId> = game.zone(Zone::Battlefield)[2..].to_vec();
        let first = Tappable::of(&game, ME, here[0]).unwrap();
        let mut seen = vec![Source::new(&first, 0..1)];
        for id in &here[1..] {
            let source = Tappable::of(&game, ME, *id).unwrap();
            assert_eq!(known(&game, ME, &mut seen, &source).is_some(), shared);
        }
        let tapped = board(0, &[(kind, false, false, 0), (kind, true, false, 0)]);
        let here: Vec<ObjectId> = tapped.zone(Zone::Battlefield)[2..].to_vec();
        let of = |id| Tappable::of(&tapped, ME, id).unwrap();
        let mut seen = vec![Source::new(&of(here[0]), 0..1)];
        assert_eq!(known(&tapped, ME, &mut seen, &of(here[1])), None);
    }
}
