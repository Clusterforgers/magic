//! Goal: every line a player reads of a card is in the card's words: an ability, a mode and a stack line whose words the writer lacks show the printed line that belongs to them and never their place; a question says what happens to what is chosen; a trigger that asks for its targets before it is on the stack has its text and clause; and none of these words names a card its seat may not see.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::compile::compile;
use mtg_cards::effect::{Effect, branches};
use mtg_cards::support::{Caps, PrintedCard, PrintedFace};
use mtg_cards::{CardDefinition, assemble};
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::choose::{CardsChoice, OptionChoice, Target, TargetChoice};
use mtg_engine::zones::Zone;
use mtg_engine::{Answer, DecisionKind};
use mtg_protocol::asking::may_question;
use mtg_protocol::{AskingView, ObjectView};
use mtg_testkit::cards::{bear, forest, free_creature, island, mountain, swamp};
use mtg_testkit::trigger_cards::{trigger, when};
use mtg_testkit::{Driver, Scenario, corpus, ready};
use rstest::rstest;
use serde_json::{Value, json};

/// A free card with the rules the compiler reads from `text`, as the server loads it.
pub(crate) fn card(name: &str, type_line: &str, text: &str) -> Arc<CardDefinition> {
    let creature = type_line.contains("Creature");
    let printed = PrintedCard {
        oracle_id: format!("oracle-{name}"),
        name: name.to_owned(),
        faces: vec![PrintedFace {
            name: name.to_owned(),
            mana_cost: "{0}".to_owned(),
            type_line: type_line.to_owned(),
            oracle_text: text.to_owned(),
            power: creature.then(|| "2".to_owned()),
            toughness: creature.then(|| "2".to_owned()),
            ..PrintedFace::default()
        }],
        ..PrintedCard::default()
    };
    let rules = compile(&printed).card;
    assert!(rules.is_some(), "{name} compiles");
    Arc::new(assemble(&printed, rules.as_ref(), &Caps::everything()).definition)
}

/// Passes priority until a decision that is not priority waits.
fn pass_to_question(driver: &mut Driver) {
    for _ in 0..12 {
        if !matches!(driver.decision().unwrap().kind, DecisionKind::Priority(_)) {
            return;
        }
        driver.pass().unwrap();
    }
    panic!("no question came");
}

/// What asks the pending decision, as its seat sees it in the game.
fn asking(driver: &Driver) -> AskingView {
    let decision = driver.decision().unwrap();
    AskingView::in_game(driver.engine(), decision.player, decision).expect("something asks")
}

/// The words the clause of `asking` marks.
fn marked(asking: &AskingView) -> Option<String> {
    let (start, end) = asking.clause?;
    let units: Vec<u16> = asking.text.as_deref()?.encode_utf16().collect();
    String::from_utf16(&units[start as usize..end as usize]).ok()
}

#[rstest]
#[case::cards_put_back(
    "Draw three cards, then put two cards from your hand on top of your library in any order.",
    "Put two cards from your hand on top of your library in any order."
)]
#[case::a_sacrifice(
    "Each player sacrifices a creature of their choice.",
    "Sacrifice a creature."
)]
fn a_question_for_cards_says_what_happens_to_them(#[case] text: &str, #[case] question: &str) {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .library(0, vec![forest(); 8])
            .battlefield(0, [ready(bear()), ready(free_creature("Cub", 1, 1))])
            .hand(0, [card("Asker", "Sorcery", text), bear(), forest()]),
    )
    .unwrap();
    driver.cast("Asker").unwrap();
    pass_to_question(&mut driver);
    let own = match &driver.decision().unwrap().kind {
        DecisionKind::ChooseCards(options) => options.text.clone(),
        other => panic!("{other:?}"),
    };
    // The decision's own words stand where they say as much.
    assert_eq!(asking(&driver).question.unwrap_or(own), question);
}

