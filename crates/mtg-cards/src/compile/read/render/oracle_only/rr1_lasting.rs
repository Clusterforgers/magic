//! rr1: rules a resolving spell or ability sets for a while, which no other writer words (checker only). A rule is said
//! as its static ability says it, with the duration after it or first ("Your opponents can't cast spells this turn.",
//! "Until your next turn, target player can't cast noncreature spells."); combat a creature is forced into ("Target
//! creature attacks this turn if able.", "... blocks it this combat if able."), "can't be regenerated this turn", the
//! next spell's benefit ("The next spell you cast this turn has improvise."), a player's protection or hexproof for a
//! while and detain (CR 701.35a) have words of their own. The rules end the ability, after its other steps as written.

use super::super::super::selectors::{Form, keyword_text, phrase_text, spec_text};
use super::super::written_variants;
use super::standin::with_effects;
use crate::ability::{Ability, ActivationKind, CostChange};
use crate::compile::read::distinct::Distinct as _;
use crate::effect::Effect;
use crate::keyword::Keyword;
use crate::modify::{Duration, GameRule, Modification, Prohibited, SpellBenefit};
use crate::refs::{Pred, Ref, Selector, TargetSpec, Targetable, ZoneKind};
use crate::seek::Seek as _;
use crate::value::Amount;
use mtg_core::card::CardType;
use std::ops::Range;

/// The most wordings taken of the steps around the rules.
const RR1_TAKE: usize = 8;

/// The most wordings of the rules together.
const RR1_ROWS: usize = 32;

/// How the one target is said: in full, or again after a step before the rules named it.
struct Said<'a> {
    /// The targets of the ability.
    targets: &'a [TargetSpec],
    /// Whether a step before the rules names the first target.
    named: bool,
    /// The name a step before the rules binds one chosen object to: "that creature".
    chosen: Option<&'a str>,
    /// Whether a step before the rules deals damage from the source: "dealt damage this way".
    dealt: bool,
}

impl Said<'_> {
    /// The first target, when it is of this kind.
    fn target(&self, wanted: impl Fn(&Targetable) -> bool) -> Option<&TargetSpec> {
        self.targets.first().filter(|spec| wanted(&spec.what))
    }

    /// The players a rule is about, as its subject: "target player", "that player", "its controller".
    fn player(&self, who: &Ref) -> Option<String> {
        Some(match who {
            Ref::Target(0) => {
                let spec = self.target(|what| {
                    matches!(
                        what,
                        Targetable::Player
                            | Targetable::Opponent
                            | Targetable::PlayerAmong(_)
                            | Targetable::Clread23AsChosen(_)
                    )
                })?;
                if self.named {
                    "that player".to_owned()
                } else {
                    spec_text(spec)?
                }
            }
            Ref::Triggering | Ref::TriggeringPlayer => "that player".to_owned(),
            Ref::Defending => "defending player".to_owned(),
            Ref::ControllerOf(inner) if **inner == Ref::Target(0) && self.named => {
                "its controller".to_owned()
            }
            _ => return None,
        })
    }

    /// The objects a rule is about, as the subjects of a sentence, each with whether its verb is plural: "target
    /// creature", "it", "each creature", "creatures your opponents control", "enchanted creature".
    fn objects(&self, what: &Ref) -> Vec<(String, bool)> {
        match what {
            Ref::Target(0) => {
                let Some(spec) = self.target(|what| matches!(what, Targetable::Object(_))) else {
                    return Vec::new();
                };
                // "Up to one target creature" takes the verb of one.
                let one = spec.bounds.max == Some(Amount::one());
                match (self.named, one) {
                    (true, true) => {
                        let mut found = vec![("it".to_owned(), false)];
                        if matches!(&spec.what, Targetable::Object(Selector(preds)) if preds.contains(&Pred::Type(CardType::Creature)))
                        {
                            found.push(("that creature".to_owned(), false));
                        }
                        found
                    }
                    (true, false) => vec![("they".to_owned(), true)],
                    (false, _) => spec_text(spec)
                        .map(|text| (text, !one))
                        .into_iter()
                        .collect(),
                }
            }
            Ref::Each(selector) => {
                let mut found = Vec::new();
                // The objects the source dealt damage to as the ability resolved: "creatures dealt damage this way".
                let damaged = Pred::DamagedBy(Ref::This);
                if self.dealt && selector.0.contains(&damaged) {
                    let rest = Selector(
                        selector
                            .0
                            .iter()
                            .filter(|pred| **pred != damaged)
                            .cloned()
                            .collect(),
                    );
                    if let (Some(one), Some(all)) = (
                        phrase_text(&rest, Form::Each),
                        phrase_text(&rest, Form::All),
                    ) {
                        found.push((format!("each {one} dealt damage this way"), false));
                        found.push((format!("a {one} dealt damage this way"), false));
                        found.push((format!("{all} dealt damage this way"), true));
                    }
                }
                if let Some(each) = phrase_text(selector, Form::Each) {
                    found.push((format!("each {each}"), false));
                }
                if let Some(all) = phrase_text(selector, Form::All) {
                    found.push((all.clone(), true));
                    found.push((format!("all {all}"), true));
                }
                found
            }
            // The second target, said first in the sentence after a step named the first: "another target creature".
            Ref::Target(1) if self.named => {
                let Some(spec) = self
                    .targets
                    .get(1)
                    .filter(|spec| matches!(spec.what, Targetable::Object(_)))
                else {
                    return Vec::new();
                };
                let one = spec.bounds.max == Some(Amount::one());
                spec_text(spec)
                    .map(|text| (text, !one))
                    .into_iter()
                    .collect()
            }
            Ref::Bound(name) if self.chosen == Some(name.as_str()) => {
                vec![("that creature".to_owned(), false)]
            }
            Ref::This => vec![("~".to_owned(), false)],
            Ref::Attached => vec![("enchanted creature".to_owned(), false)],
            Ref::Triggering => vec![("that creature".to_owned(), false)],
            _ => Vec::new(),
        }
    }
}

