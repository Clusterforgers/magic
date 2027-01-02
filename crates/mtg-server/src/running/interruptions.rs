//! Goal: whole games played through the table's own pace tell how often a player is stopped, what for, and whether they used it; at every kind of table no stop finds a seat with nothing it could do, and no payment is asked that can be made in one way only; with everything asked, the payments the table makes for a seat lead to one table whatever is answered, and nobody acts where the table passes for them.
//!
//! `STOPS_OUT=<file> STOPS_GAMES=<n> cargo test -p mtg-server --lib interruptions::count -- --ignored` plays `n` games of
//! each kind of table between Normal bots and writes one line for every question the table asks (`docs/ui-measure.md`,
//! Interruptions). With `STOPS_ALL=1` every seat is in Full Control, and `one_way` and `waits` mark what the table would answer
//! for it. `STOPS_ANSWERABLE=1` gives every seat the `Answerable` stack stops; `responds` marks, with either, whether
//! they would ask there. Every seat holds the stops of a new account; `STOPS_SKIP_IDLE=1` gives every seat "Skip stops with
//! nothing new to do", and `skips` marks, with either, the stops it takes away. `follows` tells of a question that comes
//! right after another with nothing learnt in between (`mtg_testkit::once`); `STOPS_ONCE=1` writes that alone, which is quick,
//! with what each payment puts at stake (`paying`, `research/paying.md`).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::mana::ManaCost;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::decision::{PayChoice, PriorityAction};
use mtg_engine::format::Commander;
use mtg_engine::setup::GameSetup;
use mtg_engine::{Answer, Decision, DecisionKind, Engine, GameState, draw_answers, own_answers};
use mtg_protocol::{AutoChoices, FullControlMode, StackStops, StateView, Stop};
use mtg_testkit::RandomBot;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::brain_decks::{Duel, duel_deck};
use mtg_testkit::fixture_decks::fixture_deck;
use mtg_testkit::once::Once;
use rstest::rstest;
use serde_json::{Value, json};

use super::{Halt, Running};
use crate::idle_stops;
use crate::pace::Pace;
use crate::stops::{self, Stops};
use crate::windows::{self, Verdict, Window};
use crate::yields::Yields;

/// The most turns a game is played for.
const TURNS: u32 = 40;

/// The kinds of tables counted.
const KINDS: [&str; 5] = ["commander", "built", "duel", "giant", "boss"];

/// A deck that players built: the owner's Commander deck, or one of 60 cards made for a duel, in turn.
fn built(place: usize) -> (Vec<Arc<CardDefinition>>, Vec<Arc<CardDefinition>>) {
    if place.is_multiple_of(2) {
        let deck = fixture_deck("owner").expect("the owner's deck is read");
        return (deck.commanders, deck.cards);
    }
    let duel = Duel::ALL[place / 2 % Duel::ALL.len()];
    (
        Vec::new(),
        duel_deck(duel).expect("the corpus has the deck"),
    )
}

/// The commander and the cards of the precon at `place` of the campaign's lists; a card the corpus lacks is left out.
fn precon(place: usize) -> (Vec<Arc<CardDefinition>>, Vec<Arc<CardDefinition>>) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../mtg-campaign/content/decks");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .expect("the campaign has decks")
        .map(|file| file.expect("a deck").path())
        .collect();
    files.sort();
    let text = std::fs::read_to_string(&files[place % files.len()]).expect("a deck reads");
    let list: Value = serde_json::from_str(&text).expect("a deck is JSON");
    let card = |name: &str| mtg_testkit::corpus::card(name).ok();
    let commanders: Vec<_> = list["commander"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|name| card(name.as_str()?))
        .collect();
    let mut cards = Vec::new();
    for entry in list["cards"].as_array().into_iter().flatten() {
        let name = entry[0].as_str().unwrap_or_default();
        if list["commander"]
            .as_array()
            .is_some_and(|own| own.iter().any(|one| one == name))
        {
            continue;
        }
        let count = entry[1].as_u64().unwrap_or(1);
        cards.extend(
            card(name)
                .into_iter()
                .flat_map(|one| vec![one; usize::try_from(count).unwrap_or(1)]),
        );
    }
    (commanders, cards)
}

