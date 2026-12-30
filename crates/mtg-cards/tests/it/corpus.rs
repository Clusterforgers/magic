//! Goal: every file of the design corpus loads, matches the imported Scryfall data, is in canonical form, reads back to the same value, plays the part its status says, and together they cover the vocabulary.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;

use mtg_cards::ability::Ability;
use mtg_cards::card::{Card, ImplStatus, TokenFile};
use mtg_cards::keyword::Keyword;
use mtg_cards::load::{Library, canonical, parse_json, slug};
use mtg_cards::refs::Pred;
use mtg_cards::support::{Caps, Support, support};
use mtg_cards::validate::used_primitives;
use rstest::rstest;

use common::{ADDING, Corpus, UPDATE, cards_dir, printed, update_repo_once};

fn library() -> Library {
    Corpus::repo().library()
}

/// Every file is in canonical form. With `MTG_UPDATE_CARDS=1` the run first rewrites them, with the fingerprints of
/// the imported text.
#[test]
fn files_are_canonical_and_carry_current_fingerprints() {
    update_repo_once();
    let stale = Corpus::repo().non_canonical();
    assert!(
        stale.is_empty(),
        "not in canonical form: {stale:?}; run `{UPDATE}` ({ADDING})"
    );
}

#[test]
fn the_corpus_loads_every_card_file_and_every_token_file() {
    let corpus = Corpus::repo();
    let library = library();
    assert_eq!(library.cards().count(), corpus.card_files().len());
    let stem = |path: &std::path::PathBuf| path.file_stem().unwrap().to_string_lossy().into_owned();
    let on_disk: Vec<String> = corpus.token_files().iter().map(stem).collect();
    let loaded: Vec<String> = library.tokens().map(|t| t.id.clone()).collect();
    assert_eq!(loaded, on_disk);
    for predefined in ["clue", "food", "gold", "treasure"] {
        assert!(loaded.iter().any(|id| id == predefined), "{predefined}");
    }
}

