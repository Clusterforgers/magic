//! Counts how many questions and lines say less than the card (`docs/ui-measure.md`, What a question says).
//!
//! `question_words lines` walks every corpus card and draft: its activated abilities, modes and rules without words.
//! `question_words triggers` counts the triggers a player orders without a word of what they do.
//! `question_words later` counts the delayed triggers whose words on the stack are not a sentence of their card.
//! `question_words keywords [rules]` prints the words of every trigger a keyword adds, and of what it sets up for later.
//! `question_words asks-of <out> <card>...` writes what `asks` does for these cards.
//! `question_words say <card>...` prints the words of the questions of these cards.
//! `question_words options` counts the options offered by their place, and the "you may" that ask in general words.
//! `question_words games <every nth card> [seconds]` plays seeded bot games that favour a card and counts the
//! questions they ask by kind. Both print a table; the generic ones go to the file `MTG_WORDS_OUT` names.
//! `question_words asks <most played cards> <out.jsonl> [seconds]` plays bot games for each of the cards players play
//! most and writes every question such a card asks once, as the page gets it: the decision, what asks it and the view
//! of the seat (`web/bench/asks.mjs` reads the file; docs/ui-measure.md, What a question says).
#![allow(clippy::print_stdout, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::assemble::{Lowered, lower};
use mtg_cards::card::Card;
use mtg_cards::compile::{render_ability, render_mode, rules_words, table_words};
use mtg_cards::effect::{Effect, Mode, branches};
use mtg_cards::printed_lines::{PrintedLines, printed_lines};
use mtg_cards::read::{plain_trigger, plain_words};
use mtg_cards::refs::Ref;
use mtg_cards::validate::used_primitives;
use mtg_engine::Engine;
use mtg_engine::ability_reader::added_by;
use mtg_engine::choose::{sole_answer, spec_words};
use mtg_engine::decision::{Decision, DecisionKind};
use mtg_engine::resolve::{may_words, option_words};
use mtg_engine::triggers::effect_words;
use mtg_import::scryfall::cards;
use mtg_protocol::asking::{may_question, target_question};
use mtg_protocol::{AskingView, delayed_words};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::corpus::{corpus, printed_card};
use mtg_testkit::harness::{PlayOptions, bots_for};
use mtg_testkit::smoke::smoke_setup;

/// Answers after which a game is left.
const MOST_ANSWERS: usize = 500;

/// Totals and generic ones by kind, with the generic lines.
#[derive(Default)]
struct Count {
    kinds: BTreeMap<String, [usize; 2]>,
    generic: BTreeMap<String, usize>,
}

impl Count {
    fn add(&mut self, kind: &str, line: impl FnOnce() -> Option<String>) {
        let slot = self.kinds.entry(kind.to_owned()).or_default();
        slot[0] += 1;
        if let Some(line) = line() {
            slot[1] += 1;
            *self.generic.entry(format!("{kind}\t{line}")).or_default() += 1;
        }
    }

    fn join(&mut self, other: Count) {
        for (kind, [all, generic]) in other.kinds {
            let slot = self.kinds.entry(kind).or_default();
            slot[0] += all;
            slot[1] += generic;
        }
        for (line, n) in other.generic {
            *self.generic.entry(line).or_default() += n;
        }
    }

