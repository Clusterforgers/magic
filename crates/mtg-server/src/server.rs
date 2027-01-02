//! The HTTP server: routes, shared state and graceful shutdown.

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::http::header::{
    AUTHORIZATION, CACHE_CONTROL, CONTENT_TYPE, ETAG, IF_NONE_MATCH, RETRY_AFTER,
    X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderValue, Method};
use axum::middleware;
use axum::routing::{delete, get, patch, post, put};
use axum::serve::ListenerExt;
use sqlx::PgPool;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::set_header::SetResponseHeaderLayer;

use crate::auth::{self, Auth};
use crate::card_api;
use crate::card_support;
use crate::cards::CardSource;
use crate::config::ServerConfig;
use crate::delves::Delves;
use crate::images::{self, Images};
use crate::records::RecordError;
use crate::registry::{Registry, ResumeReport};
use crate::stats::Stats;
use crate::tournaments::Tournaments;
use crate::{
    again, api, bulk_reads, card_marks, client_errors, deck_groups, decks, delves, favourite_gifs,
    favourites, feedback, fix_marks, lobbies, my_games, play_on, precon_api, prefs, printings,
    read_share, reads, show_hand, stats, tournaments, tutorial, ws,
};

struct Inner {
    config: ServerConfig,
    registry: Registry,
    auth: Auth,
    /// The card database with the rules and what the engine runs; `None` without a database.
    cards: Option<CardSource>,
    /// The tournaments; `None` without a database.
    tournaments: Option<Tournaments>,
    /// The Delves runs; `None` without a database.
    delves: Option<Delves>,
    /// The player statistics; `None` without a database.
    stats: Option<Stats>,
    stop: watch::Receiver<bool>,
    sessions: mpsc::Sender<()>,
}

/// What a server keeps in its database besides games and accounts; all `None` without one.
struct Stores {
    cards: Option<CardSource>,
    tournaments: Option<Tournaments>,
    delves: Option<Delves>,
    stats: Option<Stats>,
}

/// What every handler can reach. Cheap to clone.
#[derive(Clone)]
pub(crate) struct AppState {
    inner: Arc<Inner>,
}

impl AppState {
    pub(crate) fn config(&self) -> &ServerConfig {
        &self.inner.config
    }

    pub(crate) fn registry(&self) -> &Registry {
        &self.inner.registry
    }

    /// The accounts: sign-in, sessions and the limits around them.
    pub(crate) fn auth(&self) -> &Auth {
        &self.inner.auth
    }

    /// The card database, for the card and deck endpoints; `None` on a server without a database.
    pub(crate) fn cards(&self) -> Option<&CardSource> {
        self.inner.cards.as_ref()
    }

    /// The tournaments, for their endpoints; `None` on a server without a database.
    pub(crate) fn tournaments(&self) -> Option<&Tournaments> {
        self.inner.tournaments.as_ref()
    }

    /// The Delves runs, for their endpoints; `None` on a server without a database.
    pub(crate) fn delves(&self) -> Option<&Delves> {
        self.inner.delves.as_ref()
    }

    /// The player statistics, for their endpoints; `None` on a server without a database.
    pub(crate) fn stats(&self) -> Option<&Stats> {
        self.inner.stats.as_ref()
    }

    /// Whether shutdown has begun.
    pub(crate) fn stopping(&self) -> bool {
        *self.inner.stop.borrow()
    }

    /// A receiver that reports shutdown.
    pub(crate) fn stop(&self) -> watch::Receiver<bool> {
        self.inner.stop.clone()
    }

    /// A handle a socket holds while it lives, so shutdown can wait for it.
    pub(crate) fn session_guard(&self) -> mpsc::Sender<()> {
        self.inner.sessions.clone()
    }
}

/// A game server: the registry of games plus the HTTP and WebSocket front end.
pub struct Server {
    state: AppState,
    stop: watch::Sender<bool>,
    drained: mpsc::Receiver<()>,
    resumed: ResumeReport,
}

