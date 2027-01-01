//! What one-shot effects do to what an aim is at.

use mtg_cards::card::TokenSpec;
use mtg_cards::effect::{Destination, Effect, NewTargets, TokenRef};
use mtg_cards::refs::{Ref, ZoneKind};
use mtg_cards::value::CounterKind;

use super::reader::{Mark, Reader, Whose, size};

/// What losing the target for good is worth against it.
const LOST: f64 = -10.0;

impl<'a> Reader<'a> {
    /// Counts what `effects` do, in their order.
    pub(super) fn effects(&mut self, effects: &'a [Effect]) {
        for effect in effects {
            self.effect(effect);
        }
    }

    /// Counts what `effects` do with `share` of their worth.
    fn partly(&mut self, share: f64, effects: &'a [Effect]) {
        self.within(|place| place.share *= share, |r| r.effects(effects));
    }

    /// Counts `worth` for whom `named` names.
    fn to(&mut self, named: &Ref, worth: f64) {
        self.count(self.whose(named), worth);
    }

    /// Binds what an effect took from `named` to `bind`, if it does.
    fn took(&mut self, named: &Ref, bind: Option<&'a String>) {
        if let Some(bind) = bind {
            let (whose, cards) = (self.whose(named), self.cards(named));
            self.bind(bind, whose, cards);
        }
    }