    fn print(&self) {
        println!("| Kind | Asked | Generic | Share |\n|---|---|---|---|");
        for (kind, [all, generic]) in &self.kinds {
            println!(
                "| {kind} | {all} | {generic} | {:.1} % |",
                100.0 * f64::from(u32::try_from(*generic).unwrap())
                    / f64::from(u32::try_from((*all).max(1)).unwrap())
            );
        }
        if let Ok(path) = std::env::var("MTG_WORDS_OUT") {
            let mut text = String::new();
            for (line, n) in &self.generic {
                let _ = writeln!(text, "{n}\t{}", line.replace('\n', " / "));
            }
            std::fs::write(path, text).unwrap();
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let count = match args.next().as_deref() {
        Some("lines") => lines(),
        Some("triggers") => triggers(),
        Some("later") => later(),
        Some("options") => options(),
        Some("keywords") => return keywords(),
        Some("games") => games(
            args.next().map_or(40, |n| n.parse().unwrap()),
            Duration::from_secs(args.next().map_or(60, |n| n.parse().unwrap())),
        ),
        Some("asks") => {
            let most = args.next().map_or(2000, |n| n.parse().unwrap());
            let out = args.next().unwrap();
            let time = Duration::from_secs(args.next().map_or(1200, |n| n.parse().unwrap()));
            return asks(&most_played(most), &out, time);
        }
        Some("asks-of") => {
            let out = args.next().unwrap();
            return asks(&args.collect::<Vec<_>>(), &out, Duration::from_secs(1200));
        }
        Some("say") => return say(&args.collect::<Vec<_>>()),
        _ => panic!(
            "say <card>... | lines | triggers | later | options | keywords | games <every nth card> [seconds] | asks <cards> <out> [seconds] | asks-of <out> <card>..."
        ),
    };
    count.print();
}

/// Prints the words of every "you may", option, trigger and delayed trigger of the cards called `names`.
fn say(names: &[String]) {
    for (_, card) in all_cards() {
        if !names.contains(&card.name) {
            continue;
        }
        let whole = std::slice::from_ref(&*card);
        let faces = if card.faces.is_empty() {
            whole
        } else {
            &card.faces[..]
        };
        for face in faces {
            println!("{}", face.name);
            for rules in &face.rules {
                println!(
                    "  printed: {:?}",
                    face.printed_line(rules).map(|line| &line.text)
                );
                if matches!(**rules, Ability::Triggered { .. }) {
                    println!("  trigger: {}", effect_words(rules, &face.name, Some(face)));
                }
                placed(rules.effects(), &[], &mut |path, effect| match effect {
                    Effect::May { effects, .. } => println!(
                        "  may: {} | {:?}",
                        may_words(effects),
                        may_question(face, rules, path)
                    ),
                    Effect::OneOf { options, .. } => {
                        for list in options {
                            println!("  option: {:?}", option_words(list));
                        }
                    }
                    Effect::Either { first, second }
                    | Effect::VillainousChoice { first, second, .. } => {
                        println!("  option: {:?}", option_words(first));
                        println!("  option: {:?}", option_words(second));
                    }
                    _ => {}
                });
                let mut found = Vec::new();
                find_later(rules.effects(), &mut found);
                for (rules, once) in found {
                    let words = delayed_words(&rules, Some(face), once, 1);
                    println!("  later: {words:?}");
                }
            }
        }
    }
}

/// Prints the words of every trigger and delayed trigger that a keyword of some card gives, once for each keyword.
fn keywords() {
    let mut told = BTreeMap::new();
    for (_, card) in all_cards() {
        for rules in std::iter::once(&*card)
            .chain(card.faces.iter())
            .flat_map(|face| face.rules.iter())
        {
            let Ability::Keyword(keyword) = &**rules else {
                continue;
            };
            told.entry(keyword.shown_name())
                .or_insert_with(|| (card.name.clone(), added_by(keyword)));
        }
    }
    for (keyword, (card, given)) in told {
        for rules in given.iter() {
            if matches!(**rules, Ability::Triggered { .. }) {
                println!("{keyword} ({card}): {}", effect_words(rules, "~", None));
                if std::env::args().nth(2).as_deref() == Some("rules") {
                    println!("  {}", serde_json::to_string(&**rules).unwrap_or_default());
                }
            }
            let mut found = Vec::new();
            find_later(rules.effects(), &mut found);
            for (rules, once) in found {
                let words = delayed_words(&rules, None, once, 1);
                println!("{keyword} ({card}), later: {}", words.unwrap_or_default());
            }
        }
    }
}

/// The delayed triggers in `effects` at any depth, and whether each triggers once.
fn find_later(effects: &[Effect], found: &mut Vec<(Ability, bool)>) {
    for effect in effects {
        if let Effect::DelayedTrigger {
            when,
            once,
            targets,
            effects,
            intervening_if,
            ..
        } = effect
        {
            let rules = Ability::Triggered {
                when: when.clone(),
                intervening_if: intervening_if.clone(),
                limit: None,
                from: mtg_cards::refs::ZoneKind::Battlefield,
                targets: targets.clone(),
                effects: effects.clone(),
            };
            found.push((rules, *once));
        }
        for inner in branches(effect) {
            find_later(inner, found);
        }
    }
}

/// The delayed triggers a card sets up: with a sentence of the card, with words of the card writer, or without any.
fn later() -> Count {
    let mut count = Count::default();
    for (from, card) in all_cards() {
        let whole = std::slice::from_ref(&*card);
        let faces = if card.faces.is_empty() {
            whole
        } else {
            &card.faces[..]
        };
        for face in faces {
            let mut found = Vec::new();
            for rules in &face.rules {
                find_later(rules.effects(), &mut found);
            }
            for (rules, once) in found {
                let words = delayed_words(&rules, Some(face), once, 1);
                let printed = face.printed_later(rules.effects()).is_some();
                let kind = if once { "once" } else { "again and again" };
                count.add(&format!("{from}, {kind}: no sentence"), || {
                    (!printed).then(|| format!("{}\t{words:?}", card.name))
                });
                count.add(&format!("{from}, {kind}: no words"), || {
                    words.is_none().then(|| card.name.clone())
                });
                count.add(&format!("{from}, {kind}: words from its effects"), || {
                    let words = words.clone().filter(|_| rules_words(&rules).is_none())?;
                    let made = plain_trigger(&rules, "this permanent")?;
                    let (does, made) = (words.split_once(", ")?.1, made.split_once(", ")?.1);
                    (!printed && does == made).then(|| format!("{}\t{words}", card.name))
                });
            }
        }
    }
    count
}

/// Every card of the corpus and every draft whose record is kept beside it, with where it is from.
fn all_cards() -> Vec<(&'static str, Arc<CardDefinition>)> {
    let corpus = corpus().unwrap();
    let mut found: Vec<_> = corpus
        .names()
        .map(|name| ("corpus", corpus.card(name).unwrap()))
        .collect();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cli/drafts");
    let caps = mtg_engine::caps();
    let known = found.len();
    for entry in std::fs::read_dir(dir.join("fixtures")).unwrap() {
        let path = entry.unwrap().path();
        let Ok(rules) = std::fs::read_to_string(dir.join(path.file_name().unwrap())) else {
            continue;
        };
        let Ok(card) = serde_json::from_str::<Card>(&rules) else {
            continue;
        };
        // The lines need the abilities the engine runs, not the support of the card, which takes far longer to judge.
        let text = std::fs::read_to_string(&path).unwrap();
        let list = if text.trim_start().starts_with('[') {
            text
        } else {
            format!("[{text}]")
        };
        let record = cards(list.as_bytes())
            .next()
            .and_then(Result::ok)
            .map(|record| printed_card(&record));
        for (index, face) in card.faces.iter().enumerate() {
            let printed = record.as_ref().and_then(|record| record.faces.get(index));
            let spell = printed.is_some_and(|face| {
                ["Instant", "Sorcery"]
                    .iter()
                    .any(|kind| face.type_line.contains(kind))
            });
            let lines = printed.map_or_else(Vec::new, |print| {
                printed_lines(&print.oracle_text, spell, &face.abilities)
            });
            let runs = |ability: &&Ability| caps.missing(&used_primitives(ability)).is_empty();
            let mut side = CardDefinition::new(
                printed.map_or_else(|| "?".to_owned(), |face| face.name.clone()),
            );
            side.printed = PrintedLines::new(
                face.abilities
                    .iter()
                    .zip(lines)
                    .filter_map(|(ability, line)| Some((Arc::new(ability.clone()), line?)))
                    .collect(),
            );
            side.rules = face
                .abilities
                .iter()
                .filter(runs)
                .filter_map(lower)
                .filter_map(|lowered| match lowered {
                    Lowered::Rules(rules) => Some(rules),
                    Lowered::Mana(_) => None,
                })
                .collect();
            found.push(("draft", Arc::new(side)));
        }
    }
    println!("{known} corpus cards, {} draft faces", found.len() - known);
    found
}

/// Runs `work` over `items` on every core until `until` and joins the counts.
fn spread<T: Sync>(
    items: &[T],
    until: Option<Instant>,
    work: impl Fn(&T) -> Count + Sync,
) -> Count {
    let next = AtomicUsize::new(0);
    let all = Mutex::new(Count::default());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(2, usize::from) {
            scope.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if until.is_some_and(|until| Instant::now() > until) {
                        println!(
                            "stopped at item {} of {}",
                            next.load(Ordering::Relaxed),
                            items.len()
                        );
                        return;
                    }
                    let one = work(item);
                    all.lock().unwrap().join(one);
                }
            });
        }
    });
    all.into_inner().unwrap()
}

