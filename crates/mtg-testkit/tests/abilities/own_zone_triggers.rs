//! Goal: a trigger on an event of its own card that can't happen on the battlefield triggers where the card goes, whatever zone its rule names (none, the battlefield, the hand or the right one; CR 113.6j), at 2 and 3 seats: "When a spell or ability an opponent controls causes you to discard this card" only for a discard an opponent's ability causes, never for its owner's own ability or a discard cost, also when Rest in Peace exiles the card instead (Quagnoth); "put into your graveyard from your library" for a mill and not a discard; "put into your hand from your graveyard" for a return to hand and not to the battlefield; "put into a graveyard from anywhere" from a hand, a library and the battlefield; "When you cast this spell, if it was kicked" only when kicked; "When you cycle this card"; and each event of an `AnyOf` in its own zone, nested ones too (cast or cycle, dies or discarded, dies or put into the graveyard from the hand or library).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use crate::common::{names, on_battlefield, pid};
use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::mana::ManaCost;
use mtg_engine::choose::{CardsChoice, CostsChoice, TargetChoice, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::forest;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

/// The zone a draft may name for the trigger, as JSON before its `when`.
const NONE: &str = "";
const BATTLEFIELD: &str = r#""from":"Battlefield","#;
const HAND: &str = r#""from":"Hand","#;
const GRAVEYARD: &str = r#""from":"Graveyard","#;
const STACK: &str = r#""from":"Stack","#;

const OWNER: usize = 1;
const CARD: &str = "Subject";

/// A card of `types` (with `power` and `toughness` for a creature) whose rules are the JSON abilities given.
fn subject(types: CardType, rules: &[String]) -> Arc<CardDefinition> {
    let mut card = CardDefinition::new(CARD)
        .with_type(types)
        .with_mana_cost(ManaCost::parse("{G}").unwrap());
    if types == CardType::Creature {
        card = card.with_power_toughness(2, 2);
    }
    for rule in rules {
        let ability: Ability =
            serde_json::from_str(rule).unwrap_or_else(|error| panic!("{rule}: {error}"));
        card = card.with_rules(ability);
    }
    Arc::new(card)
}

/// An artifact named `name` with the one activated ability given.
fn artifact(name: &str, rule: &str) -> Arc<CardDefinition> {
    let ability: Ability = serde_json::from_str(rule).unwrap();
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Artifact)
            .with_rules(ability),
    )
}

/// "{T}: Each player discards a card."
fn hammer() -> Arc<CardDefinition> {
    artifact(
        "Hammer",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"Discard":{"who":"EachPlayer"}}]}}"#,
    )
}

/// "Discard a card: You gain 1 life."
fn altar() -> Arc<CardDefinition> {
    artifact(
        "Altar",
        r#"{"Activated":{"cost":[{"Discard":{}}],"effects":[{"GainLife":{"amount":1}}]}}"#,
    )
}

/// "{T}: Each player mills two cards."
fn grinder() -> Arc<CardDefinition> {
    artifact(
        "Grinder",
        r#"{"Activated":{"cost":["Tap"],"effects":[{"Mill":{"who":"EachPlayer","count":2}}]}}"#,
    )
}

/// "{T}: Return target creature card from your graveyard to your hand" or "... to the battlefield".
fn returner(to_hand: bool) -> Arc<CardDefinition> {
    let to = if to_hand {
        r#""Hand""#
    } else {
        r#"{"Battlefield":{}}"#
    };
    artifact(
        "Returner",
        &format!(
            r#"{{"Activated":{{"cost":["Tap"],"targets":[{{"what":{{"Object":[{{"Type":"Creature"}},{{"OwnedBy":"You"}},{{"In":"Graveyard"}}]}}}}],"effects":[{{"Move":{{"what":{{"Target":0}},"to":{to}}}}}]}}}}"#
        ),
    )
}

/// "{T}: Destroy target creature."
fn slayer() -> Arc<CardDefinition> {
    artifact(
        "Slayer",
        r#"{"Activated":{"cost":["Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]}}"#,
    )
}

