//! Goal: a trigger whose intervening "if" counts something (the state of ~ as one object, what a player controls, what is on the battlefield, the events of the turn) reads back as the printed clause, and a near miss with other rules does not.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// A trigger on the event with the intervening condition and one draw.
fn draw_if(when: &str, held: &str) -> String {
    format!(r#"{{"Triggered":{{"when":{when},"if":{held},"effects":[{{"Draw":{{}}}}]}}}}"#)
}

const YOUR_END: &str = r#"{"StepBegins":{"step":"End","whose":"You"}}"#;
const YOUR_UPKEEP: &str = r#"{"StepBegins":{"step":"Upkeep","whose":"You"}}"#;
const EACH_END: &str = r#"{"StepBegins":{"step":"End"}}"#;
const OPPONENT_END: &str = r#"{"StepBegins":{"step":"End","whose":"Opponents"}}"#;
const ATTACKS: &str = r#"{"Attacks":{"what":["This"]}}"#;

/// The number of objects the selector picks compared with a fixed number.
fn count(selector: &str, op: &str, right: u32) -> String {
    format!(r#"{{"Compare":{{"left":{{"Count":{selector}}},"op":"{op}","right":{right}}}}}"#)
}

/// The events of the turn the filter picks, for every player, compared with a fixed number.
fn tally(event: &str, filter: &str, op: &str, right: u32) -> String {
    format!(
        r#"{{"Compare":{{"left":{{"Tally":{{"event":"{event}","who":"EachPlayer","filter":{filter}}}}},"op":"{op}","right":{right}}}}}"#
    )
}

#[rstest]
#[case::didnt_attack(
    YOUR_END,
    count(r#"["This",{"Not":"AttackedThisTurn"}]"#, "Ge", 1),
    "At the beginning of your end step, if this creature didn't attack this turn, draw a card."
)]
#[case::didnt_enter(
    YOUR_END,
    count(r#"["This",{"Not":"EnteredThisTurn"}]"#, "Ge", 1),
    "At the beginning of your end step, if this creature didn't enter the battlefield this turn, draw a card."
)]
#[case::entered(
    EACH_END,
    count(r#"["This","EnteredThisTurn"]"#, "Ge", 1),
    "At the beginning of each end step, if ~ entered this turn, draw a card."
)]
#[case::power(
    ATTACKS,
    count(r#"["This",{"Compare":{"stat":"Power","op":"Ge","to":6}}]"#, "Ge", 1),
    "Whenever this creature attacks, if its power is 6 or greater, draw a card."
)]
#[case::luck_counters(
    YOUR_UPKEEP,
    count(
        r#"["This",{"CounterCount":{"kind":{"Other":"luck"},"op":"Ge","to":10}}]"#,
        "Ge",
        1
    ),
    "At the beginning of your upkeep, if this enchantment has ten or more luck counters on it, draw a card."
)]
#[case::fewer_counters(
    YOUR_UPKEEP,
    count(
        r#"["This",{"CounterCount":{"kind":"+1/+1","op":"Le","to":2}}]"#,
        "Ge",
        1
    ),
    "At the beginning of your upkeep, if this creature has fewer than three +1/+1 counters on it, draw a card."
)]
#[case::or_fewer(
    YOUR_UPKEEP,
    count(
        r#"["This",{"CounterCount":{"kind":{"Other":"judgment"},"op":"Le","to":2}}]"#,
        "Ge",
        1
    ),
    "At the beginning of your upkeep, if this creature has two or fewer judgment counters on it, draw a card."
)]
#[case::thirty(
    YOUR_UPKEEP,
    count(r#"[{"Type":"Artifact"},{"ControlledBy":"You"}]"#, "Ge", 30),
    "At the beginning of your upkeep, if you control thirty or more artifacts, draw a card."
)]
#[case::greatest_among(ATTACKS, count(r#"[{"Type":"Creature"},{"GreatestAmong":{"group":[{"Type":"Creature"}],"stat":"Power"}},{"ControlledBy":"You"}]"#, "Ge", 1), "Whenever ~ attacks, if you control a creature with the greatest power among creatures on the battlefield, draw a card.")]
#[case::no_counters(
    YOUR_UPKEEP,
    count(r#"["This",{"HasCounter":{"Other":"arrowhead"}}]"#, "Eq", 0),
    "At the beginning of your upkeep, if there are no arrowhead counters on this artifact, draw a card."
)]
#[case::enchanted(
    ATTACKS,
    count(r#"["This",{"HasAttached":[{"Subtype":"Aura"}]}]"#, "Ge", 1),
    "Whenever ~ attacks, if it's enchanted, draw a card."
)]
#[case::lacks_keyword(
    ATTACKS,
    count(r#"["This",{"HasKeyword":"FirstStrike"}]"#, "Eq", 0),
    "Whenever this creature attacks, if it doesn't have first strike, draw a card."
)]
#[case::dealt_damage(
    EACH_END,
    count(
        r#"["This",{"DidThisTurn":{"event":"Damaged","to":"Opponents"}}]"#,
        "Ge",
        1
    ),
    "At the beginning of each end step, if this creature dealt damage to an opponent this turn, draw a card."
)]
#[case::attacked_or_blocked(
    EACH_END,
    count(
        r#"["This",{"AnyOf":["AttackedThisTurn",{"DidThisTurn":{"event":"Blocked"}}]}]"#,
        "Ge",
        1
    ),
    "At the beginning of each end step, if this creature attacked or blocked this turn, draw a card."
)]
#[case::enchanted_power(
    EACH_END,
    count(
        r#"[{"Type":"Creature"},{"Is":"Attached"},{"Compare":{"op":"Ge","stat":"Power","to":4}}]"#,
        "Ge",
        1
    ),
    "At the beginning of each end step, if enchanted creature's power is 4 or greater, draw a card."
)]
#[case::not_owned(
    YOUR_END,
    count(r#"[{"Not":{"OwnedBy":"You"}},{"ControlledBy":"You"}]"#, "Ge", 3),
    "At the beginning of your end step, if you control three or more permanents you don't own, draw a card."
)]
#[case::exactly_one(
    YOUR_END,
    count(r#"[{"Type":"Creature"},{"ControlledBy":"You"}]"#, "Eq", 1),
    "At the beginning of your end step, if you control exactly one creature, draw a card."
)]
#[case::defending_none(
    ATTACKS,
    count(r#"[{"Subtype":"Wall"},{"ControlledBy":"Defending"}]"#, "Eq", 0),
    "Whenever this creature attacks, if defending player controls no Walls, draw a card."
)]
#[case::that_player(
    r#"{"StepBegins":{"step":"Upkeep"}}"#,
    count(r#"[{"Subtype":"Plains"},{"ControlledBy":"ActivePlayer"}]"#, "Ge", 1),
    "At the beginning of each player's upkeep, if that player controls a Plains, draw a card."
)]
#[case::named(
    ATTACKS,
    count(
        r#"[{"Type":"Creature"},{"ControlledBy":"You"},{"Named":"Darkstar"}]"#,
        "Eq",
        0
    ),
    "Whenever ~ attacks, if you don't control a creature named Darkstar, draw a card."
)]
#[case::battlefield(
    YOUR_UPKEEP,
    count(r#"[{"Type":"Land"}]"#, "Ge", 7),
    "At the beginning of your upkeep, if there are seven or more lands on the battlefield, draw a card."
)]
#[case::battlefield_none(
    YOUR_UPKEEP,
    count(r#"[{"Subtype":"Zombie"}]"#, "Eq", 0),
    "At the beginning of your upkeep, if there are no Zombies on the battlefield, draw a card."
)]
#[case::greatest(YOUR_UPKEEP, count(r#"[{"Type":"Artifact"},{"GreatestAmong":{"group":[{"Type":"Artifact"}],"stat":"ManaValue"}},{"ControlledBy":"You"}]"#, "Ge", 1), "At the beginning of your upkeep, if you control the artifact with the highest mana value or tied for the highest mana value, draw a card.")]
#[case::library(
    YOUR_UPKEEP,
    count(r#"[{"OwnedBy":"You"},{"In":"Library"}]"#, "Ge", 200),
    "At the beginning of your upkeep, if you have 200 or more cards in your library, draw a card."
)]
#[case::more_than_you(OPPONENT_END, r#"{"Compare":{"left":{"Count":[{"Type":"Land"},{"ControlledBy":"ActivePlayer"}]},"op":"Gt","right":{"Count":[{"Type":"Land"},{"ControlledBy":"You"}]}}}"#.to_owned(), "At the beginning of each opponent's end step, if that player controls more lands than you, draw a card.")]
#[case::desert(ATTACKS, format!(r#"{{"Any":[{},{}]}}"#, count(r#"[{"Subtype":"Desert"},{"ControlledBy":"You"}]"#, "Ge", 1), count(r#"[{"Subtype":"Desert"},{"In":"Graveyard"},{"OwnedBy":"You"}]"#, "Ge", 1)), "Whenever this creature attacks, if you control a Desert or there is a Desert card in your graveyard, draw a card.")]
#[case::no_spell(
    YOUR_END,
    tally("SpellCast", r#"[{"ControlledBy":"You"}]"#, "Eq", 0),
    "At the beginning of your end step, if you didn't cast a spell this turn, draw a card."
)]
#[case::from_hand(
    YOUR_END,
    tally(
        "SpellCast",
        r#"[{"WasCast":{"by":"You","from":"Hand"}},{"OwnedBy":"You"}]"#,
        "Lt",
        1
    ),
    "At the beginning of your end step, if you haven't cast a spell from your hand this turn, draw a card."
)]
#[case::noncreature_spell(
    r#"{"StepBegins":{"step":"BeginCombat","whose":"You"}}"#,
    tally(
        "SpellCast",
        r#"[{"Not":{"Type":"Creature"}},{"ControlledBy":"You"}]"#,
        "Ge",
        1
    ),
    "At the beginning of combat on your turn, if you've cast a noncreature spell this turn, draw a card."
)]
#[case::two_spells(
    r#"{"ZoneChange":{"to":"Battlefield","what":["This"]}}"#,
    tally("SpellCast", r#"[{"ControlledBy":"You"}]"#, "Ge", 2),
    "When this creature enters, if you've cast two or more spells this turn, draw a card."
)]
#[case::that_player_spell(
    OPPONENT_END,
    tally(
        "SpellCast",
        r#"[{"Type":"Creature"},{"ControlledBy":"ActivePlayer"}]"#,
        "Eq",
        0
    ),
    "At the beginning of each opponent's end step, if that player didn't cast a creature spell this turn, draw a card."
)]
#[case::celebration(
    YOUR_END,
    tally(
        "Entered",
        r#"[{"Not":{"Type":"Land"}},{"ControlledBy":"You"}]"#,
        "Ge",
        2
    ),
    "At the beginning of your end step, if two or more nonland permanents entered the battlefield under your control this turn, draw a card."
)]
#[case::another_entered(
    YOUR_END,
    tally(
        "Entered",
        r#"[{"Type":"Creature"},{"ControlledBy":"You"},"Other"]"#,
        "Ge",
        1
    ),
    "At the beginning of your end step, if another creature entered the battlefield under your control this turn, draw a card."
)]
#[case::died_under(
    YOUR_END,
    tally("Died", r#"[{"Type":"Creature"},{"ControlledBy":"You"}]"#, "Ge", 1),
    "At the beginning of your end step, if a creature died under your control this turn, draw a card."
)]
#[case::none_died(
    EACH_END,
    tally("Died", r#"[{"Type":"Creature"}]"#, "Eq", 0),
    "At the beginning of each end step, if no creatures died this turn, draw a card."
)]
#[case::put_into_graveyard(
    YOUR_END,
    tally(
        "Died",
        r#"[{"AnyOf":[{"Type":"Creature"},{"Type":"Artifact"}]}]"#,
        "Ge",
        1
    ),
    "At the beginning of your end step, if an artifact or creature was put into a graveyard from the battlefield this turn, draw a card."
)]
#[case::counter_on_self(
    YOUR_END,
    tally("CountersPut", r#"["This"]"#, "Ge", 1),
    "At the beginning of your end step, if a counter was put on ~ this turn, draw a card."
)]
#[case::none_attacked(
    EACH_END,
    tally("Attacked", "[]", "Eq", 0),
    "At the beginning of each end step, if no creatures attacked this turn, draw a card."
)]
fn gn1ja_the_counted_condition_writes(
    #[case] when: &str,
    #[case] held: String,
    #[case] clause: &str,
) {
    assert!(written(&draw_if(when, &held), clause), "{clause}");
}