#[rstest]
#[case::destroy("destroy target creature.", "Destroy target creature.")]
#[case::damage(
    "~ deals 2 damage to target creature.",
    "Deal 2 damage to target creature."
)]
#[case::bounce(
    "return target creature to its owner's hand.",
    "Return target creature to its owner's hand."
)]
fn a_trigger_has_its_words_before_it_is_on_the_stack(
    #[case] effect: &str,
    #[case] question: &str,
    #[values(2, 4)] seats: usize,
) {
    let text = format!("When Herald enters, {}", effect.replace('~', "Herald"));
    let mut driver = Driver::from_scenario(
        Scenario::new(seats)
            .battlefield(1, [ready(bear()), ready(free_creature("Cub", 1, 1))])
            .hand(0, [card("Herald", "Creature — Bird", &text)]),
    )
    .unwrap();
    driver.cast("Herald").unwrap();
    pass_to_question(&mut driver);
    assert!(matches!(
        driver.decision().unwrap().kind,
        DecisionKind::ChooseTargets(_)
    ));
    assert!(driver.state().stack().is_empty(), "it is not there yet");
    let asking = asking(&driver);
    assert_eq!(asking.name, "Herald");
    assert_eq!(asking.question.as_deref(), Some(question));
    assert_eq!(marked(&asking).as_deref(), Some("target creature"));
    assert!(asking.text.unwrap().contains("Herald enters"));
}

#[rstest]
#[case::draw("draw a card", "Draw a card")]
#[case::life("gain 2 life", "Gain 2 life")]
#[case::long("put a +1/+1 counter on each creature you control", "Put")]
fn a_may_is_answered_with_the_verb_of_its_clause(#[case] offer: &str, #[case] yes: &str) {
    let text = format!("When Herald enters, you may {offer}.");
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .library(0, vec![forest(); 4])
            .battlefield(0, [ready(bear())])
            .hand(0, [card("Herald", "Creature — Bird", &text)]),
    )
    .unwrap();
    driver.cast("Herald").unwrap();
    pass_to_question(&mut driver);
    let own = match &driver.decision().unwrap().kind {
        DecisionKind::YesNo(options) => options.text.clone(),
        other => panic!("{other:?}"),
    };
    let asking = asking(&driver);
    assert_eq!(asking.yes.as_deref(), Some(yes));
    let question = asking.question.unwrap_or(own).to_lowercase();
    assert_eq!(question, format!("{offer}?"));
}

#[test]
fn a_card_discovered_is_cast_or_put_into_the_hand() {
    let finder = card("Finder", "Sorcery", "Discover 5.");
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .library(0, vec![free_creature("Found", 2, 2); 4])
            .hand(0, [finder]),
    )
    .unwrap();
    driver.cast("Finder").unwrap();
    pass_to_question(&mut driver);
    let asking = asking(&driver);
    assert_eq!(asking.yes.as_deref(), Some("Cast it"));
    assert_eq!(asking.no.as_deref(), Some("Put it into your hand"));
}

#[rstest]
#[case::the_thing_or_not(None, Some("Draw a card"), None)]
#[case::two_things(Some(("On top", "Under")), Some("On top"), Some("Under"))]
fn a_no_that_does_something_has_words_of_its_own(
    #[case] either: Option<(&'static str, &'static str)>,
    #[case] yes: Option<&str>,
    #[case] no: Option<&str>,
) {
    let herald = card(
        "Herald",
        "Creature — Bird",
        "When Herald enters, you may draw a card.",
    );
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .library(0, vec![forest(); 4])
            .hand(0, [herald]),
    )
    .unwrap();
    driver.cast("Herald").unwrap();
    pass_to_question(&mut driver);
    let mut decision = driver.decision().unwrap().clone();
    let DecisionKind::YesNo(options) = &mut decision.kind else {
        panic!("{:?}", decision.kind);
    };
    options.either = either;
    let asking = AskingView::of(driver.state(), decision.player, &decision).unwrap();
    assert_eq!((asking.yes.as_deref(), asking.no.as_deref()), (yes, no));
}

