//! Goal: idioms several cards share are written as printed (a creature that only meets its own kind, a spell or ability
//! countered the first time each turn, the excess of a damage step, cards drawn up to a number just compared, an attack
//! on the player no opponent has more life than, objects of the color of your choice), and a near miss of each (another
//! kind, the second time, another number, a draw of something else, a condition on you, a color chosen by another player
//! or asked for twice) is never written so.
use super::*;

/// The wordings of the ability of the JSON.
fn wordings(json: &str) -> Vec<String> {
    written_variants(&serde_json::from_str(json).expect("an ability"))
}

/// Whether the ability is written as the text.
fn says(json: &str, text: &str) -> bool {
    wordings(json).iter().any(|written| written == text)
}

/// Whether some wording of the ability has the words.
fn mentions(json: &str, words: &str) -> bool {
    wordings(json).iter().any(|written| written.contains(words))
}

/// A spell that makes a 1/1 colorless Spirit with these static changes.
fn spirit(mods: &str) -> String {
    format!(
        r#"{{"Spell":{{"effects":[{{"CreateToken":{{"token":{{"Custom":{{"name":"Spirit","types":["Creature"],"subtypes":["Spirit"],"power":1,"toughness":1,"abilities":[{{"Static":{{"affected":"This","mods":[{mods}]}}}}]}}}}}}}}]}}}}"#
    )
}

const BLOCKS_SPIRITS: &str = r#"{"CanBlockOnly":[{"Type":"Creature"},{"Subtype":"Spirit"}]}"#;

#[rstest]
#[case::its_kind(
    r#"{"CantBeBlockedBy":[{"Type":"Creature"},{"Not":{"Subtype":"Spirit"}}]}"#,
    true
)]
#[case::its_kind_cannot_block_it(
    r#"{"CantBeBlockedBy":[{"Type":"Creature"},{"Subtype":"Spirit"}]}"#,
    false
)]
#[case::another_kind(
    r#"{"CantBeBlockedBy":[{"Type":"Creature"},{"Not":{"Subtype":"Elf"}}]}"#,
    false
)]
#[case::cannot_be_blocked(r#""CantBeBlocked""#, false)]
fn a_creature_meets_only_its_kind(#[case] blocked: &str, #[case] said: bool) {
    let ability = spirit(&format!("{BLOCKS_SPIRITS},{blocked}"));
    let text = "Create a 1/1 colorless Spirit creature token with \"This token can't block or be blocked by non-Spirit creatures.\"";
    assert_eq!(says(&ability, text), said, "{:?}", wordings(&ability));
    assert_eq!(
        mentions(&ability, "can't block or be blocked by non-"),
        said
    );
}

#[rstest]
#[case::the_first("This", 1, "Dealer", true)]
#[case::the_second("This", 2, "Dealer", false)]
#[case::by_its_other_name("This", 1, "Triggering", true)]
#[case::another_creature("Other", 1, "Dealer", false)]
fn a_spell_is_countered_the_first_time(
    #[case] what: &str,
    #[case] nth: u32,
    #[case] countered: &str,
    #[case] said: bool,
) {
    let trigger = format!(
        r#"{{"Triggered":{{"when":{{"Nth":{{"event":{{"BecomesTarget":{{"what":["{what}"]}}}},"nth":{nth}}}}},"effects":[{{"Counter":{{"what":"{countered}"}}}}]}}}}"#
    );
    let granted = format!(
        r#"{{"Static":{{"affected":{{"Each":[{{"Type":"Creature"}},{{"ControlledBy":"You"}}]}},"mods":[{{"GrantAbility":{trigger}}}]}}}}"#
    );
    let words = "for the first time each turn, counter that spell or ability.";
    let text = format!("Whenever ~ becomes the target of a spell or ability {words}");
    assert_eq!(says(&trigger, &text), said, "{:?}", wordings(&trigger));
    // The same words about another permanent are a sentence of their own.
    for json in [&trigger, &granted] {
        let written = wordings(json);
        let own = |text: &&String| text.contains(words) && !text.contains("another permanent");
        assert_eq!(written.iter().any(|text| own(&text)), said, "{written:?}");
    }
}

