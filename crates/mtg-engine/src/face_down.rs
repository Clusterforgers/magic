//! Face-down spells and permanents (CR 708): the characteristics the rules give them, how a card comes to lie face down
//! and what turning it face up costs.
//!
//! A face-down object keeps its card (`GameObject::whole_card`); the object reads as the characteristics below
//! (`GameObject::card`), so the layers, the abilities, the copy rules and the views need no other rule for it.

use std::sync::{Arc, LazyLock};

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::cost::Cost;
use mtg_cards::keyword::Keyword;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_core::mana::{ManaCost, ManaSymbol};

use crate::ability_reader::printed_rules;
use crate::characteristics::cant_be_turned_face_up;
use crate::object::FaceDown;
use crate::parts::{Kind, Part};
use crate::price::Price;
use crate::state::GameState;
use crate::zones::Zone;

/// The mana a card is cast face down for: {3} (CR 702.37c, 702.168a).
pub(crate) fn cast_cost() -> ManaCost {
    ManaCost::from_symbols([ManaSymbol::Generic(3)])
}

/// The state with the card `id` lying as it does once it is cast face down, for what asks about the spell to be cast
/// (CR 708.4).
pub(crate) fn laid_down(state: &GameState, id: ObjectId) -> Option<GameState> {
    let mut view = state.clone();
    let card = view.objects.get_mut(&id)?;
    card.face_down = Some(FaceDown::cast_as(&card.def));
    Some(view)
}

/// A 2/2 creature with no name, mana cost, colour or subtype and no abilities (CR 708.2a); `ward` gives it ward {2}.
fn creature(ward_wanted: bool) -> CardDefinition {
    let two = ManaCost::from_symbols([ManaSymbol::Generic(2)]);
    let ward = Ability::Keyword(Keyword::Ward(Cost::mana(mtg_cards::mana::ManaCostX::new(
        0, two,
    ))));
    let mut shown = CardDefinition {
        rules: if ward_wanted {
            vec![Arc::new(ward)]
        } else {
            Vec::new()
        },
        ..CardDefinition::new("")
    };
    shown.types.insert(CardType::Creature);
    shown.power = Some(2);
    shown.toughness = Some(2);
    shown
}

static MORPH: LazyLock<CardDefinition> = LazyLock::new(|| creature(false));
static DISGUISE: LazyLock<CardDefinition> = LazyLock::new(|| creature(true));
static R6701_HORROR: LazyLock<CardDefinition> = LazyLock::new(|| {
    let mut shown = creature(false);
    shown
        .subtypes
        .push(mtg_core::card::Subtype("Horror".into()));
    shown
});

impl FaceDown {
    /// The characteristics a spell or permanent that lies face down this way has (CR 708.2a), or `None` for a card that
    /// keeps its own, like a foretold or hidden card in exile.
    pub(crate) fn characteristics(self) -> Option<&'static CardDefinition> {
        match self {
            FaceDown::Foretold { .. }
            | FaceDown::Hideaway { .. }
            | FaceDown::Held { .. }
            | FaceDown::Sealed { .. }
            | FaceDown::Attraction
            | FaceDown::Contraption
            // The object holds what the effect listed (`GameObject::r6008_listed`).
            | FaceDown::R6008Listed => None,
            FaceDown::Morph | FaceDown::Manifest | FaceDown::R6008Masked => Some(&MORPH),
            FaceDown::Disguise | FaceDown::Cloak => Some(&DISGUISE),
            FaceDown::R6701Horror => Some(&R6701_HORROR),
        }
    }

    /// Whether the characteristics of an object that lies face down this way are public: every seat reads the face-down
    /// creature (a 2/2, or what an effect listed) and only the card behind it is hidden.
    pub fn shows_characteristics(self) -> bool {
        self == FaceDown::R6008Listed || self.characteristics().is_some()
    }

    /// Whether an effect put the card onto the battlefield face down (manifest, cloak), so it is turned face up for its mana
    /// cost when it is a creature card, and not a spell cast face down.
    pub(crate) fn is_put_face_down_by_an_effect(self) -> bool {
        matches!(self, FaceDown::Manifest | FaceDown::Cloak)
    }

    /// How the card with this definition lies when it is cast face down: with ward {2} for a card with disguise.
    pub(crate) fn cast_as(card: &CardDefinition) -> FaceDown {
        let disguise = printed_rules(card)
            .any(|rules| matches!(&**rules, Ability::Keyword(Keyword::Disguise(_))));
        if disguise {
            FaceDown::Disguise
        } else {
            FaceDown::Morph
        }
    }
}

