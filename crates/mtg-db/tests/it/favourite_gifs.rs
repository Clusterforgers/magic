//! Goal: favourite GIFs are one row per account and name (keeping one again changes nothing), each account sees and removes only its own, the newest comes first, the cap holds for writes made at once and never for a GIF already kept, the table refuses what is out of bounds, and deleting an account's leaves the others'.

#![allow(clippy::unwrap_used)]

use mtg_db::{Database, FavouriteGifRepo, StoredGif};
use sqlx::PgPool;
use uuid::Uuid;

fn user(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn gif(id: &str) -> StoredGif {
    StoredGif {
        id: id.to_owned(),
        title: format!("The {id}"),
        url: format!("https://static.klipy.com/{id}.webp"),
        small: (id != "line").then(|| format!("https://static.klipy.com/{id}-xs.webp")),
        width: 300,
        height: 200,
    }
}

async fn repo(pool: PgPool) -> FavouriteGifRepo {
    let database = Database::from_pool(pool);
    database.migrate().await.unwrap();
    database.favourite_gifs()
}

async fn ids(repo: &FavouriteGifRepo, who: Uuid) -> Vec<String> {
    let kept = repo.list(who).await.unwrap();
    kept.into_iter().map(|gif| gif.id).collect()
}

#[sqlx::test(migrations = false)]
async fn a_gif_comes_back_whole_and_keeping_it_again_changes_nothing(pool: PgPool) {
    let repo = repo(pool).await;
    for id in ["cat", "line", "cat"] {
        assert!(repo.add(user(1), &gif(id), 9).await.unwrap());
    }
    assert_eq!(repo.list(user(1)).await.unwrap(), [gif("line"), gif("cat")]);
}

#[sqlx::test(migrations = false)]
async fn an_account_sees_and_removes_only_its_own(pool: PgPool) {
    let repo = repo(pool).await;
    repo.add(user(1), &gif("cat"), 9).await.unwrap();
    repo.add(user(2), &gif("cat"), 9).await.unwrap();
    repo.add(user(2), &gif("dog"), 9).await.unwrap();
    assert!(!repo.remove(user(1), "dog").await.unwrap());
    assert!(repo.remove(user(1), "cat").await.unwrap());
    assert!(!repo.remove(user(1), "cat").await.unwrap());
    assert_eq!(ids(&repo, user(1)).await, Vec::<String>::new());
    assert_eq!(ids(&repo, user(2)).await, ["dog", "cat"]);
}

#[sqlx::test(migrations = false)]
async fn the_cap_holds_for_writes_at_once_and_not_for_one_already_kept(pool: PgPool) {
    let repo = repo(pool).await;
    let writes: Vec<_> = (0..6)
        .map(|n| {
            let repo = repo.clone();
            tokio::spawn(async move { repo.add(user(1), &gif(&format!("g{n}")), 3).await.unwrap() })
        })
        .collect();
    let mut kept = 0;
    for write in writes {
        kept += usize::from(write.await.unwrap());
    }
    assert_eq!(kept, 3);
    let held = ids(&repo, user(1)).await;
    assert_eq!(held.len(), 3);
    assert!(repo.add(user(1), &gif(&held[0]), 3).await.unwrap());
    assert!(!repo.add(user(1), &gif("more"), 3).await.unwrap());
    assert!(repo.add(user(2), &gif("more"), 3).await.unwrap());
    repo.remove(user(1), &held[0]).await.unwrap();
    assert!(repo.add(user(1), &gif("more"), 3).await.unwrap());
}

#[sqlx::test(migrations = false)]
async fn the_table_refuses_what_is_out_of_bounds(pool: PgPool) {
    let repo = repo(pool).await;
    let long = "x".repeat(301);
    let wrong: [fn(&mut StoredGif, &str); 6] = [
        |gif, _| gif.id.clear(),
        |gif, long| gif.title = long.to_owned(),
        |gif, long| gif.url = long.to_owned(),
        |gif, long| gif.small = Some(long.to_owned()),
        |gif, _| gif.width = 0,
        |gif, _| gif.height = 4097,
    ];
    for (n, change) in wrong.iter().enumerate() {
        let mut one = gif("cat");
        change(&mut one, &long);
        assert!(repo.add(user(1), &one, 9).await.is_err(), "case {n}");
    }
    assert_eq!(ids(&repo, user(1)).await, Vec::<String>::new());
}

#[sqlx::test(migrations = false)]
async fn deleting_an_account_s_leaves_the_others_and_no_table_holds_none(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    let gone = FavouriteGifRepo::delete_all_of(&mut conn, user(1));
    assert_eq!(gone.await.unwrap(), 0);
    let repo = repo(pool).await;
    for (who, id) in [(1, "cat"), (1, "dog"), (2, "cat")] {
        repo.add(user(who), &gif(id), 9).await.unwrap();
    }
    let gone = FavouriteGifRepo::delete_all_of(&mut conn, user(1));
    assert_eq!(gone.await.unwrap(), 2);
    assert_eq!(ids(&repo, user(1)).await, Vec::<String>::new());
    assert_eq!(ids(&repo, user(2)).await, ["cat"]);
}