/// The table of `kind` for `seed`.
fn table(kind: &str, seed: u64) -> GameSetup {
    let seats = match kind {
        "duel" => 2,
        "boss" => 3,
        _ => 4,
    };
    let from = usize::try_from(seed).unwrap_or(0) * 7;
    let (commanders, cards) = (0..seats)
        .map(|seat| match kind {
            "built" => built(from + seat),
            _ => precon(from + seat * 11),
        })
        .unzip();
    let teams = match kind {
        "giant" => Some(Teams::even(TeamMode::TwoHeadedGiant, 2, 2)),
        "boss" => serde_json::from_value(json!({"mode": "shared_turns", "seats": [0, 0, 1]})).ok(),
        _ => None,
    };
    let mut setup = GameSetup::new(Arc::new(Commander), seed, cards)
        .with_commanders(commanders)
        .with_house_rules(HouseRules {
            teams,
            ..HouseRules::default()
        });
    if kind == "boss" {
        setup.players[2].life = Some(80);
    }
    setup.validate_decks = false;
    setup
}

/// What a player tells apart on the table as `seat` sees it: every object by what it is and not by its number, and
/// every player's life, hand and counters.
fn sight(state: &GameState, seat: PlayerId) -> String {
    let view = StateView::for_player(state, seat);
    let mut told: Vec<String> = view
        .objects
        .iter()
        .map(|one| {
            let permanent = one.permanent.as_ref().map(|it| {
                let mut it = serde_json::to_value(it).unwrap_or_default();
                // The order in which things came is no difference a player sees.
                if let Some(it) = it.as_object_mut() {
                    it.remove("timestamp");
                    it.remove("attached_to");
                }
                it
            });
            format!(
                "{:?} {} {:?} {:?} {:?} {:?} {:?} {:?}",
                one.zone,
                one.name,
                one.owner,
                one.controller,
                one.power,
                one.toughness,
                one.keywords,
                permanent
            )
        })
        .collect();
    told.sort();
    for player in state.players() {
        let _ = write!(
            told[0],
            "| {} {}",
            player.life(),
            state.zone(mtg_engine::zones::Zone::Hand(player.id())).len()
        );
    }
    told.join("\n")
}

/// The table once `answer` was given and what is on the stack has resolved with nobody adding to it.
fn outcome(engine: &Engine, decision: &Decision, answer: &Answer) -> Option<String> {
    let mut engine = engine.clone();
    let mut random = RandomBot::new(11, 0);
    apply_answer(&mut engine, decision, answer.clone()).ok()?;
    for _ in 0..40 {
        let Some(next) = engine.decision().cloned() else {
            break;
        };
        let answer = match &next.kind {
            DecisionKind::Priority(_) if engine.state().stack().is_empty() => break,
            DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
            DecisionKind::PayMana(options) if options.auto_available => {
                Answer::PayMana(PayChoice::Auto)
            }
            _ => random.choose(&next),
        };
        apply_answer(&mut engine, &next, answer).ok()?;
    }
    Some(sight(engine.state(), decision.player))
}

/// Whether the answer pays with mana that hurts its player (the colors of a painland): never another way to pay where
/// one payment needs none of it (`mana_sole.rs`).
fn hurts(decision: &Decision, answer: &Answer) -> bool {
    let (
        DecisionKind::PayMana(options),
        Answer::PayMana(PayChoice::Manual(payment) | PayChoice::Complete(payment)),
    ) = (&decision.kind, answer)
    else {
        return false;
    };
    let mut hurting = options.sources.iter().filter(|option| option.only_hurts);
    hurting.any(|option| payment.taps.contains(&option.source))
}

/// How many different answers of `decision` were tried and how many different tables they lead to, but for payments
/// that hurt for nothing.
fn differs(engine: &Engine, decision: &Decision, given: &Answer) -> (usize, usize) {
    let mut answers = vec![given.clone()];
    for draw in 0..16 {
        let answer = RandomBot::new(draw, 5).choose(decision);
        let back = format!("{answer:?}");
        if !back.contains("Cancel")
            && !back.contains("Undo")
            && !hurts(decision, &answer)
            && !answers.contains(&answer)
        {
            answers.push(answer);
        }
    }
    let tables: BTreeSet<_> = answers
        .iter()
        .filter_map(|one| outcome(engine, decision, one))
        .collect();
    (answers.len(), tables.len())
}

