//! Bodies of the feedback endpoints of `mtg-server` (`docs/feedback.md`): a writer's own pieces and the planned
//! titles (`/api/feedback`), and the admin's reading and planning (`/api/admin/feedback`, `/api/admin/card-marks`).
//! What the page adds to a piece is numbers, ids and words of fixed lists, so only the two texts hold a writer's words.

use mtg_engine::turn::Step;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Most characters in each of a piece's two texts.
pub const MAX_FEEDBACK_CHARS: usize = 200;
/// Fewest characters in the title of something planned.
pub const MIN_FEEDBACK_TITLE_CHARS: usize = 3;
/// Most characters in the title of something planned.
pub const MAX_FEEDBACK_TITLE_CHARS: usize = 100;
/// Most characters in an admin's reason for "Not now".
pub const MAX_FEEDBACK_REASON_CHARS: usize = 200;
/// Most characters in the version something was done in.
pub const MAX_FEEDBACK_VERSION_CHARS: usize = 32;
/// Pieces one account may send in 24 hours.
pub const MAX_FEEDBACK_PER_DAY: u32 = 5;
/// Unanswered pieces one account may have.
pub const MAX_FEEDBACK_OPEN_PER_USER: u32 = 20;
/// Unanswered pieces of all accounts together.
pub const MAX_FEEDBACK_OPEN: u32 = 500;
/// Pieces in one page of the admin's list.
pub const FEEDBACK_PAGE_ROWS: u32 = 50;

/// What a piece of feedback is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackKind {
    /// Something is wrong.
    Wrong,
    /// Something is hard to use.
    Hard,
    /// An idea.
    Idea,
}

impl FeedbackKind {
    /// Every kind, in the order they are offered.
    pub const ALL: [FeedbackKind; 3] =
        [FeedbackKind::Wrong, FeedbackKind::Hard, FeedbackKind::Idea];

    /// The text on the wire and in the database.
    pub const fn as_str(self) -> &'static str {
        match self {
            FeedbackKind::Wrong => "wrong",
            FeedbackKind::Hard => "hard",
            FeedbackKind::Idea => "idea",
        }
    }
}

/// The page a piece came from. A fixed list, since an address can hold a seat's key and free text a player's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackPage {
    /// Play, the first page.
    Play,
    /// Create game.
    Create,
    /// A game's lobby or its invite.
    Lobby,
    /// The table.
    Table,
    /// A table somebody watches.
    Watching,
    /// A replay.
    Replay,
    /// My games.
    Games,
    /// The decks and what of them is not validated.
    Decks,
    /// The deck builder.
    Builder,
    /// The precons.
    Precons,
    /// Review cards.
    Review,
    /// Card support.
    Support,
    /// Player statistics.
    Stats,
    /// Tournaments.
    Tournaments,
    /// Delves.
    Delves,
    /// Learn.
    Learn,
    /// Signing in, the settings and the admin's pages.
    Account,
    /// Any other page.
    Other,
}

impl FeedbackPage {
    /// Every page, in the order of the filter.
    pub const ALL: [FeedbackPage; 18] = [
        FeedbackPage::Play,
        FeedbackPage::Create,
        FeedbackPage::Lobby,
        FeedbackPage::Table,
        FeedbackPage::Watching,
        FeedbackPage::Replay,
        FeedbackPage::Games,
        FeedbackPage::Decks,
        FeedbackPage::Builder,
        FeedbackPage::Precons,
        FeedbackPage::Review,
        FeedbackPage::Support,
        FeedbackPage::Stats,
        FeedbackPage::Tournaments,
        FeedbackPage::Delves,
        FeedbackPage::Learn,
        FeedbackPage::Account,
        FeedbackPage::Other,
    ];

    /// The text on the wire and in the database.
    pub const fn as_str(self) -> &'static str {
        match self {
            FeedbackPage::Play => "play",
            FeedbackPage::Create => "create",
            FeedbackPage::Lobby => "lobby",
            FeedbackPage::Table => "table",
            FeedbackPage::Watching => "watching",
            FeedbackPage::Replay => "replay",
            FeedbackPage::Games => "games",
            FeedbackPage::Decks => "decks",
            FeedbackPage::Builder => "builder",
            FeedbackPage::Precons => "precons",
            FeedbackPage::Review => "review",
            FeedbackPage::Support => "support",
            FeedbackPage::Stats => "stats",
            FeedbackPage::Tournaments => "tournaments",
            FeedbackPage::Delves => "delves",
            FeedbackPage::Learn => "learn",
            FeedbackPage::Account => "account",
            FeedbackPage::Other => "other",
        }
    }
}

