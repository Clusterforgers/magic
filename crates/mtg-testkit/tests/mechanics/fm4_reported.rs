//! Goal: the cards players marked to fix play as their Oracle text and rulings say, at two and four seats with the near misses beside them: Autumn's Veil covers the spells and creatures that come later and only against blue and black spells; Ripples of Potential phases out only what the proliferate gave counters; a pile laid face down is told to its chooser as a number and looked at by the player who separates it; Palantír of Orthanc words the draw as its controller's to the opponent who chooses; and Windfall counts the cards discarded wherever they went.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::ids::ObjectId;
use mtg_engine::Engine;
use mtg_engine::choose::{CardsChoice, ChoiceOption, OptionChoice, Target};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::phasing::is_phased_out;
use mtg_engine::replay;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{creature, forest, free_creature, island, swamp};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready, with_counters};
use rstest::rstest;

use crate::common::{pid, spell};

fn named(name: &str) -> Arc<CardDefinition> {
    card(name).unwrap()
}

/// `card` in this colour.
fn in_color(card: &CardDefinition, color: Color) -> Arc<CardDefinition> {
    Arc::new(
        card.clone()
            .with_color_indicator([color].into_iter().collect()),
    )
}

/// An instant "Answer" of this colour that counters target spell.
fn counterspell(color: Color) -> Arc<CardDefinition> {
    let answer = spell(
        "Answer",
        CardType::Instant,
        r#"[{"what":{"Object":["Spell"]}}]"#,
        r#"[{"Counter":{"what":{"Target":0}}}]"#,
    );
    in_color(&answer, color)
}

/// An instant "Bolt" of this colour that destroys target creature.
fn removal(color: Color) -> Arc<CardDefinition> {
    let bolt = spell(
        "Bolt",
        CardType::Instant,
        r#"[{"what":{"Object":[{"Type":"Creature"}]}}]"#,
        r#"[{"Destroy":{"what":{"Target":0}}}]"#,
    );
    in_color(&bolt, color)
}

/// Every seat holds these cards at the top of its library, the first one highest.
fn libraries(mut scenario: Scenario, seats: usize, top: &[&str]) -> Scenario {
    for seat in 0..seats {
        let mut cards: Vec<_> = top.iter().map(|name| named(name)).collect();
        cards.extend((0..12).map(|_| island()));
        scenario = scenario.library(seat, cards);
    }
    scenario
}

fn settled(driver: &Driver) -> bool {
    driver.state().stack().is_empty()
        && driver
            .decision()
            .is_ok_and(|asked| matches!(asked.kind, DecisionKind::Priority(_)))
}

/// Passes until the stack is empty, answering what `answer` knows and the rest passively.
fn play_out(
    driver: &mut Driver,
    mut answer: impl FnMut(&Driver, &DecisionKind, usize) -> Option<Answer>,
) -> Result<(), ScriptError> {
    for _ in 0..80 {
        if settled(driver) {
            return Ok(());
        }
        let asked = driver.decision()?.clone();
        let given = answer(driver, &asked.kind, asked.player.index())
            .unwrap_or_else(|| Driver::passive_answer(&asked));
        driver.answer(given)?;
    }
    panic!("the scenario did not settle");
}

fn hand(driver: &Driver, seat: usize) -> usize {
    driver.state().zone(Zone::Hand(pid(seat))).len()
}

fn names_in(driver: &Driver, zone: Zone) -> Vec<String> {
    driver
        .state()
        .zone(zone)
        .iter()
        .map(|id| driver.state().object(*id).unwrap().card().name.clone())
        .collect()
}

/// A table after seat 0's Autumn's Veil; the Late creature is cast after it.
fn veiled(seats: usize, answer: Arc<CardDefinition>, veil: bool) -> Result<Driver, ScriptError> {
    let mut driver = Driver::from_scenario(libraries(
        Scenario::new(seats)
            .at(1, 0, Step::Main1)
            .hand(
                0,
                [
                    named("Autumn's Veil"),
                    creature("Late", 0, &[Color::Green], 2, 2),
                ],
            )
            .battlefield(0, [ready(forest()), ready(forest())])
            .battlefield(1, [ready(free_creature("Theirs", 2, 2))])
            .hand(1, [answer]),
        seats,
        &[],
    ))?;
    if veil {
        driver.cast("Autumn's Veil")?;
        play_out(&mut driver, |_, _, _| None)?;
    }
    driver.cast("Late")?;
    Ok(driver)
}

