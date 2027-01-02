//! Goal: a step that works out a variable amount notes its value and what it counts on its `StepDone`, the stack
//! previews the same before it resolves, and a printed number, a hidden zone or an amount without words is never noted; an `If` on how the
//! spell was cast says what it judged on its `StepDone.branch`, and a cast says the optional costs it paid.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::{Ability, Timing};
use mtg_cards::cost::Cost;
use mtg_cards::effect::Effect;
use mtg_cards::refs::{Ref, ZoneKind};
use mtg_cards::value::Amount;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use rstest::rstest;

use super::{Progress, amounts_ahead, step};
use crate::abilities::PutOnStack;
use crate::choose::{Choices, Target};
use crate::events::{Counted, Event};
use crate::fixtures::state;
use crate::fold::apply_event;
use crate::snapshot::snapshot;
use crate::state::GameState;
use crate::zones::Zone;

const OPPONENT_HAS_MORE_LANDS: &str = r#"{"Players":{"PlayersWhere":{"who":"EachPlayer","test":{"Compare":{"left":{"Count":[{"Type":"Land"},{"ControlledBy":"You"}]},"op":"Gt","right":{"Count":[{"Type":"Land"},{"ControlledBy":"Asker"}]}}}}}}"#;
const CREATURES_YOU_CONTROL: &str = r#"{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#;
const DAMAGE_OPPONENTS_TOOK: &str = r#"{"Tallied":{"who":"Opponents","what":"DamageTaken"}}"#;
const CARDS_IN_YOUR_HAND: &str = r#"{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}"#;

/// An artifact with a free ability: you gain life equal to `amount`.
fn fount(amount: &Amount) -> Arc<CardDefinition> {
    fount_at(amount, "[]")
}

/// [`fount`] with the target specifications `targets`.
fn fount_at(amount: &Amount, targets: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new("Fount")
            .with_type(CardType::Artifact)
            .with_rules(Ability::Activated {
                cost: Cost(Vec::new()),
                timing: Timing::Instant,
                condition: None,
                limit: None,
                by: mtg_cards::ability::Activators::Controller,
                from: ZoneKind::Battlefield,
                uncopiable: false,
                targets: serde_json::from_str(targets).unwrap(),
                effects: vec![Effect::GainLife {
                    who: Ref::You,
                    amount: amount.clone(),
                }],
            }),
    )
}

fn card(name: &str, kind: CardType) -> Arc<CardDefinition> {
    let card = CardDefinition::new(name).with_type(kind);
    Arc::new(if kind == CardType::Land {
        card.with_subtype("Plains")
    } else {
        card.with_power_toughness(2, 2)
    })
}

/// The fount's ability on the stack with `x` announced, and the state it stands in.
fn on_stack(
    amount: &Amount,
    mine: Vec<Arc<CardDefinition>>,
    theirs: Vec<Arc<CardDefinition>>,
    x: u32,
) -> GameState {
    put_on_stack(
        fount(amount),
        mine,
        theirs,
        Choices {
            x: Some(x),
            ..Choices::default()
        },
    )
}

/// The first ability of `source` on the stack with `choices` announced, and the state it stands in.
fn put_on_stack(
    source: Arc<CardDefinition>,
    mine: Vec<Arc<CardDefinition>>,
    theirs: Vec<Arc<CardDefinition>>,
    choices: Choices,
) -> GameState {
    let mut battlefield = vec![source];
    battlefield.extend(mine);
    let mut game = state(
        vec![vec![card("Bear", CardType::Creature)], vec![]],
        vec![battlefield, theirs],
    );
    let source = game.zone(Zone::Battlefield)[0];
    let object = game.object(source).unwrap();
    let put = Event::AbilityPutOnStack(Box::new(PutOnStack {
        origin: crate::abilities::AbilitySource::default(),
        object: game.next_object(),
        source: object.reference(),
        snapshot: snapshot(&game, source).unwrap(),
        ability: 0,
        controller: PlayerId(0),
        choices,
        cause: None,
        delayed: None,
    }));
    apply_event(&mut game, &put).unwrap();
    game
}

/// The amounts the first step of the resolution noted on its `StepDone`.
fn resolved(game: &GameState) -> Vec<Counted> {
    let mut game = game.clone();
    let object = *game.stack().last().unwrap();
    apply_event(&mut game, &Event::ResolutionBegan { object }).unwrap();
    let Progress::Done(events) = step(&game).unwrap() else {
        panic!("the step asks nothing");
    };
    events
        .into_iter()
        .find_map(|event| match event {
            Event::StepDone { amounts, .. } => Some(amounts),
            _ => None,
        })
        .unwrap()
}

fn plains(n: usize) -> Vec<Arc<CardDefinition>> {
    (0..n).map(|_| card("Plains", CardType::Land)).collect()
}

