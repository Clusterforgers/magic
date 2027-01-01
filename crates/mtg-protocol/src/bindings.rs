//! TypeScript bindings for the wire types, generated with ts-rs (one `.ts` file per type plus `index.ts`).
//!
//! ts-rs over specta: the derive is a plain attribute on the existing serde types and honours their
//! serde attributes, so the engine needs no extra codegen crate or registry.

use std::fs;
use std::path::Path;

use thiserror::Error;
use ts_rs::{Config, ExportError, TS};

use crate::message::{ClientMessage, PROTOCOL_VERSION, ServerMessage};
use crate::rest::{
    AccountCardMarksList, AccountDeletion, AccountList, AccountOptions, AccountRow,
    AdminFeedbackList, AdminPlanList, AuthErrorCode, BulkApprovalBody, BulkApprovalResult,
    BulkReads, CardDetail, CardSearchPage, CheckRequest, ChooseDeck, ClientErrorReport,
    CreatedAccount, Credentials, DeckBlockedBody, DeckBody, DeckChoiceErrorCode, DeckErrorCode,
    DeckGroupChange, DeckGroupOrder, DeckGroups, DeckList, DeckView, FavouriteGifs,
    FavouritePrecons, FeedbackBody, FeedbackErrorCode, FillWithBot, FixMarkBody, FixMarkList,
    GameInfo, HostInvites, ImportRequest, ImportResult, JoinCodeRequest, JoinRequest, Joined,
    LinePrintingBody, LobbyErrorCode, LobbyList, LookCodeRequest, MyFeedbackList, MyGames,
    NewDeckGroup, NextGame, NextGameBody, NotNowBody, PassBody, PasswordChange, PasswordReset,
    PlanDoneBody, PlanFeedbackBody, PlannedFeedbackList, PlayOnOffer, PlayOnRequest,
    PreconErrorCode, PreconList, PreconView, PreferredPrintingBody, PreferredPrintings,
    PrintingList, ReadBody, ReadCard, ReadQueue, ReadShare, Replay, ReplayHead, SeatTeamBody,
    ShareAwayBody, StartedBody, TeamsBody, UserPrefs, UserView, VisibilityBody, WatchingSetting,
};
use crate::rest::{AdminGame, AdminGameList, AdminGameSeat, EndGameBody};
use crate::rest::{
    BestMoments, CircleStats, GameStats, PlayerStats, StatsBetween, StatsCircle, StatsSharing,
};
use crate::rest::{CardSupport, MissingCards};
use crate::rest::{CreateDelve, DelveAction, DelveContent, DelveLeaderboard, DelveList, DelveView};
use crate::rest::{
    CreateTournament, JoinTournament, SetMatchOutcome, TournamentCreated, TournamentErrorCode,
    TournamentInvite, TournamentList, TournamentView,
};

/// Where the committed bindings live, relative to the workspace root.
pub const GENERATED_DIR: &str = "web/src/protocol/generated";