/// Damage to a target of the kind whose excess is bound, then a step.
fn burn(kind: &str, step: &str) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{{"Type":"{kind}"}}]}}}}],"effects":[{{"DealDamage":{{"to":{{"Target":0}},"amount":4,"excess":{{"as":"excess"}}}}}},{step}]}}}}"#
    )
}

const BLOOD: &str = r#"{"CreateToken":{"token":{"Named":"blood"},"count":{"Bound":"excess"}}}"#;

#[rstest]
#[case::tokens(
    "Creature",
    BLOOD,
    "~ deals 4 damage to target creature. Create a number of Blood tokens equal to the amount of excess damage dealt to that creature this way.",
    true
)]
#[case::tapped_tokens(
    "Creature",
    r#"{"CreateToken":{"token":{"Named":"treasure"},"count":{"Bound":"excess"},"tapped":true}}"#,
    "~ deals 4 damage to target creature. Create a number of tapped Treasure tokens equal to the amount of excess damage dealt to that creature this way.",
    true
)]
#[case::life(
    "Creature",
    r#"{"GainLife":{"amount":{"Bound":"excess"}}}"#,
    "~ deals 4 damage to target creature. You gain life equal to the excess damage dealt this way.",
    true
)]
#[case::no_creature(
    "Planeswalker",
    BLOOD,
    "~ deals 4 damage to target planeswalker. Create a number of Blood tokens equal to the amount of excess damage dealt to that creature this way.",
    false
)]
#[case::a_fixed_number(
    "Creature",
    r#"{"CreateToken":{"token":{"Named":"blood"},"count":7}}"#,
    "~ deals 4 damage to target creature. Create a number of Blood tokens equal to the amount of excess damage dealt to that creature this way.",
    false
)]
#[case::twice_the_excess(
    "Creature",
    r#"{"GainLife":{"amount":{"Times":{"by":2,"of":{"Bound":"excess"}}}}}"#,
    "~ deals 4 damage to target creature. You gain life equal to the excess damage dealt this way.",
    false
)]
fn the_excess_is_worth_something(
    #[case] kind: &str,
    #[case] step: &str,
    #[case] text: &str,
    #[case] said: bool,
) {
    let ability = burn(kind, step);
    assert_eq!(says(&ability, text), said, "{:?}", wordings(&ability));
}

const THEIRS: &str = r#"{"Count":[{"OwnedBy":{"Target":0}},{"In":"Hand"}]}"#;
const YOURS: &str = r#"{"Count":[{"OwnedBy":"You"},{"In":"Hand"}]}"#;

