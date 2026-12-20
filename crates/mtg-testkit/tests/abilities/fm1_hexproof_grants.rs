//! Goal: a static that gives hexproof keeps the opponents' spells off exactly what it names: "You, planeswalkers you control, and other creatures you control have hexproof." (Shalai, Voice of Plenty) covers its controller, their planeswalkers and their other creatures but not itself, and "hexproof from monocolored" with +2/+2 (Dragonfire Blade) stops a one-color spell but not a colorless or a two-color one; the controller's own spells target them all, at two and four seats.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::color::Color::{self, Blue, Green, Red, White};
use mtg_core::ids::PlayerId;
use mtg_engine::characteristics::characteristics;
use mtg_engine::choose::Target;
use mtg_engine::decision::DecisionKind;
use mtg_testkit::cards::{cost, creature, free_creature};
use mtg_testkit::corpus::card;
use mtg_testkit::loyalty_cards::pyre_walker;
use mtg_testkit::scenario::attached_to;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

/// Shalai's static as the compiler reads it.
const SHALAI: &str = r#"{"Static":{"affected":{"Union":["You",{"Each":[{"Type":"Planeswalker"},{"ControlledBy":"You"}]},{"Each":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]}]},"mods":[{"AddKeyword":"Hexproof"}]}}"#;

/// A free instant of `colors` that deals 1 damage to any target.
fn ping(name: &str, colors: &[Color]) -> Arc<CardDefinition> {
    let bolt = mtg_testkit::cards::burn(name, 1);
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(0, &[]))
            .with_color_indicator(colors.iter().copied().collect())
            .with_rules(bolt.rules[0].as_ref().clone()),
    )
}

/// The targets `seat` may choose for its spell `spell`, cast at its first priority, then put back.
fn legal_targets(
    driver: &mut Driver,
    seat: usize,
    spell: &str,
) -> Result<Vec<Target>, ScriptError> {
    while driver.decision()?.player != PlayerId::from_index(seat) {
        driver.pass()?;
    }
    driver.begin_cast(spell)?;
    let DecisionKind::ChooseTargets(options) = &driver.decision()?.kind else {
        panic!("{spell} asks for its target");
    };
    let legal = options.legal.clone();
    driver.cancel_targets()?;
    Ok(legal)
}

#[rstest]
fn shalai_keeps_the_opponents_off_its_controller_their_planeswalkers_and_other_creatures(
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let shalai = Arc::new(
        (*free_creature("Shalai", 3, 4))
            .clone()
            .with_rules(serde_json::from_str::<Ability>(SHALAI).unwrap()),
    );
    let mut scenario = Scenario::new(seats)
        .battlefield(
            0,
            [
                ready(shalai),
                ready(free_creature("Bear", 2, 2)),
                ready(pyre_walker().unwrap()),
            ],
        )
        .hand(0, [ping("Mine", &[Red])]);
    for seat in 1..seats {
        scenario = scenario
            .battlefield(seat, [ready(free_creature(&format!("Rival {seat}"), 2, 2))])
            .hand(seat, [ping(&format!("Theirs {seat}"), &[Red])]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    let covered = [
        driver.target_player(0),
        driver.target_named("Bear")?,
        driver.target_named("Pyre Walker")?,
    ];
    let shalai = driver.target_named("Shalai")?;
    let mine = legal_targets(&mut driver, 0, "Mine")?;
    assert!(covered.iter().all(|target| mine.contains(target)));
    for seat in 1..seats {
        let theirs = legal_targets(&mut driver, seat, &format!("Theirs {seat}"))?;
        assert!(
            covered.iter().all(|target| !theirs.contains(target)),
            "seat {seat}"
        );
        assert!(theirs.contains(&shalai), "seat {seat}");
        assert!(theirs.contains(&driver.target_player(seat)));
    }
    Ok(())
}

#[rstest]
#[case::one_color(&[Red], false)]
#[case::colorless(&[], true)]
#[case::two_colors(&[Red, Green], true)]
fn the_blade_s_creature_has_hexproof_from_monocolored(
    #[values(2, 4)] seats: usize,
    #[values(&[][..], &[White][..], &[White, Blue][..])] own: &[Color],
    #[case] colors: &[Color],
    #[case] targetable: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(seats)
            .battlefield(
                0,
                [
                    ready(creature("Mount", 0, own, 1, 1)),
                    attached_to(ready(card("Dragonfire Blade").unwrap()), 0, 0),
                ],
            )
            .hand(1, [ping("Spark", colors)])
            .hand(0, [ping("Own", colors)]),
    )?;
    let id = driver.id_of("Mount")?;
    let chars = characteristics(driver.state(), id).unwrap();
    assert_eq!((chars.power, chars.toughness), (Some(3), Some(3)));
    let mount = driver.target_named("Mount")?;
    assert!(legal_targets(&mut driver, 0, "Own")?.contains(&mount));
    assert_eq!(
        legal_targets(&mut driver, 1, "Spark")?.contains(&mount),
        targetable
    );
    Ok(())
}
