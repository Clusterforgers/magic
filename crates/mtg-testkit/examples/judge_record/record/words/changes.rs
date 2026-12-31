//! What lasts: continuous effects, changes of the rules and delayed triggers, told as they begin and named as they end.

use std::collections::BTreeSet;

use mtg_cards::ability::Ability;
use mtg_cards::compile::rules_words;
use mtg_cards::modify::Duration;
use mtg_cards::read::duration_wording;
use mtg_cards::refs::ZoneKind;
use mtg_core::card::CardTypes;
use mtg_core::ids::PlayerId;
use mtg_engine::Event;
use mtg_engine::abilities::{AbilityRef, AbilitySource};
use mtg_engine::effects::{ContinuousEffect, Modification};
use mtg_engine::rules::{Rule, RuleEffect};
use mtg_engine::state::GameState;
use mtg_engine::triggers::DelayedCreated;
use serde_json::Value;

use super::{Scribe, TYPES, seat};

impl Scribe {
    /// The words of what begins to last or ends; none for any other event.
    pub(super) fn change_words(&mut self, state: &GameState, event: &Event) -> Option<String> {
        Some(match event {
            Event::EffectCreated { effect } => {
                let of = effect
                    .source
                    .map_or_else(String::new, |of| self.name(of.id));
                let whom = self.told_plainly(&effect.selector);
                let words = format!("{of}: {whom} → {}", self.modification(state, effect));
                let id = effect.id.get();
                let lasts = lasts(&effect.duration, effect.controller);
                self.changes.insert(id, words.clone());
                format!("effect {id} of {words}, {lasts}")
            }
            Event::RuleCreated { effect } => {
                let of = effect
                    .source
                    .map_or_else(String::new, |of| self.name(of.id));
                let words = format!("{of}: {}", self.rule(effect));
                let id = effect.id.get();
                let lasts = lasts(&effect.duration, effect.controller);
                self.changes.insert(id, words.clone());
                format!("rule {id} of {words}, {lasts}")
            }
            Event::EffectExpired { id } => self.ended("effect", id.get()),
            Event::RuleExpired { id } => self.ended("rule", id.get()),
            Event::ShieldUsed { id, left } => {
                format!("shield {} is used, {left} left", id.get())
            }
            Event::DelayedTriggerExpired { id } => {
                let words = self.later(*id);
                format!("a delayed trigger has run out without triggering:{words}")
            }
            _ => return None,
        })
    }

    /// That what the number `id` stands for is over.
    fn ended(&mut self, kind: &str, id: u64) -> String {
        match self.changes.remove(&id) {
            Some(words) => format!("{kind} {id} ends (of {})", Self::cut(&words)),
            None => format!("{kind} {id} ends"),
        }
    }

    /// What an effect changes; an ability it gives in the words of a card.
    fn modification(&self, state: &GameState, effect: &ContinuousEffect) -> String {
        match (&effect.modification, effect.source) {
            (Modification::GrantAbility(rules), Some(source)) => {
                let address = AbilityRef {
                    object: source.id,
                    ability: 0,
                    source: AbilitySource::Printed,
                };
                format!("gives “{}”", self.rules_text(state, address, rules))
            }
            (Modification::SetTypes(types), _) => {
                format!("its card types become {}", kinds(*types))
            }
            (Modification::SetPowerToughness { power, toughness }, _) => {
                format!("base power and toughness become {power}/{toughness}")
            }
            (Modification::ModifyPowerToughness { power, toughness }, _) => {
                format!("gets {power:+}/{toughness:+}")
            }
            (Modification::SetController(player), _) => format!("{} controls it", seat(*player)),
            (Modification::AddKeyword(keyword), _) => format!("gains {}", self.keyword(keyword)),
            (Modification::DoesntUntap, _) => "doesn't untap in its untap step".to_owned(),
            (Modification::CantBlock, _) => "can't block".to_owned(),
            (Modification::Goaded { by }, _) => format!("goaded by {}", seat(*by)),
            (other, _) => self.told_plainly(other),
        }
    }

    /// What a change of the rules says: the line of its card where it has one, with who and what it is about.
    fn rule(&self, effect: &RuleEffect) -> String {
        let line = |words: &[&str]| {
            let line = self.line_with(effect.source?.id, words)?;
            Some(format!("“{line}”"))
        };
        let (line, whom) = match &effect.rule {
            Rule::AdditionalLandPlays(plays) => {
                let plays = plays.iter().map(|(player, more)| {
                    format!("{} may play {more} more lands each turn", seat(*player))
                });
                return plays.collect::<Vec<_>>().join(", ");
            }
            Rule::MayCast { who, .. } => {
                let who: Vec<String> = who.iter().copied().map(seat).collect();
                (
                    line(&["you may play", "you may cast", "may cast", "may play"]),
                    who.join(", "),
                )
            }
            Rule::PreventDamage(shield) => {
                let to: Vec<String> = shield
                    .to
                    .iter()
                    .chain(&shield.from)
                    .flatten()
                    .map(|target| self.target(target))
                    .collect();
                (line(&["prevent", "redirect", "instead"]), to.join(", "))
            }
            _ => (None, String::new()),
        };
        let plainly = self.told_plainly(&effect.rule);
        match line {
            Some(line) if whom.is_empty() => format!("{line} [{plainly}]"),
            Some(line) => format!("for {whom} {line} [{plainly}]"),
            None => plainly,
        }
    }