/// Why bindings could not be generated.
#[derive(Debug, Error)]
pub enum BindingsError {
    /// ts-rs could not render a type.
    #[error("ts-rs export failed: {0}")]
    Export(#[from] ExportError),
    /// A file or directory could not be read or written.
    #[error("bindings io failed: {0}")]
    Io(#[from] std::io::Error),
}

/// Writes every binding into `dir`, first removing the `.ts` files already there.
///
/// Ids are exported as `number`: the JSON carries them as numbers and they never exceed 2^53.
pub fn export_to(dir: &Path) -> Result<(), BindingsError> {
    fs::create_dir_all(dir)?;
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "ts") {
            fs::remove_file(path)?;
        }
    }
    let config = Config::new().with_large_int("number").with_out_dir(dir);
    ClientMessage::export_all(&config)?;
    ServerMessage::export_all(&config)?;
    Credentials::export_all(&config)?;
    PasswordChange::export_all(&config)?;
    PasswordReset::export_all(&config)?;
    AccountDeletion::export_all(&config)?;
    UserView::export_all(&config)?;
    CreatedAccount::export_all(&config)?;
    AccountRow::export_all(&config)?;
    AccountList::export_all(&config)?;
    AccountOptions::export_all(&config)?;
    AuthErrorCode::export_all(&config)?;
    MyGames::export_all(&config)?;
    Replay::export_all(&config)?;
    ReplayHead::export_all(&config)?;
    CreateTournament::export_all(&config)?;
    TournamentCreated::export_all(&config)?;
    JoinTournament::export_all(&config)?;
    SetMatchOutcome::export_all(&config)?;
    TournamentList::export_all(&config)?;
    TournamentView::export_all(&config)?;
    TournamentInvite::export_all(&config)?;
    TournamentErrorCode::export_all(&config)?;
    CreateDelve::export_all(&config)?;
    DelveAction::export_all(&config)?;
    DelveView::export_all(&config)?;
    DelveList::export_all(&config)?;
    DelveLeaderboard::export_all(&config)?;
    DelveContent::export_all(&config)?;
    CardSearchPage::export_all(&config)?;
    CardDetail::export_all(&config)?;
    PrintingList::export_all(&config)?;
    PreferredPrintings::export_all(&config)?;
    PreferredPrintingBody::export_all(&config)?;
    LinePrintingBody::export_all(&config)?;
    DeckBody::export_all(&config)?;
    DeckView::export_all(&config)?;
    DeckList::export_all(&config)?;
    CheckRequest::export_all(&config)?;
    ClientErrorReport::export_all(&config)?;
    ImportRequest::export_all(&config)?;
    ImportResult::export_all(&config)?;
    DeckErrorCode::export_all(&config)?;
    FavouritePrecons::export_all(&config)?;
    FavouriteGifs::export_all(&config)?;
    DeckGroups::export_all(&config)?;
    NewDeckGroup::export_all(&config)?;
    DeckGroupChange::export_all(&config)?;
    DeckGroupOrder::export_all(&config)?;
    UserPrefs::export_all(&config)?;
    export_feedback(&config)?;
    WatchingSetting::export_all(&config)?;
    FixMarkBody::export_all(&config)?;
    FixMarkList::export_all(&config)?;
    CardSupport::export_all(&config)?;
    MissingCards::export_all(&config)?;
    LobbyList::export_all(&config)?;
    GameInfo::export_all(&config)?;
    export_joining(&config)?;
    NextGame::export_all(&config)?;
    NextGameBody::export_all(&config)?;
    PlayOnOffer::export_all(&config)?;
    PlayOnRequest::export_all(&config)?;
    HostInvites::export_all(&config)?;
    VisibilityBody::export_all(&config)?;
    TeamsBody::export_all(&config)?;
    SeatTeamBody::export_all(&config)?;
    LobbyErrorCode::export_all(&config)?;
    ChooseDeck::export_all(&config)?;
    DeckChoiceErrorCode::export_all(&config)?;
    DeckBlockedBody::export_all(&config)?;
    StartedBody::export_all(&config)?;
    PreconList::export_all(&config)?;
    PreconView::export_all(&config)?;
    PreconErrorCode::export_all(&config)?;
    ReadBody::export_all(&config)?;
    ReadCard::export_all(&config)?;
    ReadQueue::export_all(&config)?;
    ReadShare::export_all(&config)?;
    PassBody::export_all(&config)?;
    ShareAwayBody::export_all(&config)?;
    BulkReads::export_all(&config)?;
    BulkApprovalBody::export_all(&config)?;
    BulkApprovalResult::export_all(&config)?;
    AdminGameSeat::export_all(&config)?;
    AdminGame::export_all(&config)?;
    AdminGameList::export_all(&config)?;
    EndGameBody::export_all(&config)?;
    export_stats(&config)?;
    fs::write(dir.join("index.ts"), index(dir)?)?;
    Ok(())
}

/// Writes what a seat is asked for and given with: by game, by code and for a bot.
fn export_joining(config: &Config) -> Result<(), BindingsError> {
    JoinRequest::export_all(config)?;
    FillWithBot::export_all(config)?;
    JoinCodeRequest::export_all(config)?;
    LookCodeRequest::export_all(config)?;
    Joined::export_all(config)?;
    Ok(())
}

/// Writes the answers of the statistics.
fn export_stats(config: &Config) -> Result<(), BindingsError> {
    StatsCircle::export_all(config)?;
    CircleStats::export_all(config)?;
    BestMoments::export_all(config)?;
    PlayerStats::export_all(config)?;
    StatsBetween::export_all(config)?;
    GameStats::export_all(config)?;
    StatsSharing::export_all(config)?;
    Ok(())
}

/// Writes the bodies of players' feedback and of the admin's list of card marks.
fn export_feedback(config: &Config) -> Result<(), BindingsError> {
    FeedbackBody::export_all(config)?;
    MyFeedbackList::export_all(config)?;
    PlannedFeedbackList::export_all(config)?;
    AdminFeedbackList::export_all(config)?;
    AdminPlanList::export_all(config)?;
    PlanFeedbackBody::export_all(config)?;
    NotNowBody::export_all(config)?;
    PlanDoneBody::export_all(config)?;
    AccountCardMarksList::export_all(config)?;
    FeedbackErrorCode::export_all(config)?;
    Ok(())
}

/// The barrel file: the protocol version and a re-export of every generated type.
fn index(dir: &Path) -> Result<String, BindingsError> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let is_ts = path.extension().is_some_and(|ext| ext == "ts");
        let stem = path.file_stem().and_then(|s| s.to_str());
        if let Some(stem) = stem.filter(|stem| is_ts && *stem != "index") {
            names.push(stem.to_owned());
        }
    }
    names.sort();
    let mut lines = vec![
        "// Generated by mtg-protocol (MTG_UPDATE_BINDINGS=1 cargo test -p mtg-protocol bindings::). Do not edit.".to_owned(),
        format!("export const PROTOCOL_VERSION = {PROTOCOL_VERSION};"),
    ];
    lines.extend(
        names
            .iter()
            .map(|name| format!("export type {{ {name} }} from \"./{name}\";")),
    );
    Ok(lines.join("\n") + "\n")
}
