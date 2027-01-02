//! What the finder found, as lines a later run can be added to, and as a ranking by kind of move.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde_json::{Value, json};

use super::Examined;
use super::judge::{Finalist, Gain, count};

/// One decision looked at, as a line of the log keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// The kind of game.
    pub mode: String,
    /// The level that played.
    pub level: String,
    /// The game's seed.
    pub seed: u64,
    /// The answer's number in the game.
    pub nth: usize,
    /// The turn.
    pub turn: u32,
    /// The sort of decision.
    pub sort: String,
    /// The decisions of the game it stands for.
    pub weight: f64,
    /// What stood out at a table of several opponents ([`super::Plight`]), if any was read.
    pub plight: Option<String>,
    /// Different legal answers found.
    pub found: usize,
    /// Whether the race was given up for its cost.
    pub given_up: bool,
    /// The better answer, if one was ahead in the race.
    pub better: Option<Better>,
}

/// An answer that was ahead of the bot's.
#[derive(Debug, Clone, PartialEq)]
pub struct Better {
    /// The kind of move.
    pub kind: String,
    /// The letter of the cause.
    pub letter: char,
    /// The cause in words.
    pub why: String,
    /// What the bot did.
    pub chosen: String,
    /// What was better.
    pub answer: String,
    /// Its gain in the race.
    pub race: Gain,
    /// Its gain in fresh worlds, in the share of the opponents outlasted.
    pub fresh: Gain,
    /// Its gain there in games won.
    pub wins: Gain,
    /// Its gain in further worlds by Normal's games, once it was compared again.
    pub sure: Option<Gain>,
    /// The evaluation's opinion of it: once the stack settled, and after the next turn's combat.
    pub opinion: [Option<f64>; 2],
}

impl Record {
    /// The record of `examined` in game `seed` of `mode` at `level`.
    pub fn of(mode: &str, level: &str, seed: u64, examined: &Examined) -> Record {
        let better = examined.better.as_ref().map(|better| {
            let Finalist {
                race, fresh, wins, ..
            } = better.finalist;
            Better {
                kind: better.kind.clone(),
                letter: better.cause.letter(),
                why: better.cause.words().to_owned(),
                chosen: examined.chosen.clone(),
                answer: better.answer.clone(),
                race,
                fresh,
                wins,
                sure: None,
                opinion: better.opinion,
            }
        });
        Record {
            mode: mode.to_owned(),
            level: level.to_owned(),
            seed,
            nth: examined.nth,
            turn: examined.turn,
            sort: format!("{:?}", examined.sort),
            weight: examined.weight,
            plight: examined.plight.map(|plight| plight.name().to_owned()),
            found: examined.found,
            given_up: examined.given_up,
            better,
        }
    }

    /// Whether the better answer is proven.
    pub fn proven(&self) -> bool {
        self.better.as_ref().is_some_and(|b| b.fresh.proven())
    }

    /// The record as a line.
    pub fn line(&self) -> String {
        let gain = |gain: &Gain| json!([gain.worlds, gain.mean(), gain.error()]);
        let better = self.better.as_ref().map(|b| {
            json!({
                "kind": b.kind, "cause": b.letter.to_string(), "why": b.why, "chosen": b.chosen,
                "answer": b.answer, "race": gain(&b.race), "fresh": gain(&b.fresh),
                "wins": gain(&b.wins), "sure": b.sure.as_ref().map(gain), "opinion": b.opinion,
            })
        });
        json!({
            "mode": self.mode, "level": self.level, "seed": self.seed, "nth": self.nth,
            "turn": self.turn, "sort": self.sort, "weight": self.weight, "found": self.found,
            "given_up": self.given_up, "plight": self.plight,
            "better": better,
        })
        .to_string()
    }

