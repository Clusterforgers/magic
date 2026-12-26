//! Bodies of the player statistics (`/api/stats`): what finished games say about the accounts that played them.
//!
//! Every number comes from the stored log of finished games (`docs/player-stats.md`, Facts). Shares are sent as counts
//! ("2 of 3"), never as percentages, so a page can say how few games they rest on. An account that the asker may not see
//! is left out everywhere; where a game needs a seat for it, the seat has no `user`.

use std::collections::BTreeMap;

use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::ReplayMoment;

/// The most cards a player's list of favourite cards names.
pub const MAX_STATS_CARDS: usize = 8;

/// The most decks a player's page lists.
pub const MAX_STATS_DECKS: usize = 20;

/// The most games a player's page and a page of two accounts list.
pub const MAX_STATS_GAMES: usize = 20;

/// The three kinds of games, which are never mixed in one number.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize, TS,
)]
#[serde(rename_all = "snake_case")]
pub enum StatsGames {
    /// Two or more people at the table, with or without bots beside them.
    #[default]
    People,
    /// One person against bots.
    Bots,
    /// Fights of the campaign (Delves).
    Delves,
}

/// One thing counted for one seat in one game. The words and the unit belong to the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum StatKey {
    /// Damage dealt to opponents by the seat's sources. An opponent is a player of another team.
    DamageToPlayers,
    /// The part of `damage_to_players` dealt in combat by attacking creatures.
    CombatDamage,
    /// The part of `damage_to_players` dealt in combat by commanders the seat controlled.
    CommanderDamage,
    /// Damage the seat's sources dealt to creatures of opponents.
    DamageToCreatures,
    /// Damage dealt to the seat by sources of opponents.
    DamageTaken,
    /// The most damage one source of the seat dealt to one player at once.
    BiggestHit,
    /// Creatures of opponents that died to the seat: by damage or -1/-1 it dealt, or by its spells and abilities.
    CreaturesKilled,
    /// Creatures the seat controlled that went from the battlefield to a graveyard, tokens too.
    CreaturesLost,
    /// Spells the seat cast, its commander too; copies do not count.
    SpellsCast,
    /// Creature spells among them. A card of two types counts once in each.
    CreatureSpells,
    /// Instants among them.
    InstantSpells,
    /// Sorceries among them.
    SorcerySpells,
    /// Artifacts among them.
    ArtifactSpells,
    /// Enchantments among them.
    EnchantmentSpells,
    /// Planeswalkers among them.
    PlaneswalkerSpells,
    /// Times the seat cast a commander.
    CommanderCasts,
    /// Spells of opponents the seat countered.
    Counterspells,
    /// Permanents of opponents that left the battlefield through the seat's spells and abilities, but not by damage.
    Removal,
    /// Turns the seat had.
    Turns,
    /// Its turns with at least one attack.
    AttackTurns,
    /// Attacking creatures it declared.
    Attacks,
    /// Creatures that could have attacked in the seat's declare attackers steps and stayed home, one per creature and
    /// turn: untapped, not summoning sick, with a printed power above 0 and without defender.
    AttacksLeft,
    /// Blocks it declared, one per blocking creature.
    Blocks,
    /// Cards drawn beyond the first in each of its own draw steps (the opening hand does not count).
    ExtraCards,
    /// Lands it played.
    LandsPlayed,
    /// Turns without a land played, among its first six.
    LandsMissed,
    /// Mana it spent.
    ManaSpent,
    /// Mana it made and lost unspent.
    ManaLost,
    /// Lands that were still untapped when its next turn began, summed over its turns.
    LandsIdle,
    /// Tokens made under its control.
    Tokens,
    /// The most creatures it controlled at once.
    MostCreatures,
    /// Life it gained.
    LifeGained,
    /// Its lowest life total.
    LowestLife,
    /// Opponents it knocked out: the last damage, life loss, poison or effect that ended them was the seat's.
    KnockOuts,
    /// 1 when it dealt the first damage of the game to an opponent, else 0.
    FirstBlood,
    /// Mulligans it took.
    Mulligans,
}