#[test]
fn every_card_file_has_exactly_one_fixture_record_and_the_reverse() {
    let problems = Corpus::repo().pairing_problems();
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn the_fixture_directory_has_one_file_per_card_named_by_slug_and_no_oracle_id_twice() {
    let corpus = Corpus::repo();
    let files: Vec<String> = corpus
        .fixture_files()
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert!(
        !files.is_empty(),
        "no fixture files in {:?}",
        corpus.fixture
    );
    let mut sorted = files.clone();
    sorted.sort();
    assert_eq!(files, sorted, "the files load in file-name order");

    let records = corpus.records_with_files();
    assert_eq!(records.len(), files.len(), "one record in each file");
    assert_eq!(corpus.fixture_values().len(), files.len());
    for (file, record) in &records {
        assert_eq!(*file, format!("{}.json", slug(&record.name)), "{ADDING}");
    }
    let ids: BTreeSet<_> = records
        .iter()
        .map(|(_, record)| record.oracle_id.to_string())
        .collect();
    assert_eq!(
        ids.len(),
        records.len(),
        "an oracle id in two files ({ADDING})"
    );
    let problems = corpus.fixture_problems();
    assert!(problems.is_empty(), "{problems:#?}");

    // A card's fixture file has the name of its rules file.
    let cards: Vec<String> = corpus
        .card_files()
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(files, cards, "{ADDING}");
}

#[test]
fn the_fixture_records_have_distinct_names_and_the_corpus_has_as_many_cards_as_records() {
    let corpus = Corpus::repo();
    let records = corpus.records();
    let names: BTreeSet<&str> = records.iter().map(|record| record.name.as_str()).collect();
    assert_eq!(names.len(), records.len(), "a name twice ({ADDING})");
    assert_eq!(records.len(), library().cards().count(), "{ADDING}");
}

#[test]
fn the_fingerprints_of_every_card_are_current() {
    let problems = Corpus::repo().fingerprint_problems();
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
/// A rule names a corpus card or a draft.
fn the_corpus_matches_the_imported_cards() {
    let errors = library().check_printed_naming(&printed(), &common::draft_names());
    assert!(
        errors.is_empty(),
        "{}\n(a drifted fingerprint: run `{UPDATE}`; see {ADDING})",
        errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn every_card_and_token_reads_back_as_the_same_value() {
    let library = library();
    for card in library.cards() {
        let json = serde_json::to_string(card).unwrap();
        assert_eq!(
            &serde_json::from_str::<Card>(&json).unwrap(),
            card,
            "{}",
            card.name
        );
        let text = canonical(card);
        assert_eq!(
            &parse_json::<Card>("x", &text).unwrap(),
            card,
            "{}",
            card.name
        );
    }
    for token in library.tokens() {
        let json = serde_json::to_string(token).unwrap();
        assert_eq!(&serde_json::from_str::<TokenFile>(&json).unwrap(), token);
    }
}

const REQUESTED: [&str; 31] = [
    "Lightning Bolt",
    "Counterspell",
    "Giant Growth",
    "Llanowar Elves",
    "Serra Angel",
    "Doom Blade",
    "Swords to Plowshares",
    "Wrath of God",
    "Rampant Growth",
    "Cultivate",
    "Brainstorm",
    "Opt",
    "Mulldrifter",
    "Rhystic Study",
    "Hero of Bladehold",
    "Anointed Procession",
    "Fireball",
    "Izzet Charm",
    "Eternal Witness",
    "Pacifism",
    "Bonesplitter",
    "Flooded Strand",
    "Dockside Extortionist",
    "Tireless Tracker",
    "Burst Lightning",
    "Faithless Looting",
    "Bloodbraid Elf",
    "Jace, the Mind Sculptor",
    "Delver of Secrets // Insectile Aberration",
    "Fire // Ice",
    "Sol Ring",
];

#[test]
fn the_requested_cards_are_all_there() {
    let library = library();
    for name in REQUESTED {
        assert!(library.card_by_name(name).is_some(), "{name} is missing");
    }
    for name in [
        "Archon of Cruelty",
        "Bonecrusher Giant // Stomp",
        "Felidar Sovereign",
    ] {
        assert!(library.card_by_name(name).is_some(), "{name} is missing");
    }
}

#[rstest]
#[case::everything_runs(Caps::everything())]
fn declared_status_decides_the_support_when_the_engine_runs_everything(#[case] caps: Caps) {
    let library = library();
    for shown in printed() {
        let card = library.card(&shown.oracle_id).unwrap();
        let record = library.support(&shown, &caps);
        let manual: Vec<_> = card
            .faces
            .iter()
            .enumerate()
            .flat_map(|(face, rules)| {
                rules
                    .abilities
                    .iter()
                    .filter_map(move |ability| match ability {
                        Ability::Manual { span, .. } => Some((face, *span)),
                        _ => None,
                    })
            })
            .collect();
        let expected = match card.impl_status {
            ImplStatus::Full => Support::Verified,
            ImplStatus::Partial => Support::Partial,
            other => panic!(
                "{}: a corpus card is declared Full or Partial, not {other:?}",
                shown.name
            ),
        };
        assert_eq!(
            record.support, expected,
            "{}: {:?}",
            shown.name, record.clauses
        );
        let clauses: Vec<_> = record.clauses.iter().map(|c| (c.face, c.span)).collect();
        assert_eq!(
            clauses, manual,
            "{}: the clauses left to the table are the Manual abilities",
            shown.name
        );
        assert_eq!(record.fingerprint.len(), 32);
    }
}

#[test]
fn an_engine_that_runs_nothing_leaves_every_card_with_abilities_to_the_table() {
    let library = library();
    for shown in printed() {
        let record = library.support(&shown, &Caps::none());
        let abilities: usize = library.card(&shown.oracle_id).unwrap().abilities().count();
        let expected = match (shown.name.as_str(), abilities) {
            (_, 0) => Support::Verified,
            _ => Support::Manual,
        };
        assert_eq!(record.support, expected, "{}", shown.name);
    }
}

/// The rules go on playing, unverified, until they are written for the new text; the check of the files names the card.
#[test]
fn a_changed_oracle_text_plays_the_card_unverified_and_reports_it() {
    let library = library();
    let mut bolt = printed()
        .into_iter()
        .find(|p| p.name == "Lightning Bolt")
        .unwrap();
    bolt.faces[0].oracle_text = "Lightning Bolt deals 4 damage to any target.".into();
    let record = library.support(&bolt, &Caps::everything());
    assert_eq!(record.support, Support::Unverified);
    assert_eq!(
        support(
            library.card_by_name("Lightning Bolt"),
            &bolt,
            &Caps::everything()
        )
        .support,
        Support::Stale,
        "the file alone is written for another text"
    );
    let assembled = library.assemble(&bolt, &Caps::everything());
    assert!(assembled.definition.read && assembled.definition.unverified.0);
    assert_eq!(assembled.definition.rules.len(), 1, "the old rules run");
    let drift: Vec<_> = library
        .check_printed(&[bolt])
        .into_iter()
        .filter(|e| e.file.ends_with("lightning_bolt.json"))
        .collect();
    assert_eq!(
        drift.len(),
        1,
        "the drift is reported once, at the fingerprint: {drift:?}"
    );
    assert_eq!(drift[0].path, "faces[0].oracle_fingerprint");
}

#[test]
fn keywords_in_the_data_appear_in_the_oracle_text() {
    let library = library();
    for shown in printed() {
        let card = library.card(&shown.oracle_id).unwrap();
        for (index, face) in card.faces.iter().enumerate() {
            let text = shown.faces[index].oracle_text.to_lowercase();
            for ability in &face.abilities {
                // A landwalk is printed by its land type (`Swampwalk`).
                if let Ability::Keyword(Keyword::Landwalk(_)) = ability {
                    assert!(
                        text.contains("walk"),
                        "{}: the text has no landwalk",
                        card.name
                    );
                } else if let Ability::Keyword(Keyword::Typecycling { find, .. }) = ability {
                    // A typecycling is printed by its type (`Plainscycling`, `Basic landcycling`, `Wizardcycling`).
                    assert!(
                        text.contains("landcycling")
                            || find.0.iter().any(|pred| matches!(pred,
                                Pred::Subtype(kind) if text.contains(&format!("{}cycling", kind.0.to_lowercase())))),
                        "{}: the text has no typecycling",
                        card.name
                    );
                } else if let Ability::Keyword(Keyword::PartnerGroup(group)) = ability {
                    // A partner group is printed as `Partner—Character select`.
                    assert!(
                        text.contains(&format!("partner—{}", group.to_lowercase())),
                        "{}: the text has no partner group",
                        card.name
                    );
                } else if let Ability::Keyword(Keyword::EnchantPlayer { opponent: true }) = ability
                {
                    // An Aura that enchants an opponent is printed as `Enchant opponent`.
                    assert!(
                        text.contains("enchant opponent"),
                        "{}: the text has no enchant opponent",
                        card.name
                    );
                } else if let Ability::Keyword(Keyword::FlashSacrifice) = ability {
                    // The flash permission whose permanent is sacrificed at cleanup is a sentence of the card.
                    assert!(
                        text.contains("as though it had flash"),
                        "{}: the text has no flash permission",
                        card.name
                    );
                } else if let Ability::Keyword(Keyword::EquipTo { .. }) = ability {
                    // An equip with a restriction is printed as `Equip legendary creature`.
                    assert!(
                        text.contains("equip "),
                        "{}: the text has no equip",
                        card.name
                    );
                } else if let Ability::Keyword(keyword) = ability
                    && !matches!(keyword, Keyword::Fuse)
                {
                    assert!(
                        text.contains(&keyword.shown_name().to_lowercase()),
                        "{}: the text has no `{}`",
                        card.name,
                        keyword.shown_name()
                    );
                }
            }
        }
    }
}

#[test]
fn the_corpus_exercises_the_range_of_the_vocabulary() {
    let library = library();
    let mut used = BTreeSet::new();
    for card in library.cards() {
        for (_, ability) in card.abilities() {
            used.extend(used_primitives(ability));
        }
    }
    for token in library.tokens() {
        for ability in &token.token.abilities {
            used.extend(used_primitives(ability));
        }
    }
    let required = [
        "Ability.Spell",
        "Ability.Activated",
        "Ability.Loyalty",
        "Ability.Triggered",
        "Ability.Static",
        "Ability.Replacement",
        "Ability.CostModifier",
        "Ability.Manual",
        "Effect.Modal",
        "Effect.Pay",
        "Effect.May",
        "Effect.If",
        "Effect.DelayedTrigger",
        "Effect.Continuous",
        "Effect.Rule",
        "Effect.CreateToken",
        "Effect.Search",
        "Effect.Choose",
        "Effect.LookAtTop",
        "Effect.Move",
        "Effect.Sacrifice",
        "Effect.WinGame",
        "Trigger.AnyOf",
        "Trigger.ZoneChange",
        "Trigger.Attacks",
        "Trigger.StepBegins",
        "Trigger.SpellCast",
        "Trigger.Sacrificed",
        "Trigger.BecomesTarget",
        "Cost.PayLife",
        "Cost.SacrificeSelf",
        "Mod.ModifyPT",
        "Mod.CantAttack",
        "Mod.AddKeyword",
        "ReplaceWhen.TokenCreation",
        "Keyword.Equip",
        "Keyword.Kicker",
        "Keyword.Multikicker",
        "Condition.Kicked",
        "Amount.Kicks",
        "Keyword.Flashback",
        "Keyword.Evoke",
        "Keyword.Cascade",
        "Keyword.BattleCry",
        "Keyword.Prowess",
        "Keyword.Ward",
        "Keyword.Enchant",
    ];
    let missing: Vec<_> = required
        .iter()
        .filter(|name| !used.contains(**name))
        .collect();
    assert!(missing.is_empty(), "no corpus card uses {missing:?}");
}

/// The Archon of Cruelty example in `docs/cards-dsl.md` is the data of the file, not a copy that can drift.
#[test]
fn the_worked_example_in_the_design_doc_is_the_file() {
    let doc = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/cards-dsl.md"),
    )
    .unwrap();
    let section = doc
        .split("## Worked example: Archon of Cruelty")
        .nth(1)
        .unwrap();
    let block = section
        .split("```json")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let in_doc: serde_json::Value = serde_json::from_str(block).unwrap();
    let in_file: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(cards_dir().join("archon_of_cruelty.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(in_doc, in_file);
}

/// Every `Manual` span of the corpus cuts whole sentences out of its face's text, so a card promoted with clauses
/// left to the table needs no entry here.
#[test]
fn clause_spans_cut_out_the_sentences_they_name() {
    let library = library();
    let mut found = Vec::new();
    for shown in printed() {
        let card = library.card(&shown.oracle_id).unwrap();
        for (index, face) in card.faces.iter().enumerate() {
            let text = &shown.faces[index].oracle_text;
            let mut last_end = 0;
            for ability in &face.abilities {
                let Ability::Manual { span, .. } = ability else {
                    continue;
                };
                let clause = span.slice(text).unwrap();
                assert!(
                    span.is_whole_clause(text),
                    "{}: {clause:?} is not a whole clause of {text:?}",
                    card.name
                );
                assert!(
                    span.start >= last_end,
                    "{}: {clause:?} overlaps the clause before it",
                    card.name
                );
                last_end = span.end;
                found.push((card.name.clone(), clause.to_owned()));
            }
        }
    }
    let expected = [(
        "Cover of Winter",
        "If a creature would deal combat damage to you and/or one or more creatures you control, prevent X of that damage, where X is the number of age counters on this enchantment.",
    )];
    for (name, clause) in expected {
        assert!(
            found.contains(&(name.to_owned(), clause.to_owned())),
            "{name}: {clause:?} is not a clause left to the table"
        );
    }
}

/// The subtypes a face prints beside its card types go with those (CR 205.3b): on a face that is no creature or kindred
/// none is taken for a creature type, and one of an artifact or an enchantment alone is a type of that card type.
#[test]
fn no_subtype_of_another_card_type_is_taken_for_a_creature_type() {
    let mut wrong = BTreeSet::new();
    for card in printed() {
        for line in card
            .faces
            .iter()
            .flat_map(|face| face.type_line.split(" // "))
        {
            let Some((types, subtypes)) = line.split_once(" — ") else {
                continue;
            };
            let is = |kind: &str| types.split(' ').any(|word| word == kind);
            // A planeswalker type is a name, which no list holds.
            if is("Creature") || is("Kindred") || is("Summon") || is("Planeswalker") {
                continue;
            }
            for name in subtypes.split(' ') {
                let subtype = mtg_core::card::Subtype(name.to_owned());
                let alone = |kind: &str| types.split(' ').next_back() == Some(kind) && !is("Land");
                let known = mtg_core::card::LAND_TYPES.contains(&name)
                    || (!alone("Artifact") || is("Enchantment") || subtype.is_artifact_type())
                        && (!alone("Enchantment")
                            || is("Artifact")
                            || subtype.is_enchantment_type());
                if subtype.is_creature_type() || !known {
                    wrong.insert(format!("{name} ({line}, {})", card.name));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Whether a line of rules text is a triggered ability with an intervening "if" (CR 603.4): "At the beginning of your end
/// step, if you gained life this turn, ...". An ability word before it does not count.
fn has_an_intervening_if(line: &str) -> bool {
    let line = line.split_once(" — ").map_or(line, |(_, rest)| rest);
    let sentence = line.split(". ").next().unwrap_or(line);
    ["At ", "When ", "Whenever "]
        .iter()
        .any(|word| sentence.starts_with(word))
        && sentence
            .split_once(", if ")
            .is_some_and(|(_, rest)| rest.contains(','))
}

#[rstest]
#[case::a_step(
    "At the beginning of your end step, if you gained life this turn, draw a card.",
    true
)]
#[case::an_ability_word("Raid — When ~ enters, if you attacked this turn, draw a card.", true)]
#[case::an_if_of_the_effect(
    "When ~ enters, draw a card. If you control a Goblin, draw another, then discard.",
    false
)]
#[case::an_if_after_the_effect("When ~ dies, draw a card if it was tapped.", false)]
#[case::no_trigger("Sacrifice ~: Draw a card, if able, then discard a card.", false)]
fn an_intervening_if_stands_between_the_event_and_the_effect(
    #[case] line: &str,
    #[case] expected: bool,
) {
    assert_eq!(has_an_intervening_if(line), expected);
}

/// A trigger whose text has an intervening "if" does not go on the stack while it is false (CR 603.4): its rules hold it
/// as the `if` of the trigger or in its event, never as an `If` around all of its effects.
#[test]
fn no_intervening_if_is_written_as_the_condition_of_the_effects() {
    use mtg_cards::effect::Effect;
    let library = library();
    let mut wrong = Vec::new();
    for card in printed() {
        let texts = card.faces.iter().flat_map(|face| face.oracle_text.lines());
        let said = texts.filter(|line| has_an_intervening_if(line)).count();
        let Some(rules) = library.cards().find(|rules| rules.name == card.name) else {
            continue;
        };
        let (mut held, mut wrapped) = (0, 0);
        for ability in rules.faces.iter().flat_map(|face| &face.abilities) {
            if let Ability::Triggered {
                intervening_if,
                effects,
                ..
            } = ability
            {
                held += usize::from(intervening_if.is_some());
                wrapped += usize::from(
                    intervening_if.is_none()
                        && matches!(&effects[..], [Effect::If { otherwise, .. }] if otherwise.is_empty()),
                );
            }
        }
        if wrapped > 0 && said > held {
            wrong.push(card.name.clone());
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The three ways a rule says that a target is none of those before it.
const ANOTHER: &str = "\"Another\"";
const APART: &str = "\"Apart\"";
const NOT_THE_FIRST: &str = r#"{"Not":{"Is":{"Target":0}}}"#;

/// The words of a line of rules text that a trigger's or an ability's rules must hold in some form, and what holds them:
/// "Solved —" means the ability works only while the Case is solved (CR 719.3c, 702.169a), and "a second target" is
/// another object than the first, "a third target" than both (CR 115.3).
const WORDS_THAT_BIND: [(&str, &[&str]); 3] = [
    ("Solved — ", &["\"Solved\""]),
    (" a second target ", &[ANOTHER, APART, NOT_THE_FIRST]),
    (" a third target ", &[ANOTHER, APART, NOT_THE_FIRST]),
];

/// The words of `line` its `rules` leave out.
fn unheld_words(line: &str, rules: &str) -> Vec<&'static str> {
    let rules = rules.replace(r#"{"Not":"Solved"}"#, "");
    WORDS_THAT_BIND
        .iter()
        .filter(|(words, holds)| {
            line.contains(words) && !holds.iter().any(|held| rules.contains(held))
        })
        .map(|(words, _)| *words)
        .collect()
}

#[rstest]
#[case::a_solved_case("Solved — Whenever you attack, draw a card.", r#"{"if":"Solved"}"#, 0)]
#[case::an_unsolved_one(
    "Solved — Whenever you attack, draw a card.",
    r#"{"if":{"Not":"Solved"}}"#,
    1
)]
#[case::a_second_target(
    "Move a counter from target creature onto a second target creature.",
    r#"{"targets":[{"what":{"Another":{}}}]}"#,
    0
)]
#[case::the_same_target_twice(
    "Move a counter from target creature onto a second target creature.",
    r#"{"targets":[{},{}]}"#,
    1
)]
fn words_that_bind_are_held_by_the_rules(
    #[case] line: &str,
    #[case] rules: &str,
    #[case] unheld: usize,
) {
    assert_eq!(unheld_words(line, rules).len(), unheld);
}

#[test]
fn no_rules_file_leaves_out_words_that_bind() {
    let library = library();
    let mut wrong = Vec::new();
    for card in printed() {
        let Some(rules) = library.cards().find(|rules| rules.name == card.name) else {
            continue;
        };
        let text = serde_json::to_string(rules).unwrap();
        for line in card.faces.iter().flat_map(|face| face.oracle_text.lines()) {
            for words in unheld_words(line, &text) {
                wrong.push(format!("{}: {words}", card.name));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The groups of permanents `rules` name by "other than this object", outside the abilities and tokens they make. The
/// first target may say so: its word is "support", which leaves out the source of a permanent.
fn others_of_itself(rules: &serde_json::Value, found: &mut Vec<String>) {
    const PERMANENTS: [&str; 5] = [
        "Artifact",
        "Creature",
        "Enchantment",
        "Land",
        "Planeswalker",
    ];
    match rules {
        serde_json::Value::Array(list) => {
            let permanents = list.iter().any(|pred| {
                pred["Type"]
                    .as_str()
                    .is_some_and(|kind| PERMANENTS.contains(&kind))
            });
            if permanents && list.iter().any(|pred| pred == "Other") {
                found.push(rules.to_string());
            }
            for held in list {
                others_of_itself(held, found);
            }
        }
        serde_json::Value::Object(fields) => {
            for (name, held) in fields {
                let targets = held.as_array().filter(|_| name == "targets");
                if let Some(targets) = targets {
                    for target in targets.iter().skip(1) {
                        others_of_itself(target, found);
                    }
                } else if !matches!(name.as_str(), "token" | "GrantAbility" | "emblem") {
                    others_of_itself(held, found);
                }
            }
        }
        _ => {}
    }
}

#[rstest]
#[case::another_target(
    r#"{"targets":[{"what":{"Object":[{"Type":"Creature"}]}},{"what":{"Object":["Other",{"Type":"Creature"}]}}]}"#,
    1
)]
#[case::support(
    r#"{"targets":[{"what":{"Object":["Other",{"Type":"Creature"}]}}]}"#,
    0
)]
#[case::the_rest(r#"{"affected":{"Each":["Other",{"Type":"Creature"}]}}"#, 1)]
#[case::the_other_attackers(r#"{"power":{"Count":[{"Type":"Creature"},"Other"]}}"#, 1)]
#[case::other_spells(r#"{"what":{"Each":["Spell","Other"]}}"#, 0)]
#[case::an_ability_it_gives(
    r#"{"mods":[{"GrantAbility":{"Each":["Other",{"Type":"Creature"}]}}]}"#,
    0
)]
fn what_a_spell_calls_other_is_found(#[case] rules: &str, #[case] times: usize) {
    let mut found = Vec::new();
    others_of_itself(&serde_json::from_str(rules).unwrap(), &mut found);
    assert_eq!(found.len(), times);
}

/// An instant or a sorcery is no permanent, so "other" in its text never means other than the card.
#[test]
fn no_instant_or_sorcery_leaves_itself_out_of_the_permanents_it_names() {
    let library = library();
    let mut wrong = Vec::new();
    for rules in library.cards() {
        for face in &rules.faces {
            for ability in &face.abilities {
                if let Ability::Spell { .. } = ability {
                    let mut found = Vec::new();
                    others_of_itself(&serde_json::to_value(ability).unwrap(), &mut found);
                    wrong.extend(found.iter().map(|group| format!("{}: {group}", rules.name)));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
