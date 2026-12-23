//! `choice-times`: how long people take over each kind of choice, the last releases side by side
//! (`docs/server.md`, Choice times). It compares nothing that has fewer than [`ENOUGH`] answers.

use std::collections::{BTreeMap, BTreeSet};

use mtg_db::choice_times::{BUCKETS, TEN_SECONDS, bucket_words};
use mtg_db::{ChoiceSum, Database, Device, FlowSum};

use crate::args::{ChoiceTimesArgs, DeviceArg};
use crate::error::CliError;
use crate::status::missing_table;

/// The fewest answers, or flows, that are described by more than their number.
pub const ENOUGH: u64 = 30;

/// Counts per time bucket.
type Buckets = [u64; BUCKETS];

/// `part` of `whole` in whole percent, rounded; `whole` is not 0 where this is called.
fn percent(part: u64, whole: u64) -> u64 {
    (part * 100 + whole / 2) / whole.max(1)
}

/// The bucket the middle one of `counts` answers falls into (the lower one of two).
fn median(counts: &Buckets) -> usize {
    let middle = counts.iter().sum::<u64>().div_ceil(2);
    let mut seen = 0;
    counts
        .iter()
        .position(|count| {
            seen += count;
            seen >= middle
        })
        .unwrap_or_default()
}

/// The cell of one kind and release: its answers, median bucket and share of 10 seconds and more.
fn time_cell(counts: Option<&Buckets>) -> String {
    let Some(counts) = counts else {
        return "-".to_owned();
    };
    let total: u64 = counts.iter().sum();
    if total < ENOUGH {
        return format!("{total}  too few");
    }
    let slow = counts.iter().skip(TEN_SECONDS).sum();
    format!(
        "{total}  {}  {}%",
        bucket_words(median(counts)),
        percent(slow, total)
    )
}

/// The cell of one number of questions and release: its flows, the share cancelled, the share taken back, the median
/// bucket.
fn flow_cell(flows: &[&FlowSum]) -> String {
    let total: u64 = flows.iter().map(|flow| flow.count).sum();
    if total == 0 {
        return "-".to_owned();
    }
    if total < ENOUGH {
        return format!("{total}  too few");
    }
    let ended = |outcome: &str| {
        let count = flows
            .iter()
            .filter(|flow| flow.outcome == outcome)
            .map(|flow| flow.count)
            .sum();
        percent(count, total)
    };
    let mut counts: Buckets = [0; BUCKETS];
    for flow in flows {
        if let Some(count) = counts.get_mut(flow.bucket) {
            *count += flow.count;
        }
    }
    format!(
        "{total}  {}%  {}%  {}",
        ended("cancelled"),
        ended("taken-back"),
        bucket_words(median(&counts))
    )
}