fn triggers() -> Count {
    spread(&all_cards(), None, |(from, card)| {
        let mut count = Count::default();
        let whole = std::slice::from_ref(&**card);
        for face in if card.faces.is_empty() {
            whole
        } else {
            &card.faces[..]
        } {
            for rules in &face.rules {
                if matches!(&**rules, Ability::Triggered { .. }) {
                    count.add(&format!("{from}: trigger"), || {
                        (face.printed_line(rules).is_none()
                            && effect_words(rules, &face.name, Some(face)).is_empty())
                        .then(|| format!("{}\t{rules:?}", face.name))
                    });
                    count.add(&format!("{from}: trigger, words from its effects"), || {
                        let words = effect_words(rules, &face.name, Some(face));
                        let made = plain_words(rules, rules.effects(), &Ref::You, &face.name)?;
                        (table_words(rules).is_none()
                            && face.printed_line(rules).is_none()
                            && words.trim_end_matches('.') == made)
                            .then(|| format!("{}\t{words}", face.name))
                    });
                }
            }
        }
        count
    })
}

/// Every effect in `effects` with its place, at any depth.
fn placed(effects: &[Effect], holder: &[usize], seen: &mut impl FnMut(&[usize], &Effect)) {
    for (at, effect) in effects.iter().enumerate() {
        let mut path = holder.to_vec();
        path.push(at);
        seen(&path, effect);
        for (branch, inner) in branches(effect).into_iter().enumerate() {
            path.push(branch);
            placed(inner, &path, seen);
            path.pop();
        }
    }
}

