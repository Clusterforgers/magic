//! Every Commander precon of the local card data (`MTG_CACHE_DIR`, as `mtg-cli fetch` fills it), its cards assembled as
//! the server does: the rules files, else what the compiler writes, else the drafts of `mtg-cli`. The lists and the
//! records of their cards are kept in `target/precons.jsonl` after the first run.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use flate2::read::MultiGzDecoder;
use mtg_cards::card::Card;
use mtg_cards::draft::{DraftRules, ReadState};
use mtg_cards::generated::{Generation, generate};
use mtg_cards::load::{GeneratedRules, Library};
use mtg_cards::support::{Support, read_hash};
use mtg_cards::{CardDefinition, PrintedCard, PrintedFace, builtin};
use mtg_core::card::CardType;
use mtg_engine::GameSetup;
use mtg_engine::format::Commander;
use mtg_engine::rng::GameRng;
use mtg_import::mtgjson::{PreconCard, parse_deck};
use mtg_import::scryfall::{CardRecord, cards_jsonl};
use mtg_testkit::corpus::printed_card;
use serde_json::{Value, json};

/// A precon as a game plays it.
pub struct Precon {
    pub name: String,
    pub code: String,
    pub commanders: Vec<Arc<CardDefinition>>,
    pub cards: Vec<Arc<CardDefinition>>,
    /// The cards the engine leaves to the table, whole or in part.
    pub by_hand: Vec<String>,
}

/// A precon's list: each card's name, oracle id and copies.
struct List {
    name: String,
    code: String,
    commanders: Vec<(String, String, u64)>,
    cards: Vec<(String, String, u64)>,
}

/// The lists, the rules and the printed cards they need; cards are assembled when a table first asks for them.
struct Pool {
    lists: Vec<List>,
    printed: HashMap<String, PrintedCard>,
    library: Library,
    made: Mutex<HashMap<String, (Arc<CardDefinition>, Support)>>,
}

/// The files of `dir` whose name `takes`, by name.
fn files(dir: &Path, takes: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| takes(&path.file_name().unwrap().to_string_lossy()))
        .collect();
    files.sort();
    files
}

/// The kept file of the lists and records, written from the card data first when it is missing.
fn kept() -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/precons.jsonl");
    if path.exists() {
        return path;
    }
    let cache = std::env::var_os("MTG_CACHE_DIR").map_or_else(
        || PathBuf::from(std::env::var_os("HOME").unwrap()).join(".cache/mtg-cli"),
        PathBuf::from,
    );
    let mut wanted: BTreeSet<String> = BTreeSet::new();
    let mut lists = Vec::new();
    for file in files(&cache.join("mtgjson/decks"), |name| name.ends_with(".json")) {
        let deck = parse_deck(File::open(file).unwrap()).unwrap();
        if deck.commander.is_empty() {
            continue;
        }
        let mut row = |cards: &[PreconCard]| {
            let rows: Vec<Value> = cards
                .iter()
                .map(|card| {
                    let id = card.oracle_id.as_ref().map_or_default(ToString::to_string);
                    wanted.insert(id.clone());
                    json!([card.name, id, card.count])
                })
                .collect();
            rows
        };
        let (commanders, cards) = (row(&deck.commander), row(&deck.main_board));
        lists.push(
            json!({"name": deck.name, "code": deck.code, "commanders": commanders, "cards": cards}),
        );
    }
    let bulks = files(&cache.join("scryfall"), |name| {
        name.starts_with("oracle-cards")
    });
    let bulk =
        MultiGzDecoder::new(File::open(bulks.last().expect("no oracle-cards file")).unwrap());
    let mut names = BTreeSet::new();
    let mut lines = Vec::new();
    for line in BufReader::new(bulk).lines() {
        let line = line.unwrap();
        let Some(record) = record(&line) else {
            continue;
        };
        names.extend(record.faces().map(|face| face.name.to_lowercase()));
        names.insert(record.name.to_lowercase());
        if wanted.contains(&record.oracle_id.to_string()) {
            lines.push(line);
        }
    }
    let mut out = File::create(path.with_extension("new")).unwrap();
    writeln!(out, "{}", json!({"lists": lists, "names": names})).unwrap();
    for line in lines {
        writeln!(out, "{line}").unwrap();
    }
    std::fs::rename(path.with_extension("new"), &path).unwrap();
    path
}

