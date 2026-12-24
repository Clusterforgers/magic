//! Goal: counts add up in both tables in one write, a key the schema does not allow writes nothing, and releases come
//! back by their last day and version.
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use chrono::NaiveDate;
use mtg_db::choice_times::MAX_QUESTIONS;
use mtg_db::{ChoiceKey, Database, Device, FlowKey, FlowOutcome};
use sqlx::PgPool;

const LIMIT: Duration = Duration::from_secs(10);

fn day(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 1, day).unwrap()
}

fn choice(day_of: u32, kind: &'static str, device: Device, bucket: usize) -> ChoiceKey {
    ChoiceKey {
        day: day(day_of),
        kind,
        device,
        bucket,
    }
}

fn flow(questions: u8, bucket: usize, outcome: FlowOutcome) -> FlowKey {
    FlowKey {
        day: day(1),
        questions,
        bucket,
        outcome,
    }
}

#[sqlx::test]
async fn counts_add_up_over_writes_days_and_devices(pool: PgPool) {
    let repo = Database::from_pool(pool).choice_times();
    let choices = [
        (choice(1, "priority", Device::Phone, 0), 2),
        (choice(2, "priority", Device::Larger, 0), 3),
        (choice(2, "scry", Device::Unknown, 11), 1),
    ];
    let flows = [
        (flow(1, 2, FlowOutcome::Finished), 4),
        (flow(200, 2, FlowOutcome::TakenBack), 1),
    ];
    for _ in 0..2 {
        assert!(repo.add("v1", &choices, &flows, LIMIT).await.unwrap());
    }
    let v1 = ["v1".to_owned()];
    let sums = async |device| {
        let sums = repo.choices(&v1, device).await.unwrap();
        sums.into_iter()
            .map(|sum| (sum.kind, sum.bucket, sum.count))
            .collect::<Vec<_>>()
    };
    let expected = [("priority".to_owned(), 0, 10), ("scry".to_owned(), 11, 2)];
    assert_eq!(sums(None).await, expected);
    assert_eq!(
        sums(Some(Device::Phone)).await,
        [("priority".to_owned(), 0, 4)]
    );
    let flows: Vec<_> = repo
        .flows(&v1)
        .await
        .unwrap()
        .into_iter()
        .map(|sum| (sum.questions, sum.outcome, sum.count))
        .collect();
    assert_eq!(
        flows,
        [
            (1, "finished".to_owned(), 8),
            (MAX_QUESTIONS, "taken-back".to_owned(), 2)
        ]
    );
}

#[sqlx::test]
async fn a_name_the_schema_refuses_writes_neither_table(pool: PgPool) {
    let repo = Database::from_pool(pool).choice_times();
    let flows = [(flow(1, 2, FlowOutcome::Finished), 4)];
    for (release, kind) in [("v1", "Ana, 5 cards"), ("a release", "scry"), ("", "scry")] {
        let choices = [(choice(1, kind, Device::Phone, 0), 1)];
        repo.add(release, &choices, &flows, LIMIT)
            .await
            .unwrap_err();
    }
    assert_eq!(repo.releases().await.unwrap(), Vec::<String>::new());
}

#[sqlx::test]
async fn releases_come_back_by_their_last_day_then_version(pool: PgPool) {
    let repo = Database::from_pool(pool).choice_times();
    for (release, last) in [("v0.2.10", 3), ("v0.2.9", 3), ("v0.3.0", 1), ("dev", 2)] {
        let choices = [(choice(last, "scry", Device::Phone, 0), 1)];
        repo.add(release, &choices, &[], LIMIT).await.unwrap();
    }
    let expected = ["v0.2.10", "v0.2.9", "dev", "v0.3.0"];
    assert_eq!(repo.releases().await.unwrap(), expected);
}