/// A number less another.
fn less(more: &str, less: &str) -> String {
    format!(r#"{{"Sum":[{more},{{"Times":{{"by":-1,"of":{less}}}}}]}}"#)
}

/// "`left` `op` `right`" as a condition.
fn compare(left: &str, op: &str, right: &str) -> String {
    format!(r#"{{"Compare":{{"left":{left},"op":"{op}","right":{right}}}}}"#)
}

#[rstest]
#[case::more_than_you(compare(THEIRS, "Gt", YOURS), less(THEIRS, YOURS), true)]
#[case::by_one_or_more(compare(&less(THEIRS, YOURS), "Ge", "1"), less(THEIRS, YOURS), true)]
#[case::by_two_or_more(compare(&less(THEIRS, YOURS), "Ge", "2"), less(THEIRS, YOURS), false)]
#[case::the_other_way(compare(THEIRS, "Gt", YOURS), less(YOURS, THEIRS), false)]
#[case::all_of_theirs(compare(THEIRS, "Gt", YOURS), THEIRS.to_owned(), false)]
#[case::seven(compare(THEIRS, "Gt", YOURS), "7".to_owned(), false)]
fn cards_are_drawn_up_to_the_difference(
    #[case] condition: String,
    #[case] count: String,
    #[case] said: bool,
) {
    let ability = format!(
        r#"{{"Spell":{{"targets":[{{"what":"Opponent"}}],"effects":[{{"If":{{"condition":{condition},"then":[{{"Draw":{{"count":{count}}}}}]}}}}]}}}}"#
    );
    let text =
        "If target opponent has more cards in hand than you, draw cards equal to the difference.";
    assert_eq!(says(&ability, text), said, "{:?}", wordings(&ability));
}

#[rstest]
#[case::up_to_three("3", "Lt", "3", true)]
#[case::three_or_fewer("3", "Le", "3", false)]
#[case::below_two_up_to_three("2", "Lt", "3", false)]
fn a_hand_is_filled_up_after_another_step(
    #[case] below: &str,
    #[case] op: &str,
    #[case] size: &str,
    #[case] said: bool,
) {
    let condition = compare(YOURS, op, below);
    let count = less(size, YOURS);
    let ability = format!(
        r#"{{"Spell":{{"effects":[{{"GainLife":{{"amount":1}}}},{{"If":{{"condition":{condition},"then":[{{"Draw":{{"count":{count}}}}}]}}}}]}}}}"#
    );
    let text = "You gain 1 life. Then if you have fewer than three cards in hand, draw cards equal to the difference.";
    assert_eq!(says(&ability, text), said, "{:?}", wordings(&ability));
}

#[rstest]
#[case::they_have_the_most(r#"{"Life":"Against"}"#, "Ge", r#"{"HighestLife":"Opponents"}"#, true)]
#[case::the_most_is_theirs(r#"{"HighestLife":"Opponents"}"#, "Le", r#"{"Life":"Against"}"#, true)]
#[case::you_have_the_most(r#"{"Life":"You"}"#, "Ge", r#"{"HighestLife":"Opponents"}"#, false)]
#[case::someone_has_more(r#"{"HighestLife":"Opponents"}"#, "Gt", r#"{"Life":"Against"}"#, false)]
#[case::seven_life(r#"{"Life":"You"}"#, "Ge", "7", false)]
fn the_player_attacked_has_the_most_life(
    #[case] left: &str,
    #[case] op: &str,
    #[case] right: &str,
    #[case] said: bool,
) {
    let condition = compare(left, op, right);
    let ability = format!(
        r#"{{"Triggered":{{"when":{{"AttacksPlayer":{{"what":["This"],"at":"EachPlayer"}}}},"if":{condition},"effects":[{{"Draw":{{}}}}]}}}}"#
    );
    let text =
        "Whenever ~ attacks a player, if no opponent has more life than that player, draw a card.";
    assert_eq!(says(&ability, text), said, "{:?}", wordings(&ability));
}

const COLOR: &str = r#"{"ChooseValue":{"kind":"Color","as":"chosen"}}"#;

#[rstest]
#[case::permanents(
    COLOR,
    r#"{"Move":{"what":{"Each":[{"ChosenAs":"chosen"}]},"to":"Hand"}}"#,
    "Return all permanents of the color of your choice to their owners' hands.",
    true
)]
#[case::enchantments(
    COLOR,
    r#"{"Destroy":{"what":{"Each":[{"Type":"Enchantment"},{"ChosenAs":"chosen"}]}}}"#,
    "Destroy all enchantments of the color of your choice.",
    true
)]
#[case::a_color_named(
    COLOR,
    r#"{"Destroy":{"what":{"Each":[{"Type":"Enchantment"},{"Color":"Green"}]}}}"#,
    "Destroy all enchantments of the color of your choice.",
    false
)]
#[case::every_other_color(
    COLOR,
    r#"{"Destroy":{"what":{"Each":[{"Type":"Enchantment"},{"Not":{"ChosenAs":"chosen"}}]}}}"#,
    "Destroy all enchantments of the color of your choice.",
    false
)]
#[case::a_type_chosen(
    r#"{"ChooseValue":{"kind":"CreatureType","as":"chosen"}}"#,
    r#"{"Destroy":{"what":{"Each":[{"Type":"Enchantment"},{"ChosenAs":"chosen"}]}}}"#,
    "Destroy all enchantments of the color of your choice.",
    false
)]
fn objects_of_the_color_of_your_choice(
    #[case] choice: &str,
    #[case] step: &str,
    #[case] text: &str,
    #[case] said: bool,
) {
    let ability = format!(r#"{{"Spell":{{"effects":[{choice},{step}]}}}}"#);
    assert_eq!(says(&ability, text), said, "{:?}", wordings(&ability));
}