    /// The record of a `line`; `None` for a line that is none.
    pub fn read(line: &str) -> Option<Record> {
        let value: Value = serde_json::from_str(line).ok()?;
        let words = |value: &Value, name: &str| Some(value.get(name)?.as_str()?.to_owned());
        let whole = |value: &Value| usize::try_from(value.as_u64()?).ok();
        let gain = |value: &Value| {
            let (played, mean) = (whole(value.get(0)?)?, value.get(1)?.as_f64()?);
            Some(Gain::told(played, mean, value.get(2)?.as_f64()?))
        };
        let better = match value.get("better")? {
            Value::Null => None,
            b => Some(Better {
                kind: words(b, "kind")?,
                letter: words(b, "cause")?.chars().next()?,
                why: words(b, "why")?,
                chosen: words(b, "chosen")?,
                answer: words(b, "answer")?,
                race: gain(b.get("race")?)?,
                fresh: gain(b.get("fresh")?)?,
                wins: gain(b.get("wins")?)?,
                sure: b.get("sure").and_then(gain),
                opinion: [0, 1].map(|at| b.get("opinion")?.get(at)?.as_f64()),
            }),
        };
        Some(Record {
            mode: words(&value, "mode")?,
            level: words(&value, "level")?,
            seed: value.get("seed")?.as_u64()?,
            nth: whole(value.get("nth")?)?,
            turn: u32::try_from(value.get("turn")?.as_u64()?).ok()?,
            sort: words(&value, "sort")?,
            weight: value.get("weight")?.as_f64()?,
            plight: words(&value, "plight"),
            found: whole(value.get("found")?)?,
            given_up: value
                .get("given_up")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            better,
        })
    }
}

/// What a kind of move adds up to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Group {
    /// The kind of move.
    pub kind: String,
    /// Decisions in which it was ahead in the race.
    pub ahead: usize,
    /// Those in which it won in the fresh worlds beyond luck.
    pub proven: usize,
    /// The proven ones compared again by Normal's games.
    pub again: usize,
    /// Those of them that won there beyond luck.
    pub holds: usize,
    /// The proven ones a hundred games hold.
    pub often: f64,
    /// What the proven ones gain in hundredths of a win over a hundred games: by Normal's games where they were compared
    /// again, those that fall there counted too; else at a standard error below the mean, since those that passed the
    /// proof were lucky on average.
    pub cost: f64,
    /// The standard error of `cost`, from one decision to the next.
    pub error: f64,
    /// The proven ones by the letter of their cause.
    pub letters: BTreeMap<char, usize>,
    /// The proven ones by their cause in words.
    pub whys: BTreeMap<String, usize>,
    /// The proven ones, the surest first, by their place among the records.
    pub examples: Vec<usize>,
}

/// The kinds of move in `records` of `games` games, the dearest first.
pub fn ranked(records: &[Record], games: usize) -> Vec<Group> {
    let per_hundred = 100.0 / count(games.max(1));
    let mut groups: BTreeMap<&str, (Group, f64)> = BTreeMap::new();
    for (at, record) in records.iter().enumerate() {
        let Some(better) = &record.better else {
            continue;
        };
        let (group, squares) = groups.entry(better.kind.as_str()).or_insert_with(|| {
            let group = Group {
                kind: better.kind.clone(),
                ..Group::default()
            };
            (group, 0.0)
        });
        group.ahead += 1;
        if record.proven() {
            let gain = match &better.sure {
                Some(sure) => sure.mean(),
                None => better.fresh.mean() - better.fresh.error(),
            };
            group.again += usize::from(better.sure.is_some());
            group.holds += usize::from(better.sure.as_ref().is_some_and(Gain::holds));
            let lost = record.weight * gain * 100.0 * per_hundred;
            group.cost += lost;
            *squares += lost.powi(2);
            group.proven += 1;
            group.often += record.weight * per_hundred;
            *group.letters.entry(better.letter).or_default() += 1;
            *group.whys.entry(better.why.clone()).or_default() += 1;
            group.examples.push(at);
        }
    }
    let mut groups: Vec<Group> = groups
        .into_values()
        .map(|(mut group, squares)| {
            group.error = squares.sqrt();
            group.examples.sort_by(|a, b| {
                let sure = |at: &usize| {
                    records[*at]
                        .better
                        .as_ref()
                        .map_or(0.0, |b| b.fresh.mean() / b.fresh.error().max(1e-9))
                };
                sure(b).total_cmp(&sure(a))
            });
            group
        })
        .collect();
    groups.sort_by(|a, b| b.cost.total_cmp(&a.cost));
    groups
}

