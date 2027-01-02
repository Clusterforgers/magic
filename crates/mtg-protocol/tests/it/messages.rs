//! Goal: every client and server message variant survives a JSON round trip unchanged and keeps its documented wire shape.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::fmt::Debug;

use mtg_cards::value::CounterKind;
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaType};
use mtg_engine::abilities::{AbilityRef, Cause, PutOnStack};
use mtg_engine::choose::{
    CardsChoice, CardsOptions, Choice, ChoiceOption, Choices, CostsChoice, CostsOptions,
    DivideChoice, DivideOptions, ModeChoice, ModeOption, ModeOptions, NumberChoice, NumberOptions,
    OptionChoice, OptionOptions, OptionalCost, OrderChoice, OrderOptions, ReplacementCandidate,
    ReplacementChoice, ReplacementOptions, SharedAmount, Target, TargetChoice, TargetOptions,
    TriggerEntry, TriggersChoice, TriggersOptions, YesNoChoice, YesNoOptions,
};
use mtg_engine::combat::{AttackTarget, DamageTarget};
use mtg_engine::counters::CountersChanged;
use mtg_engine::decision::{
    AttackOptions, AttackerOption, BlockOptions, BlockerOption, BottomOptions, DamageOptions,
    DecisionKind, DiscardOptions, MulliganChoice, MulliganOptions, PartyAttack, PayChoice,
    PayOptions, PriorityAction, PriorityOptions,
};
use mtg_engine::events::{ResolutionOutcome, ZoneCause};
use mtg_engine::forecast::{
    AttackerForecast, CombatForecast, CreatureForecast, ForecastDamage, PlayerForecast,
};
use mtg_engine::go_back::{GoBackOffer, GoBackRefusal};
use mtg_engine::library::{CardsFound, HandLooked, LibraryLooked, Revealed, Scried, Surveilled};
use mtg_engine::mana::{ManaOption, ManaPool, ManaSource, Payment};
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::object::{Chosen, ObjectRef};
use mtg_engine::snapshot::snapshot;
use mtg_engine::spend::Spend;
use mtg_engine::stack_forecast::{Change, Fate, ForecastChange, Forecasted};
use mtg_engine::state::GameResult;
use mtg_engine::take_back::{TakeBackKind, TakeBackOffer, TakeBackRefusal};
use mtg_engine::tm1d_consult::OpeningAdvice;
use mtg_engine::tokens::TokenCreated;
use mtg_engine::triggers::{DelayedId, Triggered};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Answer, Decision, Engine, Event};
use mtg_protocol::chat::{ChatGif, ChatLine, ChatPerson, ChatReaction, ChatRefusal, ChatWho};
use mtg_protocol::{
    AutoChoices, AutoSkip, AutoYield, ClientMessage, DecidingView, DecisionId, DecisionName,
    ErrorCode, EventBatch, EventView, FullControlMode, HiddenEvent, LobbySeat, PROTOCOL_VERSION,
    ServerMessage, StackStops, StateView, Stop, StopSide, TakeBackOutcome, TriggerKey, WatchSide,
    WatcherView, WorkStage, YieldUntil, project_events,
};
use mtg_testkit::fuzz_setup;
use proptest::prelude::*;
use rstest::rstest;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

const CLIENT_VARIANTS: usize = 34;
const SERVER_VARIANTS: usize = 42;

const YIELDS: [YieldUntil; 3] = [
    YieldUntil::Resolve,
    YieldUntil::EndOfTurn,
    YieldUntil::MyTurn,
];

const SIDES: [StopSide; 2] = [StopSide::Own, StopSide::Opponent];

const MODES: [FullControlMode; 3] = [
    FullControlMode::Off,
    FullControlMode::NextWindow,
    FullControlMode::Held,
];

/// Every stop a server may list: both sides, each step where a player gets priority, in the order it lists them;
/// lasting and one-turn stops alternate, so both kinds are on every side.
fn every_stop() -> Vec<Stop> {
    SIDES
        .into_iter()
        .flat_map(|side| {
            Step::ALL
                .into_iter()
                .filter(|step| step.grants_priority())
                .enumerate()
                .map(move |(n, step)| Stop {
                    side,
                    step,
                    keep: n % 2 == 0,
                })
        })
        .collect()
}

/// The person at `seat`.
fn seated(seat: u64, name: &str) -> ChatPerson {
    ChatPerson {
        who: ChatWho::Seat(PlayerId(seat)),
        name: name.into(),
        sees_hands: false,
    }
}

/// The watcher `number`, who sees hands when it is odd.
fn watching(number: u32, name: &str) -> ChatPerson {
    ChatPerson {
        who: ChatWho::Watcher(number),
        name: name.into(),
        sees_hands: number % 2 == 1,
    }
}

/// A line `by` somebody at a table of four.
fn gif() -> ChatGif {
    ChatGif {
        id: "happy-cat".into(),
        url: "https://static.klipy.com/ii/ab/happy.gif".into(),
        width: 300,
        height: 200,
        title: "Happy cat".into(),
    }
}

fn chat_line(line: u64, by: ChatPerson) -> ChatLine {
    ChatLine {
        line,
        from: match by.who {
            ChatWho::Seat(seat) => seat,
            _ => PlayerId(4),
        },
        by,
        text: "hello, <b>\"table\"</b>".into(),
        gif: None,
        calls: vec![],
        reactions: vec![],
    }
}

/// Index of each client variant; adding a variant breaks this match until the table below grows.
fn client_index(message: &ClientMessage) -> usize {
    match message {
        ClientMessage::Join { .. } => 0,
        ClientMessage::Ready => 1,
        ClientMessage::Answer { .. } => 2,
        ClientMessage::AnswerSame { .. } => 32,
        ClientMessage::Chat { .. } => 3,
        ClientMessage::Concede => 4,
        ClientMessage::Resync => 5,
        ClientMessage::AutoPass { .. } => 6,
        ClientMessage::Preview { .. } => 7,
        ClientMessage::Yield { .. } => 8,
        ClientMessage::CancelYield => 9,
        ClientMessage::NotReady => 10,
        ClientMessage::SetStop { .. } => 11,
        ClientMessage::FullControl { .. } => 12,
        ClientMessage::Manual { .. } => 13,
        ClientMessage::EndTurnByHand { .. } => 14,
        ClientMessage::AutoChoices { .. } => 15,
        ClientMessage::AutoYield { .. } => 16,
        ClientMessage::ClearAutoYield { .. } => 17,
        ClientMessage::LoadAutoYields { .. } => 18,
        ClientMessage::AutoSkip { .. } => 19,
        ClientMessage::CancelAutoSkip { .. } => 20,
        ClientMessage::TakeBack => 21,
        ClientMessage::TakeBackVote { .. } => 22,
        ClientMessage::GoBack => 23,
        ClientMessage::GoBackVote { .. } => 24,
        ClientMessage::CancelGoBack => 25,
        ClientMessage::Consult { .. } => 26,
        ClientMessage::ChatReact { .. } => 27,
        ClientMessage::TableReact { .. } => 28,
        ClientMessage::ChatGif { .. } => 29,
        ClientMessage::WatchFrom { .. } => 30,
        ClientMessage::HideHand { .. } => 31,
        ClientMessage::TakeBackPass => 33,
    }
}

/// Index of each server variant, as for [`client_index`].
fn server_index(message: &ServerMessage) -> usize {
    match message {
        ServerMessage::Welcome { .. } => 0,
        ServerMessage::Decision { .. } => 1,
        ServerMessage::Events(_) => 2,
        ServerMessage::Snapshot { .. } => 3,
        ServerMessage::Chat(_) => 4,
        ServerMessage::Error { .. } => 5,
        ServerMessage::GameOver { .. } => 6,
        ServerMessage::Forecast { .. } => 7,
        ServerMessage::Yielding { .. } => 8,
        ServerMessage::Lobby { .. } => 9,
        ServerMessage::Stops { .. } => 10,
        ServerMessage::FullControl { .. } => 11,
        ServerMessage::Bank { .. } => 12,
        ServerMessage::Presence { .. } => 13,
        ServerMessage::EndTurnByHand { .. } => 14,
        ServerMessage::AutoChoices { .. } => 15,
        ServerMessage::AutoYields { .. } => 16,
        ServerMessage::Deciding { .. } => 17,
        ServerMessage::AutoSkips { .. } => 18,
        ServerMessage::Spectators { .. } => 19,
        ServerMessage::TakeBackOffer { .. } => 20,
        ServerMessage::TakeBackAsked { .. } => 21,
        ServerMessage::TakeBackEnded { .. } => 22,
        ServerMessage::TakeBackRefused { .. } => 23,
        ServerMessage::EndedByAdmin { .. } => 24,
        ServerMessage::DecksRevealed { .. } => 25,
        ServerMessage::DeckPictures { .. } => 26,
        ServerMessage::GoBackOffer { .. } => 27,
        ServerMessage::GoBackRefused { .. } => 28,
        ServerMessage::GoBackAsked { .. } => 29,
        ServerMessage::GoBackEnded { .. } => 30,
        ServerMessage::Consulted { .. } => 31,
        ServerMessage::Working { .. } => 32,
        ServerMessage::ChatRoom { .. } => 33,
        ServerMessage::Watching { .. } => 34,
        ServerMessage::ChatRefused { .. } => 35,
        ServerMessage::ChatReacted { .. } => 36,
        ServerMessage::TableReacted { .. } => 37,
        ServerMessage::HandHidden { .. } => 38,
        ServerMessage::Withdrawn { .. } => 39,
        ServerMessage::PassHeld { .. } => 40,
        ServerMessage::CardsSeen { .. } => 41,
    }
}

fn round_trip<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T) {
    let text = serde_json::to_string(value).unwrap();
    let back: T = serde_json::from_str(&text).unwrap();
    assert_eq!(&back, value, "round trip changed {text}");
}

fn answers() -> Vec<Answer> {
    let (a, b) = (ObjectId(3), ObjectId(4));
    let source = ManaSource {
        object: a,
        ability: 0,
    };
    vec![
        Answer::Mulligan(MulliganChoice::Keep),
        Answer::Mulligan(MulliganChoice::Mulligan),
        Answer::BottomCards(vec![a, b]),
        Answer::Priority(PriorityAction::Pass),
        Answer::Priority(PriorityAction::PlayLand(a)),
        Answer::Priority(PriorityAction::CastSpell(b)),
        Answer::Priority(PriorityAction::ActivateMana(source)),
        Answer::PayMana(PayChoice::Auto),
        Answer::PayMana(PayChoice::Cancel),
        Answer::PayMana(PayChoice::Manual(Payment {
            restricted: Vec::new(),
            pool: vec![ManaType::Red],
            taps: vec![source],
            life: 0,
            ..Payment::default()
        })),
        Answer::PayMana(PayChoice::Manual(Payment {
            restricted: Vec::new(),
            pool: vec![],
            taps: vec![],
            life: 4,
            ..Payment::default()
        })),
        Answer::PayMana(PayChoice::Complete(Payment {
            restricted: Vec::new(),
            pool: vec![],
            taps: vec![source],
            life: 2,
            ..Payment::default()
        })),
        Answer::DeclareAttackers(vec![
            (a, AttackTarget::Player(PlayerId(1))),
            (b, AttackTarget::Planeswalker(ObjectId(9))),
        ]),
        Answer::DeclareBlockers(vec![(a, b)]),
        Answer::AssignDamage(vec![(a, 2), (b, 1)]),
        Answer::Discard(vec![a]),
        Answer::Priority(PriorityAction::Activate(AbilityRef::printed(a, 1))),
        Answer::ChooseTargets(TargetChoice::Targets(vec![
            Target::Player(PlayerId(1)),
            Target::Object(ObjectRef { id: b, counter: 2 }),
        ])),
        Answer::ChooseTargets(TargetChoice::Targets(Vec::new())),
        Answer::ChooseTargets(TargetChoice::Shares(vec![(Target::Player(PlayerId(1)), 3)])),
        Answer::AsOne(vec![
            Answer::YesNo(YesNoChoice(true)),
            Answer::ChooseOption(OptionChoice(1)),
        ]),
        Answer::ChooseTargets(TargetChoice::Cancel),
        Answer::ChooseMode(ModeChoice::Modes(vec![0, 2])),
        Answer::ChooseMode(ModeChoice::Cancel),
        Answer::ChooseNumber(NumberChoice::Number(4)),
        Answer::ChooseNumber(NumberChoice::Cancel),
        Answer::DivideAmount(DivideChoice::Division(vec![
            (Target::Player(PlayerId(0)), 2),
            (Target::Object(ObjectRef { id: a, counter: 0 }), 1),
        ])),
        Answer::DivideAmount(DivideChoice::Cancel),
        Answer::ChooseCards(CardsChoice(vec![a])),
        Answer::OrderCards(OrderChoice(vec![b, a])),
        Answer::YesNo(YesNoChoice(true)),
        Answer::ChooseOption(OptionChoice(1)),
        Answer::ChooseCosts(CostsChoice::Costs(vec![0])),
        Answer::ChooseCosts(CostsChoice::Cancel),
        Answer::OrderTriggers(TriggersChoice(vec![1, 0])),
        Answer::ChooseReplacement(ReplacementChoice(0)),
    ]
}

