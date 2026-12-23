//! How long choices take, as sums: answers per kind of choice and whole announcements of spells and abilities, by
//! release, day and time bucket (`docs/server.md`, Choice times). No row leads back to a player or a game.

use std::time::Duration;

use chrono::NaiveDate;
use sqlx::PgPool;

use crate::error::DbError;

/// The time buckets' upper bounds in milliseconds; the last bucket has none.
const BOUNDS_MS: [u128; BUCKETS - 1] = [
    500, 1_000, 2_000, 3_000, 5_000, 7_000, 10_000, 15_000, 30_000, 60_000, 120_000,
];

/// How many time buckets there are.
pub const BUCKETS: usize = 12;

/// The first bucket of times of 10 seconds and more.
pub const TEN_SECONDS: usize = 7;

/// The most questions a flow is counted with; one with more counts as this many.
pub const MAX_QUESTIONS: u8 = 10;

/// The longest release name stored, in characters.
pub const MAX_RELEASE_CHARS: usize = 32;

/// The bucket `time` falls into.
pub fn bucket_of(time: Duration) -> usize {
    let ms = time.as_millis();
    BOUNDS_MS.iter().filter(|bound| **bound <= ms).count()
}

/// The words of a bucket, such as `3-5 s`.
pub const fn bucket_words(bucket: usize) -> &'static str {
    match bucket {
        0 => "< 0.5 s",
        1 => "0.5-1 s",
        2 => "1-2 s",
        3 => "2-3 s",
        4 => "3-5 s",
        5 => "5-7 s",
        6 => "7-10 s",
        7 => "10-15 s",
        8 => "15-30 s",
        9 => "30-60 s",
        10 => "1-2 min",
        _ => "> 2 min",
    }
}

/// The class of device an answer came from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Device {
    /// A phone.
    Phone,
    /// Anything larger than a phone.
    Larger,
    /// The client did not say.
    #[default]
    Unknown,
}

impl Device {
    /// The word stored for it.
    pub const fn word(self) -> &'static str {
        match self {
            Device::Phone => "phone",
            Device::Larger => "larger",
            Device::Unknown => "unknown",
        }
    }
}

/// How an announced spell or ability ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FlowOutcome {
    /// It was cast or activated.
    Finished,
    /// Its player backed out of it.
    Cancelled,
    /// It was cast or activated and then taken back.
    TakenBack,
}

impl FlowOutcome {
    /// The word stored for it.
    pub const fn word(self) -> &'static str {
        match self {
            FlowOutcome::Finished => "finished",
            FlowOutcome::Cancelled => "cancelled",
            FlowOutcome::TakenBack => "taken-back",
        }
    }
}

/// What the answers of one sum have in common.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChoiceKey {
    /// The day of the answers (UTC).
    pub day: NaiveDate,
    /// The name of the kind of choice (`DecisionKind::name`).
    pub kind: &'static str,
    /// The class of device.
    pub device: Device,
    /// The time bucket ([`bucket_of`]).
    pub bucket: usize,
}

/// What the flows of one sum have in common.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FlowKey {
    /// The day of the flows (UTC).
    pub day: NaiveDate,
    /// Questions answered after the first press, at most [`MAX_QUESTIONS`].
    pub questions: u8,
    /// The time bucket from the first press to the last answer.
    pub bucket: usize,
    /// How the flows ended.
    pub outcome: FlowOutcome,
}

/// The answers of one release to one kind of choice, over its days.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceSum {
    /// The release.
    pub release: String,
    /// The name of the kind of choice.
    pub kind: String,
    /// The time bucket.
    pub bucket: usize,
    /// How many answers.
    pub count: u64,
}

/// The flows of one release that ended one way, over its days.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowSum {
    /// The release.
    pub release: String,
    /// Questions answered after the first press.
    pub questions: u8,
    /// The time bucket.
    pub bucket: usize,
    /// `finished`, `cancelled` or `taken-back`.
    pub outcome: String,
    /// How many flows.
    pub count: u64,
}

/// Adds to the sums and reads them.
#[derive(Debug, Clone)]
pub struct ChoiceTimesRepo {
    pool: PgPool,
}

/// A bucket as the database stores it.
fn stored(bucket: usize) -> i16 {
    i16::try_from(bucket.min(BUCKETS - 1)).unwrap_or_default()
}

/// A stored number that is never negative.
fn number<T: TryFrom<i64> + Default>(value: impl Into<i64>) -> T {
    T::try_from(value.into()).unwrap_or_default()
}

/// The numbers of a release name in order, so that `v0.2.10` follows `v0.2.9`.
fn version_of(release: &str) -> Vec<u64> {
    release
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect()
}

