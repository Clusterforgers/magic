//! Goal: `choice-times` prints the stored sums of the last releases, oldest first, of the releases asked for or of one
//! device class, and says so on an empty table or a database without the schema.
#![allow(clippy::unwrap_used)]

use mtg_cli::args::{ChoiceTimesArgs, DeviceArg};
use mtg_cli::choice_times::choice_times;
use mtg_db::{ChoiceKey, Database, Device};
use sqlx::PgPool;

fn args(last: u32, release: &[&str], device: Option<DeviceArg>) -> ChoiceTimesArgs {
    ChoiceTimesArgs {
        last,
        release: release.iter().map(|&name| name.to_owned()).collect(),
        device,
    }
}

async fn header(db: &Database, args: &ChoiceTimesArgs) -> Vec<String> {
    let text = choice_times(db, args).await.unwrap();
    let line = text.lines().nth(1).unwrap();
    line.split_whitespace().skip(1).map(str::to_owned).collect()
}

#[sqlx::test(migrations = false)]
async fn the_table_shows_the_stored_sums_of_the_releases_asked_for(pool: PgPool) {
    let db = Database::from_pool(pool);
    let error = choice_times(&db, &args(3, &[], None)).await.unwrap_err();
    assert!(error.to_string().contains("mtg-cli migrate"), "{error}");
    db.migrate().await.unwrap();
    let empty = choice_times(&db, &args(3, &[], None)).await.unwrap();
    assert_eq!(empty, "no choice is counted yet");

    for (release, day, phone, larger) in [
        ("v0.2.8", 1, 40, 50),
        ("v0.2.9", 2, 40, 50),
        ("v0.2.10", 2, 10, 50),
    ] {
        let key = |device, bucket| ChoiceKey {
            day: chrono::NaiveDate::from_ymd_opt(2026, 1, day).unwrap(),
            kind: "priority",
            device,
            bucket,
        };
        let sums = [
            (key(Device::Phone, 8), phone),
            (key(Device::Larger, 0), larger),
        ];
        let limit = std::time::Duration::from_secs(10);
        let written = db.choice_times().add(release, &sums, &[], limit).await;
        assert!(written.unwrap());
    }
    assert_eq!(
        header(&db, &args(2, &[], None)).await,
        ["v0.2.9", "v0.2.10"]
    );
    assert_eq!(header(&db, &args(2, &["v0.2.8"], None)).await, ["v0.2.8"]);

    let row = |text: String| text.lines().nth(2).unwrap().to_owned();
    let all = row(choice_times(&db, &args(1, &[], None)).await.unwrap());
    assert_eq!(all, "priority   60  < 0.5 s  17%");
    let phone = args(2, &[], Some(DeviceArg::Phone));
    let phone = row(choice_times(&db, &phone).await.unwrap());
    assert_eq!(phone, "priority   40  15-30 s  100%   10  too few");
}
