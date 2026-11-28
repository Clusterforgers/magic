//! Party votes: a risky relic one hero asks to take, and a party event whose chosen option every hero gets.

use std::collections::BTreeMap;

use mtg_core::house::Timers;
use serde::{Deserialize, Serialize};

use super::{
    Hero, Offer, PARTY_VOTES_FROM, Pick, Run, RunEvent, list_of, refused, relic_name, worth,
};
use crate::CampaignError;
use crate::content::{Content, EventSpec, Needs};
use crate::relics::usable;

/// What a party vote decides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Subject {
    /// Whether `hero` takes the risky relic `relic` of their first offer.
    Relic {
        /// The hero who asks.
        hero: u8,
        /// The relic's id.
        relic: String,
    },
    /// Which option of the party event `event` every hero takes.
    Event {
        /// The event's id.
        event: String,
    },
}

/// The choice of a relic vote that takes the relic.
pub const TAKE: u8 = 0;
/// The choice of a relic vote that refuses the relic.
pub const REFUSE: u8 = 1;

/// A party vote that is open: its choices and each hero's vote so far.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Ballot {
    /// Its number in the run, from 1, so a clock knows the vote it was set for.
    pub number: u32,
    /// What it decides.
    pub subject: Subject,
    /// The choices, by label: Take and Refuse for a relic, the event's options.
    pub choices: Vec<String>,
    /// Why each choice is shut to the party (a hero lacks what it needs); `None` for an open one.
    pub shut: Vec<Option<String>>,
    /// The choice a tie keeps when it is among the tied: refusing the relic, the event's free option.
    pub safe: u8,
    /// Each hero's vote: a choice, or `None` for an abstention.
    pub votes: BTreeMap<u8, Option<u8>>,
}

/// How a closed vote fell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tally {
    /// The winning choice.
    pub choice: u8,
    /// The votes for each choice.
    pub counts: Vec<usize>,
    /// The heroes who abstained.
    pub abstained: usize,
    /// Whether the winner was tied with another choice.
    pub tie: bool,
}

impl Ballot {
    /// The result: the most votes win; a tie (no votes at all included) goes to the safe choice when it is tied, else
    /// to the torch bearer's vote when that is tied, else to the first tied choice.
    pub fn tally(&self, torch: u8) -> Tally {
        let mut counts = vec![0usize; self.choices.len()];
        let mut abstained = 0;
        for vote in self.votes.values() {
            match vote.and_then(|c| counts.get_mut(usize::from(c))) {
                Some(n) => *n += 1,
                None => abstained += 1,
            }
        }
        let best = counts.iter().copied().max().unwrap_or(0);
        let tied: Vec<u8> = counts
            .iter()
            .enumerate()
            .filter(|(_, n)| **n == best)
            .filter_map(|(at, _)| u8::try_from(at).ok())
            .collect();
        let torch_vote = self.votes.get(&torch).copied().flatten();
        let choice = if let [only] = tied.as_slice() {
            *only
        } else if tied.contains(&self.safe) {
            self.safe
        } else {
            torch_vote
                .filter(|c| tied.contains(c))
                .or_else(|| tied.first().copied())
                .unwrap_or(self.safe)
        };
        Tally {
            choice,
            counts,
            abstained,
            tie: tied.len() > 1,
        }
    }

    /// How long the party has to vote under the run's timers, in seconds; `None` when it waits for every vote.
    pub fn seconds(timers: Timers) -> Option<u32> {
        match timers {
            Timers::Relaxed => Some(120),
            Timers::Quick => Some(45),
            Timers::Off => None,
        }
    }
}

