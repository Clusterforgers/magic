//! Goal: an ability a permanent's static ability gives (persist, "when this creature dies, you gain 2 life", "sacrifice the giver" and "sacrifice this creature" for 2 life) is read from that permanent as it was (CR 603.10a, 608.2h), whether it is a plain card, a transformed double-faced card whose front face gives undying at the same place, or a Clone copying it: a creature's trigger resolves when it dies with the giver and when the giver stays, never once the giver died first, the giver's own trigger and activation resolve, and a cost that sacrifices the giver puts the ability on the stack; at two and four seats, and every log replays to the live state.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::definition::Layout;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_engine::choose::{CardsChoice, Target};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Event, replay};
use mtg_testkit::cards::bear;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::copying::{lands, life};
use crate::common::{name_of, names, pid, spell};

const PERSIST: &str = r#"{"AddKeyword":"Persist"}"#;
const UNDYING: &str = r#"{"AddKeyword":"Undying"}"#;
const DIES: &str = r#"{"GrantAbility":{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"GainLife":{"amount":2}}]}}}"#;
const SACRIFICE_GIVER: &str = r#"{"GrantAbility":{"Activated":{"cost":[{"Sacrifice":{"filter":[{"Is":"Granter"}]}}],"effects":[{"GainLife":{"amount":2}}]}}}"#;
const SACRIFICE_SELF: &str = r#"{"GrantAbility":{"Activated":{"cost":["SacrificeSelf"],"effects":[{"GainLife":{"amount":2}}]}}}"#;
const OTHERS: &str = r#"{"Each":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]}"#;
const ALL: &str = r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#;
const FLYING: &str = r#"{"Keyword":"Flying"}"#;
const TURN: &str = r#"{"Activated":{"cost":[],"effects":[{"Transform":{"what":"This"}}]}}"#;
const WRATH: &str = r#"[{"Destroy":{"what":{"Each":[{"Type":"Creature"}]}}}]"#;
const SMITE: &str = r#"[{"Destroy":{"what":{"Target":0}}}]"#;
const A_CREATURE: &str = r#"[{"what":{"Object":[{"Type":"Creature"}]}}]"#;

fn rule(json: &str) -> Ability {
    serde_json::from_str(json).unwrap()
}

/// The static ability "`affected` have `gift`".
fn giving(affected: &str, gift: &str) -> Ability {
    rule(&format!(
        r#"{{"Static":{{"affected":{affected},"mods":[{gift}]}}}}"#
    ))
}

/// A 2/2 creature face whose second rule is the static ability.
fn face(name: &str, first: &str, (affected, gift): (&str, &str)) -> CardDefinition {
    CardDefinition::new(name)
        .with_type(CardType::Creature)
        .with_power_toughness(2, 2)
        .with_rules(rule(first))
        .with_rules(giving(affected, gift))
}

/// What the permanent with the static ability is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Giver {
    /// Warden, a card that prints it.
    Plain,
    /// Dawn Warden transformed into Dusk Warden, which prints it where the front face gives undying.
    BackFace,
    /// A Clone of seat 0 that copies the Warden of the last seat.
    Clone,
}

impl Giver {
    /// Its name on the battlefield.
    const fn name(self) -> &'static str {
        match self {
            Self::Plain | Self::Clone => "Warden",
            Self::BackFace => "Dusk Warden",
        }
    }

    /// The card that lies in the graveyard once it has died.
    const fn card(self) -> &'static str {
        match self {
            Self::Plain => "Warden",
            Self::BackFace => "Dawn Warden",
            Self::Clone => "Clone",
        }
    }
}

/// Dawn Warden: "{0}: Transform this" and the front face's undying for the same creatures, then Dusk Warden with `gift`.
fn dawn_warden(gift: (&str, &str)) -> Arc<CardDefinition> {
    let front = face("Dawn Warden", TURN, (gift.0, UNDYING));
    let back = face("Dusk Warden", FLYING, gift);
    Arc::new(
        front
            .clone()
            .with_faces(Layout::Transform, vec![front, back]),
    )
}