fn options() -> Count {
    spread(&all_cards(), None, |(from, card)| {
        let mut count = Count::default();
        let whole = std::slice::from_ref(&**card);
        for face in if card.faces.is_empty() {
            whole
        } else {
            &card.faces[..]
        } {
            for rules in &face.rules {
                placed(rules.effects(), &[], &mut |path, effect| {
                    let lists: Vec<&[Effect]> = match effect {
                        Effect::OneOf { options, .. } => {
                            options.iter().map(Vec::as_slice).collect()
                        }
                        Effect::Either { first, second }
                        | Effect::VillainousChoice { first, second, .. } => vec![first, second],
                        Effect::May { effects, .. } => {
                            count.add(&format!("{from}: you may"), || {
                                (may_words(effects).is_empty()
                                    && may_question(face, rules, path).is_none())
                                .then(|| {
                                    let line = face.printed_line(rules).map(|line| &line.text);
                                    let words = rules_words(rules);
                                    format!("{}\t{line:?}\t{words:?}\t{effects:?}", face.name)
                                })
                            });
                            count.add(&format!("{from}: you may, words from its effects"), || {
                                let Effect::May { who, .. } = effect else {
                                    return None;
                                };
                                let asked = may_question(face, rules, path)?;
                                let made = plain_words(rules, effects, who, &face.name)?;
                                let lines = [
                                    rules_words(rules),
                                    face.printed_line(rules).map(|line| line.text.clone()),
                                ];
                                let words =
                                    made.to_lowercase().replace(&face.name.to_lowercase(), "~");
                                let said = lines
                                    .iter()
                                    .flatten()
                                    .any(|line| line.to_lowercase().contains(&words));
                                (may_words(effects).is_empty()
                                    && !said
                                    && asked.trim_end_matches('?') == made)
                                    .then(|| format!("{}\t{asked}", face.name))
                            });
                            return;
                        }
                        _ => return,
                    };
                    for list in lists {
                        count.add(&format!("{from}: option"), || {
                            option_words(list)
                                .is_none()
                                .then(|| format!("{}\t{list:?}", face.name))
                        });
                    }
                });
            }
        }
        count
    })
}