#[allow(clippy::too_many_lines)]
fn decision_kinds() -> Vec<DecisionKind> {
    let (a, b) = (ObjectId(3), ObjectId(4));
    let option = ManaOption::new(
        ManaSource {
            object: a,
            ability: 0,
        },
        ManaType::Green,
    );
    vec![
        DecisionKind::Mulligan(MulliganOptions {
            hand: vec![a, b],
            mulligans_taken: 1,
            can_mulligan: true,
            free_mulligans: 1,
            bottom_if_keep: 0,
            bottom_if_mulligan: 1,
            hand_if_mulligan: Some(6),
            scry_if_keep: Some(1),
            scry_if_mulligan: Some(1),
            r115_powders: Vec::new(),
        }),
        DecisionKind::BottomCards(BottomOptions {
            hand: vec![a, b],
            count: 1,
        }),
        DecisionKind::Priority(Box::new(PriorityOptions {
            playable_lands: vec![a],
            castable: vec![b],
            mana_abilities: vec![option.clone()],
            abilities: Vec::new(),
            suspendable: Vec::new(),
            foretellable: Vec::new(),
            plottable: Vec::new(),
            r120_discardable: Vec::new(),
            companion: false,
            turnable: Vec::new(),
            unlockable: Vec::new(),
            endable: Vec::new(),
            r114_payable: Vec::new(),
            ignorable: Vec::new(),
            faces: Vec::new(),
            unplayable: Vec::new(),
            inactive: Vec::new(),
            undo_mana: Vec::new(),
            can_act: true,
            can_pass: true,
        })),
        DecisionKind::PayMana(PayOptions {
            spend: Box::new(Spend::other()),
            spell: b,
            cost: ManaCost::parse("{1}{G}").unwrap(),
            pool: ManaPool::default(),
            sources: vec![option.clone()],
            announced: Vec::new(),
            auto_available: true,
            proposal: None,
            asked: None,
            ability: None,
            can_cancel: true,
            attack: true,
            block: false,
            life: 20,
            max_life: 0,
            help: Box::default(),
        }),
        DecisionKind::PayMana(PayOptions {
            spend: Box::new(Spend::other()),
            spell: b,
            cost: ManaCost::parse("{2}{W/P}{G/U/P}").unwrap(),
            pool: ManaPool::default(),
            sources: vec![option],
            announced: Vec::new(),
            auto_available: false,
            proposal: None,
            asked: None,
            ability: None,
            can_cancel: false,
            attack: false,
            block: false,
            life: 3,
            max_life: 2,
            help: Box::default(),
        }),
        DecisionKind::DeclareAttackers(AttackOptions {
            most: None,
            most_at: Vec::new(),
            cant_alone: Vec::new(),
            joins: Vec::new(),
            at_least_one: None,
            party: Some(Box::new(PartyAttack {
                declared: vec![(PlayerId(2), a, AttackTarget::Player(PlayerId(1)))],
                refused: Some("a creature must attack".to_owned()),
            })),
            attackers: vec![AttackerOption::free(
                a,
                vec![AttackTarget::Player(PlayerId(1))],
            )],
            required: vec![a],
            mana: 0,
        }),
        DecisionKind::DeclareBlockers(BlockOptions {
            most: None,
            blockers: vec![BlockerOption {
                object: a,
                can_block: vec![b],
                extra: 0,
                named: Vec::new(),
            }],
            must_be_blocked: Vec::new(),
            must_be_blocked_by: None,
            cant_alone: Vec::new(),
            joins: Vec::new(),
            min_blockers: Vec::new(),
            max_blockers: Vec::new(),
            required: Vec::new(),
        }),
        DecisionKind::DeclareBlockers(BlockOptions {
            most: None,
            blockers: vec![BlockerOption {
                object: a,
                can_block: vec![b],
                extra: 0,
                named: Vec::new(),
            }],
            must_be_blocked: Vec::new(),
            must_be_blocked_by: None,
            cant_alone: Vec::new(),
            joins: Vec::new(),
            min_blockers: vec![(b, 2)],
            max_blockers: Vec::new(),
            required: vec![a],
        }),
        DecisionKind::AssignDamage(DamageOptions {
            attacker: a,
            power: 3,
            blockers: vec![b],
            excess: None,
            lethal: vec![2],
            unblocked: false,
            whole: Vec::new(),
        }),
        DecisionKind::AssignDamage(DamageOptions {
            attacker: a,
            power: 5,
            blockers: vec![b],
            excess: Some(DamageTarget::Player(PlayerId(1))),
            lethal: vec![1],
            unblocked: false,
            whole: Vec::new(),
        }),
        DecisionKind::Discard(DiscardOptions {
            hand: vec![a, b],
            count: 1,
        }),
    ]
}

/// The decisions spells and abilities added, and a priority decision that offers an ability.
#[allow(clippy::too_many_lines)]
fn pipeline_decision_kinds() -> Vec<DecisionKind> {
    let (a, b) = (ObjectId(3), ObjectId(4));
    vec![
        DecisionKind::Priority(Box::new(PriorityOptions {
            playable_lands: Vec::new(),
            castable: Vec::new(),
            mana_abilities: Vec::new(),
            abilities: vec![AbilityRef::printed(a, 0)],
            suspendable: Vec::new(),
            foretellable: Vec::new(),
            plottable: Vec::new(),
            r120_discardable: Vec::new(),
            companion: false,
            turnable: Vec::new(),
            unlockable: Vec::new(),
            endable: Vec::new(),
            r114_payable: Vec::new(),
            ignorable: Vec::new(),
            faces: Vec::new(),
            unplayable: Vec::new(),
            inactive: Vec::new(),
            undo_mana: Vec::new(),
            can_act: true,
            can_pass: true,
        })),
        DecisionKind::ChooseTargets(TargetOptions {
            source: b,
            spec: 1,
            legal: vec![
                Target::Player(PlayerId(0)),
                Target::Object(ObjectRef { id: a, counter: 0 }),
            ],
            min: 0,
            max: 2,
            can_cancel: false,
            wording: "up to two target creatures".into(),
            triggered: true,
            apart: Box::default(),
            together: None,
            total: None,
            paid: Box::default(),
            mode: None,
            divide: Some(Box::new(SharedAmount {
                up_to: false,
                total: 3,
                text: "Divide 3 damage among the targets.".into(),
                lethal: vec![None, Some(2)],
            })),
            keeps: false,
            ce7_why: Some(Box::new(mtg_engine::choose::Ce7Fewer::PaidFor(2))),
            barred: Box::default(),
        }),
        DecisionKind::ChooseMode(ModeOptions {
            source: b,
            modes: vec![
                ModeOption {
                    index: 0,
                    label: Some("Draw".into()),
                    cost: None,
                    weight: None,
                },
                ModeOption {
                    index: 1,
                    label: None,
                    cost: None,
                    weight: None,
                },
            ],
            min: 1,
            max: 2,
            repeat: false,
            none_or_most: false,
            can_cancel: true,
            cheapest: Vec::new(),
            barred: Vec::new(),
            totals: Vec::new(),
        }),
        DecisionKind::ChooseNumber(NumberOptions {
            source: b,
            min: 0,
            max: None,
            except: Vec::new(),
            text: String::new(),
            can_cancel: false,
            cost: None,
            per_x: 0,
            x_left: Box::default(),
            secret: false,
        }),
        DecisionKind::ChooseNumber(NumberOptions {
            source: b,
            min: 0,
            max: Some(5),
            except: vec![2],
            text: "Choose a value for X.".into(),
            can_cancel: true,
            cost: None,
            per_x: 0,
            x_left: Box::default(),
            secret: false,
        }),
        DecisionKind::DivideAmount(DivideOptions {
            up_to: false,
            source: b,
            total: 4,
            among: vec![Target::Player(PlayerId(1)), Target::Player(PlayerId(0))],
            text: "Divide 4 damage among the targets.".into(),
            can_cancel: true,
            aimed: None,
        }),
        DecisionKind::DivideAmount(DivideOptions {
            up_to: false,
            source: b,
            total: 200,
            among: vec![Target::Player(PlayerId(1)), Target::Player(PlayerId(0))],
            text: "Choose how many of the 200 Goblin tokens attack each.".into(),
            can_cancel: false,
            aimed: Some(mtg_engine::choose::AimedTokens {
                name: "Goblin".into(),
                power: 1,
            }),
        }),
        DecisionKind::ChooseCards(CardsOptions {
            one_per_name: false,
            source: b,
            from: vec![a, b],
            min: 1,
            max: 1,
            text: String::new(),
            can_cancel: true,
            total: None,
            groups: Vec::new(),
            kinds: Vec::new(),
            targeted: Box::default(),
        }),
        DecisionKind::OrderCards(OrderOptions {
            source: b,
            cards: vec![a, b],
            text: String::new(),
        }),
        DecisionKind::YesNo(YesNoOptions::new(b, "Pay {1}?")),
        DecisionKind::ChooseOption(OptionOptions {
            can_cancel: false,
            barred: Vec::new(),
            source: b,
            options: vec![
                ChoiceOption::Player(PlayerId(1)),
                ChoiceOption::Color(Color::Red),
                ChoiceOption::Label("Goblin".into()),
            ],
            text: "Choose a creature type.".into(),
        }),
        DecisionKind::ChooseCosts(CostsOptions {
            source: b,
            optional: vec![OptionalCost {
                index: 0,
                label: "Kicker {R}".into(),
            }],
            barred: Vec::new(),
            without: None,
            can_cancel: true,
            totals: Vec::new(),
            x_left: Box::default(),
        }),
        DecisionKind::OrderTriggers(TriggersOptions {
            triggers: vec![
                TriggerEntry {
                    source: ObjectRef { id: a, counter: 1 },
                    ability: 0,
                    when: "When it enters the battlefield".into(),
                    origin: mtg_engine::abilities::AbilitySource::default(),
                    text: "Draw a card.".into(),
                    cause: Some(b),
                    player: Some(PlayerId(1)),
                    controller: Some(PlayerId(1)),
                    amount: Some(3),
                },
                TriggerEntry {
                    source: ObjectRef { id: b, counter: 0 },
                    ability: 2,
                    when: String::new(),
                    origin: mtg_engine::abilities::AbilitySource::Granted(
                        mtg_engine::abilities::Grant::Ring {
                            player: PlayerId(0),
                            level: 2,
                        },
                    ),
                    text: String::new(),
                    cause: None,
                    player: None,
                    controller: None,
                    amount: None,
                },
            ],
        }),
        DecisionKind::ChooseReplacement(ReplacementOptions {
            candidates: vec![
                ReplacementCandidate {
                    source: a,
                    ability: 0,
                    shield: None,
                    text: String::new(),
                    result: String::new(),
                },
                ReplacementCandidate {
                    source: b,
                    ability: 0,
                    shield: Some(mtg_core::ids::EffectId(3)),
                    text: "~ enters tapped.".into(),
                    result: String::new(),
                },
            ],
            text: "Create 2 tokens.".into(),
        }),
    ]
}

