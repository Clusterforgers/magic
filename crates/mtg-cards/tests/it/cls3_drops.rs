//! Goal: a writer that only leaves words out (", you create " -> ", create ") writes for the rules those words go without
//! saying for and for no near miss: each such pair of literals below `render/oracle_only` has a row with a rule it stands
//! for, the printed sentence, and the rule changed so that the words matter, which the sentence no longer says. A scan of
//! the sources finds the pairs, so a new one needs its row.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use mtg_cards::ability::Ability;
use mtg_cards::card::Card;
use mtg_cards::compile::{same_written_text, written_variants};
use rstest::rstest;

use crate::common;

/// A pair of literals of a writer with the case that keeps it honest.
struct Row {
    /// The file below `render/oracle_only`.
    writer: &'static str,
    /// The words of the renderers.
    said: &'static str,
    /// The words of the card, some of `said` left out.
    printed: &'static str,
    /// The file name of the corpus card or draft with the rule, or the rule itself.
    rule: &'static str,
    /// The printed sentence, of the first rule of the card that writes it.
    sentence: &'static str,
    /// The near miss: what of the rule becomes what.
    near: (&'static str, &'static str),
}

const ROWS: &[Row] = &[
    Row {
        writer: "any_token_maker.rs",
        said: " under your control",
        printed: "",
        rule: "primal_vigor",
        sentence: "If one or more tokens would be created, twice that many of those tokens are created instead.",
        near: (r#""EachPlayer""#, r#""You""#),
    },
    Row {
        writer: "c4_af/discard_kinds.rs",
        said: ", you create ",
        printed: ", create ",
        rule: "surly_badgersaur",
        sentence: "Whenever you discard a land card, create a Treasure token.",
        near: (
            r#"{"CreateToken":{"#,
            r#"{"CreateToken":{"who":"Opponents","#,
        ),
    },
    Row {
        writer: "c4_af/permanent_cards.rs",
        said: ", where X is its power",
        printed: "",
        rule: "carmen_cruel_skymarcher",
        sentence: "Whenever ~ attacks, return up to one target permanent card with mana value less than or equal to ~'s power from your graveyard to the battlefield.",
        near: (r#""stat":"Power""#, r#""stat":"Toughness""#),
    },
    Row {
        writer: "c4_af/phrases.rs",
        said: ", all creatures can't block",
        printed: ", creatures can't block",
        rule: "aragorn_king_of_gondor",
        sentence: "Whenever ~ attacks, up to one target creature can't block this turn. If you're the monarch, creatures can't block this turn.",
        near: (
            r#"{"Each":[{"Type":"Creature"}]}"#,
            r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}"#,
        ),
    },
    Row {
        writer: "c4_mr/graveyard_return.rs",
        said: ", if this card is in your graveyard, ",
        printed: ", ",
        rule: r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"from":"Graveyard","effects":[{"Move":{"what":"This","to":"Hand"}}]}}"#,
        sentence: "At the beginning of your upkeep, return this card from your graveyard to your hand.",
        near: (r#""from":"Graveyard","#, ""),
    },
    Row {
        writer: "c4_mr/swaps.rs",
        said: "All creatures can't be blocked this turn",
        printed: "Creatures can't be blocked this turn",
        rule: "venser_the_sojourner",
        sentence: "−1: Creatures can't be blocked this turn.",
        near: (
            r#"{"Each":[{"Type":"Creature"}]}"#,
            r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#,
        ),
    },
    Row {
        writer: "c4_swaps_sz.rs",
        said: "during your turn and only during any upkeep step",
        printed: "during your upkeep",
        rule: "scourglass",
        sentence: "{T}, Sacrifice this artifact: Destroy all permanents except for artifacts and lands. Activate only during your upkeep.",
        near: (
            r#"{"All":[{"Step":"Upkeep"},"YourTurn"]}"#,
            r#"{"Step":"Upkeep"}"#,
        ),
    },
    Row {
        writer: "c4_sz.rs",
        said: "Threshold — ",
        printed: "",
        rule: "stitch_together",
        sentence: "Return target creature card from your graveyard to your hand.\nReturn that card from your graveyard to the battlefield instead if there are seven or more cards in your graveyard.",
        near: (r#""right":7"#, r#""right":5"#),
    },
    Row {
        writer: "c5_af/c5_af_swaps.rs",
        said: " if it's a tapped permanent",
        printed: " if it's tapped",
        rule: "deathbringer_liege",
        sentence: "Whenever you cast a black spell, you may destroy target creature if it's tapped.",
        near: (r#"["Tapped"]"#, r#"["Tapped",{"Type":"Artifact"}]"#),
    },
    Row {
        writer: "c5_mr_writers/c5_mr_sizes.rs",
        said: ", you create ",
        printed: ", create ",
        rule: "rolling_hamsphere",
        sentence: "Whenever ~ attacks, create three 1/1 red Hamster creature tokens, then it deals X damage to any target, where X is the number of Hamsters you control.",
        near: (
            r#"{"CreateToken":{"#,
            r#"{"CreateToken":{"who":"Opponents","#,
        ),
    },
    Row {
        writer: "c5_mr_writers/c5_mr_swaps.rs",
        said: "All creatures can't block this turn",
        printed: "Creatures can't block this turn",
        rule: "order_chaos",
        sentence: "Creatures can't block this turn.",
        near: (
            r#"{"Each":[{"Type":"Creature"}]}"#,
            r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}"#,
        ),
    },
    Row {
        writer: "c5_mr_writers/c5_mr_swaps.rs",
        said: "power less than ~'s power ",
        printed: "power less than ~'s ",
        rule: "mirko_obsessive_theorist",
        sentence: "At the beginning of your end step, you may return target creature card with power less than ~'s from your graveyard to the battlefield with a finality counter on it.",
        near: (
            r#""of":"This","stat":"Power""#,
            r#""of":"This","stat":"Toughness""#,
        ),
    },
    Row {
        writer: "c6_af/c6_af_twins.rs",
        said: " to the battlefield, where X is the amount of life you gained this turn.",
        printed: " to the battlefield.",
        rule: "betor_ancestors_voice",
        sentence: "At the beginning of your end step, put a number of +1/+1 counters on up to one other target creature you control equal to the amount of life you gained this turn. Return up to one target creature card with mana value less than or equal to the amount of life you lost this turn from your graveyard to the battlefield.",
        near: (r#""LifeLost""#, r#""LifeGainedTotal""#),
    },
    Row {
        writer: "c6_af/c6_af_twins.rs",
        said: ", until end of turn, each ",
        printed: ", each ",
        rule: "cyberdrive_awakener",
        sentence: "When ~ enters, each noncreature artifact you control becomes a 4/4 artifact creature until end of turn.",
        near: (r#""UntilEndOfTurn""#, r#""Forever""#),
    },
    Row {
        writer: "choose_first.rs",
        said: " with one or more creatures",
        printed: "",
        rule: "lulu_stern_guardian",
        sentence: "Whenever an opponent attacks you, choose target creature attacking you. Put a stun counter on that creature.",
        near: (r#"{"AttackingPlayer":"You"}"#, r#""Attacking""#),
    },
    Row {
        writer: "clread8_idioms.rs",
        said: "you create ",
        printed: "create ",
        rule: "guild_artisan",
        sentence: r#"Commander creatures you own have "Whenever ~ attacks a player, if no opponent has more life than that player, create two Treasure tokens.""#,
        near: (
            r#"{"CreateToken":{"#,
            r#"{"CreateToken":{"who":"Opponents","#,
        ),
    },
    Row {
        writer: "f26_wordings.rs",
        said: " other ",
        printed: " ",
        rule: r#"{"FreeCast":{"cost":[{"ExileFromHand":{"filter":[{"Color":"Blue"},"Other"],"count":2}}]}}"#,
        sentence: "You may exile two blue cards from your hand rather than pay ~'s mana cost.",
        near: (r#"{"Color":"Blue"},"#, ""),
    },
    Row {
        writer: "f29_wordings.rs",
        said: "That player also ",
        printed: "That player ",
        rule: "carnival_carnage",
        sentence: "~ deals 3 damage to target opponent. That player discards two cards.",
        near: (r#"{"Discard":{"who":{"Target":0},"#, r#"{"Discard":{"#),
    },
    Row {
        writer: "pe1_exiles.rs",
        said: " in any order",
        printed: "",
        rule: "vivien_champion_of_the_wilds",
        sentence: "−2: Look at the top three cards of your library. Exile one face down and put the rest on the bottom of your library. You may cast it if it's a creature spell.",
        near: (r#""Chosen""#, r#""Random""#),
    },
    Row {
        writer: "r304c_wordings.rs",
        said: " put one of them into ",
        printed: " put one into ",
        rule: "underrealm_lich",
        sentence: "If you would draw a card, instead look at the top three cards of your library, then put one into your hand and the rest into your graveyard.",
        near: (r#"{"LookAtTop":{"count":3"#, r#"{"LookAtTop":{"count":4"#),
    },
    Row {
        writer: "rk3_idioms.rs",
        said: " put a number of ",
        printed: " put ",
        rule: "the_roaring_toeclaws",
        sentence: "Whenever ~ or another creature you control with mana value five or greater becomes untapped, put +1/+1 counters on it equal to its power.",
        near: (r#""of":"Triggering""#, r#""of":"This""#),
    },
    Row {
        writer: "rk3_idioms.rs",
        said: "target ",
        printed: "",
        rule: "mount_doom",
        sentence: "{5}{B}{R}, {T}, Sacrifice ~ and a legendary artifact: Choose up to two creatures, then destroy the rest. Activate only as a sorcery.",
        near: (
            r#""effects":[{"Choose":{"from":{"Each":[{"Type":"Creature"}]},"count":{"min":0,"max":2},"as":"card"}},{"Destroy":{"what":{"Each":[{"Type":"Creature"},{"Not":{"Is":{"Bound":"card"}}}]}}}]"#,
            r#""targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":2}}],"effects":[{"Destroy":{"what":{"Target":0}}}]"#,
        ),
    },
    Row {
        writer: "rk4_all_creatures.rs",
        said: "All creatures can't ",
        printed: "Creatures can't ",
        rule: "bedlam",
        sentence: "Creatures can't block.",
        near: (
            r#"{"Each":[{"Type":"Creature"}]}"#,
            r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}"#,
        ),
    },
    Row {
        writer: "rk4_all_creatures.rs",
        said: "all creatures can't ",
        printed: "creatures can't ",
        rule: "demoralize",
        sentence: "All creatures gain menace until end of turn. If there are seven or more cards in your graveyard, creatures can't block this turn.",
        near: (
            r#"{"Continuous":{"affected":{"Each":[{"Type":"Creature"}]},"mods":["CantBlock"]"#,
            r#"{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]},"mods":["CantBlock"]"#,
        ),
    },
    Row {
        writer: "sacrifices.rs",
        said: ". You sacrifice ",
        printed: ". Sacrifice ",
        rule: "victimize",
        sentence: "Choose two target creature cards in your graveyard. Sacrifice a creature. If you do, return the chosen cards to the battlefield tapped.",
        near: (r#"{"Sacrifice":{"#, r#"{"Sacrifice":{"who":"Opponents","#),
    },
    Row {
        writer: "sacrifices.rs",
        said: ". Then you sacrifice ",
        printed: ". Then sacrifice ",
        rule: r#"{"Spell":{"effects":[{"Draw":{"count":2}},{"Sacrifice":{"filter":[{"Type":"Creature"}]}}]}}"#,
        sentence: "Draw two cards. Then sacrifice a creature.",
        near: (r#"{"Sacrifice":{"#, r#"{"Sacrifice":{"who":"Opponents","#),
    },
    Row {
        writer: "sacrifices.rs",
        said: ", you sacrifice ",
        printed: ", sacrifice ",
        rule: "abhorrent_overlord",
        sentence: "At the beginning of your upkeep, sacrifice a creature.",
        near: (r#"{"Sacrifice":{"#, r#"{"Sacrifice":{"who":"EachPlayer","#),
    },
    Row {
        writer: "w4f_tokens.rs",
        said: " a 0/0 ",
        printed: " a ",
        rule: "doomed_artisan",
        sentence: r#"At the beginning of your end step, create a colorless Sculpture artifact creature token with "This token's power and toughness are each equal to the number of Sculptures you control.""#,
        near: (r#""power":0,"toughness":0"#, r#""power":0,"toughness":1"#),
    },
    Row {
        writer: "w4g_texts.rs",
        said: " and ",
        printed: ", ",
        rule: "wake_the_dragon",
        sentence: r#"Create a 6/6 black and red Dragon creature token with flying, menace, and "Whenever ~ deals combat damage to a player, gain control of target artifact that player controls.""#,
        near: (r#"{"Keyword":"Menace"}"#, r#"{"Keyword":"Trample"}"#),
    },
];

/// The pairs that are no rewording: the writer, the two literals and what they are.
const NOT_A_WRITER: &[(&str, &str, &str, &str)] = &[
    (
        "clread9_idioms.rs",
        "You",
        "",
        "the player the Ring tempts, and no condition on the choice of the bearer",
    ),
    (
        "w4f_sentences.rs",
        "Exile ~ and you put ",
        "Exile ~ and put ",
        "two openings the writer looks for",
    ),
];

/// The rules of the corpus card or draft of that file name, or the rule itself.
fn rules_of(rule: &str) -> Vec<Ability> {
    if rule.starts_with('{') {
        return vec![serde_json::from_str(rule).unwrap()];
    }
    let file = format!("{rule}.json");
    let drafts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cli/drafts");
    let text = std::fs::read_to_string(common::cards_dir().join(&file))
        .or_else(|_| std::fs::read_to_string(drafts.join(&file)))
        .unwrap_or_else(|e| panic!("{file}: {e}"));
    let card: Card = serde_json::from_str(&text).unwrap();
    card.faces
        .into_iter()
        .flat_map(|face| face.abilities)
        .collect()
}

/// Whether the rule is written as the sentence.
fn writes(rule: &Ability, sentence: &str) -> bool {
    written_variants(rule)
        .iter()
        .any(|text| same_written_text(text, sentence))
}

#[test]
fn a_dropped_word_is_said_by_no_near_miss() {
    let problems: Vec<String> = common::par_map(ROWS, |row| {
        let name = format!("{}, {:?} -> {:?}", row.writer, row.said, row.printed);
        let Some(rule) = (rules_of(row.rule).into_iter()).find(|rule| writes(rule, row.sentence))
        else {
            return Some(format!(
                "{name}: no rule of {} writes {:?}",
                row.rule, row.sentence
            ));
        };
        let right = serde_json::to_string(&rule).unwrap();
        let near = right.replacen(row.near.0, row.near.1, 1);
        if near == right {
            return Some(format!("{name}: the near miss changes nothing of {right}"));
        }
        let near: Ability = match serde_json::from_str(&near) {
            Ok(near) => near,
            Err(e) => return Some(format!("{name}: the near miss is no rule ({e}): {near}")),
        };
        if written_variants(&near).is_empty() {
            return Some(format!("{name}: no writer has words for the near miss"));
        }
        writes(&near, row.sentence)
            .then(|| format!("{name}: the near miss writes {:?} too", row.sentence))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// A step of a choice is said with "if you do" or an "and": the sentence without those words is of the step done either way.
#[rstest]
#[case::ophidian(
    "ophidian",
    "Whenever ~ attacks and isn't blocked, you may draw a card. If you do, ~ assigns no combat damage this turn."
)]
#[case::floral_spuzzem(
    "floral_spuzzem",
    "Whenever ~ attacks and isn't blocked, you may destroy target artifact defending player controls. If you do, ~ assigns no combat damage this turn."
)]
#[case::farrels_zealot(
    "farrels_zealot",
    "Whenever ~ attacks and isn't blocked, you may have it deal 3 damage to target creature. If you do, ~ assigns no combat damage this turn."
)]
#[case::goblin_vandal(
    "goblin_vandal",
    "Whenever ~ attacks and isn't blocked, you may pay {R}. If you do, destroy target artifact defending player controls and ~ assigns no combat damage this turn."
)]
#[case::a_grant(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"May":{"effects":[{"Tap":{"what":{"Target":0}}},{"Continuous":{"affected":"This","mods":[{"AddKeyword":"Flying"}],"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "When ~ enters, you may tap target creature. If you do, ~ gains flying until end of turn."
)]
fn a_step_of_a_choice_is_said_as_one(#[case] rule: &'static str, #[case] sentence: &'static str) {
    let rule = (rules_of(rule).into_iter())
        .find(|rule| writes(rule, sentence))
        .unwrap_or_else(|| panic!("{sentence}"));
    let without = sentence.replacen("If you do, ", "", 1);
    for said in [without.clone(), without.replacen(". ~", ". Then ~", 1)] {
        assert!(!writes(&rule, &said), "{said}");
    }
}

/// The step beside the choice keeps the sentence the step in it lost.
#[test]
fn a_step_beside_a_choice_has_a_sentence_of_its_own() {
    let rule = |effects: &str| -> Ability {
        serde_json::from_str(&format!(
            r#"{{"Triggered":{{"when":{{"Unblocked":{{"what":["This"]}}}},"effects":[{effects}]}}}}"#
        ))
        .unwrap()
    };
    let quiet = r#"{"Rule":{"rule":{"Combat":{"who":"This","quirk":"AssignsNoCombatDamage"}},"duration":"UntilEndOfTurn"}}"#;
    let beside = rule(&format!(
        r#"{{"May":{{"effects":[{{"Draw":{{}}}}]}}}},{quiet}"#
    ));
    let within = rule(&format!(
        r#"{{"May":{{"effects":[{{"Draw":{{}}}},{quiet}]}}}}"#
    ));
    let apart = "Whenever ~ attacks and isn't blocked, you may draw a card. ~ assigns no combat damage this turn.";
    let joined = "Whenever ~ attacks and isn't blocked, you may draw a card and ~ assigns no combat damage this turn.";
    assert_eq!(
        [&beside, &within].map(|rule| writes(rule, apart)),
        [true, false]
    );
    assert_eq!(
        [&beside, &within].map(|rule| writes(rule, joined)),
        [false, true]
    );
}

/// A string literal or what stands between two of them.
#[derive(Debug, PartialEq)]
enum Token {
    /// A literal with its escapes read.
    Text(String),
    /// A raw literal that holds quotes: a piece of a rule, not of a wording.
    Rule,
    /// `,` or `=>`.
    Then,
    /// Anything else but a comment, a space and the `&` before a literal.
    Code,
}

/// The tokens of a Rust source, read as far as its literals need: comments, plain and raw strings and characters.
fn tokens(source: &str) -> Vec<Token> {
    let mut rest = source;
    let mut found = Vec::new();
    let mut in_name = false;
    while let Some(first) = rest.chars().next() {
        let named = std::mem::replace(&mut in_name, first.is_alphanumeric() || first == '_');
        if rest.starts_with("//") {
            rest = rest.find('\n').map_or("", |end| &rest[end..]);
        } else if let Some(open) = raw_opening(rest).filter(|_| !named) {
            let close = format!("\"{}", "#".repeat(open - 2));
            let body = &rest[open..];
            let end = body.find(&close).expect("a raw literal that ends");
            found.push(if body[..end].contains('"') {
                Token::Rule
            } else {
                Token::Text(body[..end].to_owned())
            });
            rest = &body[end + close.len()..];
            in_name = false;
        } else if let Some(body) = rest.strip_prefix('"') {
            let (text, after) = literal(body);
            found.push(Token::Text(text));
            rest = after;
        } else if let Some(after) = character(rest) {
            found.push(Token::Code);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("=>").or_else(|| rest.strip_prefix(',')) {
            found.push(Token::Then);
            rest = after;
        } else {
            if !first.is_whitespace() && first != '&' {
                found.push(Token::Code);
            }
            rest = &rest[first.len_utf8()..];
        }
    }
    found
}

/// The length of `r"`, `r#"`, ... at the start of `rest`.
fn raw_opening(rest: &str) -> Option<usize> {
    let marks = rest.strip_prefix('r')?;
    let hashes = marks.len() - marks.trim_start_matches('#').len();
    marks[hashes..].starts_with('"').then_some(hashes + 2)
}

/// The text of the literal whose opening quote stood before `body`, and what follows its closing quote.
fn literal(body: &str) -> (String, &str) {
    let mut text = String::new();
    let mut letters = body.char_indices();
    while let Some((at, letter)) = letters.next() {
        match letter {
            '"' => return (text, &body[at + 1..]),
            '\\' => match letters.next().expect("an escaped letter").1 {
                'n' => text.push('\n'),
                't' => text.push('\t'),
                'u' => {
                    let code: String = letters
                        .by_ref()
                        .map(|(_, letter)| letter)
                        .skip_while(|letter| *letter == '{')
                        .take_while(|letter| *letter != '}')
                        .collect();
                    let code = u32::from_str_radix(&code, 16).expect("a code in hexadecimal");
                    text.push(char::from_u32(code).expect("a letter"));
                }
                '\n' => {
                    // The line goes on at its first word.
                    let next = letters.clone().find(|(_, letter)| !letter.is_whitespace());
                    while letters.clone().next() != next {
                        letters.next();
                    }
                }
                other => text.push(other),
            },
            _ => text.push(letter),
        }
    }
    panic!("a literal without an end: {body:.40}");
}

/// What follows the character literal (`'"'`, `'\n'`, not the lifetime `'a`) at the start of `rest`.
fn character(rest: &str) -> Option<&str> {
    let body = rest.strip_prefix('\'')?;
    let first = body.chars().next()?;
    if first == '\\' {
        let after = &body[2..];
        return after.find('\'').map(|end| &after[end + 1..]);
    }
    body[first.len_utf8()..].strip_prefix('\'')
}

/// The words of a wording in lower case; a dash, a comma and a period are none.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|letter: char| !(letter.is_alphanumeric() || "~'{}+-/".contains(letter)))
        .filter(|word| !word.is_empty() && *word != "{}")
        .map(str::to_owned)
        .collect()
}

/// The words `said` has and `printed` does not, when `printed` is `said` with words left out and nothing else; a blank to
/// fill (`"{}"`) is no word.
fn dropped(said: &str, printed: &str) -> Option<Vec<String>> {
    let kept = words(printed);
    let mut kept = kept.iter().peekable();
    let mut gone = words(said);
    gone.retain(|word| kept.next_if(|next| *next == word).is_none());
    (kept.peek().is_none() && !gone.is_empty()).then_some(gone)
}

/// Every pair of literals side by side (`"a", "b"` or `"a" => "b"`) of which the second only leaves words out.
fn pairs(source: &str) -> Vec<(String, String)> {
    let code = source.split("#[cfg(test)]").next().unwrap_or_default();
    tokens(code)
        .windows(3)
        .filter_map(|three| match three {
            [Token::Text(said), Token::Then, Token::Text(printed)] => {
                dropped(said, printed).map(|_| (said.clone(), printed.clone()))
            }
            _ => None,
        })
        .collect()
}

/// The pairs of every writer with its path below `render/oracle_only`.
fn written_pairs() -> BTreeSet<(String, String, String)> {
    fn below(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                below(&path, found);
            } else if path.extension().is_some_and(|kind| kind == "rs") {
                found.push(path);
            }
        }
    }
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/compile/read/render/oracle_only");
    let mut files = Vec::new();
    below(&base, &mut files);
    assert!(files.len() > 300, "only {} writers", files.len());
    files
        .iter()
        .flat_map(|path| {
            let writer = path.strip_prefix(&base).unwrap().display().to_string();
            pairs(&std::fs::read_to_string(path).unwrap())
                .into_iter()
                .map(move |(said, printed)| (writer.clone(), said, printed))
        })
        .collect()
}

/// Every pair that leaves words out has a row with a near miss, or a reason why it is no writer; and every row and every
/// reason names a pair that is there. Steps parted by a period instead of "then" or "and" are the same steps in the same
/// order, which no rule says otherwise.
#[test]
fn every_writer_that_drops_words_has_a_near_miss() {
    let there = written_pairs();
    let listed: BTreeSet<(String, String, String)> = ROWS
        .iter()
        .map(|row| (row.writer, row.said, row.printed))
        .chain(
            NOT_A_WRITER
                .iter()
                .map(|(writer, said, printed, _)| (*writer, *said, *printed)),
        )
        .map(|(writer, said, printed)| (writer.to_owned(), said.to_owned(), printed.to_owned()))
        .collect();
    let joints = |said: &str, printed: &str| {
        dropped(said, printed)
            .is_some_and(|gone| gone.iter().all(|word| word == "then" || word == "and"))
    };
    let mut problems: Vec<String> = there
        .difference(&listed)
        .filter(|(_, said, printed)| !joints(said, printed))
        .map(|(writer, said, printed)| {
            format!("{writer}: {said:?} -> {printed:?} drops words and has no row in ROWS")
        })
        .collect();
    problems.extend(listed.difference(&there).map(|(writer, said, printed)| {
        format!("{writer}: {said:?} -> {printed:?} is listed and no longer there")
    }));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[rstest]
#[case::a_row(r#"(", you create ", ", create ")"#, &[(", you create ", ", create ")])]
#[case::an_arm(r#"" other " => " ","#, &[(" other ", " ")])]
#[case::over_lines("\"All \\\n        creatures\",\n // a \"note\"\n  \"creatures\"", &[("All creatures", "creatures")])]
#[case::each_neighbour(r#"["a b c", "a b", "a"]"#, &[("a b c", "a b"), ("a b", "a")])]
#[case::a_capital(r#"("You sacrifice ", "Sacrifice ")"#, &[("You sacrifice ", "Sacrifice ")])]
#[case::a_reference(r#"swap("you draw", &"draw")"#, &[("you draw", "draw")])]
#[case::after_a_quote_mark(r#"('"', "a b", "a")"#, &[("a b", "a")])]
#[case::a_dash(r#"("Threshold \u{2014} ", "")"#, &[("Threshold — ", "")])]
#[case::other_words(r#"("you draw", "they draw")"#, &[])]
#[case::other_order(r#"("a b c", "b a")"#, &[])]
#[case::the_same_words(r#"("a, b", "a b")"#, &[])]
#[case::apart(r#"f("a b") + g("a")"#, &[])]
#[case::a_piece_of_a_rule("(r#\"\"from\":\"Command\",\"#, \"\")", &[])]
#[case::a_test("#[cfg(test)] (\"a b\", \"a\")", &[])]
fn the_scan_finds_the_pairs_that_drop_words(#[case] source: &str, #[case] found: &[(&str, &str)]) {
    let owned: Vec<(String, String)> = (found.iter())
        .map(|(said, printed)| ((*said).to_owned(), (*printed).to_owned()))
        .collect();
    assert_eq!(pairs(source), owned);
}