/// The text with its first letter in lower case, unless it is the card's name.
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

/// The text with its first letter in upper case.
fn upper_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The words of a duration said after a sentence: "this turn", "until your next turn".
fn after_words(duration: &Duration) -> &'static [&'static str] {
    match duration {
        Duration::UntilEndOfTurn => &["this turn"],
        Duration::UntilYourNextTurn => &["until your next turn"],
        Duration::UntilEndOfYourNextTurn => &["until the end of your next turn"],
        Duration::Forever => &["for the rest of the game"],
        _ => &[],
    }
}

/// The words of a duration said before a sentence: "until end of turn", "this turn".
fn before_words(duration: &Duration) -> &'static [&'static str] {
    match duration {
        Duration::UntilEndOfTurn => &["until end of turn", "this turn"],
        Duration::UntilYourNextTurn => &["until your next turn"],
        Duration::UntilEndOfYourNextTurn => &["until the end of your next turn"],
        _ => &[],
    }
}

/// The players a player rule is about, for the rules whose static ability names them.
fn rule_player(rule: &GameRule) -> Option<&Ref> {
    match rule {
        GameRule::Cant { who, .. }
        | GameRule::CantGainLife(who)
        | GameRule::CantCastSpells { who, .. }
        | GameRule::CantLoseGame { who, .. }
        | GameRule::LifeTotalCantChange(who)
        | GameRule::CantSearch(who)
        | GameRule::CantDraw(who)
        | GameRule::NoMaxHandSize(who) => Some(who),
        _ => None,
    }
}

/// The rule about other players, for the rules whose static ability names its players once, as the subject of "can't".
fn with_player(rule: &GameRule, players: Ref) -> Option<GameRule> {
    let mut rule = rule.clone();
    match &mut rule {
        GameRule::Cant { who, .. }
        | GameRule::CantGainLife(who)
        | GameRule::LifeTotalCantChange(who)
        | GameRule::CantSearch(who)
        | GameRule::CantDraw(who) => *who = players,
        _ => return None,
    }
    Some(rule)
}