/// What `player` could still pay for: the cards in hand, what the table holds of theirs (abilities, the command zone, the
/// graveyard), both also two at a time, and the cards of the library, which could be drawn.
fn wants(state: &GameState, player: PlayerId) -> [Vec<ManaCost>; 3] {
    use mtg_engine::zones::Zone;
    let of = |zone: Zone| -> Vec<ManaCost> {
        let cards = state.zone(zone).iter().filter_map(|id| state.object(*id));
        let faces = cards.flat_map(|one| one.card().faces.iter());
        faces.filter_map(|face| face.mana_cost.clone()).collect()
    };
    let hand = of(Zone::Hand(player));
    let mut board = of(Zone::Command(player));
    board.extend(of(Zone::Graveyard(player)));
    for one in state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| state.object(*id))
        .filter(|one| one.controller() == player)
    {
        for ability in one.card().faces.iter().flat_map(|face| face.rules.iter()) {
            if let mtg_cards::ability::Ability::Activated { cost, .. } = &**ability {
                board.extend(cost.0.iter().filter_map(|item| match item {
                    mtg_cards::cost::CostItem::Mana(mana) => Some(mana.rest().clone()),
                    _ => None,
                }));
            }
        }
    }
    let twice = |costs: Vec<ManaCost>| {
        let two = |one: &ManaCost, other: &ManaCost| {
            ManaCost::from_symbols(one.symbols().iter().chain(other.symbols()).copied())
        };
        let mut all = costs.clone();
        for (at, one) in costs.iter().enumerate() {
            all.extend(costs[at + 1..].iter().map(|other| two(one, other)));
        }
        all
    };
    let mut deck = of(Zone::Library(player));
    deck.sort_by_key(ToString::to_string);
    deck.dedup();
    [twice(hand), twice(board), deck]
}

/// What the answers to a payment leave: for the hand, the table and the library, in how many ways they differ in what
/// could still be paid for; whether the table would pay by itself, and what another payment could pay for then.
fn leaves(engine: &Engine, decision: &Decision, given: &Answer) -> Value {
    let wants = wants(engine.state(), decision.player);
    let best = engine.best_payment();
    let mut answers = vec![given.clone(), Answer::PayMana(PayChoice::Auto)];
    for draw in 0..24 {
        let answer = RandomBot::new(draw, 5).choose(decision);
        let back = format!("{answer:?}");
        if !back.contains("Cancel") && !back.contains("Undo") && !answers.contains(&answer) {
            answers.push(answer);
        }
    }
    let left = |answer: &Answer| -> Option<[Vec<bool>; 3]> {
        let mut engine = engine.clone();
        apply_answer(&mut engine, decision, answer.clone()).ok()?;
        let paid = |costs: &Vec<ManaCost>| {
            mtg_engine::mana_best::could_pay(engine.state(), decision.player, costs)
        };
        Some([paid(&wants[0]), paid(&wants[1]), paid(&wants[2])])
    };
    let all: Vec<_> = answers.iter().filter_map(left).collect();
    let ways = |at: usize| {
        all.iter()
            .map(|one| &one[at])
            .collect::<BTreeSet<_>>()
            .len()
    };
    let own = best
        .as_ref()
        .and_then(|payment| left(&Answer::PayMana(PayChoice::Manual(payment.clone()))));
    let lost: Vec<String> = own.as_ref().map_or_else(Vec::new, |own| {
        (0..3)
            .flat_map(|at| (0..own[at].len()).map(move |n| (at, n)))
            .filter(|(at, n)| !own[*at][*n] && all.iter().any(|one| one[*at][*n]))
            .map(|(at, n)| format!("{at} {}", wants[at][n]))
            .collect()
    });
    let DecisionKind::PayMana(options) = &decision.kind else {
        return Value::Null;
    };
    let sources: BTreeSet<String> = options
        .sources
        .iter()
        .map(|one| {
            let mut told = name(engine.state(), one.source.object);
            for (is, word) in [
                (one.extra, "extra"),
                (one.only_hurts, "hurts"),
                (one.sacrifice, "given up"),
                (one.tapless, "tapless"),
                (one.is_costly(), "costly"),
                (one.other_use, "used"),
                (one.repeat, "again"),
                (!one.only.is_empty(), "restricted"),
                (!one.takes.is_empty(), "takes"),
            ] {
                if is {
                    told += " +";
                    told += word;
                }
            }
            format!("{told} {:?}", one.made())
        })
        .collect();
    json!({
        "cost": options.cost.to_string(), "sources": sources,
        "hand": ways(0), "board": ways(1), "deck": ways(2), "ways": all.len(),
        "best": best.is_some(), "made": own.is_some(), "lost": lost,
    })
}

