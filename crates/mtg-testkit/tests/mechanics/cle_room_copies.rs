//! Goal: that a door is unlocked is no copiable value (CR 709.5, 707.2): a token copy of a Room has both doors locked
//! and unlocks its own, whichever were unlocked on the original; a copy of a Room spell enters with the door cast
//! unlocked; a permanent that becomes a copy of a Room has its doors locked, and a Room that becomes a copy of another
//! keeps the ones unlocked on it; Blu's token is a Room of one half whose door unlocks as it is made. The abilities of a
//! door trigger for the permanent whose door it is, a Room that left leaves its copy alone, and the log replays.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_engine::choose::Target;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, replay};
use mtg_testkit::cards::free_creature;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::casting::{choose_way, pay};
use crate::common::cle_cards::{cle_all, cle_card, cle_settle, cle_table, cle_until};
use crate::common::pid;

const ROOM: &str = "Grand Entryway // Elegant Rotunda";

/// A free artifact with an activated ability of these targets and effects.
fn device(name: &str, targets: &str, effects: &str) -> Arc<CardDefinition> {
    let ability: Ability = serde_json::from_str(&format!(
        r#"{{"Activated":{{"cost":[],"targets":{targets},"effects":{effects}}}}}"#
    ))
    .unwrap();
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Artifact)
            .with_rules(ability),
    )
}

/// Seat 0 with the devices that copy, `rooms` on the battlefield and in hand, and seat 1 with a device of its own.
fn table(seats: usize, rooms: usize, hand: usize) -> Scenario {
    let room = || mtg_testkit::corpus::card(ROOM).unwrap();
    let copier = || {
        ready(device(
            "Copier",
            r#"[{"what":{"Object":[{"Subtype":"Room"}]}}]"#,
            r#"[{"CreateToken":{"token":{"CopyOf":{"of":{"Target":0}}}}}]"#,
        ))
    };
    let mut ours = vec![
        copier(),
        ready(device(
            "Echo",
            r#"[{"what":{"Object":["Spell"]}}]"#,
            r#"[{"CopySpell":{"what":{"Target":0}}}]"#,
        )),
        ready(device(
            "Mimic",
            r#"[{"what":{"Object":[]}},{"what":{"Object":[{"Subtype":"Room"}]}}]"#,
            r#"[{"BecomeCopy":{"what":{"Target":0},"of":{"Target":1},"duration":"UntilEndOfTurn"}}]"#,
        )),
        ready(free_creature("Shell", 2, 2)),
    ];
    ours.extend((0..rooms).map(|_| ready(room())));
    cle_table(seats, 4, vec![room(); hand])
        .battlefield(0, ours)
        .battlefield(1, [copier()])
}

fn rooms(driver: &Driver) -> Vec<(ObjectId, [bool; 2])> {
    let state = driver.state();
    state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| Some((*id, state.dk1c5_doors(*id)?)))
        .collect()
}

fn unlock(driver: &mut Driver, id: ObjectId, door: u8) -> Result<(), ScriptError> {
    driver.answer(Answer::Priority(PriorityAction::UnlockDoor(id, door)))?;
    pay(driver)?;
    cle_settle(driver)
}

/// `device` is activated at the object `at` and resolves.
fn use_on(driver: &mut Driver, device: &str, at: &[ObjectId]) -> Result<(), ScriptError> {
    driver.begin_ability(device, 0)?;
    for id in at {
        if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
            let target = Target::Object(driver.state().object(*id).unwrap().reference());
            driver.choose_targets(&[target])?;
        }
    }
    cle_settle(driver)
}

fn name(driver: &Driver, id: ObjectId) -> String {
    driver.state().object(id).unwrap().card().name.clone()
}

fn assert_replays(driver: &Driver) {
    let state = replay(driver.engine().setup(), driver.engine().events()).unwrap();
    assert_eq!(state.state_hash(), driver.state().state_hash());
}

#[rstest]
#[case::both_locked(&[])]
#[case::one_unlocked(&[0])]
#[case::the_other_unlocked(&[1])]
#[case::fully_unlocked(&[1, 0])]
fn cle_a_token_copy_of_a_room_has_locked_doors_of_its_own(
    #[case] open: &[u8],
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(table(seats, 1, 0))?;
    let original = rooms(&driver)[0].0;
    for door in open {
        unlock(&mut driver, original, *door)?;
    }
    let held = rooms(&driver)[0].1;
    use_on(&mut driver, "Copier", &[original])?;
    let copies = rooms(&driver);
    assert_eq!(copies.len(), 2);
    assert_eq!(copies[0], (original, held), "the original is as it was");
    let (copy, doors) = copies[1];
    assert_eq!(doors, [false, false]);
    assert_eq!(name(&driver, copy), "");
    // A copy of the copy is locked as well, and the original gone changes nothing.
    use_on(&mut driver, "Copier", &[copy])?;
    driver.manual(ManualAction::Move {
        object: original,
        to: ManualZone::Hand,
    })?;
    cle_settle(&mut driver)?;
    assert_eq!(rooms(&driver).len(), 2);
    // Each door unlocks on the copy alone, and its ability triggers for it.
    let glimmers = cle_all(&driver, "Glimmer").len();
    unlock(&mut driver, copy, 0)?;
    assert_eq!(name(&driver, copy), "Grand Entryway");
    assert_eq!(cle_all(&driver, "Glimmer").len(), glimmers + 1);
    unlock(&mut driver, copy, 1)?;
    assert_eq!(name(&driver, copy), ROOM);
    assert_eq!(rooms(&driver)[1].1, [false, false], "the copy's copy");
    assert_replays(&driver);
    Ok(())
}

