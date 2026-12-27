//! The tally of what an ability does to the object or player it is aimed at: whom each reference names, and how much
//! each effect helps or harms them.

use mtg_cards::ability::Ability;
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::trigger::TriggerPattern;
use mtg_cards::value::Amount;

/// Whom a reference names, as far as the aim cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Whose {
    /// The target, the player who controls it, or what that player has.
    Theirs,
    /// What fights the target: the creatures attacking the player or blocking the creature.
    Against,
    /// The player who aims, and what they have.
    Yours,
    /// Anyone else, or nobody that can be told.
    Other,
}

impl Whose {
    /// This one, or `other` when nobody can be told.
    fn or(self, other: Whose) -> Whose {
        if self == Whose::Other { other } else { self }
    }
}

/// What the ability is aimed by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    /// The target of this index.
    Target(u8),
    /// What the Aura is attached to.
    Attached,
}

/// Where the reader stands: whose ability it reads and what triggered it.
#[derive(Debug, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)]
pub(super) struct Place {
    /// What "you" is.
    pub(super) you: Whose,
    /// What "this" is.
    pub(super) this: Whose,
    /// The object the trigger is about.
    pub(super) cause: Whose,
    /// The object that did it: the source of the damage, the blocker.
    pub(super) dealer: Whose,
    /// The player the trigger is about.
    pub(super) by: Whose,
    /// The one who aims chooses when it happens.
    pub(super) chosen: bool,
    /// The trigger is about something the target does.
    pub(super) acts: bool,
    /// The target has died or left as the effect runs, so putting it back helps it.
    pub(super) gone: bool,
    /// Whether the marked target index still means the target (an inner ability with targets of its own hides it).
    pub(super) marked: bool,
    /// The player whose target it is, or the one who aims at a creature of theirs, chooses whether it happens, so its
    /// harm to the target counts for nothing.
    pub(super) willing: bool,
    /// The share of its worth an effect counts with here.
    pub(super) share: f64,
}

/// Reads abilities and keeps the tally.
#[derive(Debug)]
pub(super) struct Reader<'a> {
    /// What aims.
    pub(super) mark: Mark,
    /// Where the reader stands.
    pub(super) place: Place,
    /// Whether the target is a creature by its specification.
    pub(super) creature: bool,
    /// Whether what is aimed at is a player.
    pub(super) player: bool,
    /// What helps the target's side.
    pub(super) good: f64,
    /// What harms the target's side.
    pub(super) bad: f64,
    /// What the player who aims gains (and loses, below 0) whatever the target.
    pub(super) yours: f64,
    /// The names bound so far, whom they name, and whether they name cards outside the battlefield.
    pub(super) bound: Vec<(&'a str, Whose, bool)>,
}

/// The worth of an amount nobody can read before the game: X, a count.
const UNKNOWN: f64 = 2.0;

/// How much `amount` is, by its sign and roughly its size.
pub(in crate::brain) fn size(amount: &Amount) -> f64 {
    match amount {
        Amount::Fixed(n) => f64::from(*n),
        Amount::Times { by, of } => f64::from(by.signum()) * size(of).abs().max(1.0),
        Amount::Sum(parts) => parts.iter().map(size).sum(),
        Amount::AtMost { of, .. } => size(of),
        _ => UNKNOWN,
    }
}

