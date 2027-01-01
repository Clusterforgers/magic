//! Which watchers an event can set off at all: over a table of a thousand tokens that trigger, an event of another kind
//! asks none of them, and one about a single object asks the tokens that watch only themselves no more than that one.
//! The patterns not read here hear everything; debug builds ask the passed-over watchers too and hold them to silence.

use mtg_cards::ability::Ability;
use mtg_cards::refs::{Pred, Selector};
use mtg_cards::trigger::TriggerPattern;
use mtg_core::ids::ObjectId;

use super::detect::{Happened, Watched};

/// The most watchers that are asked about every event.
pub(super) const FEW: usize = 32;

/// The kinds of event told apart; every other event is of the last kind, which only patterns not read here hear.
const KINDS: usize = 7;

/// The kind of an event, and the object it is about for a pattern that may name its own source there.
const fn kind_of(happened: &Happened) -> (usize, Option<ObjectId>) {
    match happened {
        Happened::Step { .. } => (0, None),
        Happened::Moved { object, .. }
        | Happened::Arrived { object, .. }
        | Happened::Clj2LeftGame { object }
        | Happened::Created { object, .. }
        | Happened::Clread25EnteredAttacking { object } => (1, Some(*object)),
        Happened::Attacked { attacker, .. } => (2, Some(*attacker)),
        Happened::Cast { .. } => (3, None),
        Happened::LifeGained { .. } => (4, None),
        Happened::Damaged { .. } => (5, None),
        _ => (6, None),
    }
}

/// What a pattern hears: one kind of event, by the source itself alone or by others too, or all kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hears {
    Kind(usize),
    Own(usize),
    All,
}

fn hears(pattern: &TriggerPattern) -> Hears {
    let own = |what: &Selector, kind: usize| {
        if matches!(what.0.as_slice(), [Pred::This]) {
            Hears::Own(kind)
        } else {
            Hears::Kind(kind)
        }
    };
    match pattern {
        TriggerPattern::StepBegins { .. } => Hears::Kind(0),
        TriggerPattern::ZoneChange { what, .. } => own(what, 1),
        TriggerPattern::Attacks { what } => own(what, 2),
        TriggerPattern::SpellCast { .. } => Hears::Kind(3),
        TriggerPattern::LifeGained { .. } => Hears::Kind(4),
        _ => Hears::All,
    }
}

/// The watchers of a list by what they hear, each by its place in the list.
#[derive(Debug, Default)]
pub(super) struct Heard {
    /// Those who hear any event of each kind, in the order of the list.
    any: [Vec<u32>; KINDS],
    /// Those who hear an event of each kind only when it is about themselves, by their id.
    own: [Vec<(ObjectId, u32)>; KINDS],
}

impl Heard {
    /// What the watchers of `list` hear.
    pub(super) fn of(list: &[(ObjectId, Watched)]) -> Heard {
        let mut heard = Heard::default();
        for (at, (id, abilities)) in list.iter().enumerate() {
            let Ok(at) = u32::try_from(at) else {
                continue;
            };
            let (mut any, mut own) = ([false; KINDS], [false; KINDS]);
            for (_, rules) in abilities.iter() {
                let Ability::Triggered { when, .. } = &**rules else {
                    continue;
                };
                match hears(when) {
                    Hears::Kind(kind) => any[kind] = true,
                    Hears::Own(kind) => own[kind] = true,
                    Hears::All => any = [true; KINDS],
                }
            }
            for kind in 0..KINDS {
                if any[kind] {
                    heard.any[kind].push(at);
                } else if own[kind] {
                    heard.own[kind].push((*id, at));
                }
            }
        }
        for own in &mut heard.own {
            own.sort_unstable();
        }
        heard
    }

    /// The places of the watchers `happened` can set off, in the order of the list.
    pub(super) fn by(&self, happened: &Happened) -> impl Iterator<Item = usize> + '_ {
        let (kind, about) = kind_of(happened);
        let any = &self.any[kind];
        let own = about.and_then(|id| {
            let own = &self.own[kind];
            let at = own.binary_search_by_key(&id, |(id, _)| *id).ok()?;
            Some(own[at].1)
        });
        let split = own.map_or(0, |own| any.partition_point(|at| *at < own));
        (any[..split].iter().copied())
            .chain(own)
            .chain(any[split..].iter().copied())
            .filter_map(|at| usize::try_from(at).ok())
    }
}