#[rstest]
#[case::blue(Color::Blue, true, true)]
#[case::black(Color::Black, true, true)]
#[case::red(Color::Red, true, false)]
#[case::without_the_veil(Color::Blue, false, false)]
fn autumns_veil_protects_a_spell_cast_after_it_from_blue_and_black_spells(
    #[case] color: Color,
    #[case] veil: bool,
    #[case] resolves: bool,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = veiled(seats, counterspell(color), veil)?;
    while driver.decision()?.player != pid(1) {
        driver.pass()?;
    }
    // It may be aimed at the spell, which then is not countered.
    let on_stack = *driver.state().stack().last().unwrap();
    let late = Target::Object(driver.state().object(on_stack).unwrap().reference());
    driver.cast_at("Answer", &[late])?;
    play_out(&mut driver, |_, _, _| None)?;
    assert_eq!(driver.id_of("Late").is_ok(), resolves);
    Ok(())
}

#[rstest]
#[case::blue(Color::Blue, false)]
#[case::black(Color::Black, false)]
#[case::green(Color::Green, true)]
fn autumns_veil_covers_a_creature_that_enters_after_it(
    #[case] color: Color,
    #[case] legal: bool,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = veiled(seats, removal(color), true)?;
    play_out(&mut driver, |_, _, _| None)?;
    while driver.decision()?.player != pid(1) {
        driver.pass()?;
    }
    let (late, theirs) = (driver.id_of("Late")?, driver.id_of("Theirs")?);
    driver.begin_cast("Bolt")?;
    let DecisionKind::ChooseTargets(options) = &driver.decision()?.kind else {
        panic!("the spell asks for its target");
    };
    let offered = |id: ObjectId| {
        options
            .legal
            .iter()
            .any(|target| matches!(target, Target::Object(object) if object.id == id))
    };
    assert_eq!((offered(late), offered(theirs)), (legal, true));
    Ok(())
}

#[rstest]
#[case::spells("Dense Foliage", None, "Bolt", false)]
#[case::a_blue_spell("Karplusan Strider", Some("Karplusan Strider"), "Bolt", false)]
#[case::an_ability("Dense Foliage", None, "Fireslinger", true)]
fn a_card_being_cast_counts_as_a_spell_for_what_it_may_target(
    #[case] shield: &str,
    #[case] aimed: Option<&str>,
    #[case] by: &str,
    #[case] legal: bool,
) -> Result<(), ScriptError> {
    let aimed = aimed.unwrap_or("Mine");
    let mut driver = Driver::from_scenario(libraries(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .hand(0, [removal(Color::Blue)])
            .battlefield(
                0,
                [
                    ready(free_creature("Mine", 2, 2)),
                    ready(free_creature("Other", 2, 2)),
                    ready(named(shield)),
                    ready(named("Fireslinger")),
                ],
            ),
        2,
        &[],
    ))?;
    let target = driver.id_of(aimed)?;
    let offered = if by == "Bolt" {
        driver.begin_cast(by).is_ok()
    } else {
        driver.begin_activation(by).is_ok()
    };
    let found = offered
        && matches!(
            &driver.decision()?.kind,
            DecisionKind::ChooseTargets(options) if options.legal.iter().any(
                |found| matches!(found, Target::Object(object) if object.id == target)
            )
        );
    assert_eq!(found, legal);
    Ok(())
}