fn bears(n: usize) -> Vec<Arc<CardDefinition>> {
    (0..n).map(|_| card("Bear", CardType::Creature)).collect()
}

#[rstest]
#[case::no_player_has_more_lands(
    OPPONENT_HAS_MORE_LANDS,
    plains(2),
    plains(2),
    0,
    0,
    "the number of players who control more lands than you"
)]
#[case::one_player_has_more_lands(
    OPPONENT_HAS_MORE_LANDS,
    plains(1),
    plains(3),
    0,
    1,
    "the number of players who control more lands than you"
)]
#[case::creatures_you_control(
    CREATURES_YOU_CONTROL,
    bears(3),
    bears(1),
    0,
    3,
    "the number of creatures you control"
)]
#[case::x_from_the_cost(r#""X""#, vec![], vec![], 5, 5, "X")]
fn a_variable_amount_is_noted_with_its_value_and_what_it_counts(
    #[case] amount: &str,
    #[case] mine: Vec<Arc<CardDefinition>>,
    #[case] theirs: Vec<Arc<CardDefinition>>,
    #[case] x: u32,
    #[case] value: i64,
    #[case] reason: &str,
) {
    let amount: Amount = serde_json::from_str(amount).unwrap();
    let game = on_stack(&amount, mine, theirs, x);
    let expected = vec![Counted {
        value,
        reason: reason.to_owned(),
    }];
    assert_eq!(resolved(&game), expected, "as it resolves");
    let id = *game.stack().last().unwrap();
    assert_eq!(
        amounts_ahead(&game, id),
        expected,
        "on the stack before it resolves"
    );
}

/// The fount's ability with the first creature of the other seat as its one target.
fn aimed(amount: &str) -> GameState {
    let amount: Amount = serde_json::from_str(amount).unwrap();
    let fount = fount_at(&amount, r#"[{"what":"AnyTarget"}]"#);
    let theirs = vec![card("Regisaur Alpha", CardType::Creature)];
    // The same table as `put_on_stack` lays, so that the creature has the same id there.
    let bare = state(
        vec![vec![card("Bear", CardType::Creature)], vec![]],
        vec![vec![fount.clone()], theirs.clone()],
    );
    let alpha = bare.object(bare.zone(Zone::Battlefield)[1]).unwrap();
    let choices = Choices {
        targets: vec![vec![Target::Object(alpha.reference())]],
        ..Choices::default()
    };
    put_on_stack(fount, vec![], theirs, choices)
}

#[rstest]
#[case::a_stat_of_a_target(
    r#"{"Stat":{"of":{"Target":0},"stat":"Toughness"}}"#,
    Some((2, "Regisaur Alpha's toughness"))
)]
#[case::a_negative_count_is_the_count(
    r#"{"Times":{"by":-1,"of":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}"#,
    Some((0, "the number of creatures you control"))
)]
#[case::a_name_of_the_card_code_is_kept_back(r#"{"Bound":"dealt"}"#, None)]
fn what_is_counted_reads_as_a_player_says_it(
    #[case] amount: &str,
    #[case] said: Option<(i64, &str)>,
) {
    let game = aimed(amount);
    let id = *game.stack().last().unwrap();
    let said: Vec<Counted> = said
        .into_iter()
        .map(|(value, reason)| Counted {
            value,
            reason: reason.to_owned(),
        })
        .collect();
    assert_eq!(amounts_ahead(&game, id), said);
}

#[test]
fn damage_dealt_this_turn_is_noted_as_it_was_dealt() {
    let amount: Amount = serde_json::from_str(DAMAGE_OPPONENTS_TOOK).unwrap();
    let mut game = on_stack(&amount, bears(1), vec![], 0);
    let bear = game.zone(Zone::Battlefield)[1];
    let hit: Event = serde_json::from_value(serde_json::json!({
        "DamageDealt": { "source": bear, "target": { "Player": 1 }, "amount": 3, "combat": true }
    }))
    .unwrap();
    apply_event(&mut game, &hit).unwrap();
    let noted = resolved(&game);
    assert_eq!(noted.len(), 1);
    assert_eq!(noted[0].value, 3);
    assert_eq!(
        noted[0].reason,
        "the damage dealt to your opponents this turn"
    );
}

#[rstest]
#[case::the_format_s_own_name(Amount::R122CascadeLands)]
#[case::another_name(Amount::StickerVowels)]
#[case::a_printed_number(Amount::Fixed(3))]
#[case::a_count_of_a_hand(serde_json::from_str(CARDS_IN_YOUR_HAND).unwrap())]
fn a_printed_number_a_hidden_zone_or_a_bare_name_is_not_noted(#[case] amount: Amount) {
    let game = on_stack(&amount, vec![], vec![], 0);
    assert_eq!(resolved(&game), []);
    assert_eq!(amounts_ahead(&game, *game.stack().last().unwrap()), []);
}

