//! The tables of the judged games: the precons of `mtg-campaign`, the real decks of `mtg-import`, and decks built of
//! corpus cards no earlier table held. No deck of the first two rounds sits at two of their tables. The second round's
//! tables are of one kind of card each, and hold the cards only a draft plays too; the third round's are in `third`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use flate2::read::MultiGzDecoder;
use mtg_cards::card::Card;
use mtg_cards::cores::par_map;
use mtg_cards::draft::{DraftRules, ReadState};
use mtg_cards::generated::{Generation, generate};
use mtg_cards::load::GeneratedRules;
use mtg_cards::support::{Support, read_hash};
use mtg_cards::{CardDefinition, PrintedCard, builtin};
use mtg_engine::rng::GameRng;
use mtg_import::resolve::normalize_name;
use mtg_import::scryfall::cards;
use mtg_testkit::corpus::{printed_card, scryfall_array};
use serde_json::Value;

use super::third;

/// The seats of a table.
pub const SEATS: usize = 4;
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

/// The games of the first round; the tables after them are the second round's.
pub const FIRST_ROUND: usize = 24;
/// What the four decks of a second-round table are about: the words, and how many of them a card has at least.
const KINDS: [(&str, usize, &[&str]); 6] = [
    (
        "theft and copies",
        1,
        &[
            "gain control of",
            "you don't own",
            "exchange control",
            "copy of",
            "copy target",
            "copy that",
            "copy it",
            "a copy",
            "that player's library",
            "opponent's library",
        ],
    ),
    (
        "enchantments that change rules",
        2,
        &[
            "enchantment",
            "can't",
            "each player",
            "players",
            "skip",
            "instead",
            "as though",
            "maximum hand size",
            "more to cast",
            "less to cast",
            "would",
        ],
    ),
    (
        "graveyard and reanimation",
        1,
        &[
            "graveyard",
            "mill",
            "flashback",
            "escape",
            "unearth",
            "disturb",
            "dredge",
            "encore",
        ],
    ),
    (
        "counters and planeswalkers",
        1,
        &[
            "planeswalker",
            "loyalty",
            "counter on",
            "counters on",
            "counter from",
            "proliferate",
        ],
    ),
    ("tokens and sacrifice", 1, &["token", "sacrifice"]),
    (
        "spells cast out of turn and from other zones",
        1,
        &[
            "flash",
            "from exile",
            "from your graveyard",
            "from anywhere other",
            "without paying",
            "top card of your library",
            "you may play",
            "you may cast",
            "foretell",
            "suspend",
            "plot",
            "madness",
            "cascade",
            "opponent's turn",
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
    /// What else the head of the record says of the deck.
    pub notes: Vec<String>,
}

/// What the choice of cards and the readers need of a record.
pub struct Fact {
    pub text: String,
    pub types: String,
    /// The text in lower case, which the themes are looked up in.
    lower: String,
    pub identity: BTreeSet<char>,
    /// The code of the set of the record.
    pub set: String,
    pub rank: u64,
    pub value: f64,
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
            let side = |face: &Value| {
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
                || side(record),
                |faces| faces.iter().map(side).collect::<Vec<_>>().join("\n//\n"),
            );
            let fact = Arc::new(Fact {
                lower: text.to_lowercase(),
                text,
                types: said(record, "type_line"),
                set: said(record, "set"),
                identity: record["color_identity"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|color| color.as_str()?.chars().next())
                    .collect(),
                rank: record["edhrec_rank"].as_u64().unwrap_or(u64::MAX),
                value: record["cmc"].as_f64().unwrap_or(0.0),
                legal: record["legalities"]["commander"] == "legal" && begins_in_library(record),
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

/// Whether a card can be in a library as the game begins: no Attraction or Contraption, which have a deck of their own,
/// and no card that only a meld makes (CR 712, 717).
fn begins_in_library(record: &Value) -> bool {
    let types = record["type_line"].as_str().unwrap_or("");
    let of_a_meld = record["layout"] == "meld"
        && record["mana_cost"].as_str().unwrap_or("").is_empty()
        && !types.contains("Land");
    !of_a_meld && !types.contains("Attraction") && !types.contains("Contraption")
}

pub fn fact(name: &str) -> Option<&'static Arc<Fact>> {
    facts().get(&name.to_lowercase())
}

/// The cards of the only decks this run plays, where it plays no deck of its own making.
static ASKED: OnceLock<Vec<String>> = OnceLock::new();

/// Has only the cards `names` made ready, with those their texts name, which takes seconds where the whole repository
/// takes minutes. The first call of a run counts, and it has to come before any card is asked for.
pub fn ask_for(names: Vec<String>) {
    let _ = ASKED.set(names);
}

/// Of `records` those the asked cards need: their own and those of the cards their texts name ("a token named ...").
fn needed(records: &[Value]) -> Vec<&Value> {
    let Some(asked) = ASKED.get() else {
        return records.iter().collect();
    };
    let asked: HashSet<String> = asked.iter().map(|name| normalize_name(name)).collect();
    let (mut own, others): (Vec<&Value>, Vec<&Value>) = records.iter().partition(|record| {
        sides(record)
            .filter_map(|side| side["name"].as_str())
            .any(|name| asked.contains(&normalize_name(name)))
    });
    let texts: Vec<&str> = own
        .iter()
        .flat_map(|record| sides(record))
        .filter_map(|side| side["oracle_text"].as_str())
        .collect();
    let texts = texts.join("\n");
    own.extend(others.into_iter().filter(|record| {
        record["name"]
            .as_str()
            .is_some_and(|name| name.len() > 4 && texts.contains(name))
    }));
    own
}

/// A record and the faces it has.
fn sides(record: &Value) -> impl Iterator<Item = &Value> {
    std::iter::once(record).chain(record["card_faces"].as_array().into_iter().flatten())
}

/// The name a card's record gives it, found as the import finds it: without case, accents and marks.
pub fn known(name: &str) -> Option<String> {
    static KNOWN: OnceLock<HashMap<String, String>> = OnceLock::new();
    let known = KNOWN.get_or_init(|| {
        let mut out = HashMap::new();
        for record in records() {
            let Some(whole) = record["name"].as_str() else {
                continue;
            };
            for face in record["card_faces"].as_array().into_iter().flatten() {
                if let Some(face) = face["name"].as_str() {
                    out.entry(normalize_name(face))
                        .or_insert_with(|| whole.to_owned());
                }
            }
            out.insert(normalize_name(whole), whole.to_owned());
        }
        out
    });
    known.get(&normalize_name(name)).cloned()
}

/// The records of the cards `missing` in the local card data (`mtg-cli fetch scryfall`), where there is one.
fn downloaded(missing: &HashSet<String>) -> Vec<Value> {
    let cache = std::env::var_os("MTG_CACHE_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache/mtg-cli"))
        });
    let bulk = cache
        .map(|cache| cache.join("scryfall"))
        .filter(|folder| folder.is_dir())
        .and_then(|folder| {
            entries(&folder)
                .into_iter()
                .rfind(|path| stem(path).starts_with("oracle-cards"))
        });
    let Some(bulk) = bulk.filter(|_| !missing.is_empty()) else {
        return Vec::new();
    };
    let lines = BufReader::new(MultiGzDecoder::new(File::open(bulk).unwrap())).lines();
    lines
        .filter_map(|line| serde_json::from_str::<Value>(line.unwrap().trim_end_matches(',')).ok())
        .filter(|record| {
            sides(record)
                .filter_map(|side| side["name"].as_str())
                .any(|name| missing.contains(&normalize_name(name)))
        })
        .collect()
}

/// Every Scryfall record the repository holds: the corpus, the cards of the drafts, of the plays and of the fixture decks,
/// and what the lists of a folder ask for beside them.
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
        if let Some(asked) = ASKED.get() {
            let mut missing: HashSet<String> =
                asked.iter().map(|name| normalize_name(name)).collect();
            for name in out
                .iter()
                .flat_map(sides)
                .filter_map(|side| side["name"].as_str())
            {
                missing.remove(&normalize_name(name));
            }
            out.extend(downloaded(&missing));
        }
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

/// A card as the engine plays it.
#[derive(Clone)]
struct Made {
    card: Arc<CardDefinition>,
    /// The cards its effects make by name.
    names: BTreeSet<String>,
    support: Support,
    /// Whether only a draft plays it and no real list holds it: the first round has none of these.
    later: bool,
}

/// The cards by lower-case name as the engine plays them, with how well. Of the cards without a rules file only those
/// with a draft and those the real lists hold are taken in: the compiler takes seconds for some.
fn made() -> &'static BTreeMap<String, Made> {
    static MADE: OnceLock<BTreeMap<String, Made>> = OnceLock::new();
    MADE.get_or_init(|| {
        let text = serde_json::to_string(&needed(records())).unwrap();
        let mut printed: Vec<PrintedCard> = cards(text.as_bytes())
            .map(|record| printed_card(&record.unwrap()))
            .collect();
        let names: BTreeSet<String> = records()
            .iter()
            .flat_map(sides)
            .filter_map(|side| side["name"].as_str())
            .map(str::to_lowercase)
            .collect();
        let library = builtin::library().unwrap();
        let asked: HashSet<String> = precons()
            .into_values()
            .chain(real_decks())
            .flat_map(|deck| deck.commanders.into_iter().chain(deck.cards))
            .chain(
                ASKED
                    .get()
                    .into_iter()
                    .flatten()
                    .filter_map(|name| known(name)),
            )
            .map(|name| name.to_lowercase())
            .collect();
        let listed = |card: &PrintedCard| {
            asked.contains(&card.name.to_lowercase())
                || card
                    .faces
                    .iter()
                    .any(|face| asked.contains(&face.name.to_lowercase()))
        };
        let drafts = drafts(&printed);
        let drafted: HashSet<&str> = drafts
            .iter()
            .map(|draft| draft.oracle_id.as_str())
            .collect();
        printed.retain(|card| {
            library.card(&card.oracle_id).is_some()
                || listed(card)
                || drafted.contains(card.oracle_id.as_str())
        });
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
        // The support of a draft no one has read compares it with the compiled rules, so the cards share the cores.
        let assembled = par_map(&printed, |card| library.assemble(card, &caps));
        for (card, assembled) in printed.iter().zip(assembled) {
            let library_card = builtin::library().unwrap().card(&card.oracle_id);
            let row = Made {
                names: library
                    .card(&card.oracle_id)
                    .map_or_default(mtg_cards::validate::named_cards),
                card: Arc::new(assembled.definition),
                support: assembled.support.support,
                later: library_card.is_none() && !listed(card),
            };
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
    Arc::clone(&made()[&name.to_lowercase()].card)
}

/// The cards the effects of these decks make by name ("create a Tarmogoyf token"), as a server's table hands them over.
pub fn conjurable(table: &[Deck]) -> Vec<(String, Arc<CardDefinition>)> {
    let names: BTreeSet<&String> = table
        .iter()
        .flat_map(|deck| deck.commanders.iter().chain(&deck.cards))
        .flat_map(|name| &made()[&name.to_lowercase()].names)
        .collect();
    let found = names.into_iter().filter_map(|name| {
        let row = made().get(&name.to_lowercase())?;
        Some((name.clone(), Arc::clone(&row.card)))
    });
    found.collect()
}

/// Whether the engine leaves some of a card to the table.
pub fn by_hand(name: &str) -> bool {
    made().get(&name.to_lowercase()).is_none_or(|made| {
        matches!(
            made.support,
            Support::Manual | Support::Partial | Support::Stale | Support::Unplayable
        )
    })
}

/// How well the engine plays a card, where the card is made ready.
pub fn support(name: &str) -> Option<Support> {
    made().get(&name.to_lowercase()).map(|made| made.support)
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
pub fn precons() -> BTreeMap<String, Deck> {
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
                notes: Vec::new(),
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
                notes: Vec::new(),
            });
        }
    }
    out
}

