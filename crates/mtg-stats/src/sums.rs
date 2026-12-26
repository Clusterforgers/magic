//! The answers of `/api/stats`, summed from the facts of many games. Every function takes the games oldest first and the
//! accounts its reader may see; nobody else is named or counted.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mtg_core::ids::PlayerId;
use mtg_protocol::rest::{
    BetweenSide, GameStats, MAX_STATS_CARDS, MAX_STATS_DECKS, MAX_STATS_GAMES, PlayerStats,
    RecordKey, SeatAgainst, SeatStats, StatFigure, StatKey, StatsBetween, StatsCard,
    StatsCardCount, StatsCardDamage, StatsCircle, StatsDeck, StatsGame, StatsGames, StatsPlayer,
    StatsRecord, StatsRival, StatsTable,
};

use crate::facts::{Against, FACTS_VERSION, GameFacts, SeatFacts};
use crate::style::style;

/// A finished game with who played it.
#[derive(Debug, Clone)]
pub struct Played {
    /// The game's id.
    pub id: String,
    /// When it ended, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub date: String,
    /// Which kind of game it was.
    pub kind: StatsGames,
    /// The seats in seat order.
    pub seats: Vec<Seat>,
    /// What its log says.
    pub facts: Arc<GameFacts>,
}

/// Who sat at a seat.
#[derive(Debug, Clone, Default)]
pub struct Seat {
    /// The seat's name at the table.
    pub name: String,
    /// The username of its account.
    pub user: Option<String>,
    /// Whether a bot played it.
    pub bot: bool,
    /// The name of its deck.
    pub deck: Option<String>,
    /// Whether the deck's list is public, so its name is too.
    pub deck_public: bool,
}

/// One account's side of a game.
#[derive(Debug, Clone, Copy)]
struct Side<'a> {
    game: &'a Played,
    seat: usize,
    facts: &'a SeatFacts,
}

impl Played {
    fn seat_of(&self, user: &str) -> Option<usize> {
        self.seats
            .iter()
            .position(|seat| seat.user.as_deref() == Some(user))
    }

    fn side(&self, user: &str) -> Option<Side<'_>> {
        let seat = self.seat_of(user)?;
        Some(Side {
            game: self,
            seat,
            facts: self.facts.seats.get(seat)?,
        })
    }

    fn allied(&self, one: usize, other: usize) -> bool {
        self.facts
            .teams
            .as_ref()
            .is_some_and(|teams| teams.get(one).is_some() && teams.get(one) == teams.get(other))
    }
}

/// Every side `user` played of `kind`, oldest first.
fn sides<'a>(user: &str, kind: StatsGames, games: &'a [Played]) -> Vec<Side<'a>> {
    games
        .iter()
        .filter(|game| game.kind == kind)
        .filter_map(|game| game.side(user))
        .collect()
}

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