impl Server {
    /// Builds a server that follows `config` and keeps its games in memory; nothing listens until
    /// [`Server::serve`]. Without a database there are no accounts: every account endpoint
    /// answers 503 and games are guest-only.
    pub fn new(config: ServerConfig) -> Server {
        let registry = Registry::new(&config);
        let auth = Auth::new(&config.auth, None);
        let stores = Stores {
            cards: None,
            tournaments: None,
            delves: None,
            stats: None,
        };
        Server::with_registry(config, registry, auth, stores, ResumeReport::default())
    }

    /// Builds a server that records its games and accounts in `pool` (already migrated by
    /// [`crate::migrate`]) and first brings back the games an earlier process left unfinished.
    ///
    /// A game that cannot be loaded is marked failed and skipped; only an unreachable database
    /// is an error.
    pub async fn open(config: ServerConfig, pool: PgPool) -> Result<Server, RecordError> {
        let cards = CardSource::new(pool.clone());
        Server::open_with(config, pool, cards).await
    }

    /// Like [`Server::open`] with connections of their own for the games (`games`, to the same database), so a move
    /// never waits for one that a page or the judging of cards holds.
    pub async fn open_beside(
        config: ServerConfig,
        pool: PgPool,
        games: PgPool,
    ) -> Result<Server, RecordError> {
        let cards = CardSource::new(pool.clone());
        Server::open_on(config, pool, games, cards).await
    }

    /// Like [`Server::open`] with the card source given, so the games, the card endpoints and the
    /// deck check share one set of rules and one idea of what the engine runs.
    pub async fn open_with(
        config: ServerConfig,
        pool: PgPool,
        cards: CardSource,
    ) -> Result<Server, RecordError> {
        Server::open_on(config, pool.clone(), pool, cards).await
    }

    async fn open_on(
        config: ServerConfig,
        pool: PgPool,
        games: PgPool,
        cards: CardSource,
    ) -> Result<Server, RecordError> {
        let cards = if cards.images().is_some() {
            cards
        } else {
            cards.with_images(Images::new(&config.images))
        };
        let auth = Auth::new(&config.auth, Some(pool.clone()));
        auth.sync_admin()
            .await
            .map_err(|error| RecordError::Unavailable(error.to_string()))?;
        feedback::FeedbackRepo::new(pool.clone())
            .set_review(config.feedback_review)
            .await
            .map_err(|error| RecordError::Unavailable(error.to_string()))?;
        let tournaments = Tournaments::new(pool.clone());
        let delves = Delves::new(pool.clone());
        let stats = Stats::new(pool.clone());
        let late_delves = Delves::new(pool.clone());
        let registry = Registry::with_card_source(&config, games, cards.clone());
        let (resumed, late) = registry.resume_and_late().await?;
        tracing::info!(
            resumed = resumed.resumed,
            lobbies = resumed.lobbies,
            finished = resumed.finished,
            expired = resumed.expired,
            failed = resumed.failed.len(),
            late = resumed.late.len(),
            "stored games loaded"
        );
        let left = crate::delves::close_left_fights(&registry, &delves).await;
        if left > 0 {
            tracing::info!(left, "ended Delves fights their runs no longer wait for");
        }
        if !late.is_empty() {
            let (registry, delves) = (registry.clone(), late_delves);
            tokio::spawn(async move {
                late.join_all().await;
                crate::delves::close_left_fights(&registry, &delves).await;
            });
        }
        let stores = Stores {
            cards: Some(cards),
            tournaments: Some(tournaments),
            delves: Some(delves),
            stats: Some(stats),
        };
        Ok(Server::with_registry(
            config, registry, auth, stores, resumed,
        ))
    }

    /// What loading the stored games did; empty for a server without a database.
    pub fn resumed(&self) -> &ResumeReport {
        &self.resumed
    }

