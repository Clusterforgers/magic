//! Goal: at tables of two to four seats the question of how a card is cast names every way, face and extra cost the card has where it lies, those that cannot be chosen apart with why and the mana that is short; it is asked while one of several can be chosen, an answer that names a barred one is refused and changes nothing, an extra cost that asks for more modes than have their targets is barred with the target that is missing (CR 700.2a), a card with none to choose is not castable and tells why for each, and a barred option leaves the log of the cast as it is.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::value::Condition;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use mtg_core::mana::ManaCost;
use mtg_engine::PresetPermanent;
use mtg_engine::choose::{ChoiceOption, CostsChoice, OptionChoice};
use mtg_engine::decision::{Answer, DecisionKind, Why};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{cost, forest, free_creature, island, mountain, plains, swamp};
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use super::refusal_detail::{card, in_zone, options, table};

fn lands(colors: &str) -> Vec<PresetPermanent> {
    colors
        .chars()
        .map(|color| match color {
            'W' => plains(),
            'U' => island(),
            'B' => swamp(),
            'R' => mountain(),
            'G' => forest(),
            'c' => free_creature("Bear", 2, 2),
            other => panic!("no permanent {other}"),
        })
        .map(ready)
        .collect()
}

fn holding(players: usize, step: Step, name: &str, mine: &str) -> Driver {
    let hand: Vec<Arc<CardDefinition>> = vec![card(name)];
    let theirs = vec![free_creature("Bear", 2, 2)];
    let lands = lands(mine);
    let scenario = table(players, step, hand, lands, theirs);
    Driver::from_scenario(scenario.battlefield(1, vec![ready(free_creature("Ox", 2, 2))])).unwrap()
}

/// The name a cast of `name` begins with: the whole one of a split card, the front face of another.
fn begins(name: &str) -> &str {
    if name == "Rise // Fall" {
        return name;
    }
    name.split(" // ").next().unwrap()
}

/// Why an option is barred, in one word or the mana that is short.
fn told(why: &Why, short: Option<&ManaCost>) -> String {
    match (short, why) {
        (Some(short), _) => format!("needs {short}"),
        (None, Why::Part { needs }) => needs.clone(),
        (None, Why::Target { needs, .. } | Why::Host { needs, .. }) => format!("no {needs}"),
        (None, Why::Unmet { needs }) => format!("only if {needs}"),
        (None, other) => format!("{other:?}"),
    }
}

fn label(option: &ChoiceOption) -> String {
    match option {
        ChoiceOption::Label(label) => label.clone(),
        other => format!("{other:?}"),
    }
}

/// The lines of the pending question in the order of the card, each barred one as "label: why".
fn lines(driver: &Driver) -> Vec<String> {
    match &driver.decision().unwrap().kind {
        DecisionKind::ChooseOption(asked) => {
            let mut usable = asked.options.iter().map(label);
            (0..asked.options.len() + asked.barred.len())
                .map(
                    |place| match asked.barred.iter().find(|entry| entry.at == place) {
                        Some(entry) => format!(
                            "{}: {}",
                            label(&entry.option),
                            told(&entry.why, entry.short.as_ref())
                        ),
                        None => usable.next().unwrap(),
                    },
                )
                .collect()
        }
        DecisionKind::ChooseCosts(asked) => {
            let mut all: Vec<(usize, String)> = asked
                .optional
                .iter()
                .map(|cost| (cost.index, cost.label.clone()))
                .chain(asked.barred.iter().map(|cost| {
                    let why = told(&cost.why, cost.short.as_ref());
                    (cost.index, format!("{}: {why}", cost.label))
                }))
                .collect();
            all.sort();
            all.into_iter().map(|(_, line)| line).collect()
        }
        other => vec![format!("asks {}", other.name())],
    }
}

