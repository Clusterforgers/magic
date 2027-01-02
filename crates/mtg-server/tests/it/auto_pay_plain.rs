//! Goal: "Always pay for me" pays whenever plain mana pays, at tables of two to four seats: monocolored hybrid (The Reaper, King No More from a land of any colour, two Glades and two Swamps), hybrid and Phyrexian symbols with mana, a source's plain ability; it asks only when the rest needs a Treasure or life, and the question says why; with "…even with other costs" those are paid too; without any setting a payment that can be made in one way only, or that leaves all that any other would (a Mountain beside a land of any colour or a Treasure), asks nothing, one of two lands that each do what the other does not asks, and "Always show the payment" and Full Control ask both; "Pay for me when nothing I hold needs the mana" makes a payment of plain mana that no card in hand hangs on, or that keeps what does, and lets it be taken back like one the seat made, while one that costs the seat a card it could still cast, or a Treasure, asks.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use crate::common;

use common::{Client, game_id, roomy};
use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::mana::ManaSymbol;
use mtg_engine::PresetPermanent;
use mtg_engine::decision::PriorityAction;
use mtg_engine::mana::AskedWhy;
use mtg_engine::{Answer, DecisionKind, GameSetup};
use mtg_protocol::{AutoChoices, ClientMessage, FullControlMode, ServerMessage};
use mtg_server::{Dwell, GameConfig, GameHandle, MemoryStore, Pace, spawn_game_with};
use mtg_testkit::cards::{creature_costing, forest, mountain, swamp};
use mtg_testkit::corpus::card;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

/// No clock and no dwell: only the settings decide who is asked.
const OFF: Pace = Pace {
    auto_pass: true,
    response: None,
    blocks: None,
    think: None,
    active: None,
    extension: None,
    relaxed: None,
    grace: std::time::Duration::ZERO,
    dwell: Dwell::OFF,
};

/// An artifact or land whose mana ability adds one mana of any colour, sacrificing it when `sacrificed` (a Treasure).
fn any_colour(name: &str, sacrificed: bool) -> Arc<CardDefinition> {
    let cost = if sacrificed {
        r#"["Tap","SacrificeSelf"]"#
    } else {
        r#"["Tap"]"#
    };
    let rule = format!(
        r#"{{"Activated":{{"cost":{cost},"effects":[{{"AddMana":{{"mana":{{"AnyColor":1}}}}}}]}}}}"#
    );
    let kind = if sacrificed {
        CardType::Artifact
    } else {
        CardType::Land
    };
    Arc::new(
        CardDefinition::new(name)
            .with_type(kind)
            .with_rules(serde_json::from_str::<Ability>(&rule).unwrap()),
    )
}

/// The permanent called `name`.
fn permanent(name: &str) -> PresetPermanent {
    ready(match name {
        "Forest" => forest(),
        "Mountain" => mountain(),
        "Swamp" => swamp(),
        "Treasure" => any_colour("Treasure", true),
        "Prism" => any_colour("Prism", false),
        other => card(other).unwrap(),
    })
}

/// The spell called `name`: The Reaper from the corpus, or a 1/1 costing the symbols the name lists.
fn spell(name: &str) -> Arc<CardDefinition> {
    let symbols: &[ManaSymbol] = match name {
        "Hybrid" => &[ManaSymbol::Hybrid(Color::Red, Color::Green)],
        "Phyrexian" => &[ManaSymbol::Phyrexian(Color::Green)],
        "Black Phyrexian" => &[ManaSymbol::Phyrexian(Color::Black)],
        "Red" => &[ManaSymbol::Colored(Color::Red)],
        "Green" => &[ManaSymbol::Colored(Color::Green)],
        "X" => &[ManaSymbol::Generic(3), ManaSymbol::Colored(Color::Green)],
        other => return card(other).unwrap(),
    };
    creature_costing(name, symbols, 1, 1)
}

/// `seats` seats; seat 0 holds `spell` and controls `lands`.
fn table(seats: usize, held: &str, lands: &[&str]) -> GameSetup {
    table_beside(seats, held, &[], lands)
}

/// [`table`] with the cards `beside` in the hand of seat 0 too.
fn table_beside(seats: usize, held: &str, beside: &[&str], lands: &[&str]) -> GameSetup {
    let hand = std::iter::once(&held).chain(beside);
    Scenario::new(seats)
        .hand(0, hand.map(|name| spell(name)))
        .battlefield(0, lands.iter().map(|name| permanent(name)))
        .setup()
        .unwrap()
}

