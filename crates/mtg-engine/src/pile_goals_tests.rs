//! Goal: a graveyard says how far it is for each number of cards, card types or kinds of card that a card of its player
//! asks for, wherever in an ability the number stands, and for the cards of another player that count it as an
//! opponent's or as anyone's; a card in hand is told to its owner alone, a face-down or another
//! player's permanent and a comparison of anything else to nobody; and what is kept of the abilities read has an end,
//! those of games that are over going first.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use rstest::rstest;

use super::{Asked, Known, learn, pile_goals};
use crate::fixtures::setup;
use crate::state::GameState;
use crate::zones::Zone;

const CARDS: &str = r#"{"Count":[{"In":"Graveyard"},{"OwnedBy":"You"}]}"#;
const TYPES: &str = r#"{"CardTypes":[{"OwnedBy":"You"},{"In":"Graveyard"}]}"#;
const SPELLS: &str = r#"{"Count":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"OwnedBy":"You"},{"In":"Graveyard"}]}"#;
const PERMANENTS: &str = r#"{"Count":[{"OwnedBy":"You"},{"AnyOf":[{"Type":"Artifact"},{"Type":"Battle"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"},{"Type":"Planeswalker"}]},{"In":"Graveyard"}]}"#;
const CREATURES: &str = r#"{"Count":[{"Type":"Creature"},{"In":"Graveyard"},{"OwnedBy":"You"}]}"#;
const ON_THE_TABLE: &str = r#"{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#;
const OF_AN_OPPONENT: &str =
    r#"{"Largest":{"who":"Opponents","of":[{"In":"Graveyard"},{"OwnedBy":"You"}]}}"#;
const OF_ANYONE: &str =
    r#"{"Largest":{"who":"EachPlayer","of":[{"In":"Graveyard"},{"OwnedBy":"You"}]}}"#;
const IN_HAND_OF_AN_OPPONENT: &str =
    r#"{"Largest":{"who":"Opponents","of":[{"In":"Hand"},{"OwnedBy":"You"}]}}"#;
const ANY_GRAVEYARD: &str = r#"{"Count":[{"In":"Graveyard"}]}"#;

fn card(name: &str, kind: CardType) -> Arc<CardDefinition> {
    Arc::new(CardDefinition::new(name).with_type(kind))
}

/// An artifact that gains its player life if `amount` compares this way with `need`.
fn asker(amount: &str, op: &str, need: i32) -> Arc<CardDefinition> {
    let rules: Ability = serde_json::from_str(&format!(
        r#"{{"Activated":{{"cost":[],"effects":[{{"If":{{"condition":{{"All":[{{"Compare":{{"left":{amount},"op":"{op}","right":{need}}}}}]}},"then":[{{"GainLife":{{"who":"You","amount":1}}}}]}}}}]}}}}"#
    ))
    .unwrap();
    Arc::new(
        CardDefinition::new("Asker")
            .with_type(CardType::Artifact)
            .with_rules(rules),
    )
}

/// Seat 0 with a creature, a second creature, an instant, a land and an artifact in the graveyard.
fn game(hand: Vec<Arc<CardDefinition>>, table: Vec<Arc<CardDefinition>>) -> GameState {
    let mut setup = setup(vec![hand, vec![]], vec![table, vec![]]);
    setup.players[0].graveyard = [
        ("Bear", CardType::Creature),
        ("Elk", CardType::Creature),
        ("Shock", CardType::Instant),
        ("Plains", CardType::Land),
        ("Mox", CardType::Artifact),
    ]
    .map(|(name, kind)| card(name, kind))
    .to_vec();
    GameState::from_setup(&setup).unwrap()
}

#[rstest]
#[case::threshold(CARDS, 7, "cards", 5)]
#[case::delirium(TYPES, 4, "card types", 4)]
#[case::spell_mastery(SPELLS, 2, "instant or sorcery cards", 1)]
#[case::descend(PERMANENTS, 4, "permanent cards", 4)]
#[case::creatures(CREATURES, 3, "creature cards", 2)]
fn a_number_asked_for_is_told_with_the_count(
    #[case] amount: &str,
    #[case] need: i32,
    #[case] what: &str,
    #[case] have: u32,
) {
    let game = game(
        vec![],
        vec![asker(amount, "Ge", need), asker(amount, "Ge", need)],
    );
    for own in [true, false] {
        let goals = pile_goals(&game, PlayerId(0), |of| own && of == PlayerId(0));
        let [goal] = &goals[..] else {
            panic!("one goal, not {goals:?}");
        };
        assert_eq!((goal.what.as_str(), goal.have), (what, have));
        assert_eq!(goal.need, u32::try_from(need).unwrap());
        assert_eq!(goal.cards, game.zone(Zone::Battlefield));
        assert_eq!(
            pile_goals(&game, PlayerId(1), |of| own && of == PlayerId(1)),
            []
        );
    }
}

