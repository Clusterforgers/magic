//! What the abilities a card prints can do away from the battlefield, read once as an object is made from the card: the
//! cheap checks that let trigger detection, replacement gathering and the characteristics of a card outside the
//! battlefield pass over a card with nothing there to find (`docs/performance.md`, Profile).

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_core::ids::ObjectId;

use crate::ability_reader::{added_by, rules_of_every_face, works_anywhere, works_elsewhere};
use crate::l292_haunt::works_in_exile_too;
use crate::object::{GameObject, ObjectKind};
use crate::state::GameState;
use crate::zones::Zone;

/// What the abilities a card prints on any of its faces, and those its printed keywords add, can do. An object takes
/// them from its card as it is made, and the card of an object never changes, so they hold for its whole life.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct CardFacts {
    /// One of them works from a zone other than the battlefield, or from anywhere (`ability_reader::works_in`).
    elsewhere: bool,
    /// One of them is a characteristic-defining ability (CR 604.3), which works in every zone.
    defines: bool,
    /// One it prints is a static ability that works from a zone other than the battlefield, or from anywhere.
    pub(crate) applies_elsewhere: bool,
    /// One it prints may be a way to cast it: a cost of its own, or a keyword that is not known to be none.
    ways: bool,
    /// One it prints may set who controls a permanent (`control_watch`).
    sets_controller: bool,
    /// One it prints keeps a permanent a copy of another object (`copies::r707_static`).
    keeps_copy: bool,
}

impl CardFacts {
    /// The facts of a card with this definition.
    pub(crate) fn of(definition: &CardDefinition) -> CardFacts {
        let mut facts = CardFacts {
            sets_controller: crate::control_watch::may_set(definition),
            ..CardFacts::default()
        };
        for rules in rules_of_every_face(definition) {
            facts.note(rules);
            facts.applies_elsewhere |=
                matches!(**rules, Ability::Static { .. }) && beyond_the_battlefield(rules);
            facts.ways |= match &**rules {
                Ability::Keyword(keyword) => !is_no_way(keyword),
                Ability::AltCast { .. } | Ability::FreeCast { .. } => true,
                _ => false,
            };
            if let Ability::Keyword(keyword) = &**rules {
                added_by(keyword).iter().for_each(|added| facts.note(added));
            }
        }
        facts
    }

    fn note(&mut self, ability: &Ability) {
        self.elsewhere |= beyond_the_battlefield(ability);
        self.defines |= matches!(ability, Ability::Static { defining: true, .. });
        self.keeps_copy |= matches!(ability, Ability::Static { mods, .. }
            if crate::copies::keeps(mods));
    }

    /// Whether an ability it prints may set who controls a permanent.
    pub(crate) const fn sets_controller(self) -> bool {
        self.sets_controller
    }

    /// Whether an ability it prints keeps a permanent a copy of another object.
    pub(crate) const fn keeps_copy(self) -> bool {
        self.keeps_copy
    }
}

/// Whether `keyword` says nothing about how its card is cast; one not named here may.
const fn is_no_way(keyword: &Keyword) -> bool {
    matches!(
        keyword,
        Keyword::Flash
            | Keyword::Flying
            | Keyword::Reach
            | Keyword::FirstStrike
            | Keyword::DoubleStrike
            | Keyword::Deathtouch
            | Keyword::Trample
            | Keyword::Lifelink
            | Keyword::Vigilance
            | Keyword::Haste
            | Keyword::Menace
            | Keyword::Defender
            | Keyword::Indestructible
            | Keyword::Hexproof
            | Keyword::Prowess
            | Keyword::Convoke
            | Keyword::Ward(_)
            | Keyword::Equip(_)
            | Keyword::Cycling(_)
    )
}

/// Whether a card prints no way to cast it but for its mana cost, and nothing marks this object as one that has another.
pub(crate) fn prints_no_way(object: &GameObject) -> bool {
    as_printed(object)
        && object.kind() == ObjectKind::Card
        && object.card_counters.is_empty()
        && !object.facts.ways
}

/// Whether `ability` works from a zone other than the battlefield, or from anywhere.
pub(crate) fn beyond_the_battlefield(ability: &Ability) -> bool {
    works_elsewhere(ability) || works_anywhere(ability) || works_in_exile_too(ability)
}