    fn with_registry(
        config: ServerConfig,
        registry: Registry,
        auth: Auth,
        stores: Stores,
        resumed: ResumeReport,
    ) -> Server {
        let (stop, stop_receiver) = watch::channel(false);
        let (sessions, drained) = mpsc::channel(1);
        let state = AppState {
            inner: Arc::new(Inner {
                config,
                registry,
                auth,
                cards: stores.cards,
                tournaments: stores.tournaments,
                delves: stores.delves,
                stats: stores.stats,
                stop: stop_receiver,
                sessions,
            }),
        };
        Server {
            state,
            stop,
            drained,
            resumed,
        }
    }

    /// The registry of this server's games, for tests and admin tools.
    pub fn registry(&self) -> Registry {
        self.state.registry().clone()
    }

    /// The configuration in force.
    pub fn config(&self) -> &ServerConfig {
        self.state.config()
    }

    /// Serves `listener` until `shutdown` completes, then closes every socket with code 1001 and
    /// waits (up to the grace period) for them to finish.
    pub async fn serve(
        self,
        listener: TcpListener,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> io::Result<()> {
        let Server {
            state,
            stop,
            mut drained,
            ..
        } = self;
        let grace = state.config().shutdown_grace;
        let mut stopping = state.stop();
        let janitor = state.registry().spawn_janitor(state.stop());
        let registry = state.registry().clone();
        let choice_writer = registry.spawn_choice_writer(state.stop());
        let upkeep = state.auth().spawn_upkeep(state.stop());
        // Holds the state, so it ends on the stop signal before the sessions can drain.
        let settler = crate::delves::spawn_settler(state.clone());
        // Holds the state too.
        let counter = stats::spawn_writer(state.clone());
        let filmer = state.registry().spawn_filmer(state.stop());
        // The first visitor should not wait for the card library; the build stays off the runtime's workers.
        let warming = state.cards().cloned().map(|cards| {
            tokio::spawn(async move {
                cards.warm().await;
            })
        });
        // Small request/answer messages should not wait for Nagle's algorithm.
        let listener = listener.tap_io(|tcp| {
            if let Err(error) = tcp.set_nodelay(true) {
                tracing::debug!(%error, "could not set TCP_NODELAY");
            }
        });
        // The peer address is what the login limits count when no proxy is trusted.
        let app = router(state).into_make_service_with_connect_info::<SocketAddr>();
        let serving = axum::serve(listener, app).with_graceful_shutdown(async move {
            shutdown.await;
            // Upgraded sockets outlive axum's own graceful shutdown, so each one is told to leave.
            let _ = stop.send(true);
        });
        let finish = async {
            let served = serving.await;
            // Every session and the router's state hold a sender; the channel closes when all are gone.
            let _ = drained.recv().await;
            served
        };
        // Whatever is still open when the grace period after the signal ends (a stalled request, a
        // peer that never answers the close frame) is abandoned, so a stop signal always stops.
        let deadline = async {
            let _ = stopping.wait_for(|stopping| *stopping).await;
            tokio::time::sleep(grace).await;
        };
        let served = tokio::select! {
            served = finish => served,
            () = deadline => {
                tracing::warn!("connections were still open when the shutdown grace period ended");
                Ok(())
            }
        };
        janitor.abort();
        if let Some(warming) = warming {
            warming.abort();
        }
        if let Some(upkeep) = upkeep {
            upkeep.abort();
        }
        if let Some(settler) = settler {
            settler.abort();
        }
        if let Some(counter) = counter {
            counter.abort();
        }
        filmer.abort();
        // It stops by itself; a write it is in is let finish (`WRITE_LIMIT`).
        if let Some(writer) = choice_writer {
            let _ = writer.await;
        }
        registry.write_choice_times().await;
        served
    }
}

/// The routes of an account's favourite precons and GIFs.
fn favourite_routes() -> Router<AppState> {
    Router::new()
        .route("/api/favourites/precons", get(favourites::list))
        .route(
            "/api/favourites/precons/{code}",
            put(favourites::put).delete(favourites::remove),
        )
        .route(
            "/api/favourites/gifs",
            get(favourite_gifs::list).put(favourite_gifs::put),
        )
        .route("/api/favourites/gifs/{id}", delete(favourite_gifs::remove))
}

/// The deck-group routes: the groups, their order, and a deck's membership of one group.
fn deck_group_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/decks/{id}/groups/{group}",
            put(deck_groups::add_deck).delete(deck_groups::remove_deck),
        )
        .route(
            "/api/deck-groups",
            get(deck_groups::list).post(deck_groups::create),
        )
        .route("/api/deck-groups/order", put(deck_groups::reorder))
        .route(
            "/api/deck-groups/{id}",
            patch(deck_groups::change).delete(deck_groups::remove),
        )
}