/// A real snapshot and event batch from the opening of a two-player game.
fn sample_view_and_batch() -> (StateView, EventBatch) {
    let setup = fuzz_setup(2, 7);
    let before = mtg_engine::GameState::from_setup(&setup).unwrap();
    let engine = Engine::new(setup).unwrap();
    let batch = project_events(&before, engine.events(), &[PlayerId(0)], 0)
        .unwrap()
        .remove(0);
    (StateView::for_player(engine.state(), PlayerId(0)), batch)
}

/// A lobby of three seats in every state a seat can be in: ready, here but not ready, away.
fn lobby_seats() -> Vec<LobbySeat> {
    let seat = |index: u64, name: &str, connected: bool, ready: bool| LobbySeat {
        seat: PlayerId(index),
        name: name.to_owned(),
        connected,
        ready,
        deck: None,
    };
    vec![
        seat(0, "Ana", true, true),
        seat(1, "Bo \"the\" Ünïcode", true, false),
        seat(2, "Cy", false, false),
    ]
}

/// A forecast with a block, so every field of it is exercised: creature 4 attacks player 1 and creature 3 blocks it.
fn sample_forecast() -> CombatForecast {
    let (blocker, attacker) = (ObjectId(3), ObjectId(4));
    let hit = |source, target, amount| ForecastDamage {
        source,
        target,
        amount,
    };
    CombatForecast {
        attackers: vec![AttackerForecast {
            attacker,
            target: AttackTarget::Player(PlayerId(1)),
            blocked: true,
            blockers: vec![blocker],
            deals: vec![hit(attacker, DamageTarget::Object(blocker), 3)],
            receives: vec![hit(blocker, DamageTarget::Object(attacker), 1)],
        }],
        creatures: vec![
            CreatureForecast {
                object: blocker,
                damage: 3,
                dies: true,
                dealt: 1,
            },
            CreatureForecast {
                object: attacker,
                damage: 1,
                dies: false,
                dealt: 3,
            },
        ],
        players: vec![PlayerForecast {
            player: PlayerId(1),
            damage: 0,
            life: 20,
            life_after: 20,
            lethal: false,
        }],
        attacked: Vec::new(),
        depends_on_choice: true,
    }
}

/// One manual action of each kind that plays an ability by hand, and a move.
fn manual_samples() -> Vec<ManualAction> {
    vec![
        ManualAction::Damage {
            source: ObjectId(4),
            target: DamageTarget::Object(ObjectId(9)),
            amount: 2,
        },
        ManualAction::AddMana {
            mana: ManaType::Colorless,
            count: 20,
        },
        ManualAction::Pump {
            object: ObjectId(9),
            power: -3,
            toughness: 3,
        },
        ManualAction::Draw { count: 1 },
        ManualAction::Move {
            object: ObjectId(9),
            to: ManualZone::Graveyard,
        },
    ]
}

fn client_samples() -> Vec<ClientMessage> {
    let mut out = vec![
        ClientMessage::TakeBack,
        ClientMessage::TakeBackVote { approve: true },
        ClientMessage::TakeBackVote { approve: false },
        ClientMessage::GoBack,
        ClientMessage::GoBackVote { approve: true },
        ClientMessage::GoBackVote { approve: false },
        ClientMessage::CancelGoBack,
        ClientMessage::TakeBackPass,
        ClientMessage::Consult {
            to: PlayerId(1),
            advice: OpeningAdvice::Bottom(vec![ObjectId(4), ObjectId(9)]),
        },
        ClientMessage::Consult {
            to: PlayerId(3),
            advice: OpeningAdvice::Keep,
        },
        ClientMessage::Join {
            protocol_version: PROTOCOL_VERSION,
            game: "table-1".into(),
            name: "Ana".into(),
            phone: None,
            side: None,
        },
        ClientMessage::Join {
            protocol_version: PROTOCOL_VERSION,
            game: "table-1".into(),
            name: "Ana".into(),
            phone: Some(true),
            side: None,
        },
        ClientMessage::Ready,
        ClientMessage::NotReady,
        ClientMessage::Chat {
            text: "gg, \"quotes\" and ünïcode".into(),
            calls: vec![ChatWho::Seat(PlayerId(1)), ChatWho::Watcher(0)],
        },
        ClientMessage::ChatGif { gif: gif() },
        ClientMessage::ChatReact {
            line: 1_790_000_000_000,
            emoji: "👍".into(),
            on: true,
        },
        ClientMessage::TableReact {
            emoji: "😮".into(),
            about: None,
        },
        ClientMessage::TableReact {
            emoji: "😮".into(),
            about: Some(ObjectId(7)),
        },
        ClientMessage::Concede,
        ClientMessage::Resync,
        ClientMessage::AutoPass { enabled: true },
        ClientMessage::AutoPass { enabled: false },
        ClientMessage::CancelYield,
        ClientMessage::WatchFrom {
            side: WatchSide::Table,
        },
        ClientMessage::WatchFrom {
            side: WatchSide::Player(PlayerId(2)),
        },
        ClientMessage::HideHand { on: true },
        ClientMessage::HideHand { on: false },
    ];
    out.extend(YIELDS.map(|until| ClientMessage::Yield { until }));
    // Every step is well formed on the wire, the two where nobody gets priority too: the server refuses those by rule.
    for side in SIDES {
        for step in Step::ALL {
            for (on, keep) in [(true, false), (true, true), (false, false)] {
                out.push(ClientMessage::SetStop {
                    side,
                    step,
                    on,
                    keep,
                });
            }
        }
    }
    out.extend(chosen_samples());
    out
}

/// Every message made of a setting, a rule, an action of the hand or an answer.
fn chosen_samples() -> Vec<ClientMessage> {
    let mut out = Vec::from(MODES.map(|mode| ClientMessage::FullControl { mode }));
    out.extend([true, false].map(|on| ClientMessage::EndTurnByHand { on }));
    out.extend(auto_choices().map(|choices| ClientMessage::AutoChoices { choices }));
    out.push(ClientMessage::AutoYield {
        object: ObjectId(7),
    });
    out.extend(
        auto_yields()
            .into_iter()
            .map(|ability| ClientMessage::ClearAutoYield { ability }),
    );
    out.push(ClientMessage::LoadAutoYields {
        yields: auto_yields(),
    });
    for rule in auto_skips() {
        out.push(ClientMessage::AutoSkip { rule: rule.clone() });
        out.push(ClientMessage::CancelAutoSkip { rule });
    }
    out.extend(
        manual_samples()
            .into_iter()
            .map(|action| ClientMessage::Manual { action }),
    );
    out.extend(answers().into_iter().map(|answer| ClientMessage::Answer {
        decision: DecisionId(41),
        answer,
    }));
    out.push(ClientMessage::AnswerSame {
        decision: DecisionId(41),
        answer: Answer::YesNo(YesNoChoice(true)),
    });
    out.extend(answers().into_iter().map(|answer| ClientMessage::Preview {
        decision: DecisionId(41),
        answer,
    }));
    out
}

/// One spectator on a player's side, one who chose the table's and one who may have no other.
fn watchers() -> Vec<WatcherView> {
    [
        ("Gina", Some(PlayerId(1)), false, Some(0), true),
        ("Hal", None, false, Some(1), false),
        ("Ana", None, true, None, false),
    ]
    .map(|(name, side, table_only, number, sees_hands)| WatcherView {
        name: name.into(),
        side,
        table_only,
        number,
        sees_hands,
    })
    .into()
}

/// A welcome states the stops, the Full Control mode and end turn by hand the seat holds, as every change of them does.
fn mode_welcomes() -> [ServerMessage; 3] {
    MODES.map(|full_control| ServerMessage::Welcome {
        protocol_version: PROTOCOL_VERSION,
        game: "table-1".into(),
        player: PlayerId(0),
        seats: 2,
        auto_pass: true,
        yielding: None,
        stops: every_stop(),
        full_control,
        end_turn_by_hand: true,
        auto_choices: AutoChoices::default(),
        auto_yields: Vec::new(),
        auto_skips: Vec::new(),
    })
}

/// Every combination of the auto choices.
fn auto_choices() -> [AutoChoices; 2048] {
    std::array::from_fn(|bits| AutoChoices {
        order_triggers: bits & 1 != 0,
        assign_damage: bits & 2 != 0,
        smart_stops: bits & 4 != 0,
        skip_triggers: bits & 8 != 0,
        auto_pay: bits & 16 != 0,
        auto_pay_all: bits & 32 != 0,
        show_payment: bits & 64 != 0,
        stack_stops: [
            StackStops::All,
            StackStops::Answerable,
            StackStops::Opponents,
            StackStops::Aimed,
        ][bits / 128 % 4],
        skip_idle: bits & 512 != 0,
        pay_settled: bits & 1024 != 0,
    })
}

/// Keys of abilities a seat yields to: worded, unworded and one name with two abilities.
/// A rule of each kind.
fn auto_skips() -> Vec<AutoSkip> {
    vec![
        AutoSkip::Answer {
            ability: AutoYield {
                name: "Owl".into(),
                text: "You may gain 3 life.".into(),
            },
            yes: true,
        },
        AutoSkip::Order {
            triggers: vec![
                TriggerKey {
                    name: "Second".into(),
                    ability: 1,
                },
                TriggerKey {
                    name: "First".into(),
                    ability: 0,
                },
            ],
        },
    ]
}

fn auto_yields() -> Vec<AutoYield> {
    [
        (
            "Soul Warden",
            "Whenever another creature enters, you gain 1 life.",
        ),
        ("Ornithopter", ""),
        ("Soul Warden", "{T}: Draw a card."),
    ]
    .map(|(name, text)| AutoYield {
        name: name.into(),
        text: text.into(),
    })
    .into()
}