/// The mana of the cheapest way to turn the face-down permanent `id` face up and whether it is a megamorph's.
#[cfg(test)]
pub(crate) fn turn_up_cost(state: &GameState, id: ObjectId) -> Option<(ManaCost, bool)> {
    turn_ups(state, id)
        .into_iter()
        .min_by_key(|up| up.mana.mana_value())
        .map(|up| (up.mana, up.megamorph))
}

/// What turning a face-down permanent face up costs (CR 702.37e, 702.168d).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TurnUp {
    /// The mana of the cost.
    pub(crate) mana: ManaCost,
    /// The parts paid besides mana, in the order the cost prints them ("Morph—Discard a card").
    pub(crate) parts: Vec<Part>,
    /// Whether it is a megamorph's, whose permanent gets a +1/+1 counter (CR 702.37b).
    pub(crate) megamorph: bool,
    /// Whether it is a morph or megamorph cost, which changes of morph costs change.
    pub(crate) morph: bool,
    /// Whether it is a disguise cost.
    pub(crate) disguise: bool,
    /// The `{X}` symbols of the cost, whose X is announced as it is paid ("Morph {X}{X}{R}").
    pub(crate) x: u32,
}

/// The ways to turn the face-down permanent `id` face up: its morph, megamorph or disguise cost, if it would have that
/// ability face up (CR 702.37e, 702.168d), then the mana cost of a manifested or cloaked creature card, an {X} in it
/// counting as 0 (CR 701.40a). Two ways that take the same are one. None for a permanent that is not face down, has no
/// such cost or is held down by an effect ("can't be turned face up").
pub(crate) fn turn_ups(state: &GameState, id: ObjectId) -> Vec<TurnUp> {
    let Some(object) = state.object(id) else {
        return Vec::new();
    };
    let Some(how) = object.face_down() else {
        return Vec::new();
    };
    if object.zone() != Zone::Battlefield
        || !how.shows_characteristics()
        || cant_be_turned_face_up(state, id)
    {
        return Vec::new();
    }
    let card = object.whole_card();
    let mut ways: Vec<TurnUp> = keyword_cost(card)
        .filter(|_| crate::mp6_turn_up::keeps_its_keyword(state, id))
        .map(|(mut printed, price)| {
            // "This cost is reduced by {1} for each instant and sorcery card in your graveyard."
            let payer = (
                crate::characteristics::controller_of_object(state, object),
                id,
                None,
            );
            printed.mana = crate::c11a_less::c11a_own(state, payer, &price, printed.mana, None);
            if printed.morph {
                printed.mana = crate::activation_kind::r402_morph_modified(state, id, printed.mana);
            }
            printed
        })
        .into_iter()
        .collect();
    let natural = how
        .is_put_face_down_by_an_effect()
        .then(|| object.own_card())
        .filter(|own| own.types.contains(&CardType::Creature))
        .and_then(|own| own.mana_cost.clone())
        .map(|mana| TurnUp {
            mana,
            parts: Vec::new(),
            megamorph: false,
            morph: false,
            disguise: false,
            x: 0,
        });
    ways.extend(natural.filter(|natural| {
        !ways.iter().any(|way| {
            way.mana == natural.mana && way.parts.is_empty() && !way.megamorph && way.x == 0
        })
    }));
    ways
}

/// The morph, megamorph or disguise cost of `card` when the engine pays it: mana, `{X}` and fixed parts, and nothing
/// that taps, untaps, moves or unattaches the source. The price beside it has the changes the cost prints of itself.
fn keyword_cost(card: &CardDefinition) -> Option<(TurnUp, Price)> {
    printed_rules(card).find_map(|rules| {
        let (cost, megamorph, morph) = match &**rules {
            Ability::Keyword(Keyword::Morph(cost)) => (cost, false, true),
            Ability::Keyword(Keyword::Disguise(cost)) => (cost, false, false),
            Ability::Keyword(Keyword::Megamorph(cost)) => (cost, true, true),
            _ => return None,
        };
        let price = Price::announced(cost).ok()?;
        if price.tap
            || price.untap
            || price.moves_source()
            || price.has_waterbend()
            || !price.parts.iter().all(turns_up)
        {
            return None;
        }
        let way = TurnUp {
            mana: price.mana.clone().unwrap_or_default(),
            parts: price.parts.clone(),
            megamorph,
            morph,
            disguise: !morph,
            x: price.x,
        };
        Some((way, price))
    })
}

