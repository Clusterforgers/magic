//! `GET /api/reads/share`: ten of the most played cards nobody has confirmed, for each reader others while there are
//! enough (`docs/server.md`, Shares). A share is worked out from what is stored (accounts, verdicts, passes, ranks,
//! decks) and kept nowhere, so an account sees the same one on every device.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use axum::Json;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode};
use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveTime, Utc};
use mtg_cards::ReadState;
use mtg_db::DraftKey;
use mtg_import::ids::OracleId;
use mtg_protocol::rest::{ReadQueueCard, ReadShare, ShareAwayBody};
use sha2::{Digest, Sha256};
use sqlx::types::uuid::Uuid;

use crate::api::{ApiError, read_json_limited};
use crate::card_api::failed;
use crate::reads::{Session, session};
use crate::server::AppState;

/// How many cards a share holds.
const SHARE: usize = 10;

/// Largest body that names a week.
const AWAY_BODY_LIMIT: usize = 256;

/// A card nobody has confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Open {
    id: OracleId,
    /// Its popularity, 1 for the most played; a card without a rank comes after all with one.
    rank: Option<u32>,
}

/// An account the cards are shared out to.
#[derive(Debug, Clone, Default)]
struct Reader {
    user: Uuid,
    /// How many cards it read or passed this week.
    done: usize,
    /// The cards it left to others in earlier weeks.
    passed: HashSet<OracleId>,
    /// The cards of its decks.
    holds: HashSet<OracleId>,
}

impl Reader {
    /// How many cards its share still lacks.
    fn quota(&self) -> usize {
        SHARE.saturating_sub(self.done)
    }
}

/// The Monday of the week of `now` (UTC).
fn monday_of(now: DateTime<Utc>) -> NaiveDate {
    let day = now.date_naive();
    day.checked_sub_days(Days::new(day.weekday().num_days_from_monday().into()))
        .unwrap_or(day)
}

/// How strongly `card` goes to `user` in this week: fixed for the three, and even over the accounts.
fn pull(week: NaiveDate, user: Uuid, card: &OracleId) -> [u8; 32] {
    let mut digest = Sha256::new();
    digest.update(week.num_days_from_ce().to_be_bytes());
    digest.update(user.as_bytes());
    digest.update(card.as_str().as_bytes());
    digest.finalize().into()
}

/// The order of popularity: cards with a rank first, by it.
fn by_popularity(card: &Open) -> (bool, Option<u32>) {
    (card.rank.is_none(), card.rank)
}

/// What is left of the share of `me` this week, most played first. Each card, from the most played on, goes to the
/// reader with room it pulls most to; among cards of one rank those a reader's decks hold go first, to that reader.
/// A verdict of a reader takes its card and one place of its quota, so nobody's other cards move. When the cards do
/// not go round, `me` also gets the most played ones of others.
fn share_of(week: NaiveDate, me: Uuid, open: &[Open], readers: &[Reader]) -> Vec<OracleId> {
    let Some(mine) = readers.iter().position(|reader| reader.user == me) else {
        return Vec::new();
    };
    let mut cards: Vec<&Open> = open.iter().collect();
    cards.sort_by_key(|card| (by_popularity(card), card.id.as_str()));
    let mut room: Vec<usize> = readers.iter().map(Reader::quota).collect();
    let mut taken: Vec<&Open> = Vec::new();
    for tied in cards.chunk_by(|a, b| a.rank == b.rank) {
        let mut left: Vec<&Open> = tied.to_vec();
        for held in [true, false] {
            if room[mine] == 0 {
                break;
            }
            left.retain(|card| {
                let to = (0..readers.len())
                    .filter(|&at| room[at] > 0 && !readers[at].passed.contains(&card.id))
                    .filter(|&at| !held || readers[at].holds.contains(&card.id))
                    .max_by_key(|&at| pull(week, readers[at].user, &card.id));
                if let Some(at) = to {
                    room[at] -= 1;
                    if at == mine {
                        taken.push(card);
                    }
                }
                to.is_none()
            });
        }
    }
    let reader = &readers[mine];
    let order = |card: &&Open| {
        (
            by_popularity(card),
            Reverse(reader.holds.contains(&card.id)),
        )
    };
    if room[mine] > 0 {
        let own: HashSet<&str> = taken.iter().map(|card| card.id.as_str()).collect();
        let mut others: Vec<&Open> = cards
            .into_iter()
            .filter(|card| !own.contains(card.id.as_str()) && !reader.passed.contains(&card.id))
            .collect();
        others.sort_by_key(order);
        taken.extend(others.into_iter().take(room[mine]));
    }
    taken.sort_by_key(order);
    taken.into_iter().map(|card| card.id.clone()).collect()
}