fn lines() -> Count {
    let all = all_cards();
    spread(&all, None, |(from, card)| {
        let mut count = Count::default();
        let faces = if card.faces.is_empty() {
            std::slice::from_ref(&**card)
        } else {
            &card.faces[..]
        };
        for face in faces {
            for rules in &face.rules {
                let began = Instant::now();
                let line = |what: &str| Some(format!("{}\t{what}", face.name));
                match &**rules {
                    Ability::Activated { .. } | Ability::Loyalty { .. } => {
                        count.add(&format!("{from}: ability line"), || {
                            (render_ability(rules).is_none() && face.printed_line(rules).is_none())
                                .then(|| line("place"))
                                .flatten()
                        });
                    }
                    Ability::Spell { .. } | Ability::Triggered { .. } => {
                        count.add(&format!("{from}: rules text"), || {
                            (face.printed_line(rules).is_none() && rules_words(rules).is_none())
                                .then(|| line("no words"))
                                .flatten()
                        });
                    }
                    _ => {}
                }
                for (spec, target) in rules.targets().iter().enumerate() {
                    count.add(&format!("{from}: target question"), || {
                        target_question(face, rules, spec, None)
                            .is_none()
                            .then(|| line(&spec_words(target)))
                            .flatten()
                    });
                }
                modes(rules.effects(), &mut |index, of, mode| {
                    if matches!(rules.effects(), [Effect::Modal { .. }]) {
                        for (at, target) in mode.targets.iter().enumerate() {
                            count.add(&format!("{from}: target question"), || {
                                let place =
                                    Some((u8::try_from(index).unwrap(), u8::try_from(at).unwrap()));
                                target_question(face, rules, at, place)
                                    .is_none()
                                    .then(|| line(&spec_words(target)))
                                    .flatten()
                            });
                        }
                    }
                    count.add(&format!("{from}: mode line"), || {
                        (mode.label.is_none()
                            && render_mode(mode).is_none()
                            && face.printed_mode(of, index).is_none())
                        .then(|| line(&format!("Mode {}", index + 1)))
                        .flatten()
                    });
                });
                if began.elapsed() > Duration::from_millis(500) {
                    eprintln!("slow\t{from}\t{}\t{:?}", face.name, began.elapsed());
                }
            }
        }
        count
    })
}

/// Every mode in `effects`, at any depth.
fn modes(effects: &[Effect], seen: &mut impl FnMut(usize, &[Mode], &Mode)) {
    for effect in effects {
        if let Effect::Modal { modes, .. } = effect {
            for (index, mode) in modes.iter().enumerate() {
                seen(index, modes, mode);
            }
        }
        for branch in branches(effect) {
            self::modes(branch, seen);
        }
    }
}

fn games(nth: usize, time: Duration) -> Count {
    let corpus = corpus().unwrap();
    let names: Vec<&str> = corpus.names().step_by(nth.max(1)).collect();
    println!("{} cards, two games each", names.len());
    spread(&names, Some(Instant::now() + time), |name| {
        let mut count = Count::default();
        let card = corpus.card(name).unwrap();
        for seed in 0..2u64 {
            let seats = if seed == 0 { 2 } else { 4 };
            let options = PlayOptions {
                time_limit: Some(Duration::from_secs(4)),
                ..PlayOptions::default()
            };
            let mut bots: Vec<_> = bots_for(seats, seed, options)
                .into_iter()
                .map(|bot| bot.favouring(*name))
                .collect();
            let Ok(mut engine) = Engine::new(smoke_setup(&card, seats, seed)) else {
                continue;
            };
            for _ in 0..MOST_ANSWERS {
                let Some(decision) = engine.decision().cloned() else {
                    break;
                };
                asked(&engine, &decision, &mut count);
                let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
                if apply_answer(&mut engine, &decision, answer).is_err() {
                    break;
                }
            }
        }
        count
    })
}

/// The corpus cards players play most, by the rank their record gives them.
fn most_played(count: usize) -> Vec<String> {
    let mut ranked: Vec<(u64, String)> = std::fs::read_dir(mtg_testkit::corpus::fixture_dir())
        .unwrap()
        .filter_map(|entry| {
            let record: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(entry.unwrap().path()).ok()?).ok()?;
            Some((
                record["edhrec_rank"].as_u64()?,
                record["name"].as_str()?.to_owned(),
            ))
        })
        .collect();
    ranked.sort();
    ranked
        .into_iter()
        .take(count)
        .map(|(_, name)| name)
        .collect()
}

/// `words` with every number as one sign, so that a question asked with another number counts once.
fn unnumbered(words: &str) -> String {
    let mut out = String::new();
    for letter in words.chars() {
        if !letter.is_ascii_digit() {
            out.push(letter);
        } else if !out.ends_with('#') {
            out.push('#');
        }
    }
    out
}

