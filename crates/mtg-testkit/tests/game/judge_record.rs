//! Goal: the record a judge reads (`examples/judge_record`) says everything that happens: whole games of fixed seeds
//! between every family of decks leave no event, ability or question without words and no mark of code in the text; the
//! triggers no line of a card words are told by their keyword; an optional effect is told by its clause; a mana ability
//! is never told as on the stack; a folder of plain lists plays as built decks do, with what the engine does not play
//! and what has no record named in the head; and what changed an amount of damage, what made an ability trigger again and
//! what a missing target has to be are named.
#![allow(clippy::unwrap_used, clippy::expect_used)]

// The test plays frozen tables, so the example's own picks stay unused here.
#[allow(dead_code)]
#[path = "../../examples/judge_record/record/mod.rs"]
mod record;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use mtg_core::ids::PlayerId;
use mtg_engine::abilities::AbilityRef;
use mtg_engine::ability_reader::ability;
use mtg_engine::choose::YesNoChoice;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::{Engine, mana_announced};
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::cards::{forest, island, mountain, plains, swamp};
use mtg_testkit::corpus::card;
use mtg_testkit::{Scenario, ready};
use record::decks::{self, Deck};
use record::words::Scribe;
use record::{Table, lists, play};
use rstest::rstest;

/// Marks that only the debug form of a value has.
const CODE: [&str; 9] = [
    "Id(",
    " { ",
    "Some(",
    "None",
    "::",
    "([",
    "Selector",
    "ObjectRef",
    "?#",
];

/// The lines of a protocol that show code in place of words. The words of cards, in quotes, may say anything.
fn code(protocol: &str) -> Vec<String> {
    let bare = |line: &str| {
        let mut out = String::new();
        let mut depth = 0_usize;
        for c in line.chars() {
            match c {
                '“' => depth += 1,
                '”' => depth = depth.saturating_sub(1),
                c if depth == 0 => out.push(c),
                _ => {}
            }
        }
        out
    };
    protocol
        .lines()
        .filter(|line| {
            let line = bare(line);
            CODE.iter().any(|mark| line.contains(mark))
        })
        .map(str::to_owned)
        .collect()
}

/// The decks of one game of each family as `judge_record --names` prints them: precons (1), real lists (10), built decks
/// (18), the six kinds of the second round (25 to 30), a duel (73), a Two-Headed Giant (81) and decks shaped as precons
/// (89). They are kept, so that a new card in the repository changes no game.
const TABLES: &str = include_str!("../fixtures/judge_tables.tsv");

/// The tables of the fixture and the plain lists; no other card is made ready.
static DECKS: LazyLock<(Vec<Table>, Vec<Deck>)> = LazyLock::new(|| {
    let mut tables: BTreeMap<usize, Table> = BTreeMap::new();
    for line in TABLES.lines() {
        let cells: Vec<&str> = line.split('\t').collect();
        let number: usize = cells[0].parse().unwrap();
        let table = tables.entry(number).or_insert_with(|| Table {
            number,
            decks: Vec::new(),
            house: record::house_rules(number),
            draws: cells[1] == "true",
        });
        let cards = cells[4].split('|').flat_map(|card| {
            let (count, name) = card
                .split_once("× ")
                .and_then(|(count, name)| Some((count.parse().ok()?, name)))
                .unwrap_or((1, card));
            std::iter::repeat_n(name.to_owned(), count)
        });
        table.decks.push(Deck {
            name: cells[2].to_owned(),
            commanders: cells[3].split('|').map(str::to_owned).collect(),
            cards: cards.collect(),
            replaced: Vec::new(),
            notes: Vec::new(),
        });
    }
    let folder = folder();
    let listed = plain_lists(&folder);
    let dealt = tables.values().flat_map(|table| &table.decks);
    let names = dealt.flat_map(|deck| deck.commanders.iter().chain(&deck.cards).cloned());
    decks::ask_for(names.chain(listed).collect());
    let lists = lists::folder(&folder).unwrap();
    (tables.into_values().collect(), lists)
});

