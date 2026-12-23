//! The fixture of a promoted card: its record in the cached Oracle Cards file, pretty-printed with the keys in the
//! file's order, as `zcat ... | jq` prints it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use mtg_import::scryfall::fixture_text;
use serde::Deserialize;

use crate::bulk::w2a_open_elements;
use crate::cache::Cache;
use crate::error::CliError;

/// The part of a record that says which card it is.
#[derive(Deserialize)]
struct RecordId {
    oracle_id: Option<String>,
}

/// The Oracle Cards file of the cache.
pub fn w2a_oracle_cards(cache: &Cache) -> Result<PathBuf, CliError> {
    let manifest = cache.manifest()?;
    manifest
        .scryfall
        .get("oracle_cards")
        .filter(|record| cache.holds(&record.file))
        .map(|record| cache.path(&record.file.file))
        .ok_or_else(|| {
            CliError::Config(
                "the cache holds no Oracle Cards file; `mtg-cli fetch scryfall` downloads it"
                    .into(),
            )
        })
}

/// The fixture texts of the cards with these oracle ids that the file holds, by oracle id.
pub fn w2a_records(
    path: &Path,
    wanted: &BTreeSet<String>,
) -> Result<BTreeMap<String, String>, CliError> {
    let mut elements = w2a_open_elements(path)?;
    let broken =
        |error: &dyn fmt::Display| CliError::Config(format!("{}: {error}", path.display()));
    let mut found = BTreeMap::new();
    while found.len() < wanted.len() {
        let Some(bytes) = elements.next_element().map_err(|e| broken(&e))? else {
            break;
        };
        let Ok(RecordId {
            oracle_id: Some(id),
        }) = serde_json::from_slice(&bytes)
        else {
            continue;
        };
        if wanted.contains(&id) {
            found.insert(id, fixture_text(&bytes).map_err(|e| broken(&e))?);
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    //! Goal: only the wanted cards of a bulk file, gzip or plain, array or lines, are read, each printed as `jq` prints it.
    #![allow(clippy::unwrap_used)]

    use std::io::Write as _;

    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::lines_plain(false, false)]
    #[case::lines_gzip(false, true)]
    #[case::array_plain(true, false)]
    #[case::array_gzip(true, true)]
    fn only_the_wanted_records_are_read(#[case] array: bool, #[case] gzip: bool) {
        let records = [
            r#"{"oracle_id":"a","name":"Alpha","cmc":4.0}"#,
            r#"{"name":"Reversible","card_faces":[{"oracle_id":"b"}]}"#,
            r#"{"oracle_id":"c","name":"Gamma","cmc":1}"#,
        ];
        let body = if array {
            format!("[\n{}\n]", records.join(",\n"))
        } else {
            records.join("\n")
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cards");
        let mut file = std::fs::File::create(&path).unwrap();
        if gzip {
            let mut encoder = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
            encoder.write_all(body.as_bytes()).unwrap();
            encoder.finish().unwrap();
        } else {
            file.write_all(body.as_bytes()).unwrap();
        }
        let wanted: BTreeSet<String> = ["a", "b", "z"].map(String::from).into();
        let found = w2a_records(&path, &wanted).unwrap();
        assert_eq!(found.keys().collect::<Vec<_>>(), ["a"]);
        assert_eq!(
            found["a"],
            "{\n  \"oracle_id\": \"a\",\n  \"name\": \"Alpha\",\n  \"cmc\": 4.0\n}\n"
        );
    }
}