impl StatKey {
    /// Every thing counted, in its order.
    pub const ALL: [StatKey; 36] = [
        StatKey::DamageToPlayers,
        StatKey::CombatDamage,
        StatKey::CommanderDamage,
        StatKey::DamageToCreatures,
        StatKey::DamageTaken,
        StatKey::BiggestHit,
        StatKey::CreaturesKilled,
        StatKey::CreaturesLost,
        StatKey::SpellsCast,
        StatKey::CreatureSpells,
        StatKey::InstantSpells,
        StatKey::SorcerySpells,
        StatKey::ArtifactSpells,
        StatKey::EnchantmentSpells,
        StatKey::PlaneswalkerSpells,
        StatKey::CommanderCasts,
        StatKey::Counterspells,
        StatKey::Removal,
        StatKey::Turns,
        StatKey::AttackTurns,
        StatKey::Attacks,
        StatKey::AttacksLeft,
        StatKey::Blocks,
        StatKey::ExtraCards,
        StatKey::LandsPlayed,
        StatKey::LandsMissed,
        StatKey::ManaSpent,
        StatKey::ManaLost,
        StatKey::LandsIdle,
        StatKey::Tokens,
        StatKey::MostCreatures,
        StatKey::LifeGained,
        StatKey::LowestLife,
        StatKey::KnockOuts,
        StatKey::FirstBlood,
        StatKey::Mulligans,
    ];
}

/// One counted thing over a player's games.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct StatFigure {
    /// What is counted.
    pub key: StatKey,
    /// How many games the figure rests on.
    pub games: u32,
    /// The sum over those games.
    pub total: i32,
    /// The highest value of one game; for `lowest_life` the lowest.
    pub best: i32,
    /// The game of `best`.
    pub best_game: String,
    /// What the same thing averages per seat over the games of everybody else the asker can see, for a comparison;
    /// left out when nobody else has a game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub others: Option<f64>,
}

/// Places at tables of one size, teams apart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StatsTable {
    /// Seats at the table, bots too.
    pub seats: u32,
    /// Whether the table played in teams.
    pub teams: bool,
    /// Games played.
    pub games: u32,
    /// Games won; a team's win counts for each member.
    pub wins: u32,
    /// How often each place was reached, first place first. Players who go out at the same moment share the better place;
    /// everyone still in shares first place in a draw. In a game of teams a place is the team's.
    pub places: Vec<u32>,
}

/// A card on a page.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct StatsCard {
    /// The card's name.
    pub name: String,
    /// The Scryfall oracle id, for its picture; left out for a card without one, such as a token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub oracle_id: Option<String>,
}

/// Games of a player with one deck. Decks are told apart by their commanders, and by their name where there is none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StatsDeck {
    /// The name the deck last had. Only its own player and, for a public list, everybody sees it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// Its commanders; empty outside Commander.
    pub commanders: Vec<StatsCard>,
    /// The color identity of the commanders; empty for a colorless deck or one without commanders.
    pub colors: Vec<Color>,
    /// Games played with it.
    pub games: u32,
    /// Games won with it.
    pub wins: u32,
    /// When it was last played, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub last_played: String,
}

/// A card a player cast, and how often. Cards cast face down are never named.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StatsCardCount {
    /// The card.
    #[serde(flatten)]
    pub card: StatsCard,
    /// Times it was cast.
    pub count: u32,
    /// Games it was cast in.
    pub games: u32,
}

/// The card that did the most damage to players.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StatsCardDamage {
    /// The card.
    #[serde(flatten)]
    pub card: StatsCard,
    /// Its damage to players.
    pub damage: u32,
    /// Games it dealt damage in.
    pub games: u32,
}