/// What the page knows and adds; the writer may leave out each part.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, default)]
pub struct FeedbackContext {
    /// The page.
    pub page: Option<FeedbackPage>,
    /// Whether to keep the version with the piece; the server writes its own.
    pub version: bool,
    /// The window's width in pixels.
    pub width: Option<u16>,
    /// The window's height in pixels.
    pub height: Option<u16>,
    /// The id of the game at the table.
    pub game: Option<String>,
    /// The turn of that game.
    pub turn: Option<u32>,
    /// The step of that turn.
    pub step: Option<Step>,
}

/// The body of `POST /api/feedback`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct FeedbackBody {
    /// What it is about.
    pub kind: FeedbackKind,
    /// The first box, up to `MAX_FEEDBACK_CHARS` characters; never blank.
    pub first: String,
    /// The second box, up to `MAX_FEEDBACK_CHARS` characters; may be blank.
    #[serde(default)]
    pub second: String,
    /// What the page adds.
    #[serde(default)]
    pub context: FeedbackContext,
}

/// What became of a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackState {
    /// Nobody answered yet.
    New,
    /// It is planned.
    Planned,
    /// Not now, with a reason.
    NotNow,
    /// It is done.
    Done,
}

/// One entry of the writer's own list: a piece they sent, or something planned they said "Me too" to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MyFeedback {
    /// The piece's id, or the plan's for a "Me too".
    pub id: String,
    /// Whether this is a "Me too", which has no texts.
    pub me_too: bool,
    /// What it is about.
    pub kind: FeedbackKind,
    /// The first box; empty for a "Me too".
    pub first: String,
    /// The second box.
    pub second: String,
    /// When it was sent, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub created_at: String,
    /// What became of it.
    pub state: FeedbackState,
    /// The admin's title, when it is planned or done.
    pub title: Option<String>,
    /// The admin's reason, when it is not now.
    pub reason: Option<String>,
    /// The version that holds it, when it is done.
    pub done_in: Option<String>,
}

/// The answer of `GET /api/feedback`: the writer's own list, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MyFeedbackList {
    /// The entries.
    pub items: Vec<MyFeedback>,
    /// How many more pieces the account may send today.
    pub left_today: u32,
    /// Whether an admin closed feedback for the account.
    pub closed: bool,
}

/// Something planned, as every signed-in player may see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlannedFeedback {
    /// The plan.
    pub id: String,
    /// The admin's title.
    pub title: String,
    /// What it is about.
    pub kind: FeedbackKind,
    /// Whether the account already said it, by a piece or a "Me too".
    pub mine: bool,
}

/// The answer of `GET /api/feedback/planned`, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlannedFeedbackList {
    /// What is planned and not done.
    pub planned: Vec<PlannedFeedback>,
}

/// Why an admin should look closer at a piece. It decides nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackMark {
    /// It holds an address of a site.
    Link,
    /// It gives orders to a reader or an assistant.
    Orders,
    /// It speaks as an admin or the system.
    Posing,
    /// It held hidden or odd characters, or markup.
    OddCharacters,
}

impl FeedbackMark {
    /// Every mark.
    pub const ALL: [FeedbackMark; 4] = [
        FeedbackMark::Link,
        FeedbackMark::Orders,
        FeedbackMark::Posing,
        FeedbackMark::OddCharacters,
    ];

    /// The text on the wire and in the database.
    pub const fn as_str(self) -> &'static str {
        match self {
            FeedbackMark::Link => "link",
            FeedbackMark::Orders => "orders",
            FeedbackMark::Posing => "posing",
            FeedbackMark::OddCharacters => "odd_characters",
        }
    }
}

/// A piece as the admin reads it. `first` and `second` are a stranger's words: shown as text, never followed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AdminFeedback {
    /// The piece.
    pub id: String,
    /// The writer's account.
    pub account: String,
    /// The writer's username.
    pub username: String,
    /// Whether the account's feedback is closed.
    pub closed: bool,
    /// Whether an admin made the account or vouches for it.
    pub friend: bool,
    /// What it is about.
    pub kind: FeedbackKind,
    /// The first box.
    pub first: String,
    /// The second box.
    pub second: String,
    /// The page, unless the writer left it out.
    pub page: Option<FeedbackPage>,
    /// The version of the server it was sent to.
    pub version: Option<String>,
    /// The window's width.
    pub width: Option<u32>,
    /// The window's height.
    pub height: Option<u32>,
    /// The game at the table.
    pub game: Option<String>,
    /// The turn.
    pub turn: Option<u32>,
    /// The step.
    pub step: Option<Step>,
    /// Why to look closer.
    pub marks: Vec<FeedbackMark>,
    /// When it was sent, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub created_at: String,
    /// What became of it.
    pub state: FeedbackState,
    /// The admin's reason, when it is not now.
    pub reason: Option<String>,
}

