//! The third round's tables: duels and Two-Headed Giant between the printed precons the repository holds, then tables of
//! decks shaped as a precon is, each the cards of one Commander product in one color identity with what such a deck is
//! filled up with. Cards no earlier table held come first.

use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

use mtg_core::house::HouseRules;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::rng::GameRng;

use super::decks::{Deck, Fact, SEATS, basics, fact, identity, pool, precons};

/// The last game before the third round.
pub const SECOND_ROUND: usize = 72;
/// The games of the third round.
const GAMES: usize = 48;
/// Its first games are duels, the next ones Two-Headed Giant.
const DUELS: usize = 8;
const GIANTS: usize = 8;
/// What a precon-shaped deck holds: basic lands, other lands, and the cards every such deck brings.
const BASICS: usize = 21;
const OTHER_LANDS: usize = 16;
const STAPLES: [&str; 5] = [
    "Sol Ring",
    "Arcane Signet",
    "Command Tower",
    "Exotic Orchard",
    "Path of Ancestry",
];
/// Sets sold as Commander decks whose codes do not end in "c" or begin with "c".
const PRODUCTS: [&str; 6] = ["40k", "who", "pip", "cmm", "cmr", "m3c"];

/// The house rules of game `n`: teams for a Two-Headed Giant.
pub fn house_rules(n: usize) -> HouseRules {
    let giant = SECOND_ROUND + DUELS;
    teams((giant + 1..=giant + GIANTS).contains(&n))
}

/// The house rules of a Two-Headed Giant, or of a game without teams.
pub fn teams(giant: bool) -> HouseRules {
    HouseRules {
        teams: giant.then(|| Teams::even(TeamMode::TwoHeadedGiant, 2, 2)),
        ..HouseRules::default()
    }
}

/// Whether `set` is sold as Commander decks.
fn product(set: &str) -> bool {
    let year = set.starts_with('c') && set[1..].chars().all(|digit| digit.is_ascii_digit());
    PRODUCTS.contains(&set)
        || year
        || (set.len() == 3
            && set.ends_with('c')
            && !["mbc", "gtc", "apc", "plc", "arc", "snc"].contains(&set))
}

/// The cards of each Commander product but its lands, the most played first.
fn products() -> &'static BTreeMap<&'static str, Vec<&'static String>> {
    static PRODUCTS: OnceLock<BTreeMap<&'static str, Vec<&'static String>>> = OnceLock::new();
    PRODUCTS.get_or_init(|| {
        let mut out: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
        for name in pool() {
            let Some(fact) = fact(name) else { continue };
            if product(&fact.set) && !fact.types.contains("Land") {
                out.entry(fact.set.as_str()).or_default().push(name);
            }
        }
        out
    })
}

/// The cards of the product of `leader` in its colors that `held` lacks.
fn of_product(leader: &str, held: &HashSet<String>) -> Vec<String> {
    let Some(own) = fact(leader) else {
        return Vec::new();
    };
    let cards = products().get(own.set.as_str());
    cards
        .into_iter()
        .flatten()
        .filter(|name| !held.contains(**name) && **name != leader)
        .filter(|name| fact(name).is_some_and(|fact| fact.identity.is_subset(&own.identity)))
        .map(|name| (*name).clone())
        .collect()
}

/// Whether a card may lead a precon-shaped deck: a legendary creature of a Commander product, in at least two colors.
fn leads(fact: &Fact) -> bool {
    fact.types.starts_with("Legendary")
        && fact.types.contains("Creature")
        && fact.identity.len() >= 2
}

