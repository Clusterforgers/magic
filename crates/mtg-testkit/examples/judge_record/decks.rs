//! The tables of the judged games: the precons of `mtg-campaign`, the real decks of `mtg-import`, and decks built of
//! corpus cards no earlier table held. No deck sits at two tables.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use mtg_cards::card::Card;
use mtg_cards::cores::par_map;
use mtg_cards::draft::{DraftRules, ReadState};
use mtg_cards::generated::{Generation, generate};
use mtg_cards::load::GeneratedRules;
use mtg_cards::support::{Support, read_hash};
use mtg_cards::{CardDefinition, PrintedCard, builtin};
use mtg_engine::rng::GameRng;
use mtg_import::scryfall::cards;
use mtg_testkit::corpus::{printed_card, scryfall_array};
use serde_json::Value;

/// The seats of a table.
const SEATS: usize = 4;
/// Lands of a built deck, and the fewest a real deck keeps once its missing cards are replaced.
const LANDS: usize = 37;
/// The first tables, chosen for decks whose cards work on each other.
const CHOSEN: [[&str; SEATS]; 9] = [
    [
        "c15-plunder-the-graves",
        "khc-phantom-premonition",
        "c21-quantum-quandrix",
        "mkc-blame-game",
    ],
    [
        "c15-swell-the-host",
        "mic-undead-unleashed",
        "c18-exquisite-invention",
        "woc-fae-dominion",
    ],
    [
        "blc-squirreled-away",
        "c21-lorehold-legacies",
        "mkc-revenant-recon",
        "c15-seize-control",
    ],
    [
        "afc-planar-portal",
        "lcc-blood-rites",
        "dsc-jump-scare",
        "nec-upgrades-unleashed",
    ],
    [
        "brc-mishra-s-burnished-banner",
        "voc-spirit-squadron",
        "dsc-death-toll",
        "cmm-eldrazi-unbound",
    ],
    [
        "mic-coven-counters",
        "znc-sneak-attack",
        "c14-built-from-scratch",
        "onc-rebellion-rising",
    ],
    [
        "40k-necron-dynasties",
        "lcc-ahoy-mateys",
        "c21-prismari-performance",
        "cmr-reap-the-tides",
    ],
    [
        "c14-sworn-to-darkness",
        "c21-silverquill-statement",
        "lcc-explorers-of-the-deep",
        "sld-goblin-storm",
    ],
    [
        "lcc-veloci-ramp-tor",
        "c14-peer-through-time",
        "afc-draconic-rage",
        "c14-forged-in-stone",
    ],
];
/// What a built deck is about: its name and the words its cards share.
const THEMES: [(&str, &[&str]); 12] = [
    (
        "sacrifice",
        &[
            "sacrifice another",
            "sacrifice a creature",
            "whenever another creature",
            "dies",
        ],
    ),
    (
        "blink",
        &[
            "exile target creature you control",
            "return it to the battlefield",
            "return that card to the battlefield",
            "enters",
        ],
    ),
    (
        "copies",
        &["copy of", "copy target", "copy it", "that's a copy"],
    ),
    (
        "counters",
        &[
            "counter on",
            "counters on",
            "proliferate",
            "twice that many",
        ],
    ),
    ("tokens", &["create", "token", "creatures you control get"]),
    (
        "theft",
        &[
            "gain control of",
            "you don't own",
            "exchange control",
            "that player's library",
            "you may cast that card",
        ],
    ),
    ("graveyard", &["graveyard", "mill", "flashback", "escape"]),
    (
        "enchantments that change rules",
        &["can't", "each player", "enchantment", "skip", "players"],
    ),
    (
        "auras and equipment",
        &[
            "enchanted creature",
            "equipped creature",
            "attached",
            "equip",
        ],
    ),
    (
        "damage and life",
        &[
            "whenever you gain life",
            "loses life",
            "double",
            "damage",
            "prevent",
        ],
    ),
    (
        "replacements",
        &["instead", "if you would", "if an opponent would", "would"],
    ),
    (
        "spells and hands",
        &[
            "whenever you cast",
            "discard",
            "draw",
            "without paying its mana cost",
        ],
    ),
];