/// The card record of a line of the bulk file.
fn record(line: &str) -> Option<CardRecord> {
    cards_jsonl(line.as_bytes()).next()?.ok()
}

/// The drafts of the cards in `printed`, trusted as the server trusts them before any read.
fn drafts(printed: &HashMap<String, PrintedCard>) -> Vec<DraftRules> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cli/drafts");
    let mut rows = Vec::new();
    for path in files(&dir, |name| name.ends_with(".json")) {
        let text = std::fs::read_to_string(&path).unwrap();
        let card: Card = serde_json::from_str(&text).unwrap();
        let Some(printed) = printed.get(&card.oracle_id) else {
            continue;
        };
        let meta = std::fs::read_to_string(dir.join("meta").join(path.file_name().unwrap()))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .unwrap_or_default();
        let is = |key: &str| meta[key].as_bool().unwrap_or(false);
        let forge = meta["source"] == "forge" && is("oracle_matches") && !is("differs");
        rows.push(DraftRules {
            oracle_id: card.oracle_id.clone(),
            read_hash: read_hash(printed, &card),
            rules: serde_json::from_str(&text).unwrap(),
            read: if forge {
                ReadState::Approved
            } else {
                ReadState::Pending
            },
            forge,
            proof: serde_json::from_value(meta["proof"].clone()).ok(),
            differs: is("differs"),
        });
    }
    rows
}

fn read() -> Pool {
    let mut lines = BufReader::new(File::open(kept()).unwrap()).lines();
    let head: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    let rows = |list: &Value| -> Vec<(String, String, u64)> {
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        list.as_array()
            .unwrap()
            .iter()
            .map(|card| (text(&card[0]), text(&card[1]), card[2].as_u64().unwrap()))
            .collect()
    };
    let lists = head["lists"]
        .as_array()
        .unwrap()
        .iter()
        .map(|list| List {
            name: list["name"].as_str().unwrap().to_owned(),
            code: list["code"].as_str().unwrap().to_owned(),
            commanders: rows(&list["commanders"]),
            cards: rows(&list["cards"]),
        })
        .collect();
    let names: BTreeSet<String> = serde_json::from_value(head["names"].clone()).unwrap();
    let printed: HashMap<String, PrintedCard> = lines
        .filter_map(|line| record(&line.unwrap()))
        .map(|record| (record.oracle_id.to_string(), printed_card(&record)))
        .collect();
    let library = builtin::library().unwrap();
    let mut generated: BTreeMap<&str, GeneratedRules> = BTreeMap::new();
    for (id, card) in &printed {
        if library.card(id).is_none()
            && let Generation::Rules(rules) = generate(card, library, &names)
        {
            let rules = serde_json::to_value(&*rules).unwrap();
            generated.insert(
                id,
                GeneratedRules {
                    oracle_id: id.clone(),
                    rules,
                },
            );
        }
    }
    let generated: Vec<GeneratedRules> = generated.into_values().collect();
    let (library, _) = library.with_generated(&generated);
    let (library, _) = library.with_drafts(&drafts(&printed));
    Pool {
        lists,
        printed,
        library,
        made: Mutex::new(HashMap::new()),
    }
}

fn pool() -> &'static Pool {
    static POOL: OnceLock<Pool> = OnceLock::new();
    POOL.get_or_init(read)
}

/// How many precons there are.
pub fn count() -> usize {
    pool().lists.len()
}