/// How a payment is asked of its player: whether the table makes it by itself, what the proposed one takes beside plain
/// mana and what the ways to pay differ in (`mana_stakes.rs`).
fn paying(engine: &Engine, decision: &Decision) -> Value {
    let DecisionKind::PayMana(options) = &decision.kind else {
        return Value::Null;
    };
    let state = engine.state();
    let stakes = engine.payment_stakes().map(|found| {
        let wants: Vec<_> = (found.wants.iter())
            .map(|(one, kept)| json!([name(state, one.object), one.ability, kept]))
            .collect();
        json!({
            "wants": wants, "plain": found.plain, "others_give": found.others_give,
            "settled": found.settled, "equal": found.equal,
        })
    });
    let proposal = options.proposal.as_deref();
    let taps = |test: fn(&mtg_engine::mana::ManaOption) -> bool| {
        proposal.is_some_and(|it| {
            (options.sources.iter()).any(|one| it.taps.contains(&one.source) && test(one))
        })
    };
    json!({
        "pays": format!("{:?}", mtg_testkit::once::Pays::of(engine)), "one_way": engine.pays_one_way(), "best": engine.best_payment().is_some(),
        "announced": engine.announcement().is_some(), "cost": options.cost.to_string(),
        "stakes": stakes, "asked": options.asked.as_ref().map(|why| format!("{why:?}")),
        "help": !options.help().is_empty(), "pool": !options.pool.is_empty(),
        "used": taps(|one| one.other_use), "gone": taps(mtg_engine::mana::ManaOption::gives_up),
        "life": proposal.is_some_and(|it| it.life > 0),
        "restricted": options.sources.iter().any(|one| !one.only.is_empty()),
    })
}

/// The name of an object, as the log tells it.
fn name(state: &GameState, id: mtg_core::ids::ObjectId) -> String {
    state
        .object(id)
        .and_then(|one| mtg_protocol::ObjectView::name_of(state, one.controller(), id))
        .unwrap_or_default()
}

/// Whether the table would ask the seat of `decision` with the stops of a new account, out of Full Control, and would not
/// with "Skip stops with nothing new to do" on.
fn skipped(engine: &Engine, decision: &Decision, stops: &Stops) -> bool {
    let seat = decision.player;
    let asks = |skip_idle| {
        let mut stops = stops.clone();
        stops.set_full_control(seat, FullControlMode::Off);
        stops.set_auto_choices(
            seat,
            AutoChoices {
                skip_idle,
                ..AutoChoices::default()
            },
        );
        let mut yields = Yields::new(engine.state().players().len());
        windows::verdict(decision, &stops, &mut yields, engine.state()) == Verdict::Ask
    };
    asks(false) && !asks(true)
}

/// Whether a lasting stop of `seat` asks it where the game stands.
fn pinned(state: &GameState, stops: &Stops, seat: PlayerId) -> bool {
    let window = Window::at(state, seat);
    stops.lasting(seat, window.side(), window.step) == Some(true)
}

/// Gives `seat` the stops of a new account.
fn pin(stops: &mut Stops, seat: PlayerId) {
    let pinned: Vec<Stop> =
        serde_json::from_value(mtg_db::default_stops()).expect("the stops of a new account read");
    for stop in pinned {
        stops.set(seat, stop).expect("a player gets priority there");
    }
}

