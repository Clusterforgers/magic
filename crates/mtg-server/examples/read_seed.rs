//! Puts cards that wait for a first read into the scratch database of `DATABASE_URL`, for `web/e2e/share.spec.ts`: the
//! corpus cards the game plays on a draft, each with its draft and its rank, most played first and at most as many as the first
//! argument says (24). It writes no verdict. Never point it at a database people play on.
#![allow(clippy::print_stdout)]

use std::collections::HashMap;
use std::error::Error;
use std::path::Path;

use mtg_cards::card::Card;
use mtg_cards::support::read_hash;
use mtg_db::{Database, NewDraft, SOURCE_SWEEP};
use mtg_import::ids::OracleId;
use mtg_import::scryfall::cards;
use mtg_server::printed_card;
use serde_json::Value;

/// The rules of every committed draft, by oracle id.
fn drafts() -> Result<HashMap<String, Card>, Box<dyn Error>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cli/drafts");
    let mut found = HashMap::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|kind| kind == "json") {
            let card: Card = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
            found.insert(card.oracle_id.clone(), card);
        }
    }
    Ok(found)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let most = std::env::args().nth(1).map_or(Ok(24), |n| n.parse())?;
    let db = Database::connect(&std::env::var("DATABASE_URL")?).await?;
    db.migrate().await?;
    let drafts = drafts()?;
    let corpus: Vec<Value> = serde_json::from_str(&mtg_testkit::corpus::scryfall_array()?)?;
    let id_of = |record: &Value| record["oracle_id"].as_str().unwrap_or_default().to_owned();
    let mut records: Vec<(u32, Value)> = corpus
        .into_iter()
        .filter(|record| drafts.contains_key(&id_of(record)))
        .filter_map(|record| {
            let rank = u32::try_from(record["edhrec_rank"].as_u64()?).ok()?;
            Some((rank, record))
        })
        .collect();
    records.sort_by_key(|(rank, _)| *rank);
    records.dedup_by_key(|(_, record)| id_of(record));
    records.truncate(most);
    let ranks: Vec<(OracleId, u32)> = records
        .iter()
        .map(|(rank, record)| (OracleId(id_of(record)), *rank))
        .collect();
    let file = Value::Array(records.into_iter().map(|(_, record)| record).collect());
    db.importer()
        .import_cards(cards(file.to_string().as_bytes()))
        .await?;
    let mut rows = Vec::new();
    for (id, _) in &ranks {
        let (Some(stored), Some(card)) = (db.cards().get(id).await?, drafts.get(id.as_str()))
        else {
            continue;
        };
        rows.push(NewDraft {
            oracle_id: id.clone(),
            read_hash: read_hash(&printed_card(&stored), card),
            rules: serde_json::to_value(card)?,
            source: SOURCE_SWEEP.to_owned(),
            oracle_matches: false,
            differs: false,
            proof: None,
        });
    }
    db.drafts().insert(&rows).await?;
    db.ranks().replace(&ranks).await?;
    println!("{} cards wait for a read", rows.len());
    Ok(())
}