/// The `at`th precon by file name.
pub fn precon(at: usize) -> Precon {
    let pool = pool();
    let list = &pool.lists[at];
    let caps = mtg_engine::caps();
    let mut by_hand = Vec::new();
    let mut take = |cards: &[(String, String, u64)]| {
        let mut out = Vec::new();
        for (name, id, copies) in cards {
            let Some(printed) = pool.printed.get(id) else {
                by_hand.push(format!("{name} (no record)"));
                continue;
            };
            let held = pool.made.lock().unwrap().get(id).cloned();
            let (definition, support) = held.unwrap_or_else(|| {
                let assembled = pool.library.assemble(printed, &caps);
                let made = (Arc::new(assembled.definition), assembled.support.support);
                pool.made.lock().unwrap().insert(id.clone(), made.clone());
                made
            });
            if matches!(
                support,
                Support::Manual | Support::Partial | Support::Stale | Support::Unplayable
            ) {
                by_hand.push(format!("{name} ({support:?})"));
            }
            out.extend((0..*copies).map(|_| Arc::clone(&definition)));
        }
        out
    };
    let (commanders, cards) = (take(&list.commanders), take(&list.cards));
    Precon {
        name: list.name.clone(),
        code: list.code.clone(),
        commanders,
        cards,
        by_hand,
    }
}

/// Which precons sit at the table of `seed`: a round of consecutive seeds deals every precon once before the next.
pub fn seats(seed: u64, seats: usize) -> Vec<usize> {
    let decks = count();
    let tables = (decks / seats) as u64;
    let mut order: Vec<usize> = (0..decks).collect();
    let mut rng = GameRng::substream(seed / tables, 20_600);
    rng.shuffle(&mut order);
    let first = (seed % tables) as usize * seats;
    order[first..first + seats].to_vec()
}

/// The kinds of card a table can be given more of, by the variable that says how many each deck gets.
const KINDS: [&str; 11] = [
    "WALKERS", "CROWNS", "STORES", "LEAVES", "STURDY", "TURNS", "TRUCES", "STAGES", "OPENERS",
    "TOPS", "AGAINS",
];

/// Whether `card` is of `KINDS[kind]`: a planeswalker; one that makes a monarch, gives the initiative or an emblem; one
/// that gives energy or experience or is used from the graveyard; a creature that leaves something when it dies; one that
/// makes creatures deal damage by their toughness; one that gives an extra turn; one that offers something for the attack
/// at its controller; one that grows by levels, charge or a state of its own or does something at a step to come; one that
/// lets cards be cast from elsewhere; one that puts a card on top or takes one back; one that gives a second combat or
/// goads.
fn is_kind(card: &PrintedCard, kind: usize) -> bool {
    let says = |words: &[&str]| {
        let mut texts = card.faces.iter().map(|face| face.oracle_text.as_str());
        texts.any(|text| words.iter().any(|word| text.contains(word)))
    };
    let has = |words: &[&str]| {
        card.keywords
            .iter()
            .any(|word| words.contains(&word.as_str()))
    };
    match KINDS[kind] {
        "WALKERS" => {
            let front = card.faces.first();
            front.is_some_and(|face| face.type_line.contains("Planeswalker"))
        }
        "CROWNS" => says(&[
            "become the monarch",
            "becomes the monarch",
            "take the initiative",
            "an emblem",
        ]),
        "LEAVES" => {
            let creature = |face: &PrintedFace| face.type_line.contains("Creature");
            let dies = card.faces.iter().any(|face| {
                let first = face.name.split(',').next().unwrap_or_default();
                let names = [face.name.as_str(), first, "this creature"];
                creature(face)
                    && names
                        .iter()
                        .any(|name| face.oracle_text.contains(&format!("When {name} dies")))
            });
            dies || has(&["Undying", "Persist", "Afterlife"])
        }
        "STURDY" => says(&["damage equal to its toughness"]),
        "TURNS" => says(&["extra turn after this one"]),
        "STAGES" => {
            has(&["Station"])
                || says(&[
                    "Level 2",
                    "harnessed",
                    "To solve",
                    "quest counters on",
                    "at the beginning of the next end step",
                    "at the beginning of the next turn's upkeep",
                    "You control target",
                ])
        }
        "OPENERS" => says(&[
            "Until end of turn, you may cast",
            "Until end of turn, you may play",
            "you may play that card this turn",
            "you may play those cards this turn",
            "you may cast that card this turn",
            "You may cast that card",
        ]),
        "TOPS" => says(&[
            "then shuffle and put that card on top",
            "put that card on top",
            "put them back in any order",
            "from your graveyard to your hand",
        ]),
        "AGAINS" => says(&["additional combat phase", "Goad ", "goad "]),
        "TRUCES" => says(&[
            "does can't attack you",
            "If they do, that player can't attack you",
            "creatures that player controls can't attack you",
        ]),
        _ => {
            says(&["you get {E}", "an experience counter"])
                || has(&[
                    "Flashback",
                    "Escape",
                    "Unearth",
                    "Disturb",
                    "Jump-start",
                    "Retrace",
                ])
                || has(&["Embalm", "Eternalize", "Encore", "Scavenge"])
        }
    }
}