/// An axis of playing style. Each runs from -100 to 100 and is measured against fixed marks, so a value never moves
/// because somebody else played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum StyleKey {
    /// -100 builds and holds back, 100 attacks: how many of the creatures that could attack did.
    Attack,
    /// -100 patient, 100 fast: how early the damage to players comes.
    Pace,
    /// -100 attacks everybody alike, 100 stays on one target: how the attacks spread over the living opponents.
    Focus,
    /// -100 plays threats, 100 plays answers: counterspells and removal against creatures and other permanents.
    Answers,
    /// -100 many small creatures, 100 one big one: the size of a hit and the number of attackers.
    Size,
}

/// Where a player stands on one axis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StyleValue {
    /// The axis.
    pub key: StyleKey,
    /// From -100 to 100; few games pull it towards 0.
    pub value: i32,
    /// How sure it is that the player leans to that side, from 0 to 100: how many games there are and how well they
    /// agree. A value near 0 is never sure.
    pub sure: u32,
    /// The games it rests on.
    pub games: u32,
}

/// The playing style of an account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StatsStyle {
    /// How many games it takes before a style shows.
    pub needed: u32,
    /// The axes, surest first; empty before there are enough games.
    pub axes: Vec<StyleValue>,
}

/// A record of one player or of the circle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RecordKey {
    /// The most damage one source dealt to one player at once; `card` names the source.
    BiggestHit,
    /// The most damage to players in one game.
    MostDamage,
    /// The fewest turns of the winner in a game won; games of three or more seats only.
    FastestWin,
    /// The most turns of the table in one game.
    LongestGame,
    /// The lowest life a later winner had.
    LowestLifeWon,
    /// The most players knocked out in one game.
    MostKnockOuts,
    /// The most creatures at once.
    MostCreatures,
    /// The most tokens made in one game.
    MostTokens,
    /// The most cards drawn beyond the turn's in one game.
    MostExtraCards,
    /// The most life gained in one game.
    MostLifeGained,
    /// The most spells cast in one game.
    MostSpells,
    /// The most mana spent in one game.
    MostMana,
    /// The most spells countered in one game.
    MostCounterspells,
    /// The most creatures of others killed in one game.
    MostCreaturesKilled,
    /// The most games won in a row; `game` is the last of them.
    WinStreak,
}

impl RecordKey {
    /// Every record, in its order.
    pub const ALL: [RecordKey; 15] = [
        RecordKey::BiggestHit,
        RecordKey::MostDamage,
        RecordKey::FastestWin,
        RecordKey::LongestGame,
        RecordKey::LowestLifeWon,
        RecordKey::MostKnockOuts,
        RecordKey::MostCreatures,
        RecordKey::MostTokens,
        RecordKey::MostExtraCards,
        RecordKey::MostLifeGained,
        RecordKey::MostSpells,
        RecordKey::MostMana,
        RecordKey::MostCounterspells,
        RecordKey::MostCreaturesKilled,
        RecordKey::WinStreak,
    ];
}

/// One record with its holder, game and date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StatsRecord {
    /// What the record is for.
    pub key: RecordKey,
    /// The record.
    pub value: i32,
    /// The username of who holds it; the first to reach it keeps it.
    pub holder: String,
    /// The game it was set in.
    pub game: String,
    /// When that game ended, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub date: String,
    /// The card behind it, where one did it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub card: Option<StatsCard>,
}

/// What a player and one other account did in the games they shared, seen from the player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StatsRival {
    /// The other account.
    pub user: String,
    /// Games both finished at one table.
    pub games: u32,
    /// Of these, the games the player won; for two on one team also the ones they won together.
    pub wins: u32,
    /// Of these, the games the other won.
    pub losses: u32,
    /// Damage the player dealt to the other.
    pub damage_to: u32,
    /// Damage the other dealt to the player.
    pub damage_from: u32,
    /// Creatures the player attacked the other with.
    pub attacks_to: u32,
    /// Creatures the other attacked the player with.
    pub attacks_from: u32,
    /// Times the player knocked the other out.
    pub knocked_out: u32,
    /// Times the other knocked the player out.
    pub knocked_out_by: u32,
}