#[rstest]
#[case::one_card(CARDS, "Ge", 1)]
#[case::fewer(CARDS, "Lt", 7)]
#[case::permanents_in_play(ON_THE_TABLE, "Ge", 3)]
#[case::an_opponents_hand(IN_HAND_OF_AN_OPPONENT, "Ge", 3)]
#[case::every_graveyard(ANY_GRAVEYARD, "Ge", 7)]
fn any_other_comparison_is_no_goal(#[case] amount: &str, #[case] op: &str, #[case] need: i32) {
    let game = game(vec![], vec![asker(amount, op, need)]);
    assert_eq!(pile_goals(&game, PlayerId(0), |of| of == PlayerId(0)), []);
}

/// Seat 1 asks about the graveyard of seat 0, which holds five cards; seat 0's own cards ask nothing.
#[rstest]
#[case::on_the_table(OF_AN_OPPONENT, false, [Some(5), None], [Some(5), None])]
#[case::in_hand(OF_AN_OPPONENT, true, [None, None], [Some(5), None])]
#[case::of_anyone(OF_ANYONE, false, [Some(5), Some(0)], [Some(5), Some(0)])]
fn a_card_asks_about_the_graveyard_of_another_player(
    #[case] amount: &str,
    #[case] in_hand: bool,
    #[case] read_by_0: [Option<u32>; 2],
    #[case] read_by_1: [Option<u32>; 2],
) {
    let asker = vec![asker(amount, "Ge", 8)];
    let (hand, table) = if in_hand {
        (asker, vec![])
    } else {
        (vec![], asker)
    };
    let mut setup = setup(vec![vec![], hand], vec![vec![], table]);
    setup.players[0].graveyard = vec![card("Elk", CardType::Creature); 5];
    let game = GameState::from_setup(&setup).unwrap();
    for (viewer, wanted) in [read_by_0, read_by_1].into_iter().enumerate() {
        let have = [0, 1].map(|seat| {
            let goals = pile_goals(&game, PlayerId(seat), |of| {
                of == PlayerId::from_index(viewer)
            });
            goals.first().map(|goal| goal.have)
        });
        assert_eq!(have, wanted, "read by {viewer}");
    }
}

#[test]
fn a_card_in_hand_is_told_to_its_owner_alone() {
    let game = game(vec![asker(CARDS, "Ge", 7)], vec![asker(TYPES, "Ge", 4)]);
    let whats = |own| -> Vec<String> {
        pile_goals(&game, PlayerId(0), |of| own && of == PlayerId(0))
            .into_iter()
            .map(|goal| goal.what)
            .collect()
    };
    assert_eq!(whats(true), ["card types", "cards"]);
    assert_eq!(whats(false), ["card types"]);
}

#[test]
fn a_face_down_permanent_tells_nothing() {
    let mut game = game(vec![], vec![asker(CARDS, "Ge", 7)]);
    let id = game.zone(Zone::Battlefield)[0];
    crate::fold::apply_event(
        &mut game,
        &crate::events::Event::TurnedFaceDown {
            object: id,
            player: PlayerId(0),
            horror: false,
        },
    )
    .unwrap();
    assert_eq!(pile_goals(&game, PlayerId(0), |of| of == PlayerId(0)), []);
}

#[rstest]
#[case::every_game_ended(0, 40)]
#[case::some_play_on(3, 40)]
#[case::as_many_play_on_as_fit(8, 40)]
#[case::more_play_on_than_fit(30, 40)]
fn what_is_kept_of_abilities_has_an_end(#[case] in_play: usize, #[case] read: usize) {
    const MOST: usize = 8;
    let nothing: Arc<[Asked]> = Vec::new().into();
    let mut known = Known::default();
    let mut held = Vec::new();
    for at in 0..read {
        let ability = Arc::new(Ability::Keyword(Keyword::Flying));
        learn(&mut known, MOST, &ability, &nothing);
        assert!(known.len() <= MOST);
        assert!(known.contains_key(&(Arc::as_ptr(&ability) as usize)));
        if at < in_play {
            held.push(ability);
        }
        if in_play < MOST {
            let kept = |one: &Arc<Ability>| known.contains_key(&(Arc::as_ptr(one) as usize));
            assert!(held.iter().all(kept), "an ability in play is forgotten");
        }
    }
}
