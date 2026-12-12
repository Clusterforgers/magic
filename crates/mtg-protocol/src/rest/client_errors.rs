//! The body of `POST /api/client-errors`: one crash of the web client, logged by the server and
//! never stored. It carries no tokens, query strings or account data.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Longest error message the server logs, in characters; longer ones are cut.
pub const MAX_CLIENT_ERROR_MESSAGE_CHARS: usize = 500;
/// Longest component stack the server logs, in characters; longer ones are cut.
pub const MAX_CLIENT_ERROR_STACK_CHARS: usize = 4000;
/// Longest path, build tag or mode the server logs, in characters; longer ones are cut.
pub const MAX_CLIENT_ERROR_FIELD_CHARS: usize = 120;

/// One error the web client met while rendering.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ClientErrorReport {
    /// The error's message.
    pub message: String,
    /// React's component stack, when there is one.
    #[serde(default)]
    pub component_stack: Option<String>,
    /// The route the page was on, as its pattern (`/game/$gameId`), never with a query.
    pub path: String,
    /// The build tag of the client.
    #[serde(default)]
    pub build: Option<String>,
    /// What was on screen: a game mode and layout hint such as `duel` or `delve boss`.
    #[serde(default)]
    pub mode: Option<String>,
    /// Whether an error boundary caught it (`true`) or it reached the root (`false`).
    #[serde(default)]
    pub caught: bool,
}
