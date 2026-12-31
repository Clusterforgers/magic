//! Server settings: read from the environment with defaults, plus limits that tests may tune.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use mtg_protocol::rest::FeedbackReview;
use thiserror::Error;

use crate::actor::GameConfig;
use crate::credentials::Username;
use crate::dwell::Dwell;
use crate::game_pool::WorkLimits;
use crate::images::ImageConfig;
use crate::pace::{Clocks, MAX_CLOCK_SECS, Pace};
use crate::passwords::HashCost;

/// Listen address when `MTG_BIND` is unset.
pub const DEFAULT_BIND: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080);
/// Cap on concurrent games when `MTG_MAX_GAMES` is unset.
pub const DEFAULT_MAX_GAMES: usize = 100;
/// Shortest and longest idle time `MTG_IDLE_CLOSE_SECS` accepts, in seconds.
const IDLE_CLOSE_SECS: std::ops::RangeInclusive<u64> = 60..=7 * 24 * 3600;

/// Why the environment does not describe a usable server.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    /// `MTG_BIND` is not an `ip:port` pair.
    #[error("MTG_BIND must be an ip:port such as 127.0.0.1:8080, got {0:?}")]
    BadBind(String),
    /// `MTG_MAX_GAMES` is not a whole number of at least 1.
    #[error("MTG_MAX_GAMES must be a whole number of at least 1, got {0:?}")]
    BadMaxGames(String),
    /// `MTG_BOT_THINKERS` is not a whole number of at least 1.
    #[error("MTG_BOT_THINKERS must be a whole number of at least 1, got {0:?}")]
    BadBotThinkers(String),
    /// `MTG_GAME_THREADS` is not a whole number of at least 1.
    #[error("MTG_GAME_THREADS must be a whole number of at least 1, got {0:?}")]
    BadGameThreads(String),
    /// `MTG_MOVE_LIMIT_SECS` is not a whole number of seconds from 2 to 600.
    #[error("MTG_MOVE_LIMIT_SECS must be a whole number of seconds from 2 to 600, got {0:?}")]
    BadMoveLimit(String),
    /// `MTG_IDLE_CLOSE_SECS` is not a whole number of seconds from 60 to 604800.
    #[error("MTG_IDLE_CLOSE_SECS must be a whole number of seconds from 60 to 604800, got {0:?}")]
    BadIdleCloseSecs(String),
    /// `MTG_BOTS_ALONE_SECS` is not a whole number of seconds from 60 to 604800.
    #[error("MTG_BOTS_ALONE_SECS must be a whole number of seconds from 60 to 604800, got {0:?}")]
    BadBotsAloneSecs(String),
    /// `MTG_PRACTICE_ALONE_SECS` is not a whole number of seconds from 60 to 604800.
    #[error(
        "MTG_PRACTICE_ALONE_SECS must be a whole number of seconds from 60 to 604800, got {0:?}"
    )]
    BadPracticeAloneSecs(String),
    /// An `MTG_ALLOWED_ORIGINS` entry is not `http(s)://host[:port]`.
    #[error("MTG_ALLOWED_ORIGINS entry {0:?} is not an origin such as https://host[:port]")]
    BadOrigin(String),
    /// `MTG_AUTO_PASS` is not a switch.
    #[error("MTG_AUTO_PASS must be 1 or 0 (also on, off, true, false), got {0:?}")]
    BadAutoPass(String),
    /// `MTG_RESPONSE_SECS` is not a number of seconds.
    #[error(
        "MTG_RESPONSE_SECS must be a whole number of seconds, 0 for no clock, at most 86400, got {0:?}"
    )]
    BadResponseSecs(String),
    /// `MTG_BLOCK_SECS` is not a number of seconds.
    #[error(
        "MTG_BLOCK_SECS must be a whole number of seconds, 0 for no clock, at most 86400, got {0:?}"
    )]
    BadBlockSecs(String),
    /// `MTG_THINK_SECS` is not a number of seconds.
    #[error(
        "MTG_THINK_SECS must be a whole number of seconds, 0 for no clock, at most 86400, got {0:?}"
    )]
    BadThinkSecs(String),
    /// `MTG_ACTIVE_SECS` is not a number of seconds.
    #[error(
        "MTG_ACTIVE_SECS must be a whole number of seconds, 0 for no clock, at most 86400, got {0:?}"
    )]
    BadActiveSecs(String),
    /// `MTG_EXTENSION_SECS` is not a number of seconds.
    #[error(
        "MTG_EXTENSION_SECS must be a whole number of seconds, 0 for no bank, at most 86400, got {0:?}"
    )]
    BadExtensionSecs(String),
    /// `MTG_CLOCK_GRACE_SECS` is not a number of seconds.
    #[error(
        "MTG_CLOCK_GRACE_SECS must be a whole number of seconds, 0 to show the countdown at once, at most 86400, got {0:?}"
    )]
    BadClockGraceSecs(String),
    /// `MTG_DWELL_MS` is not a range or a number of milliseconds.
    #[error(
        "MTG_DWELL_MS must be a range such as 250-700, or one whole number of milliseconds, 0 for no wait, at most 5000, got {0:?}"
    )]
    BadDwellMs(String),
    /// `FEEDBACK_REVIEW` is neither `friends` nor `public`.
    #[error("FEEDBACK_REVIEW must be friends or public, got {0:?}")]
    BadFeedbackReview(String),
    /// `MTG_REGISTRATION` is neither `open` nor `closed`.
    #[error("MTG_REGISTRATION must be open or closed, got {0:?}")]
    BadRegistration(String),
    /// A name in `MTG_ADMIN_USERNAMES` or `MTG_ADMIN_USERNAME` (the variable, the name) is not a valid username.
    #[error("{0} must list usernames of 3 to 32 letters, digits, _ or -, got {1:?}")]
    BadAdminUsername(&'static str, String),
    /// `MTG_COOKIE_SECURE` is not `1`, `0`, `true` or `false`.
    #[error("MTG_COOKIE_SECURE must be 1 or 0, got {0:?}")]
    BadCookieSecure(String),
    /// `MTG_TRUSTED_PROXIES` is not a whole number from 0 to 16.
    #[error("MTG_TRUSTED_PROXIES must be a whole number from 0 to 16, got {0:?}")]
    BadTrustedProxies(String),
    /// `MTG_IMAGE_CACHE_MIB` is not a whole number of mebibytes from 1 to 1048576.
    #[error("MTG_IMAGE_CACHE_MIB must be a whole number from 1 to 1048576, got {0:?}")]
    BadImageCacheMib(String),
    /// `MTG_SEED` is not a whole number from 0 to 18446744073709551615.
    #[error("MTG_SEED must be a whole number from 0 to 18446744073709551615, got {0:?}")]
    BadSeed(String),
    /// `MTG_TUTORIAL_BEAT_MS` is not a number of milliseconds.
    #[error(
        "MTG_TUTORIAL_BEAT_MS must be a whole number of milliseconds, 0 for no wait, at most 5000, got {0:?}"
    )]
    BadTutorialBeatMs(String),
    /// `MTG_TEST_HOOKS` is not `1`, `0`, `true` or `false`.
    #[error("MTG_TEST_HOOKS must be 1 or 0, got {0:?}")]
    BadTestHooks(String),
    /// `MTG_REGISTER_PER_IP` is not a whole number from 1 to 100000.
    #[error("MTG_REGISTER_PER_IP must be a whole number from 1 to 100000, got {0:?}")]
    BadRegisterPerIp(String),
}

