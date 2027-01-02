//! Replacement effects whose steps name the event they replace (`ReplaceBy::Instead` with `Triggering`, `Dealer` and
//! `Amount::Triggering`): "If an opponent would gain life, that player loses that much life instead.", "All damage that
//! would be dealt to you is dealt to enchanted creature instead.", "If a creature an opponent controls would die,
//! instead exile it and ...", "If ~ would deal combat damage to a player, instead put that many +1/+1 counters on ~ and
//! that player mills that many cards."

use super::effects::IMPERATIVES;
use super::selectors::{Form, phrase_text};
use super::tokens::Reader;
use super::triggers::{subject, subject_text};
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::trigger::{ReplaceBy, ReplaceWhen};
use crate::value::{Amount, Cmp, Condition, CounterKind, StatKind};

/// A replacement of the battlefield with no condition.
fn w5d_ability(when: ReplaceWhen, effects: Vec<Effect>) -> Ability {
    Ability::Replacement {
        when,
        by: ReplaceBy::Instead(effects),
        condition: None,
        from: ZoneKind::Battlefield,
    }
}

/// Any of the shapes below.
pub(super) fn w5d_replaced(r: &mut Reader<'_>) -> Option<Ability> {
    r.attempt(w5d_life)
        .or_else(|| r.attempt(w5d_redirect))
        .or_else(|| r.attempt(w5d_dies))
        .or_else(|| r.attempt(w5d_combat_damage))
}

/// The player who would gain life, as "if ... would gain life" names them.
const W5D_GAINERS: [(&str, Ref); 2] = [
    ("an opponent", Ref::Opponents),
    ("a player", Ref::EachPlayer),
];

/// "If an opponent would gain life, that player loses that much life instead."
fn w5d_life(r: &mut Reader<'_>) -> Option<Ability> {
    r.word("if").then_some(())?;
    let who = W5D_GAINERS
        .iter()
        .find_map(|(text, who)| r.words(text).then(|| who.clone()))?;
    r.need("would gain life")?;
    r.punct(',').then_some(())?;
    r.need("that player loses that much life instead")?;
    Some(w5d_ability(
        ReplaceWhen::LifeGain {
            who,
            caused_own: false,
        },
        vec![Effect::LoseLife {
            who: Ref::Triggering,
            amount: Amount::Triggering,
        }],
    ))
}

/// "You and other permanents you control": you, and every permanent you control but the source.
fn w5d_you_and_yours() -> Ref {
    Ref::Union(vec![
        Ref::You,
        Ref::Each(Selector(vec![Pred::ControlledBy(Ref::You), Pred::Other])),
    ])
}

/// "All damage that would be dealt to you is dealt to enchanted creature instead." (also "to ~", and "to you and other
/// permanents you control").
fn w5d_redirect(r: &mut Reader<'_>) -> Option<Ability> {
    r.need("all damage that would be dealt to you")?;
    let hit = if r.words("and other permanents you control") {
        w5d_you_and_yours()
    } else {
        Ref::You
    };
    r.need("is dealt to")?;
    let to = if r.source() {
        Ref::This
    } else if r.words("equipped creature") {
        Ref::Attached
    } else {
        r.need("enchanted creature")?;
        Ref::Attached
    };
    r.word("instead").then_some(())?;
    Some(w5d_ability(
        ReplaceWhen::Damage {
            to: Some(hit),
            source: Selector::default(),
            combat: None,
        },
        vec![Effect::DealDamage {
            excess: None,
            unpreventable: false,
            source: Some(Ref::Dealer),
            to,
            amount: Amount::Triggering,
        }],
    ))
}