/// A kicker sorcery whose effect asks whether it was kicked, cast with the optional costs `paid`, as it begins to
/// resolve; and the events of its cast.
fn kicked_sorcery(paid: &[usize]) -> (GameState, Vec<Event>) {
    let kicker = mtg_cards::keyword::Keyword::Kicker(Cost::mana("{W}{W}".parse().unwrap()));
    let effect = Effect::If {
        condition: mtg_cards::value::Condition::Kicked,
        then: vec![Effect::GainLife {
            who: Ref::You,
            amount: Amount::Fixed(1),
        }],
        otherwise: Vec::new(),
    };
    let card = CardDefinition::new("Desolation Giant")
        .with_type(CardType::Sorcery)
        .with_rules(Ability::Keyword(kicker))
        .with_rules(Ability::Spell {
            targets: Vec::new(),
            effects: vec![effect],
        });
    let mut game = state(vec![vec![Arc::new(card)], vec![]], vec![vec![], vec![]]);
    let spell = game.zone(Zone::Hand(PlayerId(0)))[0];
    let choices = Choices {
        optional_costs: paid.to_vec(),
        ..Choices::default()
    };
    let cast = crate::cast::spell_cast(&game, PlayerId(0), spell, &choices, false);
    for event in &cast {
        apply_event(&mut game, event).unwrap();
    }
    let object = *game.stack().last().unwrap();
    apply_event(&mut game, &Event::ResolutionBegan { object }).unwrap();
    (game, cast)
}

#[rstest]
#[case::kicked(&[0], &["kicked"], "Desolation Giant was kicked")]
#[case::not_kicked(&[], &[], "Desolation Giant was not kicked")]
fn a_branch_on_the_cast_says_what_it_judged(
    #[case] paid: &[usize],
    #[case] words: &[&str],
    #[case] branch: &str,
) {
    let (game, cast) = kicked_sorcery(paid);
    let said = cast
        .iter()
        .find_map(|event| match event {
            Event::SpellPaid { words, .. } => Some(words.clone()),
            _ => None,
        })
        .unwrap_or_default();
    assert_eq!(said, words);
    let Progress::Done(events) = step(&game).unwrap() else {
        panic!("the step asks nothing");
    };
    let judged = events.into_iter().find_map(|event| match event {
        Event::StepDone { branch, .. } => Some(branch),
        _ => None,
    });
    assert_eq!(judged.unwrap().as_deref(), Some(branch));
}

/// An artifact with a free modal ability: gain life equal to the creatures you control; to the lands you control; or 2.
fn modal_fount() -> Arc<CardDefinition> {
    let gain = |amount: &str| -> serde_json::Value {
        let amount: Amount = serde_json::from_str(amount).unwrap();
        let effect = Effect::GainLife {
            who: Ref::You,
            amount,
        };
        serde_json::json!({ "effects": [effect] })
    };
    let lands = r#"{"Count":[{"Type":"Land"},{"ControlledBy":"You"}]}"#;
    let modal = serde_json::json!({ "Modal": {
        "choose": { "min": 1, "max": null },
        "modes": [gain(CREATURES_YOU_CONTROL), gain(lands), gain("2")],
    }});
    Arc::new(
        CardDefinition::new("Fount")
            .with_type(CardType::Artifact)
            .with_rules(Ability::Activated {
                cost: Cost(Vec::new()),
                timing: Timing::Instant,
                condition: None,
                limit: None,
                by: mtg_cards::ability::Activators::Controller,
                from: ZoneKind::Battlefield,
                uncopiable: false,
                targets: Vec::new(),
                effects: vec![serde_json::from_value(modal).unwrap()],
            }),
    )
}

#[rstest]
#[case::the_first_mode(&[0], &[(3, "the number of creatures you control")])]
#[case::the_second_mode(&[1], &[(2, "the number of lands you control")])]
#[case::both_in_the_order_chosen(
    &[1, 0],
    &[(2, "the number of lands you control"), (3, "the number of creatures you control")]
)]
#[case::a_mode_with_a_printed_number(&[2], &[])]
#[case::no_mode_chosen_yet(&[], &[])]
fn a_modal_item_previews_the_amounts_of_the_modes_chosen(
    #[case] modes: &[usize],
    #[case] expected: &[(i64, &str)],
) {
    let mut mine = bears(3);
    mine.extend(plains(2));
    let choices = Choices {
        modes: modes.to_vec(),
        ..Choices::default()
    };
    let game = put_on_stack(modal_fount(), mine, vec![], choices);
    let expected: Vec<Counted> = expected
        .iter()
        .map(|(value, reason)| Counted {
            value: *value,
            reason: (*reason).to_owned(),
        })
        .collect();
    assert_eq!(
        amounts_ahead(&game, *game.stack().last().unwrap()),
        expected
    );
}