#[rstest]
#[case::counters_put_by_you(
    r#"{"Compare":{"left":{"Tally":{"event":"CountersPut","who":"You","filter":[{"Type":"Creature"}]}},"op":"Ge","right":1}}"#,
    "At the beginning of each end step, if you put a counter on a creature this turn, draw a card."
)]
fn gn1ja_the_tally_of_one_player_writes(#[case] held: &str, #[case] clause: &str) {
    assert!(written(&draw_if(EACH_END, held), clause), "{clause}");
}

#[rstest]
// A token that entered under your control was not always created by you.
#[case::entered_is_not_created(
    YOUR_END,
    tally("Entered", r#"["Token",{"ControlledBy":"You"}]"#, "Ge", 1),
    "At the beginning of your end step, if you created a token this turn, draw a card."
)]
// Only a creature dies (CR 700.4): a subtype alone is no creature.
#[case::subtype_is_no_creature(
    YOUR_END,
    tally("Died", r#"[{"Subtype":"Phyrexian"},{"ControlledBy":"You"}]"#, "Ge", 1),
    "At the beginning of your end step, if a Phyrexian died under your control this turn, draw a card."
)]
#[case::count_is_not_none(
    ATTACKS,
    count(r#"[{"Subtype":"Wall"},{"ControlledBy":"Defending"}]"#, "Ge", 1),
    "Whenever this creature attacks, if defending player controls no Walls, draw a card."
)]
#[case::other_player(
    OPPONENT_END,
    count(r#"[{"Type":"Land"},{"ControlledBy":"Opponents"}]"#, "Ge", 1),
    "At the beginning of each opponent's end step, if that player controls a land, draw a card."
)]
// Being attacking is no kind of permanent on the battlefield.
#[case::attacking_is_no_kind(
    ATTACKS,
    count(r#"[{"Subtype":"Warrior"},"Attacking","Other"]"#, "Ge", 1),
    "Whenever ~ attacks, if there is another attacking Warrior on the battlefield, draw a card."
)]
#[case::didnt_is_not_did(
    YOUR_END,
    count(r#"["This","AttackedThisTurn"]"#, "Ge", 1),
    "At the beginning of your end step, if this creature didn't attack this turn, draw a card."
)]
#[case::two_of_a_kind(
    YOUR_END,
    tally(
        "SpellCast",
        r#"[{"Type":"Creature"},{"ControlledBy":"You"}]"#,
        "Ge",
        2
    ),
    "At the beginning of your end step, if you've cast two or more spells this turn, draw a card."
)]
fn gn1ja_a_near_miss_does_not_write(
    #[case] when: &str,
    #[case] held: String,
    #[case] clause: &str,
) {
    assert!(!written(&draw_if(when, &held), clause), "{clause}");
}