/// "If a creature an opponent controls would die, instead exile it and put ... on this creature." (also "that card"),
/// one more step after the exile.
fn w5d_dies(r: &mut Reader<'_>) -> Option<Ability> {
    r.word("if").then_some(())?;
    let what = subject(r)?;
    r.need("would die")?;
    r.punct(',').then_some(())?;
    r.need("instead exile")?;
    (r.word("it") || r.words("that card") || r.words("that creature")).then_some(())?;
    r.word("and").then_some(())?;
    // The step after the exile reads "that creature" as the one that would have died.
    r.it = Some(Ref::Triggering);
    let step = r.attempt(w5d_power_counters).or_else(|| {
        IMPERATIVES.iter().find_map(|template| {
            r.attempt(|r| match template(r)?.as_slice() {
                [step] => Some(step.clone()),
                _ => None,
            })
        })
    })?;
    Some(w5d_ability(
        ReplaceWhen::ZoneChange {
            what,
            from: Some(ZoneKind::Battlefield),
            to: Some(ZoneKind::Graveyard),
        },
        clbeside_exiled_then(step),
    ))
}

/// What the exiled card is called where the next step puts counters on it.
const CLBESIDE_EXILED: &str = "exiled";

/// The exile of what would have died, then `step`. Counters on "it" go on the card in exile: the creature is gone, and the
/// card is a new object (CR 400.7).
fn clbeside_exiled_then(step: Effect) -> Vec<Effect> {
    let on_it = matches!(
        &step,
        Effect::PutCounters {
            on: Ref::Triggering,
            ..
        }
    );
    let exile = Effect::Exile {
        what: Ref::Triggering,
        bind: on_it.then(|| CLBESIDE_EXILED.to_owned()),
        duration: None,
    };
    vec![exile, clbeside_on(step, &Ref::Triggering, &clbeside_it())]
}

/// The card `clbeside_exiled_then` names.
fn clbeside_it() -> Ref {
    Ref::Bound(CLBESIDE_EXILED.to_owned())
}

/// `step` with its counters put on `to` where it puts them on `from`; any other step as it is.
fn clbeside_on(step: Effect, from: &Ref, to: &Ref) -> Effect {
    match step {
        Effect::PutCounters {
            on,
            counter,
            count,
            by,
        } if on == *from => Effect::PutCounters {
            on: to.clone(),
            counter,
            count,
            by,
        },
        other => other,
    }
}

/// The counters of the creature's power put on the card.
fn w5d_power_step() -> Effect {
    Effect::PutCounters {
        on: Ref::This,
        counter: CounterKind::PlusOnePlusOne,
        count: Amount::Stat {
            of: Ref::Triggering,
            stat: StatKind::Power,
        },
        by: None,
    }
}

/// The wording of `w5d_power_step` after the exile.
const W5D_POWER_TEXT: &str = "put a number of +1/+1 counters equal to that creature's power on ~";

/// "put a number of +1/+1 counters equal to that creature's power on this creature"
fn w5d_power_counters(r: &mut Reader<'_>) -> Option<Effect> {
    r.need("put a number of")?;
    (super::counters::kind(r)? == CounterKind::PlusOnePlusOne).then_some(())?;
    r.need("counters equal to that creature's power on")?;
    r.source().then(w5d_power_step)
}

/// "If ~ would deal combat damage to a player, instead put that many +1/+1 counters on ~ and that player mills that
/// many cards."
fn w5d_combat_damage(r: &mut Reader<'_>) -> Option<Ability> {
    r.word("if").then_some(())?;
    r.source().then_some(())?;
    r.need("would deal combat damage to a player")?;
    r.punct(',').then_some(())?;
    r.need("instead put that many")?;
    (super::counters::kind(r)? == CounterKind::PlusOnePlusOne).then_some(())?;
    r.need("counters on")?;
    r.source().then_some(())?;
    r.need("and that player mills that many cards")?;
    Some(w5d_ability(
        ReplaceWhen::Damage {
            to: Some(Ref::EachPlayer),
            source: Selector::this(),
            combat: Some(true),
        },
        vec![
            Effect::PutCounters {
                on: Ref::This,
                counter: CounterKind::PlusOnePlusOne,
                count: Amount::Triggering,
                by: None,
            },
            Effect::Mill {
                who: Ref::Triggering,
                count: Amount::Triggering,
                bind: None,
            },
        ],
    ))
}