/// Whether `object`, which is not on the battlefield, may print a static ability that works where it is: a pass over the
/// layers reads the abilities of these alone (`layers::statics_elsewhere`).
pub(crate) fn may_apply_elsewhere(object: &GameObject) -> bool {
    !as_printed(object) || object.facts.applies_elsewhere
}

/// Whether the abilities of `object` are the ones its card prints with those its keywords add, read as the facts were:
/// no permanent (whose copy effect, merge or doors make another card of it), no face-down card (whose face-down
/// characteristics stand in for the card) and no spell cast another way, which carries that way's riders.
fn as_printed(object: &GameObject) -> bool {
    object.permanent.is_none() && object.face_down.is_none() && object.cast_way().is_none()
}

/// The objects whose abilities may work where they are, in id order: every permanent, and each card elsewhere that may
/// have an ability that works in the zone it is in, one its card prints or its keywords add or one an effect or a static
/// ability gave it (`ability_reader::provided_here`, which the layers hold). Replacement gathering and trigger detection
/// read these for every event instead of every object of the game (`GameState::working_objects`).
pub(crate) fn working(state: &GameState) -> Vec<ObjectId> {
    let mut held = state.layers().held_ids().peekable();
    let mut found = Vec::new();
    for object in state.objects() {
        let id = object.id();
        while held.next_if(|held| *held < id).is_some() {}
        let layered = held.next_if_eq(&id).is_some();
        if may_work(object, layered) {
            found.push(id);
        }
    }
    found
}

/// Whether the abilities of `object`, of which the layers hold something when `layered`, may work where it is.
fn may_work(object: &GameObject, layered: bool) -> bool {
    let may = layered
        || object.zone() == Zone::Battlefield
        || !as_printed(object)
        || object.facts.elsewhere;
    may && object.kind() != ObjectKind::Ability
}

/// [`working`], made from the list `kept` from before some events that changed the objects `changed` alone (in id order).
pub(crate) fn working_but_for(
    state: &GameState,
    kept: &[ObjectId],
    changed: &[ObjectId],
) -> Vec<ObjectId> {
    let mut found = Vec::with_capacity(kept.len() + changed.len());
    found.extend_from_slice(kept);
    for id in changed {
        let works = state
            .object(*id)
            .is_some_and(|object| may_work(object, state.layers().get(*id).is_some()));
        match found.binary_search(id) {
            Ok(at) if !works => {
                found.remove(at);
            }
            Err(at) if works => found.insert(at, *id),
            _ => {}
        }
    }
    found
}

/// The objects `kept` lists that do not work or that it leaves out, each with its zone; for debug builds.
pub(crate) fn differs(state: &GameState, kept: &[ObjectId]) -> Vec<(String, Zone, bool)> {
    let now = working(state);
    (state.objects())
        .filter(|object| kept.contains(&object.id()) != now.contains(&object.id()))
        .map(|object| {
            let works = now.contains(&object.id());
            (object.card().name.clone(), object.zone(), works)
        })
        .collect()
}

/// Whether `object` may have a characteristic-defining ability (`layers::outside`).
pub(crate) fn may_define(object: &GameObject) -> bool {
    !as_printed(object) || object.facts.defines
}

#[cfg(test)]
mod tests {
    //! Goal: the facts of a card name the abilities that work outside the battlefield, the characteristic-defining ones
    //! and the ways to cast it, on every face and among those its keywords add, and an object whose card says none of
    //! them is passed over only while it reads its abilities from that card.
    use std::sync::Arc;

    use mtg_core::ids::{ObjectId, PlayerId};
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::zones::Zone;

    fn card(rules: Vec<Ability>) -> CardDefinition {
        CardDefinition {
            rules: rules.into_iter().map(Arc::new).collect(),
            ..Arc::unwrap_or_clone(creature("Card", 2, 2))
        }
    }

    #[rstest]
    #[case::vanilla(vec![], (false, false))]
    #[case::flying(vec![Ability::Keyword(Keyword::Flying)], (false, false))]
    #[case::cycling(vec![Ability::Keyword(Keyword::Cycling(mtg_cards::cost::Cost::default()))], (true, false))]
    fn facts_of_printed_rules(#[case] rules: Vec<Ability>, #[case] facts: (bool, bool)) {
        let read = CardFacts::of(&card(rules));
        assert_eq!((read.elsewhere, read.defines), facts);
    }