/// What is asked and what was answered, as one line.
fn line(engine: &Engine, decision: &Decision, answer: &Answer, stops: &Stops) -> Value {
    let state = engine.state();
    let turn = state.turn();
    let seat = decision.player;
    let mut line = json!({
        "turn": turn.number(), "step": format!("{:?}", turn.step()), "seat": seat.index(),
        "own": state.is_active(seat), "kind": decision.kind.name(), "stack": state.stack().len(),
    });
    if let Some(top) = state.stack().last() {
        line["top"] = json!(name(state, *top));
        line["mine"] = json!(
            state
                .object(*top)
                .is_some_and(|one| one.controller() == seat)
        );
        line["others"] = json!(state.stack().iter().any(|id| {
            state
                .object(*id)
                .is_some_and(|one| one.controller() != seat)
        }));
    }
    line["one_way"] = json!(engine.pays_one_way());
    if let DecisionKind::Priority(options) = &decision.kind {
        line["can_act"] = json!(options.can_act);
        line["waits"] = json!(
            Window::at(state, seat).others_do() && draw_answers::only_waits(state, seat, options)
        );
        line["pinned"] = json!(pinned(state, stops, seat));
        line["quiet"] = json!(stops.quiet());
        line["skips"] = json!(skipped(engine, decision, stops));
        line["responds"] = json!(own_answers::may_respond(state, seat, options));
        let names = |ids: &[mtg_core::ids::ObjectId]| {
            ids.iter().map(|id| name(state, *id)).collect::<Vec<_>>()
        };
        line["lands"] = json!(names(&options.playable_lands));
        line["cast"] = json!(names(&options.castable));
        line["abilities"] = json!(
            options
                .abilities
                .iter()
                .filter(|one| !mtg_engine::payment_mana(state, **one))
                .map(|one| format!("{} {:?}", name(state, one.object), one.ability))
                .collect::<Vec<_>>()
        );
        if state.stack().last().is_some_and(|top| {
            state
                .object(*top)
                .is_some_and(|one| one.controller() != seat)
        }) {
            let rules = |one: &&mtg_engine::abilities::AbilityRef| {
                let zone = state
                    .object(one.object)
                    .map(mtg_engine::object::GameObject::zone);
                let rules = mtg_engine::ability_reader::ability(state, **one);
                json!([name(state, one.object), format!("{zone:?}"), rules])
            };
            line["rules"] = json!(
                options
                    .abilities
                    .iter()
                    .filter(|one| !mtg_engine::payment_mana(state, **one))
                    .map(|one| rules(&one))
                    .collect::<Vec<_>>()
            );
        }
        let mut more = serde_json::to_value(options).unwrap_or_default();
        if let Some(more) = more.as_object_mut() {
            for shown in [
                "playable_lands",
                "castable",
                "abilities",
                "mana_abilities",
                "unplayable",
                "inactive",
            ] {
                more.remove(shown);
            }
            more.retain(|_, held| !(held.is_null() || *held == json!([]) || *held == json!(false)));
        }
        line["more"] = more;
        line["did"] = json!(match answer {
            Answer::Priority(PriorityAction::Pass) => String::from("pass"),
            other => format!("{other:?}").chars().take(120).collect(),
        });
    } else {
        let (tried, tables) = differs(engine, decision, answer);
        line["tried"] = json!(tried);
        line["tables"] = json!(tables);
        line["asked"] = json!(
            format!("{:?}", decision.kind)
                .chars()
                .take(3000)
                .collect::<String>()
        );
        line["did"] = json!(format!("{answer:?}").chars().take(160).collect::<String>());
        if matches!(decision.kind, DecisionKind::PayMana(_)) {
            line["pays"] = leaves(engine, decision, answer);
        }
        line["resolving"] = json!(state.resolving().map(|one| name(state, one.object())));
    }
    line
}

/// Plays the table of `kind` and `seed` between Normal bots, the table passing as it does for people who set nothing,
/// for `turns` turns, and tells every question it asks.
fn play(
    kind: &str,
    seed: u64,
    turns: u32,
    mode: FullControlMode,
    choices: AutoChoices,
) -> Vec<Value> {
    let pace = Pace {
        auto_pass: true,
        ..Pace::MANUAL
    };
    let setup = table(kind, seed);
    let seats = setup.players.len();
    let mut running = Running::new(Engine::new(setup).expect("the table starts"), pace);
    let (mut stops, mut yields) = (Stops::with_mode(seats, mode), Yields::new(seats));
    for seat in 0..seats {
        stops.set_auto_choices(PlayerId::from_index(seat), choices);
        pin(&mut stops, PlayerId::from_index(seat));
    }
    let mut brains: Vec<_> = (0..seats)
        .map(|seat| {
            brain(
                Level::Normal,
                seed * 8 + seat as u64,
                PlayerId::from_index(seat),
                false,
            )
        })
        .collect();
    let mut told = Vec::new();
    let once_only = std::env::var_os("STOPS_ONCE").is_some();
    let mut once = Once::default();
    loop {
        let mut events = Vec::new();
        if running.skip_idle(&mut events, &mut stops, &mut yields) == Halt::Dwell {
            break;
        }
        let Some(decision) = running.engine.decision().cloned() else {
            break;
        };
        if running.engine.state().turn().number() > turns {
            break;
        }
        let answer = brains[decision.player.index()].choose(&decision, Some(&running.engine));
        let followed = once.followed.len();
        once.look(&running.engine);
        let mut told_of = if once_only {
            json!({
                "turn": running.engine.state().turn().number(), "kind": decision.kind.name(),
                "paying": paying(&running.engine, &decision),
            })
        } else {
            line(&running.engine, &decision, &answer, &stops)
        };
        told_of["game"] = json!(format!("{kind}-{seed}"));
        if let Some(after) = once.followed.get(followed) {
            told_of["follows"] = json!({
                "cause": format!("{:?}", after.cause), "place": after.place, "card": after.after.card,
                "play": format!("{:?}", after.after.play), "joined": after.joined, "kinds": [after.before.kind, after.after.kind],
                "words": [after.before.words, after.after.words],
            });
        }
        told.push(told_of);
        // The stops follow an answer as they do at a table (`GameActor::publish_with`).
        let passed = matches!(answer, Answer::Priority(PriorityAction::Pass));
        let at = stops::place(running.engine.state());
        let on_stack = stops::by_hand_on_stack(running.engine.state());
        let Ok(events) = apply_answer(&mut running.engine, &decision, answer) else {
            break;
        };
        stops.left(
            at,
            idle_stops::asked_to_attack(Some(&decision)).is_some(),
            &events,
        );
        stops.resolved(&on_stack, &events);
        if passed {
            stops.passed(decision.player);
        }
    }
    told
}