/// A triggered ability with the zone `shape`, the event `when` and the effects and targets JSON `rest`.
fn trigger(shape: &str, when: &str, rest: &str) -> String {
    format!(r#"{{"Triggered":{{{shape}"when":{when},{rest}}}}}"#)
}

/// Answers every decision until the stack is empty: the first target `prefer` names that is legal, "yes", the first
/// card offered, the kicker when `kicked`, automatic payment; passes while the stack is not empty.
fn settle(driver: &mut Driver, prefer: &[usize], kicked: bool) -> Result<(), ScriptError> {
    for _ in 0..80 {
        let decision = driver.decision()?.clone();
        let answer = match &decision.kind {
            DecisionKind::Priority(_) if driver.state().stack().is_empty() => return Ok(()),
            DecisionKind::ChooseTargets(options) => {
                let wanted: Vec<_> = prefer
                    .iter()
                    .map(|seat| driver.target_player(*seat))
                    .collect();
                let pick = wanted
                    .into_iter()
                    .find(|target| options.legal.contains(target))
                    .or_else(|| options.legal.first().copied());
                Answer::ChooseTargets(TargetChoice::Targets(pick.into_iter().collect()))
            }
            DecisionKind::YesNo(_) => Answer::YesNo(YesNoChoice(true)),
            DecisionKind::ChooseCards(options) => {
                Answer::ChooseCards(CardsChoice(options.from.iter().copied().take(1).collect()))
            }
            DecisionKind::ChooseCosts(_) => {
                Answer::ChooseCosts(CostsChoice::Costs(if kicked { vec![0] } else { vec![] }))
            }
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer)?;
    }
    panic!("the stack never emptied");
}

fn life(driver: &Driver, seat: usize) -> i32 {
    driver.state().player(pid(seat)).unwrap().life()
}

fn count_in(driver: &Driver, zone: Zone, name: &str) -> usize {
    names(driver.state(), zone)
        .iter()
        .filter(|held| *held == name)
        .count()
}

/// Who makes the owner discard the card.
#[derive(Clone, Copy, Debug)]
enum Cause {
    /// An opponent's ability.
    Opponent,
    /// The owner's own ability.
    Own,
    /// The owner, paying a discard cost.
    Cost,
}

/// What the discard trigger does, and how its result is seen.
#[derive(Clone, Copy, Debug)]
enum Discarded {
    /// "it deals 4 damage to any target" (Guerrilla Tactics): seat 0 loses 4 life.
    Damage,
    /// "create four 1/1 colorless Gnome artifact creature tokens" (Metrognome).
    Tokens,
    /// "return it to your hand" (Quagnoth).
    ToHand,
}

impl Discarded {
    fn rest(self) -> &'static str {
        match self {
            Discarded::Damage => {
                r#""targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":4}}]"#
            }
            Discarded::Tokens => {
                r#""effects":[{"CreateToken":{"token":{"Custom":{"name":"Gnome","types":["Artifact","Creature"],"subtypes":["Gnome"],"power":1,"toughness":1}},"count":4}}]"#
            }
            Discarded::ToHand => r#""effects":[{"Move":{"what":"This","to":"Hand"}}]"#,
        }
    }

    /// Whether the trigger resolved.
    fn done(self, driver: &Driver) -> bool {
        match self {
            Discarded::Damage => life(driver, 0) == 16,
            Discarded::Tokens => count_in(driver, Zone::Battlefield, "Gnome") == 4,
            Discarded::ToHand => count_in(driver, Zone::Hand(pid(OWNER)), CARD) == 1,
        }
    }
}

const OPPONENT_DISCARDS_IT: &str =
    r#"{"Caused":{"inner":{"Discarded":{"what":["This"],"by":"You"}},"by":"Opponents"}}"#;

