//! gn1j writer composition: steps that each write alone write together as the sentences of the steps before the last
//! and the last step's own sentence, with its target named again by a pronoun ("Untap it.", "They each get +2/+2").

use crate::seek::Seek as _;
use serde_json::{Value, json};

use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::TargetSpec;

/// The most wordings taken of each part; twice as many before a conditional last step.
const GN1J_TAKE: usize = 12;

/// The most wordings of the last step taken.
const GN1J_LAST: usize = 4;
/// The most wordings composed (twice as many with a conditional last step): each step of a long list composes again.
const GN1J_MOST: usize = 64;
/// The most steps composed: a longer list is no sentence of steps that each write alone.
const GN1J_STEPS: usize = 4;

/// The targets and steps of an ability with steps.
fn gn1j_steps(ability: &Ability) -> Option<(&[TargetSpec], &[Effect])> {
    match ability {
        Ability::Spell { targets, effects }
        | Ability::Triggered {
            targets, effects, ..
        }
        | Ability::Activated {
            targets, effects, ..
        }
        | Ability::Loyalty {
            targets, effects, ..
        } => Some((targets, effects)),
        _ => None,
    }
}

/// The words of the one target, in lower case ("target artifact or creature", "up to two target creatures"), from the
/// wording of a step that names only it.
fn gn1j_target_phrase(
    targets: &[TargetSpec],
    written: fn(&Ability) -> Vec<String>,
) -> Option<String> {
    let probes: [(Value, &str, &str); 2] = [
        (
            json!({ "Untap": { "what": { "Target": 0 } } }),
            "Untap ",
            ".",
        ),
        (
            json!({ "LoseLife": { "amount": 1, "who": { "Target": 0 } } }),
            "",
            " loses 1 life.",
        ),
    ];
    probes.into_iter().find_map(|(step, before, after)| {
        let step: Effect = serde_json::from_value(step).ok()?;
        let probe = Ability::Spell {
            targets: targets.to_vec(),
            effects: vec![step],
        };
        written(&probe).into_iter().find_map(|text| {
            let phrase = text.strip_prefix(before)?.strip_suffix(after)?;
            phrase
                .contains("target")
                .then(|| super::r5516_reflexive::r5516_lower_first(phrase))
        })
    })
}

/// The text with its first letter in upper case.
fn gn1j_upper_first(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_default(|first| first.to_uppercase().chain(chars).collect())
}

/// The wordings of a later step's sentence with the target's words said again by a pronoun or "that"/"those" and its
/// noun; none when it does not name the target.
fn gn1j_said_again(sentence: &str, phrase: &str, entered: bool) -> Vec<String> {
    let upper = gn1j_upper_first(phrase);
    if !sentence.contains(phrase) && !sentence.contains(&upper)
        // The Oracle says "your" of a target you control, which the sentence alone cannot.
        || (phrase.ends_with(" you control") && sentence.contains("its controller's "))
    {
        return Vec::new();
    }
    let noun = gn1j_noun(phrase);
    let plural = noun.ends_with('s') && !phrase.starts_with("target ");
    let mut pronouns: Vec<(String, String)> = if plural {
        vec![
            ("them".to_owned(), "they".to_owned()),
            (format!("those {noun}"), format!("those {noun}")),
        ]
    } else {
        vec![
            ("it".to_owned(), "it".to_owned()),
            (format!("that {noun}"), format!("that {noun}")),
        ]
    };
    if let Some(permanent) = gn1j_permanent(noun) {
        let words = if plural {
            format!("those {permanent}")
        } else {
            format!("that {permanent}")
        };
        pronouns.push((words.clone(), words));
    }
    // A target card is also "that card" or "that permanent card" (Court of Ardenvale, Shepherd of the Clouds).
    if !plural && phrase.contains(" card") {
        for words in ["that card".to_owned(), format!("that {noun} card")] {
            pronouns.push((words.clone(), words));
        }
        // A card an earlier step put onto the battlefield is "that permanent" (Okiba Salvage).
        if entered {
            pronouns.push(("that permanent".to_owned(), "that permanent".to_owned()));
        }
    }
    let mut said: Vec<String> = pronouns
        .into_iter()
        .map(|(object, subject)| {
            sentence
                .swap_all(&upper, &gn1j_upper_first(&subject))
                .swap_all(&format!(", {phrase}"), &format!(", {subject}"))
                .replace(phrase, &object)
        })
        // A subject that keeps a capital after a comma, or a doubled "each", is not English.
        .filter(|text| {
            !text.contains("each each")
                && ![", It ", ", That ", ", They ", ", Those "]
                    .iter()
                    .any(|capital| text.contains(capital))
        })
        .collect();
    if plural {
        said.extend(super::gn1j_join::gn1j_each_of_them(sentence, &upper));
    }
    said
}