#[allow(clippy::too_many_lines)]
fn server_samples() -> Vec<ServerMessage> {
    let (view, batch) = sample_view_and_batch();
    let mut out = vec![
        ServerMessage::Welcome {
            protocol_version: PROTOCOL_VERSION,
            game: "table-1".into(),
            player: PlayerId(1),
            seats: 4,
            auto_pass: true,
            yielding: None,
            stops: Vec::new(),
            full_control: FullControlMode::Off,
            end_turn_by_hand: true,
            auto_choices: AutoChoices::default(),
            auto_yields: Vec::new(),
            auto_skips: Vec::new(),
        },
        ServerMessage::Lobby {
            seats: lobby_seats(),
            needed: 2,
            teams: None,
        },
        ServerMessage::Events(batch.clone()),
        ServerMessage::Snapshot {
            seq: 12,
            state: Box::new(view),
            log: Vec::new(),
            names: Vec::new(),
            hosts: Vec::new(),
            rewound: false,
        },
        ServerMessage::Chat(chat_line(1, seated(2, "Cy"))),
        ServerMessage::Chat(ChatLine {
            calls: vec![seated(1, "Bo"), watching(0, "Mira")],
            ..chat_line(2, seated(2, "Cy"))
        }),
        ServerMessage::GameOver {
            result: GameResult::Winner(PlayerId(3)),
        },
        ServerMessage::GameOver {
            result: GameResult::Draw,
        },
        ServerMessage::EndedByAdmin { reason: None },
        ServerMessage::EndedByAdmin {
            reason: Some("cleaning up".into()),
        },
        ServerMessage::Forecast {
            decision: DecisionId(41),
            forecast: Some(sample_forecast()),
            changes: Vec::new(),
        },
        ServerMessage::Forecast {
            decision: DecisionId(41),
            forecast: None,
            changes: Vec::new(),
        },
        ServerMessage::Forecast {
            decision: DecisionId(41),
            forecast: None,
            changes: vec![ForecastChange {
                subject: Forecasted::Object(ObjectId(3)),
                change: Change::Stats {
                    power: (4, 7),
                    toughness: (4, 7),
                },
            }],
        },
    ];
    // A welcome states the yield the seat holds, and so does every change of it.
    out.extend(YIELDS.map(|until| ServerMessage::Welcome {
        protocol_version: PROTOCOL_VERSION,
        game: "table-1".into(),
        player: PlayerId(0),
        seats: 2,
        auto_pass: false,
        yielding: Some(until),
        stops: Vec::new(),
        full_control: FullControlMode::Off,
        end_turn_by_hand: false,
        auto_choices: AutoChoices::default(),
        auto_yields: Vec::new(),
        auto_skips: Vec::new(),
    }));
    out.extend(YIELDS.map(|until| ServerMessage::Yielding { until: Some(until) }));
    out.push(ServerMessage::Yielding { until: None });
    out.extend(mode_welcomes());
    out.push(ServerMessage::Stops { stops: Vec::new() });
    out.push(ServerMessage::Stops {
        stops: every_stop(),
    });
    out.extend(
        every_stop()
            .into_iter()
            .map(|stop| ServerMessage::Stops { stops: vec![stop] }),
    );
    out.extend(MODES.map(|mode| ServerMessage::FullControl { mode }));
    out.extend([true, false].map(|on| ServerMessage::EndTurnByHand { on }));
    out.extend(auto_choices().map(|choices| ServerMessage::AutoChoices { choices }));
    out.extend([Vec::new(), auto_yields()].map(|yields| ServerMessage::AutoYields { yields }));
    out.extend([Vec::new(), auto_skips()].map(|rules| ServerMessage::AutoSkips { rules }));
    out.extend([0, 1, 3].map(|bank| ServerMessage::Bank {
        seat: PlayerId(1),
        bank,
    }));
    out.extend([(true, None), (false, None), (false, Some(9_500))].map(
        |(connected, deadline_ms)| ServerMessage::Presence {
            seat: PlayerId(2),
            connected,
            deadline_ms,
        },
    ));
    out.extend(
        [WorkStage::Started, WorkStage::Done, WorkStage::GaveUp]
            .map(|stage| ServerMessage::Working { stage }),
    );
    out.push(ServerMessage::Deciding { seats: Vec::new() });
    out.push(ServerMessage::Spectators {
        count: 0,
        watchers: Vec::new(),
    });
    out.push(ServerMessage::Spectators {
        count: 3,
        watchers: watchers(),
    });
    out.extend([true, false].map(|on| ServerMessage::HandHidden { on }));
    out.extend([true, false].map(|held| ServerMessage::PassHeld { held }));
    out.extend([true, false].map(|played| ServerMessage::Withdrawn {
        decision: DecisionId(9),
        played,
    }));
    for (side, table_only) in [(None, false), (None, true), (Some(PlayerId(1)), false)] {
        out.push(ServerMessage::Watching { side, table_only });
    }
    out.push(ServerMessage::ChatRoom {
        lines: vec![
            chat_line(1, seated(0, "Ann")),
            chat_line(2, watching(3, "Eve")),
        ],
        you: Some(3),
        gif_key: Some("key".into()),
    });
    out.push(ServerMessage::ChatRoom {
        lines: Vec::new(),
        you: None,
        gif_key: None,
    });
    out.push(ServerMessage::Chat(ChatLine {
        text: String::new(),
        gif: Some(gif()),
        ..chat_line(4, seated(0, "Ann"))
    }));
    out.extend(
        [
            ChatRefusal::TooLong,
            ChatRefusal::TooManyLines { wait_ms: 1200 },
            ChatRefusal::TooManyReactions { wait_ms: 1 },
            ChatRefusal::LineIsFull,
            ChatRefusal::NoSuchGif,
        ]
        .map(|reason| ServerMessage::ChatRefused { reason }),
    );
    let reactions = vec![ChatReaction {
        emoji: "👍".into(),
        by: vec![seated(1, "Bo"), watching(0, "Eve")],
    }];
    out.push(ServerMessage::Chat(ChatLine {
        reactions: reactions.clone(),
        ..chat_line(3, seated(0, "Ann"))
    }));
    out.push(ServerMessage::ChatReacted { line: 3, reactions });
    out.extend(
        [None, Some(ObjectId(7))].map(|about| ServerMessage::TableReacted {
            emoji: "😮".into(),
            by: watching(0, "Eve"),
            about,
        }),
    );
    out.push(ServerMessage::DecksRevealed {
        decks: vec![mtg_protocol::RevealedDeck {
            seat: PlayerId(1),
            name: "Adaptive Enchantment".into(),
        }],
    });
    out.push(ServerMessage::DeckPictures {
        cards: vec![mtg_protocol::PictureCard {
            identity: mtg_cards::CardIdentity {
                oracle_id: "o".into(),
                printing_id: Some("p".into()),
            },
            faces: 2,
        }],
        decks: Vec::new(),
    });
    out.push(ServerMessage::DeckPictures {
        cards: Vec::new(),
        decks: vec![mtg_protocol::SeatList {
            seat: PlayerId(1),
            whole: true,
            cards: vec![mtg_protocol::ListCard {
                name: "Krenko, Mob Boss".into(),
                identity: Some(mtg_cards::CardIdentity {
                    oracle_id: "o".into(),
                    printing_id: None,
                }),
                count: 1,
                group: mtg_protocol::ListGroup::Commander,
            }],
            tokens: vec![mtg_protocol::TokenPicture {
                name: "Goblin".into(),
                colors: vec![mtg_core::color::Color::Red],
                supertypes: Vec::new(),
                types: vec![mtg_core::card::CardType::Creature],
                subtypes: vec![mtg_core::card::Subtype("Goblin".into())],
                power: Some(1),
                toughness: Some(1),
            }],
        }],
    });
    out.push(ServerMessage::CardsSeen {
        cards: vec![mtg_protocol::SeenCard {
            seat: PlayerId(1),
            name: "Mountain".into(),
            identity: Some(mtg_cards::CardIdentity {
                oracle_id: "o".into(),
                printing_id: None,
            }),
            count: 2,
        }],
    });
    let offer = TakeBackOffer {
        player: PlayerId(1),
        kind: TakeBackKind::Cast,
        name: "Shock".into(),
        at: 40,
    };
    out.push(ServerMessage::TakeBackOffer { offer: None });
    out.push(ServerMessage::TakeBackOffer {
        offer: Some(offer.clone()),
    });
    out.push(ServerMessage::TakeBackAsked {
        offer: offer.clone(),
        waiting: vec![PlayerId(0), PlayerId(2)],
        deadline_ms: 15_000,
    });
    for outcome in [
        TakeBackOutcome::Approved,
        TakeBackOutcome::Declined { by: PlayerId(0) },
        TakeBackOutcome::TimedOut { by: PlayerId(2) },
        TakeBackOutcome::Withdrawn,
    ] {
        out.push(ServerMessage::TakeBackEnded {
            offer: offer.clone(),
            outcome,
        });
    }
    out.push(ServerMessage::TakeBackRefused {
        reason: TakeBackRefusal::CardDrawn,
    });
    out.push(ServerMessage::GoBackOffer {
        offer: Some(GoBackOffer {
            player: PlayerId(0),
            step: Step::Main1,
            active: PlayerId(1),
            at: 41,
        }),
    });
    out.push(ServerMessage::GoBackOffer { offer: None });
    out.push(ServerMessage::GoBackRefused {
        reason: GoBackRefusal::Declared,
    });
    let go_back = GoBackOffer {
        player: PlayerId(1),
        step: Step::End,
        active: PlayerId(2),
        at: 77,
    };
    out.push(ServerMessage::GoBackAsked {
        offer: go_back.clone(),
        waiting: vec![PlayerId(0), PlayerId(3)],
        deadline_ms: 15_000,
    });
    for outcome in [
        TakeBackOutcome::Approved,
        TakeBackOutcome::Declined { by: PlayerId(3) },
        TakeBackOutcome::TimedOut { by: PlayerId(0) },
        TakeBackOutcome::Withdrawn,
    ] {
        out.push(ServerMessage::GoBackEnded {
            offer: go_back.clone(),
            outcome,
        });
    }
    for advice in [
        OpeningAdvice::Keep,
        OpeningAdvice::Mulligan,
        OpeningAdvice::Bottom(vec![ObjectId(2)]),
    ] {
        out.push(ServerMessage::Consulted {
            from: PlayerId(0),
            to: PlayerId(1),
            advice,
        });
    }
    out.push(ServerMessage::Deciding {
        seats: vec![
            DecidingView {
                seat: PlayerId(0),
                kind: DecisionName::Mulligan,
            },
            DecidingView {
                seat: PlayerId(1),
                kind: DecisionName::ChooseTargets,
            },
        ],
    });
    for code in [
        ErrorCode::UnsupportedVersion,
        ErrorCode::BadMessage,
        ErrorCode::UnknownGame,
        ErrorCode::StaleDecision,
        ErrorCode::IllegalAnswer,
        ErrorCode::Internal,
        ErrorCode::Unfinished,
    ] {
        out.push(ServerMessage::Error {
            code,
            message: format!("{code:?}"),
            refusal: None,
        });
    }
    out.extend(clocked_decisions());
    out
}

/// Every decision kind, alternately on a clock (with a delay before the countdown) and without one.
fn clocked_decisions() -> impl Iterator<Item = ServerMessage> {
    decision_kinds()
        .into_iter()
        .chain(pipeline_decision_kinds())
        .zip([Some(10_000), None].into_iter().cycle())
        .map(|(kind, deadline_ms)| ServerMessage::Decision {
            id: DecisionId(8),
            decision: Decision {
                player: PlayerId(0),
                kind,
            },
            deadline_ms,
            show_after_ms: deadline_ms.map(|ms| ms / 3),
            asking: None,
        })
}

#[test]
fn every_client_variant_round_trips() {
    let samples = client_samples();
    let seen: BTreeSet<usize> = samples.iter().map(client_index).collect();
    assert_eq!(
        seen,
        (0..CLIENT_VARIANTS).collect(),
        "a variant has no sample"
    );
    samples.iter().for_each(round_trip);
}

#[test]
fn every_server_variant_round_trips() {
    let samples = server_samples();
    let seen: BTreeSet<usize> = samples.iter().map(server_index).collect();
    assert_eq!(
        seen,
        (0..SERVER_VARIANTS).collect(),
        "a variant has no sample"
    );
    samples.iter().for_each(round_trip);
}

#[test]
fn every_event_view_variant_round_trips() {
    let player = PlayerId(1);
    let hidden = [
        HiddenEvent::CardDrawn { player },
        HiddenEvent::CardConjured { player },
        HiddenEvent::HandDealt { player, count: 7 },
        HiddenEvent::LibraryShuffled { player },
        HiddenEvent::MulliganTaken { player },
        HiddenEvent::CardsBottomed { player, count: 2 },
        HiddenEvent::ObjectLeftGame,
        HiddenEvent::LibraryLooked { player, count: 3 },
        HiddenEvent::HandLooked {
            player,
            of: player,
            count: 4,
        },
        HiddenEvent::CardsFound { player, count: 1 },
        HiddenEvent::Scried {
            player,
            top: 1,
            bottom: 2,
        },
        HiddenEvent::Surveilled {
            player,
            top: 2,
            graveyard: 1,
        },
        HiddenEvent::ZoneChanged {
            from: Zone::Library(player),
            to: Zone::Hand(player),
            cause: ZoneCause::Moved,
        },
        HiddenEvent::ChoiceMade { player },
        HiddenEvent::StepDone {
            branch: None,
            position: vec![1, 0, 2],
            amounts: Vec::new(),
        },
        HiddenEvent::AbilityLeftToTable {
            source: Some(ObjectRef {
                id: ObjectId(4),
                counter: 1,
            }),
            controller: player,
        },
    ];
    for event in hidden {
        round_trip(&EventView::Hidden(event));
    }
    round_trip(&EventView::Public(Event::MulliganPhaseBegan));
    round_trip(&EventView::Public(Event::CardDrawn {
        player,
        object: ObjectId(5),
    }));
}