    /// The words of a delayed trigger: when it triggers and what it does then.
    pub(super) fn delayed(&self, state: &GameState, set: &DelayedCreated) -> String {
        let held = set.bindings.iter().flat_map(|(_, held)| held);
        let held: BTreeSet<String> = held.map(|held| self.target(held)).collect();
        let about = if held.is_empty() {
            String::new()
        } else {
            let held: Vec<String> = held.into_iter().collect();
            format!(" [about {}]", held.join(", "))
        };
        let until = set.until.as_ref().map_or_else(String::new, |until| {
            format!(", {}", lasts(until, set.controller))
        });
        format!(
            "{} sets up a delayed trigger ({}{until}): {}{about}",
            self.name(set.source.id),
            if set.once { "once" } else { "each time" },
            self.delayed_words(state, set)
        )
    }

    /// The words of what a delayed trigger waits for and does: its own with the things it is about by name, else the
    /// printed line that holds it.
    pub(super) fn delayed_words(&self, state: &GameState, set: &DelayedCreated) -> String {
        let rules = Ability::Triggered {
            when: set.when.clone(),
            intervening_if: set.intervening_if.clone(),
            limit: None,
            from: ZoneKind::Battlefield,
            targets: set.targets.clone(),
            effects: set.effects.clone(),
        };
        let address = AbilityRef {
            object: set.source.id,
            ability: set.ability,
            source: self.resolving_from,
        };
        let own = rules_words(&rules)
            .map(|words| words.replace('~', &self.name(set.source.id)))
            .or_else(|| self.by_name(set, &rules));
        if let Some(words) = own {
            let words = if set.once {
                words
                    .replace("each end step", "the next end step")
                    .replace("each upkeep", "the next upkeep")
                    .replace("Whenever ", "The next time ")
            } else {
                words
            };
            return format!("“{words}”");
        }
        let of_a_keyword = matches!(
            self.resolving_from,
            AbilitySource::PrintedKeyword(_) | AbilitySource::GrantedKeyword(_)
        );
        let words = of_a_keyword
            .then_some(set.source.id)
            .and_then(|source| self.of_a_keyword(source, &rules))
            .or_else(|| self.quoted(state, address, &rules))
            .unwrap_or_else(|| self.unspoken(set.source.id, &rules));
        format!("“{words}”")
    }

    /// The words of a delayed trigger with the things its effects name by name.
    fn by_name(&self, set: &DelayedCreated, rules: &Ability) -> Option<String> {
        let mut value = serde_json::to_value(rules).ok()?;
        let mut names = BTreeSet::new();
        point_at_this(&mut value, &mut names);
        let held = set.bindings.iter().filter(|(name, _)| names.contains(name));
        let held: BTreeSet<String> = held
            .flat_map(|(_, held)| held)
            .map(|held| self.target(held))
            .collect();
        let held = match (names.is_empty(), held.is_empty()) {
            (true, _) => self.name(set.source.id),
            (_, true) => "nothing (there was none)".to_owned(),
            _ => held.into_iter().collect::<Vec<_>>().join(", "),
        };
        // The card writer has words for the end step, not for every step.
        let step = value.pointer_mut("/Triggered/when/StepBegins/step");
        let other = match step.as_deref().and_then(Value::as_str) {
            Some("EndCombat") => Some("end of combat"),
            Some("Cleanup") => Some("the beginning of the next cleanup step"),
            Some("BeginCombat") => Some("the beginning of the next combat"),
            _ => None,
        };
        if let (Some(step), Some(_)) = (step, other) {
            *step = Value::from("End");
        }
        let words = rules_words(&serde_json::from_value(value).ok()?)?;
        // Words that name nothing speak of the source ("this card"), which the bound things are not.
        if !names.is_empty() && !words.contains('~') {
            return None;
        }
        let words = other.map_or_else(
            || words.clone(),
            |other| words.replace("the beginning of each end step", other),
        );
        Some(words.replace('~', &held))
    }
}

/// Puts the source in the place of each bound thing, so that the card writer has words for it, and notes its name.
fn point_at_this(value: &mut Value, names: &mut BTreeSet<String>) {
    let bound = value
        .as_object()
        .filter(|held| held.len() == 1)
        .and_then(|held| held.get("Bound")?.as_str());
    if let Some(name) = bound {
        names.insert(name.to_owned());
        *value = Value::from("This");
        return;
    }
    match value {
        Value::Array(held) => held.iter_mut().for_each(|one| point_at_this(one, names)),
        Value::Object(held) => held.values_mut().for_each(|one| point_at_this(one, names)),
        _ => {}
    }
}

/// How long something lasts, with the player "your" stands for.
fn lasts(duration: &Duration, controller: PlayerId) -> String {
    let whose = format!("{}'s", seat(controller));
    duration_wording(duration)
        .replace("your", &whose)
        .replace("you ", &format!("{} ", seat(controller)))
}

/// The card types of a set.
fn kinds(types: CardTypes) -> String {
    let held = TYPES.iter().filter(|kind| types.contains(**kind));
    held.map(|kind| format!("{kind:?}"))
        .collect::<Vec<_>>()
        .join(" ")
}