#[rstest]
fn a_discard_an_opponent_causes_triggers_the_card_where_it_went(
    #[values(2, 3)] seats: usize,
    #[values(NONE, BATTLEFIELD, HAND, GRAVEYARD)] shape: &str,
    #[values(Cause::Opponent, Cause::Own, Cause::Cost)] cause: Cause,
    #[values(Discarded::Damage, Discarded::Tokens, Discarded::ToHand)] effect: Discarded,
) -> Result<(), ScriptError> {
    let discarded = subject(
        CardType::Creature,
        &[trigger(shape, OPPONENT_DISCARDS_IT, effect.rest())],
    );
    let (actor, tool) = match cause {
        Cause::Opponent => (0, hammer()),
        Cause::Own => (OWNER, hammer()),
        Cause::Cost => (OWNER, altar()),
    };
    let scenario = Scenario::new(seats)
        .at(1, actor, Step::Main1)
        .battlefield(actor, [ready(tool)])
        .hand(OWNER, [discarded]);
    let mut driver = Driver::from_scenario(scenario)?;
    driver.begin_activation(if matches!(cause, Cause::Cost) {
        "Altar"
    } else {
        "Hammer"
    })?;
    settle(&mut driver, &[0], false)?;
    assert_eq!(
        count_in(&driver, Zone::Hand(pid(OWNER)), CARD),
        usize::from(matches!(effect, Discarded::ToHand) && matches!(cause, Cause::Opponent)),
    );
    assert_eq!(
        effect.done(&driver),
        matches!(cause, Cause::Opponent),
        "{cause:?}"
    );
    Ok(())
}

#[rstest]
fn a_card_rest_in_peace_exiles_instead_returns_from_exile(
    #[values(NONE, BATTLEFIELD, GRAVEYARD)] shape: &str,
) -> Result<(), ScriptError> {
    let quagnoth = subject(
        CardType::Creature,
        &[trigger(
            shape,
            OPPONENT_DISCARDS_IT,
            Discarded::ToHand.rest(),
        )],
    );
    let scenario = Scenario::new(2)
        .battlefield(0, [ready(hammer()), ready(card("Rest in Peace").unwrap())])
        .hand(OWNER, [quagnoth]);
    let mut driver = Driver::from_scenario(scenario)?;
    driver.begin_activation("Hammer")?;
    settle(&mut driver, &[0], false)?;
    assert_eq!(count_in(&driver, Zone::Hand(pid(OWNER)), CARD), 1);
    assert_eq!(count_in(&driver, Zone::Exile, CARD), 0);
    Ok(())
}

/// How the card leaves its zone.
#[derive(Clone, Copy, Debug)]
enum Way {
    /// Milled from the top of its owner's library.
    Milled,
    /// Discarded from its owner's hand.
    Discarded,
    /// Destroyed on the battlefield.
    Destroyed,
}

/// A scenario of `seats` where the owner holds `card` where `way` takes it from and seat 0 has the tool that does it.
fn moved(seats: usize, card: Arc<CardDefinition>, way: Way) -> Scenario {
    let scenario = Scenario::new(seats);
    match way {
        Way::Milled => scenario
            .battlefield(0, [ready(grinder())])
            .library(OWNER, [card, forest(), forest()]),
        Way::Discarded => scenario
            .battlefield(0, [ready(hammer())])
            .hand(OWNER, [card]),
        Way::Destroyed => scenario
            .battlefield(0, [ready(slayer())])
            .battlefield(OWNER, [ready(card)]),
    }
}

fn act(driver: &mut Driver, way: Way) -> Result<(), ScriptError> {
    driver.begin_activation(match way {
        Way::Milled => "Grinder",
        Way::Discarded => "Hammer",
        Way::Destroyed => "Slayer",
    })?;
    settle(driver, &[0], false)
}

