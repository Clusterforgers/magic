//! Goal: tables of small logs written by hand pin each definition: places and who knocked out whom for every way to lose, first blood and biggest hit, spells and counterspells, whose doing a creature's death is, lands missed and left idle, mana lost, extra cards, attacks and where they went, changes of control, teams, face-down cards without a name, tokens by the face that is up, and an unknown event that is skipped and counted.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::definition::Layout;
use mtg_cards::vanilla::{basic_land, creature};
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::house::HouseRules;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaType;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::combat::{AttackTarget, DamageForm, DamageTarget};
use mtg_engine::events::{DeathCause, ResolutionOutcome, ZoneCause};
use mtg_engine::format::Normal;
use mtg_engine::player::LossReason;
use mtg_engine::state::GameResult;
use mtg_engine::tokens::TokenCreated;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Event, GameSetup, GameState};
use mtg_protocol::rest::StatKey;
use mtg_stats::{GameFacts, Table, fold, fold_stored};
use rstest::rstest;
use serde_json::json;

/// Every seat's deck: one of each of these.
const CARDS: [&str; 5] = ["Bear", "Ogre", "Bolt", "Oath", "Forest"];

fn deck() -> Vec<Arc<CardDefinition>> {
    vec![
        creature("Bear", 1, &[Color::Green], 2, 2),
        creature("Ogre", 2, &[Color::Red], 3, 3),
        Arc::new(CardDefinition::new("Bolt").with_type(CardType::Instant)),
        Arc::new(CardDefinition::new("Oath").with_type(CardType::Enchantment)),
        basic_land(Color::Green),
    ]
}

/// A setup of `seats` seats that each play `deck`.
pub(crate) fn setup_of(
    deck: &[Arc<CardDefinition>],
    seats: usize,
    mode: Option<TeamMode>,
) -> GameSetup {
    let mut setup = GameSetup::new(Arc::new(Normal), 1, vec![deck.to_vec(); seats]);
    setup.validate_decks = false;
    if let Some(mode) = mode {
        setup = setup.with_house_rules(HouseRules {
            teams: Some(Teams::even(mode, 2, 2)),
            ..HouseRules::default()
        });
    }
    setup
}

/// A table of `seats` seats with the ids of its cards.
pub(crate) struct Seats {
    pub(crate) setup: GameSetup,
    state: GameState,
}

pub(crate) fn p(seat: usize) -> PlayerId {
    PlayerId::from_index(seat)
}

impl Seats {
    pub(crate) fn new(seats: usize, mode: Option<TeamMode>) -> Seats {
        let setup = setup_of(&deck(), seats, mode);
        let state = GameState::from_setup(&setup).unwrap();
        Seats { setup, state }
    }

    pub(crate) fn id(&self, seat: usize, card: &str) -> ObjectId {
        assert!(CARDS.contains(&card));
        self.state
            .objects()
            .find(|object| object.owner() == p(seat) && object.whole_card().name == card)
            .unwrap()
            .id()
    }

    fn fold(&self, events: &[Event]) -> GameFacts {
        let table = Table::from_setup(&self.setup).unwrap();
        let facts = fold(&table, events);
        let stored = events
            .iter()
            .map(|event| serde_json::to_value(event).unwrap());
        assert_eq!(
            fold_stored(&table, stored),
            facts,
            "the stored form says the same"
        );
        facts
    }

    /// The card is on the battlefield since before the game's first turn.
    pub(crate) fn there(&self, seat: usize, card: &str) -> Event {
        Event::ZoneChanged {
            object: self.id(seat, card),
            from: Zone::Library(p(seat)),
            to: Zone::Battlefield,
            cause: ZoneCause::Moved,
        }
    }

    pub(crate) fn hits(
        &self,
        seat: usize,
        card: &str,
        other: usize,
        amount: u32,
        form: DamageForm,
    ) -> Event {
        Event::DamageDealt {
            source: self.id(seat, card),
            target: DamageTarget::Player(p(other)),
            amount,
            deathtouch: false,
            form,
            toxic: 0,
            unpreventable: false,
        }
    }