#[rstest]
fn a_stop_is_a_moment_to_act_and_a_payment_a_choice(
    #[values("commander", "duel", "giant", "boss")] kind: &str,
) {
    // A lasting stop asks a seat that cannot act too, unless the seat wants none of those.
    let choices = AutoChoices {
        skip_idle: true,
        ..AutoChoices::default()
    };
    let told = play(kind, 3, 6, FullControlMode::Off, choices);
    let stops: Vec<_> = told
        .iter()
        .filter(|one| one["kind"] == "priority")
        .collect();
    assert!(stops.len() > 6, "{kind}: a game stops its players");
    for one in stops {
        assert_eq!(one["can_act"], true, "{one}");
    }
    for one in told {
        assert_eq!(one["one_way"], false, "{one}");
    }
}

#[rstest]
fn what_the_table_answers_for_a_seat_was_no_choice(
    #[values("commander", "built", "duel", "giant", "boss")] kind: &str,
    #[values(5, 6)] seed: u64,
) {
    let told = play(kind, seed, 8, FullControlMode::Held, AutoChoices::default());
    let paid = told.iter().filter(|one| one["one_way"] == true);
    let mut payments = 0;
    for one in paid {
        payments += 1;
        assert!(one["tables"].as_u64() < Some(2), "{one}");
    }
    assert!(payments > 0, "{kind}: some payment has one way");
    // What another payment would have left to do in this turn, with a card of the hand, the board or the library, is there.
    for one in told.iter().filter(|one| one["pays"]["best"] == true) {
        assert_eq!(one["pays"]["lost"], json!([]), "{one}");
    }
    for one in told.iter().filter(|one| one["waits"] == true) {
        assert_eq!(one["did"], "pass", "{one}");
    }
}

/// Writes every question of the games asked for to `STOPS_OUT`.
#[test]
#[ignore = "a measure"]
fn count() {
    let out = std::env::var("STOPS_OUT").expect("STOPS_OUT names the file to write");
    let games: u64 =
        std::env::var("STOPS_GAMES").map_or(6, |text| text.parse().expect("a number of games"));
    // Full Control asks everything, so what the table's own rules would answer can be judged by what was done there.
    let mode = match std::env::var_os("STOPS_ALL") {
        Some(_) => FullControlMode::Held,
        None => FullControlMode::Off,
    };
    let choices = AutoChoices {
        stack_stops: match std::env::var_os("STOPS_ANSWERABLE") {
            Some(_) => StackStops::Answerable,
            None => StackStops::All,
        },
        skip_idle: std::env::var_os("STOPS_SKIP_IDLE").is_some(),
        ..AutoChoices::default()
    };
    let from: u64 =
        std::env::var("STOPS_FROM").map_or(1, |text| text.parse().expect("the first seed"));
    let tables: Vec<_> = KINDS
        .iter()
        .flat_map(|kind| (from..from + games).map(move |seed| (*kind, seed)))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let told = std::sync::Mutex::new(String::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            std::thread::Builder::new()
                .stack_size(64 << 20)
                .spawn_scoped(scope, || {
                    while let Some((kind, seed)) =
                        tables.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        let lines = play(kind, *seed, TURNS, mode, choices);
                        let mut told = told.lock().expect("no writer failed");
                        for line in lines {
                            let _ = writeln!(told, "{line}");
                        }
                    }
                })
                .expect("a thread starts");
        }
    });
    std::fs::write(out, told.into_inner().expect("no writer failed")).expect("the file is written");
}