#[rstest]
#[case::creature("Enchant creature", "Enchant target creature.")]
#[case::your_creature("Enchant creature you control", "Enchant target creature you control.")]
fn an_aura_being_cast_says_that_it_enchants(#[case] line: &str, #[case] question: &str) {
    let text = format!("{line}\nEnchanted creature gets +1/+1.");
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .battlefield(0, [ready(bear()), ready(free_creature("Cub", 1, 1))])
            .hand(0, [card("Mantle", "Enchantment — Aura", &text)]),
    )
    .unwrap();
    driver.begin_cast("Mantle").unwrap();
    let asking = asking(&driver);
    assert_eq!(asking.text.as_deref(), Some(question));
    assert_eq!(asking.question.as_deref(), Some(question));
}

#[rstest]
#[case::adventure(
    "Murderous Rider",
    "Swift End",
    "Destroy target creature or planeswalker."
)]
#[case::another("Bonecrusher Giant", "Stomp", "Deal 2 damage to any target.")]
fn a_spell_of_two_faces_asks_as_the_face_it_is_cast_as(
    #[case] name: &str,
    #[case] face: &str,
    #[case] question: &str,
) {
    let mut lands: Vec<_> = (0..4).map(|_| ready(swamp())).collect();
    lands.extend((0..4).map(|_| ready(mountain())));
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .battlefield(0, lands)
            .battlefield(1, [ready(bear())])
            .hand(0, [corpus::card(name).unwrap()]),
    )
    .unwrap();
    driver.begin_cast(name).unwrap();
    let DecisionKind::ChooseOption(options) = &driver.decision().unwrap().kind else {
        panic!("the face is asked first");
    };
    let at = options
        .options
        .iter()
        .position(|option| format!("{option:?}").contains(face))
        .unwrap();
    driver
        .answer(Answer::ChooseOption(OptionChoice(at)))
        .unwrap();
    let asking = asking(&driver);
    assert_eq!(asking.name, face);
    assert_eq!(asking.question.as_deref(), Some(question));
}

#[rstest]
#[case::with_a_counter("Hunter's Edge")]
#[case::with_a_bonus("Clear Shot")]
fn the_second_target_is_asked_for_with_the_name_of_the_first(#[case] spell: &str) {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .battlefield(0, vec![ready(forest()); 4])
            .battlefield(0, [ready(bear()), ready(free_creature("Cub", 1, 1))])
            .battlefield(1, [ready(free_creature("Ox", 1, 4)), ready(bear())])
            .hand(0, [corpus::card(spell).unwrap()]),
    )
    .unwrap();
    driver.begin_cast(spell).unwrap();
    let first = driver
        .state()
        .zone(Zone::Battlefield)
        .iter()
        .find_map(|id| {
            let object = driver.state().object(*id)?;
            (object.owner() == PlayerId(0) && object.card().name == bear().name)
                .then(|| Target::Object(object.reference()))
        })
        .unwrap();
    driver
        .answer(Answer::ChooseTargets(TargetChoice::Targets(vec![first])))
        .unwrap();
    let name = bear().name.clone();
    assert_eq!(
        asking(&driver).question,
        Some(format!(
            "{name} deals damage equal to its power to target creature you don't control."
        ))
    );
}

/// How many abilities of `card` know the line they were printed as.
fn known(card: &CardDefinition) -> usize {
    (0..card.rules.len())
        .filter(|&index| card.printed_line(&card.rules[index]).is_some())
        .count()
}

#[rstest]
#[case::two_abilities(
    "{1}: Target creature gets +1/+1 until end of turn.\n{2}: Draw a card.",
    2
)]
#[case::with_a_keyword("Flying\n{T}: You gain 1 life.\n{3}: Draw a card.", 2)]
#[case::with_a_trigger("When Herald enters, draw a card.\n{3}: You gain 1 life.", 2)]
fn each_ability_knows_the_printed_line_it_was_read_from(#[case] text: &str, #[case] lines: usize) {
    let card = card("Herald", "Creature — Bird", text);
    assert!(known(&card) >= lines, "{:?}", card.printed);
    for ability in &card.rules {
        let Some(line) = card.printed_line(ability) else {
            continue;
        };
        assert!(text.lines().any(|one| one == line.text), "{}", line.text);
        // The line is the ability's own: an activated one has its cost, a trigger its event.
        if ability.targets().is_empty() && matches!(ability.effects(), [Effect::Draw { .. }]) {
            assert!(line.text.contains("raw a card"), "{}", line.text);
        }
    }
}