/// Writes every question the `most` played cards ask in seeded games, one of each wording, to `out`.
fn asks(names: &[String], out: &str, time: Duration) {
    let corpus = corpus().unwrap();
    let file = Mutex::new(std::io::BufWriter::new(std::fs::File::create(out).unwrap()));
    let silent = Mutex::new(Vec::new());
    // What a rule of the game asks reads the same whatever card is played: one of each wording for all of them.
    let of_the_game = Mutex::new(std::collections::BTreeSet::new());
    let ranks: Vec<(usize, &String)> = names.iter().enumerate().collect();
    spread(&ranks, Some(Instant::now() + time), |(rank, name)| {
        let Ok(card) = corpus.card(name) else {
            silent.lock().unwrap().push(format!("{name} (no rules)"));
            return Count::default();
        };
        let faces: Vec<&str> = std::iter::once(card.name.as_str())
            .chain(card.each_face().map(|face| face.name.as_str()))
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..12u64 {
            let seats = if seed % 2 == 0 { 2 } else { 4 };
            let options = PlayOptions {
                time_limit: Some(Duration::from_secs(4)),
                ..PlayOptions::default()
            };
            let mut bots: Vec<_> = bots_for(seats, seed, options)
                .into_iter()
                .map(|bot| bot.favouring(name.as_str()))
                .collect();
            let Ok(mut engine) = Engine::new(smoke_setup(&card, seats, seed)) else {
                continue;
            };
            let began = Instant::now();
            for _ in 0..2 * MOST_ANSWERS {
                let Some(decision) = engine.decision().cloned() else {
                    break;
                };
                if began.elapsed() > Duration::from_secs(6) {
                    break;
                }
                if let Some(line) =
                    question_of(&engine, &decision, *rank, name, &faces, |asks, key| {
                        if asks {
                            seen.insert(key)
                        } else {
                            of_the_game.lock().unwrap().insert(key)
                        }
                    })
                {
                    use std::io::Write as _;
                    writeln!(file.lock().unwrap(), "{line}").unwrap();
                }
                let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
                if apply_answer(&mut engine, &decision, answer).is_err() {
                    break;
                }
            }
        }
        if seen.is_empty() {
            silent.lock().unwrap().push((*name).clone());
        }
        Count::default()
    });
    let silent = silent.into_inner().unwrap();
    println!(
        "{} cards, {} of them ask nothing: {}",
        names.len(),
        silent.len(),
        silent.join(" | ")
    );
}

/// The question `decision` asks for the card `name` as one JSON line, when it is `new`: told whether a spell or
/// ability asks and what makes the question one of its own.
fn question_of(
    engine: &Engine,
    decision: &Decision,
    rank: usize,
    name: &str,
    faces: &[&str],
    new: impl FnOnce(bool, String) -> bool,
) -> Option<String> {
    if sole_answer(engine.state(), decision).is_some()
        || matches!(
            decision.kind,
            DecisionKind::Priority(_)
                | DecisionKind::Mulligan(_)
                | DecisionKind::BottomCards(_)
                | DecisionKind::DeclareAttackers(_)
                | DecisionKind::DeclareBlockers(_)
                | DecisionKind::PayMana(_)
        )
    {
        return None;
    }
    let asking = AskingView::in_game(engine, decision.player, decision);
    if let Some(asking) = &asking
        && !faces.contains(&asking.name.as_str())
    {
        return None;
    }
    let words = shown(&decision.kind).map_or_else(String::new, |(_, words)| words);
    let kind = serde_json::to_value(&decision.kind).unwrap();
    let kind = kind.as_object()?.keys().next()?.clone();
    let key = unnumbered(&format!(
        "{kind}\t{words}\t{:?}\t{:?}\t{}",
        asking.as_ref().and_then(|asking| asking.question.as_ref()),
        asking.as_ref().and_then(|asking| asking.clause),
        engine.state().active_player() == Some(decision.player),
    ));
    if !new(asking.is_some(), key) {
        return None;
    }
    Some(
        serde_json::json!({
            "rank": rank + 1,
            "card": name,
            "kind": kind,
            "decision": decision,
            "asking": asking,
            "seats": engine.state().players().len(),
            "state": mtg_protocol::StateView::for_player(engine.state(), decision.player),
        })
        .to_string(),
    )
}