    /// Counts what one effect does.
    #[allow(clippy::too_many_lines)]
    fn effect(&mut self, effect: &'a Effect) {
        match effect {
            Effect::Draw { who, count, bind } => {
                self.to(who, 2.0 * size(count));
                if let Some(bind) = bind {
                    self.bind(bind, self.whose(who), true);
                }
            }
            Effect::Discard {
                who, count, bind, ..
            } => {
                self.to(who, -1.5 * size(count));
                if let Some(bind) = bind {
                    self.bind(bind, self.whose(who), true);
                }
            }
            Effect::Mill { who, bind, .. } => {
                self.to(who, -1.5);
                if let Some(bind) = bind {
                    self.bind(bind, self.whose(who), true);
                }
            }
            Effect::Scry { who, .. } | Effect::Surveil { who, .. } => self.to(who, 1.0),
            Effect::LookAtTop { who, bind, .. } => self.bind(bind, self.whose(who), true),
            Effect::PlayerLooksAtTop { of, bind, .. } => self.bind(bind, self.whose(of), true),
            Effect::LookAtHand { of, .. } => self.to(of, -1.0),
            Effect::Reveal { what } if self.cards(what) => self.to(what, -0.3),
            Effect::Search { who, of, bind, .. } => {
                let searched = of
                    .as_ref()
                    .map_or_else(|| self.whose(who), |of| self.whose(of));
                self.to(who, 1.5);
                if of.is_some() && self.whose(who) != searched {
                    self.count(searched, -2.0);
                }
                self.bind(bind, searched, true);
            }
            Effect::Choose { from, bind, .. }
            | Effect::ChooseWithin { from, bind, .. }
            | Effect::ChooseAtRandom { from, bind, .. } => {
                let (whose, cards) = (self.whose(from), self.cards(from));
                self.bind(bind, whose, cards);
            }
            Effect::Bind { what, bind, .. } => self.took(what, Some(bind)),
            Effect::Move { what, to, bind } => {
                self.moved(what, to);
                self.took(what, bind.as_ref());
            }
            Effect::Destroy {
                what,
                regenerate,
                bind,
            } => {
                self.to(what, if *regenerate { LOST + 1.0 } else { LOST });
                self.took(what, bind.as_ref());
            }
            Effect::Exile {
                what,
                bind,
                duration,
            } => {
                let worth = match (self.cards(what), duration) {
                    (true, _) => -1.5,
                    (_, Some(_)) => 0.8 * LOST,
                    _ => LOST,
                };
                self.to(what, worth);
                self.took(what, bind.as_ref());
            }
            Effect::ExileHidden { what, bind, .. } => {
                self.to(what, -2.0);
                self.took(what, bind.as_ref());
            }
            Effect::Sacrifice {
                who, filter, bind, ..
            }
            | Effect::SacrificeUpTo {
                who, filter, bind, ..
            } => {
                let worth = if self.held(filter) == Whose::Theirs {
                    LOST
                } else if filter.0.contains(&mtg_cards::refs::Pred::This) {
                    0.0
                } else {
                    -6.0
                };
                self.to(who, worth);
                self.took(who, bind.as_ref());
            }
            Effect::Counter { what, .. } => self.to(what, LOST),
            Effect::DealDamage {
                source, to, amount, ..
            } => {
                let hit = self.whose(to);
                self.count(hit, -(2.0 + size(amount).abs()));
                if hit != Whose::Theirs
                    && source
                        .as_ref()
                        .is_some_and(|s| self.whose(s) == Whose::Theirs)
                {
                    // Its own creature deals the damage.
                    self.count(Whose::Theirs, 3.0);
                }
            }
            Effect::GainLife { who, amount } => self.to(who, 1.0 + 0.4 * size(amount).abs()),
            Effect::LoseLife { who, amount } => self.to(who, -(1.0 + 0.4 * size(amount).abs())),
            Effect::AddMana { who, .. } => self.to(who, 3.0),
            Effect::PutCounters {
                on, counter, count, ..
            } => {
                self.to(on, counter_worth(counter) * size(count).abs().max(1.0));
            }
            Effect::PutRandomCounter { on, among } => {
                self.to(on, among.first().map_or(0.0, counter_worth));
            }
            Effect::RemoveCounters { from, counter, .. }
            | Effect::RemoveAllCounters { from, counter } => {
                let worth = counter.as_ref().map_or(1.5, counter_worth);
                self.to(from, -worth);
            }
            Effect::MultiplyCounters { on, .. } => self.to(on, 3.0),
            Effect::Unattach { what } | Effect::BecomeBlocked { what } => self.to(what, -3.0),
            // The player whose turn it is gets them.
            Effect::AddStep { .. } | Effect::AddPhase { .. } => self.count(self.place.by, 3.0),
            Effect::Regenerate { what, then } => {
                self.to(what, 4.0);
                if !then.is_empty() {
                    let when = mtg_cards::effect::regenerates(what);
                    self.within(
                        |place| place.share *= 0.25,
                        |r| r.triggered(&when, false, then),
                    );
                }
            }
            Effect::Tap { what, bind } => {
                self.to(what, -4.0);
                self.took(what, bind.as_ref());
            }
            Effect::RemoveFromCombat { what, .. } => self.to(what, -2.0),
            Effect::Goad { what } => self.to(what, -10.0),
            Effect::EndGoad { what }
            | Effect::Untap { what }
            | Effect::Connive { what, .. }
            | Effect::Explore { what }
            | Effect::R112DoubleX { what } => self.to(what, 3.0),
            Effect::TurnFaceDown { what } | Effect::R6701TurnFaceDownHorror { what } => {
                self.to(what, -4.0);
            }
            Effect::LoseUnspentMana { who } => {
                self.to(who, -4.0);
            }
            Effect::ControlPlayer { who, .. } | Effect::R6701ControlCombat { who } => {
                self.to(who, STEERED);
            }
            Effect::ExtraTurn { who, at_end, .. } => {
                self.to(who, 15.0);
                self.partly(0.5, at_end);
            }
            Effect::LoseGame { who } => self.to(who, -100.0),
            Effect::WinGame { who } => self.to(who, 100.0),
            Effect::ReduceSpeed { who } => self.to(who, -2.0),
            Effect::IncreaseSpeed { who }
            | Effect::BecomeMonarch { who }
            | Effect::TakeInitiative { who }
            | Effect::RingTempts { who }
            | Effect::Proliferate { who, .. }
            | Effect::Venture { who, .. }
            | Effect::Learn { who }
            | Effect::Conjure { who, .. }
            | Effect::Seek { who, .. }
            | Effect::Amass { who, .. }
            | Effect::Incubate { who, .. }
            | Effect::Manifest { who, .. }
            | Effect::Cloak { who, .. } => self.to(who, 2.0),
            Effect::CreateToken {
                who, token, bind, ..
            } => {
                self.to(who, token_worth(token));
                self.took(who, bind.as_ref());
            }
            Effect::R6602CreateAttached { token, to, .. } => self.attached_token(token, to),
            Effect::CreateEmblem { who, .. } | Effect::R6051PlayerGains { who, .. } => {
                self.to(who, 3.0);
            }
            Effect::ExileTop { who, bind, .. } => {
                self.to(who, -1.5);
                self.bind(bind, self.whose(who), true);
            }
            Effect::ExileUntil { who, bind, .. } | Effect::RevealUntil { who, bind, .. } => {
                self.bind(bind, self.whose(who), true);
            }
            Effect::CastFromZone {
                who,
                what,
                otherwise,
                ..
            } => {
                self.partly(0.5, otherwise);
                if self.whose(what) == Whose::Theirs && self.whose(who) != Whose::Theirs {
                    self.count(Whose::Theirs, -2.0);
                } else {
                    self.to(who, 2.0);
                }
            }
            Effect::Continuous { affected, mods, .. } => {
                let whose = self.whose(affected);
                self.mods(whose, mods);
            }
            Effect::Rule { rule, .. } => self.rule(rule),
            Effect::Shield { when, by, .. } => self.replacement(when, by),
            Effect::ChangeTargets { what, to, .. } => {
                if matches!(
                    to,
                    NewTargets::Another
                        | NewTargets::Clread22AnotherCreature
                        | NewTargets::Choose
                        | NewTargets::One
                ) {
                    self.to(what, -3.0);
                }
            }
            // What comes later (sacrifice it at end of turn) is a drawback at most.
            Effect::DelayedTrigger {
                when,
                targets,
                effects,
                unless_paid,
                ..
            } => {
                let hides = !targets.is_empty();
                // Whoever may pay it off does when it hurts them.
                let bought = unless_paid
                    .as_ref()
                    .is_some_and(|paid| self.whose(&paid.who) == Whose::Theirs);
                let share = if bought { 0.125 } else { 0.25 };
                self.within(
                    |place| {
                        place.share *= share;
                        place.marked &= !hides;
                    },
                    |r| r.triggered(when, hides, effects),
                );
            }
            Effect::Reflexive {
                targets, effects, ..
            } => {
                let hides = !targets.is_empty();
                self.within(
                    |place| {
                        place.share *= 0.8;
                        place.marked &= !hides;
                    },
                    |r| r.effects(effects),
                );
            }
            Effect::If {
                then, otherwise, ..
            } => {
                self.partly(0.7, then);
                self.partly(0.5, otherwise);
            }
            Effect::Together { effects } | Effect::RepeatWhile { effects, .. } => {
                self.effects(effects);
            }
            // Whoever may do it does what helps them: the harm in it is their choice.
            Effect::May { who, effects, .. } => {
                let theirs = self.whose(who) == Whose::Theirs;
                let share = if theirs { 0.5 } else { 1.0 };
                self.within(
                    |place| {
                        place.share *= share;
                        place.willing |= theirs || place.acts;
                    },
                    |r| r.effects(effects),
                );
            }
            Effect::Pay {
                who, paid, unpaid, ..
            } => {
                if self.whose(who) == Whose::Theirs {
                    self.partly(0.5, paid);
                    self.partly(0.8, unpaid);
                } else {
                    self.effects(paid);
                    self.partly(0.5, unpaid);
                }
            }
            Effect::RepeatEach {
                over,
                bind,
                effects,
            } => {
                self.took(over, Some(bind));
                self.effects(effects);
            }
            Effect::FlipCoin { win, lose, .. } | Effect::Clash { win, lose, .. } => {
                self.partly(0.5, win);
                self.partly(0.5, lose);
            }
            Effect::VillainousChoice {
                who, first, second, ..
            } => {
                self.to(who, -2.0);
                self.partly(0.5, first);
                self.partly(0.5, second);
            }
            Effect::Either { first, second } => {
                self.partly(0.5, first);
                self.partly(0.5, second);
            }
            Effect::OneOf { options, .. } => {
                for option in options {
                    self.partly(0.5, option);
                }
            }
            Effect::RollDice { results, .. } => {
                for row in results {
                    self.partly(0.5, &row.effects);
                }
            }
            _ => {}
        }
    }