#[rstest]
#[case::precons(1)]
#[case::real_lists(10)]
#[case::built_decks(18)]
#[case::second_round_a(25)]
#[case::second_round_b(26)]
#[case::second_round_c(27)]
#[case::second_round_d(28)]
#[case::second_round_e(29)]
#[case::second_round_f(30)]
#[case::duel(73)]
#[case::two_headed_giant(81)]
#[case::shaped_as_precons(89)]
fn whole_games_of_every_family_leave_nothing_without_words(#[case] number: usize) {
    let game = DECKS.0.iter().find(|table| table.number == number).unwrap();
    let told = play(game, u32::MAX, Level::Easy);
    assert!(!told.end.contains("REFUSED"), "{}", told.end);
    assert!(!told.end.contains("PANIC"), "{}", told.end);
    let found: Vec<String> = told
        .gaps
        .into_iter()
        .chain(code(&told.protocol))
        .take(40)
        .collect();
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The names of the variants of `kind` in a source of the engine.
fn variants(source: &str, kind: &str) -> Vec<String> {
    let begin = format!("pub enum {kind} {{");
    source
        .split_once(&begin)
        .unwrap()
        .1
        .lines()
        .take_while(|line| *line != "}")
        .filter_map(|line| {
            let line = line.strip_prefix("    ")?;
            line.starts_with(char::is_uppercase)
                .then(|| line.split(['(', '{', ',', ' ']).next().unwrap().to_owned())
        })
        .collect()
}

#[test]
fn every_event_of_the_engine_is_told_or_left_out_on_purpose() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let engine = std::fs::read_to_string(root.join("../mtg-engine/src/events.rs")).unwrap();
    let words: String = ["words.rs", "words/changes.rs", "words/events.rs"]
        .iter()
        .map(|file| {
            let file = root.join("examples/judge_record/record").join(file);
            std::fs::read_to_string(file).unwrap()
        })
        .collect();
    let named: BTreeSet<&str> = words
        .split("Event::")
        .skip(1)
        .filter_map(|rest| rest.split(|c: char| !c.is_alphanumeric()).next())
        .collect();
    let events = variants(&engine, "Event");
    assert!(events.len() > 150, "{events:?}");
    let missing: Vec<&String> = events
        .iter()
        .filter(|event| !named.contains(event.as_str()))
        .collect();
    assert_eq!(missing, Vec::<&String>::new());
}

/// The first mana ability among those that are announced at priority.
fn announced(engine: &Engine, abilities: &[AbilityRef]) -> Option<AbilityRef> {
    let is_mana = |address: &&AbilityRef| {
        ability(engine.state(), **address).is_some_and(|rules| mana_announced(&rules))
    };
    abilities.iter().find(is_mana).copied()
}

#[rstest]
#[case::sacrifice("Skirk Prospector")]
#[case::tap_another("Holdout Settlement")]
#[case::exile("Food Chain")]
#[case::roll("Vexing Puzzlebox")]
#[case::discard("Skirge Familiar")]
fn a_mana_ability_is_never_told_as_on_the_stack(#[case] name: &str) {
    let protocol = told(name, "Grizzly Bears");
    let lines = || protocol.lines().filter(|line| line.contains(name));
    assert!(
        lines().any(|line| line.contains("mana ability of") && line.contains("without the stack")),
        "{protocol}"
    );
    let stacked = |line: &str| line.contains("stack ← activated ability");
    assert!(!lines().any(stacked), "{protocol}");
}

/// With one in play and one in the graveyard, an ability that works in the graveyard alone is told of the card there, by its
/// zone, and not of the one in play (CR 113.6).
#[rstest]
#[case::with_a_cost("Metalwork Colossus")]
#[case::with_mana("Reassembling Skeleton")]
#[case::to_the_hand("Sanitarium Skeleton")]
fn an_ability_of_another_zone_is_told_of_the_card_there_alone(#[case] name: &str) {
    let mut engine = Scenario::new(2)
        .battlefield(0, [ready(card(name).unwrap())])
        .graveyard(0, [card(name).unwrap()])
        .build()
        .unwrap();
    while !engine.state().turn().step().is_main() {
        engine
            .apply(Answer::Priority(PriorityAction::Pass))
            .unwrap();
    }
    let decision = engine.decision().cloned().unwrap();
    let mut scribe = Scribe::new(String::new());
    scribe.decision(&engine, &decision, &Answer::Priority(PriorityAction::Pass));
    let protocol = scribe.finish("").0;
    let told = protocol.split("not usable: ").nth(1).unwrap_or_default();
    assert!(
        told.starts_with(name)
            && told.contains(" on the P0 graveyard (")
            && !told.contains(" on the battlefield ("),
        "{protocol}"
    );
}