/// Adds the wordings of an ability with two or more steps and at most one target that no other writer words: those
/// of all steps but the last, then the last step's sentence as a spell with the same target, naming it again.
pub(super) fn gn1j_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if !texts.is_empty() || !super::written_memo::may_join() {
        return;
    }
    super::written_memo::as_parts(|| gn1j_join(ability, written, texts));
}

/// [`gn1j_wordings`] as one join of parts.
fn gn1j_join(ability: &Ability, written: fn(&Ability) -> Vec<String>, texts: &mut Vec<String>) {
    let Some((targets, effects)) = gn1j_steps(ability) else {
        return;
    };
    let Some((last, before)) = effects.split_last() else {
        return;
    };
    if before.is_empty() || before.len() >= GN1J_STEPS || targets.len() > 1 {
        return;
    }
    // A pronoun is the target only when the steps before name no other object ("tap ~ and target creature").
    if serde_json::to_string(before).is_ok_and(|text| text.contains("\"This\"")) {
        return;
    }
    // A step under the opposite condition of the last is the step the last replaces ("... instead").
    let replaced = super::gn1jb_steps::gn1jb_replaced(before, last);
    // Two conditions that are not opposite are one sentence of two conditional predicates, which this does not word.
    let both = matches!(
        (before.last(), last),
        (Some(Effect::If { .. }), Effect::If { .. })
    );
    super::gn1jb_steps::gn1jb_merged_wordings(ability, (before, last), written, texts);
    let before = replaced.as_deref().unwrap_or(before);
    if before.is_empty() || (both && replaced.is_none()) {
        return;
    }
    let (last, rider) = super::gn1jb_steps::gn1jb_unregenerated(last);
    let conditional = matches!(last, Effect::If { .. });
    let cards = serde_json::to_string(targets).is_ok_and(|text| text.contains("\"In\""));
    let alone = |targets: &[TargetSpec]| {
        let spell = Ability::Spell {
            targets: targets.to_vec(),
            effects: vec![last.clone()],
        };
        let wordings = written(&spell);
        if replaced.is_some() {
            super::gn1jb_steps::gn1jb_instead(&super::gn1jb_steps::gn1jb_conditional(
                wordings, cards,
            ))
        } else if conditional {
            super::gn1jb_steps::gn1jb_conditional(wordings, cards)
        } else {
            wordings.into_iter().take(GN1J_LAST).collect()
        }
    };
    let mut lasts = alone(targets);
    if lasts.is_empty() && !targets.is_empty() {
        lasts = alone(&[]);
    }
    super::gn1jb_steps::gn1jb_add_rider(&mut lasts, rider);
    // The last step alone is the cheaper part: an ability whose last step does not write stops here.
    if lasts.is_empty() {
        return;
    }
    let Some(head) = super::r5516_reflexive::r5516_with_steps(ability, before) else {
        return;
    };
    let mut heads: Vec<String> = written(&head)
        .into_iter()
        .take(GN1J_TAKE * if conditional { 2 } else { 1 })
        .collect();
    if heads.is_empty() {
        return;
    }
    // Only a last step that names the one target again is composed: the others are a writer's own join.
    let Some(phrase) = gn1j_target_phrase(targets, written) else {
        return;
    };
    let mut seen = std::collections::HashSet::new();
    heads.retain(|head| seen.insert(head.clone()));
    // A capital after a leading duration is not a sentence the card prints.
    heads.retain(|head| {
        !head
            .strip_prefix("Until end of turn, ")
            .is_some_and(|rest| rest.starts_with(char::is_uppercase))
    });
    // The cost of an activated ability comes first: nothing is said before it.
    if matches!(ability, Ability::Activated { .. } | Ability::Loyalty { .. }) {
        heads.retain(|head| !head.starts_with("Until "));
    }
    let noun = gn1j_noun(&phrase);
    let mut nouns = vec![noun];
    nouns.extend(gn1j_permanent(noun));
    let named: Vec<String> = nouns
        .iter()
        .flat_map(|noun| gn1j_named_again(&heads, noun))
        .collect();
    heads.splice(0..0, named);
    let subjects = super::gn1j_join::gn1j_subjects(&phrase, &nouns);
    for head in &heads {
        for sentence in &lasts {
            let mut again = gn1j_said_again(sentence, &phrase, gn1j_entered(before));
            if conditional && replaced.is_none() {
                let then = super::gn1jb_steps::gn1jb_then(&again);
                again.extend(then);
            }
            let joined = super::gn1j_join::gn1j_joins(head, sentence, &again, &subjects);
            let apart = again.iter().map(|sentence| format!("{head} {sentence}"));
            for text in apart.chain(joined) {
                if texts.len() >= GN1J_MOST * if conditional { 2 } else { 1 } {
                    return;
                }
                if !texts.contains(&text) {
                    texts.push(text);
                }
            }
        }
    }
}

