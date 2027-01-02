//! Goal: the triggered mana abilities of the permanents in play join the mana of the tap that triggers them (whose land, whose tap, how many triggers), a pick of any color is a source for each color, using an option adds the bonus in the same batch as the tap, a trigger on a tap for one type of mana fires only on a tap that makes that type (once for {C}{C}), and the ability never triggers onto the stack.
use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use rstest::rstest;

use super::*;
use crate::events::Event;
use crate::fixtures::state;
use crate::fold::apply_event;
use crate::mana_ability::{activation, options};

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

fn land(color: Color) -> Arc<CardDefinition> {
    Arc::new(CardDefinition::basic_land(Some(color)))
}

/// An enchantment with one triggered ability on a tap for mana.
fn trigger(what: &str, by: &str, who: &str, mana: &str) -> Arc<CardDefinition> {
    let json = format!(
        r#"{{"Triggered":{{"when":{{"TappedForMana":{{"what":{what},"by":"{by}"}}}},"effects":[{{"AddMana":{{"who":"{who}","mana":{mana}}}}}]}}}}"#
    );
    Arc::new(
        CardDefinition::new("Mana Trigger")
            .with_type(CardType::Enchantment)
            .with_rules(serde_json::from_str(&json).unwrap()),
    )
}

const LAND: &str = r#"[{"Type":"Land"}]"#;

/// ME has a Forest, a Swamp and the given permanents; FOE has a Forest.
fn board(triggers: Vec<Arc<CardDefinition>>) -> GameState {
    let mut mine = vec![land(Color::Green), land(Color::Black)];
    mine.extend(triggers);
    state(vec![vec![], vec![]], vec![mine, vec![land(Color::Green)]])
}

fn made(state: &GameState, player: PlayerId) -> Vec<Vec<ManaType>> {
    options(state, player)
        .iter()
        .map(ManaOption::made)
        .collect()
}

use ManaType::{Black as B, Green as G};

#[rstest]
#[case::a_land_you_tap(trigger(LAND, "You", "You", r#""OfTapped""#), vec![vec![G, G], vec![B, B]], vec![vec![G]])]
#[case::a_land_any_player_taps(trigger(LAND, "EachPlayer", "Triggering", r#""OfTapped""#), vec![vec![G, G], vec![B, B]], vec![vec![G, G]])]
#[case::only_a_swamp(trigger(r#"[{"Subtype":"Swamp"}]"#, "You", "You", r#"{"Fixed":["Black"]}"#), vec![vec![G], vec![B, B]], vec![vec![G]])]
#[case::an_additional_mana_of_a_type(trigger(LAND, "You", "You", r#"{"Fixed":["Green"]}"#), vec![vec![G, G], vec![B, G]], vec![vec![G]])]
#[case::no_chosen_color(trigger(LAND, "You", "You", r#"{"ChosenColor":1}"#), vec![vec![G], vec![B]], vec![vec![G]])]
fn a_tap_for_mana_makes_the_mana_of_the_triggers_that_fire(
    #[case] trigger: Arc<CardDefinition>,
    #[case] mine: Vec<Vec<ManaType>>,
    #[case] theirs: Vec<Vec<ManaType>>,
) {
    let game = board(vec![trigger]);
    assert_eq!(made(&game, ME), mine);
    assert_eq!(made(&game, FOE), theirs);
}

/// "Whenever you tap a permanent for {X}, add an additional {Y}" with `produced` the type of X and `mana` Y.
fn ep23_for(produced: &str, mana: &str) -> Arc<CardDefinition> {
    let json = format!(
        r#"{{"Triggered":{{"when":{{"TappedForMana":{{"what":[],"by":"You","produced":"{produced}"}}}},"effects":[{{"AddMana":{{"who":"You","mana":{{"Fixed":["{mana}"]}}}}}}]}}}}"#
    );
    Arc::new(
        CardDefinition::new("Monument")
            .with_type(CardType::Artifact)
            .with_rules(serde_json::from_str(&json).unwrap()),
    )
}

/// An artifact with "{T}: Add {C}{C}."
fn ep23_ring() -> Arc<CardDefinition> {
    let json = r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Colorless","Colorless"]}}}]}}"#;
    Arc::new(
        CardDefinition::new("Ring")
            .with_type(CardType::Artifact)
            .with_rules(serde_json::from_str(json).unwrap()),
    )
}

use ManaType::Colorless as C;

#[rstest]
#[case::a_tap_for_green("Green", "Green", vec![vec![G, G], vec![B], vec![C, C]])]
#[case::a_tap_for_colorless_once_for_two("Colorless", "Colorless", vec![vec![G], vec![B], vec![C, C, C]])]
#[case::a_tap_for_a_type_no_one_makes("Red", "Red", vec![vec![G], vec![B], vec![C, C]])]
fn ep23_a_tap_for_one_type_of_mana_fires_only_on_that_type(
    #[case] produced: &str,
    #[case] mana: &str,
    #[case] mine: Vec<Vec<ManaType>>,
) {
    let game = board(vec![ep23_for(produced, mana), ep23_ring()]);
    assert_eq!(made(&game, ME), mine);
    assert_eq!(made(&game, FOE), [vec![G]]);
}