/// The protocol of the first turns of a game in which seat 0 holds `name` with lands of every color, takes every "may",
/// and draws `next`.
///
/// It announces every mana ability it is offered at priority too.
fn told(name: &str, next: &str) -> String {
    let lands = [plains(), island(), swamp(), mountain(), forest()];
    let mut scenario = Scenario::new(2)
        .hand(0, [card(name).unwrap()])
        .battlefield(0, lands.iter().cycle().take(10).cloned().map(ready))
        .battlefield(1, [ready(card("Grizzly Bears").unwrap())]);
    for seat in 0..2 {
        scenario = scenario.library(
            seat,
            (0..12).map(|at| card(if at % 2 == 0 { next } else { "Forest" }).unwrap()),
        );
    }
    let mut engine = scenario.build().unwrap();
    let mut brains: Vec<_> = (0..2)
        .map(|seat| brain(Level::Normal, 1, PlayerId::from_index(seat), false))
        .collect();
    let mut scribe = Scribe::new(String::new());
    while let Some(decision) = engine.decision().cloned() {
        if engine.state().turn().number() > 4 {
            break;
        }
        let answer = match &decision.kind {
            DecisionKind::YesNo(options) if !options.only_no => Answer::YesNo(YesNoChoice(true)),
            DecisionKind::Priority(options) if announced(&engine, &options.abilities).is_some() => {
                let ability = announced(&engine, &options.abilities).unwrap();
                Answer::Priority(PriorityAction::Activate(ability))
            }
            _ => brains[decision.player.index()].choose(&decision, Some(&engine)),
        };
        scribe.decision(&engine, &decision, &answer);
        let events = engine.apply(answer).unwrap();
        scribe.events(&engine, &events);
    }
    assert_eq!(scribe.gaps(), BTreeSet::new(), "{name}");
    let protocol = scribe.finish("").0;
    assert_eq!(code(&protocol), Vec::<String>::new(), "{name}");
    protocol
}

#[rstest]
#[case::hideaway("Watcher for Tomorrow", "Grizzly Bears", &["TRIGGERS: Watcher for Tomorrow", "“hideaway 4: Look at the top four cards"])]
#[case::hideaway_of_a_land("Mosswort Bridge", "Grizzly Bears", &["TRIGGERS: Mosswort Bridge", "“hideaway 4: Look at the top four cards"])]
#[case::partner_with("Rocksteady, Mutant Marauder", "Bebop, Skull & Crossbones", &["TRIGGERS: Rocksteady", "Target player may put", "yes-no"])]
#[case::cascade("Bloodbraid Elf", "Grizzly Bears", &["TRIGGERS: Bloodbraid Elf", "“cascade: Exile cards from the top"])]
#[case::scry("Faerie Seer", "Grizzly Bears", &["TRIGGERS: Faerie Seer", "scry 2", "scries: on top"])]
#[case::may("Affectionate Indrik", "Grizzly Bears", &["yes-no for Affectionate Indrik", "fight"])]
#[case::may_draw("Arboreal Grazer", "Grizzly Bears", &["yes-no for Arboreal Grazer", "land"])]
#[case::later("Flickerwisp", "Grizzly Bears", &["sets up a delayed trigger (once): “its text: When this creature enters, exile another target permanent. Return that card", "[about ", "TRIGGERS (delayed): Flickerwisp"])]
#[case::at_the_end_of_combat("Mirage Phalanx", "Grizzly Bears", &["“At end of combat, exile "])]
#[case::nothing_to_do("Samwise the Stouthearted", "Grizzly Bears", &["no target chosen"])]
#[case::the_ring("Samwise the Stouthearted", "Grizzly Bears", &["RING-BEARER (level 1"])]
fn a_trigger_and_an_optional_effect_are_told_in_words(
    #[case] name: &str,
    #[case] next: &str,
    #[case] words: &[&str],
) {
    let protocol = told(name, next);
    for words in words {
        assert!(protocol.contains(words), "{name}: {words}\n{protocol}");
    }
}