/// Seat 0 controls Grizzly Bears and the giver of `gift` and holds `hand`; for a Clone, it has four Islands and Clone in
/// hand, and the last seat controls the Warden to copy.
fn table(
    seats: usize,
    giver: Giver,
    gift: (&str, &str),
    hand: Vec<Arc<CardDefinition>>,
) -> Scenario {
    let warden = Arc::new(face("Warden", FLYING, gift));
    let mut mine = vec![ready(bear())];
    let scenario = Scenario::new(seats).at(1, 0, Step::Main1);
    let (scenario, hand) = match giver {
        Giver::Plain => {
            mine.push(ready(warden));
            (scenario, hand)
        }
        Giver::BackFace => {
            mine.push(ready(dawn_warden(gift)));
            (scenario, hand)
        }
        Giver::Clone => {
            mine.extend(lands(4, 0));
            let hand = std::iter::once(card("Clone").unwrap())
                .chain(hand)
                .collect();
            (scenario.battlefield(seats - 1, [ready(warden)]), hand)
        }
    };
    scenario.battlefield(0, mine).hand(0, hand)
}

/// Passes and answers passively until nothing is on the stack or waits to go there.
fn settle(driver: &mut Driver) -> Result<(), ScriptError> {
    for _ in 0..200 {
        let priority = matches!(driver.decision()?.kind, DecisionKind::Priority(_));
        if priority
            && driver.state().stack().is_empty()
            && driver.state().pending_triggers().is_empty()
        {
            return Ok(());
        }
        driver.answer_passively()?;
    }
    Err(ScriptError::Stuck("the stack".into()))
}

/// Makes the giver what `giver` says: Dawn Warden transforms, Clone is cast as a copy of the last seat's Warden.
fn give(driver: &mut Driver, giver: Giver) -> Result<(), ScriptError> {
    match giver {
        Giver::Plain => return Ok(()),
        Giver::BackFace => {
            driver.begin_activation("Dawn Warden")?;
        }
        Giver::Clone => {
            driver.cast_tapping("Clone", &["Island"; 4])?;
        }
    }
    for _ in 0..100 {
        if let DecisionKind::ChooseCards(options) = &driver.decision()?.kind {
            let warden = options.from.iter().copied();
            let warden = warden
                .filter(|id| name_of(driver.state(), *id) == "Warden")
                .collect();
            driver.answer(Answer::ChooseCards(CardsChoice(warden)))?;
        } else if driver.state().stack().is_empty() && driver.state().resolving().is_none() {
            assert!(mine(driver, giver.name()).is_some(), "{giver:?} gives");
            return Ok(());
        } else {
            driver.answer_passively()?;
        }
    }
    Err(ScriptError::Stuck("the giver".into()))
}

/// The permanent named `name` that seat 0 controls.
fn mine(driver: &Driver, name: &str) -> Option<Target> {
    let state = driver.state();
    state.zone(Zone::Battlefield).iter().find_map(|id| {
        let object = state.object(*id)?;
        (object.controller() == pid(0) && object.card().name == name)
            .then(|| Target::Object(object.reference()))
    })
}

/// Seat 0 casts Smite at its permanent named `name` and lets it resolve.
fn smite(driver: &mut Driver, name: &str) -> Result<(), ScriptError> {
    let target = mine(driver, name).unwrap();
    driver.cast_at("Smite", &[target])?;
    settle(driver)
}

fn replays(driver: &Driver) {
    let again = replay(driver.engine().setup(), driver.engine().events()).unwrap();
    assert_eq!(again.state_hash(), driver.state().state_hash());
}

/// The counters on seat 0's Grizzly Bears, when it is on the battlefield.
fn bear_counters(driver: &Driver) -> Option<Vec<(CounterKind, u32)>> {
    let Target::Object(bear) = mine(driver, "Grizzly Bears")? else {
        return None;
    };
    let permanent = driver.state().object(bear.id)?.permanent()?;
    Some(
        permanent
            .counters()
            .map(|(kind, count)| (kind.clone(), count))
            .collect(),
    )
}

/// Whether a trigger kept the giver `id` as it was: only one that left with the trigger's event as another card.
fn kept_giver(driver: &Driver, id: ObjectId) -> bool {
    driver.engine().events().iter().any(|event| {
        matches!(event, Event::AbilityTriggered(trigger)
            if trigger.source.id != id && trigger.cause.snapshots.iter().any(|shot| shot.id == id))
    })
}

/// How the creature and the giver die.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Deaths {
    /// One spell destroys every creature.
    Together,
    /// Only the creature is destroyed.
    GiverStays,
    /// The giver is destroyed, then the creature: it no longer has the ability.
    GiverFirst,
}