/// A deck as a game plays it.
#[derive(Clone)]
pub struct Deck {
    pub name: String,
    pub commanders: Vec<String>,
    pub cards: Vec<String>,
    /// Cards of the real list the corpus lacks, each replaced by another card.
    pub replaced: Vec<String>,
}

/// What the choice of cards and the readers need of a record.
pub struct Fact {
    pub text: String,
    pub types: String,
    identity: BTreeSet<char>,
    rank: u64,
    value: f64,
    legal: bool,
}

/// The records of the corpus by lower-case name, faces included.
pub fn facts() -> &'static HashMap<String, Arc<Fact>> {
    static FACTS: OnceLock<HashMap<String, Arc<Fact>>> = OnceLock::new();
    FACTS.get_or_init(|| {
        let records = records();
        let mut out = HashMap::new();
        for record in records {
            let said = |value: &Value, key: &str| value[key].as_str().unwrap_or("").to_owned();
            let face = |face: &Value| {
                let size = match (face["power"].as_str(), face["loyalty"].as_str()) {
                    (Some(power), _) => format!(" {power}/{}", said(face, "toughness")),
                    (None, Some(loyalty)) => format!(" [loyalty {loyalty}]"),
                    _ => String::new(),
                };
                let head = [
                    said(face, "name"),
                    said(face, "mana_cost"),
                    said(face, "type_line"),
                ];
                format!("{}{size}\n{}", head.join(" | "), said(face, "oracle_text"))
            };
            let faces = record["card_faces"].as_array();
            let text = faces.map_or_else(
                || face(record),
                |faces| faces.iter().map(face).collect::<Vec<_>>().join("\n//\n"),
            );
            let fact = Arc::new(Fact {
                text,
                types: said(record, "type_line"),
                identity: record["color_identity"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|color| color.as_str()?.chars().next())
                    .collect(),
                rank: record["edhrec_rank"].as_u64().unwrap_or(u64::MAX),
                value: record["cmc"].as_f64().unwrap_or(0.0),
                legal: record["legalities"]["commander"] == "legal",
            });
            for face in faces.into_iter().flatten() {
                out.entry(said(face, "name").to_lowercase())
                    .or_insert_with(|| Arc::clone(&fact));
            }
            out.insert(said(record, "name").to_lowercase(), fact);
        }
        out
    })
}

fn fact(name: &str) -> Option<&'static Arc<Fact>> {
    facts().get(&name.to_lowercase())
}

/// Every Scryfall record the repository holds: the corpus, the cards of the drafts, of the plays and of the fixture decks.
fn records() -> &'static Vec<Value> {
    static RECORDS: OnceLock<Vec<Value>> = OnceLock::new();
    RECORDS.get_or_init(|| {
        let mut out: Vec<Value> = serde_json::from_str(&scryfall_array().unwrap()).unwrap();
        for path in entries(&root("mtg-cli/drafts/fixtures")) {
            out.push(json(&path));
        }
        let plays = std::fs::read_to_string(root("mtg-testkit/tests/plays/cards.jsonl")).unwrap();
        out.extend(
            plays
                .lines()
                .map(|line| serde_json::from_str::<Value>(line).unwrap()),
        );
        let decks = json(&root("mtg-testkit/tests/fixtures/decks/cards.json"));
        out.extend(decks.as_array().unwrap().iter().cloned());
        let mut ids = HashSet::new();
        out.retain(|record| {
            ids.insert(record["oracle_id"].to_string() + &record["name"].to_string())
        });
        out
    })
}