/// The sentences of a rule as its static ability says it, with the duration after it or first. A player the static
/// ability cannot name (a target, the player of the event) is written as "your opponents" and named again.
fn static_sentences(said: &Said, rule: &GameRule, duration: &Duration) -> Vec<String> {
    const STAND: &str = "Your opponents ";
    // Players who can't cast spells at all are the prohibition of every cast.
    let cast = match rule {
        GameRule::CantCastSpells {
            who,
            your_turn: false,
        } => Some(GameRule::Cant {
            who: who.clone(),
            action: Prohibited::Cast {
                filter: Selector::default(),
                more_than: None,
                unless: None,
            },
        }),
        _ => None,
    };
    let rule = cast.as_ref().unwrap_or(rule);
    let named = rule_player(rule).filter(|who| {
        !matches!(
            who,
            Ref::You | Ref::Opponents | Ref::EachPlayer | Ref::Each(_)
        )
    });
    let (stand, subject) = match named {
        Some(who) => {
            let (Some(stand), Some(subject)) =
                (with_player(rule, Ref::Opponents), said.player(who))
            else {
                return Vec::new();
            };
            (stand, Some(subject))
        }
        None => (rule.clone(), None),
    };
    let statics = written_variants(&Ability::Rule {
        rule: stand,
        condition: None,
        from: ZoneKind::Battlefield,
    });
    let mut found = Vec::new();
    for text in &statics {
        let Some(text) = text.strip_suffix('.') else {
            continue;
        };
        let text = match &subject {
            Some(subject) => match text.strip_prefix(STAND) {
                Some(rest) if rest.starts_with("can't ") && !rest.contains(" your opponents ") => {
                    format!("{subject} {rest}")
                }
                _ => continue,
            },
            None => lower_first(text),
        };
        for after in after_words(duration) {
            found.push(format!("{text} {after}"));
            // Two prohibitions of one sentence each say the duration: "you can't lose the game this turn and your
            // opponents can't win the game this turn".
            if text.matches(" can't ").count() == 2
                && let Some((first, second)) = text.cut_once(" and ")
            {
                found.push(format!("{first} {after} and {second} {after}"));
            }
        }
        for before in before_words(duration) {
            found.push(format!("{before}, {text}"));
        }
    }
    found
}

/// "attacks this turn if able", "block this combat if able", "attacks each combat if able" after "until your next
/// turn": the forced combat of a subject, in the number of its verb, and where the duration goes.
fn forced(
    said: &Said,
    what: &Ref,
    verb: &str,
    object: Option<&str>,
    duration: &Duration,
) -> Vec<String> {
    let (when, first) = match duration {
        Duration::UntilEndOfTurn => ("this turn", None),
        Duration::UntilEndOfCombat => ("this combat", None),
        Duration::UntilYourNextTurn => ("each combat", Some("until your next turn")),
        Duration::UntilEndOfYourNextTurn => {
            ("each combat", Some("until the end of your next turn"))
        }
        _ => return Vec::new(),
    };
    let object = object.map_or_else(String::new, |object| format!(" {object}"));
    said.objects(what)
        .into_iter()
        .map(|(subject, plural)| {
            let s = if plural { "" } else { "s" };
            let sentence = format!("{subject} {verb}{s}{object} {when} if able");
            match first {
                Some(first) => format!("{first}, {sentence}"),
                None => sentence,
            }
        })
        .collect()
}

/// The words of what the spell is, before "spell": "creature", "instant or sorcery", "noncreature", "Giant", "red or
/// green creature"; an empty selector is any spell.
fn spell_kind(what: &Selector) -> Option<String> {
    let type_word = |pred: &Pred| match pred {
        Pred::Type(kind) => Some(format!("{kind:?}").to_lowercase()),
        Pred::Subtype(subtype) => Some(subtype.0.clone()),
        Pred::Color(color) => Some(format!("{color:?}").to_lowercase()),
        _ => None,
    };
    let either = |pred: &Pred| match pred {
        Pred::AnyOf(list) => {
            let words: Option<Vec<String>> = list.iter().map(type_word).collect();
            words.map(|words| words.join(" or "))
        }
        _ => None,
    };
    let word = |pred: &Pred| match pred {
        Pred::Not(inner) => match &**inner {
            Pred::Type(CardType::Creature) => Some("noncreature".to_owned()),
            Pred::Type(CardType::Artifact) => Some("nonartifact".to_owned()),
            _ => None,
        },
        Pred::ChosenSubtype => None,
        pred => type_word(pred).or_else(|| either(pred)),
    };
    let words: Option<Vec<String>> = match what.0.as_slice() {
        // The colors before the type: "red or green creature".
        [kind @ Pred::Type(_), colors @ Pred::AnyOf(_)] => Some(vec![either(colors)?, word(kind)?]),
        list => list.iter().map(word).collect(),
    };
    let words = words?;
    let mut kind = words.join(" ");
    kind.push_str(if kind.is_empty() { "spell" } else { " spell" });
    Some(kind)
}