impl<'a> Reader<'a> {
    /// A reader for what `mark` aims at.
    pub(super) const fn new(mark: Mark, creature: bool) -> Reader<'a> {
        Reader {
            mark,
            place: Place {
                you: Whose::Yours,
                this: Whose::Other,
                cause: Whose::Other,
                dealer: Whose::Other,
                by: Whose::Other,
                chosen: false,
                acts: false,
                gone: false,
                marked: true,
                willing: false,
                share: 1.0,
            },
            creature,
            player: false,
            good: 0.0,
            bad: 0.0,
            yours: 0.0,
            bound: Vec::new(),
        }
    }

    /// Counts `worth` for `whose` side: above 0 it helps them.
    pub(super) fn count(&mut self, whose: Whose, worth: f64) {
        let worth = worth * self.place.share;
        let worth = match whose {
            Whose::Theirs => worth,
            Whose::Against => -worth,
            Whose::Yours => {
                self.yours += worth;
                return;
            }
            Whose::Other => return,
        };
        if worth < 0.0 && self.place.willing {
            return;
        }
        if worth > 0.0 {
            self.good += worth;
        } else {
            self.bad -= worth;
        }
    }

    /// Runs `read` with the place changed by `change`, then stands where it stood.
    pub(super) fn within(
        &mut self,
        change: impl FnOnce(&mut Place),
        read: impl FnOnce(&mut Reader<'a>),
    ) {
        let held = self.place;
        change(&mut self.place);
        read(self);
        self.place = held;
    }

    /// Whom `named` names.
    pub(super) fn whose(&self, named: &Ref) -> Whose {
        match named {
            Ref::You => self.place.you,
            Ref::This => self.place.this,
            Ref::Target(at) if self.place.marked && self.mark == Mark::Target(*at) => Whose::Theirs,
            Ref::Attached | Ref::AttachedPlayer if self.mark == Mark::Attached => Whose::Theirs,
            Ref::Dealer if self.place.dealer != Whose::Other => self.place.dealer,
            Ref::Triggering | Ref::TriggeringFirst | Ref::Dealer => match self.place.cause {
                Whose::Other => self.place.by,
                cause => cause,
            },
            Ref::TriggeringPlayer => match self.place.by {
                Whose::Other => self.place.cause,
                by => by,
            },
            Ref::Bound(name) => self
                .bound
                .iter()
                .rev()
                .find(|(bound, _, _)| bound == name)
                .map_or(Whose::Other, |(_, whose, _)| *whose),
            Ref::ControllerOf(of)
            | Ref::OwnerOf(of)
            | Ref::OrController(of)
            | Ref::Departed(of)
            | Ref::SourceOf(of)
            | Ref::Arrived { of, .. }
            | Ref::Remembered { on: of, .. } => self.whose(of),
            Ref::Each(selector) => self.held(selector),
            Ref::Union(parts) => {
                let named: Vec<Whose> = parts.iter().map(|part| self.whose(part)).collect();
                if named.contains(&Whose::Theirs) {
                    Whose::Theirs
                } else {
                    named.first().copied().unwrap_or(Whose::Other)
                }
            }
            Ref::PlayersWhere { who, .. } => self.whose(who),
            _ => Whose::Other,
        }
    }

    /// Whom what `selector` selects belongs to: the target itself, a player's things, or what fights them.
    pub(super) fn held(&self, selector: &Selector) -> Whose {
        let mut found = Whose::Other;
        for pred in &selector.0 {
            let whose = match pred {
                Pred::Is(named) | Pred::SameCard(named) => self.whose(named),
                Pred::This => self.place.this,
                Pred::ControlledBy(who) | Pred::OwnedBy(who) | Pred::AttachedTo(who) => {
                    self.whose(who)
                }
                Pred::HasAttached(what)
                    if self.mark == Mark::Attached
                        && (what.0.contains(&Pred::This) || self.yours_only(selector)) =>
                {
                    // Its own creatures with an Aura on them: the host once this is on it.
                    Whose::Theirs
                }
                Pred::AnyOf(parts) => {
                    if self.held(&Selector(parts.clone())) == Whose::Theirs {
                        Whose::Theirs
                    } else {
                        Whose::Other
                    }
                }
                Pred::AttackingPlayer(who)
                | Pred::AttackingPlaneswalkerOf(who)
                | Pred::AttackingPlayerOrPlaneswalker(who)
                | Pred::Blocks(who)
                | Pred::BlockedBy(who)
                    if self.whose(who) == Whose::Theirs =>
                {
                    return Whose::Against;
                }
                Pred::R117AllOf(parts) => self.held(&Selector(parts.clone())),
                _ => Whose::Other,
            };
            if whose == Whose::Theirs || found == Whose::Other {
                found = whose;
            }
        }
        found
    }

    /// Whether `selector` selects only what the player who aims controls.
    fn yours_only(&self, selector: &Selector) -> bool {
        selector
            .0
            .iter()
            .any(|pred| matches!(pred, Pred::ControlledBy(who) if self.whose(who) == Whose::Yours))
    }

    /// Whether `named` names cards outside the battlefield (found in a library, or a target in a graveyard).
    pub(super) fn cards(&self, named: &Ref) -> bool {
        match named {
            Ref::Bound(name) => self
                .bound
                .iter()
                .rev()
                .find(|(bound, _, _)| bound == name)
                .is_some_and(|(_, _, cards)| *cards),
            Ref::Each(selector) => selector
                .0
                .iter()
                .any(|pred| matches!(pred, Pred::In(zone) if *zone != ZoneKind::Battlefield)),
            _ => false,
        }
    }

    /// Binds `name` to what belongs to `whose`.
    pub(super) fn bind(&mut self, name: &'a str, whose: Whose, cards: bool) {
        self.bound.push((name, whose, cards));
    }

    /// Reads one ability of the card that aims, an Aura or what becomes attached.
    pub(super) fn ability(&mut self, ability: &'a Ability) {
        match ability {
            Ability::Keyword(mtg_cards::keyword::Keyword::UmbraArmor) => {
                self.count(Whose::Theirs, 3.0);
            }
            Ability::Static {
                affected,
                mods,
                condition,
                ..
            } => {
                let whose = self.whose(affected);
                let share = if condition.is_some() { 0.7 } else { 1.0 };
                self.within(|place| place.share *= share, |r| r.mods(whose, mods));
            }
            Ability::Rule {
                rule, condition, ..
            } => {
                let share = if condition.is_some() { 0.7 } else { 1.0 };
                self.within(|place| place.share *= share, |r| r.rule(rule));
            }
            Ability::Replacement { when, by, .. } => self.replacement(when, by),
            Ability::CostModifier {
                applies_to,
                change,
                activating,
                ..
            } => {
                let whose = self.held(applies_to);
                let worth = match change {
                    mtg_cards::ability::CostChange::Increase => -3.0,
                    _ => 3.0,
                };
                let whose = match (whose, activating) {
                    (Whose::Theirs, _) => Whose::Theirs,
                    _ => Whose::Other,
                };
                self.count(whose, worth);
            }
            Ability::Triggered {
                when,
                intervening_if,
                targets,
                effects,
                ..
            } => {
                let share = if intervening_if.is_some() { 0.5 } else { 1.0 };
                self.within(
                    |place| place.share *= share,
                    |r| r.triggered(when, !targets.is_empty(), effects),
                );
            }
            // Its controller chooses when: what it does now and then counts less than what always holds.
            Ability::Activated {
                targets, effects, ..
            } => {
                let hides = !targets.is_empty();
                self.within(
                    |place| {
                        place.share *= 0.7;
                        place.chosen = true;
                        place.marked &= !hides;
                    },
                    |r| r.effects(effects),
                );
            }
            _ => {}
        }
    }

    /// Reads a triggered ability: what its event says of the target, then its effects.
    pub(super) fn triggered(
        &mut self,
        when: &TriggerPattern,
        targets: bool,
        effects: &'a [mtg_cards::effect::Effect],
    ) {
        let cause = self.cause(when);
        let before = self.yours;
        let (good, bad) = (self.good, self.bad);
        self.within(
            |place| {
                place.cause = cause.object;
                place.dealer = cause.dealer;
                place.by = cause.player;
                place.willing = false;
                place.acts = cause.acts;
                place.gone |= cause.gone;
                place.marked &= !targets;
                if cause.gone {
                    // What happens once it dies is a small part of what it does while it lives.
                    place.share *= 0.4;
                }
                if cause.rare {
                    place.share *= 0.3;
                }
            },
            |r| r.effects(effects),
        );
        let silent = (self.good - good).abs() + (self.bad - bad).abs() < 1e-9;
        // A reward for what the target does: the aim's own creature does it when its player wants to.
        if cause.acts && (self.yours > before || silent && self.place.you == Whose::Yours) {
            self.count(Whose::Theirs, 3.0);
        }
        // Whoever enchants a player gains by what they do or lose.
        if silent
            && self.player
            && self.yours > before
            && Whose::Theirs == cause.object.or(cause.player)
        {
            self.count(Whose::Theirs, -2.0);
        }
        // A reward for attacking the player: the table turns on them.
        if cause.attacked {
            self.count(Whose::Theirs, -4.0);
        }
    }
}

