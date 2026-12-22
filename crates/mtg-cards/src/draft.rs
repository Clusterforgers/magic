//! Drafts of the read tier: whole rules the checker could not prove, which run automatically once a player has read
//! them and found them correct (`docs/cards-dsl.md`, Read tier).

use serde::{Deserialize, Serialize};

use crate::card::Card;
use crate::proposal::partial::PartialProof;
use crate::proposal::{ClauseReport, differing};
use crate::support::{
    Caps, PrintedCard, Support, SupportRecord, drifted_support, partial_support, read_hash,
    read_support, support,
};

/// What the verdicts on one `read_hash` come to: `wrong` when a counting verdict is `wrong`, else `approved` when one
/// is `correct`, else `pending`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ReadState {
    /// No player has judged this draft yet.
    Pending,
    /// A player read it and found it correct, and none found it wrong.
    Approved,
    /// A player read it and found it wrong.
    Wrong,
}

/// A stored draft as the server hands it to a library: the rules of one card, the hash its verdicts are on and what
/// they come to.
#[derive(Debug, Clone, PartialEq)]
pub struct DraftRules {
    /// The oracle id the draft is stored under.
    pub oracle_id: String,
    /// The `read_hash` the verdicts were given on.
    pub read_hash: String,
    /// The rules as the JSON of a `Card`.
    pub rules: serde_json::Value,
    /// What the verdicts on `read_hash` come to.
    pub read: ReadState,
    /// A trusted translation of a Forge script (source `forge`, Oracle text matched): its record is `Forge`, not `Read`.
    pub forge: bool,
    /// For a draft with lines left by hand: the proof that every one of them is safe to leave (Partial translations).
    pub proof: Option<PartialProof>,
    /// The draft reads back as other text in some clause: it runs on a player's read alone, never on trust.
    pub differs: bool,
}

/// A card's current draft in a library: parsed and checked rules with their read state.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    /// The rules.
    pub card: Card,
    /// The `read_hash` the verdicts were given on.
    pub read_hash: String,
    /// What the verdicts on `read_hash` come to.
    pub read: ReadState,
    /// A trusted translation of a Forge script: its record is `Forge`, not `Read`.
    pub forge: bool,
    /// The proof behind a draft with lines left by hand; `None` for a whole draft.
    pub proof: Option<PartialProof>,
    /// The draft is marked as reading back as other text: a player's read covers those clauses.
    pub differs: bool,
}

impl Draft {
    /// The read state that counts for `printed`: the stored one while its hash is the one this draft and the imported
    /// text give today, `pending` once either changed, since a verdict on another hash counts for nothing.
    pub fn state_for(&self, printed: &PrintedCard) -> ReadState {
        if self.read_hash == read_hash(printed, &self.card) {
            self.read
        } else {
            ReadState::Pending
        }
    }

    /// The record the draft gives the card in a game: what [`Draft::runs`] gives once the draft is approved for
    /// `printed`; `Unverified` for a whole draft still `pending` that the engine runs; `None` for a `wrong` draft, a
    /// pending partial one, or one the engine cannot run.
    pub fn record(&self, printed: &PrintedCard, caps: &Caps) -> Option<SupportRecord> {
        self.record_by(printed, caps, || self.differs(printed))
    }

    /// [`Draft::record`] with [`Draft::differs`] from `differs`, asked at most once.
    pub fn record_by(
        &self,
        printed: &PrintedCard,
        caps: &Caps,
        differs: impl FnOnce() -> Vec<ClauseReport>,
    ) -> Option<SupportRecord> {
        match self.state_for(printed) {
            ReadState::Approved => self.runs_by(printed, caps, differs),
            ReadState::Pending if self.proof.is_none() => {
                self.runs_as(printed, caps, Support::Unverified, differs)
            }
            ReadState::Pending | ReadState::Wrong => None,
        }
    }

    /// The record the draft gives the card once read, whatever its read state now: `Partial` for a proved partial
    /// draft, else `Read` or `Forge`. `None` also when a clause reads back as other text than the card, unless the
    /// draft is whole and marked as such: then it is `Read`, never `Forge`.
    pub fn runs(&self, printed: &PrintedCard, caps: &Caps) -> Option<SupportRecord> {
        self.runs_by(printed, caps, || self.differs(printed))
    }

    /// [`Draft::runs`] with [`Draft::differs`] from `differs`, asked at most once.
    pub fn runs_by(
        &self,
        printed: &PrintedCard,
        caps: &Caps,
        differs: impl FnOnce() -> Vec<ClauseReport>,
    ) -> Option<SupportRecord> {
        let tier = if self.forge && !self.differs {
            Support::Forge
        } else {
            Support::Read
        };
        self.runs_as(printed, caps, tier, differs)
    }

    /// [`Draft::runs`] with `tier` as the state of a whole draft.
    fn runs_as(
        &self,
        printed: &PrintedCard,
        caps: &Caps,
        tier: Support,
        differs: impl FnOnce() -> Vec<ClauseReport>,
    ) -> Option<SupportRecord> {
        let record = if self.proof.is_some() {
            partial_support(&self.card, printed, caps)
        } else {
            read_support(&self.card, printed, caps, tier)
        }?;
        let marked = self.differs && self.proof.is_none();
        (marked || differs().is_empty()).then_some(record)
    }

    /// The `Unverified` record of a whole draft written for another text of the card, which plays on until it is written
    /// for the new one, as a rules file does. No verdict on the old text counts as a read of this one, but a draft found
    /// `wrong` stays by hand. `None` also for a current or a partial draft, one whose faces changed, or one the engine
    /// cannot run.
    pub fn drifted(&self, printed: &PrintedCard, caps: &Caps) -> Option<SupportRecord> {
        let plays = self.proof.is_none()
            && self.read != ReadState::Wrong
            && support(Some(&self.card), printed, caps).support == Support::Stale;
        plays
            .then(|| drifted_support(&self.card, printed, caps))
            .flatten()
    }

    /// The clauses of `printed` the draft reads back as other text: any one keeps it from playing automatically.
    pub fn differs(&self, printed: &PrintedCard) -> Vec<ClauseReport> {
        differing(&self.card, printed)
    }
}