/// "has improvise", "costs {1} less to cast", "can be cast as though it had flash": what the next spell gets.
fn benefit_words(benefit: &SpellBenefit) -> Option<String> {
    Some(match benefit {
        SpellBenefit::Keyword(Keyword::Affinity(Selector(of))) => match of.as_slice() {
            [Pred::Type(CardType::Artifact)] => "has affinity for artifacts".to_owned(),
            _ => return None,
        },
        // The keywords that help pay for a spell or copy it as it is cast.
        SpellBenefit::Keyword(
            keyword @ (Keyword::Improvise | Keyword::Convoke | Keyword::Cascade | Keyword::Storm),
        ) => format!("has {}", keyword.name().to_lowercase()),
        SpellBenefit::Keyword(keyword) => format!("has {}", keyword_text(keyword)?),
        SpellBenefit::Cost {
            change: CostChange::Reduce,
            mana,
            per,
        } => {
            let mana = match (mana.to_string().as_str(), per) {
                (mana, Amount::Fixed(1)) => mana.to_owned(),
                ("{1}", Amount::Fixed(times)) if *times > 1 => format!("{{{times}}}"),
                _ => return None,
            };
            format!("costs {mana} less to cast")
        }
        SpellBenefit::Flash => "can be cast as though it had flash".to_owned(),
        SpellBenefit::Free => "can be cast without paying its mana cost".to_owned(),
        _ => return None,
    })
}

/// "the next instant or sorcery spell you cast this turn has storm": the benefit of the next spell of a kind.
fn next_spell(what: &Selector, benefit: &SpellBenefit, duration: &Duration) -> Vec<String> {
    let when = match duration {
        Duration::UntilEndOfTurn => " this turn",
        Duration::Forever => "",
        _ => return Vec::new(),
    };
    let (Some(kind), Some(gets)) = (spell_kind(what), benefit_words(benefit)) else {
        return Vec::new();
    };
    let mut found = vec![format!("the next {kind} you cast{when} {gets}")];
    // The older words of flash for a card of a type, which is cast as it is played.
    if *benefit == SpellBenefit::Flash
        && let Some(card) = kind.strip_suffix(" spell")
    {
        found.push(format!(
            "the next {card} card you play{when} can be played as though it had flash"
        ));
    }
    found
}

/// "the next instant spell and the next sorcery spell you cast this turn each have cascade": two next spells of one
/// benefit for one while, also each in a sentence of its own.
fn next_spells(first: &Effect, second: &Effect) -> Vec<String> {
    let (
        Effect::Rule {
            rule:
                GameRule::NextSpell {
                    who: Ref::You,
                    what: one,
                    benefit,
                },
            duration,
        },
        Effect::Rule {
            rule:
                GameRule::NextSpell {
                    who: Ref::You,
                    what: other,
                    benefit: same,
                },
            duration: again,
        },
    ) = (first, second)
    else {
        return Vec::new();
    };
    let when = match duration {
        Duration::UntilEndOfTurn => " this turn",
        Duration::Forever => "",
        _ => return Vec::new(),
    };
    let (true, Some(one_kind), Some(other_kind), Some(gets)) = (
        benefit == same && duration == again,
        spell_kind(one),
        spell_kind(other),
        benefit_words(benefit).and_then(|gets| gets.strip_prefix("has ").map(str::to_owned)),
    ) else {
        return Vec::new();
    };
    let mut found = vec![format!(
        "the next {one_kind} and the next {other_kind} you cast{when} each have {gets}"
    )];
    if let (Some(alone), Some(then)) = (
        next_spell(one, benefit, duration).first(),
        next_spell(other, benefit, duration).first(),
    ) {
        found.push(format!("{alone}. {}", upper_first(then)));
    }
    found
}