#[rstest]
// Extra costs.
#[case::kicker("Torch Slinger", "RRR", &["Kicker {1}{R}: needs {2}"])]
#[case::kicker_one_short("Torch Slinger", "RRRR", &["Kicker {1}{R}: needs {1}"])]
#[case::kicker_paid("Torch Slinger", "RRRRR", &["Kicker {1}{R}"])]
#[case::kicker_in_another_color("Saproling Migration", "GG", &["Kicker {4}: needs {4}"])]
#[case::buyback("Whim of Volrath", "U", &["Buyback {2}: needs {2}"])]
#[case::buyback_paid("Whim of Volrath", "UUU", &["Buyback {2}"])]
#[case::offspring("Pawpatch Recruit", "G", &["Offspring {2}: needs {2}"])]
#[case::multikicker("Skitter of Lizards", "R", &["Multikicker {1}{R}: needs {1}{R}"])]
#[case::bargain("Torch the Tower", "Rc", &["Bargain Sacrifice an artifact, enchantment, or token: Sacrifice an artifact, enchantment, or token"])]
// Ways to cast.
#[case::overload("Cyclonic Rift", "UU", &["Cast for {1}{U}", "Overload {6}{U}: needs {5}"])]
#[case::evoke_alone("Shriekmaw", "BB", &["Cast for {4}{B}: needs {3}", "Evoke {1}{B}"])]
#[case::both_ways("Shriekmaw", "BBBBB", &["Cast for {4}{B}", "Evoke {1}{B}"])]
#[case::dash("Zurgo Bellstriker", "R", &["Cast for {R}", "Dash {1}{R}: needs {1}"])]
#[case::face_down("Nantuko Vigilante", "GGG", &["Cast for {3}{G}: needs {1}", "Cast face down for {3}"])]
#[case::cleave("Dread Fugue", "B", &["Cast for {B}", "Cleave {2}{B}: needs {2}"])]
#[case::spectacle_unmet("Skewer the Critics", "RRR", &["Cast for {2}{R}", "Spectacle {R}: only if an opponent lost life this turn"])]
// Two sides of one card.
#[case::adventure("Aquatic Alchemist // Bubble Up", "UU", &["Aquatic Alchemist {1}{U}", "Bubble Up {2}{U}: needs {1}"])]
#[case::adventure_alone("Virtue of Loyalty // Ardenvale Fealty", "WW", &["Virtue of Loyalty {3}{W}{W}: needs {3}", "Ardenvale Fealty {1}{W}"])]
#[case::split("Rise // Fall", "BR", &["Rise {U}{B}: needs {U}", "Fall {B}{R}"])]
#[case::two_faced("Halvar, God of Battle // Sword of the Realms", "WW", &["Halvar, God of Battle {2}{W}{W}: needs {2}", "Sword of the Realms {1}{W}"])]
fn the_question_names_every_option_and_bars_what_cannot_be_chosen(
    #[values(2, 3, 4)] players: usize,
    #[case] name: &str,
    #[case] mine: &str,
    #[case] wanted: &[&str],
) -> Result<(), ScriptError> {
    let mut driver = holding(players, Step::Main1, name, mine);
    driver.begin_cast(begins(name))?;
    assert_eq!(lines(&driver), wanted);
    Ok(())
}

/// A way of a card that is closed names the condition that would open it.
#[rstest]
#[case::a_commander("Flawless Maneuver", "WWW", "you control a commander")]
#[case::surge(
    "Boulder Salvo",
    "RRRRR",
    "you or a teammate cast another spell this turn"
)]
#[case::another_turn("Force of Despair", "BBB", "it's not your turn")]
#[case::prowl(
    "Knowledge Exploitation",
    "UUUUUUU",
    "a creature of its kind you control dealt combat damage to a player this turn"
)]
#[case::their_search(
    "Archive Trap",
    "UUUUU",
    "an opponent searched their library this turn"
)]
#[case::attackers("Lethargy Trap", "UUUU", "three or more creatures are attacking")]
#[case::their_life("Needlebite Trap", "BBBBBBB", "an opponent gained life this turn")]
#[case::behind_the_price(
    "Blasphemous Edict",
    "BBBBB",
    "there are thirteen or more creatures on the battlefield"
)]
fn a_closed_way_names_its_condition(
    #[values(2, 3, 4)] players: usize,
    #[case] name: &str,
    #[case] mine: &str,
    #[case] needs: &str,
) -> Result<(), ScriptError> {
    let mut driver = holding(players, Step::Main1, name, mine);
    driver.begin_cast(name)?;
    let told = lines(&driver);
    assert!(
        told.len() == 2 && told[1].ends_with(&format!(": only if {needs}")),
        "{told:?}"
    );
    Ok(())
}