/// The words that name the target again after "that" or "those": its types, without the words before "target", the
/// qualities in front of them and who controls it ("target untapped creature you control" is "creature").
fn gn1j_noun(phrase: &str) -> &str {
    let mut noun = phrase
        .rsplit_once("target ")
        .map_or(phrase, |(_, noun)| noun);
    for quality in [
        "attacking or blocking ",
        "untapped ",
        "tapped ",
        "attacking ",
        "blocking ",
        "nontoken ",
        "other ",
    ] {
        noun = noun.strip_prefix(quality).unwrap_or(noun);
    }
    // "target nonblack creature" is "that creature" again.
    if noun.starts_with("non")
        && let Some((_, rest)) = noun.split_once(' ')
    {
        noun = rest;
    }
    let ends = [
        " you ",
        " an opponent ",
        " your ",
        " with ",
        " that ",
        " target",
        " card",
        " spell",
    ];
    let end = ends.iter().filter_map(|end| noun.find(end)).min();
    end.map_or(noun, |end| &noun[..end])
}

/// "permanent" for a noun that lists only permanent types ("artifact or creature"): the Oracle says "that permanent".
pub(super) fn gn1j_permanent(noun: &str) -> Option<&'static str> {
    const TYPES: [&str; 6] = [
        "artifact",
        "creature",
        "enchantment",
        "land",
        "planeswalker",
        "battle",
    ];
    let words: Vec<&str> = noun
        .split([',', ' '])
        .filter(|word| !word.is_empty() && *word != "or")
        // A Vehicle is an artifact: "that permanent" (Okiba Salvage).
        .map(|word| if word == "Vehicle" { "artifact" } else { word })
        .collect();
    let plural = |word: &str| {
        word.strip_suffix('s')
            .is_some_and(|word| TYPES.contains(&word))
    };
    if words.len() < 2 {
        None
    } else if words.iter().all(|word| TYPES.contains(word)) {
        Some("permanent")
    } else if words.iter().all(|word| plural(word)) {
        Some("permanents")
    } else {
        None
    }
}

/// The wordings with the target said again by "that" and its noun where a later sentence says "it" or "them".
fn gn1j_named_again(heads: &[String], noun: &str) -> Vec<String> {
    let mut named = Vec::new();
    for head in heads {
        let Some((first, rest)) = head.cut_once(". ") else {
            continue;
        };
        let rest = rest
            .swap_all(" it.", &format!(" that {noun}."))
            .swap_all(" them.", &format!(" those {noun}."));
        let text = format!("{first}. {rest}");
        if text != *head && !heads.contains(&text) && !named.contains(&text) {
            named.push(text);
        }
    }
    named
}

/// Whether a step put the one target onto the battlefield: the card is "that permanent" after it.
fn gn1j_entered(before: &[Effect]) -> bool {
    before.iter().any(|step| {
        matches!(
            step,
            Effect::Move {
                what: crate::refs::Ref::Target(0),
                to: crate::effect::Destination::Battlefield { .. },
                ..
            }
        )
    })
}