    pub(crate) fn hit(&self, seat: usize, card: &str, other: usize, amount: u32) -> Event {
        self.hits(seat, card, other, amount, DamageForm::Normal)
    }

    pub(crate) fn cast(&self, seat: usize, card: &str) -> Event {
        Event::SpellCast {
            player: p(seat),
            object: self.id(seat, card),
            choices: mtg_engine::choose::Choices::default(),
        }
    }

    pub(crate) fn begins(&self, seat: usize, card: &str) -> Event {
        Event::ResolutionBegan {
            object: self.id(seat, card),
        }
    }

    pub(crate) fn ends(&self, seat: usize, card: &str, outcome: ResolutionOutcome) -> Event {
        Event::ResolutionEnded {
            object: self.id(seat, card),
            outcome,
        }
    }

    pub(crate) fn dies(&self, seat: usize, card: &str, cause: DeathCause) -> Event {
        Event::CreatureDied {
            object: self.id(seat, card),
            cause,
        }
    }
}

pub(crate) fn turn(number: u32, active: usize) -> Event {
    Event::TurnBegan {
        number,
        active: p(active),
        extra: false,
    }
}

pub(crate) fn step(step: Step) -> Event {
    Event::StepBegan { step }
}

pub(crate) fn out(seat: usize, reason: LossReason) -> Event {
    Event::PlayerLost {
        player: p(seat),
        reason,
    }
}

pub(crate) fn won(seat: usize) -> Event {
    Event::GameEnded {
        result: GameResult::Winner(p(seat)),
    }
}

fn places(facts: &GameFacts) -> Vec<(u32, bool)> {
    facts
        .seats
        .iter()
        .map(|seat| (seat.place, seat.won))
        .collect()
}

#[test]
fn a_table_lays_out_the_cards_by_the_ids_of_the_engine() {
    let seats = Seats::new(3, None);
    assert_eq!(Table::from_setup(&seats.setup).unwrap().seats(), 3);
    let facts = seats.fold(&[turn(1, 0), seats.cast(2, "Ogre"), won(2)]);
    assert_eq!(facts.seats[2].cards[0].card.name, "Ogre");
    assert!(facts.ended);
    assert!(!seats.fold(&[turn(1, 0)]).ended);
}