/// Seat 0 plays Ripples of Potential, proliferates the permanents each of `rounds` names (Tekuthal makes it two) and
/// phases out all it is offered: what it was offered and what phased out.
fn ripples(rounds: &[&[&str]]) -> Result<(Vec<String>, Vec<String>), ScriptError> {
    let holds = |name: &str| {
        with_counters(
            ready(free_creature(name, 1, 1)),
            CounterKind::PlusOnePlusOne,
            1,
        )
    };
    let mut mine = vec![holds("One"), holds("Two"), ready(island()), ready(island())];
    if rounds.len() == 2 {
        mine.push(ready(named("Tekuthal, Inquiry Dominus")));
    }
    let scenario = libraries(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .hand(0, [named("Ripples of Potential")])
            .battlefield(0, mine)
            .battlefield(1, [holds("Theirs")]),
        2,
        &[],
    );
    let setup = scenario.setup().unwrap();
    let mut driver = Driver::new(Engine::new(setup.clone()).unwrap())?;
    let creatures = ["One", "Two", "Theirs"].map(|name| (name, driver.id_of(name).unwrap()));
    driver.cast("Ripples of Potential")?;
    let mut offered = Vec::new();
    let mut proliferations = 0;
    play_out(&mut driver, |driver, kind, _| {
        let DecisionKind::ChooseCards(options) = kind else {
            return None;
        };
        let name = |id: &ObjectId| driver.state().object(*id).unwrap().card().name.clone();
        if let Some(wanted) = rounds.get(proliferations) {
            proliferations += 1;
            let chosen = options.from.iter().copied();
            return Some(Answer::ChooseCards(CardsChoice(
                chosen
                    .filter(|id| wanted.contains(&name(id).as_str()))
                    .collect(),
            )));
        }
        offered = options.from.iter().map(name).collect();
        Some(Answer::ChooseCards(CardsChoice(options.from.clone())))
    })?;
    let replayed = replay(&setup, driver.engine().events()).unwrap();
    assert_eq!(replayed.state_hash(), driver.state().state_hash());
    let phased = creatures
        .into_iter()
        .filter(|(_, id)| is_phased_out(driver.state(), *id))
        .map(|(name, _)| name.to_owned())
        .collect();
    Ok((offered, phased))
}

#[rstest]
#[case::one_of_two(&[&["One"] as &[&str]], &["One"])]
#[case::an_opponents_beside_it(&[&["Two", "Theirs"] as &[&str]], &["Two"])]
#[case::none(&[&[] as &[&str]], &[])]
#[case::one_with_each_of_two_proliferations(&[&["One"] as &[&str], &["Two"]], &["One", "Two"])]
#[case::the_same_with_both_proliferations(&[&["One", "Two"] as &[&str], &["One", "Two"]], &["One", "Two"])]
#[case::fewer_with_the_second_proliferation(&[&["One", "Two"] as &[&str], &["Two"]], &["One", "Two"])]
#[case::none_with_the_first_proliferation(&[&[] as &[&str], &["One"]], &["One"])]
#[case::none_with_either_proliferation(&[&[] as &[&str], &[]], &[])]
fn ripples_of_potential_phases_out_only_what_it_gave_counters(
    #[case] rounds: &[&[&str]],
    #[case] out: &[&str],
) -> Result<(), ScriptError> {
    let (offered, phased) = ripples(rounds)?;
    assert_eq!(offered, out);
    assert_eq!(phased, out);
    Ok(())
}

const TOP: [&str; 4] = ["Serra Angel", "Grizzly Bears", "Counterspell", "Sol Ring"];