    /// Counts a move of `what` to `to`.
    fn moved(&mut self, what: &Ref, to: &Destination) {
        let whose = self.whose(what);
        // A card found in a library or lying in a graveyard gains by a move that costs a permanent.
        let back = self.cards(what) || self.place.gone;
        let worth = match to {
            Destination::Hand if back => 2.0,
            Destination::Hand if self.place.chosen => -2.0,
            Destination::Hand => -4.0,
            Destination::Graveyard | Destination::Library { .. } if back => -0.4,
            Destination::Library { .. } => -7.0,
            Destination::Graveyard => LOST,
            Destination::Battlefield { under, .. }
            | Destination::BattlefieldFaceDown { under }
            | Destination::BattlefieldAttached { under, .. }
            | Destination::R6502BattlefieldAs { under, .. } => {
                let stolen = under
                    .as_ref()
                    .is_some_and(|by| self.whose(by) != Whose::Theirs);
                match (stolen, back) {
                    // It is dead anyway.
                    (true, true) => 0.0,
                    (true, false) => -6.0,
                    (false, true) => 4.0,
                    // Exiled and returned: about what the exile cost.
                    (false, false) => -LOST,
                }
            }
            _ => 0.0,
        };
        self.count(whose, worth);
    }

    /// Counts what a token made attached to the target does to it, read as an Aura of its own.
    fn attached_token(&mut self, token: &'a TokenRef, to: &Ref) {
        if self.whose(to) != Whose::Theirs {
            return;
        }
        let spec: &TokenSpec = match token {
            TokenRef::Custom(spec) => spec,
            TokenRef::Named(id) => {
                let Some(file) = mtg_cards::builtin::library().ok().and_then(|l| l.token(id))
                else {
                    return;
                };
                &file.token
            }
            _ => return,
        };
        let mut aura = Reader::new(Mark::Attached, self.creature);
        for ability in &spec.abilities {
            aura.ability(ability);
        }
        self.count(Whose::Theirs, aura.good);
        self.count(Whose::Theirs, -aura.bad);
    }
}