/// The way seat 1 of three goes out, whose doing it is, seen after `before`.
#[rstest]
#[case::damage("damage", LossReason::ZeroLife, Some(0))]
#[case::infect("infect", LossReason::Poison, Some(0))]
#[case::commander("damage", LossReason::CommanderDamage, Some(0))]
#[case::drain("drain", LossReason::ZeroLife, Some(0))]
#[case::own_spell("own drain", LossReason::ZeroLife, None)]
#[case::paid("paid", LossReason::ZeroLife, None)]
#[case::own_draw("own draw", LossReason::EmptyLibrary, None)]
#[case::forced_draw("forced draw", LossReason::EmptyLibrary, Some(0))]
#[case::effect("effect", LossReason::Format("Bolt".into()), Some(0))]
#[case::conceded("damage", LossReason::Conceded, None)]
fn a_knock_out_goes_to_the_opponent_behind_the_loss(
    #[case] before: &str,
    #[case] reason: LossReason,
    #[case] by: Option<usize>,
) {
    let seats = Seats::new(3, None);
    let resolved = ResolutionOutcome::Resolved;
    let mut log = vec![turn(1, 0), seats.there(0, "Bear")];
    match before {
        "damage" => log.push(seats.hit(0, "Bear", 1, 20)),
        "infect" => log.push(seats.hits(0, "Bear", 1, 10, DamageForm::Infect)),
        "drain" | "own drain" => {
            let caster = usize::from(before == "own drain");
            log.extend([
                seats.cast(caster, "Bolt"),
                seats.begins(caster, "Bolt"),
                Event::LifeLost {
                    player: p(1),
                    amount: 20,
                },
                seats.ends(caster, "Bolt", resolved),
            ]);
        }
        // Hurt by an opponent first: the last blow counts, and that is its own.
        "paid" => log.extend([
            seats.hit(0, "Bear", 1, 2),
            Event::LifePaid {
                player: p(1),
                amount: 18,
                beyond: 0,
            },
        ]),
        "own draw" => log.push(Event::DrewFromEmptyLibrary { player: p(1) }),
        "forced draw" => log.extend([
            seats.cast(0, "Bolt"),
            seats.begins(0, "Bolt"),
            Event::DrewFromEmptyLibrary { player: p(1) },
            seats.ends(0, "Bolt", resolved),
        ]),
        _ => log.extend([seats.cast(0, "Bolt"), seats.begins(0, "Bolt")]),
    }
    log.extend([
        out(1, reason),
        turn(2, 2),
        out(2, LossReason::Conceded),
        won(0),
    ]);
    let facts = seats.fold(&log);
    assert_eq!(facts.seats[1].out_by, by);
    assert_eq!(facts.seats[1].out_on_turn, Some(1));
    let knock_outs = i32::from(by.is_some());
    assert_eq!(facts.seats[0].value(StatKey::KnockOuts), knock_outs);
    assert_eq!(places(&facts), [(1, true), (3, false), (2, false)]);
}

#[rstest]
#[case::one_after_another(vec![vec![1], vec![2], vec![3]], Some(0), &[1, 4, 3, 2])]
#[case::two_at_once(vec![vec![1], vec![2, 3]], Some(0), &[1, 4, 2, 2])]
#[case::all_opponents_at_once(vec![vec![1, 2, 3]], Some(0), &[1, 2, 2, 2])]
#[case::won_with_everybody_in(vec![], Some(2), &[2, 2, 1, 2])]
#[case::a_draw_of_the_last_two(vec![vec![1], vec![2], vec![0, 3]], None, &[1, 4, 3, 1])]
fn places_follow_the_order_of_going_out(
    #[case] groups: Vec<Vec<usize>>,
    #[case] winner: Option<usize>,
    #[case] expected: &[u32],
) {
    let seats = Seats::new(4, None);
    let mut log = vec![turn(1, 0)];
    for (at, group) in groups.iter().enumerate() {
        log.push(turn(u32::try_from(at).unwrap() + 2, 0));
        log.extend(group.iter().map(|seat| out(*seat, LossReason::ZeroLife)));
    }
    log.push(Event::GameEnded {
        result: winner.map_or(GameResult::Draw, |seat| GameResult::Winner(p(seat))),
    });
    let facts = seats.fold(&log);
    let found: Vec<u32> = facts.seats.iter().map(|seat| seat.place).collect();
    assert_eq!(found, expected);
    for (index, seat) in facts.seats.iter().enumerate() {
        assert_eq!(seat.won, Some(index) == winner);
    }
}