/// Counts `decision` when a player would be asked it.
fn asked(engine: &Engine, decision: &Decision, count: &mut Count) {
    if sole_answer(engine.state(), decision).is_some() {
        return;
    }
    let Some((kind, mut words)) = shown(&decision.kind) else {
        return;
    };
    let asking = AskingView::in_game(engine, decision.player, decision);
    if let Some(question) = asking.as_ref().and_then(|asking| asking.question.clone()) {
        words = question;
    }
    let name = asking.as_ref().map_or("?", |asking| asking.name.as_str());
    count.add(&format!("question: {kind}"), || {
        generic(kind, &words).then(|| format!("{name}\t{words}"))
    });
    if let DecisionKind::ChooseReplacement(options) = &decision.kind {
        count.add("results: Replacement", || {
            options
                .candidates
                .iter()
                .any(|one| one.result.is_empty())
                .then(|| words.clone())
        });
    }
    if kind == "OrderTriggers" || kind == "Replacement" {
        return;
    }
    let foreign = asking.as_ref().is_some_and(|asking| asking.foreign);
    count.add(&format!("text: {kind}"), || {
        asking
            .as_ref()
            .is_none_or(|asking| asking.text.is_none())
            .then(|| format!("{name}\t{words}"))
    });
    count.add(&format!("clause: {kind}"), || {
        (!foreign && asking.as_ref().is_none_or(|asking| asking.clause.is_none())).then(|| {
            format!(
                "{name}\t{words}\t{}",
                asking
                    .as_ref()
                    .and_then(|a| a.text.clone())
                    .unwrap_or_default()
            )
        })
    });
}

/// The kind and the words of a question as the table shows them.
fn shown(kind: &DecisionKind) -> Option<(&'static str, String)> {
    Some(match kind {
        DecisionKind::YesNo(options) => ("YesNo", options.text.clone()),
        DecisionKind::ChooseTargets(options) => ("Targets", format!("Choose {}", options.wording)),
        DecisionKind::ChooseMode(options) => (
            "Mode",
            options
                .modes
                .iter()
                .map(|mode| {
                    mode.label
                        .clone()
                        .unwrap_or_else(|| format!("Mode {}", mode.index + 1))
                })
                .collect::<Vec<_>>()
                .join(" | "),
        ),
        DecisionKind::ChooseNumber(options) => ("Number", options.text.clone()),
        DecisionKind::ChooseName(options) => ("Name", options.text.clone()),
        DecisionKind::DivideAmount(options) => ("Divide", options.text.clone()),
        DecisionKind::RemoveCounters(options) => ("Counters", options.text.clone()),
        DecisionKind::ChooseCards(options) => ("Cards", options.text.clone()),
        DecisionKind::OrderCards(options) => ("OrderCards", options.text.clone()),
        DecisionKind::Scry(options) => ("Scry", options.text.clone()),
        DecisionKind::ChooseOption(options) => ("Option", options.text.clone()),
        DecisionKind::ChooseCosts(options) => (
            "Costs",
            options
                .optional
                .iter()
                .map(|cost| cost.label.clone())
                .collect::<Vec<_>>()
                .join(" | "),
        ),
        DecisionKind::ChooseReplacement(options) => (
            "Replacement",
            options
                .candidates
                .iter()
                .map(|one| one.text.clone())
                .collect::<Vec<_>>()
                .join(" | "),
        ),
        DecisionKind::OrderTriggers(options) => (
            "OrderTriggers",
            options
                .triggers
                .iter()
                .map(|one| one.text.clone())
                .collect::<Vec<_>>()
                .join(" | "),
        ),
        _ => return None,
    })
}

/// Whether `words` say no more than that something is chosen.
fn generic(kind: &str, words: &str) -> bool {
    let list = || words.split(" | ").any(|line| line.trim().is_empty());
    let bare = words.trim().trim_end_matches('.');
    match kind {
        "Mode" => words.split(" | ").any(|line| line.starts_with("Mode ")) || list(),
        "Costs" | "Replacement" | "OrderTriggers" => list(),
        "Targets" => bare.starts_with("Choose ") && !bare.contains(" new target"),
        "Cards" | "Option" | "Number" | "Divide" => {
            bare.is_empty()
                || (bare.starts_with("Choose ")
                    && ![
                        " to ", " for ", " as ", ";", " that ", "color", "player", "opponent",
                        "type", "name",
                    ]
                    .iter()
                    .any(|purpose| bare.contains(purpose)))
        }
        _ => bare.is_empty(),
    }
}