#[test]
fn several_triggers_add_their_mana_one_after_the_other() {
    let game = board(vec![
        trigger(LAND, "You", "You", r#""OfTapped""#),
        trigger(LAND, "You", "You", r#"{"Fixed":["Green"]}"#),
    ]);
    assert_eq!(
        made(&game, ME),
        [vec![G, G, G], vec![B, B, G]],
        "each trigger adds its own mana"
    );
}

#[test]
fn a_pick_of_any_color_is_a_source_for_each_color_with_numbers_of_its_own() {
    let game = board(vec![trigger(LAND, "You", "You", r#"{"AnyColor":1}"#)]);
    let found = options(&game, ME);
    let forest = game.zone(Zone::Battlefield)[0];
    let forest: Vec<&ManaOption> = found.iter().filter(|o| o.source.object == forest).collect();
    assert_eq!(forest.len(), 5);
    let mut numbers: Vec<usize> = forest.iter().map(|o| o.source.ability).collect();
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), 5, "a source for each pick");
    assert!(forest.iter().all(|o| o.source.ability % STRIDE == 0));
    let picked: Vec<ManaType> = forest.iter().map(|o| o.made()[1]).collect();
    assert_eq!(picked, COLORS);
}

#[test]
fn using_a_source_adds_the_bonus_with_the_tap_and_triggers_nothing() {
    let mut game = board(vec![trigger(LAND, "You", "You", r#""OfTapped""#)]);
    let pre = game.clone();
    let option = options(&game, ME).remove(0);
    let events = activation(&game, ME, &option, &[]).unwrap();
    let forest = game.zone(Zone::Battlefield)[0];
    let doubler = game.zone(Zone::Battlefield)[2];
    let added = |source| Event::ManaAdded {
        player: ME,
        mana: G,
        source: Some(source),
        only: Vec::new(),
        lasts: mtg_cards::spend::ManaLasts::Step,
    };
    assert_eq!(
        events,
        [
            Event::PermanentTapped { object: forest },
            added(forest),
            added(doubler)
        ]
    );
    for event in &events {
        apply_event(&mut game, event).unwrap();
    }
    let stacked = crate::triggers::detect(&pre, &events, &game);
    assert!(
        stacked.is_empty(),
        "a mana ability uses no stack: {stacked:?}"
    );
}

#[test]
fn an_ability_that_does_more_than_add_mana_still_triggers_onto_the_stack() {
    let hurting = Arc::new(
        CardDefinition::new("Manabarbs")
            .with_type(CardType::Enchantment)
            .with_rules(
                serde_json::from_str(
                    r#"{"Triggered":{"when":{"TappedForMana":{"what":[{"Type":"Land"}]}},"effects":[{"DealDamage":{"to":"TriggeringPlayer","amount":1}}]}}"#,
                )
                .unwrap(),
            ),
    );
    let mut game = board(vec![hurting]);
    let pre = game.clone();
    let option = options(&game, ME).remove(0);
    let events = activation(&game, ME, &option, &[]).unwrap();
    for event in &events {
        apply_event(&mut game, event).unwrap();
    }
    let stacked = crate::triggers::detect(&pre, &events, &game);
    assert_eq!(stacked.len(), 1, "{stacked:?}");
}

/// A land with "{T}: Add {C}. Spend this mana only on `only`", which with nothing listed is free.
fn workshop(only: &str) -> Arc<CardDefinition> {
    let json = format!(
        r#"{{"Activated":{{"cost":["Tap"],"effects":[{{"AddMana":{{"mana":{{"Fixed":["Colorless"]}},"only":{only}}}}}]}}}}"#
    );
    Arc::new(
        CardDefinition::new("Workshop")
            .with_type(CardType::Land)
            .with_rules(serde_json::from_str(&json).unwrap()),
    )
}

#[rstest]
#[case::without_a_restriction("[]", vec![C, C], 0)]
#[case::with_one(r#"["CumulativeUpkeep"]"#, vec![C], 1)]
fn the_restriction_of_the_tap_does_not_go_with_the_mana_a_trigger_adds(
    #[case] only: &str,
    #[case] own: Vec<ManaType>,
    #[case] apart: usize,
) {
    let game = state(
        vec![vec![], vec![]],
        vec![
            vec![workshop(only), trigger(LAND, "You", "You", r#""OfTapped""#)],
            vec![],
        ],
    );
    let found = options(&game, ME);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].made(), own);
    assert_eq!(found[0].r120_restricted.len(), apart);
    let free = activation(&game, ME, &found[0], &[])
        .unwrap()
        .into_iter()
        .filter(|event| matches!(event, Event::ManaAdded { only, .. } if only.is_empty()))
        .count();
    assert_eq!(free, 2 - apart);
}