/// One finished game in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StatsGame {
    /// The game's id; its replay is `GET /api/games/{id}/replay`.
    pub game: String,
    /// When it ended, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub date: String,
    /// Turns of the table.
    pub turns: u32,
    /// Seats at the table.
    pub seats: u32,
    /// The player's place, 1 for the winner.
    pub place: u32,
    /// Whether the player won.
    pub won: bool,
    /// The player's commanders.
    pub commanders: Vec<StatsCard>,
}

/// The answer of `GET /api/stats/players/{user}?games=people|bots|delves`: everything about one account.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct PlayerStats {
    /// The version of the definitions the numbers were counted with.
    pub version: u32,
    /// The account's username.
    pub user: String,
    /// Which games are counted.
    pub kind: StatsGames,
    /// Finished games of this kind.
    pub games: u32,
    /// Games won.
    pub wins: u32,
    /// The finished games of each kind, so a page knows which it can offer; a kind without games is left out.
    #[ts(as = "BTreeMap<StatsGames, u32>")]
    pub games_by_kind: BTreeMap<StatsGames, u32>,
    /// Finished games of this kind that are not counted yet; they are added in the background.
    pub waiting: u32,
    /// Games won in a row up to the last one; 0 after a game not won.
    pub streak: u32,
    /// Places by table size, smallest first.
    pub tables: Vec<StatsTable>,
    /// The counted things, in the order of `StatKey`; empty without games.
    pub figures: Vec<StatFigure>,
    /// The playing style.
    pub style: StatsStyle,
    /// The decks, most played first, at most 20.
    pub decks: Vec<StatsDeck>,
    /// The cards cast most, lands left out, at most 8.
    pub cards: Vec<StatsCardCount>,
    /// The card that dealt the most damage to players; left out when none did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hardest: Option<StatsCardDamage>,
    /// The player's own bests, in the order of `RecordKey`; one that was never reached is left out.
    pub records: Vec<StatsRecord>,
    /// The accounts the player shared a table with, most games first; empty outside `people`.
    pub rivals: Vec<StatsRival>,
    /// The last games, newest first, at most 20.
    pub recent: Vec<StatsGame>,
}

/// An account whose statistics the asker may open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StatsPlayer {
    /// The username.
    pub user: String,
    /// Finished games between people the account played.
    pub games: u32,
    /// Games won among them.
    pub wins: u32,
    /// Games among them that the asker shared; for the asker's own row all of them.
    pub together: u32,
    /// When it last finished one, as `YYYY-MM-DDTHH:MM:SSZ` (UTC); left out before the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_played: Option<String>,
    /// The surest axis of its style; left out before there are enough games.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub style: Option<StyleValue>,
}

/// The answer of `GET /api/stats/players`: the asker first, then the accounts it finished a game with, most games
/// together first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StatsCircle {
    /// The version of the definitions the numbers were counted with.
    pub version: u32,
    /// Whether the asker's own statistics are shown to others (`PUT /api/stats/sharing`).
    pub sharing: bool,
    /// The accounts.
    pub players: Vec<StatsPlayer>,
    /// The records among these accounts in games between people, in the order of `RecordKey`.
    pub records: Vec<StatsRecord>,
}

/// The answer of `GET /api/stats/circle`: the circle with everybody's numbers in games between people.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct CircleStats {
    /// Who is in it, and the records.
    pub circle: StatsCircle,
    /// The statistics of each account of the circle, in its order.
    pub players: Vec<PlayerStats>,
}

/// A moment of one of a player's games.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BestMoment {
    /// The game, whose replay is at `/replay/{id}`.
    pub game: String,
    /// When it ended, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub date: String,
    /// Every seat's name, in seat order.
    pub names: Vec<String>,
    /// The moment.
    pub moment: ReplayMoment,
}