/// Whether a turn-up cost may have `part`: a fixed one that needs no announced ability. Tapping creatures for a total
/// power is checked against an ability's needs, and a creature has no host to unattach from, so neither is one.
fn turns_up(part: &Part) -> bool {
    match part {
        Part::Pick(pick) => !matches!(pick.kind, Kind::TapPower),
        Part::Unattach | Part::X(_) | Part::Among { .. } => false,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a face-down object (morph, disguise, manifest, cloak) reads as the 2/2 creature of CR 708.2a (no name, cost, colour, other type or ability, ward {2} for a disguise or a cloak) through the layers, keeps its card for turning it face up, is copied as that 2/2 and not as its card, is looked at by its controller alone, and costs its morph, megamorph or disguise cost in mana to turn face up, or for a manifested or cloaked creature card its mana cost.
    use mtg_cards::definition::CardDefinition;
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::characteristics::characteristics;
    use crate::copies::copiable_values;
    use crate::fixtures::state;
    use crate::keywords::keywords_of;
    use crate::object::GameObject;

    fn mana(text: &str) -> Cost {
        Cost::mana(text.parse().unwrap())
    }

    /// A red 4/4 flyer with the given keyword for turning it face up, on seat 0's battlefield face down this way.
    fn lies(kind: FaceDown, keyword: Keyword) -> (GameState, ObjectId) {
        let mut def = CardDefinition::new("Sky Whale")
            .with_type(CardType::Creature)
            .with_type(CardType::Artifact)
            .with_power_toughness(4, 4);
        def.mana_cost = Some(ManaCost::parse("{3}{R}{R}").unwrap());
        let def = CardDefinition {
            rules: vec![
                Arc::new(Ability::Keyword(Keyword::Flying)),
                Arc::new(Ability::Keyword(keyword)),
            ],
            ..def
        };
        let mut game = state(vec![vec![], vec![]], vec![vec![Arc::new(def)], vec![]]);
        let id = game
            .objects()
            .find(|object| object.whole_card().name == "Sky Whale")
            .map(GameObject::id)
            .unwrap();
        game.objects.get_mut(&id).unwrap().face_down = Some(kind);
        game.layers.reset();
        (game, id)
    }

    /// Disguise {5}{R} whose cost changes by {1} so many times.
    fn changed(change: &str, times: u32) -> Keyword {
        serde_json::from_str(&format!(
            r#"{{"Disguise":[{{"Mana":"{{5}}{{R}}"}},{{"Changed":{{"change":"{change}","mana":"{{1}}","per":{times}}}}}]}}"#
        ))
        .unwrap()
    }

    #[rstest]
    #[case::morph(FaceDown::Morph, false)]
    #[case::disguise(FaceDown::Disguise, true)]
    #[case::manifest(FaceDown::Manifest, false)]
    #[case::cloak(FaceDown::Cloak, true)]
    fn a_face_down_creature_is_a_nameless_colourless_2_2_with_no_abilities_but_a_disguises_ward(
        #[case] kind: FaceDown,
        #[case] ward: bool,
    ) {
        let (game, id) = lies(kind, Keyword::Morph(mana("{2}{R}")));
        let chars = characteristics(&game, id).unwrap();
        assert_eq!(game.object(id).unwrap().card().name, "");
        assert!(chars.types.contains(CardType::Creature));
        assert!(
            !chars.types.contains(CardType::Artifact),
            "the card is an artifact creature"
        );
        assert_eq!((chars.power, chars.toughness), (Some(2), Some(2)));
        assert!(chars.colors.is_empty() && chars.subtypes.is_empty());
        assert!(game.object(id).unwrap().card().mana_cost.is_none());
        let keywords = keywords_of(&game, id);
        assert_eq!(keywords.len(), usize::from(ward));
        assert!(
            keywords
                .iter()
                .all(|keyword| matches!(keyword, Keyword::Ward(_)))
        );
        // The card is still there, for the player who turns it face up.
        assert_eq!(game.object(id).unwrap().whole_card().name, "Sky Whale");
    }

    #[test]
    fn a_copy_of_a_face_down_creature_copies_the_2_2_and_not_the_card() {
        let (game, id) = lies(FaceDown::Morph, Keyword::Morph(mana("{2}{R}")));
        let reference = game.object(id).unwrap().reference();
        let values = copiable_values(&game, reference, None).unwrap();
        assert_eq!(values.name, "");
        assert_eq!((values.power, values.toughness), (Some(2), Some(2)));
        assert_eq!(printed_rules(&values).count(), 0);
    }

    #[test]
    fn a_face_down_creature_that_has_left_is_copied_as_the_2_2_it_was() {
        let (mut game, id) = lies(FaceDown::Disguise, Keyword::Disguise(mana("{R}")));
        let shot = crate::snapshot::snapshot(&game, id).unwrap();
        let reference = shot.reference();
        let died = crate::events::Event::ZoneChanged {
            object: id,
            from: Zone::Battlefield,
            to: Zone::Graveyard(PlayerId::from_index(0)),
            cause: crate::events::ZoneCause::Destroyed,
        };
        crate::fold::apply_event(&mut game, &died).unwrap();
        assert_eq!(
            game.object(id).unwrap().face_down(),
            None,
            "its card is shown"
        );
        let values = copiable_values(&game, reference, Some(&shot)).unwrap();
        assert_eq!(values.name, "");
        assert_eq!((values.power, values.toughness), (Some(2), Some(2)));
    }

    #[rstest]
    #[case::the_controller(0, true)]
    #[case::an_opponent(1, false)]
    #[case::a_spectator(7, false)]
    fn only_the_controller_looks_at_a_face_down_creature(
        #[case] viewer: usize,
        #[case] looks: bool,
    ) {
        let (game, id) = lies(FaceDown::Morph, Keyword::Morph(mana("{2}{R}")));
        assert_eq!(game.may_look_at(PlayerId::from_index(viewer), id), looks);
    }

    #[rstest]
    #[case::morph(Keyword::Morph(mana("{2}{R}")), Some(("{2}{R}", false)))]
    #[case::megamorph(Keyword::Megamorph(mana("{1}{R}")), Some(("{1}{R}", true)))]
    #[case::disguise(Keyword::Disguise(mana("{R}")), Some(("{R}", false)))]
    #[case::a_disguise_reduced_twice(changed("Reduce", 2), Some(("{3}{R}", false)))]
    #[case::a_disguise_reduced_past_its_generic_mana(changed("Reduce", 9), Some(("{R}", false)))]
    #[case::a_disguise_reduced_by_nothing(changed("Reduce", 0), Some(("{5}{R}", false)))]
    #[case::a_disguise_that_costs_more(changed("Increase", 1), Some(("{6}{R}", false)))]
    #[case::a_morph_cost_with_an_x_is_its_mana_beside_x(Keyword::Morph(mana("{X}{R}")), Some(("{R}", false)))]
    #[case::no_such_keyword(Keyword::Flying, None)]
    fn turning_a_card_face_up_costs_its_keyword_cost_in_mana(
        #[case] keyword: Keyword,
        #[case] expected: Option<(&str, bool)>,
    ) {
        let (game, id) = lies(FaceDown::Morph, keyword);
        let cost = turn_up_cost(&game, id);
        let expected: Option<(ManaCost, bool)> =
            expected.map(|(cost, megamorph)| (ManaCost::parse(cost).unwrap(), megamorph));
        assert_eq!(cost, expected);
    }

    #[rstest]
    #[case::its_mana_cost(FaceDown::Manifest, Keyword::Flying, Some(("{3}{R}{R}", false)))]
    #[case::cloaked_for_its_mana_cost(FaceDown::Cloak, Keyword::Flying, Some(("{3}{R}{R}", false)))]
    #[case::a_cheaper_morph_cost(FaceDown::Manifest, Keyword::Morph(mana("{2}{R}")), Some(("{2}{R}", false)))]
    #[case::a_dearer_morph_cost(FaceDown::Manifest, Keyword::Morph(mana("{4}{R}{R}")), Some(("{3}{R}{R}", false)))]
    #[case::a_megamorph_cost(FaceDown::Cloak, Keyword::Megamorph(mana("{1}{R}")), Some(("{1}{R}", true)))]
    #[case::a_disguise_cost(FaceDown::Cloak, Keyword::Disguise(mana("{R}")), Some(("{R}", false)))]
    #[case::a_morph_cost_with_an_x_counts_without_it(FaceDown::Manifest, Keyword::Morph(mana("{X}{R}")), Some(("{R}", false)))]
    #[case::a_spell_cast_face_down_has_no_mana_cost_to_pay(FaceDown::Morph, Keyword::Flying, None)]
    #[case::a_disguise_cast_face_down_has_no_mana_cost_to_pay(
        FaceDown::Disguise,
        Keyword::Flying,
        None
    )]
    fn a_manifested_or_cloaked_creature_card_is_turned_face_up_for_its_mana_cost_or_its_keyword_cost(
        #[case] kind: FaceDown,
        #[case] keyword: Keyword,
        #[case] expected: Option<(&str, bool)>,
    ) {
        let (game, id) = lies(kind, keyword);
        let expected: Option<(ManaCost, bool)> =
            expected.map(|(cost, megamorph)| (ManaCost::parse(cost).unwrap(), megamorph));
        assert_eq!(turn_up_cost(&game, id), expected);
    }

    #[rstest]
    #[case::a_morph(FaceDown::Morph, Keyword::Morph(mana("{2}{R}")))]
    #[case::a_disguise(FaceDown::Disguise, Keyword::Disguise(mana("{R}")))]
    #[case::a_manifested_creature_card(FaceDown::Manifest, Keyword::Flying)]
    #[case::a_cloaked_creature_card(FaceDown::Cloak, Keyword::Flying)]
    fn an_effect_that_says_it_can_t_be_turned_face_up_leaves_no_way_to_turn_it_up_until_it_ends(
        #[case] kind: FaceDown,
        #[case] keyword: Keyword,
    ) {
        use crate::effects::{ContinuousEffect, Duration, Modification, Selector};
        let (mut game, id) = lies(kind, keyword);
        assert!(turn_up_cost(&game, id).is_some());
        let on = Selector::Objects(vec![game.object(id).unwrap().reference()]);
        let held = ContinuousEffect::new(
            mtg_core::ids::EffectId(0),
            on,
            Modification::CantBeTurnedFaceUp,
            Duration::Forever,
            9,
        );
        game.effects.push(held);
        game.layers.reset();
        assert_eq!(turn_up_cost(&game, id), None);
        game.effects.clear();
        game.layers.reset();
        assert!(turn_up_cost(&game, id).is_some(), "the effect ended");
    }

    #[rstest]
    #[case::an_artifact_that_is_no_creature(CardType::Artifact)]
    #[case::a_land(CardType::Land)]
    #[case::a_sorcery(CardType::Sorcery)]
    fn a_manifested_card_that_is_no_creature_card_is_never_turned_face_up(
        #[case] kind: CardType,
        #[values(FaceDown::Manifest, FaceDown::Cloak)] how: FaceDown,
    ) {
        let mut def = CardDefinition::new("Plain Thing").with_type(kind);
        def.mana_cost = Some(ManaCost::parse("{2}").unwrap());
        let mut game = state(vec![vec![], vec![]], vec![vec![Arc::new(def)], vec![]]);
        let id = game.zone(Zone::Battlefield)[0];
        game.objects.get_mut(&id).unwrap().face_down = Some(how);
        assert_eq!(turn_up_cost(&game, id), None);
    }

    #[test]
    fn a_face_up_permanent_and_a_foretold_card_are_not_turned_face_up() {
        let (mut game, id) = lies(FaceDown::Morph, Keyword::Morph(mana("{1}")));
        game.objects.get_mut(&id).unwrap().face_down = Some(FaceDown::Foretold { turn: 1 });
        assert_eq!(turn_up_cost(&game, id), None);
        game.objects.get_mut(&id).unwrap().face_down = None;
        assert_eq!(turn_up_cost(&game, id), None);
        assert_eq!(characteristics(&game, id).unwrap().colors.iter().count(), 1);
    }
}
