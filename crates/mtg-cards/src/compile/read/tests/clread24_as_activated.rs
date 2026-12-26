//! Goal: a target opponent a fact is asked of only "as you activate this ability" is written so for each fact and
//! distance, "that player" from there on; another player, number, side, zone or kind in the clause or in the data is
//! refused, and so are a target the fact is asked of again and an ability that is not activated.
use rstest::rstest;

use super::*;

/// The ability with the comparison and the rest of its targets and its steps.
fn keeper(left: &str, op: &str, right: &str, more: &str, step: &str) -> String {
    format!(
        r#"{{"Activated":{{"cost":[{{"Mana":"{{R}}"}},"Tap"],"targets":[{{"what":{{"Clread23AsChosen":{{"PlayersWhere":{{"who":"Opponents","test":{{"Compare":{{"left":{left},"op":"{op}","right":{right}}}}}}}}}}}}}{more}],"effects":[{step}]}}}}"#
    )
}

/// A part of a text and what stands there in a near miss.
type Swaps<'a> = &'a [(&'a str, &'a str)];

const DAMAGE: &str = r#"{"DealDamage":{"to":{"Target":0},"amount":2}}"#;
const THEIRS: &str = r#",{"what":{"Object":[{"Type":"Creature"},{"Not":{"Color":"Black"}},{"ControlledBy":{"Target":0}}]}}"#;

#[rstest]
#[case::more_life(
    keeper(r#"{"Life":"You"}"#, "Gt", r#"{"Life":"Asker"}"#, "", DAMAGE),
    "{R}, {T}: Choose target opponent who has more life than you do as you activate this ability. ~ deals 2 damage to that player.",
    &[
        ("more life", "less life"),
        ("than you do", "than they do"),
        ("target opponent", "target player"),
        (" as you activate this ability", ""),
        ("that player", "target player"),
        ("2 damage", "3 damage"),
    ],
    &[
        (r#""Gt""#, r#""Ge""#),
        (r#""Gt""#, r#""Lt""#),
        (r#""who":"Opponents""#, r#""who":"EachPlayer""#),
        (r#"{"Life":"Asker"}"#, r#"{"Life":"You"}"#),
        (r#"{"Life":"Asker"}"#, "20"),
        ("Clread23AsChosen", "PlayerAmong"),
    ],
)]
#[case::two_more_cards_in_hand(
    keeper(
        r#"{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}"#,
        "Ge",
        r#"{"Sum":[{"Count":[{"In":"Hand"},{"OwnedBy":"Asker"}]},2]}"#,
        "",
        r#"{"Draw":{}}"#,
    ),
    "{R}, {T}: Choose target opponent who has at least two more cards in hand than you do as you activate this ability. Draw a card.",
    &[
        ("at least two more", "at least three more"),
        ("at least two more", "more"),
        ("at least two more", "at least two fewer"),
        ("in hand", "in their graveyard"),
        ("Draw a card", "Draw two cards"),
    ],
    &[
        (r"},2]", r"},3]"),
        (r#""Ge""#, r#""Gt""#),
        (r#"{"In":"Hand"}"#, r#"{"In":"Graveyard"}"#),
    ],
)]
#[case::two_fewer_creature_cards(
    keeper(
        r#"{"Sum":[{"Count":[{"Type":"Creature"},{"In":"Graveyard"},{"OwnedBy":"You"}]},2]}"#,
        "Le",
        r#"{"Count":[{"Type":"Creature"},{"In":"Graveyard"},{"OwnedBy":"Asker"}]}"#,
        THEIRS,
        r#"{"Destroy":{"what":{"Target":1}}}"#,
    ),
    "{R}, {T}: Choose target opponent who has at least two fewer creature cards in their graveyard than you do as you activate this ability. Destroy target nonblack creature that player controls.",
    &[
        ("fewer", "more"),
        ("creature cards", "land cards"),
        ("in their graveyard", "in their library"),
        ("nonblack creature that player controls", "nonblack creature an opponent controls"),
    ],
    &[
        (r#""Le""#, r#""Ge""#),
        (r#"{"Type":"Creature"},{"In""#, r#"{"Type":"Land"},{"In""#),
        (r#"{"ControlledBy":{"Target":0}}"#, r#"{"ControlledBy":"Opponents"}"#),
    ],
)]
#[case::more_creatures(
    keeper(
        r#"{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#,
        "Gt",
        r#"{"Count":[{"Type":"Creature"},{"ControlledBy":"Asker"}]}"#,
        "",
        r#"{"GainLife":{"amount":3}}"#,
    ),
    "{R}, {T}: Choose target opponent who controls more creatures than you do as you activate this ability. You gain 3 life.",
    &[
        ("more creatures", "more lands"),
        ("more creatures", "fewer creatures"),
        ("controls", "owns"),
        ("You gain", "That player gains"),
    ],
    &[
        (r#"{"Type":"Creature"},{"ControlledBy":"Asker"}"#, r#"{"Type":"Land"},{"ControlledBy":"Asker"}"#),
        (r#""ControlledBy""#, r#""OwnedBy""#),
    ],
)]
fn clread24_a_fact_asked_as_the_ability_is_activated(
    #[case] data: String,
    #[case] clause: &str,
    #[case] clauses: Swaps<'_>,
    #[case] swaps: Swaps<'_>,
) {
    let rules = ability(&data);
    assert!(clx_says(&rules, clause), "{clause}");
    for (from, to) in clauses {
        let near = clause.replacen(from, to, 1);
        assert_ne!(near, clause, "{from}");
        assert!(!clx_says(&rules, &near), "accepted: {near}");
    }
    for (from, to) in swaps {
        let near = data.replace(from, to);
        assert_ne!(near, data, "{from}");
        assert!(!clx_says(&ability(&near), clause), "accepted: {near}");
    }
}