#[rstest]
#[case(ClientMessage::Ready, json!({"type": "Ready"}))]
#[case(ClientMessage::NotReady, json!({"type": "NotReady"}))]
#[case(ClientMessage::Resync, json!({"type": "Resync"}))]
#[case(ClientMessage::AutoPass { enabled: false }, json!({"type": "AutoPass", "enabled": false}))]
#[case(ClientMessage::CancelYield, json!({"type": "CancelYield"}))]
#[case(
    ClientMessage::Manual { action: ManualAction::Damage { source: ObjectId(4), target: DamageTarget::Player(PlayerId(1)), amount: 3 } },
    json!({"type": "Manual", "action": {"Damage": {"source": 4, "target": {"Player": 1}, "amount": 3}}})
)]
#[case(
    ClientMessage::Manual { action: ManualAction::AddMana { mana: ManaType::Red, count: 2 } },
    json!({"type": "Manual", "action": {"AddMana": {"mana": "Red", "count": 2}}})
)]
#[case(
    ClientMessage::Manual { action: ManualAction::Pump { object: ObjectId(9), power: 2, toughness: -1 } },
    json!({"type": "Manual", "action": {"Pump": {"object": 9, "power": 2, "toughness": -1}}})
)]
#[case(
    ClientMessage::Yield { until: YieldUntil::Resolve },
    json!({"type": "Yield", "until": "Resolve"})
)]
#[case(
    ClientMessage::Yield { until: YieldUntil::EndOfTurn },
    json!({"type": "Yield", "until": "EndOfTurn"})
)]
#[case(
    ClientMessage::Yield { until: YieldUntil::MyTurn },
    json!({"type": "Yield", "until": "MyTurn"})
)]
#[case(
    ClientMessage::SetStop { side: StopSide::Own, step: Step::Upkeep, on: true, keep: false },
    json!({"type": "SetStop", "side": "Own", "step": "Upkeep", "on": true, "keep": false})
)]
#[case(
    ClientMessage::SetStop { side: StopSide::Opponent, step: Step::EndCombat, on: true, keep: true },
    json!({"type": "SetStop", "side": "Opponent", "step": "EndCombat", "on": true, "keep": true})
)]
#[case(
    ClientMessage::SetStop { side: StopSide::Opponent, step: Step::FirstStrikeDamage, on: false, keep: false },
    json!({"type": "SetStop", "side": "Opponent", "step": "FirstStrikeDamage", "on": false, "keep": false})
)]
#[case(
    ClientMessage::FullControl { mode: FullControlMode::Off },
    json!({"type": "FullControl", "mode": "Off"})
)]
#[case(
    ClientMessage::FullControl { mode: FullControlMode::NextWindow },
    json!({"type": "FullControl", "mode": "NextWindow"})
)]
#[case(
    ClientMessage::FullControl { mode: FullControlMode::Held },
    json!({"type": "FullControl", "mode": "Held"})
)]
#[case(
    ClientMessage::EndTurnByHand { on: true },
    json!({"type": "EndTurnByHand", "on": true})
)]
#[case(
    ClientMessage::AutoChoices { choices: AutoChoices { order_triggers: false, assign_damage: true, smart_stops: true, skip_triggers: false, auto_pay: true, auto_pay_all: true, show_payment: true, pay_settled: true, skip_idle: true, stack_stops: StackStops::Aimed } },
    json!({"type": "AutoChoices", "choices": {"order_triggers": false, "assign_damage": true, "smart_stops": true, "auto_pay": true, "auto_pay_all": true, "show_payment": true, "pay_settled": true, "skip_idle": true, "stack_stops": "Aimed"}})
)]
#[case(
    ClientMessage::AutoYield { object: ObjectId(12) },
    json!({"type": "AutoYield", "object": 12})
)]
#[case(
    ClientMessage::ClearAutoYield { ability: AutoYield { name: "Soul Warden".into(), text: "gain".into() } },
    json!({"type": "ClearAutoYield", "ability": {"name": "Soul Warden", "text": "gain"}})
)]
#[case(
    ClientMessage::LoadAutoYields { yields: vec![AutoYield { name: "Soul Warden".into(), text: "gain".into() }] },
    json!({"type": "LoadAutoYields", "yields": [{"name": "Soul Warden", "text": "gain"}]})
)]
#[case(
    ClientMessage::Join { protocol_version: 1, game: "g".into(), name: "n".into(), phone: None, side: None },
    json!({"type": "Join", "protocol_version": 1, "game": "g", "name": "n"})
)]
#[case(
    ClientMessage::Answer { decision: DecisionId(7), answer: Answer::Priority(PriorityAction::Pass) },
    json!({"type": "Answer", "decision": 7, "answer": {"Priority": "Pass"}})
)]
#[case(
    ClientMessage::Chat { text: "hi".into(), calls: vec![] },
    json!({"type": "Chat", "text": "hi"})
)]
#[case(
    ClientMessage::Consult { to: PlayerId(1), advice: OpeningAdvice::Bottom(vec![ObjectId(3)]) },
    json!({"type": "Consult", "to": 1, "advice": {"Bottom": [3]}})
)]
#[case(
    ClientMessage::Consult { to: PlayerId(1), advice: OpeningAdvice::Mulligan },
    json!({"type": "Consult", "to": 1, "advice": "Mulligan"})
)]
#[case(
    ClientMessage::Preview { decision: DecisionId(7), answer: Answer::DeclareBlockers(vec![(ObjectId(3), ObjectId(4))]) },
    json!({"type": "Preview", "decision": 7, "answer": {"DeclareBlockers": [[3, 4]]}})
)]
#[case(
    ClientMessage::WatchFrom { side: WatchSide::Table },
    json!({"type": "WatchFrom", "side": "Table"})
)]
#[case(
    ClientMessage::WatchFrom { side: WatchSide::Player(PlayerId(2)) },
    json!({"type": "WatchFrom", "side": {"Player": 2}})
)]
#[case(ClientMessage::HideHand { on: true }, json!({"type": "HideHand", "on": true}))]
fn client_wire_shape_is_flat_and_tagged(
    #[case] message: ClientMessage,
    #[case] expected: serde_json::Value,
) {
    assert_eq!(serde_json::to_value(&message).unwrap(), expected);
}

#[rstest]
#[case(
    ServerMessage::Welcome {
        protocol_version: 1, game: "g".into(), player: PlayerId(2), seats: 4, auto_pass: true, yielding: None,
        stops: vec![], full_control: FullControlMode::Off, end_turn_by_hand: false,
        auto_choices: AutoChoices { order_triggers: true, assign_damage: false, smart_stops: false, skip_triggers: false, auto_pay: false, auto_pay_all: false, show_payment: false, pay_settled: false, skip_idle: false, stack_stops: StackStops::All },
        auto_yields: vec![AutoYield { name: "Soul Warden".into(), text: "Whenever another creature enters, you gain 1 life.".into() }],
        auto_skips: auto_skips(),
    },
    json!({
        "type": "Welcome", "protocol_version": 1, "game": "g", "player": 2, "seats": 4, "auto_pass": true,
        "yielding": null, "stops": [], "full_control": "Off", "end_turn_by_hand": false,
        "auto_choices": {"order_triggers": true, "assign_damage": false, "smart_stops": false},
        "auto_yields": [{"name": "Soul Warden", "text": "Whenever another creature enters, you gain 1 life."}],
        "auto_skips": [
            {"kind": "Answer", "ability": {"name": "Owl", "text": "You may gain 3 life."}, "yes": true},
            {"kind": "Order", "triggers": [{"name": "Second", "ability": 1}, {"name": "First", "ability": 0}]}
        ]
    })
)]
#[case(
    ServerMessage::Lobby {
        seats: vec![LobbySeat { seat: PlayerId(0), name: "Ana".into(), connected: true, ready: false, deck: None }],
        needed: 1,
        teams: None,
    },
    json!({
        "type": "Lobby", "needed": 1,
        "seats": [{"seat": 0, "name": "Ana", "connected": true, "ready": false}]
    })
)]
#[case(
    ServerMessage::Welcome {
        protocol_version: 1, game: "g".into(), player: PlayerId(0), seats: 2, auto_pass: false,
        yielding: Some(YieldUntil::MyTurn),
        stops: vec![
            Stop { side: StopSide::Own, step: Step::Main1, keep: true },
            Stop { side: StopSide::Opponent, step: Step::End, keep: false },
        ],
        full_control: FullControlMode::Held,
        end_turn_by_hand: true,
        auto_choices: AutoChoices::default(),
        auto_yields: Vec::new(),
        auto_skips: Vec::new(),
    },
    json!({
        "type": "Welcome", "protocol_version": 1, "game": "g", "player": 0, "seats": 2, "auto_pass": false,
        "yielding": "MyTurn",
        "stops": [
            {"side": "Own", "step": "Main1", "keep": true},
            {"side": "Opponent", "step": "End", "keep": false},
        ],
        "full_control": "Held", "end_turn_by_hand": true,
        "auto_choices": {"order_triggers": false, "assign_damage": false, "smart_stops": false},
        "auto_yields": [],
        "auto_skips": []
    })
)]
#[case(
    ServerMessage::AutoYields { yields: vec![AutoYield { name: "Ornithopter".into(), text: String::new() }] },
    json!({"type": "AutoYields", "yields": [{"name": "Ornithopter", "text": ""}]})
)]
#[case(ServerMessage::Stops { stops: vec![] }, json!({"type": "Stops", "stops": []}))]
#[case(
    ServerMessage::Stops { stops: vec![
        Stop { side: StopSide::Own, step: Step::DeclareBlockers, keep: false },
        Stop { side: StopSide::Opponent, step: Step::CombatDamage, keep: true },
    ] },
    json!({"type": "Stops", "stops": [
        {"side": "Own", "step": "DeclareBlockers", "keep": false},
        {"side": "Opponent", "step": "CombatDamage", "keep": true},
    ]})
)]
#[case(
    ServerMessage::FullControl { mode: FullControlMode::NextWindow },
    json!({"type": "FullControl", "mode": "NextWindow"})
)]
#[case(
    ServerMessage::EndTurnByHand { on: false },
    json!({"type": "EndTurnByHand", "on": false})
)]
#[case(
    ServerMessage::AutoChoices { choices: AutoChoices { order_triggers: true, assign_damage: true, smart_stops: false, skip_triggers: false, auto_pay: false, auto_pay_all: false, show_payment: false, pay_settled: false, skip_idle: false, stack_stops: StackStops::All } },
    json!({"type": "AutoChoices", "choices": {"order_triggers": true, "assign_damage": true, "smart_stops": false}})
)]
#[case(
    ServerMessage::Yielding { until: Some(YieldUntil::EndOfTurn) },
    json!({"type": "Yielding", "until": "EndOfTurn"})
)]
#[case(ServerMessage::Yielding { until: None }, json!({"type": "Yielding", "until": null}))]
#[case(
    ServerMessage::Decision {
        id: DecisionId(3),
        decision: Decision {
            player: PlayerId(1),
            kind: DecisionKind::DeclareBlockers(BlockOptions { blockers: vec![], must_be_blocked: Vec::new(), min_blockers: vec![], max_blockers: vec![], required: vec![], most: None, cant_alone: vec![], joins: vec![], must_be_blocked_by: None }),
        },
        deadline_ms: Some(45_000),
        show_after_ms: None,
        asking: None,
    },
    json!({
        "type": "Decision", "id": 3, "deadline_ms": 45_000,
        "decision": {"player": 1, "kind": {"DeclareBlockers": {"blockers": []}}}
    })
)]
#[case(
    ServerMessage::Decision {
        id: DecisionId(4),
        decision: Decision {
            player: PlayerId(0),
            kind: DecisionKind::DeclareBlockers(BlockOptions { blockers: vec![], must_be_blocked: Vec::new(), min_blockers: vec![], max_blockers: vec![], required: vec![], most: None, cant_alone: vec![], joins: vec![], must_be_blocked_by: None }),
        },
        deadline_ms: None,
        show_after_ms: None,
        asking: None,
    },
    json!({
        "type": "Decision", "id": 4,
        "decision": {"player": 0, "kind": {"DeclareBlockers": {"blockers": []}}}
    })
)]
#[case(
    ServerMessage::Error { code: ErrorCode::StaleDecision, message: "late".into(), refusal: None },
    json!({"type": "Error", "code": "StaleDecision", "message": "late"})
)]
#[case(
    ServerMessage::GameOver { result: GameResult::Draw },
    json!({"type": "GameOver", "result": "Draw"})
)]
#[case(
    ServerMessage::EndedByAdmin { reason: Some("late".into()) },
    json!({"type": "EndedByAdmin", "reason": "late"})
)]
#[case(ServerMessage::EndedByAdmin { reason: None }, json!({"type": "EndedByAdmin"}))]
#[case(
    ServerMessage::Forecast { decision: DecisionId(7), forecast: None, changes: Vec::new() },
    json!({"type": "Forecast", "decision": 7, "forecast": null})
)]
#[case(
    ServerMessage::Forecast {
        decision: DecisionId(7),
        forecast: None,
        changes: vec![
            ForecastChange { subject: Forecasted::Object(ObjectId(3)), change: Change::Damage { amount: 3 } },
            ForecastChange {
                subject: Forecasted::Object(ObjectId(3)),
                change: Change::Leaves { fate: Fate::Dies },
            },
            ForecastChange { subject: Forecasted::Player(PlayerId(1)), change: Change::Tapped },
        ],
    },
    json!({"type": "Forecast", "decision": 7, "forecast": null, "changes": [
        {"subject": {"Object": 3}, "change": {"Damage": {"amount": 3}}},
        {"subject": {"Object": 3}, "change": {"Leaves": {"fate": "Dies"}}},
        {"subject": {"Player": 1}, "change": "Tapped"},
    ]})
)]
#[case(
    ServerMessage::Forecast {
        decision: DecisionId(7),
        forecast: Some(CombatForecast {
            attackers: Vec::new(),
            creatures: vec![CreatureForecast { object: ObjectId(3), damage: 2, dies: true, dealt: 0 }],
            players: Vec::new(),
            attacked: Vec::new(),
            depends_on_choice: false,
        }),
        changes: Vec::new(),
    },
    json!({"type": "Forecast", "decision": 7, "forecast": {
        "attackers": [],
        "creatures": [{"object": 3, "damage": 2, "dies": true}],
        "players": [],
    }})
)]
#[case(
    ServerMessage::Forecast {
        decision: DecisionId(7),
        forecast: Some(CombatForecast {
            attackers: Vec::new(),
            creatures: vec![CreatureForecast { object: ObjectId(3), damage: 0, dies: false, dealt: 4 }],
            players: Vec::new(),
            attacked: vec![CreatureForecast { object: ObjectId(9), damage: 4, dies: true, dealt: 0 }],
            depends_on_choice: false,
        }),
        changes: Vec::new(),
    },
    json!({"type": "Forecast", "decision": 7, "forecast": {
        "attackers": [],
        "creatures": [{"object": 3, "damage": 0, "dies": false, "dealt": 4}],
        "players": [],
        "attacked": [{"object": 9, "damage": 4, "dies": true}],
    }})
)]
#[case(
    ServerMessage::Forecast {
        decision: DecisionId(7),
        forecast: Some(CombatForecast {
            attackers: Vec::new(),
            creatures: Vec::new(),
            players: Vec::new(),
            attacked: Vec::new(),
            depends_on_choice: true,
        }),
        changes: Vec::new(),
    },
    json!({"type": "Forecast", "decision": 7, "forecast": {
        "attackers": [],
        "creatures": [],
        "players": [],
        "depends_on_choice": true,
    }})
)]
#[case(
    ServerMessage::Spectators { count: 3, watchers: watchers() },
    json!({"type": "Spectators", "count": 3, "watchers": [
        {"name": "Gina", "side": 1, "number": 0, "sees_hands": true}, {"name": "Hal", "number": 1},
        {"name": "Ana", "table_only": true}
    ]})
)]
#[case(ServerMessage::Watching { side: Some(PlayerId(1)), table_only: false }, json!({"type": "Watching", "side": 1}))]
#[case(ServerMessage::Watching { side: None, table_only: true }, json!({"type": "Watching", "table_only": true}))]
#[case(ServerMessage::HandHidden { on: true }, json!({"type": "HandHidden", "on": true}))]
#[case(ServerMessage::PassHeld { held: true }, json!({"type": "PassHeld", "held": true}))]
#[case(ServerMessage::Withdrawn { decision: DecisionId(9), played: true }, json!({"type": "Withdrawn", "decision": 9, "played": true}))]
fn server_wire_shape_is_flat_and_tagged(
    #[case] message: ServerMessage,
    #[case] expected: serde_json::Value,
) {
    assert_eq!(serde_json::to_value(&message).unwrap(), expected);
}

