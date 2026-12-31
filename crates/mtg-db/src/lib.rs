//! Postgres schema and repositories for card data: oracle cards, printings, rulings, precon decks, import runs, the compiled rules of cards, the decks accounts store, the art they prefer and the cards they mark as important to fix, the read-tier drafts with the verdicts players give them, the card feed of daily refreshes and coverage snapshots, the sums of how long choices take, and what rules read back as.

pub mod begin;
pub mod card_feed;
pub mod card_rules;
pub mod cards;
pub mod choice_times;
pub mod codec;
pub mod colors;
pub mod database;
pub mod deck_groups;
pub mod decks;
pub mod drafts;
pub mod error;
pub mod favourite_gifs;
pub mod favourites;
pub mod fix_marks;
pub mod import;
pub mod model;
pub mod precons;
pub mod preferred;
pub mod prefs;
pub mod ranks;
pub mod read_backs;
pub mod reads;
mod rows;
pub mod runs;

pub use begin::{begin, begin_on};
pub use card_feed::{
    CardFeedRepo, MAX_LISTED, MissingCard, NewPrecon, NewSnapshot, RankBucket, RefreshId,
    RefreshReport, RefreshRun, RefreshStatus, Snapshot, StateCounts, Stored,
};
pub use card_rules::{CardRulesRepo, NewRules, RuleCounts, RuleStamp, RulesVersion, StoredRules};
pub use cards::{
    CardPage, CardRepo, CardSearch, ColorFilter, ColorMatch, IndexVersion, NameSuggestion, Page,
    PrintingPictures, SortKey, TokenPictures,
};
pub use choice_times::{
    ChoiceKey, ChoiceSum, ChoiceTimesRepo, Device, FlowKey, FlowOutcome, FlowSum,
};
pub use database::{Database, RowCounts};
pub use deck_groups::{CreateGroupError, DeckGroupRepo, Filing, GroupChange, StoredGroup};
pub use decks::{
    CardDemand, CreateDeckError, DeckDraft, DeckId, DeckLine, DeckRepo, DeckZone, PrintingChoice,
    StoredDeck,
};
pub use drafts::{
    DraftKey, DraftRepo, DraftsVersion, NewDraft, SOURCE_FORGE, SOURCE_SWEEP, StoredDraft,
};
pub use error::DbError;
pub use favourite_gifs::{FavouriteGifRepo, MAX_FAVOURITE_GIFS, StoredGif};
pub use favourites::{FavouritePreconRepo, MAX_CODE_CHARS, is_code};
pub use fix_marks::{
    AccountMarks, FixMark, FixMarkRepo, MAX_NOTE_CHARS, MarkLimits, Marked, RankedMark,
};
pub use import::{
    CheckReport, ImportError, Importer, PrintingImportReport, check_cards, check_precons,
    check_printings, check_rulings,
};
pub use model::{Card, CardDetail, ImplStatus, Printing, PrintingImages, Ruling, StoredFace};
pub use precons::{
    DeckBoard, PreconDeckDetail, PreconDeckId, PreconDeckSummary, PreconEntry, PreconRepo,
    PreconVersion,
};
pub use preferred::PreferredPrintingRepo;
pub use prefs::{PrefsRepo, StoredPrefs, default_stops};
pub use ranks::{RankRepo, by_rank};
pub use read_backs::{OTHER_VERSIONS_KEPT, ReadBackRepo, StoredReadBack};
pub use reads::{
    AccountRead, DraftRead, Pass, ReadRepo, ReadState, ReaderDone, StoredRead, Verdict,
};
pub use runs::{ImportRun, ImportRuns, ImportSource, RunId, RunStatus, STALE_AFTER};