/// `rows` as lines of aligned columns, the first row being the header.
fn aligned(rows: &[Vec<String>]) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|at| {
            rows.iter()
                .filter_map(|row| row.get(at))
                .map(|cell| cell.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    rows.iter()
        .map(|row| {
            let line: Vec<String> = row
                .iter()
                .zip(&widths)
                .map(|(cell, width)| format!("{cell:<width$}"))
                .collect();
            line.join("   ").trim_end().to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The report: a table of the kinds of choice and one of the announced spells and abilities, a column per release.
pub fn report(releases: &[String], choices: &[ChoiceSum], flows: &[FlowSum]) -> String {
    if releases.is_empty() {
        return "no choice is counted yet".to_owned();
    }
    let header = |first: &str| -> Vec<String> {
        std::iter::once(first.to_owned())
            .chain(releases.iter().cloned())
            .collect()
    };
    let mut sums: BTreeMap<(&str, &str), Buckets> = BTreeMap::new();
    for sum in choices {
        let counts = sums.entry((&sum.kind, &sum.release)).or_default();
        if let Some(count) = counts.get_mut(sum.bucket) {
            *count += sum.count;
        }
    }
    let kinds: BTreeSet<&str> = sums.keys().map(|(kind, _)| *kind).collect();
    let mut kind_rows = vec![header("choice")];
    for kind in kinds {
        let mut row = vec![kind.to_owned()];
        row.extend(
            releases
                .iter()
                .map(|release| time_cell(sums.get(&(kind, release.as_str())))),
        );
        kind_rows.push(row);
    }

    let mut flow_rows = vec![header("questions")];
    let all = (None, "all".to_owned());
    let lengths: BTreeSet<u8> = flows.iter().map(|flow| flow.questions).collect();
    let each = lengths
        .into_iter()
        .map(|questions| (Some(questions), questions.to_string()));
    for (questions, name) in std::iter::once(all).chain(each) {
        let mut row = vec![name];
        row.extend(releases.iter().map(|release| {
            let cell: Vec<&FlowSum> = flows
                .iter()
                .filter(|flow| flow.release == *release)
                .filter(|flow| questions.is_none_or(|questions| flow.questions == questions))
                .collect();
            flow_cell(&cell)
        }));
        flow_rows.push(row);
    }
    format!(
        "choice times (answers, median time, share of 10 s and more)\n{}\n\n\
         spells and abilities announced (number, cancelled, taken back, median time from the press to the last answer)\n{}",
        aligned(&kind_rows),
        aligned(&flow_rows)
    )
}

/// The text of `choice-times`.
pub async fn choice_times(db: &Database, args: &ChoiceTimesArgs) -> Result<String, CliError> {
    let wrong_schema = |error: mtg_db::DbError| {
        if missing_table(&error) {
            CliError::Config("the schema is not applied yet; `mtg-cli migrate` applies it".into())
        } else {
            CliError::Db(error)
        }
    };
    let repo = db.choice_times();
    let mut releases = repo.releases().await.map_err(wrong_schema)?;
    if args.release.is_empty() {
        releases.truncate(args.last as usize);
        // Oldest first, so a table reads from before to after.
        releases.reverse();
    } else {
        releases.clone_from(&args.release);
    }
    let device = args.device.map(|device| match device {
        DeviceArg::Phone => Device::Phone,
        DeviceArg::Larger => Device::Larger,
    });
    let choices = repo.choices(&releases, device).await?;
    let flows = repo.flows(&releases).await?;
    Ok(report(&releases, &choices, &flows))
}

#[cfg(test)]
mod tests {
    //! Goal: the table shows per kind and release the answers, the median bucket and the share of 10 seconds and more, per number of questions the shares cancelled and taken back, and only the number with "too few" under 30.
    use super::*;

    fn choice(release: &str, kind: &str, bucket: usize, count: u64) -> ChoiceSum {
        ChoiceSum {
            release: release.into(),
            kind: kind.into(),
            bucket,
            count,
        }
    }

    fn flow(release: &str, questions: u8, outcome: &str, bucket: usize, count: u64) -> FlowSum {
        FlowSum {
            release: release.into(),
            questions,
            bucket,
            outcome: outcome.into(),
            count,
        }
    }

    #[test]
    fn the_median_is_the_bucket_of_the_middle_answer() {
        for (counts, expected) in [
            (vec![(0, 1)], 0),
            (vec![(2, 15), (9, 15)], 2),
            (vec![(2, 15), (9, 16)], 9),
            (vec![(0, 10), (4, 11), (11, 10)], 4),
        ] {
            let mut buckets: Buckets = [0; BUCKETS];
            for (bucket, count) in &counts {
                buckets[*bucket] = *count;
            }
            assert_eq!(median(&buckets), expected, "{counts:?}");
        }
    }

    #[test]
    fn releases_stand_side_by_side_and_a_small_count_is_only_a_count() {
        let releases = ["v0.2.9".to_owned(), "v0.2.10".to_owned()];
        let choices = [
            choice("v0.2.9", "priority", 1, 60),
            choice("v0.2.9", "priority", TEN_SECONDS, 20),
            choice("v0.2.10", "priority", 0, 30),
            choice("v0.2.9", "scry", 11, 29),
        ];
        let flows = [
            flow("v0.2.9", 1, "finished", 3, 30),
            flow("v0.2.9", 1, "cancelled", 3, 6),
            flow("v0.2.9", 1, "taken-back", 4, 4),
            flow("v0.2.10", 1, "cancelled", 0, 29),
            flow("v0.2.10", 2, "finished", 5, 31),
        ];
        let expected = [
            "choice times (answers, median time, share of 10 s and more)",
            "choice     v0.2.9             v0.2.10",
            "priority   80  0.5-1 s  25%   30  < 0.5 s  0%",
            "scry       29  too few        -",
            "",
            "spells and abilities announced (number, cancelled, taken back, median time from the press to the last answer)",
            "questions   v0.2.9                v0.2.10",
            "all         40  15%  10%  2-3 s   60  48%  0%  5-7 s",
            "1           40  15%  10%  2-3 s   29  too few",
            "2           -                     31  0%  0%  5-7 s",
        ];
        assert_eq!(report(&releases, &choices, &flows), expected.join("\n"));
    }

    #[test]
    fn nothing_counted_is_said_in_one_line() {
        assert_eq!(report(&[], &[], &[]), "no choice is counted yet");
    }
}