#[test]
fn mulligan_options_carry_the_bottom_counts_by_name() {
    let options = MulliganOptions {
        hand: vec![ObjectId(3)],
        mulligans_taken: 1,
        can_mulligan: true,
        free_mulligans: 1,
        bottom_if_keep: 0,
        bottom_if_mulligan: 1,
        hand_if_mulligan: None,
        scry_if_keep: None,
        scry_if_mulligan: None,
        r115_powders: Vec::new(),
    };
    assert_eq!(
        serde_json::to_value(DecisionKind::Mulligan(options)).unwrap(),
        json!({"Mulligan": {
            "hand": [3],
            "mulligans_taken": 1,
            "can_mulligan": true,
            "free_mulligans": 1,
            "bottom_if_keep": 0,
            "bottom_if_mulligan": 1,
        }})
    );
}

#[test]
fn mulligan_options_name_the_size_of_the_next_hand_and_the_scries_when_they_are_known() {
    let options = MulliganOptions {
        hand: vec![ObjectId(3)],
        mulligans_taken: 1,
        can_mulligan: true,
        free_mulligans: 0,
        bottom_if_keep: 0,
        bottom_if_mulligan: 0,
        hand_if_mulligan: Some(5),
        scry_if_keep: Some(1),
        scry_if_mulligan: Some(1),
        r115_powders: Vec::new(),
    };
    let wire = json!({"Mulligan": {
        "hand": [3],
        "mulligans_taken": 1,
        "can_mulligan": true,
        "free_mulligans": 0,
        "bottom_if_keep": 0,
        "bottom_if_mulligan": 0,
        "hand_if_mulligan": 5,
        "scry_if_keep": 1,
        "scry_if_mulligan": 1,
    }});
    assert_eq!(
        serde_json::to_value(DecisionKind::Mulligan(options.clone())).unwrap(),
        wire
    );
    assert_eq!(
        serde_json::from_value::<DecisionKind>(wire).unwrap(),
        DecisionKind::Mulligan(options)
    );
}

#[test]
fn a_cost_is_the_list_of_its_symbols_in_canonical_order() {
    let cost = ManaCost::parse("{C/B/P}{2/B/P}{G/U/P}{C/P}{W/P}{2/R}{B/R}{C/W}{G}{C}{2}").unwrap();
    assert_eq!(
        serde_json::to_value(&cost).unwrap(),
        json!([
            {"Generic": 2},
            "Colorless",
            {"Colored": "Green"},
            {"ColorlessHybrid": "White"},
            {"Hybrid": ["Black", "Red"]},
            {"MonoHybrid": "Red"},
            {"Phyrexian": "White"},
            "ColorlessPhyrexian",
            {"HybridPhyrexian": ["Green", "Blue"]},
            {"MonoHybridPhyrexian": "Black"},
            {"ColorlessHybridPhyrexian": "Black"},
        ])
    );
    assert_eq!(serde_json::to_value(ManaCost::ZERO).unwrap(), json!([]));
    // A list written another way round, or with a pair the other way round, reads as the same cost.
    let jumbled: ManaCost = serde_json::from_value(json!([
        {"Colored": "Green"},
        {"Hybrid": ["Red", "Black"]},
        {"Generic": 1},
        {"Generic": 1},
    ]))
    .unwrap();
    assert_eq!(jumbled, ManaCost::parse("{2}{G}{B/R}").unwrap());
}

#[test]
fn a_payment_names_the_life_it_pays_and_may_leave_it_out() {
    let payment = Payment {
        restricted: Vec::new(),
        pool: vec![ManaType::Red],
        taps: vec![],
        life: 2,
        ..Payment::default()
    };
    assert_eq!(
        serde_json::to_value(&payment).unwrap(),
        json!({"pool": ["Red"], "taps": [], "life": 2})
    );
    let without: Payment = serde_json::from_value(json!({"pool": [], "taps": []})).unwrap();
    assert_eq!(
        without.life, 0,
        "a client that knows no Phyrexian mana pays no life"
    );
}

#[test]
fn pay_options_carry_the_life_total_and_the_most_life_that_may_be_paid() {
    let options = PayOptions {
        spend: Box::new(Spend::other()),
        spell: ObjectId(4),
        cost: ManaCost::parse("{W/P}").unwrap(),
        pool: ManaPool::default(),
        sources: vec![],
        announced: Vec::new(),
        auto_available: false,
        proposal: None,
        asked: None,
        ability: None,
        can_cancel: true,
        attack: false,
        block: false,
        life: 2,
        max_life: 2,
        help: Box::default(),
    };
    let value = serde_json::to_value(DecisionKind::PayMana(options)).unwrap();
    assert_eq!(value["PayMana"]["life"], 2);
    assert_eq!(value["PayMana"]["max_life"], 2);
    assert_eq!(value["PayMana"]["cost"], json!([{"Phyrexian": "White"}]));
}

#[test]
fn event_batches_are_flattened_into_the_tagged_object() {
    let (_, batch) = sample_view_and_batch();
    let value = serde_json::to_value(ServerMessage::Events(batch)).unwrap();
    assert_eq!(value["type"], "Events");
    assert!(value["from_seq"].is_number() && value["events"].is_array());
    assert!(value["objects"].is_array() && value["gone"].is_array());
    assert!(
        value["table"]["players"].is_array(),
        "the batch carries the table"
    );
    assert!(
        value["table"].get("objects").is_none(),
        "objects sit beside the table"
    );
}

#[test]
fn snapshots_stay_one_flat_object_with_the_same_table_fields_as_a_batch() {
    let (view, batch) = sample_view_and_batch();
    let snapshot = ServerMessage::Snapshot {
        seq: 3,
        state: Box::new(view),
        log: Vec::new(),
        names: Vec::new(),
        hosts: Vec::new(),
        rewound: false,
    };
    let value = serde_json::to_value(snapshot).unwrap();
    let state = value["state"].as_object().unwrap();
    assert!(
        !state.contains_key("table"),
        "the table is flattened into the state"
    );
    let mut expected: BTreeSet<String> = serde_json::to_value(&batch.table)
        .unwrap()
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    expected.insert("objects".into());
    assert_eq!(state.keys().cloned().collect::<BTreeSet<_>>(), expected);
}

proptest! {
    #[test]
    fn arbitrary_text_and_ids_round_trip(
        text in any::<String>(),
        id in any::<u32>(),
        cards in prop::collection::vec(any::<u32>(), 0..8),
    ) {
        let join = ClientMessage::Join { protocol_version: id, game: text.clone(), name: text.clone(), phone: None, side: None };
        let answer = ClientMessage::Answer {
            decision: DecisionId(u64::from(id)),
            answer: Answer::Discard(cards.iter().map(|c| ObjectId(u64::from(*c))).collect()),
        };
        let error = ServerMessage::Error { code: ErrorCode::BadMessage, message: text, refusal: None };
        round_trip(&join);
        round_trip(&answer);
        round_trip(&error);
    }
}

