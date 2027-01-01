//! Decks people built: a folder of plain lists, one file a deck, each a commander and card names as any deck site writes
//! them. A list may mark its commander with a header; else its first card is the commander, with the second when both
//! are partners. A card with no record here is left out for a basic land, and the head of the record says so.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use mtg_engine::rng::GameRng;
use mtg_import::decklist::{Section, parse};

use super::decks::{self, Deck, SEATS};

/// The cards of a Commander deck, its commanders among them.
const CARDS: usize = 100;

/// A list as its file gives it.
struct List {
    name: String,
    commanders: Vec<String>,
    cards: Vec<String>,
    /// What of the file is no card of the deck.
    left_out: Vec<String>,
}

/// The list with a count before each line that is a bare name.
fn counted(text: &str) -> String {
    let bare: BTreeSet<usize> = parse(text).errors.iter().map(|error| error.line).collect();
    let lines = text.lines().enumerate().map(|(at, line)| {
        let line = line.trim();
        if bare.contains(&(at + 1)) && !line.starts_with(|c: char| c.is_ascii_digit()) {
            format!("1 {line}")
        } else {
            line.to_owned()
        }
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// Reads one list.
fn read(name: &str, text: &str) -> List {
    let deck = parse(&counted(text));
    let mut left_out: Vec<String> = deck.errors.iter().map(ToString::to_string).collect();
    let marked = deck.card_count(Section::Commander) > 0;
    let mut commanders = Vec::new();
    let mut cards = Vec::new();
    for entry in deck.entries {
        let copies = usize::try_from(entry.count).unwrap_or(usize::MAX);
        match entry.section {
            Section::Commander => commanders.push(entry.name),
            Section::Main if !marked && commanders.is_empty() => {
                commanders.push(entry.name.clone());
                cards.extend(std::iter::repeat_n(entry.name, copies.saturating_sub(1)));
            }
            Section::Main => cards.extend(std::iter::repeat_n(entry.name, copies)),
            section => left_out.push(format!("{} ({section:?})", entry.name)),
        }
    }
    List {
        name: name.to_owned(),
        commanders,
        cards,
        left_out,
    }
}

/// Whether a card is a partner of any other partner (CR 702.124).
fn is_partner(name: &str) -> bool {
    let words = |line: &str| line == "partner" || line.starts_with("partner (");
    decks::fact(name).is_some_and(|fact| fact.text.to_lowercase().lines().any(words))
}

/// The deck of a list: names as the card records write them, basic lands for the cards without a record.
fn deck(list: List) -> Result<Deck, String> {
    let mut commanders = Vec::new();
    for name in &list.commanders {
        let known = decks::known(name)
            .ok_or_else(|| format!("{}: no record of the commander {name}", list.name))?;
        commanders.push(known);
    }
    if commanders.is_empty() {
        return Err(format!("{}: no card in the list", list.name));
    }
    let mut cards = Vec::new();
    let mut replaced = Vec::new();
    for name in list.cards {
        match decks::known(&name) {
            Some(known) => cards.push(known),
            None => replaced.push(name),
        }
    }
    if commanders.len() == 1
        && cards.first().is_some_and(|name| is_partner(name))
        && is_partner(&commanders[0])
    {
        commanders.push(cards.remove(0));
    }
    let mut notes = list.left_out;
    let count = commanders.len() + cards.len() + replaced.len();
    if count != CARDS {
        notes.push(format!("the list has {count} cards, not {CARDS}"));
    }
    if !replaced.is_empty() {
        cards.extend(decks::basics(&decks::identity(&commanders), replaced.len()));
        replaced.sort();
        notes.push(format!(
            "no record here, a basic land in place of each: {}",
            replaced.join(", ")
        ));
    }
    Ok(Deck {
        name: list.name,
        commanders,
        cards,
        replaced: Vec::new(),
        notes,
    })
}

/// The files of a folder in name order, hidden ones aside.
fn files(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        let hidden = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if path.is_file() && !hidden {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// The decks of the lists in `folder`, in the order of their file names. It has to come before any other question about
/// a card: the cards of the lists are read with the rest.
pub fn folder(folder: &Path) -> Result<Vec<Deck>, String> {
    let said = |error: std::io::Error| format!("{}: {error}", folder.display());
    let mut lists = Vec::new();
    for path in files(folder).map_err(said)? {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        lists.push(read(&name, &std::fs::read_to_string(&path).map_err(said)?));
    }
    if lists.is_empty() {
        return Err(format!("{}: no deck list", folder.display()));
    }
    let names = lists
        .iter()
        .flat_map(|list| list.commanders.iter().chain(&list.cards));
    decks::ask_for(names.cloned().collect());
    lists.into_iter().map(deck).collect()
}

/// The first `count` tables of `decks`, `seats` at each, or as many as there are: every deck plays once, in an order
/// drawn from the round, before one plays again but to fill the last table of the round.
pub fn tables(decks: &[Deck], seats: usize, count: usize) -> Vec<Vec<Deck>> {
    dealt(decks, &vec![seats; count])
}

/// Tables of `decks` with the seats each of `seats` names, dealt as [`tables`] says.
pub fn dealt(decks: &[Deck], seats: &[usize]) -> Vec<Vec<Deck>> {
    let mut order: Vec<Arc<Deck>> = decks.iter().cloned().map(Arc::new).collect();
    let first = order.clone();
    let (mut round, mut next) = (0, 0);
    let mut out = Vec::new();
    for &seats in seats {
        let seats = seats.min(order.len());
        if seats == 0 {
            break;
        }
        if next >= order.len() {
            (round, next) = (round + 1, 0);
            order.clone_from(&first);
            GameRng::substream(round, 90_300).shuffle(&mut order);
        }
        let seated = order.iter().cycle().skip(next).take(seats);
        out.push(seated.map(|deck| Deck::clone(deck)).collect());
        next += seats;
    }
    out
}

/// The kinds of game `words` names, one for each game: `pod*16,giant*4,duel*4` for 16 tables of four, then four
/// Two-Headed Giants, then four duels.
pub fn kinds(words: &str) -> Result<Vec<Kind>, String> {
    let mut out = Vec::new();
    for part in words.split(',') {
        let (kind, games) = part.split_once('*').unwrap_or((part, "1"));
        let kind = match kind {
            "pod" => Kind::Pod,
            "giant" => Kind::Giant,
            "duel" => Kind::Duel,
            _ => return Err(format!("{part}: no pod, giant or duel")),
        };
        let games: usize = games
            .parse()
            .map_err(|error| format!("{part}: how many games ({error})"))?;
        out.extend(std::iter::repeat_n(kind, games));
    }
    Ok(out)
}

/// A kind of game between lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Four players, each for themselves.
    Pod,
    /// Two teams of two.
    Giant,
    /// Two players.
    Duel,
}

impl Kind {
    /// How many play it.
    pub fn seats(self) -> usize {
        if self == Self::Duel { 2 } else { SEATS }
    }
}

/// The seats of a table of lists when nothing says how many.
pub const SEATED: usize = SEATS;

/// Whether `folder` lies in this repository, where no deck of a player and no record of one may be kept.
pub fn in_repository(folder: &Path) -> bool {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let whole = |path: &Path| path.canonicalize().ok();
    // A folder yet to be made lies where the nearest folder above it does.
    let absolute = std::path::absolute(folder).unwrap_or_else(|_| folder.to_owned());
    let place = absolute.ancestors().find_map(whole);
    match (place, whole(&root)) {
        (Some(place), Some(root)) => place.starts_with(root),
        _ => false,
    }
}