impl ChoiceTimesRepo {
    pub(crate) fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Adds the counts of `release` to both tables in one statement. Keys come sorted, so two servers that write at
    /// once lock the rows in one order. False if it was given up after `limit`: its connection then leaves the pool,
    /// so a database that hangs never keeps one from the games.
    pub async fn add(
        &self,
        release: &str,
        choices: &[(ChoiceKey, u64)],
        flows: &[(FlowKey, u64)],
        limit: Duration,
    ) -> Result<bool, DbError> {
        let Ok(connection) = tokio::time::timeout(limit, self.pool.acquire()).await else {
            return Ok(false);
        };
        let mut connection = connection?;
        let count = |count: u64| i64::try_from(count).unwrap_or(i64::MAX);
        let days: Vec<NaiveDate> = choices.iter().map(|(key, _)| key.day).collect();
        let kinds: Vec<String> = choices.iter().map(|(key, _)| key.kind.into()).collect();
        let devices: Vec<String> = choices
            .iter()
            .map(|(key, _)| key.device.word().into())
            .collect();
        let buckets: Vec<i16> = choices.iter().map(|(key, _)| stored(key.bucket)).collect();
        let counts: Vec<i64> = choices.iter().map(|(_, n)| count(*n)).collect();
        let flow_days: Vec<NaiveDate> = flows.iter().map(|(key, _)| key.day).collect();
        let questions: Vec<i16> = flows
            .iter()
            .map(|(key, _)| key.questions.min(MAX_QUESTIONS).into())
            .collect();
        let flow_buckets: Vec<i16> = flows.iter().map(|(key, _)| stored(key.bucket)).collect();
        let outcomes: Vec<String> = flows
            .iter()
            .map(|(key, _)| key.outcome.word().into())
            .collect();
        let flow_counts: Vec<i64> = flows.iter().map(|(_, n)| count(*n)).collect();
        let query = sqlx::query!(
            "WITH choices AS (
                 INSERT INTO choice_times (release, day, kind, device, bucket, count)
                 SELECT $1, c.day, c.kind, c.device, c.bucket, c.count
                 FROM unnest($2::date[], $3::text[], $4::text[], $5::int2[], $6::int8[])
                      AS c(day, kind, device, bucket, count)
                 ON CONFLICT (release, day, kind, device, bucket)
                 DO UPDATE SET count = choice_times.count + excluded.count
             )
             INSERT INTO flow_times (release, day, questions, bucket, outcome, count)
             SELECT $1, f.day, f.questions, f.bucket, f.outcome, f.count
             FROM unnest($7::date[], $8::int2[], $9::int2[], $10::text[], $11::int8[])
                  AS f(day, questions, bucket, outcome, count)
             ON CONFLICT (release, day, questions, bucket, outcome)
             DO UPDATE SET count = flow_times.count + excluded.count",
            release,
            &days,
            &kinds,
            &devices,
            &buckets,
            &counts,
            &flow_days,
            &questions,
            &flow_buckets,
            &outcomes,
            &flow_counts,
        );
        if let Ok(done) = tokio::time::timeout(limit, query.execute(&mut *connection)).await {
            done?;
            return Ok(true);
        }
        drop(connection.detach());
        Ok(false)
    }

    /// The releases with counts, the one counted last first; of two counted on the same day the higher version.
    pub async fn releases(&self) -> Result<Vec<String>, DbError> {
        let mut rows = sqlx::query!(
            r#"SELECT t.release AS "release!", max(t.day) AS "last!"
               FROM (SELECT release, day FROM choice_times
                     UNION ALL SELECT release, day FROM flow_times) AS t
               GROUP BY t.release
               ORDER BY t.release"#
        )
        .fetch_all(&self.pool)
        .await?;
        rows.sort_by_cached_key(|row| std::cmp::Reverse((row.last, version_of(&row.release))));
        Ok(rows.into_iter().map(|row| row.release).collect())
    }

    /// The answers of `releases` per kind and bucket, of one `device` class or of all.
    pub async fn choices(
        &self,
        releases: &[String],
        device: Option<Device>,
    ) -> Result<Vec<ChoiceSum>, DbError> {
        let rows = sqlx::query!(
            r#"SELECT release, kind, bucket, sum(count)::int8 AS "count!"
               FROM choice_times
               WHERE release = ANY($1) AND ($2::text IS NULL OR device = $2)
               GROUP BY release, kind, bucket
               ORDER BY release, kind, bucket"#,
            releases,
            device.map(Device::word),
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| ChoiceSum {
                release: row.release,
                kind: row.kind,
                bucket: number(row.bucket),
                count: number(row.count),
            })
            .collect())
    }

    /// The flows of `releases` per number of questions, bucket and outcome.
    pub async fn flows(&self, releases: &[String]) -> Result<Vec<FlowSum>, DbError> {
        let rows = sqlx::query!(
            r#"SELECT release, questions, bucket, outcome, sum(count)::int8 AS "count!"
               FROM flow_times
               WHERE release = ANY($1)
               GROUP BY release, questions, bucket, outcome
               ORDER BY release, questions, bucket, outcome"#,
            releases,
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| FlowSum {
                release: row.release,
                questions: number(row.questions),
                bucket: number(row.bucket),
                outcome: row.outcome,
                count: number(row.count),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    //! Goal: every time falls into the bucket whose words name it, and the buckets split at 10 seconds.
    use super::*;

    #[test]
    fn a_time_falls_into_the_bucket_whose_words_name_it() {
        for (ms, bucket, words) in [
            (0, 0, "< 0.5 s"),
            (499, 0, "< 0.5 s"),
            (500, 1, "0.5-1 s"),
            (1_999, 2, "1-2 s"),
            (2_000, 3, "2-3 s"),
            (4_999, 4, "3-5 s"),
            (6_999, 5, "5-7 s"),
            (9_999, 6, "7-10 s"),
            (10_000, TEN_SECONDS, "10-15 s"),
            (29_999, 8, "15-30 s"),
            (59_999, 9, "30-60 s"),
            (119_999, 10, "1-2 min"),
            (120_000, BUCKETS - 1, "> 2 min"),
            (u64::MAX, BUCKETS - 1, "> 2 min"),
        ] {
            let got = bucket_of(Duration::from_millis(ms));
            assert_eq!((got, bucket_words(got)), (bucket, words), "{ms} ms");
        }
    }
}