#[rstest]
#[case::no_duration(r#"{"type":"Yield"}"#)]
#[case::unknown_duration(r#"{"type":"Yield","until":"Never"}"#)]
#[case::lower_case(r#"{"type":"Yield","until":"endofturn"}"#)]
#[case::null_duration(r#"{"type":"Yield","until":null}"#)]
#[case::number_duration(r#"{"type":"Yield","until":3}"#)]
#[case::object_duration(r#"{"type":"Yield","until":{"EndOfTurn":true}}"#)]
fn a_yield_that_is_not_one_of_the_three_is_refused(#[case] text: &str) {
    let parsed = serde_json::from_str::<ClientMessage>(text);
    assert!(parsed.is_err(), "{text} was accepted as {parsed:?}");
}

#[rstest]
#[case::lower_case(r#"{"type":"Yielding","until":"mine"}"#)]
#[case::text_in_place_of_null(r#"{"type":"Yielding","until":"None"}"#)]
#[case::number(r#"{"type":"Yielding","until":0}"#)]
fn a_yielding_notice_with_a_wrong_duration_is_refused(#[case] text: &str) {
    let parsed = serde_json::from_str::<ServerMessage>(text);
    assert!(parsed.is_err(), "{text} was accepted as {parsed:?}");
}

#[rstest]
#[case::no_side(r#"{"type":"SetStop","step":"Main1","on":true,"keep":false}"#)]
#[case::no_step(r#"{"type":"SetStop","side":"Own","on":true,"keep":false}"#)]
#[case::no_on(r#"{"type":"SetStop","side":"Own","step":"Main1","keep":false}"#)]
#[case::no_keep(r#"{"type":"SetStop","side":"Own","step":"Main1","on":true}"#)]
#[case::unknown_side(r#"{"type":"SetStop","side":"Both","step":"Main1","on":true,"keep":false}"#)]
#[case::side_in_lower_case(
    r#"{"type":"SetStop","side":"own","step":"Main1","on":true,"keep":false}"#
)]
#[case::side_as_number(r#"{"type":"SetStop","side":0,"step":"Main1","on":true,"keep":false}"#)]
#[case::side_as_null(r#"{"type":"SetStop","side":null,"step":"Main1","on":true,"keep":false}"#)]
#[case::unknown_step(r#"{"type":"SetStop","side":"Own","step":"Combat","on":true,"keep":false}"#)]
#[case::step_in_lower_case(
    r#"{"type":"SetStop","side":"Own","step":"main1","on":true,"keep":false}"#
)]
#[case::step_with_a_space(
    r#"{"type":"SetStop","side":"Own","step":"Main 1","on":true,"keep":false}"#
)]
#[case::step_as_number(r#"{"type":"SetStop","side":"Own","step":3,"on":true,"keep":false}"#)]
#[case::step_as_object(
    r#"{"type":"SetStop","side":"Own","step":{"Main1":true},"on":true,"keep":false}"#
)]
#[case::on_as_text(r#"{"type":"SetStop","side":"Own","step":"Main1","on":"yes","keep":false}"#)]
#[case::on_as_number(r#"{"type":"SetStop","side":"Own","step":"Main1","on":1,"keep":false}"#)]
#[case::on_as_null(r#"{"type":"SetStop","side":"Own","step":"Main1","on":null,"keep":false}"#)]
#[case::keep_as_text(r#"{"type":"SetStop","side":"Own","step":"Main1","on":true,"keep":"no"}"#)]
#[case::keep_as_null(r#"{"type":"SetStop","side":"Own","step":"Main1","on":true,"keep":null}"#)]
fn a_stop_request_that_is_not_well_formed_is_refused(#[case] text: &str) {
    let parsed = serde_json::from_str::<ClientMessage>(text);
    assert!(parsed.is_err(), "{text} was accepted as {parsed:?}");
}

#[rstest]
#[case::no_mode(r#"{"type":"FullControl"}"#)]
#[case::unknown_mode(r#"{"type":"FullControl","mode":"Always"}"#)]
#[case::lower_case(r#"{"type":"FullControl","mode":"held"}"#)]
#[case::a_flag_word(r#"{"type":"FullControl","mode":"On"}"#)]
#[case::a_flag(r#"{"type":"FullControl","mode":true}"#)]
#[case::null(r#"{"type":"FullControl","mode":null}"#)]
#[case::number(r#"{"type":"FullControl","mode":1}"#)]
#[case::object(r#"{"type":"FullControl","mode":{"Held":true}}"#)]
fn a_full_control_message_that_is_not_one_of_the_three_modes_is_refused(#[case] text: &str) {
    let parsed = serde_json::from_str::<ClientMessage>(text);
    assert!(parsed.is_err(), "{text} was accepted as {parsed:?}");
    let parsed = serde_json::from_str::<ServerMessage>(text);
    assert!(parsed.is_err(), "{text} was accepted as {parsed:?}");
}

#[rstest]
#[case::stops_missing(r#"{"type":"Stops"}"#)]
#[case::stops_null(r#"{"type":"Stops","stops":null}"#)]
#[case::stops_as_one_object(
    r#"{"type":"Stops","stops":{"side":"Own","step":"Main1","keep":true}}"#
)]
#[case::a_stop_as_text(r#"{"type":"Stops","stops":["Main1"]}"#)]
#[case::a_stop_without_side(r#"{"type":"Stops","stops":[{"step":"Main1","keep":true}]}"#)]
#[case::a_stop_without_step(r#"{"type":"Stops","stops":[{"side":"Own","keep":true}]}"#)]
#[case::a_stop_without_keep(r#"{"type":"Stops","stops":[{"side":"Own","step":"Main1"}]}"#)]
#[case::an_unknown_side(r#"{"type":"Stops","stops":[{"side":"Both","step":"Main1","keep":true}]}"#)]
#[case::an_unknown_step(r#"{"type":"Stops","stops":[{"side":"Own","step":"Combat","keep":true}]}"#)]
#[case::a_step_in_lower_case(
    r#"{"type":"Stops","stops":[{"side":"Own","step":"upkeep","keep":true}]}"#
)]
#[case::keep_as_text(r#"{"type":"Stops","stops":[{"side":"Own","step":"Main1","keep":"yes"}]}"#)]
#[case::keep_as_a_number(r#"{"type":"Stops","stops":[{"side":"Own","step":"Main1","keep":1}]}"#)]
#[case::keep_as_null(r#"{"type":"Stops","stops":[{"side":"Own","step":"Main1","keep":null}]}"#)]
#[case::welcome_with_a_stop_without_keep(
    r#"{"type":"Welcome","protocol_version":1,"game":"g","player":0,"seats":2,"auto_pass":true,"yielding":null,"stops":[{"side":"Own","step":"Main1"}],"full_control":"Off"}"#
)]
#[case::welcome_without_stops(
    r#"{"type":"Welcome","protocol_version":1,"game":"g","player":0,"seats":2,"auto_pass":true,"yielding":null,"full_control":"Off"}"#
)]
#[case::welcome_without_full_control(
    r#"{"type":"Welcome","protocol_version":1,"game":"g","player":0,"seats":2,"auto_pass":true,"yielding":null,"stops":[]}"#
)]
#[case::welcome_with_an_unknown_mode(
    r#"{"type":"Welcome","protocol_version":1,"game":"g","player":0,"seats":2,"auto_pass":true,"yielding":null,"stops":[],"full_control":"Always"}"#
)]
fn a_notice_with_wrong_stops_or_a_wrong_mode_is_refused(#[case] text: &str) {
    let parsed = serde_json::from_str::<ServerMessage>(text);
    assert!(parsed.is_err(), "{text} was accepted as {parsed:?}");
}

#[test]
fn stops_sort_own_side_first_and_each_side_in_turn_order_whether_they_last_or_not() {
    let stop = |side, step, keep| Stop { side, step, keep };
    // Every mix of lasting and one-turn stops sorts the same way: `keep` never decides the place of a stop.
    for mask in 0..16_u32 {
        let keep = |bit: u32| mask & (1 << bit) != 0;
        let mut stops = [
            stop(StopSide::Opponent, Step::Main1, keep(0)),
            stop(StopSide::Own, Step::End, keep(1)),
            stop(StopSide::Opponent, Step::Upkeep, keep(2)),
            stop(StopSide::Own, Step::Upkeep, keep(3)),
        ];
        stops.sort();
        let order: Vec<_> = stops.iter().map(|s| (s.side, s.step)).collect();
        assert_eq!(
            order,
            [
                (StopSide::Own, Step::Upkeep),
                (StopSide::Own, Step::End),
                (StopSide::Opponent, Step::Upkeep),
                (StopSide::Opponent, Step::Main1),
            ],
            "mask {mask:04b}"
        );
    }
    let every = every_stop();
    assert!(every.is_sorted(), "the list a server sends is in order");
    assert_eq!(
        every.len(),
        2 * 11,
        "eleven steps give priority, on two sides"
    );
}

#[test]
fn full_control_starts_off() {
    assert_eq!(FullControlMode::default(), FullControlMode::Off);
}

#[rstest]
#[case::without_smart_stops(r#"{"order_triggers": true, "assign_damage": false}"#, false)]
#[case::with_smart_stops(
    r#"{"order_triggers": true, "assign_damage": false, "smart_stops": true}"#,
    true
)]
fn smart_stops_start_off_and_a_client_that_leaves_them_out_keeps_them_off(
    #[case] text: &str,
    #[case] smart_stops: bool,
) {
    assert!(!AutoChoices::default().smart_stops);
    let choices: AutoChoices = serde_json::from_str(text).unwrap();
    assert_eq!(choices.smart_stops, smart_stops);
    assert!(choices.order_triggers);
}

/// What a cost took, with every field set.
fn w2f_cost_taken(
    a: ObjectId,
    b: ObjectId,
    shot: mtg_engine::snapshot::Snapshot,
) -> mtg_engine::choose::CostTaken {
    mtg_engine::choose::CostTaken {
        through: Some(2),
        rf1a_convokers_left: vec![shot.clone()],
        picks: vec![vec![a], vec![b, a]],
        shots: vec![shot],
        variant: 1,
        halves: vec![mtg_core::color::Color::Blue],
        kinds: vec![mtg_cards::value::CounterKind::Other("shield".into())],
        sources: [mtg_cards::spend::SpentFrom {
            traits: mtg_cards::spend::SpendTraits::default(),
            count: 2,
            r113_mana: Vec::new(),
        }]
        .into(),
        convoked: vec![mtg_engine::object::ObjectRef { id: a, counter: 1 }],
        delved: vec![mtg_engine::object::ObjectRef { id: b, counter: 2 }],
        counters: vec![vec![mtg_engine::choose::CountersOn {
            on: a,
            counter: mtg_cards::value::CounterKind::Other("shield".into()),
            count: 2,
        }]],
        removed: 3,
        spliced: vec![b],
        phyrexian_life: 2,
        players: vec![PlayerId(2)],
        r110_chosen: Some(mtg_engine::object::Chosen::CreatureType(
            mtg_core::card::Subtype("Elf".into()),
        )),
        r114_stickers: vec![mtg_engine::choose::R114StickerKick {
            cost: 1,
            sticker: Some(mtg_engine::un34_stickers::StickerAt {
                player: PlayerId(0),
                sheet: 2,
                sticker: 3,
            }),
            ce7_after: Some(1),
        }],
        r6012f_paid: vec![2, 2],
    }
}