#[test]
fn a_line_never_says_its_place() {
    let table = [
        (
            "{1}: Target creature gets +1/+1 until end of turn.\n{2}: Draw a card.",
            "Artifact",
        ),
        (
            "Flying\n{T}: You gain 1 life.\n{3}: Draw a card.",
            "Creature — Bird",
        ),
        ("{T}: Add {G}.\n{1}, {T}: Add {R} or {W}.", "Land"),
    ];
    for (text, type_line) in table {
        let driver = Driver::from_scenario(
            Scenario::new(2).battlefield(0, [ready(card("Asker", type_line, text))]),
        )
        .unwrap();
        let id = driver.id_of("Asker").unwrap();
        for viewer in [PlayerId(0), PlayerId(1)] {
            let view = ObjectView::of(driver.state(), viewer, id).unwrap();
            assert_ne!(view.activated.len(), 0);
            for line in &view.activated {
                assert!(!line.unworded, "{}", line.effect);
                assert!(!line.effect.contains("bility 1"), "{}", line.effect);
            }
        }
    }
}

#[rstest]
fn the_words_of_a_question_name_no_hidden_card(#[values(2, 3, 4)] seats: usize) {
    // The library and the other hands hold names no question may say.
    let secret = |seat: usize| {
        (0..4)
            .map(|at| free_creature(&format!("Secret{seat}x{at}"), 1, 1))
            .collect::<Vec<_>>()
    };
    for text in [
        "Look at the top two cards of your library. Put one of them into your hand and the other on the bottom of your library.",
        "Target opponent discards a card.",
        "Each player discards a card.",
        "Scry 2, then draw a card.",
    ] {
        let mut scenario = Scenario::new(seats).hand(0, [card("Asker", "Sorcery", text)]);
        for seat in 0..seats {
            scenario = scenario.library(seat, secret(seat));
        }
        for seat in 1..seats {
            scenario = scenario.hand(seat, secret(seat + 10));
        }
        let mut driver = Driver::from_scenario(scenario).unwrap();
        let _ = driver.cast("Asker");
        for _ in 0..24 {
            let decision = driver.decision().unwrap().clone();
            if let Some(asking) = AskingView::in_game(driver.engine(), decision.player, &decision) {
                let said = [asking.text, asking.question, asking.yes, Some(asking.name)];
                for words in said.into_iter().flatten() {
                    assert!(!words.contains("Secret"), "{words}");
                }
            }
            if driver.answer_passively().is_err() {
                break;
            }
        }
    }
}

#[rstest]
#[case::a_card(json!([{"May": {"effects": [{"Draw": {}}]}}]), "Let them draw")]
#[case::cards(json!([{"Draw": {"count": 2}}]), "Let them draw")]
#[case::a_life_loss(json!([{"LoseLife": {"who": "Triggering", "amount": 3}}]), "Lose 3 life")]
fn a_refused_payment_says_what_then_happens(
    #[case] unpaid: Value,
    #[case] refusal: &str,
    #[values(2, 4)] seats: usize,
) {
    let toll = json!([{"Pay": {"who": "Triggering", "cost": "{1}", "unpaid": unpaid}}]);
    let toll = trigger(
        when::opponent_casts(),
        serde_json::from_value(toll).unwrap(),
    );
    let toll = CardDefinition::new("Toll")
        .with_type(CardType::Enchantment)
        .with_rules(toll);
    let mut driver = Driver::from_scenario(
        Scenario::new(seats)
            .battlefield(1, [ready(Arc::new(toll))])
            .battlefield(0, vec![ready(mountain()); 3])
            .hand(0, [free_creature("Cub", 1, 1)]),
    )
    .unwrap();
    driver.cast("Cub").unwrap();
    pass_to_question(&mut driver);
    let asked = asking(&driver);
    assert_eq!(asked.no.as_deref(), Some(refusal));
    assert!(asked.yes.is_some_and(|yes| yes.starts_with("Pay")));
    assert_eq!(asked.piles, [] as [mtg_protocol::PileView; 0]);
}