/// What a trigger's event says of the target.
#[derive(Debug, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)]
pub(super) struct Cause {
    /// The object it is about.
    object: Whose,
    /// The object that did it.
    dealer: Whose,
    /// The player it is about.
    player: Whose,
    /// The target does it: attacks, deals damage.
    acts: bool,
    /// The target dies or leaves.
    gone: bool,
    /// The target is a player who is attacked.
    attacked: bool,
    /// It happens seldom: the target is targeted.
    rare: bool,
}

/// An event in which `dealer` does something to `object`: damage, a block. What the target meets fights it.
fn fought(object: Whose, dealer: Whose) -> Cause {
    let against = |one: Whose, other: Whose| match (one, other) {
        (Whose::Other, Whose::Theirs) => Whose::Against,
        _ => one,
    };
    Cause {
        object: against(object, dealer),
        dealer: against(dealer, object),
        acts: dealer == Whose::Theirs,
        ..Cause::NONE
    }
}

impl Cause {
    /// An event about nobody known.
    const NONE: Cause = Cause {
        object: Whose::Other,
        dealer: Whose::Other,
        player: Whose::Other,
        acts: false,
        gone: false,
        attacked: false,
        rare: false,
    };
}

impl Reader<'_> {
    /// What the event `when` says of the target.
    #[allow(clippy::too_many_lines)]
    pub(super) fn cause(&self, when: &TriggerPattern) -> Cause {
        let of = |what: &Selector| Cause {
            object: self.held(what),
            ..Cause::NONE
        };
        let does = |what: &Selector| {
            let object = self.held(what);
            Cause {
                object,
                acts: object == Whose::Theirs,
                ..Cause::NONE
            }
        };
        let who = |player: &Ref| Cause {
            player: self.whose(player),
            ..Cause::NONE
        };
        match when {
            TriggerPattern::ZoneChange { what, from, to } => {
                let cause = of(what);
                let leaves = *from == Some(ZoneKind::Battlefield)
                    || (from.is_none() && *to == Some(ZoneKind::Graveyard));
                Cause {
                    gone: leaves && cause.object == Whose::Theirs,
                    ..cause
                }
            }
            TriggerPattern::ZoneChangeExcept { what, .. } => {
                let cause = of(what);
                Cause {
                    gone: cause.object == Whose::Theirs,
                    ..cause
                }
            }
            TriggerPattern::AttacksPlayer { what, at }
            | TriggerPattern::AttacksPlayerOrPlaneswalker { what, at, .. }
                if self.whose(at) == Whose::Theirs && self.held(what) != Whose::Theirs =>
            {
                Cause {
                    object: Whose::Against,
                    attacked: true,
                    ..Cause::NONE
                }
            }
            TriggerPattern::Attacks { what }
            | TriggerPattern::AttacksPlayer { what, .. }
            | TriggerPattern::AttacksPlayerOrPlaneswalker { what, .. }
            | TriggerPattern::AttacksAlone { what }
            | TriggerPattern::GroupAttacks { what, .. }
            | TriggerPattern::GroupAttacksAt { what, .. }
            | TriggerPattern::Unblocked { what }
            | TriggerPattern::Blocks { what, .. }
            | TriggerPattern::Untapped { what, .. } => does(what),
            TriggerPattern::BecomesBlocked { what, by, .. } => {
                fought(self.held(what), self.held(by))
            }
            TriggerPattern::DealsDamage { source, to, .. } => fought(
                to.as_ref().map_or(Whose::Other, |to| self.whose(to)),
                self.held(source),
            ),
            TriggerPattern::DealsToughnessDamage { source, .. } => {
                fought(Whose::Other, self.held(source))
            }
            TriggerPattern::PlayerAttacked { who: player } => {
                let cause = who(player);
                Cause {
                    attacked: cause.player == Whose::Theirs,
                    ..cause
                }
            }
            TriggerPattern::PlayerAttacks { by, at } => Cause {
                player: self.whose(by),
                attacked: self.whose(at) == Whose::Theirs,
                ..Cause::NONE
            },
            TriggerPattern::BecomesTarget { what, .. } => Cause {
                rare: true,
                ..of(what)
            },
            TriggerPattern::Tapped { what }
            | TriggerPattern::TappedNotAttacking { what }
            | TriggerPattern::PhasedIn { what }
            | TriggerPattern::PhasedOut { what }
            | TriggerPattern::CountersPut { what, .. }
            | TriggerPattern::CountersRemoved { what, .. }
            | TriggerPattern::TurnedFaceUp { what }
            | TriggerPattern::Milled { what, .. }
            | TriggerPattern::PutOnStack { what } => of(what),
            TriggerPattern::TappedForMana { what, by, .. } => Cause {
                player: self.whose(by),
                ..of(what)
            },
            TriggerPattern::SpellCast { by, .. }
            | TriggerPattern::Sacrificed { by, .. }
            | TriggerPattern::Discarded { by, .. }
            | TriggerPattern::Cycled { by, .. } => who(by),
            TriggerPattern::LifeGained { who: player }
            | TriggerPattern::LifeLost { who: player }
            | TriggerPattern::Drew { who: player, .. }
            | TriggerPattern::PlayerBecomesTarget { who: player, .. }
            | TriggerPattern::StepBegins { whose: player, .. }
            | TriggerPattern::R1043Loses { who: player, .. } => who(player),
            TriggerPattern::Did {
                who: player, what, ..
            } => Cause {
                player: self.whose(player),
                ..of(what)
            },
            TriggerPattern::AnyOf(patterns) => patterns
                .iter()
                .map(|pattern| self.cause(pattern))
                .find(|cause| cause.object == Whose::Theirs || cause.player == Whose::Theirs)
                .unwrap_or(Cause::NONE),
            TriggerPattern::Batch(inner)
            | TriggerPattern::AllPlayers(inner)
            | TriggerPattern::Nth { event: inner, .. }
            | TriggerPattern::R603Exactly { event: inner, .. }
            | TriggerPattern::Caused { inner, .. }
            | TriggerPattern::R6701WhileActivating { inner, .. }
            | TriggerPattern::R109WhileCasting { inner, .. } => self.cause(inner),
            _ => Cause::NONE,
        }
    }
}
