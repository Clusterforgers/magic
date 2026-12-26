//! The format of the films finished games are kept as (`docs/replays.md`): its number, and how what was stored in an
//! older one is brought to today's.
//!
//! A page is the JSON array of its [`EventBatch`](crate::EventBatch)es and a head a [`FilmHead`]. Both change with the
//! game. A change an old page cannot be read under is a new format: add an [`Upgrade`] at the end of [`UPGRADES`], a
//! film of the new format to `tests/fixtures/films`, and record the types again. Any other change only says in
//! `tests/fixtures/films/types.txt` why old pages still read (`tests/it/film_types.rs`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::rest::{ReplayLife, ReplayMoment, ReplayReaction, ReplayTurn};

/// The format films are stored in now.
pub const FILM_FORMAT: u32 = 1;

/// What a film says of the whole game beside its steps, as it is stored; the rest of a
/// [`ReplayHead`](crate::rest::ReplayHead) is read off the game's record.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilmHead {
    /// Where each turn begins, in order.
    pub turns: Vec<ReplayTurn>,
    /// Each seat's life where it changed, in seat order.
    pub life: Vec<Vec<ReplayLife>>,
    /// The stretches worth seeing again, in order.
    #[serde(default)]
    pub moments: Vec<ReplayMoment>,
    /// What people showed the table while they played, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<ReplayReaction>,
    /// Why the film stops before the game's end; none when it is whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut_short: Option<String>,
}

/// How a page and a head of one format become those of the next.
struct Upgrade {
    page: fn(&mut Value),
    head: fn(&mut Value),
}

/// The upgrades in order: the first takes format 1 to format 2.
const UPGRADES: &[Upgrade] = &[];

/// The upgrades of `all` that something stored in `format` has yet to go through.
fn behind(all: &[Upgrade], format: u32) -> &[Upgrade] {
    let passed = usize::try_from(format).map_or(usize::MAX, |format| format.saturating_sub(1));
    all.get(passed..).unwrap_or_default()
}

/// The JSON of a page stored in `format` as a page of today; one of today, or of a format newer than this server
/// knows, is given back as it is.
pub fn page_of_today(format: u32, page: String) -> Result<String, serde_json::Error> {
    page_through(behind(UPGRADES, format), page)
}

fn page_through(upgrades: &[Upgrade], page: String) -> Result<String, serde_json::Error> {
    if upgrades.is_empty() {
        return Ok(page);
    }
    let mut value = serde_json::from_str(&page)?;
    for upgrade in upgrades {
        (upgrade.page)(&mut value);
    }
    serde_json::to_string(&value)
}

/// The head stored in `format` as a head of today.
pub fn head_of_today(format: u32, head: Value) -> Result<FilmHead, serde_json::Error> {
    serde_json::from_value(head_through(behind(UPGRADES, format), head))
}

fn head_through(upgrades: &[Upgrade], mut head: Value) -> Value {
    for upgrade in upgrades {
        (upgrade.head)(&mut head);
    }
    head
}

#[cfg(test)]
mod tests {
    //! Goal: what was stored in any older format goes through every later upgrade once and in order, what is of today's format or a newer one is left as it is, and the format's number counts the upgrades.
    #![allow(clippy::unwrap_used)]
    use rstest::rstest;
    use serde_json::json;

    use super::*;

    const TOY: &[Upgrade] = &[
        Upgrade {
            page: |page| page[0]["steps"] = json!([1]),
            head: |head| head["steps"] = json!([1]),
        },
        Upgrade {
            page: |page| page[0]["steps"].as_array_mut().unwrap().push(json!(2)),
            head: |head| head["steps"].as_array_mut().unwrap().push(json!(2)),
        },
    ];

    #[rstest]
    #[case::the_first(1, json!([1, 2]))]
    #[case::the_second(2, json!([0, 2]))]
    #[case::todays(3, json!([0]))]
    #[case::a_newer_one(9, json!([0]))]
    fn an_old_page_goes_through_the_later_upgrades_in_order(
        #[case] format: u32,
        #[case] steps: Value,
    ) {
        let upgrades = behind(TOY, format);
        let page = page_through(upgrades, json!([{"steps": [0]}]).to_string()).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&page).unwrap(),
            json!([{"steps": steps}])
        );
        assert_eq!(
            head_through(upgrades, json!({"steps": [0]})),
            json!({"steps": steps})
        );
    }

    #[test]
    fn a_page_of_today_is_not_even_parsed() {
        let page = "[ not json".to_owned();
        assert_eq!(page_of_today(FILM_FORMAT, page.clone()).unwrap(), page);
        assert_eq!(page_of_today(FILM_FORMAT + 1, page.clone()).unwrap(), page);
    }

    #[test]
    fn the_format_counts_the_upgrades() {
        assert_eq!(FILM_FORMAT as usize, UPGRADES.len() + 1);
    }
}