/// What playing another player's turn costs them.
const STEERED: f64 = -30.0;

/// What a token is worth to whoever gets it.
pub(in crate::brain) fn token_worth(token: &TokenRef) -> f64 {
    match token {
        TokenRef::Custom(spec) => {
            let body = spec.power.unwrap_or(0) + spec.toughness.unwrap_or(0);
            1.0 + 0.5 * f64::from(body.max(0))
        }
        TokenRef::Named(_) => 1.0,
        _ => 3.0,
    }
}

/// What a counter of `kind` is worth to what has it.
fn counter_worth(kind: &CounterKind) -> f64 {
    match kind {
        CounterKind::PlusOnePlusOne | CounterKind::Loyalty => 2.0,
        CounterKind::MinusOneMinusOne | CounterKind::Poison => -2.0,
        CounterKind::Charge => 1.0,
        CounterKind::Other(name) => match name.as_str() {
            "stun" => -5.0,
            "rad" => -2.0,
            "finality" | "bounty" => -1.0,
            "defender" | "decayed" => -3.0,
            "shield" | "indestructible" | "double strike" => 4.0,
            "energy" | "experience" | "ticket" => 1.5,
            "flying" | "first strike" | "deathtouch" | "lifelink" | "trample" | "vigilance"
            | "reach" | "menace" | "hexproof" | "haste" | "exalted" | "shadow" => 2.5,
            _ => signed_counter(name),
        },
    }
}

/// What a counter named like "-0/-1" or "+1/+0" is worth, 0 for any other name.
fn signed_counter(name: &str) -> f64 {
    let Some((power, toughness)) = name.split_once('/') else {
        return 0.0;
    };
    let read = |part: &str| part.trim().parse::<f64>().unwrap_or(0.0);
    let sum = read(power) + read(toughness);
    if sum == 0.0 && name.contains('-') {
        -1.0
    } else {
        sum
    }
}

/// Whether `zone` is one a target lies in as a card rather than plays from.
pub(super) const fn lies_in(zone: ZoneKind) -> bool {
    !matches!(zone, ZoneKind::Battlefield | ZoneKind::Stack)
}