/// A step written alone, as the sentence of a spell writes it, without its capital and period.
fn w5d_step_texts(effect: &Effect) -> Vec<String> {
    if *effect == w5d_power_step() {
        return vec![W5D_POWER_TEXT.to_owned()];
    }
    super::render::variants(&Ability::Spell {
        targets: Vec::new(),
        effects: vec![effect.clone()],
    })
    .into_iter()
    .map(|text| {
        let text = text.strip_suffix('.').unwrap_or(&text);
        let mut chars = text.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_lowercase().chain(chars).collect()
        })
    })
    .collect()
}

/// The steps that happen instead, written as a spell would say them, lowercase and without the closing period; two
/// steps also as "A and B", each as its own sentence would say it ("exile ~ and your life total becomes 1").
fn ep27_steps_texts(steps: &[Effect]) -> Vec<String> {
    let lower = |text: String| {
        let text = text.strip_suffix('.').unwrap_or(&text);
        let mut chars = text.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_lowercase().chain(chars).collect::<String>()
        })
    };
    let mut found: Vec<String> = super::render::variants(&Ability::Spell {
        targets: Vec::new(),
        effects: steps.to_vec(),
    })
    .into_iter()
    .map(lower)
    .collect();
    if let [first, second] = steps {
        for one in ep27_step_texts(first) {
            for two in ep27_step_texts(second) {
                found.push(format!("{one} and {two}"));
            }
        }
    }
    found
}

/// One step as its own sentence would say it, lowercase; a life total set for you as "your life total becomes N".
fn ep27_step_texts(step: &Effect) -> Vec<String> {
    match step {
        Effect::SetLife {
            who: Ref::You,
            amount: Amount::Fixed(n),
        } => vec![format!("your life total becomes {n}")],
        Effect::SetLife {
            who: Ref::You,
            amount: Amount::StartingLife(Ref::You),
        } => vec!["your life total becomes equal to your starting life total".to_owned()],
        Effect::SetLife { .. } => Vec::new(),
        other => w5d_step_texts(other),
    }
}

/// `texts` when another writer wrote the ability, else what `w5d_replaced` reads, written back.
pub(super) fn w5d_or_sentences(texts: Vec<String>, ability: &Ability) -> Vec<String> {
    if texts.is_empty() {
        let found = w5d_sentences(ability);
        if found.is_empty() {
            super::w9c_replaced::w9c_sentences(ability)
        } else {
            found
        }
    } else {
        texts
    }
}

/// What `w5d_replaced` reads, written back; empty for any other ability.
pub(super) fn w5d_sentences(ability: &Ability) -> Vec<String> {
    let Ability::Replacement {
        when,
        by: ReplaceBy::Instead(effects),
        condition,
        from: ZoneKind::Battlefield,
    } = ability
    else {
        return Vec::new();
    };
    let texts = w5d_texts(when, effects).unwrap_or_default();
    match condition {
        None => texts,
        Some(held) if *held == clread22_untapped() && clread22_redirects(effects) => texts
            .iter()
            .flat_map(|text| {
                ["~", "this creature"].map(|this| format!("as long as {this} is untapped, {text}"))
            })
            .collect(),
        Some(_) => Vec::new(),
    }
}

/// "~ is untapped", as a condition on the source counts it.
fn clread22_untapped() -> Condition {
    Condition::Compare {
        left: Amount::Count(Selector(vec![Pred::This, Pred::Untapped])),
        op: Cmp::Ge,
        right: Amount::Fixed(1),
    }
}

/// Whether the steps deal the same damage to another object or player and do nothing else.
fn clread22_redirects(effects: &[Effect]) -> bool {
    matches!(
        effects,
        [Effect::DealDamage {
            source: Some(Ref::Dealer),
            amount: Amount::Triggering,
            unpreventable: false,
            excess: None,
            ..
        }]
    )
}