/// "you gain protection from everything until your next turn", "players gain hexproof until end of turn".
fn players_gain(who: &Ref, keyword: &Keyword, duration: &Duration) -> Vec<String> {
    let subject = match who {
        Ref::You => "you gain",
        Ref::EachPlayer => "players gain",
        _ => return Vec::new(),
    };
    let quality = match keyword {
        Keyword::Protection(Selector(from)) if from.is_empty() => "protection from everything",
        Keyword::Hexproof => "hexproof",
        Keyword::Shroud => "shroud",
        _ => return Vec::new(),
    };
    let when = match duration {
        Duration::UntilEndOfTurn => "until end of turn",
        Duration::UntilYourNextTurn => "until your next turn",
        _ => return Vec::new(),
    };
    vec![format!("{subject} {quality} {when}")]
}

/// The sentences of one rule step, without a capital or a period; empty when these sentences do not say it.
fn rule_sentences(said: &Said, effect: &Effect) -> Vec<String> {
    let Effect::Rule { rule, duration } = effect else {
        return Vec::new();
    };
    match rule {
        GameRule::MustAttack(what) => forced(said, what, "attack", None, duration),
        GameRule::MustBlock(what) => forced(said, what, "block", None, duration),
        GameRule::MustAttackPlayers { who, players } => {
            let players = match players {
                Ref::You => "you",
                Ref::Triggering | Ref::TriggeringPlayer => "that player",
                _ => return Vec::new(),
            };
            forced(said, who, "attack", Some(players), duration)
        }
        GameRule::MustBlockAttacker { who, attacker } => {
            let attackers: &[&str] = match attacker {
                Ref::This => &["~", "it"],
                Ref::Triggering => &["it", "that creature"],
                Ref::Target(0) if said.named => &["it"],
                _ => return Vec::new(),
            };
            attackers
                .iter()
                .flat_map(|attacker| forced(said, who, "block", Some(attacker), duration))
                .collect()
        }
        GameRule::CantBeRegenerated(what) if *duration == Duration::UntilEndOfTurn => said
            .objects(what)
            .into_iter()
            .map(|(subject, _)| format!("{subject} can't be regenerated this turn"))
            .collect(),
        GameRule::NextSpell {
            who: Ref::You,
            what,
            benefit,
        } => next_spell(what, benefit, duration),
        GameRule::PlayersHave { who, keyword } => players_gain(who, keyword, duration),
        GameRule::Cant {
            who: Ref::EachPlayer,
            action:
                Prohibited::ActivateKind {
                    kind: ActivationKind::Every,
                    sources,
                },
        } if sources.0 == [Pred::Is(Ref::Target(0))] => silenced(said, duration),
        GameRule::MayCast(_) | GameRule::CantBeRegenerated(_) => Vec::new(),
        _ => static_sentences(said, rule, duration),
    }
}

/// "its activated abilities can't be activated this turn": no player activates an ability of the target for a while.
fn silenced(said: &Said, duration: &Duration) -> Vec<String> {
    let whose = if said.named {
        "its activated abilities".to_owned()
    } else {
        match said
            .target(|what| matches!(what, Targetable::Object(_)))
            .and_then(spec_text)
        {
            Some(target) => format!("activated abilities of {target}"),
            None => return Vec::new(),
        }
    };
    let text = format!("{whose} can't be activated");
    let mut found: Vec<String> = after_words(duration)
        .iter()
        .map(|after| format!("{text} {after}"))
        .collect();
    found.extend(
        before_words(duration)
            .iter()
            .map(|before| format!("{before}, {text}")),
    );
    found
}

