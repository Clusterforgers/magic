//! Goal: coins flipped together, the card under a face-down permanent, the only target of a spell, cards put into a
//! graveyard this turn, a permission on the turns a counter is put, a number of crew, a permission for the next turn, a copy with a counter of its own, cards ever exiled with
//! a permanent and what crewed it are written toward their clauses; another number, turn, kind of counter, thing counted
//! or player is refused.
use rstest::rstest;

use super::*;
use crate::ability::Ability;

const COINS: &str = r#"{"Spell":{"effects":[{"FlipCoin":{"won_as":"won","count":"X"}},{"CreateToken":{"token":{"Named":"treasure"},"count":{"Bound":"won"}}}]}}"#;
const RELAY: &str = r#"{"Spell":{"effects":[{"ExileTop":{"as":"card"}},{"Rule":{"rule":{"MayCast":{"from":"Exile","only":{"Bound":"card"},"play":true}},"duration":"TheirNextTurn"}}]}}"#;
const COPY: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"CreateToken":{"token":{"EntersWith":{"token":{"CopyOf":{"of":{"Target":0}}},"counter":"+1/+1","count":1}}}}]}}"#;
const URN: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"End"}},"if":{"Compare":{"left":{"CardsEverExiledWith":"This"},"op":"Ge","right":3}},"effects":[{"Draw":{}}]}}"#;
const CREW: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"if":{"Compare":{"left":{"TallyTo":{"event":"Crewed","to":"This","filter":[{"Subtype":"Assassin"}]}},"op":"Ge","right":1}},"effects":[{"Draw":{}}]}}"#;

const CARD: &str = r#"{"Activated":{"cost":"{1}{G}","targets":[{"what":{"Object":["FaceDown"]}}],"effects":[{"Reveal":{"what":{"Target":0}}},{"If":{"condition":{"Matches":{"subject":{"Target":0},"selector":[{"CardIs":[{"Type":"Creature"}]}]}},"then":[{"May":{"effects":[{"TurnFaceUp":{"what":{"Target":0}}}]}}]}}]}}"#;
const LONE: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"R114TargetsOnlyOne":[{"Type":"Creature"},{"In":"Battlefield"}]}],"by":"You"}},"effects":[{"Untap":{"what":"Against"}}]}}"#;
const GRAVED: &str = r#"{"Spell":{"effects":[{"GainLife":{"amount":{"Sum":[{"Tallied":{"who":"You","what":{"CardsGravedFrom":"Hand"}}},{"Tallied":{"who":"You","what":{"CardsGravedFrom":"Library"}}}]}}}]}}"#;
const SAGA: &str = r#"{"Triggered":{"when":{"Chapter":{"number":1}},"effects":[{"ExileTop":{"as":"chain"}},{"Rule":{"rule":{"MayCast":{"from":"Exile","only":{"Bound":"chain"},"play":true,"when":{"Compare":{"left":{"CountersPutOn":{"on":"This","counter":{"Other":"lore"},"by":"You"}},"op":"Gt","right":0}}}},"duration":"Forever"}}]}}"#;
const PAIR: &str = r#"{"Triggered":{"when":{"Nth":{"event":{"BecomesCrewed":{"what":["This"]}},"nth":1}},"if":{"Compare":{"left":"Triggering","op":"Eq","right":2}},"effects":[{"Draw":{}}]}}"#;