/// The drafts of `printed`, trusted as the server trusts them before any read.
fn drafts(printed: &[PrintedCard]) -> Vec<DraftRules> {
    let by_id: HashMap<&str, &PrintedCard> = printed
        .iter()
        .map(|card| (card.oracle_id.as_str(), card))
        .collect();
    let mut rows = Vec::new();
    for path in entries(&root("mtg-cli/drafts")) {
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        let rules = json(&path);
        let card: Card = serde_json::from_value(rules.clone()).unwrap();
        let Some(printed) = by_id.get(card.oracle_id.as_str()) else {
            continue;
        };
        let meta = root("mtg-cli/drafts/meta").join(path.file_name().unwrap());
        let meta = if meta.exists() {
            json(&meta)
        } else {
            Value::Null
        };
        let is = |key: &str| meta[key].as_bool().unwrap_or(false);
        let forge = meta["source"] == "forge" && is("oracle_matches") && !is("differs");
        rows.push(DraftRules {
            oracle_id: card.oracle_id.clone(),
            read_hash: read_hash(printed, &card),
            rules,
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

/// The cards by lower-case name as the engine plays them, with how well. Of the cards without a rules file only those
/// the real lists hold are taken in: the compiler takes seconds for some.
fn made() -> &'static BTreeMap<String, (Arc<CardDefinition>, Support)> {
    static MADE: OnceLock<BTreeMap<String, (Arc<CardDefinition>, Support)>> = OnceLock::new();
    MADE.get_or_init(|| {
        let text = serde_json::to_string(records()).unwrap();
        let mut printed: Vec<PrintedCard> = cards(text.as_bytes())
            .map(|record| printed_card(&record.unwrap()))
            .collect();
        let names: BTreeSet<String> = printed
            .iter()
            .flat_map(|card| {
                std::iter::once(&card.name).chain(card.faces.iter().map(|face| &face.name))
            })
            .map(|name| name.to_lowercase())
            .collect();
        let library = builtin::library().unwrap();
        let asked: HashSet<String> = precons()
            .into_values()
            .chain(real_decks())
            .flat_map(|deck| deck.commanders.into_iter().chain(deck.cards))
            .map(|name| name.to_lowercase())
            .collect();
        let listed = |card: &PrintedCard| {
            asked.contains(&card.name.to_lowercase())
                || card
                    .faces
                    .iter()
                    .any(|face| asked.contains(&face.name.to_lowercase()))
        };
        printed.retain(|card| library.card(&card.oracle_id).is_some() || listed(card));
        let drafts = drafts(
            &printed
                .iter()
                .filter(|card| listed(card))
                .cloned()
                .collect::<Vec<_>>(),
        );
        let bare: Vec<&PrintedCard> = printed
            .iter()
            .filter(|card| library.card(&card.oracle_id).is_none())
            .filter(|card| drafts.iter().all(|draft| draft.oracle_id != card.oracle_id))
            .collect();
        let generated: Vec<GeneratedRules> =
            par_map(&bare, |card| match generate(card, library, &names) {
                Generation::Rules(rules) => Some(GeneratedRules {
                    oracle_id: card.oracle_id.clone(),
                    rules: serde_json::to_value(&*rules).unwrap(),
                }),
                _ => None,
            })
            .into_iter()
            .flatten()
            .collect();
        let (library, _) = library.with_generated(&generated);
        let (library, left_out) = library.with_drafts(&drafts);
        for error in left_out {
            println!("left out: {error}");
        }
        let caps = mtg_engine::caps();
        let mut out = BTreeMap::new();
        for card in &printed {
            let assembled = library.assemble(card, &caps);
            let row = (Arc::new(assembled.definition), assembled.support.support);
            for face in &card.faces {
                out.entry(face.name.to_lowercase())
                    .or_insert_with(|| row.clone());
            }
            out.insert(card.name.to_lowercase(), row);
        }
        out
    })
}

/// The definition of a card, as the engine plays it.
pub fn card(name: &str) -> Arc<CardDefinition> {
    Arc::clone(&made()[&name.to_lowercase()].0)
}

/// Whether the engine leaves some of a card to the table.
pub fn by_hand(name: &str) -> bool {
    made().get(&name.to_lowercase()).is_none_or(|(_, state)| {
        matches!(
            state,
            Support::Manual | Support::Partial | Support::Stale | Support::Unplayable
        )
    })
}

fn root(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path)
}

fn json(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The files and folders of a folder in name order.
fn entries(path: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(path)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    found.sort();
    found
}

fn stem(path: &Path) -> String {
    path.file_stem().unwrap().to_string_lossy().into_owned()
}

/// The precons of the campaign's content, by file name.
fn precons() -> BTreeMap<String, Deck> {
    let mut out = BTreeMap::new();
    for path in entries(&root("mtg-campaign/content/decks")) {
        let name = stem(&path);
        if name.ends_with("-foundry") {
            continue;
        }
        let list = json(&path);
        let texts = |value: &Value| value.as_str().unwrap().to_owned();
        let commanders: Vec<String> = list["commander"]
            .as_array()
            .unwrap()
            .iter()
            .map(texts)
            .collect();
        let mut cards = Vec::new();
        for row in list["cards"].as_array().unwrap() {
            let card = texts(&row[0]);
            if !commanders.contains(&card) {
                let copies = usize::try_from(row[1].as_u64().unwrap()).unwrap();
                cards.extend(std::iter::repeat_n(card, copies));
            }
        }
        out.insert(
            name.clone(),
            Deck {
                name,
                commanders,
                cards,
                replaced: Vec::new(),
            },
        );
    }
    out
}

/// The real Commander decks of the import corpus whose commanders the card corpus holds.
fn real_decks() -> Vec<Deck> {
    let mut out = Vec::new();
    for site in ["moxfield", "archidekt"] {
        for path in entries(&root("mtg-import/tests/fixtures/corpus").join(site)) {
            let list = json(&path.join("truth.json"));
            if !list["source"]["format"]
                .as_str()
                .unwrap_or("")
                .to_lowercase()
                .contains("commander")
            {
                continue;
            }
            let rows = |board: &str| {
                let mut names = Vec::new();
                for row in list["boards"][board].as_array().into_iter().flatten() {
                    let copies = usize::try_from(row["qty"].as_u64().unwrap()).unwrap();
                    let name = row["name"].as_str().unwrap().to_owned();
                    names.extend(std::iter::repeat_n(name, copies));
                }
                names
            };
            let mut commanders = rows("commanders");
            commanders.retain(|name| fact(name).is_some());
            commanders.dedup();
            commanders.truncate(2);
            let mut main = rows("mainboard");
            main.truncate(100 - commanders.len());
            if commanders.is_empty() || main.len() < 90 {
                continue;
            }
            let (cards, replaced) = main.into_iter().partition(|name| fact(name).is_some());
            out.push(Deck {
                name: stem(&path),
                commanders,
                cards,
                replaced,
            });
        }
    }
    out
}

fn is_land(name: &str) -> bool {
    fact(name).is_some_and(|fact| fact.types.contains("Land"))
}

fn identity(commanders: &[String]) -> BTreeSet<char> {
    commanders
        .iter()
        .filter_map(|name| fact(name))
        .flat_map(|fact| fact.identity.clone())
        .collect()
}

/// Basic lands of the identity, `count` in all.
fn basics(identity: &BTreeSet<char>, count: usize) -> Vec<String> {
    let names: Vec<&str> = identity
        .iter()
        .map(|color| match color {
            'W' => "Plains",
            'U' => "Island",
            'B' => "Swamp",
            'R' => "Mountain",
            _ => "Forest",
        })
        .collect();
    let names = if names.is_empty() {
        vec!["Wastes"]
    } else {
        names
    };
    names
        .iter()
        .cycle()
        .take(count)
        .map(|name| (*name).to_owned())
        .collect()
}

/// The legal corpus cards the engine plays without a hand, the most played first.
fn pool() -> &'static Vec<String> {
    static POOL: OnceLock<Vec<String>> = OnceLock::new();
    POOL.get_or_init(|| {
        let mut names: Vec<(u64, String)> = records()
            .iter()
            .filter_map(|record| record["name"].as_str())
            .filter(|name| !by_hand(name))
            .filter_map(|name| {
                fact(name)
                    .filter(|fact| fact.legal)
                    .map(|fact| (fact.rank, name.to_owned()))
            })
            .collect();
        names.sort();
        names.into_iter().map(|(_, name)| name).collect()
    })
}

/// Fills `deck` to 100 cards with unseen cards of its identity that `takes`.
fn fill(deck: &mut Deck, seen: &HashSet<String>, takes: impl Fn(&Fact) -> bool) {
    let colors = identity(&deck.commanders);
    let lands = deck.cards.iter().filter(|name| is_land(name)).count();
    deck.cards
        .extend(basics(&colors, LANDS.saturating_sub(lands)));
    let size = 100 - deck.commanders.len();
    let mut costly = 0;
    for name in pool() {
        if deck.cards.len() >= size {
            break;
        }
        let Some(fact) = fact(name) else { continue };
        let fits = fact.identity.is_subset(&colors) && !fact.types.contains("Land");
        if !fits
            || seen.contains(name)
            || deck.commanders.contains(name)
            || deck.cards.contains(name)
            || !takes(fact)
        {
            continue;
        }
        if fact.value > 5.0 {
            costly += 1;
            if costly > 8 {
                continue;
            }
        }
        deck.cards.push(name.clone());
    }
    let missing = size.saturating_sub(deck.cards.len());
    deck.cards.extend(basics(&colors, missing));
    deck.cards.truncate(size);
}

/// A deck about `theme` of cards no earlier table held, under an unseen commander about the same thing.
fn built(at: usize, seen: &HashSet<String>) -> Deck {
    let (name, words) = THEMES[at % THEMES.len()];
    let about = |fact: &Fact| {
        let text = fact.text.to_lowercase();
        words.iter().filter(|word| text.contains(**word)).count()
    };
    let mut commanders: Vec<(usize, &String)> = pool()
        .iter()
        .filter(|name| !seen.contains(*name))
        .filter_map(|name| fact(name).map(|fact| (fact, name)))
        .filter(|(fact, _)| {
            let creature = fact.types.starts_with("Legendary") && fact.types.contains("Creature");
            creature && (2..=3).contains(&fact.identity.len())
        })
        .map(|(fact, name)| (about(fact), name))
        .filter(|(shared, _)| *shared > 0)
        .take(40)
        .collect();
    let mut rng = GameRng::substream(at as u64, 90_100);
    rng.shuffle(&mut commanders);
    commanders.sort_by_key(|(shared, _)| std::cmp::Reverse(*shared));
    let commander = commanders[0].1.clone();
    let mut deck = Deck {
        name: format!("built {at}: {name}"),
        commanders: vec![commander],
        cards: Vec::new(),
        replaced: Vec::new(),
    };
    fill(&mut deck, seen, |fact| about(fact) > 0);
    deck
}

/// The cards of `deck` no earlier table held, basic lands aside.
fn fresh(deck: &Deck, seen: &HashSet<String>) -> usize {
    let cards: HashSet<&String> = deck.commanders.iter().chain(&deck.cards).collect();
    cards
        .into_iter()
        .filter(|name| !seen.contains(*name))
        .count()
}

/// The first `count` tables: nine chosen ones, then the real decks that hold the most unseen cards, then built ones.
pub fn tables(count: usize) -> Vec<Vec<Deck>> {
    let mut precons = precons();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<Vec<Deck>> = Vec::new();
    let note = |deck: &Deck, seen: &mut HashSet<String>| {
        seen.extend(deck.commanders.iter().chain(&deck.cards).cloned());
    };
    for names in CHOSEN {
        let table: Vec<Deck> = names
            .iter()
            .map(|name| precons.remove(*name).unwrap())
            .collect();
        for deck in &table {
            note(deck, &mut seen);
        }
        out.push(table);
    }
    let mut left: Vec<Deck> = precons.into_values().chain(real_decks()).collect();
    let mut theme = 0;
    while out.len() < count {
        let mut table = Vec::new();
        for _ in 0..SEATS {
            left.sort_by_key(|deck| fresh(deck, &seen));
            let deck = if let Some(mut deck) = left.pop() {
                if !deck.replaced.is_empty() {
                    fill(&mut deck, &seen, |_| true);
                }
                deck
            } else {
                theme += 1;
                built(theme - 1, &seen)
            };
            note(&deck, &mut seen);
            table.push(deck);
        }
        out.push(table);
    }
    out.truncate(count);
    out
}