#[test]
fn a_team_wins_and_falls_together_and_never_knocks_out_its_own() {
    let seats = Seats::new(4, Some(TeamMode::Teams));
    let teams = seats.setup.house_rules.teams.clone().unwrap().seats;
    let mate = (1..4).find(|seat| teams[*seat] == teams[0]).unwrap();
    let foes: Vec<usize> = (1..4).filter(|seat| teams[*seat] != teams[0]).collect();
    let log = [
        turn(1, 0),
        seats.there(0, "Bear"),
        seats.hit(0, "Bear", mate, 20),
        out(mate, LossReason::ZeroLife),
        turn(2, 0),
        seats.hit(0, "Bear", foes[0], 20),
        out(foes[0], LossReason::ZeroLife),
        turn(3, 0),
        seats.hit(0, "Bear", foes[1], 20),
        out(foes[1], LossReason::ZeroLife),
        Event::GameEnded {
            result: GameResult::Team(teams[0]),
        },
    ];
    let facts = seats.fold(&log);
    assert_eq!(facts.teams, Some(teams));
    for seat in [0, mate] {
        assert_eq!((facts.seats[seat].place, facts.seats[seat].won), (1, true));
    }
    for seat in &foes {
        assert_eq!(
            (facts.seats[*seat].place, facts.seats[*seat].won),
            (2, false)
        );
    }
    assert_eq!(facts.seats[mate].out_by, None);
    assert_eq!(facts.seats[mate].value(StatKey::DamageTaken), 0);
    assert_eq!(facts.seats[0].value(StatKey::KnockOuts), 2);
    assert_eq!(facts.seats[0].value(StatKey::DamageToPlayers), 40);
}

#[test]
fn damage_counts_for_the_dealer_the_taker_and_the_card() {
    let seats = Seats::new(3, None);
    let log = [
        turn(1, 0),
        seats.there(0, "Bear"),
        seats.there(0, "Ogre"),
        seats.there(1, "Bear"),
        step(Step::CombatDamage),
        seats.hit(0, "Bear", 1, 2),
        seats.hit(0, "Ogre", 2, 3),
        turn(2, 1),
        step(Step::Main1),
        seats.hit(1, "Bear", 0, 5),
        // Its own source hurts it: no opponent dealt that.
        seats.hit(1, "Bear", 1, 4),
        won(0),
    ];
    let facts = seats.fold(&log);
    let [first, second, third] = &facts.seats[..] else {
        panic!()
    };
    let value = |seat: &mtg_stats::SeatFacts, key| seat.value(key);
    assert_eq!(value(first, StatKey::DamageToPlayers), 5);
    assert_eq!(value(first, StatKey::CombatDamage), 5);
    assert_eq!(value(first, StatKey::BiggestHit), 3);
    assert_eq!(first.hit_card.as_ref().unwrap().name, "Ogre");
    assert_eq!(value(first, StatKey::FirstBlood), 1);
    assert_eq!(value(first, StatKey::LowestLife), 15);
    assert_eq!(first.against(1).unwrap().damage, 2);
    assert_eq!(first.against(2).unwrap().damage, 3);
    assert_eq!(value(second, StatKey::CombatDamage), 0);
    assert_eq!(value(second, StatKey::DamageToPlayers), 5);
    assert_eq!(value(second, StatKey::DamageTaken), 2);
    assert_eq!(value(second, StatKey::FirstBlood), 0);
    assert_eq!(value(second, StatKey::LowestLife), 14);
    assert_eq!(
        (first.hurt_on_turn, second.hurt_on_turn),
        (Some(2), Some(1))
    );
    assert_eq!(value(third, StatKey::DamageTaken), 3);
}

#[test]
fn a_countered_spell_counts_for_the_one_who_countered_it() {
    let seats = Seats::new(2, None);
    let log = [
        turn(1, 0),
        seats.cast(0, "Bear"),
        seats.cast(1, "Bolt"),
        seats.begins(1, "Bolt"),
        seats.ends(0, "Bear", ResolutionOutcome::Countered),
        seats.ends(1, "Bolt", ResolutionOutcome::Resolved),
        // Countering an own spell is no answer to anybody.
        seats.cast(1, "Oath"),
        seats.cast(1, "Bolt"),
        seats.begins(1, "Bolt"),
        seats.ends(1, "Oath", ResolutionOutcome::Countered),
        seats.ends(1, "Bolt", ResolutionOutcome::Resolved),
        won(1),
    ];
    let facts = seats.fold(&log);
    let (caster, other) = (&facts.seats[0], &facts.seats[1]);
    assert_eq!(caster.value(StatKey::SpellsCast), 1);
    assert_eq!(caster.value(StatKey::CreatureSpells), 1);
    assert_eq!(caster.value(StatKey::Counterspells), 0);
    assert_eq!(other.value(StatKey::Counterspells), 1);
    assert_eq!(other.value(StatKey::SpellsCast), 3);
    assert_eq!(other.value(StatKey::InstantSpells), 2);
    assert_eq!(other.value(StatKey::EnchantmentSpells), 1);
    assert_eq!(other.against(0).unwrap().removal, 1);
    let bolt = other
        .cards
        .iter()
        .find(|card| card.card.name == "Bolt")
        .unwrap();
    assert_eq!(bolt.casts, 2);
}