impl Tally {
    /// The counts in words for the chronicle: "2 for, 1 against, 1 abstaining" for a relic, "2, 1 and 0 votes" else.
    pub fn words(&self, relic: bool) -> String {
        let counts = if relic {
            format!(
                "{} for, {} against",
                self.counts.first().copied().unwrap_or(0),
                self.counts.get(1).copied().unwrap_or(0)
            )
        } else {
            let parts: Vec<String> = self.counts.iter().map(ToString::to_string).collect();
            match parts.split_last() {
                Some((last, rest)) if !rest.is_empty() => {
                    format!("{} and {last} votes", rest.join(", "))
                }
                _ => format!("{} votes", parts.join("")),
            }
        };
        let abstained = if self.abstained > 0 {
            format!(", {} abstaining", self.abstained)
        } else {
            String::new()
        };
        let tie = if self.tie { ", on a tie" } else { "" };
        format!("{counts}{abstained}{tie}")
    }
}

/// Whether `relic` is a risky relic, whose effect helps the boss too.
fn risky(content: &Content, relic: &str) -> bool {
    content.cards.get(relic).is_some_and(|c| c.role == "Risky")
}

impl Run {
    /// Routes a hero's answer to a party vote, from [`PARTY_VOTES_FROM`] on: taking a risky relic asks the party (the
    /// asker votes to take it), an answer to a party event is the hero's vote. Answers whether it went to a vote.
    pub(super) fn party_pick(
        &mut self,
        content: &Content,
        hero: u8,
        pick: &Pick,
    ) -> Result<bool, CampaignError> {
        if self.content < PARTY_VOTES_FROM {
            return Ok(false);
        }
        let h = self
            .heroes
            .get(usize::from(hero))
            .ok_or_else(|| refused(format!("no hero {hero}")))?;
        let voting_event = |event: &str| matches!(&self.ballot, Some(Ballot { subject: Subject::Event { event: e }, .. }) if e == event);
        if matches!(&self.ballot, Some(Ballot { subject: Subject::Relic { hero: asker, .. }, .. }) if *asker == hero)
        {
            return Err(refused("the party is voting on your relic"));
        }
        match (h.offers.first(), pick) {
            (Some(Offer::Event { event }), Pick::Take(i)) if voting_event(event) => {
                let i = *i;
                self.cast(hero, Some(i))?;
                self.close_when_voted(content)?;
                Ok(true)
            }
            (Some(Offer::Event { event }), _) if voting_event(event) => {
                Err(refused("the party votes on this event"))
            }
            (Some(Offer::Relics { relics }), Pick::Take(i)) => {
                let Some(relic) = relics.get(usize::from(*i)).cloned() else {
                    return Ok(false);
                };
                if !risky(content, &relic) {
                    return Ok(false);
                }
                if self.ballot.is_some() {
                    return Err(refused("the party is voting on something else first"));
                }
                let name = h.name.clone();
                self.ballots = self.ballots.saturating_add(1);
                self.ballot = Some(Ballot {
                    number: self.ballots,
                    subject: Subject::Relic {
                        hero,
                        relic: relic.clone(),
                    },
                    choices: vec!["Take it".to_owned(), "Refuse it".to_owned()],
                    shut: vec![None, None],
                    safe: REFUSE,
                    votes: BTreeMap::new(),
                });
                self.log.push(format!(
                    "{name} asks the party to take the risky relic {}.",
                    relic_name(content, &relic)
                ));
                self.cast(hero, Some(TAKE))?;
                self.close_when_voted(content)?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Opens the party's vote on `spec`, from [`PARTY_VOTES_FROM`] on for a party event: an option is shut when a hero
    /// lacks what it needs, and a tie keeps the first free option.
    pub(super) fn open_event_ballot(&mut self, content: &Content, spec: &EventSpec) {
        if self.content < PARTY_VOTES_FROM || !spec.party {
            return;
        }
        let shut = spec
            .options
            .iter()
            .map(|option| {
                self.heroes.iter().find_map(|h| {
                    h.lacks(content, &option.needs())
                        .map(|why| format!("{} {why}", h.name))
                })
            })
            .collect();
        let safe = spec
            .options
            .iter()
            .position(|o| o.needs() == Needs::default())
            .and_then(|at| u8::try_from(at).ok())
            .unwrap_or(0);
        self.ballots = self.ballots.saturating_add(1);
        self.ballot = Some(Ballot {
            number: self.ballots,
            subject: Subject::Event {
                event: spec.id.clone(),
            },
            choices: spec.options.iter().map(|o| o.label.clone()).collect(),
            shut,
            safe,
            votes: BTreeMap::new(),
        });
        self.log
            .push("The party votes: every hero gets the option it chooses.".to_owned());
    }

    /// Records `hero`'s vote (`None` abstains), refusing a choice that is not there or is shut; a later vote replaces an
    /// earlier one.
    pub(super) fn cast(&mut self, hero: u8, choice: Option<u8>) -> Result<(), CampaignError> {
        let name = self
            .heroes
            .get(usize::from(hero))
            .map(|h| h.name.clone())
            .ok_or_else(|| refused(format!("no hero {hero}")))?;
        let ballot = self
            .ballot
            .as_mut()
            .ok_or_else(|| refused("no party vote now"))?;
        let said = match choice {
            None => format!("{name} abstains."),
            Some(c) => {
                let label = ballot
                    .choices
                    .get(usize::from(c))
                    .ok_or_else(|| refused("no such choice"))?;
                if let Some(why) = ballot.shut.get(usize::from(c)).cloned().flatten() {
                    return Err(refused(format!("“{label}”: {why}")));
                }
                match (&ballot.subject, c) {
                    (Subject::Relic { .. }, TAKE) => format!("{name} votes to take it."),
                    (Subject::Relic { .. }, _) => format!("{name} votes to refuse it."),
                    (Subject::Event { .. }, _) => format!("{name} votes for “{label}”."),
                }
            }
        };
        ballot.votes.insert(hero, choice);
        self.log.push(said);
        Ok(())
    }

    /// The party's clock ran out: every hero who has not voted abstains and the vote closes.
    pub(super) fn ballot_timed_out(&mut self, content: &Content) -> Result<(), CampaignError> {
        let ballot = self
            .ballot
            .as_mut()
            .ok_or_else(|| refused("no party vote now"))?;
        let mut silent = Vec::new();
        for (at, h) in self.heroes.iter().enumerate() {
            let at = u8::try_from(at).unwrap_or(u8::MAX);
            if let std::collections::btree_map::Entry::Vacant(slot) = ballot.votes.entry(at) {
                slot.insert(None);
                silent.push(h.name.clone());
            }
        }
        if !silent.is_empty() {
            let verb = if silent.len() == 1 {
                "abstains"
            } else {
                "abstain"
            };
            self.log
                .push(format!("Time ran out: {} {verb}.", list_of(&silent)));
        }
        self.close_ballot(content)
    }

    /// Closes the vote once every hero voted.
    pub(super) fn close_when_voted(&mut self, content: &Content) -> Result<(), CampaignError> {
        if self
            .ballot
            .as_ref()
            .is_some_and(|b| b.votes.len() >= self.heroes.len())
        {
            self.close_ballot(content)?;
        }
        Ok(())
    }

    /// Carries out the vote: the asker takes the relic or it leaves their offer; every hero takes the chosen option.
    fn close_ballot(&mut self, content: &Content) -> Result<(), CampaignError> {
        let Some(ballot) = self.ballot.take() else {
            return Ok(());
        };
        let tally = ballot.tally(self.torch());
        match &ballot.subject {
            Subject::Relic { hero, relic } => {
                let name = relic_name(content, relic).to_owned();
                let words = tally.words(true);
                let holder = self.hero_mut(*hero)?;
                let who = holder.name.clone();
                let Some(Offer::Relics { relics }) = holder.offers.first() else {
                    return Err(refused("the relic is no longer offered"));
                };
                let at = relics
                    .iter()
                    .position(|r| r == relic)
                    .and_then(|at| u8::try_from(at).ok());
                match at {
                    Some(at) if tally.choice == TAKE => {
                        self.log.push(format!(
                            "The party lets {who} take the risky relic {name} ({words})."
                        ));
                        self.pick(content, *hero, Pick::Take(at))?;
                    }
                    _ => {
                        if let Some(Offer::Relics { relics }) =
                            self.hero_mut(*hero)?.offers.first_mut()
                        {
                            relics.retain(|r| r != relic);
                        }
                        self.log.push(format!(
                            "The party refuses the risky relic {name} for {who} ({words})."
                        ));
                    }
                }
            }
            Subject::Event { event } => {
                let label = ballot
                    .choices
                    .get(usize::from(tally.choice))
                    .cloned()
                    .unwrap_or_default();
                self.log.push(format!(
                    "The party chooses “{label}” ({}).",
                    tally.words(false)
                ));
                for hero in 0..self.heroes.len() {
                    let answers = matches!(
                        self.heroes.get(hero).and_then(|h| h.offers.first()),
                        Some(Offer::Event { event: e }) if e == event
                    );
                    if answers {
                        let hero = u8::try_from(hero).unwrap_or(u8::MAX);
                        self.pick(content, hero, Pick::Take(tally.choice))?;
                    }
                }
            }
        }
        self.after_picks(content)
    }

    /// The votes of the bot allies who have not voted in the open party vote; none with no vote open.
    pub(super) fn bot_votes(&self, content: &Content, bots: &[(u8, &Hero)]) -> Vec<RunEvent> {
        let Some(ballot) = &self.ballot else {
            return Vec::new();
        };
        bots.iter()
            .filter(|(hero, _)| !ballot.votes.contains_key(hero))
            .map(|(hero, h)| RunEvent::Balloted {
                hero: *hero,
                choice: Some(self.bot_ballot(content, h, ballot)),
            })
            .collect()
    }

    /// Whether a bot ally holds its answer for a party vote: a risky relic while another asks the party (`asking`,
    /// which a risky first relic sets), or a party event while a vote is open.
    pub(super) fn bot_waits(&self, content: &Content, h: &Hero, asking: &mut bool) -> bool {
        if self.content < PARTY_VOTES_FROM {
            return false;
        }
        match (h.offers.first(), &self.ballot) {
            (Some(Offer::Relics { relics }), _) => {
                let first_risky = relics.first().is_some_and(|id| risky(content, id));
                let wait = first_risky && *asking;
                *asking |= first_risky;
                wait
            }
            (Some(Offer::Event { .. }), Some(_)) => true,
            _ => false,
        }
    }

    /// A bot ally's vote: a risky relic only when its own deck can use it too, since an effect that helps only the
    /// asker and the boss costs the party; at a party event the open option worth most to it, the first of equals.
    pub(super) fn bot_ballot(&self, content: &Content, h: &Hero, ballot: &Ballot) -> u8 {
        match &ballot.subject {
            Subject::Relic { relic, .. } => {
                let fits = match (
                    content.cards.get(relic),
                    h.deck.as_ref().and_then(|d| d.makeup.as_ref()),
                ) {
                    (Some(card), Some(makeup)) => usable(card, makeup),
                    _ => true,
                };
                if fits { TAKE } else { REFUSE }
            }
            Subject::Event { event } => {
                let Some(spec) = self.theme(content).ok().and_then(|t| t.event(event)) else {
                    return ballot.safe;
                };
                let mut best: Option<(usize, i32)> = None;
                for (at, option) in spec.options.iter().enumerate() {
                    if ballot.shut.get(at).is_some_and(Option::is_some) {
                        continue;
                    }
                    if let Some(points) = worth(content, h, option)
                        && best.is_none_or(|(_, b)| points > b)
                    {
                        best = Some((at, points));
                    }
                }
                best.and_then(|(at, _)| u8::try_from(at).ok())
                    .unwrap_or(ballot.safe)
            }
        }
    }
}