/// "detain target creature an opponent controls", "detain each nonland permanent your opponents control": until your
/// next turn the permanents can't attack or block and their activated abilities can't be activated (CR 701.35a).
fn detained(said: &Said, held: &Effect, silenced: &Effect) -> Vec<String> {
    let (
        Effect::Continuous {
            affected,
            mods,
            duration: Duration::UntilYourNextTurn,
        },
        Effect::Rule {
            rule:
                GameRule::Cant {
                    who,
                    action:
                        Prohibited::ActivateKind {
                            kind: ActivationKind::Every,
                            sources,
                        },
                },
            duration: Duration::UntilYourNextTurn,
        },
    ) = (held, silenced)
    else {
        return Vec::new();
    };
    let combat = [Modification::CantAttack, Modification::CantBlock];
    if affected != who || !sources.0.is_empty() || mods.as_slice() != combat {
        return Vec::new();
    }
    let what = match affected {
        Ref::Target(0) if !said.named => said
            .target(|what| matches!(what, Targetable::Object(_)))
            .and_then(spec_text),
        Ref::Each(selector) => phrase_text(selector, Form::Each).map(|each| format!("each {each}")),
        _ => None,
    };
    what.map(|what| format!("detain {what}"))
        .into_iter()
        .collect()
}

/// The targets and steps of an ability that does something as it resolves.
fn steps(ability: &Ability) -> Option<(&[TargetSpec], &[Effect])> {
    match ability {
        Ability::Spell { targets, effects }
        | Ability::Triggered {
            targets, effects, ..
        }
        | Ability::Activated {
            targets, effects, ..
        } => Some((targets, effects)),
        _ => None,
    }
}

/// The first run of steps these sentences say (a rule, or the two steps of detain): the wordings of each and where the
/// run lies among the steps.
fn rule_run(said: &Said, effects: &[Effect]) -> Option<(Vec<Vec<String>>, Range<usize>)> {
    let mut units = Vec::new();
    let mut start = None;
    let mut at = 0;
    while at < effects.len() {
        let pair = match effects.get(at + 1) {
            Some(next) => {
                let mut pair = detained(said, &effects[at], next);
                pair.extend(next_spells(&effects[at], next));
                pair
            }
            None => Vec::new(),
        };
        let (unit, width) = if pair.is_empty() {
            (rule_sentences(said, &effects[at]), 1)
        } else {
            (pair, 2)
        };
        if unit.is_empty() {
            if start.is_some() {
                break;
            }
            at += 1;
            continue;
        }
        start.get_or_insert(at);
        units.push(unit);
        at += width;
    }
    Some((units, start?..at))
}

/// The sentences of the units in a row, each opening with a capital but the first, without the last period.
fn joined(units: &[Vec<String>]) -> Vec<String> {
    let mut rows = vec![String::new()];
    for unit in units {
        let mut next = Vec::new();
        for row in &rows {
            for sentence in unit {
                if next.len() >= RR1_ROWS {
                    break;
                }
                next.push(if row.is_empty() {
                    sentence.clone()
                } else {
                    format!("{row}. {}", upper_first(sentence))
                });
            }
        }
        rows = next;
    }
    rows
}

/// The ability with only these steps, and only the targets up to the last they name: the targets a later step names
/// first are said there.
pub(super) fn with_steps(ability: &Ability, kept: &[Effect]) -> Ability {
    let mut part = ability.clone();
    let text = serde_json::to_string(kept).unwrap_or_default();
    if let Ability::Spell { targets, effects }
    | Ability::Triggered {
        targets, effects, ..
    }
    | Ability::Activated {
        targets, effects, ..
    }
    | Ability::Loyalty {
        targets, effects, ..
    } = &mut part
    {
        let named = (0..targets.len())
            .rev()
            .find(|at| text.contains(&format!("{{\"Target\":{at}}}")))
            .map_or(0, |at| at + 1);
        targets.truncate(named);
        *effects = kept.to_vec();
    }
    part
}

/// Whether a step deals damage from the source of the ability.
fn dealt(steps: &[Effect]) -> bool {
    steps.iter().any(|step| {
        matches!(
            step,
            Effect::DealDamage {
                source: None | Some(Ref::This),
                ..
            }
        )
    })
}

/// The name the last step that chooses one object binds it to.
fn chosen(steps: &[Effect]) -> Option<&str> {
    steps.iter().rev().find_map(|step| match step {
        Effect::Choose { bind, count, .. } if count.is_one() => Some(bind.as_str()),
        _ => None,
    })
}