/// How the bear of seat 1 leaves, whether seat 0 gets the kill, and whether it counts as removal.
#[rstest]
#[case::fight("fight", 1, 0)]
#[case::destroyed("destroyed", 1, 1)]
#[case::bounced("bounced", 0, 1)]
#[case::own_sacrifice("own sacrifice", 0, 0)]
#[case::nobody("nobody", 0, 0)]
fn a_creature_that_goes_is_somebodys_doing(
    #[case] how: &str,
    #[case] killed: i32,
    #[case] removed: i32,
) {
    let seats = Seats::new(2, None);
    let bear = seats.id(1, "Bear");
    let moves = |to, cause| Event::ZoneChanged {
        object: bear,
        from: Zone::Battlefield,
        to,
        cause,
    };
    let grave = Zone::Graveyard(p(1));
    let mut log = vec![turn(1, 0), seats.there(0, "Ogre"), seats.there(1, "Bear")];
    match how {
        "fight" => log.extend([
            step(Step::CombatDamage),
            Event::DamageDealt {
                source: seats.id(0, "Ogre"),
                target: DamageTarget::Object(bear),
                amount: 3,
                deathtouch: false,
                form: DamageForm::Normal,
                toxic: 0,
                unpreventable: false,
            },
            seats.dies(1, "Bear", DeathCause::LethalDamage),
        ]),
        "destroyed" => log.extend([
            seats.cast(0, "Bolt"),
            seats.begins(0, "Bolt"),
            moves(grave, ZoneCause::Destroyed),
            seats.ends(0, "Bolt", ResolutionOutcome::Resolved),
        ]),
        "bounced" => log.extend([
            seats.cast(0, "Bolt"),
            seats.begins(0, "Bolt"),
            moves(Zone::Hand(p(1)), ZoneCause::Moved),
        ]),
        "own sacrifice" => log.extend([
            seats.cast(1, "Bolt"),
            seats.begins(1, "Bolt"),
            moves(grave, ZoneCause::Sacrificed),
        ]),
        _ => log.push(seats.dies(1, "Bear", DeathCause::ZeroToughness)),
    }
    log.push(won(0));
    let facts = seats.fold(&log);
    let lost = i32::from(how != "bounced");
    assert_eq!(facts.seats[1].value(StatKey::CreaturesLost), lost);
    assert_eq!(facts.seats[0].value(StatKey::CreaturesKilled), killed);
    assert_eq!(facts.seats[0].value(StatKey::Removal), removed);
    assert_eq!(facts.seats[1].value(StatKey::Removal), 0);
}