async fn send(handle: &GameHandle, from: &Client, message: ClientMessage) {
    from.say(handle, message).await;
    handle.status().await.unwrap();
}

/// "Always pay for me", with "…even with other costs" when `all`.
fn paying(all: bool) -> AutoChoices {
    AutoChoices {
        auto_pay: true,
        auto_pay_all: all,
        ..AutoChoices::default()
    }
}

/// Every seat joins and is ready, seat 0 with `choices` and `mode`; seat 0 casts its spell and gets what follows.
async fn cast(
    setup: GameSetup,
    seats: usize,
    choices: AutoChoices,
    mode: FullControlMode,
) -> Vec<ServerMessage> {
    let config = GameConfig {
        pace: OFF,
        ..roomy()
    };
    let handle = spawn_game_with(game_id(8), setup, MemoryStore::new(), config).unwrap();
    let mut clients = Vec::new();
    for n in 0..seats {
        clients.push(Client::join(&handle, n).await);
    }
    send(&handle, &clients[0], ClientMessage::AutoChoices { choices }).await;
    send(&handle, &clients[0], ClientMessage::FullControl { mode }).await;
    // The next seat sees every window, so the spell stays on the stack and may be taken back.
    let held = FullControlMode::Held;
    send(
        &handle,
        &clients[1],
        ClientMessage::FullControl { mode: held },
    )
    .await;
    for client in &clients {
        send(&handle, client, ClientMessage::Ready).await;
    }
    let (id, decision) = clients[0].decision().await;
    let DecisionKind::Priority(options) = &decision.kind else {
        panic!("seat 0 holds priority, got {decision:?}");
    };
    let answer = Answer::Priority(PriorityAction::CastSpell(options.castable[0]));
    send(
        &handle,
        &clients[0],
        ClientMessage::Answer {
            decision: id,
            answer,
        },
    )
    .await;
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    clients[0].drain()
}