/// A folder of this run's own outside the repository.
fn folder() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("judge-lists-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The lists of the repository's own decks as a person writes them, the commander and then the cards; the names of all.
fn plain_lists(to: &Path) -> Vec<String> {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/decks");
    let mut names = Vec::new();
    for (at, name) in [
        "owner",
        "precon_calling_all_angels",
        "precon_tramplesaurus_rex",
        "precon_wretched_ranks",
    ]
    .iter()
    .enumerate()
    {
        let text = std::fs::read_to_string(from.join(format!("{name}.arena.txt"))).unwrap();
        let mut lines: Vec<String> = text
            .lines()
            .filter(|line| !line.is_empty() && *line != "Commander" && *line != "Deck")
            .map(str::to_owned)
            .collect();
        if at == 1 {
            // A card nobody printed and one written without its capitals.
            "1 Zyxgrub the Unprinted".clone_into(&mut lines[1]);
            lines[0] = lines[0].to_lowercase();
        }
        if at == 2 {
            // Bare names: a count is written only for the cards of which there are more.
            for line in &mut lines {
                if let Some(bare) = line.strip_prefix("1 ") {
                    *line = bare.to_owned();
                }
            }
        }
        names.extend(lines.iter().map(|line| match line.split_once(' ') {
            Some((count, name)) if count.parse::<u32>().is_ok() => name.to_owned(),
            _ => line.clone(),
        }));
        std::fs::write(to.join(format!("{name}.txt")), lines.join("\n")).unwrap();
    }
    names
}

#[test]
fn a_folder_of_plain_lists_is_played_and_its_head_names_what_is_not() {
    let decks = &DECKS.1;
    assert_eq!(decks.len(), 4);
    for deck in decks {
        assert_eq!(deck.commanders.len(), 1, "{}", deck.name);
        assert_eq!(
            deck.commanders.len() + deck.cards.len(),
            100,
            "{}",
            deck.name
        );
    }
    let table = &record::of_lists(decks, 4, 1)[0];
    let told = play(table, 4, Level::Easy);
    let head = told.protocol.split("== TURN").next().unwrap();
    for deck in decks {
        assert!(head.contains(&format!("{} — commander {}", deck.name, deck.commanders[0])));
        for name in deck.commanders.iter().chain(&deck.cards) {
            assert!(
                !decks::by_hand(name) || head.contains(name.as_str()),
                "{name} is not played automatically and not named:\n{head}"
            );
        }
    }
    assert!(head.contains("Zyxgrub the Unprinted"), "{head}");
    assert!(!head.contains("line 1"), "{head}");
    assert!(
        told.end.starts_with("stopped after turn 4,"),
        "{}",
        told.end
    );
    assert_eq!(told.gaps, BTreeSet::new());
    assert_eq!(code(&told.protocol), Vec::<String>::new());
}

/// Decks that are a name alone.
fn blank(count: usize) -> Vec<Deck> {
    let deck = |at: usize| Deck {
        name: at.to_string(),
        commanders: Vec::new(),
        cards: Vec::new(),
        replaced: Vec::new(),
        notes: Vec::new(),
    };
    (0..count).map(deck).collect()
}

#[rstest]
#[case::each_kind_after_the_other(12, "pod*3,giant*2,duel*2", &[(4, false), (4, false), (4, false), (4, true), (4, true), (2, false), (2, false)])]
#[case::one_of_a_kind(4, "duel,giant", &[(2, false), (4, true)])]
#[case::no_team_without_four(3, "giant*2", &[(3, false), (3, false)])]
fn games_of_each_kind_are_dealt_from_one_pile(
    #[case] decks: usize,
    #[case] kinds: &str,
    #[case] seated: &[(usize, bool)],
) {
    let tables = record::of_kinds(&blank(decks), &lists::kinds(kinds).unwrap(), 301);
    let sizes: Vec<(usize, bool)> = tables
        .iter()
        .map(|table| (table.decks.len(), table.house.teams.is_some()))
        .collect();
    assert_eq!(sizes, seated);
    assert_eq!(tables[0].number, 301);
    let mut pile: Vec<&String> = Vec::new();
    for deck in tables.iter().flat_map(|table| &table.decks) {
        if pile.len() == decks {
            pile.clear();
        }
        assert!(!pile.contains(&&deck.name) || decks < 4, "{}", deck.name);
        pile.push(&deck.name);
    }
}

#[rstest]
#[case("team*2")]
#[case("pod*many")]
fn a_kind_no_table_has_is_refused(#[case] kinds: &str) {
    assert!(lists::kinds(kinds).is_err());
}

#[rstest]
#[case::two_at_a_table_of_four(2, 4, 3, &[2, 2, 2])]
#[case::one_deck(1, 4, 2, &[1, 1])]
#[case::a_last_table_filled_up(5, 4, 4, &[4, 4, 4, 4])]
#[case::duels(6, 2, 3, &[2, 2, 2])]
fn every_deck_plays_before_one_plays_again(
    #[case] decks: usize,
    #[case] seats: usize,
    #[case] count: usize,
    #[case] seated: &[usize],
) {
    let decks = blank(decks);
    let tables = lists::tables(&decks, seats, count);
    let sizes: Vec<usize> = tables.iter().map(Vec::len).collect();
    assert_eq!(sizes, seated);
    for table in &tables {
        let names: BTreeSet<&String> = table.iter().map(|deck| &deck.name).collect();
        assert_eq!(names.len(), table.len(), "a deck sits twice at a table");
    }
    let first: BTreeSet<&String> = tables
        .iter()
        .take(decks.len().div_ceil(seats))
        .flatten()
        .map(|deck| &deck.name)
        .collect();
    assert_eq!(first.len(), decks.len());
}

#[test]
fn decks_people_built_stay_outside_the_repository() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(lists::in_repository(root));
    assert!(lists::in_repository(&root.join("a folder/yet to be made")));
    assert!(!lists::in_repository(
        &std::env::temp_dir().join("a folder/yet to be made")
    ));
}