#[test]
fn lands_mana_and_cards_are_counted_over_the_turns() {
    let seats = Seats::new(2, None);
    let added = |seat| Event::ManaAdded {
        player: p(seat),
        mana: ManaType::Green,
        source: None,
        only: Vec::new(),
        lasts: mtg_cards::spend::ManaLasts::default(),
    };
    let emptied = |seat| Event::ManaPoolEmptied {
        player: p(seat),
        through: mtg_cards::spend::ManaLasts::default(),
        kept: Vec::new(),
        becomes: None,
    };
    let drawn = |seat| Event::CardDrawn {
        player: p(seat),
        object: seats.id(seat, "Oath"),
    };
    let forest = seats.id(0, "Forest");
    let log = [
        turn(1, 0),
        step(Step::Draw),
        drawn(0),
        step(Step::Main1),
        Event::LandPlayed {
            player: p(0),
            object: forest,
            face: None,
            through: None,
        },
        Event::PermanentTapped { object: forest },
        added(0),
        added(0),
        added(0),
        Event::ManaSpent {
            player: p(0),
            mana: vec![ManaType::Green],
            restricted: Vec::new(),
        },
        emptied(0),
        drawn(0),
        drawn(1),
        turn(2, 1),
        turn(3, 0),
        Event::PermanentUntapped { object: forest },
        turn(4, 1),
        turn(5, 0),
        won(0),
    ];
    let facts = seats.fold(&log);
    let own = &facts.seats[0];
    assert_eq!(own.value(StatKey::Turns), 3);
    assert_eq!(own.value(StatKey::LandsPlayed), 1);
    // Its second turn went by without a land; the third is not over. The other missed both of its turns.
    assert_eq!(own.value(StatKey::LandsMissed), 1);
    assert_eq!(facts.seats[1].value(StatKey::LandsMissed), 2);
    // Tapped as its second turn began, left alone as its third did.
    assert_eq!(own.value(StatKey::LandsIdle), 1);
    assert_eq!(own.value(StatKey::ManaSpent), 1);
    assert_eq!(own.value(StatKey::ManaLost), 2);
    // The card of the draw step is the rule, the next one is extra; so is a card drawn in another's turn.
    assert_eq!(own.value(StatKey::ExtraCards), 1);
    assert_eq!(facts.seats[1].value(StatKey::ExtraCards), 1);
    assert_eq!(facts.turns, 5);
}

/// Attackers of seat 0 on its second turn, by target; what stayed home, and what an even split would have sent at seat 1.
#[rstest]
#[case::all_at_one(&[("Bear", 1), ("Ogre", 1)], 0, 2, 1000)]
#[case::one_each(&[("Bear", 1), ("Ogre", 2)], 0, 1, 1000)]
#[case::one_stays(&[("Ogre", 2)], 1, 0, 500)]
#[case::nobody_goes(&[], 2, 0, 0)]
fn attacks_are_told_by_target_with_what_stayed_home(
    #[case] attack: &[(&str, usize)],
    #[case] left: i32,
    #[case] at_first: u32,
    #[case] even: u32,
) {
    let seats = Seats::new(3, None);
    let mut log = vec![
        turn(1, 0),
        seats.there(0, "Bear"),
        seats.there(0, "Ogre"),
        turn(2, 1),
        turn(4, 0),
        step(Step::DeclareAttackers),
    ];
    if !attack.is_empty() {
        log.push(Event::AttackersDeclared {
            player: p(0),
            attackers: attack
                .iter()
                .map(|(card, at)| (seats.id(0, card), AttackTarget::Player(p(*at))))
                .collect(),
        });
    }
    log.extend([step(Step::EndCombat), won(0)]);
    let facts = seats.fold(&log);
    let own = &facts.seats[0];
    let sent = i32::try_from(attack.len()).unwrap();
    assert_eq!(own.value(StatKey::Attacks), sent);
    assert_eq!(own.value(StatKey::AttacksLeft), left);
    assert_eq!(own.value(StatKey::AttackTurns), i32::from(sent > 0));
    let first = own.against(1).cloned().unwrap_or_default();
    assert_eq!((first.attacks, first.attacks_even), (at_first, even));
}

#[test]
fn a_creature_that_arrived_this_turn_could_not_have_attacked() {
    let seats = Seats::new(2, None);
    let log = [
        turn(1, 0),
        turn(3, 0),
        seats.cast(0, "Bear"),
        seats.begins(0, "Bear"),
        Event::SpellResolved {
            object: seats.id(0, "Bear"),
        },
        seats.ends(0, "Bear", ResolutionOutcome::Resolved),
        step(Step::DeclareAttackers),
        step(Step::EndCombat),
        won(0),
    ];
    let facts = seats.fold(&log);
    assert_eq!(facts.seats[0].value(StatKey::AttacksLeft), 0);
    assert_eq!(facts.seats[0].value(StatKey::MostCreatures), 1);
}

