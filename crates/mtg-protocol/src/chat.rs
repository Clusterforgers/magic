//! Talk at the table (`docs/chat.md`): who speaks, the lines they said and why one was not taken.

use mtg_core::ids::PlayerId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Longest chat line, in characters.
pub const MAX_CHAT_CHARS: usize = 500;

/// How many lines a game keeps for whoever joins.
pub const KEPT_CHAT_LINES: usize = 100;

/// One person at the table: a seat, or a watcher by a number that stays theirs for as long as the game runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum ChatWho {
    /// Who holds this seat.
    Seat(PlayerId),
    /// An account that watches, however many pages it has open.
    Watcher(u32),
    /// Somebody who held a seat of the lobby and gave it up.
    Gone,
}

/// A person with what the table calls them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChatPerson {
    /// Which seat or watcher.
    pub who: ChatWho,
    /// The seat's name, or the watcher's account name.
    pub name: String,
    /// Whether the person watches and is shown some player's hand. Left out while false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub sees_hands: bool,
}

/// Longest name, address and title of a GIF, in characters.
pub const MAX_GIF_TEXT: usize = 300;
/// The longest side of a GIF, in pixels.
pub const MAX_GIF_SIDE: u32 = 4096;

/// A moving picture of KLIPY's (`docs/chat.md`, GIFs): where the reader's own browser loads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChatGif {
    /// Its name at the service.
    pub id: String,
    /// The address of the picture, on one of the service's media hosts.
    pub url: String,
    /// The width of the picture, in pixels.
    pub width: u32,
    /// The height of the picture, in pixels.
    pub height: u32,
    /// What it shows, in words; may be empty.
    pub title: String,
}

/// How many different emoji one line takes.
pub const MAX_LINE_EMOJI: usize = 12;

/// One emoji on a line of the chat, with everybody who put it there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChatReaction {
    /// The emoji.
    pub emoji: String,
    /// Who reacted with it, the first one first; never empty.
    pub by: Vec<ChatPerson>,
}

/// One line of the table's chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChatLine {
    /// The line's number: later lines have higher ones, across a restart of the server too.
    pub line: u64,
    /// The seat that said it; the spectator viewer (the number of seats) for a watcher.
    pub from: PlayerId,
    /// Who said it, by the name they had then.
    pub by: ChatPerson,
    /// The text, never HTML; empty for a GIF.
    pub text: String,
    /// The GIF the line is, if it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gif: Option<ChatGif>,
    /// Whom the line calls with `@name`; left out when nobody.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ChatPerson>>", optional)]
    pub calls: Vec<ChatPerson>,
    /// The reactions to it, in the order their emoji first came; left out when there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ChatReaction>>", optional)]
    pub reactions: Vec<ChatReaction>,
}

/// Why something said was not taken; only the sender is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum ChatRefusal {
    /// The line is longer than [`MAX_CHAT_CHARS`].
    TooLong,
    /// Too many lines in a short time; the next is taken after `wait_ms`.
    TooManyLines {
        /// Milliseconds until the next line is taken.
        wait_ms: u32,
    },
    /// Too many reactions in a short time, from one person or from everybody who watches; the next is taken after
    /// `wait_ms`.
    TooManyReactions {
        /// Milliseconds until the next reaction is taken.
        wait_ms: u32,
    },
    /// The line has [`MAX_LINE_EMOJI`] different emoji already; one of those can still be joined.
    LineIsFull,
    /// The GIF is not one of the service's, or this server has none.
    NoSuchGif,
}