/// The player statistics: the circle, one player, two of them, one game, and who may see them.
fn stats_routes() -> Router<AppState> {
    Router::new()
        .route("/api/stats/circle", get(stats::everybody))
        .route("/api/stats/players", get(stats::circle))
        .route("/api/stats/players/{user}", get(stats::player))
        .route("/api/stats/players/{user}/moments", get(stats::moments))
        .route("/api/stats/between/{user}/{other}", get(stats::between))
        .route("/api/stats/games/{id}", get(stats::game))
        .route(
            "/api/stats/sharing",
            get(stats::sharing).put(stats::set_sharing),
        )
}

/// The read routes: a deck's queue, an account's share, one card's draft and verdict, and the bulk approval of wording-only drafts.
fn read_routes() -> Router<AppState> {
    Router::new()
        .route("/api/reads", get(reads::list))
        .route(
            "/api/reads/bulk",
            get(bulk_reads::list).put(bulk_reads::approve),
        )
        .route(
            "/api/reads/{oracle_id}",
            get(reads::get_one).put(reads::put),
        )
        .route("/api/reads/share", get(read_share::share))
        .route("/api/reads/share/away", put(read_share::put_away))
        .route("/api/reads/{oracle_id}/pass", put(reads::pass))
}

/// The account routes: signing in and out, the settings of the signed-in account and the admin's.
fn account_routes() -> Router<AppState> {
    Router::new()
        .route("/api/auth/register", post(auth::register))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/password", post(auth::change_password))
        .route("/api/auth/account", delete(auth::delete_account))
        .route("/api/auth/me", get(auth::me))
        .route("/api/auth/options", get(auth::options))
        .route(
            "/api/admin/users",
            get(auth::list_accounts).post(auth::create_account),
        )
        .route("/api/admin/users/{id}", delete(auth::remove_account))
        .route("/api/admin/users/{id}/password", post(auth::reset_password))
        .route("/api/admin/games", get(crate::admin_games::list))
        .route("/api/admin/games/{id}/end", post(crate::admin_games::end))
}

/// The feedback routes: a writer's own pieces and the planned titles, and the admin's reading and planning.
fn feedback_routes() -> Router<AppState> {
    Router::new()
        .route("/api/feedback", get(feedback::mine).post(feedback::send))
        .route("/api/feedback/{id}", delete(feedback::take_back))
        .route("/api/feedback/planned", get(feedback::planned))
        .route(
            "/api/feedback/planned/{id}/me-too",
            put(feedback::me_too).delete(feedback::not_me),
        )
        .route("/api/admin/card-marks", get(card_marks::list))
        .route(
            "/api/admin/card-marks/{account}",
            delete(card_marks::take_back),
        )
        .route("/api/admin/feedback", get(feedback::admin_list))
        .route(
            "/api/admin/feedback/friends/{account}",
            put(feedback::vouch).delete(feedback::unvouch),
        )
        .route("/api/admin/feedback/{id}/plan", post(feedback::plan))
        .route("/api/admin/feedback/{id}/not-now", post(feedback::not_now))
        .route("/api/admin/feedback/{id}/reopen", post(feedback::reopen))
        .route("/api/admin/feedback/plans", get(feedback::admin_plans))
        .route("/api/admin/feedback/plans/{id}/done", post(feedback::done))
        .route(
            "/api/admin/feedback/closed/{account}",
            put(feedback::close).delete(feedback::open),
        )
}