#[test]
fn a_choice_between_two_piles_names_the_opponents_part_and_shows_the_cards_of_each() {
    let mut driver = Driver::from_scenario(
        Scenario::new(4)
            .library(0, vec![forest(); 8])
            .battlefield(0, vec![ready(island()); 4])
            .hand(0, [corpus::card("Fact or Fiction").unwrap()]),
    )
    .unwrap();
    driver.cast("Fact or Fiction").unwrap();
    pass_to_question(&mut driver);
    assert_eq!(
        asking(&driver).question.as_deref(),
        Some("Choose an opponent to split the cards into two piles.")
    );
    driver
        .answer(Answer::ChooseOption(OptionChoice(0)))
        .unwrap();
    let split = match &driver.decision().unwrap().kind {
        DecisionKind::ChooseCards(options) => options.from[..2].to_vec(),
        other => panic!("{other:?}"),
    };
    driver
        .answer(Answer::ChooseCards(CardsChoice(split.clone())))
        .unwrap();
    let asked = asking(&driver);
    let sizes: Vec<_> = asked
        .piles
        .iter()
        .map(|pile| (pile.cards.len(), pile.hidden))
        .collect();
    assert_eq!(sizes.iter().map(|(seen, _)| seen).sum::<usize>(), 5);
    assert!(sizes.iter().all(|(_, hidden)| *hidden == 0));
    let [first, second] = asked.piles.as_slice() else {
        panic!("{:?}", asked.piles)
    };
    assert!(
        split.iter().all(|card| first.cards.contains(card))
            || split.iter().all(|card| second.cards.contains(card))
    );
}

#[rstest]
#[case::what_another_player_may_do("Brazen Bluff", "Exile it?")]
#[case::not_what_you_may_do_after("Kuroki, Thief of Talents", "Draw four cards?")]
#[case::unless_they("Curse Artifact", "Sacrifice that artifact?")]
#[case::after_a_die(
    "Ebony Fly",
    "Have this artifact become an X/X Insect artifact creature with flying, where X is the result?"
)]
#[case::what_is_done_with_the_chosen_one(
    "Vault 101: Birthday Party",
    "Attach it to a creature you control?"
)]
#[case::each_player(
    "Zagorka, Mother of Sanctum",
    "Create a tapped land token named Sanctum with \"{T}: Add one mana of any color.\"?"
)]
fn a_may_the_writer_lacks_is_asked_in_the_printed_words(
    #[case] name: &str,
    #[case] expected: &str,
) {
    let card = corpus::card(name).unwrap();
    let mut asked = Vec::new();
    for rules in &card.rules {
        mays(rules.effects(), &mut Vec::new(), &mut |path| {
            asked.extend(may_question(&card, rules, path));
        });
    }
    assert!(asked.iter().any(|said| said == expected), "{asked:?}");
}

/// Calls `found` with the path of every "may" among `effects`, at any depth.
fn mays(effects: &[Effect], path: &mut Vec<usize>, found: &mut dyn FnMut(&[usize])) {
    for (at, effect) in effects.iter().enumerate() {
        path.push(at);
        if matches!(effect, Effect::May { .. }) {
            found(path);
        }
        for (branch, inner) in branches(effect).into_iter().enumerate() {
            path.push(branch);
            mays(inner, path, found);
            path.pop();
        }
        path.pop();
    }
}

#[test]
fn every_offer_of_the_library_has_words() {
    let mut found = std::collections::BTreeSet::new();
    for name in corpus::corpus().unwrap().names() {
        let card = corpus::card(name).unwrap();
        for rules in &card.rules {
            mays(rules.effects(), &mut Vec::new(), &mut |path| {
                if may_question(&card, rules, path).is_none() {
                    found.insert(card.name.clone());
                }
            });
        }
    }
    assert!(found.is_empty(), "offers without words: {found:?}");
}