/// How long the Learn course's bot waits before each answer when `MTG_TUTORIAL_BEAT_MS` is unset.
pub const TUTORIAL_BEAT: Duration = Duration::from_millis(700);
/// The longest beat `MTG_TUTORIAL_BEAT_MS` accepts, in milliseconds.
const MAX_TUTORIAL_BEAT_MS: u64 = 5_000;
/// Most registrations `MTG_REGISTER_PER_IP` may allow an address in one window.
const MAX_REGISTER_PER_IP: u32 = 100_000;
/// Most reverse proxies `MTG_TRUSTED_PROXIES` may name.
const MAX_TRUSTED_PROXIES: usize = 16;

/// Whether anybody may make a new account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Registration {
    /// Anyone who can reach the server.
    Open,
    /// Nobody; existing accounts keep working.
    Closed,
}

/// How many tries the account endpoints, the join code lookup and the lobby list allow inside one
/// window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttemptLimits {
    /// Length of one counting window; a counter starts at the first try and ends a window later.
    pub window: Duration,
    /// Logins from one address that fail before it is turned away (successes do not count).
    pub login_per_ip: u32,
    /// Logins for one username that fail before it is turned away, whoever sends them.
    pub login_per_username: u32,
    /// Registrations one address may try (`MTG_REGISTER_PER_IP`; only the browser tests' server raises it).
    pub register_per_ip: u32,
    /// Accounts one admin may make, set a password for or remove through the admin routes inside `window`, so they
    /// cannot be used to burn CPU on password hashes. Counted apart from `register_per_ip`.
    pub admin_creates_per_account: u32,
    /// Length of the window in which join code misses are counted.
    pub code_window: Duration,
    /// Join codes one address may miss inside `code_window` before it is turned away (a code that
    /// finds its game does not count).
    pub code_misses_per_ip: u32,
    /// Length of the window in which requests for the lobby list are counted.
    pub lobby_window: Duration,
    /// Requests for the lobby list one address may make inside `lobby_window` before it is turned
    /// away; every request counts, a cached answer (`304`) too. An open Play page asks every 5
    /// seconds, and the windows of a whole household share one address.
    pub lobby_requests_per_ip: u32,
    /// Requests for the precon list or one precon that one address may make inside `lobby_window`
    /// before it is turned away; every request counts.
    pub precon_requests_per_ip: u32,
    /// Changes to its favourite precons and GIFs one account may make inside `window`; keeping and taking away count.
    pub favourite_writes_per_user: u32,
    /// Requests to the read endpoints one account may make inside `lobby_window`, lists, cards and verdicts alike.
    pub read_requests_per_user: u32,
    /// Requests for player statistics one account may make inside `lobby_window`; every request counts.
    pub stats_requests_per_user: u32,
    /// Marks and unmarks of cards to fix one account may make inside `window`; both count.
    pub fix_mark_writes_per_user: u32,
    /// Requests to the feedback endpoints one account may make inside `lobby_window`; every request counts.
    pub feedback_requests_per_user: u32,
    /// Presses of Play again one address may make inside `lobby_window`; every press counts.
    pub again_per_ip: u32,
    /// Crash reports of the web client one address may send inside `lobby_window`; the rest are dropped.
    pub client_errors_per_ip: u32,
}

impl Default for AttemptLimits {
    fn default() -> Self {
        AttemptLimits {
            window: Duration::from_mins(15),
            login_per_ip: 30,
            login_per_username: 10,
            register_per_ip: 10,
            admin_creates_per_account: 20,
            code_window: Duration::from_mins(1),
            code_misses_per_ip: 5,
            lobby_window: Duration::from_mins(1),
            lobby_requests_per_ip: 240,
            precon_requests_per_ip: 60,
            favourite_writes_per_user: 200,
            read_requests_per_user: 120,
            stats_requests_per_user: 120,
            fix_mark_writes_per_user: 200,
            feedback_requests_per_user: 60,
            again_per_ip: 20,
            client_errors_per_ip: 10,
        }
    }
}

/// Accounts and sessions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthConfig {
    /// Whether new accounts may be made (`MTG_REGISTRATION=open|closed`).
    pub registration: Registration,
    /// The accounts that are admins and make the others (`MTG_ADMIN_USERNAMES`, comma-separated, plus
    /// `MTG_ADMIN_USERNAME`; trimmed, blanks skipped, one entry per name ignoring case). The server sets the
    /// flag of these accounts and clears every other at start; empty: nobody is admin.
    pub admins: Vec<String>,
    /// Whether the session cookie is marked `Secure` (`MTG_COOKIE_SECURE=1`); set it behind TLS.
    pub cookie_secure: bool,
    /// How long a session lasts after sign-in.
    pub session_lifetime: Duration,
    /// How much work one password hash takes.
    pub hash_cost: HashCost,
    /// Password hashes that may run at once; the rest wait for a slot.
    pub hash_jobs: usize,
    /// Limits on failed logins and on registrations.
    pub limits: AttemptLimits,
    /// Reverse proxies in front of the server (`MTG_TRUSTED_PROXIES`). With `n > 0` the client
    /// address is the `n`-th entry from the right of `X-Forwarded-For`; with 0 that header is
    /// ignored, because anybody can send it.
    pub trusted_proxies: usize,
    /// Time between purges of expired sessions.
    pub purge_every: Duration,
}

impl Default for AuthConfig {
    fn default() -> Self {
        AuthConfig {
            registration: Registration::Open,
            admins: Vec::new(),
            cookie_secure: false,
            session_lifetime: Duration::from_hours(24 * 30),
            hash_cost: HashCost::default(),
            hash_jobs: 4,
            limits: AttemptLimits::default(),
            trusted_proxies: 0,
            purge_every: Duration::from_hours(1),
        }
    }
}

/// Timers and size limits of one WebSocket connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SocketLimits {
    /// Time a new socket has to send `Join`.
    pub join_timeout: Duration,
    /// Time between pings.
    pub ping_every: Duration,
    /// A socket that answered no ping for this long is closed.
    pub idle_timeout: Duration,
    /// Time one outgoing frame may take before the client counts as stalled.
    pub send_timeout: Duration,
    /// Largest incoming frame and message, in bytes.
    pub max_frame: usize,
    /// Messages a connection may send in a burst.
    pub burst: u32,
    /// Messages per second a connection may keep sending.
    pub per_second: u32,
    /// Malformed messages in a row after which the socket is closed.
    pub max_bad_in_a_row: u32,
}

impl Default for SocketLimits {
    fn default() -> Self {
        SocketLimits {
            join_timeout: Duration::from_secs(10),
            ping_every: Duration::from_secs(20),
            idle_timeout: Duration::from_mins(1),
            send_timeout: Duration::from_secs(10),
            max_frame: 64 * 1024,
            burst: 40,
            per_second: 20,
            max_bad_in_a_row: 5,
        }
    }
}

/// How long the registry keeps games nobody is using.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    /// Time between sweeps.
    pub sweep_every: Duration,
    /// A finished game is dropped this long after the sweep first saw it finished.
    pub finished_after: Duration,
    /// A lobby that never started is dropped this long after creation.
    pub lobby_after: Duration,
    /// A started game is closed after this long with no person at a seat and no answer taken (`MTG_IDLE_CLOSE_SECS`).
    pub abandoned_after: Duration,
    /// A started game with bot seats is closed after this long with no person connected, however the bots play on
    /// (`MTG_BOTS_ALONE_SECS`).
    pub bots_alone_after: Duration,
    /// A practice game (the Learn course) is closed after this long with no learner connected, so a reload resumes it
    /// and a left lesson ends soon (`MTG_PRACTICE_ALONE_SECS`).
    pub practice_alone_after: Duration,
}