#[rstest]
fn a_card_milled_into_its_graveyard_may_enter_but_not_a_discarded_one(
    #[values(2, 3)] seats: usize,
    #[values(NONE, BATTLEFIELD, GRAVEYARD)] shape: &str,
    #[values(Way::Milled, Way::Discarded)] way: Way,
) -> Result<(), ScriptError> {
    let narcomoeba = subject(
        CardType::Creature,
        &[trigger(
            shape,
            r#"{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}}"#,
            r#""effects":[{"May":{"effects":[{"Move":{"what":"This","to":{"Battlefield":{}}}}]}}]"#,
        )],
    );
    let mut driver = Driver::from_scenario(moved(seats, narcomoeba, way))?;
    act(&mut driver, way)?;
    let entered = on_battlefield(driver.state(), CARD).is_some();
    assert_eq!(entered, matches!(way, Way::Milled));
    Ok(())
}

#[rstest]
fn a_card_put_into_its_hand_from_its_graveyard_gains_life_but_not_one_that_enters(
    #[values(2, 3)] seats: usize,
    #[values(NONE, BATTLEFIELD, HAND)] shape: &str,
    #[values(true, false)] to_hand: bool,
) -> Result<(), ScriptError> {
    let brownscale = subject(
        CardType::Creature,
        &[trigger(
            shape,
            r#"{"ZoneChange":{"what":["This"],"from":"Graveyard","to":"Hand"}}"#,
            r#""effects":[{"GainLife":{"amount":2}}]"#,
        )],
    );
    let scenario = Scenario::new(seats)
        .at(1, OWNER, Step::Main1)
        .battlefield(OWNER, [ready(returner(to_hand))])
        .graveyard(OWNER, [brownscale]);
    let mut driver = Driver::from_scenario(scenario)?;
    driver.begin_activation("Returner")?;
    settle(&mut driver, &[], false)?;
    assert_eq!(life(&driver, OWNER), if to_hand { 22 } else { 20 });
    Ok(())
}

#[rstest]
fn a_card_put_into_a_graveyard_from_anywhere_is_shuffled_into_its_library(
    #[values(2, 3)] seats: usize,
    #[values(NONE, BATTLEFIELD, GRAVEYARD)] shape: &str,
    #[values(Way::Milled, Way::Discarded, Way::Destroyed)] way: Way,
) -> Result<(), ScriptError> {
    let purity = subject(
        CardType::Creature,
        &[trigger(
            shape,
            r#"{"ZoneChange":{"what":["This"],"to":"Graveyard"}}"#,
            r#""effects":[{"Move":{"what":{"Each":[{"In":"Graveyard"},"This"]},"to":{"Library":{"place":"Shuffled"}}}}]"#,
        )],
    );
    let mut driver = Driver::from_scenario(moved(seats, purity, way))?;
    act(&mut driver, way)?;
    assert_eq!(count_in(&driver, Zone::Graveyard(pid(OWNER)), CARD), 0);
    assert_eq!(count_in(&driver, Zone::Library(pid(OWNER)), CARD), 1);
    Ok(())
}

#[rstest]
fn a_cast_trigger_with_a_quality_exiles_a_land_only_when_kicked(
    #[values(2, 3)] seats: usize,
    #[values(NONE, BATTLEFIELD, STACK)] shape: &str,
    #[values(true, false)] kicked: bool,
) -> Result<(), ScriptError> {
    let mycospawn = subject(
        CardType::Creature,
        &[
            r#"{"Keyword":{"Kicker":"{1}"}}"#.to_owned(),
            trigger(
                shape,
                r#"{"SpellCast":{"what":["This","Kicked"]}}"#,
                r#""targets":[{"what":{"Object":[{"Type":"Land"}]}}],"effects":[{"Exile":{"what":{"Target":0}}}]"#,
            ),
        ],
    );
    let scenario = Scenario::new(seats)
        .at(1, OWNER, Step::Main1)
        .battlefield(OWNER, (0..2).map(|_| ready(forest())))
        .battlefield(0, [ready(forest())])
        .hand(OWNER, [mycospawn]);
    let mut driver = Driver::from_scenario(scenario)?;
    driver.begin_cast(CARD)?;
    settle(&mut driver, &[], kicked)?;
    assert!(on_battlefield(driver.state(), CARD).is_some());
    assert_eq!(
        count_in(&driver, Zone::Exile, "Forest"),
        usize::from(kicked)
    );
    Ok(())
}