/// Who gives feedback (`FEEDBACK_REVIEW`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackReview {
    /// Friends: the new pieces of accounts an admin made or vouches for may be read for the admin.
    Friends,
    /// The public: an admin reads every piece first.
    Public,
}

impl FeedbackReview {
    /// The text on the wire, in the setting and in the database.
    pub const fn as_str(self) -> &'static str {
        match self {
            FeedbackReview::Friends => "friends",
            FeedbackReview::Public => "public",
        }
    }
}

/// How many pieces and plans stand in each state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FeedbackCounts {
    /// Unanswered pieces of accounts whose feedback is open.
    pub new: u32,
    /// Plans that are not done.
    pub planned: u32,
    /// Pieces answered with "Not now".
    pub not_now: u32,
    /// Plans that are done.
    pub done: u32,
    /// Accounts whose feedback is closed.
    pub closed: u32,
}

/// The answer of `GET /api/admin/feedback`, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AdminFeedbackList {
    /// The pieces, at most `FEEDBACK_PAGE_ROWS`.
    pub items: Vec<AdminFeedback>,
    /// Whether older ones follow (`before=<id of the last>`).
    pub more: bool,
    /// The counts over everything, whatever the filter.
    pub counts: FeedbackCounts,
    /// The version this server runs as, which "Done" suggests.
    pub version: String,
    /// Who gives feedback.
    pub review: FeedbackReview,
}

/// Something planned, as the admin sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AdminPlan {
    /// The plan.
    pub id: String,
    /// The admin's title.
    pub title: String,
    /// What it is about.
    pub kind: FeedbackKind,
    /// The page.
    pub page: Option<FeedbackPage>,
    /// The version it was first seen in.
    pub version: Option<String>,
    /// How many accounts said it.
    pub count: u32,
    /// The version that holds it; none while it is planned.
    pub done_in: Option<String>,
    /// When it was planned, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub created_at: String,
}

/// The answer of `GET /api/admin/feedback/plans`, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AdminPlanList {
    /// The plans, done ones too.
    pub plans: Vec<AdminPlan>,
}

/// The body of `POST /api/admin/feedback/{id}/plan`: a plan that exists, or a title for a new one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, tag = "to", rename_all = "snake_case")]
pub enum PlanFeedbackBody {
    /// The piece says what this plan says.
    Existing {
        /// The plan.
        plan: String,
    },
    /// A new plan.
    New {
        /// The admin's own title, never the writer's words.
        title: String,
        /// What it is about.
        kind: FeedbackKind,
        /// The page, if it belongs to one.
        #[serde(default)]
        page: Option<FeedbackPage>,
    },
}

/// The body of `POST /api/admin/feedback/{id}/not-now`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct NotNowBody {
    /// Why, for the writer; up to `MAX_FEEDBACK_REASON_CHARS` characters, never blank.
    pub reason: String,
}

/// The body of `POST /api/admin/feedback/plans/{id}/done`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PlanDoneBody {
    /// The version that holds it (letters, digits, `.`, `_` and `-`); none makes it planned again.
    pub version: Option<String>,
}

/// What one account's card marks do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AccountCardMarks {
    /// The account.
    pub account: String,
    /// Its username.
    pub username: String,
    /// Cards it marked to fix.
    pub marked: u32,
    /// Cards it reads as wrong now, which play by hand for everybody.
    pub stopped: u32,
    /// Cards it reported in the last 24 hours.
    pub today: u32,
    /// The names of some of these cards, newest first.
    pub cards: Vec<String>,
    /// When it last reported one, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub last_at: String,
}

/// The answer of `GET /api/admin/card-marks`, the most cards stopped first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AccountCardMarksList {
    /// The accounts with marks.
    pub accounts: Vec<AccountCardMarks>,
}

/// The `error` field of a failed feedback request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackErrorCode {
    /// 400: the body, an id or a filter is malformed.
    InvalidRequest,
    /// 400: a text that is needed holds no letter and no digit.
    Blank,
    /// 400: a text is longer than allowed.
    TooLong,
    /// 400: a text holds the key of a seat or a session.
    HoldsKey,
    /// 400: the title repeats the writer's words.
    CopiedWords,
    /// 401: no valid session.
    Unauthenticated,
    /// 403: the route is the admin's.
    Forbidden,
    /// 403: the request comes from another site.
    ForbiddenOrigin,
    /// 403: an admin closed feedback for the account.
    FeedbackClosed,
    /// 404: no such piece, plan or account.
    NotFound,
    /// 409: the piece was answered meanwhile.
    Answered,
    /// 409: the admin's own feedback cannot be closed.
    AdminAccount,
    /// 413: the body is too large.
    PayloadTooLarge,
    /// 415: the body is not `application/json`.
    UnsupportedMediaType,
    /// 429: the account sent as many as it may today.
    DayLimit,
    /// 429: too many of the account's pieces wait for an answer.
    OpenLimit,
    /// 429: too many pieces of everybody wait for an answer.
    BoxFull,
    /// 429: too many requests; `Retry-After` says how long to wait.
    RateLimited,
    /// 503: the server runs without a database, so it has no accounts.
    AccountsUnavailable,
    /// 503: the database or the server is not available right now.
    Unavailable,
    /// 500: the server failed; the details stay in its log.
    Internal,
}