impl Retention {
    /// Reads `MTG_IDLE_CLOSE_SECS`, `MTG_BOTS_ALONE_SECS` and `MTG_PRACTICE_ALONE_SECS` through `get`; a blank or
    /// missing value leaves the default.
    fn apply_env(&mut self, get: &impl Fn(&str) -> Option<String>) -> Result<(), ConfigError> {
        let seconds = |text: &str| {
            text.trim()
                .parse::<u64>()
                .ok()
                .filter(|s| IDLE_CLOSE_SECS.contains(s))
                .map(Duration::from_secs)
        };
        if let Some(text) = get("MTG_IDLE_CLOSE_SECS") {
            self.abandoned_after = seconds(&text).ok_or(ConfigError::BadIdleCloseSecs(text))?;
        }
        if let Some(text) = get("MTG_BOTS_ALONE_SECS") {
            self.bots_alone_after = seconds(&text).ok_or(ConfigError::BadBotsAloneSecs(text))?;
        }
        if let Some(text) = get("MTG_PRACTICE_ALONE_SECS") {
            self.practice_alone_after =
                seconds(&text).ok_or(ConfigError::BadPracticeAloneSecs(text))?;
        }
        Ok(())
    }
}

impl Default for Retention {
    fn default() -> Self {
        Retention {
            sweep_every: Duration::from_secs(30),
            finished_after: Duration::from_mins(10),
            lobby_after: Duration::from_hours(1),
            abandoned_after: Duration::from_hours(1),
            bots_alone_after: Duration::from_mins(15),
            practice_alone_after: Duration::from_mins(3),
        }
    }
}

/// Everything the server needs to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    /// Address to listen on (`MTG_BIND`).
    pub bind: SocketAddr,
    /// Origins besides the server's own host that may open a game socket (`MTG_ALLOWED_ORIGINS`).
    pub allowed_origins: Vec<String>,
    /// Most games alive at once (`MTG_MAX_GAMES`).
    pub max_games: usize,
    /// Seed every game uses instead of a random one (`MTG_SEED`); for replaying a game, not for production.
    pub fixed_seed: Option<u64>,
    /// Tunables handed to each game actor.
    pub game: GameConfig,
    /// The threads games compute on (`MTG_GAME_THREADS`) and how long a move may take (`MTG_MOVE_LIMIT_SECS`).
    pub work: WorkLimits,
    /// Per-connection timers and limits.
    pub socket: SocketLimits,
    /// When the janitor drops games.
    pub retention: Retention,
    /// How long shutdown waits for sockets to finish closing.
    pub shutdown_grace: Duration,
    /// Accounts, sessions and the limits around them.
    pub auth: AuthConfig,
    /// The picture cache and its upstream.
    pub images: ImageConfig,
    /// How long a bot seat waits before each answer ([`crate::bots::BOT_DELAY`]).
    pub bot_delay: Duration,
    /// How many bots may think at once across the server (`MTG_BOT_THINKERS`; one fewer than the cores by default).
    pub bot_thinkers: usize,
    /// Whether the hooks that browser tests use to end a fight early are served (`MTG_TEST_HOOKS=1`); never for production.
    pub test_hooks: bool,
    /// The release the server runs as (`MTG_RELEASE`, `dev` by default), which the choice times are kept by.
    pub release: String,
    /// Who gives feedback, so who may read it first (`FEEDBACK_REVIEW=friends|public`, `friends` by default).
    pub feedback_review: FeedbackReview,
    /// How long the Learn course's bot waits before each answer (`MTG_TUTORIAL_BEAT_MS`, 700 by default).
    pub tutorial_beat: Duration,
}

impl Default for ServerConfig {
    fn default() -> Self {
        ServerConfig {
            bind: DEFAULT_BIND,
            allowed_origins: Vec::new(),
            max_games: DEFAULT_MAX_GAMES,
            fixed_seed: None,
            game: GameConfig::default(),
            work: WorkLimits::default(),
            socket: SocketLimits::default(),
            retention: Retention::default(),
            shutdown_grace: Duration::from_secs(5),
            auth: AuthConfig::default(),
            images: ImageConfig::default(),
            bot_delay: crate::bots::BOT_DELAY,
            bot_thinkers: crate::bots::Thinkers::for_machine(),
            test_hooks: false,
            release: crate::choice_times::NO_RELEASE.to_owned(),
            feedback_review: FeedbackReview::Friends,
            tutorial_beat: TUTORIAL_BEAT,
        }
    }
}

/// `text` as a whole number of at least 1.
fn at_least_one(text: &str) -> Option<usize> {
    text.trim().parse::<usize>().ok().filter(|n| *n >= 1)
}

/// The practice bot's wait in milliseconds, at most `MAX_TUTORIAL_BEAT_MS`.
fn beat(text: &str) -> Option<Duration> {
    let ms = text.trim().parse::<u64>().ok();
    ms.filter(|ms| *ms <= MAX_TUTORIAL_BEAT_MS)
        .map(Duration::from_millis)
}

/// Who gives feedback, by name.
fn review(text: &str) -> Option<FeedbackReview> {
    match text.trim().to_ascii_lowercase().as_str() {
        "friends" => Some(FeedbackReview::Friends),
        "public" => Some(FeedbackReview::Public),
        _ => None,
    }
}

/// `text` as an on/off switch: `1` or `true`, `0` or `false`, in any case.
fn switch(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

/// Reads `MTG_GAME_THREADS` and `MTG_MOVE_LIMIT_SECS` into `work`.
fn apply_work(
    work: &mut WorkLimits,
    get: &impl Fn(&str) -> Option<String>,
) -> Result<(), ConfigError> {
    if let Some(text) = get("MTG_GAME_THREADS") {
        work.threads = at_least_one(&text).ok_or(ConfigError::BadGameThreads(text))?;
    }
    if let Some(text) = get("MTG_MOVE_LIMIT_SECS") {
        let limit = text
            .trim()
            .parse::<u64>()
            .ok()
            .filter(|secs| (2..=600).contains(secs));
        work.limit = Duration::from_secs(limit.ok_or(ConfigError::BadMoveLimit(text))?);
    }
    Ok(())
}

/// A setting that lives as long as the process: read once at the start and shared by every game.
fn for_the_process(text: &str) -> &'static str {
    Box::leak(text.trim().to_owned().into_boxed_str())
}

impl ServerConfig {
    /// Reads `MTG_BIND`, `MTG_ALLOWED_ORIGINS`, `MTG_MAX_GAMES`, `MTG_BOT_THINKERS`, `MTG_GAME_THREADS`, `MTG_MOVE_LIMIT_SECS`, `MTG_IDLE_CLOSE_SECS`, `MTG_AUTO_PASS`, `MTG_RESPONSE_SECS`,
    /// `MTG_BLOCK_SECS`, `MTG_THINK_SECS`, `MTG_ACTIVE_SECS`, `MTG_EXTENSION_SECS`, `MTG_CLOCK_GRACE_SECS`,
    /// `MTG_DWELL_MS`, `MTG_REGISTRATION`, `MTG_ADMIN_USERNAME`, `MTG_COOKIE_SECURE`, `MTG_TRUSTED_PROXIES`, `MTG_SEED`,
    /// `MTG_REGISTER_PER_IP`, `MTG_TEST_HOOKS`, `MTG_TUTORIAL_BEAT_MS`, `MTG_RELEASE`, `MTG_IMAGE_CACHE`, `MTG_IMAGE_CACHE_MIB` and `KLIPY_KEY` from the process environment.
    pub fn from_env() -> Result<ServerConfig, ConfigError> {
        let mut config = ServerConfig::from_lookup(|key| {
            std::env::var_os(key).map(|value| value.to_string_lossy().into_owned())
        })?;
        config.game.words_ahead = true;
        Ok(config)
    }