/// Every card of the corpus whose free cast sets a condition has words for it, those of the card writer or its own.
#[test]
fn every_condition_of_a_free_cast_has_words() {
    let corpus = mtg_testkit::corpus::corpus().unwrap();
    let mut own = 0;
    let silent: Vec<&str> = corpus
        .names()
        .filter(|name| {
            corpus.card(name).is_ok_and(|card| {
                card.rules.iter().any(|rule| {
                    let Ability::FreeCast {
                        condition: Some(condition),
                        ..
                    } = &**rule
                    else {
                        return false;
                    };
                    let worded = matches!(condition, Condition::Not(_))
                        || mtg_cards::compile::condition_text(condition).is_some();
                    own += usize::from(!worded);
                    !worded && card.printed.other_price_if().is_none()
                })
            })
        })
        .collect();
    assert!(silent.is_empty(), "{silent:?}");
    assert!(own >= 22, "{own} cards speak for themselves");
}

/// The whole cost is told with an extra cost that is short of mana as with one that can be paid.
#[rstest]
#[case::kicker("Torch Slinger", "RRR", &["{2}{R}", "{3}{R}{R}"])]
#[case::kicker_paid("Torch Slinger", "RRRRR", &["{2}{R}", "{3}{R}{R}"])]
#[case::buyback("Whim of Volrath", "U", &["{U}", "{2}{U}"])]
#[case::none_without_the_sacrifice("Torch the Tower", "Rc", &["{R}"])]
fn the_whole_cost_is_told_with_a_barred_cost_too(
    #[values(2, 3, 4)] players: usize,
    #[case] name: &str,
    #[case] mine: &str,
    #[case] wanted: &[&str],
) -> Result<(), ScriptError> {
    let mut driver = holding(players, Step::Main1, name, mine);
    driver.begin_cast(name)?;
    let DecisionKind::ChooseCosts(asked) = &driver.decision()?.kind else {
        panic!("no question of costs");
    };
    let told: Vec<String> = asked
        .totals
        .iter()
        .map(|one| one.mana.to_string())
        .collect();
    assert_eq!(told, wanted);
    Ok(())
}

#[rstest]
#[case::kicker("Torch Slinger", "RRR")]
#[case::buyback("Whim of Volrath", "U")]
#[case::bargain("Torch the Tower", "Rc")]
#[case::overload("Cyclonic Rift", "UU")]
#[case::evoke("Shriekmaw", "BB")]
#[case::adventure("Aquatic Alchemist // Bubble Up", "UU")]
fn a_barred_option_is_refused_and_changes_nothing(
    #[values(2, 3, 4)] players: usize,
    #[case] name: &str,
    #[case] mine: &str,
) -> Result<(), ScriptError> {
    let mut driver = holding(players, Step::Main1, name, mine);
    driver.begin_cast(begins(name))?;
    let before = (driver.decision()?.clone(), driver.state().state_hash());
    let refused = match &before.0.kind {
        DecisionKind::ChooseCosts(asked) => {
            Answer::ChooseCosts(CostsChoice::Costs(vec![asked.barred[0].index]))
        }
        // The place among those that can be chosen: one past the last names none of them.
        DecisionKind::ChooseOption(asked) => {
            assert_ne!(asked.barred, []);
            Answer::ChooseOption(OptionChoice(asked.options.len()))
        }
        other => panic!("not asked how: {}", other.name()),
    };
    assert!(driver.answer(refused).is_err());
    assert_eq!(driver.decision()?, &before.0);
    assert_eq!(driver.state().state_hash(), before.1);
    Ok(())
}

#[rstest]
#[case::two_ways("Shriekmaw", "B", &["Cast for {4}{B}: needs {4}", "Evoke {1}{B}: needs {1}"])]
#[case::two_sides("Rise // Fall", "B", &["Rise {U}{B}: needs {U}", "Fall {B}{R}: needs {R}"])]
#[case::face_down("Nantuko Vigilante", "G", &["Cast for {3}{G}: needs {3}", "Cast face down for {3}: needs {2}"])]
#[case::one_way("Grizzly Bears", "G", &[])]
fn a_card_with_nothing_to_choose_tells_why_for_each(
    #[values(2, 3, 4)] players: usize,
    #[case] name: &str,
    #[case] mine: &str,
    #[case] wanted: &[&str],
) {
    let driver = holding(players, Step::Main1, name, mine);
    let offer = options(&driver);
    assert_eq!(offer.castable, []);
    let id = in_zone(&driver, Zone::Hand(PlayerId(0)), name);
    let entry = offer
        .unplayable
        .iter()
        .find(|entry| entry.card == id)
        .unwrap();
    let told: Vec<String> = entry
        .options
        .iter()
        .map(|option| {
            let why = told(&option.why, option.short.as_ref());
            format!("{}: {why}", label(&option.option))
        })
        .collect();
    assert_eq!(told, wanted);
}