/// What the scribe writes when `cards` stand on the first seat's board, `theirs` on the other's, and the first seat casts
/// `spell` with its first legal answers.
fn told_beside(cards: &[&str], theirs: &[&str], spell: &str) -> String {
    let lands = [plains(), island(), swamp(), mountain(), forest()];
    let on = |names: &[&str]| -> Vec<_> {
        (names.iter())
            .map(|name| ready(card(name).unwrap()))
            .collect()
    };
    let mut engine = Scenario::new(2)
        .hand(0, [card(spell).unwrap()])
        .battlefield(0, lands.iter().cycle().take(10).cloned().map(ready))
        .battlefield(0, on(cards))
        .battlefield(1, on(theirs))
        .library(0, (0..12).map(|_| forest()))
        .library(1, (0..12).map(|_| forest()))
        .build()
        .unwrap();
    let mut brains: Vec<_> = (0..2)
        .map(|seat| brain(Level::Normal, 1, PlayerId::from_index(seat), false))
        .collect();
    let mut scribe = Scribe::new(String::new());
    while let Some(decision) = engine.decision().cloned() {
        if engine.state().turn().number() > 2 {
            break;
        }
        let answer = brains[decision.player.index()].choose(&decision, Some(&engine));
        scribe.decision(&engine, &decision, &answer);
        let events = engine.apply(answer).unwrap();
        scribe.events(&engine, &events);
    }
    scribe.finish("").0
}

#[rstest]
#[case::doubled(&["Furnace of Rath"], &[], "Lightning Bolt", &["deals 6 damage", "(3 before Furnace of Rath"], &[])]
#[case::tripled(&["Fiery Emancipation"], &[], "Lightning Bolt", &["deals 9 damage", "(3 before Fiery Emancipation"], &[])]
#[case::more(&["Torbran, Thane of Red Fell"], &[], "Lightning Bolt", &["(3 before Torbran"], &[])]
#[case::not_theirs(&[], &["Fiery Emancipation", "Grizzly Bears"], "Lightning Bolt", &["deals 3 damage"], &["before Fiery"])]
#[case::no_effect(&[], &["Grizzly Bears"], "Lightning Bolt", &["deals 3 damage"], &["before"])]
#[case::triggers_again(&["Yarok, the Desecrated"], &[], "Gray Merchant of Asphodel", &["(once more, by Yarok"], &[])]
#[case::twice_more(
    &["Yarok, the Desecrated", "Panharmonicon"],
    &[],
    "Gray Merchant of Asphodel",
    &["(once more, by "],
    &[]
)]
#[case::not_for_them(&[], &["Yarok, the Desecrated"], "Gray Merchant of Asphodel", &["TRIGGERS: Gray"], &["once more"])]
#[case::nothing_to_aim_at(&[], &[], "Ravenous Chupacabra", &["nothing is a legal “target creature an opponent controls”"], &[])]
#[case::something_to_aim_at(&[], &["Grizzly Bears"], "Ravenous Chupacabra", &["targets [Grizzly Bears"], &["nothing is a legal"])]
#[case::a_spell_without_target(&[], &[], "Needle Drop", &["was dealt damage this turn"], &[])]
fn what_stands_behind_a_number_a_trigger_and_a_missing_target_is_told(
    #[case] cards: &[&str],
    #[case] theirs: &[&str],
    #[case] spell: &str,
    #[case] words: &[&str],
    #[case] never: &[&str],
) {
    let protocol = told_beside(cards, theirs, spell);
    for words in words {
        assert!(protocol.contains(words), "{words}\n{protocol}");
    }
    for words in never {
        assert!(!protocol.contains(words), "{words}\n{protocol}");
    }
}