/// The Delves routes: the content the web draws, the player's runs, creating, joining by code and acting.
fn delve_routes() -> Router<AppState> {
    Router::new()
        .route("/api/delves", get(delves::list).post(delves::create))
        .route("/api/delves/content", get(delves::content_of))
        .route("/api/delves/leaderboard", get(delves::leaderboard))
        .route("/api/delves/join/{code}", post(delves::join))
        .route("/api/delves/{id}", get(delves::get_one))
        .route("/api/delves/{id}/act", post(delves::act))
        .route(
            "/api/test/delves/{id}/boss-concedes",
            post(delves::boss_concedes),
        )
}

/// The tournament routes: the player's list, creating, signing up by invite and the organiser's controls.
fn tournament_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/tournaments",
            get(tournaments::list).post(tournaments::create),
        )
        .route("/api/tournaments/invite/{code}", get(tournaments::invite))
        .route(
            "/api/tournaments/invite/{code}/join",
            post(tournaments::join),
        )
        .route(
            "/api/tournaments/{id}",
            get(tournaments::get_one).delete(tournaments::remove),
        )
        .route("/api/tournaments/{id}/leave", post(tournaments::leave))
        .route("/api/tournaments/{id}/drop", post(tournaments::drop_self))
        .route(
            "/api/tournaments/{id}/entrants/{entrant}/drop",
            post(tournaments::drop_other),
        )
        .route("/api/tournaments/{id}/start", post(tournaments::start))
        .route("/api/tournaments/{id}/next", post(tournaments::next))
        .route(
            "/api/tournaments/{id}/games",
            post(tournaments::retry_games),
        )
        .route(
            "/api/tournaments/{id}/matches/{round}/{table}",
            put(tournaments::set_outcome),
        )
}

/// All routes of the server.
/// The routes of games: making one, its lobby and seats, and the game browser.
fn game_routes() -> Router<AppState> {
    Router::new()
        .route("/api/games", post(api::create_game))
        .route(
            "/api/games/{id}",
            get(api::game)
                .patch(lobbies::set_visibility)
                .delete(lobbies::close),
        )
        .route("/api/games/{id}/invites", get(lobbies::invites))
        .route("/api/games/{id}/teams", put(lobbies::set_teams))
        .route(
            "/api/games/{id}/seats/{seat}/team",
            put(lobbies::set_seat_team),
        )
        .route("/api/games/{id}/join", post(lobbies::join_game))
        .route("/api/games/{id}/replay", get(api::replay))
        .route("/api/games/{id}/replay/head", get(api::replay_head))
        .route(
            "/api/games/{id}/play-on",
            get(play_on::offer).post(play_on::open),
        )
        .route("/api/games/{id}/next", get(again::next))
        .route("/api/games/{id}/again", post(again::play_again))
        .route("/api/games/{id}/leave", post(lobbies::leave))
        .route(
            "/api/games/{id}/seats/{seat}/release",
            post(lobbies::release),
        )
        .route(
            "/api/games/{id}/seats/{seat}/deck",
            put(lobbies::choose_deck),
        )
        .route(
            "/api/games/{id}/seats/{seat}/bot",
            put(lobbies::fill_with_bot),
        )
        .route("/api/join", post(lobbies::join_by_code))
        .route("/api/join/look", post(lobbies::look_by_code))
        .route("/api/lobbies", get(lobbies::list))
}