fn is_land(name: &str) -> bool {
    fact(name).is_some_and(|fact| fact.types.contains("Land"))
}

pub fn identity(commanders: &[String]) -> BTreeSet<char> {
    commanders
        .iter()
        .filter_map(|name| fact(name))
        .flat_map(|fact| fact.identity.clone())
        .collect()
}

/// Basic lands of the identity, `count` in all.
pub fn basics(identity: &BTreeSet<char>, count: usize) -> Vec<String> {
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
pub fn pool() -> &'static Vec<String> {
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

/// Whether the second round alone may play a card.
fn later(name: &str) -> bool {
    made()
        .get(&name.to_lowercase())
        .is_some_and(|made| made.later)
}

/// Fills `deck` to 100 cards with unseen cards of its identity that `takes`.
fn fill(deck: &mut Deck, seen: &HashSet<String>, takes: impl Fn(&Fact) -> bool) {
    let colors = identity(&deck.commanders);
    let lands = deck.cards.iter().filter(|name| is_land(name)).count();
    deck.cards
        .extend(basics(&colors, LANDS.saturating_sub(lands)));
    add_spells(deck, seen, &colors, |name, fact| {
        !later(name) && takes(fact)
    });
    finish(deck, &colors);
}

/// Adds unseen cards of `colors` that `takes` until `deck` has 100, the most played first and few of them costly.
fn add_spells(
    deck: &mut Deck,
    seen: &HashSet<String>,
    colors: &BTreeSet<char>,
    takes: impl Fn(&str, &Fact) -> bool,
) {
    let size = 100 - deck.commanders.len();
    let mut costly = 0;
    for name in pool() {
        if deck.cards.len() >= size {
            break;
        }
        let Some(fact) = fact(name) else { continue };
        let fits = fact.identity.is_subset(colors) && !fact.types.contains("Land");
        if !fits
            || seen.contains(name)
            || deck.commanders.contains(name)
            || deck.cards.contains(name)
            || !takes(name, fact)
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
}

/// Fills `deck` to 100 cards with basic lands.
fn finish(deck: &mut Deck, colors: &BTreeSet<char>) {
    let size = 100 - deck.commanders.len();
    let missing = size.saturating_sub(deck.cards.len());
    deck.cards.extend(basics(colors, missing));
    deck.cards.truncate(size);
}

/// A deck about `theme` of cards no earlier table held, under an unseen commander about the same thing.
fn built(at: usize, seen: &HashSet<String>) -> Deck {
    let (name, words) = THEMES[at % THEMES.len()];
    let mut deck = Deck {
        name: format!("built {at}: {name}"),
        commanders: vec![commander(at, words, seen, |name| !later(name))],
        cards: Vec::new(),
        replaced: Vec::new(),
        notes: Vec::new(),
    };
    fill(&mut deck, seen, |fact| about(words, fact) > 0);
    deck
}

/// How many of `words` a card has.
fn about(words: &[&str], fact: &Fact) -> usize {
    words
        .iter()
        .filter(|word| fact.lower.contains(**word))
        .count()
}

/// Whether a built deck may have the card as its commander: a legendary creature of two or three colors.
fn leads(fact: &Fact) -> bool {
    let creature = fact.types.starts_with("Legendary") && fact.types.contains("Creature");
    creature && (2..=3).contains(&fact.identity.len())
}

/// An unseen commander with the most of `words` among those played most; any unseen one once none has a word of them.
fn commander(
    at: usize,
    words: &[&str],
    seen: &HashSet<String>,
    may: impl Fn(&str) -> bool,
) -> String {
    let mut commanders: Vec<(usize, &String)> = pool()
        .iter()
        .filter(|name| !seen.contains(*name) && may(name))
        .filter_map(|name| fact(name).map(|fact| (fact, name)))
        .filter(|(fact, _)| leads(fact))
        .map(|(fact, name)| (about(words, fact), name))
        .collect();
    if commanders.iter().any(|(shared, _)| *shared > 0) {
        commanders.retain(|(shared, _)| *shared > 0);
    }
    commanders.truncate(40);
    let mut rng = GameRng::substream(at as u64, 90_100);
    rng.shuffle(&mut commanders);
    commanders.sort_by_key(|(shared, _)| std::cmp::Reverse(*shared));
    commanders[0].1.clone()
}

/// The deck in `seat` of the second round's table `at`: unseen cards of the table's kind, then unseen cards of any.
fn of_kind(at: usize, seat: usize, seen: &HashSet<String>) -> Deck {
    let (name, needs, words) = KINDS[at % KINDS.len()];
    let number = FIRST_ROUND * SEATS + at * SEATS + seat;
    let mut deck = Deck {
        name: format!("built {number}: {name}"),
        commanders: vec![commander(number, words, seen, |_| true)],
        cards: Vec::new(),
        replaced: Vec::new(),
        notes: Vec::new(),
    };
    let colors = identity(&deck.commanders);
    deck.cards = basics(&colors, LANDS);
    add_spells(&mut deck, seen, &colors, |_, fact| {
        about(words, fact) >= needs && !leads(fact)
    });
    // Commanders are left to the tables that follow.
    add_spells(&mut deck, seen, &colors, |_, fact| !leads(fact));
    finish(&mut deck, &colors);
    deck
}

/// The cards of `deck` no earlier table held, basic lands aside.
pub fn fresh(deck: &Deck, seen: &HashSet<String>) -> usize {
    let cards: HashSet<&String> = deck.commanders.iter().chain(&deck.cards).collect();
    cards
        .into_iter()
        .filter(|name| !seen.contains(*name))
        .count()
}

/// The first `count` tables: those of the first round, then eight of each of [`KINDS`] in turn, then the third round's.
pub fn tables(count: usize) -> Vec<Vec<Deck>> {
    let mut out = first_round(count.min(FIRST_ROUND));
    let mut seen: HashSet<String> = HashSet::new();
    for deck in out.iter().flatten() {
        seen.extend(deck.commanders.iter().chain(&deck.cards).cloned());
    }
    for at in 0..count.min(third::SECOND_ROUND).saturating_sub(FIRST_ROUND) {
        let mut table = Vec::new();
        for seat in 0..SEATS {
            let deck = of_kind(at, seat, &seen);
            seen.extend(deck.commanders.iter().chain(&deck.cards).cloned());
            table.push(deck);
        }
        out.push(table);
    }
    out.extend(third::tables(
        count.saturating_sub(third::SECOND_ROUND),
        &seen,
    ));
    out
}

/// The first `count` tables of the first round: nine chosen ones, then the real decks that hold the most unseen cards,
/// then built ones.
fn first_round(count: usize) -> Vec<Vec<Deck>> {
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