/// "all combat damage that would be dealt to you by unblocked creatures is dealt to ~ instead": the damage that would
/// be dealt to you, to you and your other permanents or to the creature the source is attached to, all of it or what
/// a group of sources deals; `None` for any other target of either half.
fn clread22_redirect_texts(
    hit: &Ref,
    source: &Selector,
    combat: Option<bool>,
    to: &Ref,
) -> Option<Vec<String>> {
    let hosts = ["enchanted creature", "equipped creature"];
    let pairs: Vec<(&str, &str)> = match (hit, to) {
        (Ref::Attached, Ref::ControllerOf(whose)) if **whose == Ref::Attached => {
            hosts.map(|host| (host, "its controller")).to_vec()
        }
        (_, Ref::This | Ref::Attached) => {
            let hit = match hit {
                Ref::You => "you",
                _ if *hit == w5d_you_and_yours() => "you and other permanents you control",
                _ => return None,
            };
            let to = if *to == Ref::This {
                ["~", "this creature"]
            } else {
                hosts
            };
            to.map(|to| (hit, to)).to_vec()
        }
        _ => return None,
    };
    let kind = match combat {
        None => "",
        Some(true) => "combat ",
        Some(false) => "noncombat ",
    };
    let by = if source.is_empty() {
        String::new()
    } else {
        format!(" by {}", phrase_text(source, Form::All)?)
    };
    Some(
        pairs
            .iter()
            .map(|(hit, to)| {
                format!(
                    "all {kind}damage that would be dealt to {hit}{by} is dealt to {to} instead"
                )
            })
            .collect(),
    )
}

fn w5d_texts(when: &ReplaceWhen, effects: &[Effect]) -> Option<Vec<String>> {
    Some(match (when, effects) {
        // "If you would lose the game, instead exile ~ and your life total becomes 1."
        (ReplaceWhen::LoseGame { who: Ref::You }, steps) if !steps.is_empty() => {
            ep27_steps_texts(steps)
                .into_iter()
                .map(|steps| format!("if you would lose the game, instead {steps}"))
                .collect()
        }
        (
            ReplaceWhen::LifeGain {
            who,
            caused_own: false,
        },
            [Effect::LoseLife {
                who: Ref::Triggering,
                amount: Amount::Triggering,
            }],
        ) => {
            let (text, _) = W5D_GAINERS.iter().find(|(_, gainer)| gainer == who)?;
            vec![format!("if {text} would gain life, that player loses that much life instead")]
        }
        (
            ReplaceWhen::Damage {
                to: Some(hit),
                source,
                combat,
            },
            [Effect::DealDamage { to, .. }],
        ) if clread22_redirects(effects) => clread22_redirect_texts(hit, source, *combat, to)?,
        (
            ReplaceWhen::ZoneChange {
                what,
                from: Some(ZoneKind::Battlefield),
                to: Some(ZoneKind::Graveyard),
            },
            [Effect::Exile {
                what: Ref::Triggering,
                duration: None,
                ..
            }, step],
        ) => {
            let step = &clbeside_on(step.clone(), &clbeside_it(), &Ref::Triggering);
            (effects == clbeside_exiled_then(step.clone())).then_some(())?;
            let subject = subject_text(what)?;
            let mut texts = Vec::new();
            for it in ["it", "that card"] {
                for step in w5d_step_texts(step) {
                    texts.push(format!("if {subject} would die, instead exile {it} and {step}"));
                }
            }
            texts
        }
        (
            ReplaceWhen::Damage {
                to: Some(Ref::EachPlayer),
                source,
                combat: Some(true),
            },
            [Effect::PutCounters {
                on: Ref::This,
                counter: CounterKind::PlusOnePlusOne,
                count: Amount::Triggering, by: None }, Effect::Mill {
                who: Ref::Triggering,
                count: Amount::Triggering, ..
            }],
        ) if *source == Selector::this() => vec![
            "if ~ would deal combat damage to a player, instead put that many +1/+1 counters on ~ and that player mills that many cards"
                .to_owned(),
        ],
        _ => return None,
    })
}