#[rstest]
fn the_creature_reads_the_ability_from_the_giver_as_it_was(
    #[values(Giver::Plain, Giver::BackFace, Giver::Clone)] giver: Giver,
    #[values(PERSIST, DIES)] gift: &str,
    #[values(Deaths::Together, Deaths::GiverStays, Deaths::GiverFirst)] deaths: Deaths,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let hand = vec![
        spell("Wrath", CardType::Sorcery, "[]", WRATH),
        spell("Smite", CardType::Instant, A_CREATURE, SMITE),
        spell("Smite", CardType::Instant, A_CREATURE, SMITE),
    ];
    let mut driver = Driver::from_scenario(table(seats, giver, (OTHERS, gift), hand))?;
    give(&mut driver, giver)?;
    let before = life(&driver, 0);
    let Some(Target::Object(giving)) = mine(&driver, giver.name()) else {
        panic!("{giver:?} is on the battlefield");
    };
    match deaths {
        Deaths::Together => {
            driver.cast("Wrath")?;
            settle(&mut driver)?;
        }
        Deaths::GiverStays => smite(&mut driver, "Grizzly Bears")?,
        Deaths::GiverFirst => {
            smite(&mut driver, giver.name())?;
            smite(&mut driver, "Grizzly Bears")?;
        }
    }
    let triggered = deaths != Deaths::GiverFirst;
    if gift == PERSIST {
        let returned = triggered.then(|| vec![(CounterKind::MinusOneMinusOne, 1)]);
        assert_eq!(
            bear_counters(&driver),
            returned,
            "persist returned the creature"
        );
    } else {
        let gained = if triggered { 2 } else { 0 };
        assert_eq!(
            life(&driver, 0),
            before + gained,
            "the granted trigger resolved"
        );
    }
    if deaths != Deaths::GiverStays {
        assert!(names(driver.state(), Zone::Graveyard(pid(0))).contains(&giver.card().to_owned()));
    }
    let other_card = deaths == Deaths::Together && giver != Giver::Plain;
    assert_eq!(kept_giver(&driver, giving.id), other_card);
    replays(&driver);
    Ok(())
}

#[rstest]
fn the_giver_reads_its_own_trigger_as_it_was(
    #[values(Giver::Plain, Giver::BackFace, Giver::Clone)] giver: Giver,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let hand = vec![spell("Smite", CardType::Instant, A_CREATURE, SMITE)];
    let mut driver = Driver::from_scenario(table(seats, giver, (ALL, DIES), hand))?;
    give(&mut driver, giver)?;
    let before = life(&driver, 0);
    smite(&mut driver, giver.name())?;
    assert_eq!(life(&driver, 0), before + 2);
    assert!(names(driver.state(), Zone::Graveyard(pid(0))).contains(&giver.card().to_owned()));
    replays(&driver);
    Ok(())
}

/// Who activates the ability and what its cost sacrifices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Payer {
    /// Grizzly Bears sacrifices the giver.
    BearSacrificesGiver,
    /// The giver sacrifices itself.
    GiverSacrificesItself,
}

#[rstest]
fn an_ability_whose_cost_sacrifices_the_giver_resolves(
    #[values(Giver::Plain, Giver::BackFace, Giver::Clone)] giver: Giver,
    #[values(Payer::BearSacrificesGiver, Payer::GiverSacrificesItself)] payer: Payer,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let (gift, holder) = match payer {
        Payer::BearSacrificesGiver => ((OTHERS, SACRIFICE_GIVER), "Grizzly Bears"),
        Payer::GiverSacrificesItself => ((ALL, SACRIFICE_SELF), giver.name()),
    };
    let mut driver = Driver::from_scenario(table(seats, giver, gift, Vec::new()))?;
    give(&mut driver, giver)?;
    let before = life(&driver, 0);
    let Some(Target::Object(holder)) = mine(&driver, holder) else {
        panic!("{holder} is on the battlefield");
    };
    let DecisionKind::Priority(options) = &driver.decision()?.kind else {
        panic!("seat 0 has priority");
    };
    let granted = options.abilities.iter().copied();
    let mut granted =
        granted.filter(|ability| ability.object == holder.id && !ability.source.is_printed());
    let ability = granted.next().expect("the granted ability is offered");
    driver.answer(Answer::Priority(PriorityAction::Activate(ability)))?;
    settle(&mut driver)?;
    assert_eq!(life(&driver, 0), before + 2);
    assert!(
        mine(&driver, giver.name()).is_none(),
        "the giver was sacrificed"
    );
    assert!(names(driver.state(), Zone::Graveyard(pid(0))).contains(&giver.card().to_owned()));
    replays(&driver);
    Ok(())
}