#[rstest]
#[case::entryway(0, "Grand Entryway")]
#[case::rotunda(1, "Elegant Rotunda")]
fn cle_a_copy_of_a_room_spell_enters_with_the_door_cast_unlocked(
    #[case] door: usize,
    #[case] cast: &str,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(table(4, 0, 1))?;
    driver.begin_cast(ROOM)?;
    choose_way(&mut driver, cast)?;
    pay(&mut driver)?;
    driver.begin_ability("Echo", 0)?;
    cle_settle(&mut driver)?;
    let held = rooms(&driver);
    let mut doors = [false, false];
    doors[door] = true;
    assert_eq!(
        held.iter().map(|room| room.1).collect::<Vec<_>>(),
        [doors, doors]
    );
    assert_eq!(cle_all(&driver, cast).len(), 2);
    assert_eq!(
        cle_all(&driver, "Glimmer").len(),
        if door == 0 { 2 } else { 0 },
        "each has its own unlock trigger"
    );
    for (id, _) in held {
        unlock(&mut driver, id, u8::try_from(1 - door).unwrap())?;
        assert_eq!(name(&driver, id), ROOM);
    }
    assert_replays(&driver);
    Ok(())
}

/// A creature that becomes a copy of a Room is a Room with both doors locked and unlocks its own; a Room that becomes a
/// copy of another keeps the doors unlocked on it; both are what they were as the copy ends.
#[rstest]
#[case::of_a_locked_room(false)]
#[case::of_an_unlocked_room(true)]
fn cle_a_permanent_that_becomes_a_copy_of_a_room_has_its_own_doors(
    #[case] open: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(table(4, 2, 0))?;
    let [(first, _), (second, _)] = rooms(&driver)[..] else {
        panic!("two Rooms");
    };
    if open {
        unlock(&mut driver, first, 1)?;
    }
    let shell = cle_all(&driver, "Shell")[0];
    use_on(&mut driver, "Mimic", &[shell, first])?;
    assert_eq!(driver.state().dk1c5_doors(shell), Some([false, false]));
    assert_eq!(name(&driver, shell), "");
    unlock(&mut driver, shell, 0)?;
    assert_eq!(name(&driver, shell), "Grand Entryway");
    unlock(&mut driver, second, 0)?;
    use_on(&mut driver, "Mimic", &[second, shell])?;
    assert_eq!(driver.state().dk1c5_doors(second), Some([true, false]));
    assert_eq!(name(&driver, second), "Grand Entryway");
    assert_eq!(driver.state().dk1c5_doors(first), Some([false, open]));
    driver.idle_until(2, mtg_engine::turn::Step::Upkeep)?;
    assert_eq!(name(&driver, shell), "Shell");
    assert_eq!(driver.state().dk1c5_doors(shell), None);
    assert_eq!(driver.state().dk1c5_doors(second), Some([true, false]));
    assert_replays(&driver);
    Ok(())
}

#[rstest]
fn cle_blu_copies_one_half_and_unlocks_it(
    #[values(0, 1)] half: usize,
    #[values(2, 4)] seats: usize,
    #[values(true, false)] known: bool,
) -> Result<(), ScriptError> {
    let blu = cle_card("blu_mansion_prince");
    let room = mtg_testkit::corpus::card(ROOM).unwrap();
    assert!(blu.conjured_names().contains(ROOM));
    let clue = Arc::new(
        CardDefinition::new("Fake Clue")
            .with_type(CardType::Artifact)
            .with_subtype("Clue")
            .with_rules(
                serde_json::from_str::<Ability>(
                    r#"{"Activated":{"cost":["SacrificeSelf"],"effects":[]}}"#,
                )
                .unwrap(),
            ),
    );
    let setup = cle_table(seats, 0, Vec::new())
        .battlefield(0, [ready(blu), ready(clue.clone()), ready(clue)])
        .battlefield(
            0,
            [ready(device(
                "Latch",
                r#"[{"what":{"Object":[{"Subtype":"Room"}]}}]"#,
                r#"[{"LockOrUnlockDoor":{"what":{"Target":0}}}]"#,
            ))],
        )
        .setup()
        .unwrap();
    // The names the game cannot resolve are no candidates; with none there is no token.
    let cards = known.then(|| (ROOM.to_owned(), Arc::clone(&room)));
    let mut driver = Driver::new(Engine::new(setup.with_conjurable(cards)).unwrap())?;
    for made in 1..=2 {
        driver.begin_ability("Fake Clue", 0)?;
        if known {
            cle_until(&mut driver, |kind| {
                matches!(kind, DecisionKind::ChooseOption(_))
            })?;
            driver.answer(Answer::ChooseOption(mtg_engine::choose::OptionChoice(half)))?;
        }
        cle_settle(&mut driver)?;
        let mut doors = [false, false];
        doors[0] = true;
        let held = rooms(&driver);
        assert_eq!(held.len(), if known { made } else { 0 });
        for (id, open) in held {
            let object = driver.state().object(id).unwrap();
            assert_eq!(open, doors);
            assert_eq!(object.card().name, room.faces[half].name);
            assert_eq!(object.controller(), pid(0));
        }
        assert_eq!(
            cle_all(&driver, "Glimmer").len(),
            if known && half == 0 { made } else { 0 },
            "the door's unlock trigger"
        );
    }
    let DecisionKind::Priority(options) = &driver.decision()?.kind else {
        panic!("seat 0 has priority");
    };
    assert!(options.unlockable.is_empty(), "there is no other door");
    if known {
        // "Lock or unlock a door" finds the one door there is.
        let first = rooms(&driver)[0].0;
        for open in [false, true] {
            use_on(&mut driver, "Latch", &[first])?;
            assert_eq!(rooms(&driver)[0].1, [open, false]);
        }
    }
    assert_replays(&driver);
    Ok(())
}