#[rstest]
fn a_cycling_trigger_works_from_the_graveyard(
    #[values(NONE, BATTLEFIELD, GRAVEYARD)] shape: &str,
    #[values(
        r#"{"Cycled":{"what":["This"]}}"#,
        r#"{"Cycled":{"what":["This"],"by":"You"}}"#
    )]
    when: &str,
) -> Result<(), ScriptError> {
    let cycler = subject(
        CardType::Creature,
        &[
            r#"{"Keyword":{"Cycling":"{0}"}}"#.to_owned(),
            trigger(shape, when, r#""effects":[{"GainLife":{"amount":3}}]"#),
        ],
    );
    let scenario = Scenario::new(2)
        .at(1, OWNER, Step::Main1)
        .hand(OWNER, [cycler]);
    let mut driver = Driver::from_scenario(scenario)?;
    driver.begin_activation(CARD)?;
    settle(&mut driver, &[], false)?;
    assert_eq!(life(&driver, OWNER), 23);
    assert_eq!(count_in(&driver, Zone::Graveyard(pid(OWNER)), CARD), 1);
    Ok(())
}

#[rstest]
fn each_event_of_an_any_of_triggers_in_its_own_zone(
    #[values(true, false)] cast: bool,
) -> Result<(), ScriptError> {
    // "When you cast or cycle this card" (Drownyard Lurker): the cast on the stack, the cycling in the graveyard.
    let lurker = subject(
        CardType::Creature,
        &[
            r#"{"Keyword":{"Cycling":"{0}"}}"#.to_owned(),
            trigger(
                NONE,
                r#"{"AnyOf":[{"SpellCast":{"what":["This"]}},{"Cycled":{"what":["This"]}}]}"#,
                r#""effects":[{"GainLife":{"amount":3}}]"#,
            ),
        ],
    );
    let scenario = Scenario::new(2)
        .at(1, OWNER, Step::Main1)
        .battlefield(OWNER, [ready(forest())])
        .hand(OWNER, [lurker]);
    let mut driver = Driver::from_scenario(scenario)?;
    if cast {
        driver.begin_cast(CARD)?;
    } else {
        driver.begin_activation(CARD)?;
    }
    settle(&mut driver, &[], false)?;
    assert_eq!(life(&driver, OWNER), 23);
    Ok(())
}

/// "When this creature dies and when you discard this card" (Bartered Cow).
const DIES_OR_DISCARDED: &str = r#"{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},{"Discarded":{"what":["This"]}}]}"#;
/// "When ~ dies or is put into your graveyard from your hand or library" (Gixian Recycler), the moves nested.
const DIES_OR_PUT_FROM_HAND_OR_LIBRARY: &str = r#"{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Hand","to":"Graveyard"}},{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}}]}]}"#;

#[rstest]
fn a_card_that_dies_or_goes_to_its_graveyard_otherwise_triggers_both_ways(
    #[values(Way::Milled, Way::Discarded, Way::Destroyed)] way: Way,
    #[values(DIES_OR_DISCARDED, DIES_OR_PUT_FROM_HAND_OR_LIBRARY)] when: &str,
) -> Result<(), ScriptError> {
    // The death is looked back at on the battlefield, the discard and the mill trigger in the graveyard.
    let card = subject(
        CardType::Creature,
        &[trigger(
            NONE,
            when,
            r#""effects":[{"GainLife":{"amount":3}}]"#,
        )],
    );
    let mut driver = Driver::from_scenario(moved(2, card, way))?;
    act(&mut driver, way)?;
    let triggers = !(matches!(way, Way::Milled) && when == DIES_OR_DISCARDED);
    assert_eq!(life(&driver, OWNER), if triggers { 23 } else { 20 });
    Ok(())
}
