//! Goal: a pair of triggers about either side of a fight is one sentence when its step waits until end of combat and when
//! the fighter is the creature a permanent is attached to, and a near miss (another kind on one side, another step on one
//! side, another wait, a step on something else, an attached creature on one side only) is never written so.
use crate::ability::Ability;
use crate::compile::read::either_way_pair_texts;
use rstest::rstest;

const THIS: &str = r#"["This"]"#;
const HOST: &str = r#"[{"Is":"Attached"}]"#;
const ANY: &str = r#"[{"Type":"Creature"}]"#;
const NONBLACK: &str = r#"[{"Type":"Creature"},{"Not":{"Color":"Black"}}]"#;

/// The trigger on the fighter blocking a creature of the kind, then the one on the fighter being blocked by it.
fn pair(fighter: [&str; 2], kind: [&str; 2], effects: [&str; 2]) -> [Ability; 2] {
    let texts = [
        format!(
            r#"{{"Triggered":{{"when":{{"BecomesBlocked":{{"what":{},"by":{}}}}},"effects":[{}]}}}}"#,
            kind[0], fighter[0], effects[0]
        ),
        format!(
            r#"{{"Triggered":{{"when":{{"BecomesBlocked":{{"what":{},"by":{}}}}},"effects":[{}]}}}}"#,
            fighter[1], kind[1], effects[1]
        ),
    ];
    texts.map(|text| serde_json::from_str(&text).expect("an ability"))
}

/// The step of the event's creature, bound as the trigger resolves and waiting for the step of the turn.
fn waiting(event: &str, step: &str, effect: &str) -> String {
    format!(
        r#"{{"Bind":{{"what":"{event}","as":"event"}}}},{{"DelayedTrigger":{{"when":{{"StepBegins":{{"step":"{step}"}}}},"effects":[{effect}]}}}}"#
    )
}

/// The wordings of the pair, the same in either order.
fn texts(pair: &[Ability; 2]) -> Vec<String> {
    let mut one = either_way_pair_texts(&pair[0], &pair[1]);
    let mut other = either_way_pair_texts(&pair[1], &pair[0]);
    one.sort();
    other.sort();
    assert_eq!(one, other);
    one
}

const DESTROY: &str = r#"{"Destroy":{"what":{"Bound":"event"}}}"#;
const PING: &str = r#"{"DealDamage":{"to":{"Bound":"event"},"amount":1}}"#;

#[rstest]
#[case::destroyed(
    THIS,
    ANY,
    DESTROY,
    "Whenever ~ blocks or becomes blocked by a creature, destroy that creature at end of combat."
)]
#[case::one_kind(
    THIS,
    NONBLACK,
    DESTROY,
    "Whenever ~ blocks or becomes blocked by a nonblack creature, destroy that creature at end of combat."
)]
#[case::damaged(
    THIS,
    ANY,
    PING,
    "Whenever ~ blocks or becomes blocked by a creature, ~ deals 1 damage to that creature at end of combat."
)]
#[case::enchanted(
    HOST,
    ANY,
    DESTROY,
    "Whenever enchanted creature blocks or becomes blocked by a creature, destroy the other creature at end of combat."
)]
#[case::equipped(
    HOST,
    ANY,
    DESTROY,
    "Whenever equipped creature blocks or becomes blocked by a creature, destroy that creature at end of combat."
)]
fn a_step_waits_until_end_of_combat(
    #[case] fighter: &str,
    #[case] kind: &str,
    #[case] effect: &str,
    #[case] text: &str,
) {
    let effects = [
        waiting("Triggering", "EndCombat", effect),
        waiting("Dealer", "EndCombat", effect),
    ];
    let written = texts(&pair([fighter; 2], [kind; 2], [&effects[0], &effects[1]]));
    assert!(written.iter().any(|said| said == text), "{written:?}");
}

#[rstest]
#[case::another_kind_on_one_side([THIS, THIS], [ANY, NONBLACK], ["Triggering", "Dealer"], ["EndCombat"; 2], [DESTROY; 2])]
#[case::another_fighter_on_one_side([THIS, HOST], [ANY, ANY], ["Triggering", "Dealer"], ["EndCombat"; 2], [DESTROY; 2])]
#[case::another_step_on_one_side([THIS, THIS], [ANY, ANY], ["Triggering", "Dealer"], ["EndCombat"; 2], [DESTROY, PING])]
#[case::one_side_waits_longer([THIS, THIS], [ANY, ANY], ["Triggering", "Dealer"], ["EndCombat", "End"], [DESTROY; 2])]
#[case::both_wait_for_the_end_step([THIS, THIS], [ANY, ANY], ["Triggering", "Dealer"], ["End"; 2], [DESTROY; 2])]
#[case::the_fighter_itself([THIS, THIS], [ANY, ANY], ["Dealer", "Triggering"], ["EndCombat"; 2], [DESTROY; 2])]
fn a_near_miss_does_not_wait_until_end_of_combat(
    #[case] fighter: [&str; 2],
    #[case] kind: [&str; 2],
    #[case] event: [&str; 2],
    #[case] step: [&str; 2],
    #[case] effect: [&str; 2],
) {
    let effects = [0, 1].map(|side| waiting(event[side], step[side], effect[side]));
    let written = texts(&pair(fighter, kind, [&effects[0], &effects[1]]));
    assert!(
        written
            .iter()
            .all(|text| !text.contains("at end of combat")),
        "{written:?}"
    );
}

#[test]
fn the_creature_a_permanent_is_attached_to_fights() {
    let effect = |event: &str| {
        format!(
            r#"{{"Continuous":{{"affected":"{event}","mods":[{{"AddKeyword":"FirstStrike"}}],"duration":"UntilEndOfTurn"}}}}"#
        )
    };
    let effects = [effect("Triggering"), effect("Dealer")];
    let written = texts(&pair([HOST; 2], [ANY; 2], [&effects[0], &effects[1]]));
    let text = "Whenever enchanted creature blocks or becomes blocked by a creature, the other creature gains first strike until end of turn.";
    assert!(written.iter().any(|said| said == text), "{written:?}");
    assert!(
        written
            .iter()
            .all(|said| !said.contains("at end of combat")),
        "{written:?}"
    );
}