/// The same cast with and without the mana for the other option writes the same events.
#[rstest]
#[case::kicker("Pawpatch Recruit", "G", "GGG")]
#[case::dash("Zurgo Bellstriker", "R", "RR")]
fn the_log_does_not_tell_what_was_barred(
    #[values(2, 3, 4)] players: usize,
    #[case] name: &str,
    #[case] poor: &str,
    #[case] rich: &str,
) -> Result<(), ScriptError> {
    let kinds = |mine: &str| -> Result<Vec<String>, ScriptError> {
        let mut driver = holding(players, Step::Main1, name, mine);
        let start = driver.engine().events().len();
        driver.begin_cast(name)?;
        let plain = match &driver.decision()?.kind {
            DecisionKind::ChooseCosts(_) => Answer::ChooseCosts(CostsChoice::Costs(Vec::new())),
            _ => Answer::ChooseOption(OptionChoice(0)),
        };
        driver.answer(plain)?;
        crate::common::casting::pay(&mut driver)?;
        Ok(driver.engine().events()[start..]
            .iter()
            .map(|event| {
                let told = format!("{event:?}");
                told.split([' ', '(', '{']).next().unwrap().to_owned()
            })
            .collect())
    };
    assert_eq!(kinds(poor)?, kinds(rich)?);
    Ok(())
}

/// Two extra costs that can each be paid: the set of both says whether it can too, and paying it is possible exactly then.
#[rstest]
#[case::neither_with_the_other("Stormscape Battlemage", "UUUUWB", true)]
#[case::one_land_short("Stormscape Battlemage", "UUUUUWB", false)]
#[case::no_white_beside_black("Stormscape Battlemage", "UUUUUB", false)]
#[case::other_colors_paid("Anavolver", "GGGGGUB", false)]
#[case::other_colors_short("Anavolver", "GGGGUB", true)]
fn costs_that_cannot_be_paid_together_say_so(
    #[values(2, 4)] players: usize,
    #[case] name: &str,
    #[case] mine: &str,
    #[case] short: bool,
) -> Result<(), ScriptError> {
    let mut driver = holding(players, Step::Main1, name, mine);
    driver.begin_cast(name)?;
    let DecisionKind::ChooseCosts(asked) = driver.decision()?.kind.clone() else {
        panic!("costs, got {}", driver.decision()?.kind.name());
    };
    for total in &asked.totals {
        assert!(total.costs.len() > 1 || !total.unpaid, "{total:?}");
    }
    let both = asked.totals.iter().find(|total| total.costs.len() == 2);
    assert_eq!(both.is_some_and(|total| total.unpaid), short, "{both:?}");
    Ok(())
}

