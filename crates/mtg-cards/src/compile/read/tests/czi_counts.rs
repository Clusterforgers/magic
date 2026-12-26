//! Goal: "instead of one" and "instead of two" are written of a count that asks; another number, group, zone or condition, the
//! numbers the other way round, and one word less are refused.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};

#[rstest]
#[case::two_from_among_the_revealed(
    r#"{"Spell":{"effects":[{"LookAtTop":{"count":5,"as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Type":"Creature"}]},"count":{"min":0,"max":{"When":{"condition":{"Compare":{"left":{"Count":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"OwnedBy":"You"},{"In":"Graveyard"}]},"op":"Ge","right":2}},"then":2,"otherwise":1}}},"as":"kept2"}},{"Move":{"what":{"Bound":"kept2"},"to":"Hand"}},{"Move":{"what":{"Bound":"top"},"to":"Graveyard"}}]}}"#,
    "Reveal the top five cards of your library. You may put a creature card from among them into your hand. Put the rest into your graveyard.\nSpell mastery — If there are two or more instant and/or sorcery cards in your graveyard, put up to two creature cards from among the revealed cards into your hand instead of one.",
    &[("put up to two", "put up to three"), ("instead of one", "instead of two"), ("up to two creature cards", "up to two land cards"), ("cards into your hand instead", "cards onto the battlefield instead"), (" instead of one", ""), ("If there are", "When there are"), ("two or more", "three or more"), ("from among the revealed cards", "from among the exiled cards")],
    &[(r#""then":2,"otherwise":1"#, r#""then":3,"otherwise":1"#), (r#""then":2,"otherwise":1"#, r#""then":1,"otherwise":2"#), (r#""op":"Ge","right":2"#, r#""op":"Le","right":2"#), (r#"{"min":0,"max""#, r#"{"min":1,"max""#), (r#""to":"Hand""#, r#""to":{"Battlefield":{}}"#)],
)]
#[case::three_instead_of_two(
    r#"{"Spell":{"effects":[{"Search":{"filter":[{"Supertype":"Basic"},{"Subtype":"Forest"}],"count":{"min":0,"max":{"When":{"condition":{"Compare":{"left":{"Count":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"OwnedBy":"You"},{"In":"Graveyard"}]},"op":"Ge","right":2}},"then":3,"otherwise":2}}},"reveal":true,"as":"land"}},{"Choose":{"from":{"Bound":"land"},"as":"kept","rest_as":"rest"}},{"Move":{"what":{"Bound":"kept"},"to":{"Battlefield":{"tapped":true}}}},{"Move":{"what":{"Bound":"rest"},"to":"Hand"}},{"Shuffle":{}}]}}"#,
    "Search your library for up to two basic Forest cards, reveal those cards, and put one onto the battlefield tapped and the rest into your hand. Then shuffle.\nSpell mastery — If there are two or more instant and/or sorcery cards in your graveyard, search your library for up to three basic Forest cards instead of two.",
    &[("up to three", "up to four"), ("instead of two", "instead of one"), ("three basic Forest cards", "three Forest cards"), ("three basic Forest", "three basic Swamp"), (" instead of two", ""), ("in your graveyard", "in your hand"), ("cards in your graveyard, search your library", "cards in your graveyard, search your graveyard")],
    &[(r#""then":3,"otherwise":2"#, r#""then":2,"otherwise":3"#), (r#""then":3,"otherwise":2"#, r#""then":4,"otherwise":2"#), (r#"{"Supertype":"Basic"},"#, r#""#), (r#""op":"Ge","right":2"#, r#""op":"Ge","right":1"#), (r#","reveal":true"#, r#""#)],
)]
#[case::two_if_kicked(
    r#"{"Spell":{"effects":[{"Search":{"filter":[{"Type":"Land"},{"Supertype":"Basic"}],"count":{"min":0,"max":{"When":{"condition":"Kicked","then":2,"otherwise":1}}},"reveal":true,"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":"Hand"}},{"Shuffle":{}}]}}"#,
    "Search your library for a basic land card, reveal it, put it into your hand, then shuffle. If this spell was kicked, search your library for two basic land cards instead of one.",
    &[("for two basic", "for three basic"), ("two basic land cards", "two land cards"), ("was kicked", "was bargained"), ("was kicked", "wasn't kicked"), ("instead of one", "instead of two"), (" instead of one", "")],
    &[(r#""Kicked""#, r#"{"Not":"Kicked"}"#), (r#""then":2"#, r#""then":3"#), (r#""to":"Hand""#, r#""to":{"Battlefield":{}}"#), (r#"{"min":0,"max""#, r#"{"min":1,"max""#)],
)]
#[case::two_onto_the_battlefield(
    r#"{"Spell":{"effects":[{"LookAtTop":{"count":8,"as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Type":"Creature"}]},"count":{"min":0,"max":{"When":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"},{"Compare":{"stat":"Power","op":"Ge","to":4}}]},"op":"Ge","right":1}},"then":2,"otherwise":1}}},"as":"kept2"}},{"Move":{"what":{"Bound":"kept2"},"to":{"Battlefield":{}}}},{"Move":{"what":{"Bound":"top"},"to":"Graveyard"}}]}}"#,
    "Reveal the top eight cards of your library. You may put a creature card from among them onto the battlefield. Put the rest into your graveyard.\nFerocious — If you control a creature with power 4 or greater, you may put two creature cards onto the battlefield instead of one.",
    &[("put two creature", "put three creature"), ("two creature cards onto the battlefield", "two creature cards into your hand"), ("two creature cards", "two land cards"), ("power 4 or greater", "power 4 or less"), ("If you control", "If an opponent controls"), (" instead of one", "")],
    &[(r#""to":4"#, r#""to":5"#), (r#""then":2,"otherwise":1"#, r#""then":1,"otherwise":2"#), (r#"{"Battlefield":{}}"#, r#"{"Battlefield":{"tapped":true}}"#), (r#"{"ControlledBy":"You"}"#, r#"{"ControlledBy":"Opponents"}"#)],
)]
#[case::a_size_in_the_next_sentence(
    r#"{"Activated":{"cost":"{1}{W}{B}","effects":[{"CreateToken":{"token":{"Custom":{"name":"Spirit","colors":["White","Black"],"types":["Enchantment","Creature"],"subtypes":["Spirit"],"power":0,"toughness":0,"abilities":[{"Static":{"affected":"This","mods":[{"SetPT":{"power":{"Counters":{"on":"You","counter":{"Other":"experience"}}},"toughness":{"Counters":{"on":"You","counter":{"Other":"experience"}}}}}],"defining":true}}]}}}}]}}"#,
    "{1}{W}{B}: Create a white and black Spirit enchantment creature token. It has \"This creature's power and toughness are each equal to the number of experience counters you have.\"",
    &[("creature token.", "1/1 creature token."), ("a white and black", "a 1/1 white and black"), ("power and toughness are each", "power is"), ("experience counters", "energy counters"), ("you have", "your opponents have"), ("It has", "It gains")],
    &[(r#""power":0,"toughness":0"#, r#""power":1,"toughness":1"#), (r#""defining":true"#, r#""defining":false"#), (r#""toughness":{"Counters":{"on":"You","counter":{"Other":"experience"}}}"#, r#""toughness":0"#), (r#""Enchantment","#, r#""#)],
)]
#[case::it_deals_once_sacrificed(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Human","colors":["Red"],"types":["Creature"],"subtypes":["Human"],"power":1,"toughness":1}}}},{"If":{"condition":{"Compare":{"left":{"Count":[{"ControlledBy":"You"}]},"op":"Eq","right":13}},"then":[{"May":{"effects":[{"Sacrifice":{"filter":["This"],"as":"sacrificed"}}]}}]}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"sacrificed"},"selector":[],"op":"Ge","right":1}},"then":[{"Reflexive":{"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":7}}]}}]}}]}}"#,
    "At the beginning of your end step, create a 1/1 red Human creature token. Then if you control exactly thirteen permanents, you may sacrifice this enchantment. When you do, it deals 7 damage to any target.",
    &[("it deals 7", "that token deals 7"), ("it deals 7", "it deals 6"), ("exactly thirteen", "thirteen or more"), ("you may sacrifice this enchantment", "you may sacrifice it"), ("When you do", "If you do"), ("you may sacrifice", "sacrifice"), ("end step", "upkeep")],
    &[(r#""amount":7"#, r#""amount":8"#), (r#""filter":["This"]"#, r#""filter":[{"Type":"Creature"}]"#), (r#""op":"Eq","right":13"#, r#""op":"Ge","right":13"#), (r#"{"DealDamage":{"to""#, r#"{"DealDamage":{"source":"Triggering","to""#)],
)]
fn near_misses_are_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
