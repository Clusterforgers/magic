//! Client/server wire protocol.
//!
//! [`ClientMessage`] and [`ServerMessage`] are the two message families. The server never sends
//! raw engine state: [`StateView::for_player`] and [`project_events`] strip everything the viewer
//! may not know. Each [`EventBatch`] carries the table and an object diff, so a client holds a
//! [`StateView`] and advances it with [`StateView::apply`] instead of folding engine events.
//! The account endpoints of the server have their bodies in [`rest`]. TypeScript bindings for all
//! of it come from [`bindings`].

mod alike;
mod apply;
mod boss_view;
mod consequence;
mod diff;
mod forecast_cache;
mod modifiers;
mod wording_memo;

pub mod asking;
pub mod bindings;
pub mod chat;
pub mod error;
pub mod events;
pub mod film;
pub mod message;
mod naming;
pub mod pictures;
pub mod project;
mod question;
pub mod rest;
pub mod seen;
pub mod view;
mod viewer;
pub mod wording;

pub use asking::{AskingCause, AskingView, LaterView, PileView, RunEntryView, RunView};
pub use error::ProtocolError;
pub use events::{
    EventBatch, EventView, HiddenEvent, KeptViews, LogHost, LogName, LogWindow, SNAPSHOT_LOG,
    SNAPSHOT_NAMES, StepProjector, project_events, project_log, project_move, project_window,
};
pub use forecast_cache::forecasts_worked_out;
pub use message::{
    AutoChoices, AutoSkip, AutoYield, ClientMessage, DecidingView, DecisionId, DecisionName,
    ErrorCode, FullControlMode, LobbySeat, MAX_AUTO_SKIPS, MAX_ORDER_TRIGGERS, PROTOCOL_VERSION,
    RevealedDeck, SeatDeck, ServerMessage, StackStops, Stop, StopSide, TakeBackOutcome, TriggerKey,
    WatchSide, WatcherView, WorkStage, YieldUntil, manual_play,
};
pub use modifiers::delayed_words;
pub use pictures::{
    ListCard, ListGroup, PictureCard, SeatList, TokenPicture, deck_lists, deck_pictures,
};
pub use project::{object_views_built, spectator_viewer, zone_is_visible, zone_is_visible_in};
pub use rest::{
    AccountDeletion, AccountList, AccountOptions, AccountRow, AuthErrorCode, CardDetail, CardHit,
    CardSearchPage, CreatedAccount, Credentials, DeckBody, DeckErrorCode, DeckList, DeckView,
    MomentKind, MyGame, MyGameSeat, MyGameStatus, MyGames, PasswordChange, PasswordReset, Replay,
    ReplayHead, ReplayLife, ReplayMoment, ReplaySource, ReplayTurn, UserView,
};
pub use seen::{CardsSeen, SeenCard};
pub use view::{
    ActivatedView, AttackerView, CombatView, CommanderDamageView, CommanderView, CompanionView,
    CopyView, DungeonView, GivesView, Granter, LastingView, ManaFromView, ManaNowView,
    ManaPartView, ManaSourceView, ManaWayView, MergedCardView, ModifierView, ObjectView,
    PermanentView, PlayableView, PlayerEffectSourceView, PlayerView, PriorityView, StateView,
    TableView, TokenOfferView, TriggerView, TurnView, ZoneView,
};
pub use viewer::Viewer;
pub use wording_memo::{with_fresh_wordings, word_card, wordings_worded};