/// Why each payment question in `messages` was asked; empty when none was.
fn asked(messages: &[ServerMessage]) -> Vec<Option<AskedWhy>> {
    messages
        .iter()
        .filter_map(|message| match message {
            ServerMessage::Decision { decision, .. } => match &decision.kind {
                DecisionKind::PayMana(options) => Some(options.asked.as_deref().cloned()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

const REAPER: &str = "The Reaper, King No More";
const REAPER_LANDS: &[&str] = &["Prism", "Cinder Glade", "Cinder Glade", "Swamp", "Swamp"];

#[rstest]
#[case::the_reaper(REAPER, REAPER_LANDS, None)]
#[case::hybrid("Hybrid", &["Forest"], None)]
#[case::phyrexian_with_mana("Phyrexian", &["Forest"], None)]
#[case::a_treasure_beside_unused_lands("Red", &["Forest", "Mountain", "Treasure"], None)]
#[case::x_paid("X", &["Forest", "Mountain", "Mountain", "Swamp"], None)]
#[case::only_a_treasure("Red", &["Forest", "Treasure"], Some(AskedWhy::GivesUp(Vec::new())))]
#[case::only_life("Black Phyrexian", &["Forest"], Some(AskedWhy::Life(ManaSymbol::Phyrexian(Color::Black))))]
#[tokio::test(start_paused = true)]
async fn always_pay_for_me_asks_only_when_plain_mana_cannot_pay(
    #[values(2, 3, 4)] seats: usize,
    #[case] held: &str,
    #[case] lands: &[&str],
    #[case] expected: Option<AskedWhy>,
) {
    let sent = cast(
        table(seats, held, lands),
        seats,
        paying(false),
        FullControlMode::Off,
    )
    .await;
    let got: Vec<_> = asked(&sent)
        .into_iter()
        .map(|why| match why {
            // The Treasure's object id depends on the table; only the kind is checked.
            Some(AskedWhy::GivesUp(_)) => Some(AskedWhy::GivesUp(Vec::new())),
            other => other,
        })
        .collect();
    let wanted: Vec<_> = expected.into_iter().map(Some).collect();
    assert_eq!(got, wanted, "{sent:?}");
}

#[rstest]
#[case::only_a_treasure("Red", &["Forest", "Treasure"])]
#[case::only_life("Black Phyrexian", &["Forest"])]
#[tokio::test(start_paused = true)]
async fn even_with_other_costs_pays_what_plain_mana_cannot(
    #[values(2, 4)] seats: usize,
    #[case] held: &str,
    #[case] lands: &[&str],
) {
    let sent = cast(
        table(seats, held, lands),
        seats,
        paying(true),
        FullControlMode::Off,
    )
    .await;
    assert_eq!(asked(&sent), Vec::<Option<AskedWhy>>::new(), "{sent:?}");
}

#[rstest]
#[case::one_way("Red", &["Mountain", "Mountain", "Forest"], AutoChoices::default(), FullControlMode::Off, 0)]
#[case::two_ways("Hybrid", &["Mountain", "Forest"], AutoChoices::default(), FullControlMode::Off, 1)]
#[case::one_leaves_more("Red", &["Mountain", "Prism"], AutoChoices::default(), FullControlMode::Off, 0)]
#[case::a_treasure_could_pay("Red", &["Mountain", "Treasure"], AutoChoices::default(), FullControlMode::Off, 0)]
#[case::only_a_treasure_pays("Red", &["Forest", "Treasure"], AutoChoices::default(), FullControlMode::Off, 1)]
#[case::always_shown("Red", &["Mountain"], AutoChoices { show_payment: true, ..AutoChoices::default() }, FullControlMode::Off, 1)]
#[case::always_shown_though_one_leaves_more("Red", &["Mountain", "Prism"], AutoChoices { show_payment: true, ..AutoChoices::default() }, FullControlMode::Off, 1)]
#[case::full_control("Red", &["Mountain"], AutoChoices::default(), FullControlMode::Held, 1)]
#[case::full_control_though_one_leaves_more("Red", &["Mountain", "Prism"], AutoChoices::default(), FullControlMode::Held, 1)]
#[case::paid_for_me_all_the_same("Red", &["Mountain", "Prism"], AutoChoices { show_payment: true, ..paying(false) }, FullControlMode::Off, 0)]
#[tokio::test(start_paused = true)]
async fn a_payment_with_one_way_asks_nothing_unless_it_is_to_be_shown(
    #[values(2, 3, 4)] seats: usize,
    #[case] held: &str,
    #[case] lands: &[&str],
    #[case] choices: AutoChoices,
    #[case] mode: FullControlMode,
    #[case] questions: usize,
) {
    let sent = cast(table(seats, held, lands), seats, choices, mode).await;
    assert_eq!(asked(&sent).len(), questions, "{sent:?}");
}

/// "Pay for me when nothing I hold needs the mana", and "Always show the payment" when `shown`.
fn settled(shown: bool) -> AutoChoices {
    AutoChoices {
        pay_settled: true,
        show_payment: shown,
        ..AutoChoices::default()
    }
}

const BOTH: &[&str] = &["Mountain", "Forest"];

#[rstest]
#[case::nothing_held(&[], BOTH, settled(false), FullControlMode::Off, 0)]
#[case::the_mana_kept(&["Red"], BOTH, settled(false), FullControlMode::Off, 0)]
#[case::one_card_or_the_other(&["Red", "Green"], BOTH, settled(false), FullControlMode::Off, 1)]
#[case::enough_for_both(&["Red", "Green"], &["Mountain", "Forest", "Forest"], settled(false), FullControlMode::Off, 0)]
#[case::a_treasure_is_needed(&[], &["Swamp", "Treasure"], settled(false), FullControlMode::Off, 1)]
#[case::switched_off(&[], BOTH, AutoChoices::default(), FullControlMode::Off, 1)]
#[case::always_shown(&[], BOTH, settled(true), FullControlMode::Off, 1)]
#[case::full_control(&[], BOTH, settled(false), FullControlMode::Held, 1)]
#[tokio::test(start_paused = true)]
async fn a_payment_nothing_held_hangs_on_is_made_when_the_seat_asked_for_it(
    #[values(2, 4)] seats: usize,
    #[case] beside: &[&str],
    #[case] lands: &[&str],
    #[case] choices: AutoChoices,
    #[case] mode: FullControlMode,
    #[case] questions: usize,
) {
    let setup = table_beside(seats, "Hybrid", beside, lands);
    let sent = cast(setup, seats, choices, mode).await;
    assert_eq!(asked(&sent).len(), questions, "{sent:?}");
    let offered = sent
        .iter()
        .any(|m| matches!(m, ServerMessage::TakeBackOffer { offer: Some(_) }));
    assert_eq!(
        offered,
        questions == 0,
        "a spell paid for can be taken back"
    );
}
