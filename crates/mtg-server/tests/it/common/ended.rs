//! Goal: games that are over, put into the database as a server would have left them.

use mtg_server::GameRecipe;
use mtg_testkit::play_game;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

/// The log of the game of `recipe` as bots seeded with `seed` play it to its end, each event as it is stored, and its
/// result.
pub fn played(recipe: &GameRecipe, seed: u64) -> (Vec<Value>, Value) {
    let outcome = play_game(recipe.build().unwrap(), seed).unwrap();
    let events = outcome
        .events
        .iter()
        .map(|event| serde_json::to_value(event).unwrap())
        .collect();
    (events, serde_json::to_value(outcome.result).unwrap())
}

/// Stores a game that ended `day` days into December, with an entry of `users` for each seat: the account that held it.
pub async fn insert(
    pool: &PgPool,
    day: u32,
    recipe: Value,
    users: &[Option<Uuid>],
    (events, result): (Vec<Value>, Value),
) -> String {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO games (id, status, recipe, result, finished_at)
         VALUES ($1, 'finished', $2, $3, timestamptz '2026-12-01 20:00+00' + $4 * interval '1 day')",
    )
    .bind(id)
    .bind(recipe)
    .bind(result)
    .bind(i32::try_from(day).unwrap())
    .execute(pool)
    .await
    .unwrap();
    for (seat, user) in users.iter().enumerate() {
        sqlx::query(
            "INSERT INTO seats (game_id, seat, name, state, token_digest, user_id)
             VALUES ($1, $2, $3, 'issued', sha256('a seat link'), $4)",
        )
        .bind(id)
        .bind(i32::try_from(seat).unwrap())
        .bind(format!("Seat {seat}"))
        .bind(user)
        .execute(pool)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO game_events (game_id, seq, event)
         SELECT $1, t.ord - 1, t.event FROM unnest($2::jsonb[]) WITH ORDINALITY AS t(event, ord)",
    )
    .bind(id)
    .bind(events)
    .execute(pool)
    .await
    .unwrap();
    id.to_string()
}