/// The cards of `KINDS[kind]` in all the precons that the engine plays whole, by oracle id.
fn of_kind(kind: usize) -> &'static Vec<Arc<CardDefinition>> {
    static FOUND: [OnceLock<Vec<Arc<CardDefinition>>>; KINDS.len()] =
        [const { OnceLock::new() }; KINDS.len()];
    FOUND[kind].get_or_init(|| {
        let (pool, caps) = (pool(), mtg_engine::caps());
        let named = |card: &PrintedCard| is_kind(card, kind);
        let printed: BTreeMap<_, _> = pool.printed.iter().filter(|(_, c)| named(c)).collect();
        printed
            .into_values()
            .map(|card| pool.library.assemble(card, &caps))
            .filter(|made| {
                let support = made.support.support;
                !matches!(
                    support,
                    Support::Manual | Support::Partial | Support::Stale | Support::Unplayable
                )
            })
            .map(|made| Arc::new(made.definition))
            .collect()
    })
}

/// `deck` with up to `count` of its spells that are no creatures swapped for cards of `KINDS[kind]` in its colours, drawn
/// by `seed` from those of all the precons: tables where such a card is often there.
fn with_kind(mut deck: Precon, kind: usize, count: usize, seed: u64) -> Precon {
    let ours = |colour| {
        let mut commanders = deck.commanders.iter();
        commanders.any(|card| card.color_identity().contains(colour))
    };
    let mut fitting: Vec<Arc<CardDefinition>> = of_kind(kind)
        .iter()
        .filter(|card| card.color_identity().iter().all(ours))
        .filter(|card| {
            let mut held = deck.commanders.iter().chain(&deck.cards);
            held.all(|held| held.name != card.name)
        })
        .cloned()
        .collect();
    let mut spells: Vec<usize> = (0..deck.cards.len())
        .filter(|at| {
            let kept = [CardType::Land, CardType::Creature, CardType::Planeswalker];
            let types = &deck.cards[*at].types;
            !kept.iter().any(|kind| types.contains(kind))
        })
        .collect();
    let mut rng = GameRng::substream(seed, 20_700);
    rng.shuffle(&mut fitting);
    rng.shuffle(&mut spells);
    for (at, card) in spells.into_iter().zip(fitting).take(count) {
        deck.cards[at] = card;
    }
    deck
}

/// The game of `seed` between `decks`, each with its commanders. `WALKERS=<n>` and the others of [`KINDS`] swap spells of
/// each for cards of that kind.
pub fn pod(seed: u64, decks: Vec<Precon>) -> GameSetup {
    let counts = KINDS.map(|kind| std::env::var(kind).map_or(0, |n| n.parse::<usize>().unwrap()));
    let (cards, commanders) = decks
        .into_iter()
        .zip(0..)
        .map(|(deck, at)| {
            (0..KINDS.len()).fold(deck, |deck, kind| match counts[kind] {
                0 => deck,
                count => with_kind(deck, kind, count, seed * 8 + at),
            })
        })
        .map(|deck| (deck.cards, deck.commanders))
        .unzip();
    let mut setup = GameSetup::new(Arc::new(Commander), seed, cards).with_commanders(commanders);
    // As on the server: legality only warns.
    setup.validate_decks = false;
    setup
}