/// The answer of `GET /api/stats/players/{user}/moments`: the best moments of a player over all games of one kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BestMoments {
    /// The moments, the best first.
    pub moments: Vec<BestMoment>,
}

/// One side of two accounts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct BetweenSide {
    /// The username.
    pub user: String,
    /// Games among the shared ones this account won.
    pub wins: u32,
    /// Damage it dealt to the other.
    pub damage: u32,
    /// Times it knocked the other out.
    pub knock_outs: u32,
    /// Creatures it attacked the other with.
    pub attacks: u32,
    /// Creatures it attacked anybody with while the other was in the game.
    pub attacks_all: u32,
    /// What `attacks` would be with every attack spread evenly over the opponents then in the game.
    pub attacks_even: f64,
    /// Permanents and spells of the other it removed or countered.
    pub removal: u32,
}

/// The answer of `GET /api/stats/between/{user}/{other}`: two accounts in the games between people they shared.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct StatsBetween {
    /// The version of the definitions the numbers were counted with.
    pub version: u32,
    /// Games both finished at one table.
    pub games: u32,
    /// Of these, the games they played on one team. Only `games`, `wins` and `recent` count these.
    pub allied: u32,
    /// Of these, the games neither won.
    pub neither: u32,
    /// The two accounts, in the order of the path.
    pub sides: [BetweenSide; 2],
    /// The shared games as the first account played them, newest first, at most 20.
    pub recent: Vec<StatsGame>,
}

/// What one seat did to another in one game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SeatAgainst {
    /// The other seat.
    pub seat: PlayerId,
    /// Damage dealt to it.
    pub damage: u32,
    /// Creatures it was attacked with.
    pub attacks: u32,
    /// Its permanents and spells removed or countered.
    pub removal: u32,
}

/// One seat of a finished game with what the log says about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SeatStats {
    /// The seat.
    pub seat: PlayerId,
    /// The seat's name at the table.
    pub name: String,
    /// The account, when one sits there and the asker may see it; a person's seat without an account (a guest, or an
    /// account since removed) tells its name, its place and its commanders only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub user: Option<String>,
    /// Whether a bot played it.
    pub bot: bool,
    /// Its place, 1 for the winner.
    pub place: u32,
    /// Its commanders.
    pub commanders: Vec<StatsCard>,
    /// The table's turn it went out on; left out for a seat that did not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub out_on_turn: Option<u32>,
    /// The seat that knocked it out; left out when nobody did, as when it conceded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub out_by: Option<PlayerId>,
    /// The table's turn an opponent first dealt it damage; left out when none ever did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hurt_on_turn: Option<u32>,
    /// The counted things that are not 0, and `lowest_life` always; empty for an account that hides its statistics.
    #[ts(as = "BTreeMap<StatKey, i32>")]
    pub values: BTreeMap<StatKey, i32>,
    /// What it did to each other seat, those it did nothing to left out; empty for an account that hides them.
    pub against: Vec<SeatAgainst>,
    /// Its card that dealt the most damage to players.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hardest: Option<StatsCardDamage>,
    /// The card behind its `biggest_hit`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hit_card: Option<StatsCard>,
}

/// The answer of `GET /api/stats/games/{id}`, for an account that held a seat in the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GameStats {
    /// The version of the definitions the numbers were counted with.
    pub version: u32,
    /// The game's id.
    pub game: String,
    /// Which kind of game it was.
    pub kind: StatsGames,
    /// When it ended, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub date: String,
    /// Turns of the table.
    pub turns: u32,
    /// The seats in seat order.
    pub seats: Vec<SeatStats>,
}

/// The body of `GET` and `PUT /api/stats/sharing`: "Show my stats to people I have played with".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StatsSharing {
    /// Whether the accounts this one finished a game with see its statistics; on until changed.
    pub show: bool,
}