/// The events of ability objects and of a resolution, with the fields they carry.
fn pipeline_events() -> Vec<Event> {
    use mtg_core::mana::ManaType;
    let (a, b) = (ObjectId(3), ObjectId(4));
    let player = PlayerId(1);
    let setup = fuzz_setup(2, 3);
    let state = mtg_engine::GameState::from_setup(&setup).unwrap();
    let shot = snapshot(&state, a).unwrap();
    let source = ObjectRef { id: a, counter: 2 };
    let target = Target::Object(ObjectRef { id: b, counter: 1 });
    let choices = Choices {
        modes: vec![1],
        random_modes: true,
        x: Some(3),
        targets: vec![vec![target, Target::Player(player)]],
        division: vec![(target, 2)],
        optional_costs: vec![0],
        way: Some(mtg_cards::value::CastWay::Evoke),
        face: Some(1),
        spent: Some(Box::new(vec![ManaType::Red, ManaType::Green])),
        cost_taken: Some(Box::new(w2f_cost_taken(a, b, shot.clone()))),
        ..Choices::default()
    };
    vec![
        Event::SpellCast {
            player,
            object: a,
            choices: choices.clone(),
        },
        Event::AbilityPutOnStack(Box::new(PutOnStack {
            origin: mtg_engine::abilities::AbilitySource::default(),
            object: ObjectId(90),
            source,
            snapshot: shot.clone(),
            ability: 1,
            controller: player,
            choices,
            cause: Some(Cause {
                subjects: vec![target],
                snapshots: vec![shot.clone()],
                ..Cause::default()
            }),
            delayed: Some(DelayedId(2)),
        })),
        Event::AbilityActivated {
            player,
            source,
            ability: 0,
            origin: mtg_engine::abilities::AbilitySource::default(),
        },
        Event::AbilityTriggered(Box::new(Triggered {
            origin: mtg_engine::abilities::AbilitySource::default(),
            source,
            ability: 0,
            controller: player,
            cause: Cause::default(),
            snapshot: shot.clone(),
            delayed: None,
        })),
        Event::TriggersOrdered {
            player,
            order: vec![1, 0],
        },
        Event::TriggerRemoved {
            source,
            ability: 0,
            origin: mtg_engine::abilities::AbilitySource::default(),
            delayed: Some(DelayedId(2)),
            cause: Box::default(),
        },
        Event::DelayedTriggerExpired { id: DelayedId(2) },
        Event::ResolutionBegan { object: a },
        Event::ChoiceMade {
            player,
            choice: Choice::Cards(vec![a, b]),
        },
        Event::ChoiceMade {
            player,
            choice: Choice::YesNo(false),
        },
        Event::StepDone {
            branch: None,
            position: vec![2, 0, 1],
            bound: vec![("found".into(), vec![target])],
            snapshots: vec![shot],
            amounts: Vec::new(),
        },
        Event::ResolutionEnded {
            object: a,
            outcome: ResolutionOutcome::Resolved,
        },
        Event::ResolutionEnded {
            object: a,
            outcome: ResolutionOutcome::Fizzled,
        },
        Event::ResolutionEnded {
            object: a,
            outcome: ResolutionOutcome::Countered,
        },
    ]
}

/// The events of the first primitives: zones, life, counters, tokens and what players learn.
fn primitive_events() -> Vec<Event> {
    let (a, b) = (ObjectId(3), ObjectId(4));
    let player = PlayerId(1);
    vec![
        Event::ZoneChanged {
            object: a,
            from: Zone::Battlefield,
            to: Zone::Graveyard(player),
            cause: ZoneCause::Destroyed,
        },
        Event::LifeGained { player, amount: 3 },
        Event::LifeLost { player, amount: 2 },
        Event::CountersChanged(CountersChanged {
            on: Target::Player(player),
            counter: CounterKind::Poison,
            delta: -1,
        }),
        Event::TokenCreated(TokenCreated {
            object: ObjectId(91),
            copy_of: None,
            back_up: false,
            controller: player,
            name: "Treasure".into(),
            tapped: true,
            attacking: Some(AttackTarget::Player(player)),
            blocking: None,
            definition: std::sync::Arc::new(mtg_cards::CardDefinition::new("Treasure")),
        }),
        Event::LibraryLooked(LibraryLooked {
            player,
            cards: vec![a],
        }),
        Event::HandLooked(HandLooked {
            player,
            of: player,
            cards: vec![a, b],
        }),
        Event::CardsFound(CardsFound {
            player,
            zone: Zone::Library(player),
            cards: vec![a, b],
            goes_on: false,
        }),
        Event::Scried(Scried {
            player,
            top: vec![a],
            bottom: vec![b],
        }),
        Event::Surveilled(Surveilled {
            player,
            top: vec![a],
            graveyard: vec![b],
        }),
        Event::Revealed(Revealed {
            player,
            cards: vec![a],
        }),
        Event::Entered {
            object: a,
            tapped: true,
            controller: player,
            chosen: Some(Chosen::Color(Color::Green)),
        },
        Event::AbilityLeftToTable(Box::new(mtg_engine::resolve::LeftToTable {
            source: ObjectRef { id: a, counter: 0 },
            controller: player,
            text: "Draw a card.".into(),
        })),
    ]
}

#[test]
fn every_event_of_the_pipeline_round_trips_as_logged_and_in_a_batch() {
    for event in pipeline_events().into_iter().chain(primitive_events()) {
        round_trip(&event);
        round_trip(&EventView::Public(event));
    }
}

#[test]
fn the_question_of_a_yes_no_or_option_decision_is_left_out_while_empty_and_a_mode_decision_says_if_it_can_be_backed_out_of()
 {
    let source = ObjectId(4);
    let shape = |kind: DecisionKind| {
        serde_json::to_value(Decision {
            player: PlayerId(0),
            kind,
        })
        .unwrap()["kind"]
            .clone()
    };
    assert_eq!(
        shape(DecisionKind::YesNo(YesNoOptions::new(source, ""))),
        json!({"YesNo": {"source": 4}})
    );
    assert_eq!(
        shape(DecisionKind::YesNo(YesNoOptions::new(source, "Pay {1}?"))),
        json!({"YesNo": {"source": 4, "text": "Pay {1}?"}})
    );
    // A payment that cannot be made says so, and only then.
    assert_eq!(
        shape(DecisionKind::YesNo(YesNoOptions {
            only_no: true,
            ..YesNoOptions::new(source, "Pay {1}?")
        })),
        json!({"YesNo": {"source": 4, "text": "Pay {1}?", "only_no": true}})
    );
    assert_eq!(
        shape(DecisionKind::ChooseOption(OptionOptions {
            can_cancel: false,
            barred: Vec::new(),
            source,
            options: vec![ChoiceOption::Color(Color::Red)],
            text: String::new(),
        })),
        json!({"ChooseOption": {"source": 4, "options": [{"Color": "Red"}]}})
    );
    assert_eq!(
        shape(DecisionKind::ChooseMode(ModeOptions {
            source,
            modes: vec![ModeOption {
                index: 1,
                label: None,
                cost: None,
                weight: None,
            }],
            min: 1,
            max: 1,
            repeat: false,
            none_or_most: false,
            can_cancel: false,
            cheapest: Vec::new(),
            barred: Vec::new(),
            totals: Vec::new(),
        })),
        json!({"ChooseMode": {
            "source": 4, "modes": [{"index": 1, "label": null}],
            "min": 1, "max": 1, "repeat": false, "can_cancel": false
        }})
    );
    // A decision without a question still parses, with an empty one.
    let old: DecisionKind = serde_json::from_value(json!({"YesNo": {"source": 4}})).unwrap();
    assert_eq!(old, DecisionKind::YesNo(YesNoOptions::new(source, "")));
}

#[test]
fn the_new_decisions_and_answers_have_their_documented_wire_shape() {
    let target = Target::Object(ObjectRef {
        id: ObjectId(9),
        counter: 2,
    });
    let decision = Decision {
        player: PlayerId(0),
        kind: DecisionKind::ChooseTargets(TargetOptions {
            source: ObjectId(4),
            spec: 0,
            legal: vec![Target::Player(PlayerId(1)), target],
            min: 1,
            max: 1,
            can_cancel: true,
            wording: String::new(),
            triggered: false,
            apart: Box::default(),
            together: None,
            total: None,
            paid: Box::default(),
            mode: None,
            divide: None,
            keeps: false,
            ce7_why: None,
            barred: Box::default(),
        }),
    };
    assert_eq!(
        serde_json::to_value(&decision).unwrap(),
        json!({"player": 0, "kind": {"ChooseTargets": {
            "source": 4, "spec": 0, "min": 1, "max": 1, "can_cancel": true,
            "legal": [{"Player": 1}, {"Object": {"id": 9, "counter": 2}}]
        }}})
    );
    let shapes = [
        (
            Answer::ChooseTargets(TargetChoice::Targets(vec![target])),
            json!({"ChooseTargets": {"Targets": [{"Object": {"id": 9, "counter": 2}}]}}),
        ),
        (
            Answer::ChooseTargets(TargetChoice::Cancel),
            json!({"ChooseTargets": "Cancel"}),
        ),
        (
            Answer::ChooseTargets(TargetChoice::Shares(vec![(target, 2)])),
            json!({"ChooseTargets": {"Shares": [[{"Object": {"id": 9, "counter": 2}}, 2]]}}),
        ),
        (
            Answer::AsOne(vec![
                Answer::YesNo(YesNoChoice(false)),
                Answer::YesNo(YesNoChoice(true)),
            ]),
            json!({"AsOne": [{"YesNo": false}, {"YesNo": true}]}),
        ),
        (
            Answer::ChooseMode(ModeChoice::Modes(vec![0, 2])),
            json!({"ChooseMode": {"Modes": [0, 2]}}),
        ),
        (
            Answer::ChooseMode(ModeChoice::Cancel),
            json!({"ChooseMode": "Cancel"}),
        ),
        (
            Answer::ChooseNumber(NumberChoice::Number(4)),
            json!({"ChooseNumber": {"Number": 4}}),
        ),
        (
            Answer::ChooseNumber(NumberChoice::Cancel),
            json!({"ChooseNumber": "Cancel"}),
        ),
        (
            Answer::DivideAmount(DivideChoice::Division(vec![(
                Target::Player(PlayerId(1)),
                2,
            )])),
            json!({"DivideAmount": {"Division": [[{"Player": 1}, 2]]}}),
        ),
        (
            Answer::ChooseCosts(CostsChoice::Costs(vec![0, 2])),
            json!({"ChooseCosts": {"Costs": [0, 2]}}),
        ),
        (Answer::YesNo(YesNoChoice(true)), json!({"YesNo": true})),
        (
            Answer::ChooseCards(CardsChoice(vec![ObjectId(1)])),
            json!({"ChooseCards": [1]}),
        ),
        (
            Answer::Priority(PriorityAction::Activate(AbilityRef::printed(
                ObjectId(3),
                1,
            ))),
            json!({"Priority": {"Activate": {"object": 3, "ability": 1}}}),
        ),
    ];
    for (answer, wire) in shapes {
        assert_eq!(serde_json::to_value(&answer).unwrap(), wire);
        assert_eq!(serde_json::from_value::<Answer>(wire).unwrap(), answer);
    }
}

#[test]
fn what_a_vanilla_message_never_carried_stays_out_of_it() {
    let priority = PriorityOptions {
        playable_lands: vec![ObjectId(1)],
        castable: Vec::new(),
        mana_abilities: Vec::new(),
        abilities: Vec::new(),
        suspendable: Vec::new(),
        foretellable: Vec::new(),
        plottable: Vec::new(),
        r120_discardable: Vec::new(),
        companion: false,
        turnable: Vec::new(),
        unlockable: Vec::new(),
        endable: Vec::new(),
        r114_payable: Vec::new(),
        ignorable: Vec::new(),
        faces: Vec::new(),
        unplayable: Vec::new(),
        inactive: Vec::new(),
        undo_mana: Vec::new(),
        can_act: true,
        can_pass: true,
    };
    let json = serde_json::to_value(&priority).unwrap();
    assert!(json.get("abilities").is_none(), "{json}");
    let with = PriorityOptions {
        abilities: vec![AbilityRef::printed(ObjectId(2), 0)],
        ..priority
    };
    assert_eq!(
        serde_json::to_value(&with).unwrap()["abilities"],
        json!([{"object": 2, "ability": 0}])
    );
    // A decision read from a server that predates the field has none.
    let old: PriorityOptions = serde_json::from_value(json).unwrap();
    assert_eq!(
        old.abilities,
        Vec::<mtg_engine::abilities::AbilityRef>::new()
    );
}