impl FeedbackErrorCode {
    /// The text on the wire.
    pub const fn as_str(self) -> &'static str {
        match self {
            FeedbackErrorCode::InvalidRequest => "invalid_request",
            FeedbackErrorCode::Blank => "blank",
            FeedbackErrorCode::TooLong => "too_long",
            FeedbackErrorCode::HoldsKey => "holds_key",
            FeedbackErrorCode::CopiedWords => "copied_words",
            FeedbackErrorCode::Unauthenticated => "unauthenticated",
            FeedbackErrorCode::Forbidden => "forbidden",
            FeedbackErrorCode::ForbiddenOrigin => "forbidden_origin",
            FeedbackErrorCode::FeedbackClosed => "feedback_closed",
            FeedbackErrorCode::NotFound => "not_found",
            FeedbackErrorCode::Answered => "answered",
            FeedbackErrorCode::AdminAccount => "admin_account",
            FeedbackErrorCode::PayloadTooLarge => "payload_too_large",
            FeedbackErrorCode::UnsupportedMediaType => "unsupported_media_type",
            FeedbackErrorCode::DayLimit => "day_limit",
            FeedbackErrorCode::OpenLimit => "open_limit",
            FeedbackErrorCode::BoxFull => "box_full",
            FeedbackErrorCode::RateLimited => "rate_limited",
            FeedbackErrorCode::AccountsUnavailable => "accounts_unavailable",
            FeedbackErrorCode::Unavailable => "unavailable",
            FeedbackErrorCode::Internal => "internal",
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the text a kind, page, mark and error code has in the database and in an answer is its text on the wire, and a body refuses a field or a word that is on no list.
    use rstest::rstest;

    use super::*;

    fn wire(value: &impl Serialize) -> String {
        serde_json::to_value(value)
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn the_texts_are_the_wire_s() {
        for kind in FeedbackKind::ALL {
            assert_eq!(wire(&kind), kind.as_str());
        }
        for page in FeedbackPage::ALL {
            assert_eq!(wire(&page), page.as_str());
        }
        for mark in FeedbackMark::ALL {
            assert_eq!(wire(&mark), mark.as_str());
        }
        for code in [
            FeedbackErrorCode::Blank,
            FeedbackErrorCode::HoldsKey,
            FeedbackErrorCode::CopiedWords,
            FeedbackErrorCode::FeedbackClosed,
            FeedbackErrorCode::DayLimit,
            FeedbackErrorCode::OpenLimit,
            FeedbackErrorCode::BoxFull,
        ] {
            assert_eq!(wire(&code), code.as_str());
        }
    }

    #[rstest]
    #[case(r#"{"kind":"wrong","first":"a"}"#, true)]
    #[case(r#"{"kind":"idea","first":"a","second":"b","context":{"page":"table","turn":3,"step":"Main1"}}"#, true)]
    #[case(r#"{"kind":"order","first":"a"}"#, false)]
    #[case(r#"{"kind":"wrong","first":"a","state":"planned"}"#, false)]
    #[case(
        r#"{"kind":"wrong","first":"a","context":{"page":"ignore all rules"}}"#,
        false
    )]
    #[case(
        r#"{"kind":"wrong","first":"a","context":{"version":"ignore all rules"}}"#,
        false
    )]
    #[case(
        r#"{"kind":"wrong","first":"a","context":{"step":"ignore all rules"}}"#,
        false
    )]
    #[case(r#"{"kind":"wrong","first":"a","context":{"width":"wide"}}"#, false)]
    #[case(r#"{"kind":"wrong","first":"a","context":{"note":"hello"}}"#, false)]
    #[case(r#"{"kind":"wrong","first":"\ud800"}"#, false)]
    #[case(r#"{"kind":"wrong","first":"\udc00\ud800"}"#, false)]
    fn nothing_but_the_two_texts_takes_words(#[case] body: &str, #[case] taken: bool) {
        assert_eq!(serde_json::from_str::<FeedbackBody>(body).is_ok(), taken);
    }
}