    /// Like [`ServerConfig::from_env`] with variables supplied by `lookup`; blank values count as unset.
    pub fn from_lookup(
        lookup: impl Fn(&str) -> Option<String>,
    ) -> Result<ServerConfig, ConfigError> {
        let get = |key: &str| lookup(key).filter(|value| !value.trim().is_empty());
        let mut config = ServerConfig::default();
        if let Some(text) = get("MTG_BIND") {
            config.bind = text
                .trim()
                .parse()
                .map_err(|_| ConfigError::BadBind(text.clone()))?;
        }
        if let Some(text) = get("MTG_MAX_GAMES") {
            config.max_games = at_least_one(&text).ok_or(ConfigError::BadMaxGames(text))?;
        }
        if let Some(text) = get("MTG_BOT_THINKERS") {
            config.bot_thinkers = at_least_one(&text).ok_or(ConfigError::BadBotThinkers(text))?;
        }
        apply_work(&mut config.work, &get)?;
        config.retention.apply_env(&get)?;
        if let Some(text) = get("MTG_ALLOWED_ORIGINS") {
            for entry in text.split(',').map(str::trim).filter(|e| !e.is_empty()) {
                let origin = normalize_origin(entry)
                    .ok_or_else(|| ConfigError::BadOrigin(entry.to_owned()))?;
                if !config.allowed_origins.contains(&origin) {
                    config.allowed_origins.push(origin);
                }
            }
        }
        if let Some(text) = get("MTG_AUTO_PASS") {
            config.game.pace.auto_pass =
                parse_switch(&text).ok_or(ConfigError::BadAutoPass(text))?;
        }
        apply_clock_env(&mut config.game.pace, &get)?;
        if let Some(text) = get("MTG_CLOCK_GRACE_SECS") {
            let seconds = parse_seconds(&text).ok_or(ConfigError::BadClockGraceSecs(text))?;
            config.game.pace.grace = Duration::from_secs(seconds);
        }
        if let Some(text) = get("MTG_DWELL_MS") {
            config.game.pace.dwell = Dwell::parse(&text).ok_or(ConfigError::BadDwellMs(text))?;
        }
        if let Some(text) = get("MTG_REGISTRATION") {
            config.auth.registration = match text.trim().to_ascii_lowercase().as_str() {
                "open" => Registration::Open,
                "closed" => Registration::Closed,
                _ => return Err(ConfigError::BadRegistration(text)),
            };
        }
        for variable in ["MTG_ADMIN_USERNAMES", "MTG_ADMIN_USERNAME"] {
            let Some(text) = get(variable) else { continue };
            for name in text
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
            {
                if Username::parse(name).is_err() {
                    return Err(ConfigError::BadAdminUsername(variable, name.to_owned()));
                }
                let admins = &mut config.auth.admins;
                if !admins.iter().any(|known| known.eq_ignore_ascii_case(name)) {
                    admins.push(name.to_owned());
                }
            }
        }
        if let Some(text) = get("MTG_COOKIE_SECURE") {
            config.auth.cookie_secure = switch(&text).ok_or(ConfigError::BadCookieSecure(text))?;
        }
        if let Some(text) = get("MTG_TEST_HOOKS") {
            config.test_hooks = switch(&text).ok_or(ConfigError::BadTestHooks(text))?;
        }
        config.game.gif_key = get("KLIPY_KEY").map(|key| for_the_process(&key));
        if let Some(text) = get("MTG_RELEASE") {
            // Only a label, so an odd one is trimmed instead of refusing the start.
            config.release = crate::choice_times::release_name(&text);
        }
        if let Some(text) = get("FEEDBACK_REVIEW") {
            config.feedback_review = review(&text).ok_or(ConfigError::BadFeedbackReview(text))?;
        }
        if let Some(text) = get("MTG_TUTORIAL_BEAT_MS") {
            config.tutorial_beat = beat(&text).ok_or(ConfigError::BadTutorialBeatMs(text))?;
        }
        if let Some(text) = get("MTG_TRUSTED_PROXIES") {
            config.auth.trusted_proxies = match text.trim().parse::<usize>() {
                Ok(n) if n <= MAX_TRUSTED_PROXIES => n,
                _ => return Err(ConfigError::BadTrustedProxies(text)),
            };
        }
        if let Some(text) = get("MTG_REGISTER_PER_IP") {
            config.auth.limits.register_per_ip = match text.trim().parse::<u32>() {
                Ok(n) if (1..=MAX_REGISTER_PER_IP).contains(&n) => n,
                _ => return Err(ConfigError::BadRegisterPerIp(text)),
            };
        }
        if let Some(text) = get("MTG_SEED") {
            config.fixed_seed = Some(
                text.trim()
                    .parse::<u64>()
                    .map_err(|_| ConfigError::BadSeed(text))?,
            );
        }
        config.images = ImageConfig::from_lookup(&get)?;
        Ok(config)
    }
}

/// A switch written as 1/0, on/off or true/false, in any case.
fn parse_switch(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" => Some(true),
        "0" | "off" | "false" => Some(false),
        _ => None,
    }
}

/// A clock in whole seconds; nothing above a day is accepted.
fn parse_seconds(raw: &str) -> Option<u64> {
    raw.trim()
        .parse::<u64>()
        .ok()
        .filter(|s| *s <= MAX_CLOCK_SECS)
}

/// Applies the `MTG_*_SECS` clock settings to `pace`: each sets its length for `Relaxed` and `Quick` tables alike.
fn apply_clock_env(
    pace: &mut Pace,
    get: &impl Fn(&str) -> Option<String>,
) -> Result<(), ConfigError> {
    type Setter = fn(&mut Clocks, Option<Duration>);
    type Refusal = fn(String) -> ConfigError;
    let settings: [(&str, Refusal, Setter); 5] = [
        (
            "MTG_RESPONSE_SECS",
            ConfigError::BadResponseSecs,
            |clocks, clock| clocks.response = clock,
        ),
        (
            "MTG_BLOCK_SECS",
            ConfigError::BadBlockSecs,
            |clocks, clock| clocks.blocks = clock,
        ),
        (
            "MTG_THINK_SECS",
            ConfigError::BadThinkSecs,
            |clocks, clock| clocks.think = clock,
        ),
        (
            "MTG_ACTIVE_SECS",
            ConfigError::BadActiveSecs,
            |clocks, clock| clocks.active = clock,
        ),
        (
            "MTG_EXTENSION_SECS",
            ConfigError::BadExtensionSecs,
            |clocks, clock| clocks.extension = clock,
        ),
    ];
    for (key, error, set) in settings {
        if let Some(text) = get(key) {
            let seconds = parse_seconds(&text).ok_or_else(|| error(text))?;
            let clock = clock_of(seconds);
            pace.set_clocks(|clocks| set(clocks, clock));
        }
    }
    Ok(())
}

/// The clock for a number of seconds; 0 is no clock at all.
fn clock_of(seconds: u64) -> Option<Duration> {
    (seconds > 0).then(|| Duration::from_secs(seconds))
}

/// The lowercase `scheme://host[:port]` form of an origin, or `None` if `raw` is not one.
fn normalize_origin(raw: &str) -> Option<String> {
    let lower = raw.trim().trim_end_matches('/').to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let (host, port) = match rest.rsplit_once(':') {
        Some((host, port)) if !port.contains(']') => (host, Some(port)),
        _ => (rest, None),
    };
    let host_ok = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'));
    let port_ok =
        port.is_none_or(|p| (1..=5).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()));
    (host_ok && port_ok).then_some(lower)
}

#[cfg(test)]
mod tests {
    //! Goal: the environment table maps to the right settings, blank values mean defaults, and every malformed value is refused with its own error.
    use super::*;
    use rstest::rstest;

    /// Seconds between two requests of an open Play page (`POLL_MS` of `useOpenGames.ts`).
    const LOBBY_POLL_SECS: u64 = 5;