#[rstest]
#[case::card_under_it(CARD, "{1}{G}: Reveal target face-down permanent. If it's a creature card, you may turn it face up.", &[
    "{1}{G}: Reveal target face-down permanent. If it's a creature, you may turn it face up.",
    "{1}{G}: Reveal target face-down permanent. If it's a land card, you may turn it face up.",
], &[(r#"{"CardIs":[{"Type":"Creature"}]}"#, r#"{"Type":"Creature"}"#), (r#"[{"Type":"Creature"}]"#, r#"[{"Type":"Land"}]"#)])]
#[case::its_only_target(LONE, "Whenever you cast a spell that targets only a single creature, untap that creature.", &[
    "Whenever you cast a spell that targets only a single creature, untap target creature.",
    "Whenever you cast a spell that targets a creature, untap that creature.",
    "Whenever an opponent casts a spell that targets only a single creature, untap that creature.",
], &[("Against", "This"), ("Against", "Triggering")])]
#[case::put_into_the_graveyard(GRAVED, "You gain life equal to the number of cards that were put into your graveyard from your hand or library this turn.", &[
    "You gain life equal to the number of cards that were put into your graveyard from your hand this turn.",
    "You gain life equal to the number of cards that were put into your graveyard from your hand or library.",
], &[(r#""CardsGravedFrom":"Library""#, r#""CardsGravedFrom":"Hand""#), (r#""who":"You""#, r#""who":"Opponents""#)])]
#[case::a_turn_of_a_counter(SAGA, "I \u{2014} Exile the top card of your library. During any turn you put a lore counter on this Saga, you may play that card.", &[
    "I \u{2014} Exile the top card of your library. You may play that card this turn.",
    "I \u{2014} Exile the top card of your library. During any turn you put a charge counter on this Saga, you may play that card.",
    "I \u{2014} Exile the top card of your library. During any turn you put a lore counter on this Saga, you may cast that card.",
], &[("Forever", "UntilEndOfTurn"), (r#""by":"You""#, r#""by":"Opponents""#), (r#""right":0"#, r#""right":1"#)])]
#[case::crewed_by_two(PAIR, "Whenever ~ becomes crewed for the first time each turn, if it was crewed by exactly two creatures, draw a card.", &[
    "Whenever ~ becomes crewed for the first time each turn, if it was crewed by exactly three creatures, draw a card.",
    "Whenever ~ becomes crewed for the first time each turn, draw a card.",
], &[(r#""right":2"#, r#""right":3"#), (r#""op":"Eq""#, r#""op":"Ge""#)])]
#[case::coins(COINS, "Flip X coins. For each flip you win, create a Treasure token.", &[
    "Flip a coin. For each flip you win, create a Treasure token.",
    "Flip two coins. For each flip you win, create a Treasure token.",
    "Flip X coins. For each flip you lose, create a Treasure token.",
    "Flip X coins. For each flip you win, create two Treasure tokens.",
    "Flip X coins. Create a Treasure token.",
], &[(r#""count":"X""#, r#""count":2"#), (r#""count":{"Bound":"won"}"#, r#""count":2"#)])]
#[case::next_turn(RELAY, "Exile the top card of your library. During your next turn, you may play that card.", &[
    "Exile the top card of your library. Until your next turn, you may play that card.",
    "Exile the top card of your library. Until the end of your next turn, you may play that card.",
    "Exile the top card of your library. You may play that card this turn.",
], &[("TheirNextTurn", "UntilEndOfYourNextTurn"), ("TheirNextTurn", "UntilEndOfTurn")])]
#[case::copy(COPY, "Create a token that's a copy of target creature you control, except it enters with an additional +1/+1 counter on it.", &[
    "Create a token that's a copy of target creature you control.",
    "Create a token that's a copy of target creature you control, except it enters with an additional -1/-1 counter on it.",
    "Create a token that's a copy of target creature you control, except it enters with two additional +1/+1 counters on it.",
], &[(r#""count":1"#, r#""count":2"#), ("+1/+1", "Shield")])]
#[case::ever_exiled(URN, "At the beginning of the end step, if three or more cards have been exiled with ~, draw a card.", &[
    "At the beginning of the end step, if two or more cards have been exiled with ~, draw a card.",
    "At the beginning of the end step, if three or more cards have been exiled, draw a card.",
], &[(r#""right":3"#, r#""right":4"#), (r#""op":"Ge""#, r#""op":"Eq""#)])]
#[case::crewed(CREW, "Whenever ~ attacks, if an Assassin crewed it this turn, draw a card.", &[
    "Whenever ~ attacks, if a Pirate crewed it this turn, draw a card.",
    "Whenever ~ attacks, if an Assassin crewed it, draw a card.",
], &[("Assassin", "Pirate"), (r#""right":1"#, r#""right":2"#), (r#""event":"Crewed""#, r#""event":"Attacked""#)])]
fn a_part_is_written_toward_its_clause(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] other_clauses: &[&str],
    #[case] other_data: &[(&str, &str)],
) {
    let read = |data: &str| -> Ability {
        serde_json::from_str(data).unwrap_or_else(|error| panic!("{error}: {data}"))
    };
    assert!(clx_says(&read(data), clause), "{clause}");
    for other in other_clauses {
        assert!(!clx_says(&read(data), other), "{other}");
    }
    for (from, to) in other_data {
        let other = data.replacen(from, to, 1);
        assert_ne!(other, data, "{from}");
        // Data no rules file could hold is refused before a writer sees it.
        if let Ok(other) = serde_json::from_str::<Ability>(&other) {
            assert!(!clx_says(&other, clause), "{to}");
        }
    }
}