    #[rstest]
    #[case::of_the_battlefield(
        r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}]}}"#,
        false
    )]
    #[case::of_a_hand(
        r#"{"Static":{"affected":"This","mods":[{"AddKeyword":"Flash"}],"from":"Hand"}}"#,
        true
    )]
    #[case::of_a_graveyard(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"from":"Graveyard"}}"#, true)]
    #[case::of_exile(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"from":"Exile"}}"#, true)]
    #[case::no_static(r#"{"Keyword":"Haste"}"#, false)]
    fn a_card_passed_over_has_no_static_that_works_where_it_is(
        #[case] ability: &str,
        #[case] wanted: bool,
    ) {
        let rules: Ability = serde_json::from_str(ability).unwrap();
        let of = |zone| {
            GameObject::new(
                ObjectId(900),
                PlayerId(0),
                Arc::new(card(vec![rules.clone()])),
                zone,
            )
        };
        assert_eq!(may_apply_elsewhere(&of(Zone::Exile)), wanted);
        for zone in [
            Zone::Hand(PlayerId(0)),
            Zone::Graveyard(PlayerId(0)),
            Zone::Exile,
        ] {
            let object = of(zone);
            let applies = crate::ability_reader::working_here(&object)
                .any(|(_, rules)| matches!(**rules, Ability::Static { .. }));
            assert!(!applies || may_apply_elsewhere(&object), "{zone:?}");
        }
    }

    #[rstest]
    #[case::vanilla(vec![], true)]
    #[case::plain_keywords(vec![Ability::Keyword(Keyword::Flying), Ability::Keyword(Keyword::Haste)], true)]
    #[case::cycling_is_no_cast(vec![Ability::Keyword(Keyword::Cycling(mtg_cards::cost::Cost::default()))], true)]
    #[case::a_keyword_not_named(vec![Ability::Keyword(Keyword::Rebound)], false)]
    #[case::a_free_cast(vec![Ability::FreeCast { condition: None, cost: None }], false)]
    fn a_card_that_may_print_a_way_is_never_passed_over(
        #[case] rules: Vec<Ability>,
        #[case] none: bool,
    ) {
        let object = |definition| {
            GameObject::new(
                ObjectId(900),
                PlayerId(0),
                Arc::new(definition),
                Zone::Graveyard(PlayerId(0)),
            )
        };
        assert_eq!(prints_no_way(&object(card(rules.clone()))), none);
        let mut two = card(Vec::new());
        two.faces = vec![card(Vec::new()), card(rules)];
        assert_eq!(prints_no_way(&object(two)), none);
        let mut marked = object(card(Vec::new()));
        marked
            .card_counters
            .insert(mtg_cards::value::CounterKind::Other("time".into()), 1);
        assert!(!prints_no_way(&marked));
    }

    #[test]
    fn a_face_counts_as_the_card() {
        let mut whole = card(Vec::new());
        whole.faces = vec![
            card(Vec::new()),
            card(vec![Ability::Keyword(Keyword::Cycling(
                mtg_cards::cost::Cost::default(),
            ))]),
        ];
        assert!(CardFacts::of(&whole).elsewhere);
    }

    #[test]
    fn only_a_card_read_as_printed_is_passed_over() {
        let mut game = state(vec![Vec::new(), Vec::new()], vec![Vec::new(), Vec::new()]);
        let id = ObjectId(900);
        let mut object = GameObject::new(
            id,
            PlayerId(0),
            Arc::new(card(Vec::new())),
            Zone::Hand(PlayerId(0)),
        );
        assert!(!may_define(&object));
        game.objects.insert(id, object.clone());
        assert!(!working(&game).contains(&id));
        object.face_down = Some(crate::object::FaceDown::Foretold { turn: 1 });
        assert!(may_define(&object));
        game.objects.insert(id, object);
        game.layers.reset();
        assert!(working(&game).contains(&id));
        assert_eq!(*game.working_objects(), *working(&game));
    }
}