fn wins(sides: &[Side<'_>]) -> u32 {
    count(sides.iter().filter(|side| side.facts.won).count())
}

/// Everything about `user` in games of `kind`, for `reader`, who sees the accounts of `visible`. `games` holds every
/// game of `user` and those the comparison is made with; `waiting` games of `user` are not counted yet.
pub fn player_stats(
    user: &str,
    kind: StatsGames,
    reader: &str,
    visible: &BTreeSet<String>,
    games: &[Played],
    waiting: u32,
) -> PlayerStats {
    let own = sides(user, kind, games);
    let mut games_by_kind = BTreeMap::new();
    for game in games.iter().filter(|game| game.side(user).is_some()) {
        *games_by_kind.entry(game.kind).or_insert(0) += 1;
    }
    let styled: Vec<(&GameFacts, usize)> = own
        .iter()
        .map(|side| (&*side.game.facts, side.seat))
        .collect();
    PlayerStats {
        version: FACTS_VERSION,
        user: user.to_owned(),
        kind,
        games: count(own.len()),
        wins: wins(&own),
        games_by_kind,
        waiting,
        streak: count(own.iter().rev().take_while(|side| side.facts.won).count()),
        tables: tables(&own),
        figures: figures(user, kind, visible, games, &own),
        style: style(&styled),
        decks: decks(&own, user == reader),
        cards: cards(&own),
        hardest: hardest(own.iter().map(|side| side.facts)),
        records: records(&[user], kind, games),
        rivals: if kind == StatsGames::People {
            rivals(user, visible, games)
        } else {
            Vec::new()
        },
        recent: recent(&own),
    }
}

fn tables(own: &[Side<'_>]) -> Vec<StatsTable> {
    let mut tables: BTreeMap<(u32, bool), StatsTable> = BTreeMap::new();
    for side in own {
        let seats = count(side.game.facts.seats.len());
        let teams = side.game.facts.teams.as_ref();
        let sides = teams.map_or(seats, |teams| {
            count(teams.iter().collect::<BTreeSet<_>>().len())
        });
        let table = tables
            .entry((seats, teams.is_some()))
            .or_insert_with(|| StatsTable {
                seats,
                teams: teams.is_some(),
                games: 0,
                wins: 0,
                places: Vec::new(),
            });
        table.games += 1;
        table.wins += u32::from(side.facts.won);
        let place = usize::try_from(side.facts.place.max(1)).unwrap_or(1);
        let places = place.max(usize::try_from(sides).unwrap_or(1));
        if table.places.len() < places {
            table.places.resize(places, 0);
        }
        if let Some(times) = table.places.get_mut(place - 1) {
            *times += 1;
        }
    }
    tables.into_values().collect()
}

fn figures(
    user: &str,
    kind: StatsGames,
    visible: &BTreeSet<String>,
    games: &[Played],
    own: &[Side<'_>],
) -> Vec<StatFigure> {
    let others: Vec<&SeatFacts> = visible
        .iter()
        .filter(|other| other.as_str() != user)
        .flat_map(|other| sides(other, kind, games))
        .map(|side| side.facts)
        .collect();
    let average = |key| {
        let sum: f64 = others.iter().map(|seat| f64::from(seat.value(key))).sum();
        let average = sum / f64::from(count(others.len()));
        (!others.is_empty()).then(|| (average * 100.0).round() / 100.0)
    };
    StatKey::ALL
        .into_iter()
        .filter_map(|key| {
            let lowest = key == StatKey::LowestLife;
            // The first game to reach the best keeps it.
            let best = own.iter().rev().max_by_key(|side| {
                let value = side.facts.value(key);
                if lowest {
                    -i64::from(value)
                } else {
                    i64::from(value)
                }
            })?;
            let total = own
                .iter()
                .fold(0i32, |sum, side| sum.saturating_add(side.facts.value(key)));
            Some(StatFigure {
                key,
                games: count(own.len()),
                total,
                best: best.facts.value(key),
                best_game: best.game.id.clone(),
                others: average(key),
            })
        })
        .collect()
}

fn decks(own: &[Side<'_>], by_name: bool) -> Vec<StatsDeck> {
    let mut decks: BTreeMap<(Vec<String>, Option<&str>), StatsDeck> = BTreeMap::new();
    for side in own {
        let seat = side.game.seats.get(side.seat);
        let name = seat.and_then(|seat| seat.deck.as_deref());
        let shown = by_name || seat.is_some_and(|seat| seat.deck_public);
        let mut commanders = side.facts.commanders.clone();
        commanders.sort();
        let names: Vec<String> = commanders.iter().map(|card| card.name.clone()).collect();
        // Without a commander only the name tells decks apart, and only for those who may read it.
        let known = name.filter(|_| names.is_empty() && shown);
        let deck = decks.entry((names, known)).or_insert_with(|| StatsDeck {
            name: None,
            commanders,
            colors: side.facts.colors.clone(),
            games: 0,
            wins: 0,
            last_played: String::new(),
        });
        deck.games += 1;
        deck.wins += u32::from(side.facts.won);
        deck.last_played.clone_from(&side.game.date);
        deck.name = name.filter(|_| shown).map(str::to_owned);
    }
    let mut decks: Vec<StatsDeck> = decks.into_values().collect();
    decks.sort_by(|a, b| {
        (Reverse(a.games), Reverse(&a.last_played))
            .cmp(&(Reverse(b.games), Reverse(&b.last_played)))
    });
    decks.truncate(MAX_STATS_DECKS);
    decks
}

/// Sums `amount` of each card over `seats`: the card, the sum and the games it was not 0 in, highest first.
fn by_card<'a>(
    seats: impl Iterator<Item = &'a SeatFacts>,
    amount: impl Fn(&crate::facts::CardFacts) -> u32,
) -> Vec<(StatsCard, u32, u32)> {
    let mut cards: BTreeMap<&str, (&StatsCard, u32, u32)> = BTreeMap::new();
    for card in seats.flat_map(|seat| &seat.cards) {
        let amount = amount(card);
        if amount > 0 {
            let sum = cards.entry(&card.card.name).or_insert((&card.card, 0, 0));
            sum.1 = sum.1.saturating_add(amount);
            sum.2 += 1;
        }
    }
    let mut cards: Vec<_> = cards.into_values().collect();
    cards.sort_by_key(|(_, sum, games)| (Reverse(*sum), Reverse(*games)));
    cards
        .into_iter()
        .map(|(card, sum, games)| (card.clone(), sum, games))
        .collect()
}

fn cards(own: &[Side<'_>]) -> Vec<StatsCardCount> {
    let mut cards = by_card(own.iter().map(|side| side.facts), |card| card.casts);
    cards.truncate(MAX_STATS_CARDS);
    cards
        .into_iter()
        .map(|(card, count, games)| StatsCardCount { card, count, games })
        .collect()
}

fn hardest<'a>(seats: impl Iterator<Item = &'a SeatFacts>) -> Option<StatsCardDamage> {
    let (card, damage, games) = by_card(seats, |card| card.damage).into_iter().next()?;
    Some(StatsCardDamage {
        card,
        damage,
        games,
    })
}

fn line(side: &Side<'_>) -> StatsGame {
    StatsGame {
        game: side.game.id.clone(),
        date: side.game.date.clone(),
        turns: side.game.facts.turns,
        seats: count(side.game.facts.seats.len()),
        place: side.facts.place,
        won: side.facts.won,
        commanders: side.facts.commanders.clone(),
    }
}

fn recent(own: &[Side<'_>]) -> Vec<StatsGame> {
    own.iter().rev().take(MAX_STATS_GAMES).map(line).collect()
}

/// What `side` did to the seat `other` of the same game.
fn done<'a>(side: &Side<'a>, other: usize) -> Option<&'a Against> {
    side.facts.against(other)
}

/// The shared games of two accounts as pairs of sides, oldest first.
fn shared<'a>(one: &str, other: &str, games: &'a [Played]) -> Vec<(Side<'a>, Side<'a>)> {
    games
        .iter()
        .filter(|game| game.kind == StatsGames::People)
        .filter_map(|game| Some((game.side(one)?, game.side(other)?)))
        .collect()
}

fn knocked_out(by: &Side<'_>, other: &Side<'_>) -> u32 {
    u32::from(other.facts.out_by == Some(by.seat))
}

fn rivals(user: &str, visible: &BTreeSet<String>, games: &[Played]) -> Vec<StatsRival> {
    let mut rivals: Vec<StatsRival> = visible
        .iter()
        .filter(|other| other.as_str() != user)
        .filter_map(|other| {
            let pairs = shared(user, other, games);
            if pairs.is_empty() {
                return None;
            }
            let mut rival = StatsRival {
                user: other.clone(),
                games: count(pairs.len()),
                wins: 0,
                losses: 0,
                damage_to: 0,
                damage_from: 0,
                attacks_to: 0,
                attacks_from: 0,
                knocked_out: 0,
                knocked_out_by: 0,
            };
            for (own, theirs) in &pairs {
                rival.wins += u32::from(own.facts.won);
                rival.losses += u32::from(theirs.facts.won);
                if let Some(to) = done(own, theirs.seat) {
                    rival.damage_to += to.damage;
                    rival.attacks_to += to.attacks;
                }
                if let Some(from) = done(theirs, own.seat) {
                    rival.damage_from += from.damage;
                    rival.attacks_from += from.attacks;
                }
                rival.knocked_out += knocked_out(own, theirs);
                rival.knocked_out_by += knocked_out(theirs, own);
            }
            Some(rival)
        })
        .collect();
    rivals.sort_by_key(|rival| Reverse(rival.games));
    rivals
}

/// Two accounts in the games between people they shared.
pub fn between(one: &str, other: &str, games: &[Played]) -> StatsBetween {
    let pairs = shared(one, other, games);
    let side = |user: &str, first: bool| {
        let mut side = BetweenSide {
            user: user.to_owned(),
            wins: 0,
            damage: 0,
            knock_outs: 0,
            attacks: 0,
            attacks_all: 0,
            attacks_even: 0.0,
            removal: 0,
        };
        let mut even = 0u64;
        for (a, b) in &pairs {
            let (own, theirs) = if first { (a, b) } else { (b, a) };
            side.wins += u32::from(own.facts.won);
            side.knock_outs += knocked_out(own, theirs);
            if let Some(against) = done(own, theirs.seat) {
                side.damage += against.damage;
                side.attacks += against.attacks;
                side.attacks_all += against.attacks_all;
                side.removal += against.removal;
                even += u64::from(against.attacks_even);
            }
        }
        // Thousandths, told to a tenth.
        side.attacks_even = f64::from(u32::try_from(even.div_ceil(100)).unwrap_or(u32::MAX)) / 10.0;
        side
    };
    let own: Vec<Side<'_>> = pairs.iter().map(|(own, _)| *own).collect();
    StatsBetween {
        version: FACTS_VERSION,
        games: count(pairs.len()),
        allied: count(
            pairs
                .iter()
                .filter(|(a, b)| a.game.allied(a.seat, b.seat))
                .count(),
        ),
        neither: count(
            pairs
                .iter()
                .filter(|(a, b)| !a.facts.won && !b.facts.won)
                .count(),
        ),
        sides: [side(one, true), side(other, false)],
        recent: recent(&own),
    }
}

/// The value `side` set for the record `key`, the streak apart; `None` where the game cannot set it.
fn mark(key: RecordKey, side: &Side<'_>) -> Option<i32> {
    let of = |stat| Some(side.facts.value(stat)).filter(|value| *value > 0);
    match key {
        RecordKey::BiggestHit => of(StatKey::BiggestHit),
        RecordKey::MostDamage => of(StatKey::DamageToPlayers),
        RecordKey::FastestWin => {
            of(StatKey::Turns).filter(|_| side.facts.won && side.game.facts.seats.len() > 2)
        }
        RecordKey::LongestGame => i32::try_from(side.game.facts.turns).ok(),
        RecordKey::LowestLifeWon => side
            .facts
            .won
            .then(|| side.facts.value(StatKey::LowestLife)),
        RecordKey::MostKnockOuts => of(StatKey::KnockOuts),
        RecordKey::MostCreatures => of(StatKey::MostCreatures),
        RecordKey::MostTokens => of(StatKey::Tokens),
        RecordKey::MostExtraCards => of(StatKey::ExtraCards),
        RecordKey::MostLifeGained => of(StatKey::LifeGained),
        RecordKey::MostSpells => of(StatKey::SpellsCast),
        RecordKey::MostMana => of(StatKey::ManaSpent),
        RecordKey::MostCounterspells => of(StatKey::Counterspells),
        RecordKey::MostCreaturesKilled => of(StatKey::CreaturesKilled),
        RecordKey::WinStreak => None,
    }
}

/// The records `users` set in games of `kind`; the first to reach a value keeps it.
fn records(users: &[&str], kind: StatsGames, games: &[Played]) -> Vec<StatsRecord> {
    let mut best: BTreeMap<RecordKey, (i32, &str, Side<'_>)> = BTreeMap::new();
    let mut streaks: BTreeMap<&str, i32> = BTreeMap::new();
    for game in games.iter().filter(|game| game.kind == kind) {
        for user in users {
            let Some(side) = game.side(user) else {
                continue;
            };
            let streak = streaks.entry(user).or_default();
            *streak = if side.facts.won { *streak + 1 } else { 0 };
            for key in RecordKey::ALL {
                let value = if key == RecordKey::WinStreak {
                    Some(*streak).filter(|wins| *wins > 1)
                } else {
                    mark(key, &side)
                };
                let Some(value) = value else {
                    continue;
                };
                let low = matches!(key, RecordKey::FastestWin | RecordKey::LowestLifeWon);
                let better = best
                    .get(&key)
                    .is_none_or(|(held, ..)| if low { value < *held } else { value > *held });
                if better {
                    best.insert(key, (value, user, side));
                }
            }
        }
    }
    best.into_iter()
        .map(|(key, (value, user, side))| StatsRecord {
            key,
            value,
            holder: user.to_owned(),
            game: side.game.id.clone(),
            date: side.game.date.clone(),
            card: (key == RecordKey::BiggestHit)
                .then(|| side.facts.hit_card.clone())
                .flatten(),
        })
        .collect()
}

/// The accounts `reader` may open with the records among them; `visible` holds the reader too.
pub fn circle(
    reader: &str,
    sharing: bool,
    visible: &BTreeSet<String>,
    games: &[Played],
) -> StatsCircle {
    let row = |user: &str| {
        let own = sides(user, StatsGames::People, games);
        let styled: Vec<(&GameFacts, usize)> = own
            .iter()
            .map(|side| (&*side.game.facts, side.seat))
            .collect();
        StatsPlayer {
            user: user.to_owned(),
            games: count(own.len()),
            wins: wins(&own),
            together: count(
                own.iter()
                    .filter(|side| side.game.seat_of(reader).is_some())
                    .count(),
            ),
            last_played: own.last().map(|side| side.game.date.clone()),
            style: style(&styled).axes.into_iter().next(),
        }
    };
    let mut others: Vec<StatsPlayer> = visible
        .iter()
        .filter(|user| user.as_str() != reader)
        .map(|user| row(user))
        .collect();
    others.sort_by_key(|player| Reverse(player.together));
    let users: Vec<&str> = visible.iter().map(String::as_str).collect();
    let mut players = vec![row(reader)];
    players.append(&mut others);
    StatsCircle {
        version: FACTS_VERSION,
        sharing,
        players,
        records: records(&users, StatsGames::People, games),
    }
}

/// One game with every seat; of a person outside `visible`, one without an account included, only the name, the place and
/// the commanders are told. `own` is the seat of a reader without an account, who may see it.
pub fn game_stats(game: &Played, visible: &BTreeSet<String>, own: Option<usize>) -> GameStats {
    let open = |index: usize| {
        game.seats.get(index).is_some_and(|seat| {
            seat.bot
                || own == Some(index)
                || seat
                    .user
                    .as_ref()
                    .is_some_and(|user| visible.contains(user))
        })
    };
    let seats = game
        .seats
        .iter()
        .zip(&game.facts.seats)
        .enumerate()
        .map(|(index, (seat, facts))| {
            let shown = open(index);
            let against = facts
                .against
                .iter()
                .filter(|one| open(one.seat) && one.damage + one.attacks + one.removal > 0)
                .map(|one| SeatAgainst {
                    seat: PlayerId::from_index(one.seat),
                    damage: one.damage,
                    attacks: one.attacks,
                    removal: one.removal,
                });
            SeatStats {
                seat: PlayerId::from_index(index),
                name: seat.name.clone(),
                user: seat.user.clone().filter(|_| shown),
                bot: seat.bot,
                place: facts.place,
                commanders: facts.commanders.clone(),
                out_on_turn: facts.out_on_turn.filter(|_| shown),
                out_by: facts
                    .out_by
                    .filter(|by| shown && open(*by))
                    .map(PlayerId::from_index),
                values: if shown {
                    facts.values.clone()
                } else {
                    BTreeMap::new()
                },
                against: if shown { against.collect() } else { Vec::new() },
                hurt_on_turn: facts.hurt_on_turn.filter(|_| shown),
                hardest: hardest(std::iter::once(facts)).filter(|_| shown),
                hit_card: facts.hit_card.clone().filter(|_| shown),
            }
        })
        .collect();
    GameStats {
        version: FACTS_VERSION,
        game: game.id.clone(),
        kind: game.kind,
        date: game.date.clone(),
        turns: game.facts.turns,
        seats,
    }
}
