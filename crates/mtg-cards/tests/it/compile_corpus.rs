//! Goal: over the design corpus the compiler reads nothing wrongly (every ability it reads is an ability of the hand-written file on the same face), the cards it reproduces whole never shrink in number, and the renderer writes the hand-written abilities as the cards' own text.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use std::collections::BTreeSet;

use serde_json::Value;

use mtg_cards::Caps;
use mtg_cards::ability::Ability;
use mtg_cards::card::{Card, ImplStatus};
use mtg_cards::compile::{
    ClauseKind, Compiled, clx_says, compile, cza_pair_says, either_way_pair_texts, equip_line,
    escalate_cost, escalate_reads, forecast_lines, own_names, r304b_triple_texts, reinforce_line,
    same_written_text, static_pair_texts, written_variants,
};
use mtg_cards::cost::CostItem;
use mtg_cards::keyword::Keyword;
use mtg_cards::load::Library;
use mtg_cards::proposal::{Verdict, check_exact};
use mtg_cards::refs::Pred;
use mtg_cards::support::PrintedCard;
use mtg_cards::trigger::TriggerPattern;

use common::kept::Kept;
use common::{ADDING, Corpus, UPDATE, json_of, printed};

fn hand_written() -> Library {
    Corpus::repo().library()
}

fn compiled_corpus() -> Vec<(PrintedCard, Compiled)> {
    printed()
        .into_iter()
        .map(|card| {
            let compiled = common::compiled(&card);
            (card, compiled)
        })
        .collect()
}

/// An ability as data without its mode labels: a label is a short name for a prompt that a hand-written
/// file gives ("Counter", "Loot") and the compiler cannot know.
fn unlabeled(ability: &Ability) -> Value {
    fn strip(value: &mut Value) {
        match value {
            Value::Object(map) => {
                if let Some(Value::Array(modes)) = map.get_mut("modes") {
                    for mode in modes.iter_mut().filter_map(Value::as_object_mut) {
                        mode.remove("label");
                    }
                }
                map.values_mut().for_each(strip);
            }
            Value::Array(items) => items.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut value = serde_json::to_value(ability).unwrap();
    strip(&mut value);
    value
}

/// Whether two abilities are the same up to the labels of their modes.
fn same_ability(left: &Ability, right: &Ability) -> bool {
    unlabeled(left) == unlabeled(right)
}

/// An ability as data without the steps at its end that only keep something in mind for a later ability ("that player
/// gains 6 life"): the card prints none of them, and the compiler, which reads a clause alone, cannot know.
fn unkept(ability: &Ability) -> Value {
    let mut value = unlabeled(ability);
    let body = value
        .as_object_mut()
        .and_then(|map| map.values_mut().next());
    let effects = body
        .and_then(|body| body.get_mut("effects"))
        .and_then(Value::as_array_mut);
    if let Some(effects) = effects {
        while effects.len() > 1
            && effects
                .last()
                .is_some_and(|step| step.get("Remember").is_some() || step.get("Forget").is_some())
        {
            effects.pop();
        }
    }
    value
}

#[rstest::rstest]
#[case::kept_for_later(
    r#"[{"LoseLife":{"who":{"Target":0},"amount":6}},{"Forget":{"slot":"seen"}},{"Remember":{"what":{"Target":0},"slot":"seen"}}]"#,
    true
)]
#[case::kept_first(
    r#"[{"Remember":{"what":{"Target":0},"slot":"seen"}},{"LoseLife":{"who":{"Target":0},"amount":6}}]"#,
    false
)]
#[case::another_amount(
    r#"[{"LoseLife":{"who":{"Target":0},"amount":5}},{"Remember":{"what":{"Target":0},"slot":"seen"}}]"#,
    false
)]
#[case::a_further_step(
    r#"[{"LoseLife":{"who":{"Target":0},"amount":6}},{"Draw":{}},{"Remember":{"what":{"Target":0},"slot":"seen"}}]"#,
    false
)]
fn only_what_is_kept_in_mind_at_the_end_is_passed_over(#[case] effects: &str, #[case] same: bool) {
    let of = |effects: &str| -> Ability {
        serde_json::from_str(&format!(
            r#"{{"Spell":{{"targets":[{{"what":"Player"}}],"effects":{effects}}}}}"#
        ))
        .unwrap()
    };
    let read = of(r#"[{"LoseLife":{"who":{"Target":0},"amount":6}}]"#);
    assert_eq!(unkept(&of(effects)) == unlabeled(&read), same);
}

/// Whether every clause is read and the compiled abilities are the file's, face by face.
fn reproduces(compiled: &Compiled, by_hand: &Card) -> bool {
    compiled.card.as_ref().is_some_and(|card| {
        card.impl_status == ImplStatus::Full
            && card.faces.len() == by_hand.faces.len()
            && card
                .faces
                .iter()
                .zip(&by_hand.faces)
                .all(|(made, written)| {
                    made.abilities.len() == written.abilities.len()
                        && made
                            .abilities
                            .iter()
                            .zip(&written.abilities)
                            .all(|(made, written)| same_ability(made, written))
                })
    })
}

#[test]
fn every_ability_the_compiler_reads_is_in_the_hand_written_file() {
    let library = hand_written();
    let mut strange = Vec::new();
    for (printed, compiled) in compiled_corpus() {
        let Some(card) = compiled.card else { continue };
        let by_hand = library.card(&printed.oracle_id).unwrap();
        for (face, ability) in card.abilities() {
            let written = &by_hand.faces[face].abilities;
            let read = unlabeled(ability);
            let held = |written: &Ability| unlabeled(written) == read || unkept(written) == read;
            if !ability.is_manual() && !written.iter().any(held) {
                strange.push(format!(
                    "{} (face {face}): {} is not in the hand-written file",
                    printed.name,
                    serde_json::to_string(ability).unwrap()
                ));
            }
        }
    }
    assert!(strange.is_empty(), "{}", strange.join("\n"));
}

/// The ratchet list: the corpus cards whose compiled abilities are the hand-written file's, face by face, one
/// name per line in sorted order so that branches adding names merge cleanly. A card joins the list when the
/// templates reach it and never leaves; a card that matches but is not listed fails the test too.
fn list_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/reproduced.txt")
}