#[rstest]
#[case::the_face_down_pile(0, &["Grizzly Bears", "Serra Angel"])]
#[case::the_face_up_pile(1, &["Counterspell", "Sol Ring"])]
fn saurons_ransom_tells_its_caster_only_the_size_of_the_face_down_pile(
    #[case] pile: usize,
    #[case] kept: &[&str],
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(libraries(
        Scenario::new(seats)
            .at(1, 0, Step::Main1)
            .hand(0, [named("Sauron's Ransom")])
            .battlefield(0, [ready(island()), ready(swamp()), ready(island())]),
        seats,
        &TOP,
    ))?;
    driver.cast("Sauron's Ransom")?;
    let (mut separators, mut labels) = (Vec::new(), Vec::new());
    play_out(&mut driver, |driver, kind, seat| match kind {
        DecisionKind::ChooseCards(options) if options.from.len() == 4 => {
            separators.push(seat);
            assert!(options.text.contains("face-down pile"), "{}", options.text);
            let state = driver.state();
            assert!(
                options
                    .from
                    .iter()
                    .all(|id| state.is_shown_to(pid(seat), *id))
            );
            assert!(
                options
                    .from
                    .iter()
                    .all(|id| !state.is_shown_to(pid(0), *id))
            );
            Some(Answer::ChooseCards(CardsChoice(
                options
                    .from
                    .iter()
                    .copied()
                    .filter(|id| {
                        let name = &state.object(*id).unwrap().card().name;
                        TOP[..2].contains(&name.as_str())
                    })
                    .collect(),
            )))
        }
        DecisionKind::ChooseOption(options) => {
            assert_eq!(seat, 0);
            labels = options.options.clone();
            Some(Answer::ChooseOption(OptionChoice(pile)))
        }
        _ => None,
    })?;
    assert!(
        matches!(separators[..], [seat] if seat != 0),
        "the opponent separates: {separators:?}"
    );
    let [ChoiceOption::Label(down), ChoiceOption::Label(up)] = labels.as_slice() else {
        panic!("two piles: {labels:?}");
    };
    assert_eq!(down, "Pile 1: 2 face-down cards");
    assert!(
        up.contains("Counterspell") && up.contains("Sol Ring"),
        "{up}"
    );
    let mut held = names_in(&driver, Zone::Hand(pid(0)));
    held.sort();
    assert_eq!(held, kept);
    Ok(())
}

#[rstest]
#[case::they_let_it_draw(0, 1, 20)]
#[case::they_do_not(1, 0, 15)]
fn palantir_of_orthanc_asks_the_opponent_about_its_controllers_draw(
    #[case] option: usize,
    #[case] drawn: usize,
    #[case] life: i32,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(libraries(
        Scenario::new(2)
            .at(1, 0, Step::Main2)
            .battlefield(0, [ready(named("Palantír of Orthanc"))]),
        2,
        &["Serra Angel"],
    ))?;
    let mut labels = Vec::new();
    for _ in 0..40 {
        let asked = driver.decision()?.clone();
        let answer = match &asked.kind {
            DecisionKind::ChooseOption(options) => {
                assert_eq!(asked.player, pid(1));
                labels = options.options.clone();
                Answer::ChooseOption(OptionChoice(option))
            }
            _ => Driver::passive_answer(&asked),
        };
        driver.answer(answer)?;
        if !labels.is_empty() {
            break;
        }
    }
    assert_eq!(
        labels,
        [
            ChoiceOption::Label("Palantír of Orthanc's controller draws a card".to_owned()),
            ChoiceOption::Label(
                "Palantír of Orthanc's controller mills a card, then you lose life equal to the total mana value of those cards"
                    .to_owned()
            ),
        ]
    );
    assert_eq!(hand(&driver, 0), drawn);
    assert_eq!(driver.state().player(pid(1)).unwrap().life(), life);
    Ok(())
}

/// Seat 0 holds `wheel` and one card, the others two, three and four; each draws the greatest number discarded.
#[rstest]
fn a_wheel_draws_the_greatest_number_discarded_wherever_the_cards_went(
    #[values("Windfall", "Whispering Madness")] wheel: &str,
    #[values(2, 4)] seats: usize,
    #[values(false, true)] exiled: bool,
) -> Result<(), ScriptError> {
    let mut mine: Vec<_> = (0..2)
        .flat_map(|_| [ready(island()), ready(swamp())])
        .collect();
    if exiled {
        mine.push(ready(named("Rest in Peace")));
    }
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .hand(0, [named(wheel), forest()])
        .battlefield(0, mine);
    for seat in 1..seats {
        scenario = scenario.hand(seat, (0..=seat).map(|_| forest()).collect::<Vec<_>>());
    }
    let mut driver = Driver::from_scenario(libraries(scenario, seats, &[]))?;
    driver.cast(wheel)?;
    play_out(&mut driver, |_, _, _| None)?;
    for seat in 0..seats {
        assert_eq!(hand(&driver, seat), seats, "seat {seat}");
    }
    Ok(())
}