#[test]
fn a_stolen_creature_deals_its_damage_for_the_thief() {
    let seats = Seats::new(2, None);
    let bear = seats.id(1, "Bear");
    let log = [
        turn(1, 1),
        seats.there(1, "Bear"),
        turn(2, 0),
        Event::AttackersDeclared {
            player: p(0),
            attackers: vec![(bear, AttackTarget::Player(p(1)))],
        },
        step(Step::CombatDamage),
        seats.hit(1, "Bear", 1, 2),
        won(0),
    ];
    let facts = seats.fold(&log);
    assert_eq!(facts.seats[0].value(StatKey::CombatDamage), 2);
    assert_eq!(facts.seats[1].value(StatKey::DamageTaken), 2);
}

#[test]
fn a_face_down_card_deals_damage_without_a_name() {
    let seats = Seats::new(2, None);
    let bear = seats.id(0, "Bear");
    let log = [
        turn(1, 0),
        Event::ZoneChanged {
            object: bear,
            from: Zone::Library(p(0)),
            to: Zone::Battlefield,
            cause: ZoneCause::Manifested { by: p(0) },
        },
        step(Step::CombatDamage),
        seats.hit(0, "Bear", 1, 2),
        won(0),
    ];
    let facts = seats.fold(&log);
    let own = &facts.seats[0];
    assert_eq!(own.value(StatKey::DamageToPlayers), 2);
    assert_eq!((own.cards.len(), own.hit_card.clone()), (0, None));
    assert!(!serde_json::to_string(&facts).unwrap().contains("Bear"));
}

#[rstest]
#[case::front_up(false, 0)]
#[case::back_up(true, 1)]
fn a_token_of_two_faces_could_attack_by_the_face_that_is_up(
    #[case] back_up: bool,
    #[case] stayed_home: i32,
) {
    let seats = Seats::new(2, None);
    let day = (*creature("Day", 1, &[Color::Red], 0, 2)).clone();
    let night = (*creature("Night", 1, &[Color::Red], 2, 2)).clone();
    let log = [
        turn(1, 0),
        Event::TokenCreated(TokenCreated {
            object: ObjectId(900),
            controller: p(0),
            name: "Day".to_owned(),
            tapped: false,
            attacking: None,
            blocking: None,
            back_up,
            definition: Arc::new(day.clone().with_faces(Layout::Transform, vec![day, night])),
            copy_of: None,
        }),
        turn(3, 0),
        step(Step::DeclareAttackers),
        step(Step::EndCombat),
        won(0),
    ];
    let facts = seats.fold(&log);
    assert_eq!(facts.seats[0].value(StatKey::AttacksLeft), stayed_home);
}

#[test]
fn an_event_of_another_version_is_skipped_and_counted() {
    let seats = Seats::new(2, None);
    let table = Table::from_setup(&seats.setup).unwrap();
    let known = [
        turn(1, 0),
        seats.there(0, "Bear"),
        seats.hit(0, "Bear", 1, 2),
        won(0),
    ];
    let mut stored: Vec<_> = known
        .iter()
        .map(|event| serde_json::to_value(event).unwrap())
        .collect();
    let plain = fold_stored(&table, stored.clone());
    stored.insert(1, json!({ "type": "long_gone", "player": 0 }));
    stored.insert(3, json!("nothing"));
    stored.push(json!({ "LifeLost": { "who": 1 } }));
    let mut facts = fold_stored(&table, stored);
    assert_eq!((plain.skipped, facts.skipped), (0, 3));
    facts.skipped = 0;
    assert_eq!(facts, plain);
}