/// The precon-shaped deck with the most unseen cards, among equals that of the most played leader. `seen` holds what the rounds before dealt, `dealt` what this one
/// did, `led` its leaders.
fn shaped(
    number: usize,
    seen: &HashSet<String>,
    dealt: &HashSet<String>,
    led: &HashSet<String>,
) -> Deck {
    let held: HashSet<String> = seen.union(dealt).cloned().collect();
    let (_, leader) = products()
        .values()
        .flatten()
        .copied()
        .filter(|name| !led.contains(*name) && fact(name).is_some_and(|fact| leads(fact)))
        .map(|name| {
            let own = of_product(name, &held).len().min(45) * 2;
            (own + usize::from(!held.contains(name)), name)
        })
        .max_by_key(|(fresh, name)| (*fresh, std::cmp::Reverse(fact(name).map(|fact| fact.rank))))
        .unwrap();
    let colors = identity(std::slice::from_ref(leader));
    let set = &fact(leader).unwrap().set;
    let mut deck = Deck {
        name: format!(
            "shaped {number}: {set} {}",
            colors.iter().collect::<String>()
        ),
        commanders: vec![leader.clone()],
        cards: STAPLES.map(str::to_owned).to_vec(),
        replaced: Vec::new(),
        notes: Vec::new(),
    };
    let mut costly = 0;
    let mut own = of_product(leader, &held);
    own.truncate(45);
    let lands = pool().iter().filter(|name| {
        fact(name).is_some_and(|fact| fact.types.contains("Land") && !fact.types.contains("Basic"))
    });
    // Lands no table held first, then the most played.
    let (new, old): (Vec<&String>, Vec<&String>) = lands.partition(|name| !held.contains(*name));
    let fits = |name: &str| fact(name).is_some_and(|fact| fact.identity.is_subset(&colors));
    let half = OTHER_LANDS / 2;
    let new = new.into_iter().filter(|name| fits(name)).take(half);
    let old = old
        .into_iter()
        .filter(|name| fits(name) && !STAPLES.contains(&name.as_str()))
        .filter(|name| fact(name).is_some_and(|fact| !fact.identity.is_empty()))
        .take(OTHER_LANDS - 3);
    let mut lands: Vec<String> = new.chain(old).cloned().collect();
    lands.dedup();
    lands.truncate(OTHER_LANDS - 3);
    deck.cards.extend(lands);
    deck.cards.extend(basics(&colors, BASICS));
    deck.cards.extend(own);
    // Then cards no game showed, then those this round has not dealt, the most played first.
    for skip in [&held, dealt] {
        for name in pool() {
            if deck.cards.len() >= 99 {
                break;
            }
            let Some(fact) = fact(name) else { continue };
            let taken = skip.contains(name) || deck.cards.contains(name) || name == leader;
            if taken || fact.types.contains("Land") || !fact.identity.is_subset(&colors) {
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
    deck.cards
        .extend(basics(&colors, 99 - deck.cards.len().min(99)));
    deck.cards.truncate(99);
    deck
}

/// The first `count` tables of the third round; `seen` holds the cards of the rounds before.
pub fn tables(count: usize, seen: &HashSet<String>) -> Vec<Vec<Deck>> {
    let mut printed: Vec<Deck> = precons().into_values().collect();
    GameRng::substream(SECOND_ROUND as u64, 90_300).shuffle(&mut printed);
    let mut dealt: HashSet<String> = printed
        .iter()
        .flat_map(|deck| deck.commanders.iter().chain(&deck.cards).cloned())
        .collect();
    let mut led: HashSet<String> = dealt.clone();
    let mut number = 0;
    let mut out = Vec::new();
    for at in 0..count.min(GAMES) {
        let seats = if at < DUELS { 2 } else { SEATS };
        let mut table = Vec::new();
        for _ in 0..seats {
            let next = if at < DUELS + GIANTS {
                printed.pop()
            } else {
                None
            };
            table.push(next.unwrap_or_else(|| {
                number += 1;
                let deck = shaped(number, seen, &dealt, &led);
                led.extend(deck.commanders.iter().cloned());
                dealt.extend(deck.commanders.iter().chain(&deck.cards).cloned());
                deck
            }));
        }
        out.push(table);
    }
    out
}