/// The names in a list file, in file order.
fn names_in(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The list file of these names: sorted, one per line, no duplicates.
pub fn list_text(names: &BTreeSet<String>) -> String {
    names
        .iter()
        .flat_map(|name| [name.as_str(), "\n"])
        .collect()
}

/// The corpus cards whose compiled abilities are the hand-written file's.
pub fn reproduced(corpus: &Corpus) -> BTreeSet<String> {
    let library = corpus.library();
    corpus
        .printed()
        .into_iter()
        .filter(|shown| {
            library
                .card(&shown.oracle_id)
                .is_some_and(|by_hand| reproduces(&common::compiled(shown), by_hand))
        })
        .map(|shown| shown.name)
        .collect()
}

/// What keeps the cards `found` from being exactly those in the list `text`: a listed card that is no longer
/// reproduced, a reproduced card that is not listed, a list that is not sorted without duplicates.
pub fn ratchet_problems(found: &BTreeSet<String>, text: &str) -> Vec<String> {
    let listed: BTreeSet<String> = names_in(text).into_iter().collect();
    let mut problems = Vec::new();
    let lost: Vec<_> = listed.difference(found).collect();
    if !lost.is_empty() {
        problems.push(format!(
            "listed in tests/fixtures/reproduced.txt but no longer reproduced: {lost:?}"
        ));
    }
    let new: Vec<_> = found.difference(&listed).collect();
    if !new.is_empty() {
        problems.push(format!(
            "reproduced but not listed: add {new:?} to tests/fixtures/reproduced.txt, or run `{UPDATE}` ({ADDING})"
        ));
    }
    if text != list_text(&listed) {
        problems.push(format!(
            "tests/fixtures/reproduced.txt is not one name per line, sorted, without duplicates; run `{UPDATE}`"
        ));
    }
    problems
}

#[test]
fn the_reproduced_cards_are_exactly_the_listed_ones() {
    let found = reproduced(&Corpus::repo());
    let mut text = std::fs::read_to_string(list_path()).unwrap();
    if std::env::var_os("MTG_UPDATE_CARDS").is_some() {
        // The update only adds: a card that stopped matching stays listed and fails.
        let mut listed: BTreeSet<String> = names_in(&text).into_iter().collect();
        listed.extend(found.iter().cloned());
        text = list_text(&listed);
        std::fs::write(list_path(), &text).unwrap();
    }
    let problems = ratchet_problems(&found, &text);
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The corpus cards the compiler does not reproduce, each with the first clause it leaves unread.
/// Printed, not asserted: it shows where the next templates go (`--nocapture`).
#[test]
fn the_frontier_of_the_compiler() {
    let library = hand_written();
    let mut frontier = Vec::new();
    let mut reproduced = 0;
    for (printed, compiled) in compiled_corpus() {
        if reproduces(&compiled, library.card(&printed.oracle_id).unwrap()) {
            reproduced += 1;
            continue;
        }
        let first = compiled
            .clauses
            .iter()
            .find(|clause| !clause.read)
            .map_or_else(
                || "(no rules text)".to_owned(),
                |clause| format!("{:?}: {}", clause.kind, clause.text.replace('\n', " / ")),
            );
        frontier.push(format!("{} -> {first}", printed.name));
    }
    eprintln!(
        "{} cards reproduced, frontier:\n{}",
        reproduced,
        frontier.join("\n")
    );
}

/// The clause without its ability word ("Landfall — "), which is flavor.
fn without_ability_word(text: &str) -> &str {
    match text.split_once(" \u{2014} ") {
        Some((word, rest)) if !word.contains(['~', ',', '.']) && word.split(' ').count() <= 6 => {
            rest
        }
        // A flavour name with a comma has every word capitalised ("In You, All Things Are Possible").
        Some((word, rest))
            if !word.contains(['~', '.'])
                && word.split(' ').count() <= 6
                && word
                    .split(' ')
                    .all(|part| part.starts_with(char::is_uppercase)) =>
        {
            rest
        }
        // An ability word split by an ellipsis across two abilities ("Throw ... — ", "... Catch — ").
        Some((word, rest))
            if (word.ends_with(" ...") || word.starts_with("... "))
                && word.trim_matches(['.', ' ']).split(' ').count() <= 4 =>
        {
            rest
        }
        _ => text,
    }
}

/// The text of a Saga chapter without its roman numerals ("I, II — "): a line of several chapters is one ability for each.
fn without_numerals(text: &str) -> &str {
    match text.split_once(" \u{2014} ") {
        Some((word, rest))
            if word
                .chars()
                .all(|c| matches!(c, 'I' | 'V' | 'X' | ',' | ' ')) =>
        {
            rest
        }
        _ => text,
    }
}

/// A clause without its ability word or chapter numerals; after the numerals the chapter's name is flavor too ("I, II —
/// Heavenly Strike — Tap target creature."), as the pairing reads it, but a quoted ability is no name.
fn unworded(text: &str) -> &str {
    let rest = without_numerals(without_ability_word(text));
    let chapter = text.split_once(" \u{2014} ").is_some_and(|(word, _)| {
        word.chars()
            .all(|c| matches!(c, 'I' | 'V' | 'X' | ',' | ' '))
    });
    match rest.split_once(" \u{2014} ") {
        Some((name, _)) if chapter && !name.contains('"') => without_ability_word(rest),
        _ => rest,
    }
}

/// When the abilities from the first one on are equip abilities with an option (a price, a limit, a reduction), the one
/// keyword line of the card they stand for is among the clauses of the face: how many abilities the line takes.
fn equip_options_are_written(
    printed: &PrintedCard,
    compiled: &Compiled,
    listed: &[(usize, &Ability)],
) -> Option<usize> {
    let face = listed.first()?.0;
    let rest: Vec<Ability> = listed
        .iter()
        .take_while(|(same, _)| *same == face)
        .map(|(_, each)| (*each).clone())
        .collect();
    let (line, count) = equip_line(&rest)?;
    let lines: Vec<&str> = compiled
        .clauses
        .iter()
        .filter(|clause| {
            clause.face == face
                && matches!(
                    clause.kind,
                    ClauseKind::Keyword | ClauseKind::Static | ClauseKind::Activated
                )
        })
        .map(|clause| without_ability_word(&clause.text))
        .collect();
    assert!(
        lines.iter().any(|text| same_written_text(&line, text)),
        "{}: {line:?} is not in {lines:?}",
        printed.name
    );
    Some(count)
}

/// Escalate is a keyword line beside the modes of the spell: an Escalate ability has one on its face.
fn assert_escalate_line(name: &str, compiled: &Compiled, face: usize, ability: &Ability) {
    if let Some(cost) = escalate_cost(ability) {
        assert!(
            compiled.clauses.iter().any(|clause| clause.face == face
                && clause.kind == ClauseKind::Keyword
                && escalate_reads(&clause.text, cost)),
            "{name}: no Escalate line for {cost:?}"
        );
    }
}

/// Whether a Reinforce or Forecast ability (an activated ability from the hand) is written as a keyword line of its face;
/// `None` when the ability is not one.
fn hand_keyword_is_written(
    printed: &PrintedCard,
    compiled: &Compiled,
    face: usize,
    ability: &Ability,
) -> Option<()> {
    let mut written = forecast_lines(ability, written_variants);
    written.extend(reinforce_line(ability));
    if written.is_empty() {
        return None;
    }
    // The same ability may be printed as its own activated ability ("Transfer Symbiont — {2}{G}, Discard this card: Put
    // two +1/+1 counters on target creature." is reinforce 2 in all but name).
    written.extend(written_variants(ability));
    let lines: Vec<&str> = compiled
        .clauses
        .iter()
        .filter(|clause| {
            clause.face == face
                && matches!(clause.kind, ClauseKind::Keyword | ClauseKind::Activated)
        })
        .map(|clause| without_ability_word(&clause.text))
        .collect();
    assert!(
        lines.iter().any(|text| written
            .iter()
            .any(|line| same_written_text(without_ability_word(line), text))),
        "{}: none of {written:?} is in {lines:?}",
        printed.name
    );
    Some(())
}

/// The spell lines without the rows of a die table, which are lines of their own that the read back pairs row by row
/// (`chance_tables`).
fn without_die_rows(lines: &[&str]) -> String {
    let row = |line: &&&str| {
        line.split_once(" | ").is_some_and(|(range, _)| {
            !range.is_empty() && range.chars().all(|c| c.is_ascii_digit() || c == '\u{2014}')
        })
    };
    let spell: Vec<&str> = lines.iter().filter(|line| !row(line)).copied().collect();
    spell.join("\n")
}

/// Whether the ability is written toward the text of a clause; a chapter is asked with its numeral, which the text lost.
fn written_toward(ability: &Ability, text: &str) -> bool {
    let chapter = match ability {
        Ability::Triggered {
            when: TriggerPattern::Chapter { number },
            ..
        } => ["I", "II", "III", "IV", "V", "VI", "VII"].get(*number as usize - 1),
        _ => None,
    };
    chapter.map_or_else(
        || {
            // The name of an activated ability may be no ability word of the rules ("I've Come Up with a New Recipe!").
            let bare = text.split_once(" \u{2014} ").map(|(_, bare)| bare);
            clx_says(ability, text)
                || matches!(ability, Ability::Activated { .. })
                    && bare.is_some_and(|bare| clx_says(ability, bare))
        },
        |numeral| clx_says(ability, &format!("{numeral} \u{2014} {text}")),
    )
}

/// Whether the checker reads the whole card back as its text.
fn is_verified(
    printed: &PrintedCard,
    by_hand: &Card,
    library: &Library,
    names: &BTreeSet<String>,
) -> bool {
    let rules = mtg_cards::load::canonical(by_hand);
    let report = check_exact(&rules, printed, library, names, &Caps::everything());
    report.verdict() == Verdict::Accepted && report.summary() == "ACCEPTED Verified"
}

/// What the renderer makes of the hand-written abilities of a card: how many it writes, and those not in the text.
fn rendered(printed: &PrintedCard, by_hand: &Card) -> (usize, Vec<String>) {
    let (count, misses) = unwritten(printed, &common::compiled(printed), by_hand);
    // One sentence may stand for several abilities, which only the checker tells apart (`proposal/czb_apart.rs`).
    if !misses.is_empty()
        && !is_verified(
            printed,
            by_hand,
            Corpus::repo_library(),
            common::repo_names(),
        )
    {
        return (count, misses);
    }
    (count, Vec::new())
}

/// Every spell, triggered or mana ability of a hand-written file that the renderer can write is
/// written as the text of the card: the clauses of its kind, on the same face.
#[rstest::rstest]
fn the_renderer_writes_the_hand_written_abilities_as_the_cards_text(
    #[values(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15)] part: usize,
) {
    let kept = Kept::of("renderer", include_str!("compile_corpus.rs"));
    let mut count = 0;
    let mut missing = Vec::new();
    for printed in common::part(part) {
        let by_hand = Corpus::repo_library().card(&printed.oracle_id).unwrap();
        let (rules, shown) = (json_of(by_hand), json_of(printed));
        let known = common::repo_known().found_in(&[&rules, &shown]);
        let (written, misses) = kept.verdict(&printed.name, &[&rules, &shown, &known], || {
            rendered(printed, by_hand)
        });
        count += written;
        missing.extend(misses);
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
    assert!(count >= 10, "only {count} abilities were rendered");
}

/// Aurora Champion's attack trigger with this effect and this count of other Warriors you control.
fn aurora_champion(effect: &str, who: &str, count: u32) -> Card {
    serde_json::from_value(serde_json::json!({
        "oracle_id": "a4499cf9-04a0-45c5-9c73-19f8e7e95da6",
        "name": "Aurora Champion",
        "impl_status": "Full",
        "faces": [{
            "name": "Aurora Champion",
            "oracle_fingerprint": "360b3c8f3f925143c59ce8381c7b67d7",
            "abilities": [{"Triggered": {
                "when": {"Attacks": {"what": ["This"]}},
                "if": {"Compare": {
                    "left": {"Count": [{"Subtype": "Warrior"}, "Other", {"ControlledBy": who}]},
                    "op": "Ge",
                    "right": count,
                }},
                "targets": [{"what": {"Object": [{"Type": "Creature"}]}}],
                "effects": [{effect: {"what": {"Target": 0}}}],
            }}],
        }],
    }))
    .unwrap()
}

/// The corpus compares a rule's text with the card's as the offer does: a rule the checker reads as the card
/// passes, and one it marks `Differs` fails ("your team controls" written as "you control").
#[rstest::rstest]
#[case::as_printed("Tap", "YourTeam", 1, false)]
#[case::another_effect("Untap", "YourTeam", 1, true)]
#[case::another_count("Tap", "YourTeam", 2, true)]
#[case::your_things_alone("Tap", "You", 1, true)]
fn the_corpus_fails_a_rule_the_checker_marks_differs(
    #[case] effect: &str,
    #[case] who: &str,
    #[case] count: u32,
    #[case] differs: bool,
) {
    let printed = printed()
        .into_iter()
        .find(|card| card.name == "Aurora Champion")
        .unwrap();
    let rules = aurora_champion(effect, who, count);
    let checker = !mtg_cards::proposal::differing(&rules, &printed).is_empty();
    assert_eq!(checker, differs, "the checker");
    let (_, misses) = unwritten(&printed, &compile(&printed), &rules);
    assert_eq!(!misses.is_empty(), differs, "{misses:?}");
}

/// The nouns the permanent an Aura or Equipment is attached to is called by; the writers say "enchanted creature" and the
/// checker names it by the face (`proposal::pairing`).
const ATTACHED_NOUNS: [&str; 5] = [
    "enchanted creature",
    "equipped creature",
    "enchanted permanent",
    "enchanted land",
    "enchanted artifact",
];

/// What an Aura enchants by its first line, as the checker names it: "Enchant Mountain" is "enchanted Mountain".
fn enchant_noun(printed: &PrintedCard) -> Option<String> {
    let line = printed.faces.first()?.oracle_text.lines().next()?;
    let noun = line.strip_prefix("Enchant ")?;
    let noun = [
        " you control",
        " an opponent controls",
        " you don't control",
    ]
    .iter()
    .find_map(|whose| noun.strip_suffix(whose))
    .unwrap_or(noun);
    (!noun.contains(' ')).then(|| format!("enchanted {noun}"))
}

/// The wordings of an activated, static or triggered ability with the attached permanent named by each noun of the
/// cards and by the Aura's own ("Enchanted Mountain is a 7/7 red Giant creature", "When you do, equipped creature
/// fights").
fn attached_as_named(
    printed: &PrintedCard,
    ability: &Ability,
    mut written: Vec<String>,
) -> Vec<String> {
    if !matches!(
        ability,
        Ability::Activated { .. } | Ability::Static { .. } | Ability::Triggered { .. }
    ) {
        return written;
    }
    let mut nouns: Vec<String> = ATTACHED_NOUNS
        .iter()
        .map(|noun| (*noun).to_owned())
        .collect();
    nouns.extend(enchant_noun(printed));
    let named: Vec<String> = written
        .iter()
        .filter(|text| {
            text.to_lowercase().contains("nchanted creature")
                || text.to_lowercase().contains("quipped creature")
        })
        .flat_map(|text| {
            nouns.iter().map(move |noun| {
                let capital = noun.replacen(&noun[..1], &noun[..1].to_uppercase(), 1);
                text.replace("enchanted creature", noun)
                    .replace("equipped creature", noun)
                    .replace("Enchanted creature", &capital)
                    .replace("Equipped creature", &capital)
            })
        })
        .collect();
    written.extend(named);
    written
}

/// Whether two abilities of a face are one sentence of the card (two statics, two triggers or two shields) and the card
/// prints them as one; `None` when they do not read as one sentence at all.
fn pair_is_written(
    printed: &PrintedCard,
    compiled: &Compiled,
    face: usize,
    first: &Ability,
    second: &Ability,
) -> Option<bool> {
    let sentence = |clause: &&mtg_cards::compile::Clause| {
        clause.face == face && clause.kind == ClauseKind::Triggered
    };
    let mut sentences = compiled.clauses.iter().filter(sentence);
    if sentences.any(|clause| cza_pair_says(first, second, unworded(&clause.text))) {
        return Some(true);
    }
    let mut pair = static_pair_texts(first, second);
    pair.extend(either_way_pair_texts(first, second));
    texts_are_written(printed, compiled, face, &pair)
}

/// Whether one of the wordings `pair` of abilities of a face is a static or triggered sentence of the card; `None` when
/// there is no wording.
fn texts_are_written(
    printed: &PrintedCard,
    compiled: &Compiled,
    face: usize,
    pair: &[String],
) -> Option<bool> {
    if pair.is_empty() {
        return None;
    }
    let lines: Vec<&str> = compiled
        .clauses
        .iter()
        .filter(|clause| {
            clause.face == face
                && matches!(
                    clause.kind,
                    ClauseKind::Static | ClauseKind::Triggered | ClauseKind::Activated
                )
        })
        .map(|clause| unworded(&clause.text))
        .collect();
    let names = printed.faces.get(face).map_or_default(own_names);
    let shown = |variant: &str| {
        names.iter().fold(variant.to_owned(), |text, name| {
            text.replace(name.as_str(), "~")
        })
    };
    Some(lines.iter().any(|text| {
        pair.iter().any(|written| {
            same_written_text(written, text) || same_written_text(&shown(written), text)
        })
    }))
}

/// Whether the ability is a rule of the booster draft, a spell line on an instant or sorcery (Garbage Fire).
fn is_draft_rule(ability: &Ability) -> bool {
    matches!(
        ability,
        Ability::Rule {
            rule: mtg_cards::modify::GameRule::Draft(_),
            ..
        }
    )
}

/// Whether an opening-hand reveal of the face writes the line, which is then no line of the face's spell (Providence) or a
/// rule of the draft does (Garbage Fire).
fn revealed_line(listed: &[(usize, &Ability)], face: usize, line: &str) -> bool {
    listed.iter().any(|&(other, ability)| {
        other == face
            && (matches!(ability, Ability::OpeningReveal { .. }) || is_draft_rule(ability))
            && written_variants(ability)
                .iter()
                .any(|text| same_written_text(text, line))
    })
}

/// "f a Dragon was beheld", with the type the face's own additional cost beholds.
fn beheld_words(listed: &[(usize, &Ability)], face: usize) -> Option<String> {
    listed.iter().find_map(|(of, ability)| {
        let Ability::AdditionalCost { cost, .. } = ability else {
            return None;
        };
        let [CostItem::Behold { filter, .. }] = cost.0.as_slice() else {
            return None;
        };
        let [Pred::Subtype(kind)] = filter.0.as_slice() else {
            return None;
        };
        let kind = &kind.0;
        let article = if kind.starts_with(['A', 'E', 'I', 'O', 'U']) {
            "an"
        } else {
            "a"
        };
        (*of == face).then(|| format!("f {article} {kind} was beheld"))
    })
}

/// The abilities one clause joins are held to it together: each is a part of the clause, and one that says something
/// else leaves the clause to nobody.
#[rstest::rstest]
#[case::two_subjects("Gruul Spellbreaker", "Hexproof", "Shroud", 2)]
#[case::two_conditions("Geistlight Snare", "Spirit", "Zombie", 2)]
#[case::two_verbs("Dragon's Rage Channeler", "\"right\":4", "\"right\":5", 2)]
#[case::a_list("Tek", "Swamp", "Desert", 5)]
fn a_clause_that_joins_abilities_is_held_to_each_part(
    #[case] name: &str,
    #[case] word: &str,
    #[case] other: &str,
    #[case] parts: usize,
) {
    let library = hand_written();
    let printed = printed()
        .into_iter()
        .find(|card| card.name == name)
        .unwrap();
    let rules = library.card(&printed.oracle_id).unwrap();
    let held = |rules: &Card| mtg_cards::proposal::joined_abilities(rules, &printed).len();
    assert_eq!(held(rules), parts, "as printed");
    let text = serde_json::to_string(rules).unwrap();
    assert!(text.contains(word), "{word} is in {text}");
    let wrong: Card = serde_json::from_str(&text.replacen(word, other, 1)).unwrap();
    assert_eq!(held(&wrong), 0, "with {other} for {word}");
}

/// How many abilities of the hand-written card the renderer writes, and each one not written as a clause of the card.
#[allow(clippy::too_many_lines)]
fn unwritten(printed: &PrintedCard, compiled: &Compiled, by_hand: &Card) -> (usize, Vec<String>) {
    let mut rendered = 0;
    let mut missing = Vec::new();
    let listed: Vec<(usize, &Ability)> = by_hand.abilities().collect();
    let mut skip_next = false;
    let mut skip_two = false;
    let mut skip_left = 0usize;
    // The first static of a pair was printed apart from the second, so the second needs its own line too.
    let mut pair_apart = false;
    for (at, &(face, ability)) in listed.iter().enumerate() {
        if skip_left > 0 {
            skip_left -= 1;
            continue;
        }
        if std::mem::take(&mut skip_two) {
            skip_next = true;
            continue;
        }
        if std::mem::take(&mut skip_next) {
            continue;
        }
        // Equip abilities with an option (a price, a limit, a reduction) are one keyword line of the card.
        if let Some(count) = equip_options_are_written(printed, compiled, &listed[at..]) {
            // The line takes two abilities at most (`equip_line` refuses more).
            skip_next = count == 2;
            rendered += count;
            continue;
        }
        // Reinforce and Forecast are one keyword line of the card.
        if hand_keyword_is_written(printed, compiled, face, ability).is_some() {
            rendered += 1;
            continue;
        }
        assert_escalate_line(&printed.name, compiled, face, ability);
        // A reveal of the first card drawn each turn and its triggers are one line of the card (Keranos).
        if let Some(size) = [3, 2].into_iter().find(|size| {
            listed.get(at..at + size).is_some_and(|group| {
                group.iter().all(|(same, _)| *same == face) && {
                    let abilities: Vec<Ability> =
                        group.iter().map(|(_, each)| (*each).clone()).collect();
                    texts_are_written(
                        printed,
                        compiled,
                        face,
                        &mtg_cards::compile::r4708_reveal_group_texts(&abilities),
                    ) == Some(true)
                }
            })
        }) {
            skip_left = size - 1;
            rendered += size;
            continue;
        }
        // Three rules of the attached permanent may be one sentence of the card (Bound in Gold).
        if let (Some(&(second_face, second)), Some(&(third_face, third))) =
            (listed.get(at + 1), listed.get(at + 2))
            && second_face == face
            && third_face == face
            && texts_are_written(
                printed,
                compiled,
                face,
                &r304b_triple_texts(ability, second, third),
            ) == Some(true)
        {
            skip_two = true;
            rendered += 3;
            continue;
        }
        // Two statics with one subject may be one sentence of the card; printed as two sentences (Air Bladder),
        // each must be written as its own line below.
        let own_line = std::mem::take(&mut pair_apart);
        if let Some(&(same, second)) = listed.get(at + 1)
            && same == face
            && let Some(written) = pair_is_written(printed, compiled, face, ability, second)
        {
            if written {
                skip_next = true;
                rendered += 2;
                continue;
            }
            pair_apart = true;
        }
        // The spell of a cleave card is printed with brackets, which the read back pairs (`rmt0_cards`).
        let cleaves = listed.iter().any(|&(other, rule)| {
            other == face && matches!(rule, Ability::Keyword(Keyword::Cleave { .. }))
        });
        if cleaves && matches!(ability, Ability::Spell { .. }) {
            continue;
        }
        let written = attached_as_named(printed, ability, written_variants(ability));
        if written.is_empty() {
            if own_line || pair_apart {
                missing.push(format!(
                    "{}: a static of a pair printed apart has no wording of its own: {ability:?}",
                    printed.name
                ));
            }
            continue;
        }
        // The spell ability is the spell lines of the face, or its list of modes.
        let kinds: &[ClauseKind] = match ability {
            Ability::Spell { .. } => &[ClauseKind::Spell, ClauseKind::Modal],
            Ability::Triggered { .. } => &[ClauseKind::Triggered],
            Ability::Loyalty { .. } => &[ClauseKind::Loyalty],
            // On an instant or sorcery a rule of the draft is a spell line (Garbage Fire).
            _ if is_draft_rule(ability) => &[ClauseKind::Static, ClauseKind::Spell],
            // "X can't be 0." of an instant or sorcery is a spell line (Ertai's Meddling).
            Ability::AdditionalCost { cost, .. }
                if matches!(cost.0.as_slice(), [CostItem::XAtLeast(_)]) =>
            {
                &[ClauseKind::Static, ClauseKind::Spell]
            }
            Ability::Replacement { .. }
            | Ability::Rule { .. }
            | Ability::Static { .. }
            | Ability::AdditionalCost { .. }
            | Ability::FreeCast { .. }
            | Ability::AltCast { .. }
            | Ability::CastOnly { .. }
            | Ability::CantTargetAsCast { .. }
            | Ability::OpeningHand
            | Ability::CircleColors(_)
            | Ability::R115MulliganExile
            | Ability::R120DiscardAnyTime
            | Ability::OpeningHandWith { .. }
            | Ability::FreeActivation { .. }
            | Ability::InstantActivation { .. }
            | Ability::CostModifier { .. } => &[ClauseKind::Static],
            // A keyword line the keyword reader does not read ("Unearth—Pay eight {E}.") is written whole.
            Ability::Keyword(_) => &[ClauseKind::Keyword, ClauseKind::Static],
            // On an instant or sorcery the reveal is a spell line (Providence).
            Ability::OpeningReveal { .. } => &[ClauseKind::Static, ClauseKind::Spell],
            // An alternative cost of another ability (Heart of Kiran) is worded as a static ability.
            Ability::Activated { .. } => &[ClauseKind::Activated, ClauseKind::Static],
            _ => &[ClauseKind::Activated],
        };
        let lines: Vec<&str> = compiled
            .clauses
            .iter()
            .filter(|clause| clause.face == face && kinds.contains(&clause.kind))
            .map(|clause| unworded(&clause.text))
            .filter(|line| {
                !matches!(ability, Ability::Spell { .. }) || !revealed_line(&listed, face, line)
            })
            .collect();
        let mut wanted = if matches!(ability, Ability::Spell { .. }) {
            // The spell lines with the delayed trigger it sets up, less the lines the face's other abilities write
            // ("X can't be 0.", Ertai's Meddling), as the pairing reads them.
            let others: Vec<String> = listed
                .iter()
                .filter(|(other, rule)| *other == face && !std::ptr::eq(*rule, ability))
                .flat_map(|(_, rule)| written_variants(rule))
                .collect();
            let delayed: Vec<&str> = compiled
                .clauses
                .iter()
                .filter(|clause| {
                    clause.face == face
                        && matches!(
                            clause.kind,
                            ClauseKind::Spell | ClauseKind::Modal | ClauseKind::Triggered
                        )
                })
                .map(|clause| clause.text.as_str())
                .filter(|line| !others.iter().any(|other| other == line))
                .collect();
            vec![
                lines.join("\n"),
                without_die_rows(&lines),
                delayed.join("\n"),
            ]
        } else {
            lines.iter().map(|line| (*line).to_owned()).collect()
        };
        // A rule about the cost of a keyword or an activated ability may follow it in one clause ("Flashback {8}{W}{W}.
        // This spell costs {X} less to cast this way, ...", "{2}, {T}: Tap target creature. This ability costs {1} less
        // to activate if ...").
        // The activated ability itself is the clause before that sentence.
        if matches!(ability, Ability::Activated { .. }) {
            wanted.extend(
                compiled
                    .clauses
                    .iter()
                    .filter(|clause| clause.face == face && clause.kind == ClauseKind::Activated)
                    .filter_map(|clause| {
                        let end = clause.text.find(". This ability costs ")?;
                        Some(clause.text[..=end].to_owned())
                    }),
            );
            // A word that limits an ability is a rule of it, not flavor, so the clause is asked with it too.
            wanted.extend(
                compiled
                    .clauses
                    .iter()
                    .filter(|clause| clause.face == face && clause.kind == ClauseKind::Activated)
                    .filter(|clause| {
                        ["Exhaust", "Power-up", "Boast", "Forecast"]
                            .iter()
                            .any(|word| clause.text.starts_with(&format!("{word} \u{2014} ")))
                    })
                    .map(|clause| clause.text.clone()),
            );
        }
        if matches!(ability, Ability::CostModifier { .. }) {
            for clause in compiled.clauses.iter().filter(|clause| clause.face == face) {
                let rule = match clause.kind {
                    ClauseKind::Keyword => clause.text.split_once(". ").map(|(_, rule)| rule),
                    ClauseKind::Activated => clause
                        .text
                        .find(". This ability costs ")
                        .map(|end| &clause.text[end + 2..]),
                    _ => None,
                };
                wanted.extend(rule.map(str::to_owned));
            }
        }
        // The checker reads "if evidence was collected" and "if a Dragon was beheld" as the paid additional cost of the face, as written.
        let beheld = beheld_words(&listed, face);
        let paid: Vec<String> = wanted
            .iter()
            .filter(|text| {
                text.contains("f evidence was collected")
                    || beheld.as_ref().is_some_and(|words| text.contains(words))
            })
            .map(|text| {
                let text = beheld.as_ref().map_or_else(
                    || text.clone(),
                    |words| text.replace(words, "f this spell's additional cost was paid"),
                );
                text.replace("If evidence was", "If this spell's additional cost was")
                    .replace("if evidence was", "if this spell's additional cost was")
                    .replace("additional cost was collected", "additional cost was paid")
            })
            .collect();
        wanted.extend(paid);
        // The clause shows the face's own names as `~`, also inside a token name or a type.
        let names = printed.faces.get(face).map_or_default(own_names);
        let shown = |variant: &str| {
            names.iter().fold(variant.to_owned(), |text, name| {
                text.replace(name.as_str(), "~")
            })
        };
        if !wanted.iter().any(|text| {
            written.iter().any(|variant| {
                // A wording may carry the ability word or the chapter's name that the clause loses above ("Morbid —
                // ...", "III — Ecliptic Growl — ...").
                let variant = unworded(variant);
                same_written_text(variant, text) || same_written_text(&shown(variant), text)
            })
        }) && !wanted.iter().any(|text| written_toward(ability, text))
            // The abilities one clause joins are held to its parts by the checker (Gruul Spellbreaker).
            && !mtg_cards::proposal::joined_abilities(by_hand, printed)
                .iter()
                .any(|each| std::ptr::eq(*each, ability))
        {
            missing.push(format!(
                "{}: none of {written:?} is in {wanted:?}",
                printed.name
            ));
        }
        rendered += 1;
    }
    (rendered, missing)
}