/// A sorcery for `{X}{G}`, or `{G}` alone, with `kicks` extra costs of `{2}` each and the text "You gain 1 life."
fn kicked_often(kicks: usize, x: bool) -> Arc<CardDefinition> {
    let kick: Ability =
        serde_json::from_str(r#"{"AdditionalCost":{"cost":[{"Mana":"{2}"}]}}"#).unwrap();
    let draw: Ability =
        serde_json::from_str(r#"{"Spell":{"effects":[{"GainLife":{"amount":1}}]}}"#).unwrap();
    let card = CardDefinition::new("Often")
        .with_type(CardType::Sorcery)
        .with_mana_cost(cost(0, &[Color::Green]))
        .with_x_in_cost(u8::from(x))
        .with_rules(draw);
    Arc::new((0..kicks).fold(card, |card, _| card.with_rules(kick.clone())))
}

/// While an X is open the sets that no X pays for are told and no other; among many costs every two are told.
#[rstest]
#[case::an_x_and_one_land_short(2, true, 4, &[(2, 1)], 0)]
#[case::an_x_and_enough(2, true, 5, &[], 0)]
#[case::three_costs_and_an_x(3, true, 5, &[(3, 1)], 0)]
#[case::five_costs_and_no_two(5, false, 4, &[(2, 10)], 6)]
#[case::five_costs_and_any_two(5, false, 5, &[], 16)]
fn costs_that_cannot_be_paid_together_say_so_beside_an_x_and_among_many(
    #[values(2, 4)] players: usize,
    #[case] kicks: usize,
    #[case] x: bool,
    #[case] forests: usize,
    #[case] short: &[(usize, usize)],
    #[case] payable: usize,
) -> Result<(), ScriptError> {
    let hand = vec![kicked_often(kicks, x)];
    let theirs = vec![free_creature("Bear", 2, 2)];
    let mine = lands(&"G".repeat(forests));
    let mut driver = Driver::from_scenario(table(players, Step::Main1, hand, mine, theirs))?;
    driver.begin_cast("Often")?;
    let DecisionKind::ChooseCosts(asked) = driver.decision()?.kind.clone() else {
        panic!("costs, got {}", driver.decision()?.kind.name());
    };
    let mut told: BTreeMap<usize, usize> = BTreeMap::new();
    for total in asked.totals.iter().filter(|total| total.unpaid) {
        *told.entry(total.costs.len()).or_default() += 1;
    }
    let told: Vec<(usize, usize)> = told.into_iter().collect();
    assert_eq!(told, short);
    let paid = asked.totals.iter().filter(|total| !total.unpaid).count();
    assert_eq!(paid, payable);
    Ok(())
}

/// "If this spell's additional cost was paid, choose both instead": the cost stands barred, with the target a mode lacks,
/// until both modes have theirs, and paid it asks for both (CR 601.2b, 700.2a).
#[rstest]
#[case::teamwork_and_nothing_to_return("Atlantis Attacks", "UUUUUUU", &["Blastoderm"], &[], false)]
#[case::teamwork_and_a_ring("Atlantis Attacks", "UUUUUUU", &["Blastoderm"], &["Sol Ring"], true)]
#[case::blight_and_no_creature("Pyrrhic Strike", "WWWc", &[], &["Sol Ring"], false)]
#[case::blight_and_no_artifact("Pyrrhic Strike", "WWWc", &[], &["Serra Avatar"], false)]
#[case::blight_and_both("Pyrrhic Strike", "WWWc", &[], &["Sol Ring", "Serra Avatar"], true)]
fn a_cost_that_asks_for_a_mode_without_a_target_is_barred(
    #[values(2, 4)] players: usize,
    #[case] name: &str,
    #[case] mine: &str,
    #[case] beside: &[&str],
    #[case] theirs: &[&str],
    #[case] both: bool,
) -> Result<(), ScriptError> {
    let mut mine = lands(mine);
    mine.extend(beside.iter().map(|name| ready(card(name))));
    let theirs: Vec<_> = theirs.iter().map(|name| ready(card(name))).collect();
    let scenario = table(players, Step::Main1, vec![card(name)], mine, Vec::new());
    let mut driver = Driver::from_scenario(scenario.battlefield(1, theirs))?;
    driver.begin_cast(name)?;
    let DecisionKind::ChooseCosts(asked) = driver.decision()?.kind.clone() else {
        panic!("costs, got {}", driver.decision()?.kind.name());
    };
    assert_eq!(
        (asked.optional.len(), asked.barred.len()),
        if both { (1, 0) } else { (0, 1) }
    );
    if let Some(barred) = asked.barred.first() {
        assert!(matches!(barred.why, Why::Target { .. }), "{:?}", barred.why);
        let paid = Answer::ChooseCosts(CostsChoice::Costs(vec![barred.index]));
        assert!(driver.answer(paid).is_err());
    }
    let costs = asked.optional.iter().map(|cost| cost.index).collect();
    driver.answer(Answer::ChooseCosts(CostsChoice::Costs(costs)))?;
    let DecisionKind::ChooseMode(modes) = &driver.decision()?.kind else {
        panic!("modes, got {}", driver.decision()?.kind.name());
    };
    let wanted = if both { 2 } else { 1 };
    assert_eq!((modes.min, modes.max), (wanted, wanted));
    assert_eq!(modes.modes.len(), usize::try_from(wanted).unwrap());
    Ok(())
}