/// The table of `groups` as Markdown.
pub fn table(groups: &[Group]) -> String {
    let mut out = String::from(
        "| Kind of move | Ahead | Proven | Holds | Per 100 games | Cost per 100 games | A / B / C | Cut or left out by |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n",
    );
    for group in groups {
        let of = |letter| group.letters.get(&letter).copied().unwrap_or(0);
        let whys: Vec<String> = group
            .whys
            .iter()
            .map(|(why, n)| format!("{why} {n}"))
            .collect();
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} of {} | {:.0} | {:.0} ± {:.0} | {} / {} / {} | {} |",
            group.kind,
            group.ahead,
            group.proven,
            group.holds,
            group.again,
            group.often,
            group.cost,
            1.96 * group.error,
            of('A'),
            of('B'),
            of('C'),
            whys.join(", ")
        );
    }
    out
}

/// The proven finding `record` in one line of Markdown, with the command that shows it again.
pub fn finding(record: &Record) -> Option<String> {
    let better = record.better.as_ref()?;
    let sure = better.sure.as_ref().map_or(String::new(), |sure| {
        format!(
            ", {:+.0} ± {:.0} by Normal's games over {}",
            100.0 * sure.mean(),
            196.0 * sure.error(),
            sure.worlds
        )
    });
    let opinion = better
        .opinion
        .map(|gain| gain.map_or("-".to_owned(), |gain| format!("{gain:+.1}")));
    Some(format!(
        "- **{}** ({}, {}), turn {}: {} instead of {}. +{:.0} ± {:.0} of 100 over {} worlds{sure}; evaluation {} now, {} next turn. `{} {} show {} {}`",
        better.kind,
        better.letter,
        better.why,
        record.turn,
        better.answer,
        better.chosen,
        100.0 * better.fresh.mean(),
        196.0 * better.fresh.error(),
        better.fresh.worlds,
        opinion[0],
        opinion[1],
        record.mode,
        record.level,
        record.seed,
        record.nth,
    ))
}

#[cfg(test)]
mod tests {
    //! Goal: a record reads back from its line, and the ranking counts each decision for the ones it stands for, puts the
    //! dearest kind first and counts nothing for a kind that gains nothing in fresh worlds.
    #![allow(clippy::expect_used)]
    use rstest::rstest;

    use super::*;

    fn record(kind: &str, weight: f64, worlds: usize, mean: f64, error: f64) -> Record {
        let gain = Gain::told(worlds, mean, error);
        Record {
            mode: "duel".into(),
            level: "normal".into(),
            seed: 7,
            nth: 12,
            turn: 5,
            sort: "Attack".into(),
            weight,
            plight: Some("open".into()),
            found: 9,
            given_up: false,
            better: Some(Better {
                kind: kind.into(),
                letter: 'A',
                why: "in no list".into(),
                chosen: "a".into(),
                answer: "b \"quoted\"".into(),
                race: gain,
                fresh: gain,
                wins: gain,
                sure: (weight > 2.0).then_some(gain),
                opinion: [Some(1.5), None],
            }),
        }
    }

    #[rstest]
    #[case(record("holds a creature", 2.5, 48, 0.25, 0.06))]
    #[case(Record { better: None, ..record("x", 1.0, 1, 0.0, 0.5) })]
    fn a_record_reads_back(#[case] record: Record) {
        let read = Record::read(&record.line()).expect("a record");
        assert_eq!(read.line(), record.line());
        assert_eq!(read.proven(), record.proven());
        assert!(Record::read("game 7 took 3 s").is_none());
    }

    #[test]
    fn the_dearest_kind_comes_first() {
        let records = [
            record("rare and dear", 1.0, 96, 0.55, 0.05),
            record("common and cheap", 10.0, 96, 0.13, 0.03),
            record("luck", 30.0, 12, -0.02, 0.1),
        ];
        let groups = ranked(&records, 10);
        let kinds: Vec<&str> = groups.iter().map(|group| group.kind.as_str()).collect();
        assert_eq!(kinds, ["common and cheap", "rare and dear", "luck"]);
        assert_eq!([groups[0].holds, groups[1].again], [1, 0]);
        // Played again by Normal's games it counts its mean there; else its mean less one error.
        assert!((groups[0].cost - 1300.0).abs() < 1e-6, "{}", groups[0].cost);
        assert!((groups[1].cost - 500.0).abs() < 1e-6, "{}", groups[1].cost);
        assert!((groups[0].often - 100.0).abs() < 1e-6);
        assert_eq!(groups[2].proven, 0);
        assert_eq!(table(&groups).lines().count(), 5);
    }
}
