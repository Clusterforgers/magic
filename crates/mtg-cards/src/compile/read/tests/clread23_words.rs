//! Goal: a creature that isn't attacking, mana produced instead of any other type, and a player judged as the ability is
//! activated are written toward the printed clause; another player, time, kind of land, mana or number is refused.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};

#[rstest]
#[case::nonattacking(r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"Not":"Attacking"}]}}],"effects":[{"Untap":{"what":{"Target":0}}},{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":1,"toughness":3}}],"duration":"UntilEndOfTurn"}}]}}"#,"Untap target nonattacking creature. It gets +1/+3 until end of turn.",&[("nonattacking","attacking"),("nonattacking","nonblocking"),("nonattacking creature","creature")],&[(r#"{"Not":"Attacking"}"#,r#""Attacking""#),(r#"{"Not":"Attacking"}"#,r#"{"Not":"Blocking"}"#)])]
#[case::each_land(r#"{"Rule":{"rule":{"ManaProduced":{"what":[{"Type":"Land"}],"who":"EachPlayer","change":{"OnlyType":"Colorless"}}}}}"#,"If a land is tapped for mana, it produces colorless mana instead of any other type.",&[("a land","a nonbasic land"),("colorless mana","{B}"),("any other type","any other type and amount")],&[(r#""OnlyType":"Colorless""#,r#""OnlyType":"Black""#),(r#""EachPlayer""#,r#""You""#),(r#""OnlyType""#,r#""One""#)])]
#[case::this_turn(r#"{"Spell":{"effects":[{"Rule":{"rule":{"ManaProduced":{"what":[{"Type":"Land"},{"Not":{"Supertype":"Basic"}}],"who":"EachPlayer","change":{"OnlyType":"Colorless"}}},"duration":"UntilEndOfTurn"}}]}}"#,"Until end of turn, if a player taps a nonbasic land for mana, it produces colorless mana instead of any other type.",&[("Until end of turn, if","If"),("a player taps","you tap"),("nonbasic land","land")],&[(r#""UntilEndOfTurn""#,r#""Forever""#),(r#""EachPlayer""#,r#""Opponents""#),(r#"{"Not":{"Supertype":"Basic"}}"#,r#"{"Supertype":"Basic"}"#)])]
#[case::a_land_you_control(r#"{"Activated":{"cost":"{U}","effects":[{"Rule":{"rule":{"ManaProduced":{"what":[{"Type":"Land"},{"ControlledBy":"You"}],"who":"You","change":{"OnlyType":"Blue"}}},"duration":"UntilEndOfTurn"}}]}}"#,"{U}: Until end of turn, if you tap a land you control for mana, it produces {U} instead of any other type.",&[("if you tap","if a player taps"),("a land you control","a land"),("produces {U}","produces {R}")],&[(r#""OnlyType":"Blue""#,r#""OnlyType":"Red""#),(r#""who":"You""#,r#""who":"EachPlayer""#),(r#",{"ControlledBy":"You"}"#,"")])]
#[case::judged_as_activated(r#"{"Activated":{"cost":[{"Mana":"{U}"},"Tap"],"targets":[{"what":{"Clread23AsChosen":{"PlayersWhere":{"who":"Opponents","test":{"Compare":{"left":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"op":"Ge","right":{"Sum":[{"Count":[{"In":"Hand"},{"OwnedBy":"Asker"}]},2]}}}}}}}],"effects":[{"Draw":{}}]}}"#,"{U}, {T}: Choose target opponent who has at least two more cards in hand than you do as you activate this ability. Draw a card.",&[(" as you activate this ability",""),("at least two more","more"),("cards in hand","life"),("target opponent","target player"),("at least two more","at least three more")],&[(r#""Clread23AsChosen""#,r#""PlayerAmong""#),(r#""op":"Ge""#,r#""op":"Gt""#),(r#""Opponents""#,r#""EachPlayer""#),(",2]",",3]")])]
fn clread23_near_misses_are_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