/// "Target creature gets -2/-0 until end of turn and attacks this turn if able.": the one rule about the target, or
/// about the source, after the one sentence whose subject that is, as the second half of that sentence.
fn and_joined(
    ability: &Ability,
    targets: &[TargetSpec],
    before: &[Effect],
    rules: &[String],
) -> Vec<String> {
    let spell = with_steps(
        &Ability::Spell {
            targets: targets.to_vec(),
            effects: Vec::new(),
        },
        before,
    );
    let target = targets
        .first()
        .and_then(spec_text)
        .map(|text| upper_first(&text));
    let mut found = Vec::new();
    for bare in written_variants(&spell).iter().take(RR1_TAKE) {
        let Some(bare) = bare.strip_suffix('.').filter(|bare| !bare.contains(". ")) else {
            continue;
        };
        for rule in rules {
            let rest = match (rule.split_once(' '), &target) {
                (Some(("it" | "they", rest)), Some(target))
                    if bare.starts_with(&format!("{target} ")) =>
                {
                    rest
                }
                (Some(("~", rest)), _) if bare.starts_with("~ ") => rest,
                _ => continue,
            };
            found.extend(with_effects(
                ability,
                &format!("{} and {rest}", lower_first(bare)),
            ));
        }
    }
    found
}

/// Adds the wordings of an ability with a run of rules these sentences say: the steps before it as written, the rules,
/// then the steps after it as a spell of their own writes them.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Some((targets, effects)) = steps(ability) else {
        return;
    };
    if !effects
        .iter()
        .any(|effect| matches!(effect, Effect::Rule { .. }))
    {
        return;
    }
    // Where the run lies does not depend on how the target is said, except for a subject only a pronoun says.
    let Some((_, run)) = [false, true].into_iter().find_map(|named| {
        let said = Said {
            targets,
            named,
            chosen: chosen(effects),
            dealt: dealt(effects),
        };
        rule_run(&said, effects)
    }) else {
        return;
    };
    let (before, after) = (&effects[..run.start], &effects[run.end..]);
    let named = serde_json::to_string(before).is_ok_and(|text| text.contains("{\"Target\":0}"));
    let said = Said {
        targets,
        named,
        chosen: chosen(before),
        dealt: dealt(before),
    };
    let Some((units, again)) = rule_run(&said, effects) else {
        return;
    };
    if again != run {
        return;
    }
    let tails: Vec<String> = if after.is_empty() {
        vec![String::new()]
    } else {
        // Steps after the rules name the targets first only when nothing before them names a target.
        let first = !serde_json::to_string(&effects[..run.end])
            .is_ok_and(|text| text.contains("{\"Target\":"));
        let spell = Ability::Spell {
            targets: if first { targets.to_vec() } else { Vec::new() },
            effects: after.to_vec(),
        };
        written_variants(&spell)
            .iter()
            .take(RR1_TAKE)
            .filter_map(|text| text.strip_suffix('.'))
            .flat_map(|text| {
                // The first step after the rules may also end their sentence: "... has cascade and you may planeswalk."
                let joined =
                    (!text.starts_with("Then ")).then(|| format!(" and {}", lower_first(text)));
                std::iter::once(format!(". {text}")).chain(joined)
            })
            .collect()
    };
    let heads: Vec<String> = if before.is_empty() {
        Vec::new()
    } else {
        written_variants(&with_steps(ability, before))
            .into_iter()
            .take(RR1_TAKE)
            .collect()
    };
    let mut found = Vec::new();
    for rules in joined(&units) {
        for tail in &tails {
            let sentence = format!("{rules}{tail}");
            if before.is_empty() {
                found.extend(with_effects(ability, &sentence));
            } else {
                found.extend(
                    heads
                        .iter()
                        .map(|head| format!("{head} {}.", upper_first(&sentence))),
                );
            }
        }
    }
    if let [unit] = units.as_slice()
        && after.is_empty()
        && !before.is_empty()
    {
        found.extend(and_joined(ability, targets, before, unit));
    }
    texts.add_new(found);
}