    #[rstest]
    #[case::two_windows(2)]
    #[case::a_pod_in_one_room(4)]
    #[case::two_pods_with_two_windows_each(16)]
    fn the_play_pages_of_one_address_stay_under_the_limit(#[case] windows: u64) {
        let limits = AttemptLimits::default();
        let asked = windows * limits.lobby_window.as_secs() / LOBBY_POLL_SECS;
        assert!(asked < u64::from(limits.lobby_requests_per_ip), "{asked}");
    }

    fn load(pairs: &[(&str, &str)]) -> Result<ServerConfig, ConfigError> {
        ServerConfig::from_lookup(|key| {
            pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    #[test]
    fn defaults_are_local_only_and_unseeded() {
        let config = load(&[]).unwrap();
        assert_eq!(config, ServerConfig::default());
        assert_eq!(config.bind.to_string(), "127.0.0.1:8080");
        assert_eq!(config.allowed_origins, Vec::<String>::new());
        assert_eq!(config.max_games, 100);
        assert_eq!(config.fixed_seed, None);
        assert_eq!(config.socket.join_timeout, Duration::from_secs(10));
        assert_eq!(config.socket.ping_every, Duration::from_secs(20));
        assert_eq!(config.socket.idle_timeout, Duration::from_mins(1));
        assert_eq!(config.socket.max_frame, 64 * 1024);
    }

    #[rstest]
    #[case("0.0.0.0:9000", "0.0.0.0:9000")]
    #[case(" 127.0.0.1:1 ", "127.0.0.1:1")]
    #[case("[::1]:8081", "[::1]:8081")]
    #[case("", "127.0.0.1:8080")]
    #[case("   ", "127.0.0.1:8080")]
    fn bind_addresses(#[case] text: &str, #[case] expected: &str) {
        let config = load(&[("MTG_BIND", text)]).unwrap();
        assert_eq!(config.bind.to_string(), expected);
    }

    #[rstest]
    #[case("localhost:8080")]
    #[case("8080")]
    #[case("1.2.3.4")]
    #[case("1.2.3.4:99999")]
    #[case("http://127.0.0.1:8080")]
    fn bad_bind_addresses(#[case] text: &str) {
        assert_eq!(
            load(&[("MTG_BIND", text)]),
            Err(ConfigError::BadBind(text.to_owned()))
        );
    }

    #[rstest]
    #[case("1", 1)]
    #[case("250", 250)]
    #[case(" 7 ", 7)]
    #[case("", 100)]
    fn game_caps(#[case] text: &str, #[case] expected: usize) {
        assert_eq!(
            load(&[("MTG_MAX_GAMES", text)]).unwrap().max_games,
            expected
        );
    }

    #[rstest]
    #[case("0")]
    #[case("-1")]
    #[case("ten")]
    #[case("1.5")]
    #[case("99999999999999999999999")]
    fn bad_game_caps(#[case] text: &str) {
        assert_eq!(
            load(&[("MTG_MAX_GAMES", text)]),
            Err(ConfigError::BadMaxGames(text.to_owned()))
        );
        assert_eq!(
            load(&[("MTG_BOT_THINKERS", text)]),
            Err(ConfigError::BadBotThinkers(text.to_owned()))
        );
    }

    #[rstest]
    #[case("1", "2", Some((1, 2)))]
    #[case(" 6 ", " 600 ", Some((6, 600)))]
    #[case("0", "15", None)]
    #[case("two", "15", None)]
    #[case("4", "1", None)]
    #[case("4", "601", None)]
    #[case("4", "soon", None)]
    fn the_game_threads_and_the_limit_of_a_move_are_read(
        #[case] threads: &str,
        #[case] limit: &str,
        #[case] expected: Option<(usize, u64)>,
    ) {
        let read = load(&[
            ("MTG_GAME_THREADS", threads),
            ("MTG_MOVE_LIMIT_SECS", limit),
        ]);
        let read = read.ok().map(|c| (c.work.threads, c.work.limit.as_secs()));
        assert_eq!(read, expected);
    }

    #[rstest]
    #[case("1", 1)]
    #[case(" 6 ", 6)]
    fn bot_thinkers_are_read(#[case] text: &str, #[case] expected: usize) {
        assert_eq!(
            load(&[("MTG_BOT_THINKERS", text)]).map(|c| c.bot_thinkers),
            Ok(expected)
        );
    }

    #[rstest]
    #[case("", 3_600)]
    #[case("60", 60)]
    #[case(" 7200 ", 7_200)]
    #[case("604800", 604_800)]
    fn idle_close_times(#[case] text: &str, #[case] seconds: u64) {
        let config = load(&[("MTG_IDLE_CLOSE_SECS", text)]).unwrap();
        assert_eq!(
            config.retention.abandoned_after,
            Duration::from_secs(seconds)
        );
    }

    #[rstest]
    #[case("0")]
    #[case("59")]
    #[case("604801")]
    #[case("-5")]
    #[case("1h")]
    #[case("1.5")]
    fn bad_idle_close_times(#[case] text: &str) {
        assert_eq!(
            load(&[("MTG_IDLE_CLOSE_SECS", text)]),
            Err(ConfigError::BadIdleCloseSecs(text.to_owned()))
        );
    }

    #[rstest]
    #[case("", Some(900))]
    #[case("60", Some(60))]
    #[case(" 1800 ", Some(1_800))]
    #[case("59", None)]
    #[case("604801", None)]
    #[case("15m", None)]
    fn bots_alone_times(#[case] text: &str, #[case] seconds: Option<u64>) {
        let loaded = load(&[("MTG_BOTS_ALONE_SECS", text)]);
        match seconds {
            Some(seconds) => assert_eq!(
                loaded.map(|c| c.retention.bots_alone_after),
                Ok(Duration::from_secs(seconds))
            ),
            None => assert_eq!(loaded, Err(ConfigError::BadBotsAloneSecs(text.to_owned()))),
        }
    }

    #[rstest]
    #[case("", Some(180))]
    #[case("60", Some(60))]
    #[case(" 300 ", Some(300))]
    #[case("59", None)]
    #[case("3m", None)]
    fn practice_alone_times(#[case] text: &str, #[case] seconds: Option<u64>) {
        let loaded = load(&[("MTG_PRACTICE_ALONE_SECS", text)]);
        match seconds {
            Some(seconds) => assert_eq!(
                loaded.map(|c| c.retention.practice_alone_after),
                Ok(Duration::from_secs(seconds))
            ),
            None => assert_eq!(
                loaded,
                Err(ConfigError::BadPracticeAloneSecs(text.to_owned()))
            ),
        }
    }

    #[rstest]
    #[case("", &[])]
    #[case(" , ,, ", &[])]
    #[case("https://magic.example", &["https://magic.example"])]
    #[case("HTTPS://Magic.Example/", &["https://magic.example"])]
    #[case("https://a.example, http://localhost:5173", &["https://a.example", "http://localhost:5173"])]
    #[case("http://[::1]:5173,http://[::1]:5173", &["http://[::1]:5173"])]
    fn origin_lists(#[case] text: &str, #[case] expected: &[&str]) {
        let config = load(&[("MTG_ALLOWED_ORIGINS", text)]).unwrap();
        assert_eq!(config.allowed_origins, expected);
    }

    #[rstest]
    #[case("*")]
    #[case("magic.example")]
    #[case("ftp://magic.example")]
    #[case("https://magic.example/play")]
    #[case("https://user@magic.example")]
    #[case("https://magic.example:port")]
    #[case("https://magic.example:123456")]
    #[case("https://")]
    #[case("null")]
    fn bad_origins(#[case] entry: &str) {
        let text = format!("https://fine.example,{entry}");
        assert_eq!(
            load(&[("MTG_ALLOWED_ORIGINS", &text)]),
            Err(ConfigError::BadOrigin(entry.to_owned()))
        );
    }

    #[test]
    fn variables_combine() {
        let config = load(&[
            ("MTG_BIND", "0.0.0.0:80"),
            ("MTG_MAX_GAMES", "5"),
            ("MTG_ALLOWED_ORIGINS", "https://x.example"),
            ("MTG_REGISTRATION", "closed"),
            ("MTG_COOKIE_SECURE", "1"),
            ("MTG_TRUSTED_PROXIES", "2"),
        ])
        .unwrap();
        assert_eq!(config.bind.port(), 80);
        assert_eq!(config.max_games, 5);
        assert_eq!(config.allowed_origins, ["https://x.example"]);
        assert_eq!(config.auth.registration, Registration::Closed);
        assert!(config.auth.cookie_secure);
        assert_eq!(config.auth.trusted_proxies, 2);
    }

    #[test]
    fn accounts_default_to_open_registration_a_plain_cookie_and_no_proxy() {
        let auth = load(&[]).unwrap().auth;
        assert_eq!(auth, AuthConfig::default());
        assert_eq!(auth.registration, Registration::Open);
        assert!(!auth.cookie_secure);
        assert_eq!(auth.trusted_proxies, 0);
        assert_eq!(auth.session_lifetime, Duration::from_hours(30 * 24));
        assert_eq!(auth.hash_cost, HashCost::default());
        assert!(auth.hash_jobs >= 1);
        // Blank values are unset.
        let blank = load(&[
            ("MTG_REGISTRATION", " "),
            ("MTG_COOKIE_SECURE", ""),
            ("MTG_TRUSTED_PROXIES", "  "),
        ])
        .unwrap();
        assert_eq!(blank.auth, auth);
    }

    #[rstest]
    #[case("open", Registration::Open)]
    #[case("OPEN", Registration::Open)]
    #[case(" Open ", Registration::Open)]
    #[case("closed", Registration::Closed)]
    #[case("CLOSED", Registration::Closed)]
    fn registration_modes(#[case] text: &str, #[case] expected: Registration) {
        let config = load(&[("MTG_REGISTRATION", text)]).unwrap();
        assert_eq!(config.auth.registration, expected);
    }

    #[rstest]
    #[case("yes")]
    #[case("invite")]
    #[case("1")]
    #[case("close")]
    fn bad_registration_modes(#[case] text: &str) {
        assert_eq!(
            load(&[("MTG_REGISTRATION", text)]),
            Err(ConfigError::BadRegistration(text.to_owned()))
        );
    }

    #[rstest]
    #[case::one(&[("MTG_ADMIN_USERNAME", "Chrisser")], &["Chrisser"])]
    #[case::trimmed(&[("MTG_ADMIN_USERNAME", "  Chrisser\n")], &["Chrisser"])]
    #[case::shortest(&[("MTG_ADMIN_USERNAME", "abc")], &["abc"])]
    #[case::signs(&[("MTG_ADMIN_USERNAMES", "a_b-9")], &["a_b-9"])]
    #[case::longest(&[("MTG_ADMIN_USERNAMES", "0123456789012345678901234567890a")], &["0123456789012345678901234567890a"])]
    #[case::two(&[("MTG_ADMIN_USERNAMES", "Chrisser,Ebbe")], &["Chrisser", "Ebbe"])]
    #[case::spaced(&[("MTG_ADMIN_USERNAMES", " Chrisser , Ebbe ,")], &["Chrisser", "Ebbe"])]
    #[case::blank_entries(&[("MTG_ADMIN_USERNAMES", ",,Ebbe,, ,")], &["Ebbe"])]
    #[case::same_name_twice(&[("MTG_ADMIN_USERNAMES", "Ebbe,EBBE,ebbe")], &["Ebbe"])]
    #[case::both_variables(&[("MTG_ADMIN_USERNAMES", "Ebbe"), ("MTG_ADMIN_USERNAME", "Chrisser")], &["Ebbe", "Chrisser"])]
    #[case::alias_repeats(&[("MTG_ADMIN_USERNAMES", "Chrisser,Ebbe"), ("MTG_ADMIN_USERNAME", "chrisser")], &["Chrisser", "Ebbe"])]
    #[case::unset(&[], &[])]
    #[case::blank(&[("MTG_ADMIN_USERNAME", " "), ("MTG_ADMIN_USERNAMES", "\t\n")], &[])]
    #[case::only_commas(&[("MTG_ADMIN_USERNAMES", " , ,")], &[])]
    fn admin_usernames_are_trimmed_split_and_kept_as_written(
        #[case] pairs: &[(&str, &str)],
        #[case] expected: &[&str],
    ) {
        assert_eq!(load(pairs).unwrap().auth.admins, expected);
    }

    #[rstest]
    #[case::too_short("MTG_ADMIN_USERNAME", "ab", "ab")]
    #[case::too_long(
        "MTG_ADMIN_USERNAME",
        "0123456789012345678901234567890ab",
        "0123456789012345678901234567890ab"
    )]
    #[case::inner_space("MTG_ADMIN_USERNAME", "chris ser", "chris ser")]
    #[case::at_sign("MTG_ADMIN_USERNAME", "chris@home", "chris@home")]
    #[case::dot("MTG_ADMIN_USERNAME", "chris.ser", "chris.ser")]
    #[case::unicode("MTG_ADMIN_USERNAME", "chrïsser", "chrïsser")]
    #[case::quoted("MTG_ADMIN_USERNAME", "\"Chrisser\"", "\"Chrisser\"")]
    #[case::comma_in_the_alias("MTG_ADMIN_USERNAME", "Chrisser,ab", "ab")]
    #[case::second_entry("MTG_ADMIN_USERNAMES", "Chrisser, chris ser", "chris ser")]
    #[case::semicolons("MTG_ADMIN_USERNAMES", "Chrisser;Ebbe", "Chrisser;Ebbe")]
    fn bad_admin_usernames(#[case] variable: &'static str, #[case] text: &str, #[case] bad: &str) {
        assert_eq!(
            load(&[(variable, text)]),
            Err(ConfigError::BadAdminUsername(variable, bad.to_owned()))
        );
    }

    #[test]
    fn the_admin_error_names_the_variable_and_the_rule() {
        let message = ConfigError::BadAdminUsername("MTG_ADMIN_USERNAMES", "x".into()).to_string();
        assert!(message.contains("MTG_ADMIN_USERNAMES"), "{message}");
        assert!(message.contains("3 to 32"), "{message}");
    }

    #[rstest]
    #[case("1", true)]
    #[case("true", true)]
    #[case("TRUE", true)]
    #[case(" 1 ", true)]
    #[case("0", false)]
    #[case("false", false)]
    fn cookie_secure_switch(#[case] text: &str, #[case] expected: bool) {
        let config = load(&[("MTG_COOKIE_SECURE", text)]).unwrap();
        assert_eq!(config.auth.cookie_secure, expected);
    }

    #[rstest]
    #[case("yes")]
    #[case("2")]
    #[case("on")]
    #[case("-1")]
    fn bad_cookie_secure_switch(#[case] text: &str) {
        assert_eq!(
            load(&[("MTG_COOKIE_SECURE", text)]),
            Err(ConfigError::BadCookieSecure(text.to_owned()))
        );
    }

    #[rstest]
    #[case("1", true)]
    #[case("true", true)]
    #[case("0", false)]
    #[case("false", false)]
    fn test_hooks_switch(#[case] text: &str, #[case] expected: bool) {
        assert_eq!(
            load(&[("MTG_TEST_HOOKS", text)]).unwrap().test_hooks,
            expected
        );
    }

    #[test]
    fn test_hooks_are_off_by_default_and_a_bad_switch_is_refused() {
        assert!(!load(&[]).unwrap().test_hooks);
        assert_eq!(
            load(&[("MTG_TEST_HOOKS", "yes")]),
            Err(ConfigError::BadTestHooks("yes".to_owned()))
        );
    }

    #[rstest]
    #[case("0", 0)]
    #[case("1", 1)]
    #[case(" 3 ", 3)]
    #[case("16", 16)]
    fn proxy_counts(#[case] text: &str, #[case] expected: usize) {
        let config = load(&[("MTG_TRUSTED_PROXIES", text)]).unwrap();
        assert_eq!(config.auth.trusted_proxies, expected);
    }

    #[rstest]
    #[case("17")]
    #[case("-1")]
    #[case("one")]
    #[case("1.5")]
    #[case("99999999999999999999999")]
    fn bad_proxy_counts(#[case] text: &str) {
        assert_eq!(
            load(&[("MTG_TRUSTED_PROXIES", text)]),
            Err(ConfigError::BadTrustedProxies(text.to_owned()))
        );
    }

    #[rstest]
    #[case(&[], 10)]
    #[case(&[("MTG_REGISTER_PER_IP", "  ")], 10)]
    #[case(&[("MTG_TEST_HOOKS", "1")], 10)]
    #[case(&[("MTG_REGISTER_PER_IP", "1")], 1)]
    #[case(&[("MTG_REGISTER_PER_IP", " 1000 ")], 1000)]
    #[case(&[("MTG_REGISTER_PER_IP", "100000")], 100_000)]
    fn registration_limits(#[case] pairs: &[(&str, &str)], #[case] expected: u32) {
        assert_eq!(load(pairs).unwrap().auth.limits.register_per_ip, expected);
    }

    #[rstest]
    #[case("0")]
    #[case("100001")]
    #[case("-1")]
    #[case("ten")]
    fn bad_registration_limits(#[case] text: &str) {
        assert_eq!(
            load(&[("MTG_REGISTER_PER_IP", text)]),
            Err(ConfigError::BadRegisterPerIp(text.to_owned()))
        );
    }

    #[rstest]
    #[case("0", Some(0))]
    #[case(" 42 ", Some(42))]
    #[case("18446744073709551615", Some(u64::MAX))]
    #[case("", None)]
    fn seeds(#[case] text: &str, #[case] expected: Option<u64>) {
        assert_eq!(load(&[("MTG_SEED", text)]).unwrap().fixed_seed, expected);
    }

    #[rstest]
    #[case("-1")]
    #[case("seven")]
    #[case("1.5")]
    #[case("18446744073709551616")]
    fn bad_seeds(#[case] text: &str) {
        assert_eq!(
            load(&[("MTG_SEED", text)]),
            Err(ConfigError::BadSeed(text.to_owned()))
        );
    }

    #[rstest]
    #[case("0")]
    #[case("-1")]
    #[case("two gigabytes")]
    #[case("1048577")]
    fn bad_picture_cache_sizes(#[case] text: &str) {
        assert_eq!(
            load(&[("MTG_IMAGE_CACHE_MIB", text)]),
            Err(ConfigError::BadImageCacheMib(text.to_owned()))
        );
    }

    #[test]
    fn the_picture_cache_follows_its_variables() {
        let config = load(&[
            ("MTG_IMAGE_CACHE", "/srv/pictures"),
            ("MTG_IMAGE_CACHE_MIB", "64"),
        ])
        .unwrap();
        assert_eq!(
            config.images.cache_dir,
            std::path::PathBuf::from("/srv/pictures")
        );
        assert_eq!(config.images.max_bytes, 64 * 1024 * 1024);
        assert_eq!(load(&[]).unwrap().images.max_bytes, 2048 * 1024 * 1024);
    }

    #[test]
    fn the_pace_defaults_skip_idle_seats_run_the_clocks_and_wait_a_dwell() {
        let pace = load(&[]).unwrap().game.pace;
        assert!(pace.auto_pass);
        assert_eq!(pace.response, Some(Duration::from_secs(10)));
        assert_eq!(pace.blocks, Some(Duration::from_secs(45)));
        assert_eq!(pace.think, Some(Duration::from_mins(1)));
        assert_eq!(pace.dwell, Dwell::DEFAULT);
    }

    #[test]
    fn the_defaults_give_relaxed_timers_roomy_lengths_beside_the_quick_ones() {
        use mtg_core::house::Timers;
        let pace = load(&[]).unwrap().game.pace;
        assert_eq!(pace.clocks(Timers::Quick), Clocks::QUICK);
        assert_eq!(pace.clocks(Timers::Relaxed), Clocks::RELAXED);
        assert_eq!(pace.clocks(Timers::Off), Clocks::NONE);
    }

    #[rstest]
    #[case::response("MTG_RESPONSE_SECS", "5", |c: Clocks| c.response, Some(5))]
    #[case::response_none("MTG_RESPONSE_SECS", "0", |c: Clocks| c.response, None)]
    #[case::blocks("MTG_BLOCK_SECS", "7", |c: Clocks| c.blocks, Some(7))]
    #[case::think("MTG_THINK_SECS", "9", |c: Clocks| c.think, Some(9))]
    #[case::active("MTG_ACTIVE_SECS", "11", |c: Clocks| c.active, Some(11))]
    #[case::extension("MTG_EXTENSION_SECS", "13", |c: Clocks| c.extension, Some(13))]
    fn an_override_sets_the_length_for_relaxed_and_quick_alike_and_off_stays_without(
        #[case] key: &str,
        #[case] text: &str,
        #[case] length: fn(Clocks) -> Option<Duration>,
        #[case] seconds: Option<u64>,
    ) {
        use mtg_core::house::Timers;
        let pace = load(&[(key, text)]).unwrap().game.pace;
        let expected = seconds.map(Duration::from_secs);
        assert_eq!(length(pace.clocks(Timers::Relaxed)), expected);
        assert_eq!(length(pace.clocks(Timers::Quick)), expected);
        assert_eq!(length(pace.clocks(Timers::Off)), None);
    }

    #[test]
    fn an_override_leaves_the_other_relaxed_lengths_alone() {
        use mtg_core::house::Timers;
        let pace = load(&[("MTG_RESPONSE_SECS", "5")]).unwrap().game.pace;
        let relaxed = pace.clocks(Timers::Relaxed);
        assert_eq!(relaxed.think, Clocks::RELAXED.think);
        assert_eq!(relaxed.extension, Clocks::RELAXED.extension);
        assert_eq!(relaxed.blocks, Clocks::RELAXED.blocks);
    }

    #[rstest]
    #[case("1", true)]
    #[case("0", false)]
    #[case(" 0 ", false)]
    #[case("off", false)]
    #[case("OFF", false)]
    #[case("false", false)]
    #[case("on", true)]
    #[case("True", true)]
    #[case("", true)]
    #[case("  ", true)]
    fn auto_pass_switch(#[case] text: &str, #[case] expected: bool) {
        let config = load(&[("MTG_AUTO_PASS", text)]).unwrap();
        assert_eq!(config.game.pace.auto_pass, expected);
    }

    #[rstest]
    #[case("2")]
    #[case("yes")]
    #[case("-1")]
    #[case("0.5")]
    #[case("disabled")]
    fn bad_auto_pass_switch(#[case] text: &str) {
        assert_eq!(
            load(&[("MTG_AUTO_PASS", text)]),
            Err(ConfigError::BadAutoPass(text.to_owned()))
        );
    }

    #[rstest]
    #[case("1", Some(1))]
    #[case("30", Some(30))]
    #[case(" 7 ", Some(7))]
    #[case("86400", Some(86_400))]
    #[case("0", None)]
    #[case("", Some(10))]
    fn response_clock(#[case] text: &str, #[case] seconds: Option<u64>) {
        let pace = load(&[("MTG_RESPONSE_SECS", text)]).unwrap().game.pace;
        assert_eq!(pace.response, seconds.map(Duration::from_secs));
        assert_eq!(
            pace.blocks,
            Some(Duration::from_secs(45)),
            "the other clock is untouched"
        );
    }

    #[rstest]
    #[case("120", Some(120))]
    #[case("0", None)]
    #[case("", Some(45))]
    fn block_clock(#[case] text: &str, #[case] seconds: Option<u64>) {
        let pace = load(&[("MTG_BLOCK_SECS", text)]).unwrap().game.pace;
        assert_eq!(pace.blocks, seconds.map(Duration::from_secs));
        assert_eq!(
            pace.response,
            Some(Duration::from_secs(10)),
            "the other clock is untouched"
        );
    }

    #[rstest]
    #[case("5", Some(5))]
    #[case("300", Some(300))]
    #[case("0", None)]
    #[case("", Some(60))]
    fn think_clock(#[case] text: &str, #[case] seconds: Option<u64>) {
        let pace = load(&[("MTG_THINK_SECS", text)]).unwrap().game.pace;
        assert_eq!(pace.think, seconds.map(Duration::from_secs));
        assert_eq!(
            (pace.response, pace.blocks),
            (Some(Duration::from_secs(10)), Some(Duration::from_secs(45))),
            "the other clocks are untouched"
        );
    }

    #[rstest]
    #[case("30", Some(30))]
    #[case("0", None)]
    #[case("", None)]
    fn active_clock(#[case] text: &str, #[case] seconds: Option<u64>) {
        let pace = load(&[("MTG_ACTIVE_SECS", text)]).unwrap().game.pace;
        assert_eq!(pace.active, seconds.map(Duration::from_secs));
        assert_eq!(pace.think, Some(Duration::from_mins(1)));
    }

    #[rstest]
    #[case("5", Some(5))]
    #[case("0", None)]
    #[case("", Some(20))]
    fn extension_length(#[case] text: &str, #[case] seconds: Option<u64>) {
        let pace = load(&[("MTG_EXTENSION_SECS", text)]).unwrap().game.pace;
        assert_eq!(pace.extension, seconds.map(Duration::from_secs));
    }

    #[rstest]
    #[case("5", 5)]
    #[case("0", 0)]
    #[case("", 3)]
    fn clock_grace(#[case] text: &str, #[case] seconds: u64) {
        let pace = load(&[("MTG_CLOCK_GRACE_SECS", text)]).unwrap().game.pace;
        assert_eq!(pace.grace, Duration::from_secs(seconds));
    }

    #[rstest]
    #[case("-1")]
    #[case("ten")]
    #[case("1.5")]
    #[case("86401")]
    fn bad_bank_settings(#[case] text: &str) {
        assert_eq!(
            load(&[("MTG_ACTIVE_SECS", text)]),
            Err(ConfigError::BadActiveSecs(text.to_owned()))
        );
        assert_eq!(
            load(&[("MTG_EXTENSION_SECS", text)]),
            Err(ConfigError::BadExtensionSecs(text.to_owned()))
        );
        assert_eq!(
            load(&[("MTG_CLOCK_GRACE_SECS", text)]),
            Err(ConfigError::BadClockGraceSecs(text.to_owned()))
        );
    }

    #[rstest]
    #[case("-1")]
    #[case("ten")]
    #[case("1.5")]
    #[case("86401")]
    #[case("99999999999999999999999")]
    fn bad_clocks(#[case] text: &str) {
        assert_eq!(
            load(&[("MTG_THINK_SECS", text)]),
            Err(ConfigError::BadThinkSecs(text.to_owned()))
        );
        assert_eq!(
            load(&[("MTG_RESPONSE_SECS", text)]),
            Err(ConfigError::BadResponseSecs(text.to_owned()))
        );
        assert_eq!(
            load(&[("MTG_BLOCK_SECS", text)]),
            Err(ConfigError::BadBlockSecs(text.to_owned()))
        );
    }

    #[rstest]
    #[case::unset("", Dwell::DEFAULT)]
    #[case::the_default("250-700", Dwell::DEFAULT)]
    #[case::a_range(" 100 - 400 ", Dwell::between(100, 400))]
    #[case::fixed("500", Dwell::fixed(500))]
    #[case::off("0", Dwell::OFF)]
    #[case::the_most("5000", Dwell::fixed(5_000))]
    fn dwell_setting(#[case] text: &str, #[case] expected: Dwell) {
        let pace = load(&[("MTG_DWELL_MS", text)]).unwrap().game.pace;
        assert_eq!(pace.dwell, expected);
        assert_eq!(
            (pace.response, pace.blocks),
            (Some(Duration::from_secs(10)), Some(Duration::from_secs(45))),
            "the clocks are untouched"
        );
    }

    #[rstest]
    #[case("5001")]
    #[case("300-5001")]
    #[case("900-300")]
    #[case("-1")]
    #[case("fast")]
    #[case("0.5")]
    #[case("300ms")]
    fn bad_dwell(#[case] text: &str) {
        assert_eq!(
            load(&[("MTG_DWELL_MS", text)]),
            Err(ConfigError::BadDwellMs(text.to_owned()))
        );
    }

    #[rstest]
    #[case::unset("", Some(TUTORIAL_BEAT))]
    #[case::off("0", Some(Duration::ZERO))]
    #[case::set(" 250 ", Some(Duration::from_millis(250)))]
    #[case::the_most("5000", Some(Duration::from_millis(5_000)))]
    #[case::too_long("5001", None)]
    #[case::a_range("100-400", None)]
    #[case::words("slow", None)]
    fn tutorial_beat_setting(#[case] text: &str, #[case] expected: Option<Duration>) {
        let loaded = load(&[("MTG_TUTORIAL_BEAT_MS", text)]);
        match expected {
            Some(beat) => assert_eq!(loaded.unwrap().tutorial_beat, beat),
            None => assert_eq!(loaded, Err(ConfigError::BadTutorialBeatMs(text.to_owned()))),
        }
    }

    #[rstest]
    #[case::unset("", Some(FeedbackReview::Friends))]
    #[case::friends("friends", Some(FeedbackReview::Friends))]
    #[case::public(" Public ", Some(FeedbackReview::Public))]
    #[case::unknown("everyone", None)]
    fn feedback_review_setting(#[case] text: &str, #[case] expected: Option<FeedbackReview>) {
        let loaded = load(&[("FEEDBACK_REVIEW", text)]);
        match expected {
            Some(review) => assert_eq!(loaded.unwrap().feedback_review, review),
            None => assert_eq!(loaded, Err(ConfigError::BadFeedbackReview(text.to_owned()))),
        }
    }

    #[rstest]
    #[case::unset("", "dev")]
    #[case::a_tag(" v0.2.209 ", "v0.2.209")]
    #[case::odd_characters("v1 (Ana's)", "v1Anas")]
    #[case::nothing_left("???", "dev")]
    #[case::too_long(
        "0123456789012345678901234567890123456789",
        "01234567890123456789012345678901"
    )]
    fn release_setting(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(load(&[("MTG_RELEASE", text)]).unwrap().release, expected);
    }

    #[rstest]
    #[case::a_key(" abc ", Some("abc"))]
    #[case::blank("  ", None)]
    fn the_gif_key_is_optional(#[case] text: &str, #[case] expected: Option<&str>) {
        assert_eq!(load(&[("KLIPY_KEY", text)]).unwrap().game.gif_key, expected);
        assert_eq!(load(&[]).unwrap().game.gif_key, None);
    }
}