pub(crate) fn router(state: AppState) -> Router {
    let origins = state
        .config()
        .allowed_origins
        .iter()
        .filter_map(|origin| HeaderValue::from_str(origin).ok());
    // Listed origins are trusted front ends, so they may send the session cookie along.
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        // A seat token travels as a bearer token and the lobby list is polled with its `ETag`.
        .allow_headers([CONTENT_TYPE, AUTHORIZATION, IF_NONE_MATCH])
        // A page of a listed origin reads the list's tag and how long to wait after a 429.
        .expose_headers([ETAG, RETRY_AFTER])
        .allow_credentials(true)
        .max_age(Duration::from_mins(10));
    Router::new()
        .route("/healthz", get(api::healthz))
        .route("/api/demo-decks", get(api::decks))
        .route("/api/cards", get(card_api::search))
        .route("/api/cards/{oracle_id}", get(card_api::detail))
        .route("/api/cards/{oracle_id}/printings", get(printings::of_card))
        .route(
            "/api/images/oracle/{oracle_id}/{face}/{size}",
            get(images::by_oracle),
        )
        .route(
            "/api/images/printing/{printing_id}/{face}/{size}",
            get(images::by_printing),
        )
        .route("/api/images/token/{face}/{size}", get(images::by_token))
        .route("/api/decks", get(decks::list).post(decks::create))
        .route("/api/decks/import", post(decks::import))
        .route("/api/decks/check", post(decks::check))
        .route(
            "/api/decks/{id}",
            get(decks::get_one)
                .put(decks::replace)
                .delete(decks::remove),
        )
        .route("/api/decks/{id}/export", get(decks::export))
        .route("/api/decks/{id}/printing", put(printings::set_line))
        .merge(deck_group_routes())
        .route("/api/me/printings", get(printings::preferred))
        .route(
            "/api/me/printings/{oracle_id}",
            put(printings::prefer).delete(printings::forget),
        )
        .merge(favourite_routes())
        .route("/api/card-support", get(card_support::overview))
        .route("/api/card-support/missing", get(card_support::missing))
        .route("/api/fix-marks", get(fix_marks::list))
        .route(
            "/api/fix-marks/{oracle_id}",
            put(fix_marks::put).delete(fix_marks::remove),
        )
        .merge(read_routes())
        .route("/api/client-errors", post(client_errors::report))
        .route("/api/precons", get(precon_api::list))
        .route("/api/precons/{code}", get(precon_api::get_one))
        .route("/api/tutorial", post(tutorial::start))
        .route("/api/tutorial/end", post(tutorial::end))
        .merge(game_routes())
        .merge(account_routes())
        .merge(feedback_routes())
        .merge(delve_routes())
        .merge(tournament_routes())
        .merge(stats_routes())
        .route("/api/me/prefs", get(prefs::get).put(prefs::put))
        .route("/api/me/watching", get(show_hand::get).put(show_hand::put))
        .route("/api/me/games", get(my_games::list))
        .route("/api/me/games/{id}", delete(my_games::remove))
        .route("/ws/delves/{id}", get(delves::follow))
        .route("/ws/{game}/{token}", get(ws::upgrade))
        .route("/ws/{game}/watch", get(ws::upgrade_watcher))
        .route("/ws/{game}", get(ws::upgrade_as_user))
        .fallback(api::not_found)
        .method_not_allowed_fallback(api::method_not_allowed)
        .layer(middleware::from_fn(api::to_the_end))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            api::same_site_only,
        ))
        .layer(cors)
        // Responses carry tokens and live state: never cache them (the pictures say otherwise for
        // themselves), never sniff them.
        .layer(SetResponseHeaderLayer::if_not_present(
            CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        // JSON shrinks to a tenth in gzip; pictures, upgrades and tiny bodies pass as they are (the default predicate).
        .layer(CompressionLayer::new())
        .with_state(state)
}
