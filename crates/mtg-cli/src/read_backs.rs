//! The read-backs a command shares with the server through the database: what rules read back as costs milliseconds to
//! seconds a card, so a command reads only what no process of its build read, and leaves the rest to be found
//! (`docs/server.md`, Judging). Without the table it reads everything itself.

use mtg_cards::load::Library;
use mtg_cards::read_backs::READ_BACK_VERSION;
use mtg_db::{Database, DbError, StoredReadBack};

/// Most read-backs one statement writes: a big write fills the write-ahead log the moves of games go through.
const ROWS_A_WRITE: usize = 200;

/// Fills the table `library` shares with the stored read-backs of this build; returns how many there are.
pub async fn load(db: &Database, library: &Library) -> usize {
    let Ok((rows, _)) = db.read_backs().since(READ_BACK_VERSION, 0).await else {
        return 0;
    };
    let count = rows.len();
    library.read_backs().add(rows.into_iter().filter_map(|row| {
        let clauses = serde_json::from_str(&row.differs).ok()?;
        Some((row.key, clauses))
    }));
    count
}

/// Stores what `library` and the libraries made of it read back since the last call; returns how many were new.
pub async fn keep(db: &Database, library: &Library) -> Result<u64, DbError> {
    let rows: Vec<StoredReadBack> = library
        .read_backs()
        .take_fresh()
        .into_iter()
        .filter_map(|(key, clauses)| {
            let differs = serde_json::to_string(&*clauses).ok()?;
            Some(StoredReadBack { key, differs })
        })
        .collect();
    let repo = db.read_backs();
    let mut stored = 0;
    for rows in rows.chunks(ROWS_A_WRITE) {
        stored += repo.add(READ_BACK_VERSION, rows).await?;
    }
    Ok(stored)
}