impl Session<'_> {
    /// The accounts with a live session, this one and those who read since `since`, each with the cards it did.
    async fn readers(
        &self,
        signed_in: Vec<Uuid>,
        since: DateTime<Utc>,
    ) -> Result<HashMap<Uuid, Reader>, ApiError> {
        Ok(self
            .cards
            .database()
            .reads()
            .readers_since(since)
            .await
            .map_err(|error| failed(&error))?
            .into_iter()
            .map(|row| (row.user_id, usize::try_from(row.cards).unwrap_or(SHARE)))
            .chain(
                signed_in
                    .into_iter()
                    .chain([self.user])
                    .map(|user| (user, 0)),
            )
            .fold(HashMap::new(), |mut all, (user, cards)| {
                let reader = all.entry(user).or_insert_with(|| Reader {
                    user,
                    ..Reader::default()
                });
                reader.done += cards;
                all
            }))
    }

    /// Tells each reader the cards it passed before and those its decks hold; gives the cards passed since `since`.
    async fn tell(
        &self,
        readers: &mut HashMap<Uuid, Reader>,
        ids: &[OracleId],
        keys: &[DraftKey],
        since: DateTime<Utc>,
    ) -> Result<HashSet<OracleId>, ApiError> {
        let users: Vec<Uuid> = readers.keys().copied().collect();
        // A card passed this week rests until the next one: handed on at once it would push the cards of others along.
        let mut resting = HashSet::new();
        for pass in self
            .cards
            .database()
            .reads()
            .passes_on(keys)
            .await
            .map_err(|error| failed(&error))?
        {
            if pass.passed_at >= since {
                resting.insert(pass.oracle_id);
            } else if let Some(reader) = readers.get_mut(&pass.user_id) {
                reader.passed.insert(pass.oracle_id);
            }
        }
        for (user, card) in self
            .cards
            .database()
            .decks()
            .holders_of(&users, ids)
            .await
            .map_err(|error| failed(&error))?
        {
            if let Some(reader) = readers.get_mut(&user) {
                reader.holds.insert(card);
            }
        }
        Ok(resting)
    }

    /// The share of this account at `now`; `signed_in` are the accounts with a live session. Whoever read this week
    /// is a reader too.
    async fn share(&self, signed_in: Vec<Uuid>, now: DateTime<Utc>) -> Result<ReadShare, ApiError> {
        let week = monday_of(now);
        let next = week.checked_add_days(Days::new(7)).unwrap_or(week);
        let db = self.cards.database();
        let served = self.cards.waiting_reads().served(self.cards).await?;
        let since = week.and_time(NaiveTime::MIN).and_utc();
        let mut readers = self.readers(signed_in, since).await?;
        let done = readers
            .get(&self.user)
            .map_or(0, |reader| reader.done.min(SHARE));
        let mut share = ReadShare {
            cards: Vec::new(),
            done: u32::try_from(done).unwrap_or(u32::MAX),
            week: week.to_string(),
            next: next.to_string(),
            judging: served.judging,
            away: db
                .reads()
                .share_is_away(self.user, week)
                .await
                .map_err(|error| failed(&error))?,
        };
        // Half a list would be another share a moment later.
        if served.judging > 0 || done == SHARE {
            return Ok(share);
        }
        let ids: Vec<OracleId> = served
            .cards
            .iter()
            .map(|card| card.oracle_id.clone())
            .collect();
        let keys: Vec<DraftKey> = served
            .cards
            .iter()
            .map(|card| DraftKey {
                oracle_id: card.oracle_id.clone(),
                read_hash: card.read_hash.clone(),
            })
            .collect();
        let ranks = db.ranks().of(&ids).await.map_err(|error| failed(&error))?;
        let resting = self.tell(&mut readers, &ids, &keys, since).await?;
        let open: Vec<Open> = ids
            .iter()
            .filter(|id| !resting.contains(*id))
            .map(|id| Open {
                id: id.clone(),
                rank: ranks.get(id).copied(),
            })
            .collect();
        let readers: Vec<Reader> = readers.into_values().collect();
        let known: HashMap<&OracleId, _> = served
            .cards
            .iter()
            .map(|card| (&card.oracle_id, card))
            .collect();
        let holds = readers.iter().find(|reader| reader.user == self.user);
        share.cards = share_of(week, self.user, &open, &readers)
            .into_iter()
            .filter_map(|id| {
                let card = known.get(&id)?;
                Some(ReadQueueCard {
                    oracle_id: id.to_string(),
                    name: card.name.clone(),
                    read_hash: card.read_hash.clone(),
                    state: ReadState::Pending,
                    differs: card.differs,
                    rank: ranks.get(&id).copied(),
                    in_decks: holds.is_some_and(|reader| reader.holds.contains(&id)),
                })
            })
            .collect();
        Ok(share)
    }
}

/// `GET /api/reads/share`: what is left of the account's ten cards of this week, and how many it has done.
pub(crate) async fn share(
    State(app): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ReadShare>, ApiError> {
    let s = session(&app, &headers).await?;
    let signed_in = app.auth().signed_in().await?;
    Ok(Json(s.share(signed_in, Utc::now()).await?))
}

/// `PUT /api/reads/share/away`: the account puts the invitation of this week's share away, on every device.
pub(crate) async fn put_away(
    State(app): State<AppState>,
    request: Request,
) -> Result<StatusCode, ApiError> {
    if app.stopping() {
        return Err(ApiError::unavailable());
    }
    let headers = request.headers().clone();
    let s = session(&app, &headers).await?;
    let body: ShareAwayBody = read_json_limited(request, AWAY_BODY_LIMIT).await?;
    let week = monday_of(Utc::now());
    if body.week != week.to_string() {
        return Err(ApiError::invalid("that is not the week of the share"));
    }
    s.cards
        .database()
        .reads()
        .put_share_away(s.user, week)
        .await
        .map_err(|error| failed(&error))?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests;
