//! gn1js conditions on one object inside an effect: every shape that says the card, the one target, the object of the
//! trigger or the paid cost is of a kind ("If this creature is a Warrior, ...", "If that land is an Island, ...", "If
//! the sacrificed creature was a Human, ..."), and the qualities no object phrase words: "it's renowned", "it has
//! flying", "it was kicked", "it has three or more +1/+1 counters on it", "there are no depletion counters on this land".

use super::amounts::{count_word, stat_name};
use super::counters;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Pred, Ref, Selector};
use crate::value::{Amount, Cmp, Condition, StatKind};

/// The nouns of a subject named by its kind: "this creature", "that land".
const GN1JS_NOUNS: [&str; 10] = [
    "creature",
    "permanent",
    "land",
    "artifact",
    "enchantment",
    "planeswalker",
    "card",
    "spell",
    "Aura",
    "Equipment",
];

/// What a paid cost's object is called: "the sacrificed creature", "the discarded card" (not "the exiled card", which
/// may be another ability's, CR 607).
const GN1JS_PAID: [&str; 8] = [
    "the sacrificed creature",
    "the sacrificed permanent",
    "the sacrificed artifact",
    "the sacrificed land",
    "the sacrificed enchantment",
    "the discarded card",
    "the revealed card",
    "the returned creature",
];

/// Whether a count of one object compared this way says it is of the kind (`Some(true)`) or is not (`Some(false)`).
fn gn1js_held(op: Cmp, number: i32) -> Option<bool> {
    match (op, number) {
        (Cmp::Ge | Cmp::Eq, 1) | (Cmp::Gt, 0) => Some(true),
        (Cmp::Eq | Cmp::Le, 0) | (Cmp::Lt, 1) => Some(false),
        _ => None,
    }
}

/// The one object a condition asks about, its kind and whether it must be of it, whatever shape says it: a count of the
/// object (`CountOf`), a match, a count of the card itself on the battlefield, a count among the object
/// (`Amount::CountOf`), or the opposite of one. A kind of one quality denied ("not kicked") of the card or the object of
/// the trigger is the quality not held.
pub(super) fn gn1js_one(condition: &Condition) -> Option<(Ref, Selector, bool)> {
    let (subject, selector, held) = match condition {
        Condition::Not(inner) => {
            let (subject, selector, held) = gn1js_one(inner)?;
            return Some((subject, selector, !held));
        }
        Condition::CountOf {
            subject,
            selector,
            op,
            right: Amount::Fixed(number),
        } => (subject.clone(), selector.clone(), gn1js_held(*op, *number)?),
        Condition::Matches { subject, selector } => (subject.clone(), selector.clone(), true),
        Condition::Compare {
            left: Amount::Count(Selector(preds)),
            op,
            right: Amount::Fixed(number),
        } => {
            let (Pred::This, rest) = preds.split_first()? else {
                return None;
            };
            (
                Ref::This,
                Selector(rest.to_vec()),
                gn1js_held(*op, *number)?,
            )
        }
        Condition::Compare {
            left: Amount::CountOf { of, filter },
            op,
            right: Amount::Fixed(number),
        } => (of.clone(), filter.clone(), gn1js_held(*op, *number)?),
        _ => return None,
    };
    if selector.0.is_empty() {
        return None;
    }
    // Only of one object is "some of them are not" the same as "none of them is".
    match (selector.0.as_slice(), &subject) {
        ([Pred::Not(inner)], Ref::This | Ref::Triggering) => {
            Some((subject, Selector(vec![(**inner).clone()]), !held))
        }
        _ => Some((subject, selector, held)),
    }
}

/// The words of a subject named by `subject`: "~" and "this creature" for the card, "it" and "that land" for the one
/// target or the object of the trigger, "the sacrificed creature" for the object of a paid cost.
pub(super) fn gn1js_subjects(subject: &Ref) -> Vec<String> {
    match subject {
        Ref::This => ["~", "it"]
            .into_iter()
            .map(str::to_owned)
            .chain(GN1JS_NOUNS.iter().map(|noun| format!("this {noun}")))
            .collect(),
        Ref::Target(0) | Ref::Triggering => std::iter::once("it".to_owned())
            .chain(GN1JS_NOUNS.iter().map(|noun| format!("that {noun}")))
            .collect(),
        Ref::Paid => GN1JS_PAID.iter().map(|text| (*text).to_owned()).collect(),
        Ref::Bound(name) => {
            let mut words = vec!["it".to_owned(), "that card".to_owned()];
            if let Some(verb) = gn1js_bound_verb(name) {
                words.push(format!("the {verb} card"));
            }
            words
        }
        _ => Vec::new(),
    }
}

/// What an earlier step did to the objects it named, as "this way" says it: "milled" for a name the translator gives a
/// mill ("milled", "milled2"); none for a name of no such step.
fn gn1js_bound_verb(name: &str) -> Option<&'static str> {
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    [
        "milled",
        "exiled",
        "discarded",
        "revealed",
        "sacrificed",
        "destroyed",
    ]
    .into_iter()
    .find(|verb| *verb == stem)
}

/// The subject's possessive: "its", "~'s", "that spell's".
fn gn1js_possessive(subject: &str) -> String {
    match subject {
        "it" => "its".to_owned(),
        other => format!("{other}'s"),
    }
}

/// The name of an alternative cost a permanent or spell is asked about: "its warp cost", "its spectacle cost was paid".
fn gn1js_way(way: crate::value::CastWay) -> Option<&'static str> {
    use crate::value::CastWay;
    Some(match way {
        CastWay::Warp => "warp",
        CastWay::Spectacle => "spectacle",
        CastWay::Sneak => "sneak",
        CastWay::Prowl => "prowl",
        CastWay::Emerge => "emerge",
        CastWay::Mayhem => "mayhem",
        CastWay::Freerunning => "freerunning",
        CastWay::Madness => "madness",
        CastWay::Dash => "dash",
        CastWay::Blitz => "blitz",
        CastWay::Surge => "surge",
        CastWay::Evoke => "evoke",
        _ => return None,
    })
}

/// "three or more", "exactly four", "fewer than four", "four or fewer": a number of counters compared.
fn gn1js_counted(op: Cmp, number: u32) -> Option<String> {
    let word = count_word(number)?;
    Some(match op {
        Cmp::Ge => format!("{word} or more"),
        Cmp::Eq => format!("exactly {word}"),
        Cmp::Lt => format!("fewer than {word}"),
        Cmp::Le => format!("{word} or fewer"),
        Cmp::Gt | Cmp::Ne => return None,
    })
}

/// "N or greater", "N or less", "less than or equal to the number of ...": a characteristic compared with an amount.
fn gn1js_compared(op: Cmp, to: &Amount) -> Vec<String> {
    if let Amount::Fixed(number) = to {
        return match op {
            Cmp::Ge => vec![format!("{number} or greater")],
            Cmp::Le => vec![format!("{number} or less")],
            Cmp::Eq => vec![format!("exactly {number}"), number.to_string()],
            Cmp::Gt => vec![format!("greater than {number}")],
            Cmp::Lt => vec![format!("less than {number}")],
            Cmp::Ne => Vec::new(),
        };
    }
    let words = match op {
        Cmp::Le => "less than or equal to",
        Cmp::Ge => "greater than or equal to",
        Cmp::Lt => "less than",
        Cmp::Gt => "greater than",
        Cmp::Eq => "equal to",
        Cmp::Ne => return Vec::new(),
    };
    super::defining::value_texts(to)
        .into_iter()
        .map(|amount| format!("{words} {amount}"))
        .collect()
}

/// The wordings after a subject of one quality no object phrase words, held or not: "is renowned", "has flying", "was
/// kicked", "has no oil counters on it"; with `possessive` the forms that open with the subject's possessive ("its mana
/// value is 4 or less", "its spectacle cost was paid") and with `on` those that name it after "on" ("there are no
/// depletion counters on this land"), each with `{}` where the subject goes.
fn gn1js_quality(pred: &Pred, held: bool) -> Vec<String> {
    let both = |present: &str, past: &str| -> Vec<String> {
        vec![format!("{{}} {present}"), format!("{{}} {past}")]
    };
    match (pred, held) {
        (Pred::Renowned, true) => both("is renowned", "was renowned"),
        (Pred::Renowned, false) => both("isn't renowned", "wasn't renowned"),
        (Pred::Monstrous, true) => both("is monstrous", "was monstrous"),
        (Pred::Suspected, true) => both("is suspected", "was suspected"),
        (Pred::Attacking, true) => both("is attacking", "was attacking"),
        (Pred::Attacking, false) => both("isn't attacking", "wasn't attacking"),
        (Pred::Blocking, true) => both("is blocking", "was blocking"),
        (Pred::Blocking, false) => both("isn't blocking", "wasn't blocking"),
        (Pred::Tapped, true) => both("is tapped", "was tapped"),
        (Pred::Untapped, true) => both("is untapped", "was untapped"),
        (Pred::Kicked, true) => vec!["{} was kicked".to_owned()],
        (Pred::Kicked, false) => vec!["{} wasn't kicked".to_owned()],
        (Pred::Token, true) => both("is a token", "was a token"),
        (Pred::Token, false) => both("isn't a token", "wasn't a token"),
        (Pred::HasAttached(Selector(kind)), true) => match kind.as_slice() {
            [Pred::Subtype(subtype)] if subtype.0 == "Equipment" => {
                both("is equipped", "was equipped")
            }
            [Pred::Subtype(subtype)] if subtype.0 == "Aura" => {
                both("is enchanted", "was enchanted")
            }
            _ => Vec::new(),
        },
        (Pred::HasKeyword(keyword), true) => super::selectors::keyword_text(keyword)
            .map_or_else(Vec::new, |text| {
                both(&format!("has {text}"), &format!("had {text}"))
            }),
        (Pred::HasKeyword(keyword), false) => {
            super::selectors::keyword_text(keyword).map_or_else(Vec::new, |text| {
                both(
                    &format!("doesn't have {text}"),
                    &format!("didn't have {text}"),
                )
            })
        }
        (Pred::HasKeywordNamed(name), true) => {
            let text = name.to_lowercase();
            both(&format!("has {text}"), &format!("had {text}"))
        }
        (Pred::HasCounter(counter), true) => {
            counters::kind_text(counter).map_or_else(Vec::new, |kind| {
                let article = super::triggers::article(kind);
                vec![
                    format!("{{}} has {article} {kind} counter on it"),
                    format!("{{}} has one or more {kind} counters on it"),
                    format!("there is {article} {kind} counter on {{}}"),
                ]
            })
        }
        (Pred::HasCounter(counter), false) => {
            counters::kind_text(counter).map_or_else(Vec::new, |kind| {
                vec![
                    format!("{{}} has no {kind} counters on it"),
                    format!("there are no {kind} counters on {{}}"),
                ]
            })
        }
        (Pred::CounterCount { kind, op, to }, true) => {
            let (Some(kind), Some(counted)) = (counters::kind_text(kind), gn1js_counted(*op, *to))
            else {
                return Vec::new();
            };
            let plural = if *to == 1 && *op == Cmp::Eq {
                "counter"
            } else {
                "counters"
            };
            vec![
                format!("{{}} has {counted} {kind} {plural} on it"),
                format!("there are {counted} {kind} {plural} on {{}}"),
            ]
        }
        (Pred::CastWith(way), true) => {
            let Some(way) = gn1js_way(*way) else {
                return Vec::new();
            };
            vec![
                format!("{{}} was cast for its {way} cost"),
                format!("{{'}} {way} cost was paid"),
            ]
        }
        (Pred::Compare { stat, op, to }, true) => gn1js_stat(*stat, *op, to),
        _ => Vec::new(),
    }
}

/// "its mana value is 4 or less", "it has mana value 5 or greater", "its power is less than or equal to the number of
/// Soldiers on the battlefield": a characteristic of the subject compared.
fn gn1js_stat(stat: StatKind, op: Cmp, to: &Amount) -> Vec<String> {
    let Some(name) = stat_name(stat) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for compared in gn1js_compared(op, to) {
        for verb in ["is", "was"] {
            out.push(format!("{{'}} {name} {verb} {compared}"));
        }
        if matches!(to, Amount::Fixed(_)) {
            out.push(format!("{{}} has {name} {compared}"));
        }
    }
    out
}

/// The wordings of a condition on one object of one quality that no object phrase words, with the subjects it may be
/// named by: a kind of the object's own type with the quality ("attacking creature") is the quality alone after "it",
/// "~" or the type's own noun ("that creature is attacking").
pub(super) fn gn1js_texts(condition: &Condition) -> Vec<String> {
    let Some((subject, Selector(preds), held)) = gn1js_one(condition) else {
        return Vec::new();
    };
    if matches!(subject, Ref::Bound(_)) {
        return Vec::new();
    }
    let subjects = gn1js_subjects(&subject);
    let (quality, noun) = match preds.as_slice() {
        [quality] => (quality, None),
        [Pred::Type(kind), quality] => (quality, Some(format!("{kind:?}").to_lowercase())),
        _ => return Vec::new(),
    };
    let forms = gn1js_quality(quality, held);
    let mut out = Vec::new();
    for subject in &subjects {
        if let Some(noun) = &noun {
            let own = subject
                .rsplit(' ')
                .next()
                .is_some_and(|last| last.eq_ignore_ascii_case(noun));
            if !(own || subject == "it" || subject == "~") {
                continue;
            }
        }
        for form in &forms {
            let text = form
                .replace("{'}", &gn1js_possessive(subject))
                .replace("{}", subject);
            if let Some(rest) = text.strip_prefix("it is ") {
                out.push(format!("it's {rest}"));
            }
            out.push(text);
        }
    }
    out
}

/// Whether a wording names the one target by a noun its spec is not ("that land" of a target creature); `r6d_kind`
/// keeps a wording of the target only when the spec is one object.
fn gn1js_fits(text: &str, targets: &[crate::refs::TargetSpec]) -> bool {
    let probe = Condition::CountOf {
        subject: Ref::Target(0),
        selector: Selector(vec![Pred::Tapped]),
        op: Cmp::Ge,
        right: Amount::Fixed(1),
    };
    let kept = super::r6d_kind::texts(&probe, targets).unwrap_or_default();
    match text
        .strip_prefix("that ")
        .and_then(|rest| rest.split([' ', '\'']).next())
    {
        Some(noun) => kept
            .iter()
            .any(|kept| kept.starts_with(&format!("that {noun} "))),
        None => !kept.is_empty(),
    }
}

/// The wordings this pack adds to a condition, whatever the targets: the kind of its one object in any of its shapes
/// and the qualities no object phrase words.
pub(super) fn gn1js_more(condition: &Condition) -> Vec<String> {
    let mut out = Vec::new();
    let mut kinds = super::r6d_kind::all_texts(condition);
    let one = gn1js_one(condition);
    // The objects an earlier step named are counted, never "it": the step may name more than one.
    if let Some((Ref::Bound(name), selector, true)) = &one {
        return gn1js_bound_texts(name, selector);
    }
    if kinds.is_empty()
        && let Some((subject, selector, held)) = &one
        && matches!(
            subject,
            Ref::This | Ref::Target(0) | Ref::Triggering | Ref::Paid
        )
    {
        out = super::r6d_kind::kind_texts(subject, selector, *held);
        kinds.clone_from(&out);
    }
    // After a sentence that names ~, the card is "it" ("If it's an Aura, ...").
    if one.is_some_and(|(subject, ..)| subject == Ref::This) {
        for text in &kinds {
            if let Some(rest) = text.strip_prefix("~ ") {
                out.push(format!("it {rest}"));
                out.extend(rest.strip_prefix("is ").map(|rest| format!("it's {rest}")));
            }
        }
    }
    out.extend(gn1js_texts(condition));
    out.extend(super::gn1js_states::gn1js_state_texts(condition));
    out
}

/// The wordings of a count of the objects an earlier step named, in the same order for every kind so that one
/// wording of an ability says each such condition alike: "a land card was milled this way", "a land card is milled
/// this way", then "at least one ..."; none for a kind no noun names or a name of no known step.
fn gn1js_bound_texts(name: &str, selector: &Selector) -> Vec<String> {
    let kind_only = selector.0.iter().all(|pred| {
        let pred = match pred {
            Pred::Not(inner) => inner.as_ref(),
            other => other,
        };
        matches!(
            pred,
            Pred::Type(_) | Pred::Subtype(_) | Pred::Supertype(_) | Pred::Color(_)
        )
    });
    let (Some(verb), true) = (gn1js_bound_verb(name), kind_only) else {
        return Vec::new();
    };
    let Some(phrase) = super::selectors::phrase_text(selector, super::selectors::Form::Subject)
    else {
        return Vec::new();
    };
    let noun = phrase.strip_suffix(" permanent").unwrap_or(&phrase);
    let named = if matches!(verb, "sacrificed" | "destroyed") || noun.ends_with(" card") {
        noun.to_owned()
    } else {
        format!("{noun} card")
    };
    let article = super::triggers::article(&named);
    let mut out = Vec::new();
    for many in [article, "at least one"] {
        for tense in ["was", "is"] {
            out.push(format!("{many} {named} {tense} {verb} this way"));
        }
    }
    out
}

/// The wordings of an `If`'s condition with the targets of its ability: those of `r6d_kind` or `conditional`, then
/// this pack's (a wording that names the one target only when the target spec fits it).
pub(super) fn gn1js_if_texts(
    condition: &Condition,
    targets: &[crate::refs::TargetSpec],
) -> Vec<String> {
    let mut texts = super::r6d_kind::texts(condition, targets)
        .unwrap_or_else(|| super::conditional::condition_texts(condition));
    let names_target = gn1js_one(condition).is_some_and(|(subject, ..)| subject == Ref::Target(0));
    for text in gn1js_more(condition) {
        let named = !names_target || gn1js_fits(&text, targets);
        let itself = targets.is_empty() || !gn1js_it_of_this(condition, &text);
        if named && itself && !texts.contains(&text) {
            texts.push(text);
        }
    }
    gn1js_no_card_for_permanent(condition, targets, &mut texts);
    texts
}

/// Drops the wordings that call the one target a card ("it was a creature card", "that permanent is a land card") when
/// its spec is a permanent: a kind said without "card" names a permanent (CR 109.2); only a target in another zone is
/// a card.
pub(super) fn gn1js_no_card_for_permanent(
    condition: &Condition,
    targets: &[crate::refs::TargetSpec],
    texts: &mut Vec<String>,
) {
    let permanent = matches!(
        targets.first(),
        Some(crate::refs::TargetSpec { what: crate::refs::Targetable::Object(selector), .. })
            if !selector.0.iter().any(|pred| matches!(pred, Pred::In(_) | Pred::Spell))
    );
    let of_target = gn1js_one(condition).is_some_and(|(subject, ..)| subject == Ref::Target(0));
    if permanent && of_target {
        texts.retain(|text| !text.ends_with(" card"));
    }
}

/// Whether a wording names ~ as "it", which only an ability without targets may: "it" after "exile target card" is
/// the target.
pub(super) fn gn1js_it_of_this(condition: &Condition, text: &str) -> bool {
    gn1js_one(condition).is_some_and(|(subject, ..)| subject == Ref::This)
        && (text.starts_with("it ") || text.starts_with("it's "))
}

/// How many wordings of the condition an ability's writers try: at most those of [`gn1js_if_texts`].
pub(super) fn gn1js_count(condition: &Condition) -> usize {
    let kinds = super::r6d_kind::all_texts(condition);
    let others = super::conditional::condition_texts(condition);
    let mut texts = if kinds.len() >= others.len() {
        kinds
    } else {
        others
    };
    // A wording said twice is tried once: each more index multiplies the wordings of the whole ability.
    for text in gn1js_more(condition) {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
    texts.len()
}

/// The verbs of a paid cost's objects counted: "a Saproling was sacrificed this way", "a Zombie card was discarded
/// this way".
const GN1JS_PAID_VERBS: [&str; 3] = ["sacrificed", "exiled", "discarded"];

/// Adds to `out` the wordings `r6d_kind` adds for this pack after `words` name the subject: the adjective of a kind of
/// the subject's own noun ("that creature is attacking", "the sacrificed creature was legendary") and the objects of a
/// paid cost counted ("an outlaw was sacrificed this way").
pub(super) fn gn1js_kind_extras(
    subject: &Ref,
    words: &[String],
    phrase: &str,
    positive: bool,
    out: &mut Vec<String>,
) {
    if !positive {
        return;
    }
    let mut more = Vec::new();
    for word in words {
        let Some((_, noun)) = word.rsplit_once(' ') else {
            continue;
        };
        if let Some(adjective) = phrase.strip_suffix(&format!(" {noun}"))
            && !adjective.contains(' ')
            && !adjective.starts_with("non")
        {
            for verb in ["is", "was"] {
                more.push(format!("{word} {verb} {adjective}"));
            }
        }
    }
    if *subject == Ref::Paid {
        let noun = phrase.strip_suffix(" permanent").unwrap_or(phrase);
        let card = if noun.ends_with(" card") {
            noun.to_owned()
        } else {
            format!("{noun} card")
        };
        for verb in GN1JS_PAID_VERBS {
            let named = if verb == "sacrificed" {
                noun
            } else {
                card.as_str()
            };
            let article = super::triggers::article(named);
            more.push(format!("{article} {named} was {verb} this way"));
        }
    }
    for text in more {
        if !out.contains(&text) {
            out.push(text);
        }
    }
}

/// How many wordings of the steps before the replacing step an "instead" wording is joined to.
const GN1JS_HEADS: usize = 8;

/// Whether the effect is a step under a condition on one object.
fn gn1js_one_step(effect: Option<&Effect>) -> bool {
    matches!(effect, Some(Effect::If { condition, otherwise, .. }) if otherwise.is_empty() && gn1js_one(condition).is_some())
}

/// Adds the wordings of an ability without targets whose last two steps are under opposite conditions on one object:
/// the first said plainly and the last replacing it ("When ~ enters, destroy all lands you control. If it was kicked,
/// destroy all lands instead.") or both as one step and its other branch; `gn1j_compose` words those of one target.
pub(super) fn gn1js_opposite_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let effects = ability.effects();
    let Some((last, before)) = effects.split_last() else {
        return;
    };
    if !ability.targets().is_empty()
        || !gn1js_one_step(before.last())
        || !gn1js_one_step(Some(last))
        || !super::written_memo::may_join()
    {
        return;
    }
    let Some(replaced) = super::gn1jb_steps::gn1jb_replaced(before, last) else {
        return;
    };
    super::written_memo::as_parts(|| {
        super::gn1jb_steps::gn1jb_merged_wordings(ability, (before, last), written, texts);
        let Some(head) = super::r5516_reflexive::r5516_with_steps(ability, &replaced) else {
            return;
        };
        let alone = Ability::Spell {
            targets: Vec::new(),
            effects: vec![last.clone()],
        };
        let lasts = super::gn1jb_steps::gn1jb_instead(&written(&alone));
        if lasts.is_empty() {
            return;
        }
        for head in written(&head).into_iter().take(GN1JS_HEADS) {
            for sentence in &lasts {
                let text = format!("{head} {sentence}");
                if !texts.contains(&text) {
                    texts.push(text);
                }
            }
        }
    });
}

/// The verbs of the objects a cost pays as a paid object's wordings name them, with the verb of the cost.
const GN1JS_PAID_COSTS: [(&str, &str); 6] = [
    ("sacrificed", "Sacrifice"),
    ("tapped", "Tap"),
    ("discarded", "Discard"),
    ("exiled", "Exile"),
    ("revealed", "Reveal"),
    ("returned", "Return"),
];

/// Whether a wording of an activated ability names an object by what was done to it only after the cost or an earlier
/// step did it: "a Saproling was sacrificed this way" after the cost or an earlier sentence, "the discarded card's mana
/// value" after any words that discard, and a paid object of its cost's card type ("the returned creature" is not a
/// returned land). "The exiled card" may be one another ability exiled (CR 607), so it is any.
pub(super) fn gn1js_paid_named(ability: &Ability, text: &str) -> bool {
    if !matches!(ability, Ability::Activated { .. }) {
        return true;
    }
    let Some((cost, effect)) = text.split_once(": ") else {
        return true;
    };
    let types = [
        "creature",
        "artifact",
        "land",
        "enchantment",
        "planeswalker",
    ];
    GN1JS_PAID_COSTS.iter().all(|(past, verb)| {
        let said = |before: &str| before.to_lowercase().contains(&verb.to_lowercase());
        let this_way = effect
            .match_indices(&format!(" {past} this way"))
            .all(|(at, _)| {
                cost.contains(verb)
                    || said(&effect[..effect[..at].rfind(". ").map_or(0, |dot| dot + 2)])
            });
        let named = *past == "exiled"
            || effect
                .match_indices(&format!("the {past} "))
                .all(|(at, _)| {
                    // A paid object's name ("the discarded card") follows the cost or an earlier sentence.
                    let sentence = effect[..at].rfind(". ").map_or(0, |dot| dot + 2);
                    let paid = GN1JS_PAID.iter().any(|name| effect[at..].starts_with(name));
                    if !cost.contains(verb) {
                        return said(&effect[..if paid { sentence } else { at }]);
                    }
                    // A paid object of a card type is of the cost's type, when the cost names one.
                    let noun = effect[at..].split(' ').nth(2).unwrap_or_default();
                    let noun = noun.trim_end_matches(|c: char| !c.is_alphabetic());
                    let noun = noun.strip_suffix("'s").unwrap_or(noun);
                    !types.contains(&noun)
                        || cost.contains(noun)
                        || !types.iter().any(|kind| cost.contains(kind))
                        || said(&effect[..at])
                });
        this_way && named
    })
}

/// Adds "draw an additional card" for a last step that draws one card under a condition after an earlier step that
/// draws ("You may draw a card. You may draw an additional card if ~ is enchanted.").
pub(super) fn gn1js_additional_draws(ability: &Ability, texts: &mut Vec<String>) {
    let effects = ability.effects();
    let Some((
        Effect::If {
            then, otherwise, ..
        },
        before,
    )) = effects.split_last()
    else {
        return;
    };
    let one = |steps: &[Effect]| {
        serde_json::to_string(steps).is_ok_and(|json| {
            json == r#"[{"Draw":{}}]"# || json == r#"[{"May":{"effects":[{"Draw":{}}]}}]"#
        })
    };
    if !otherwise.is_empty()
        || !one(then)
        || !before.iter().any(|step| one(std::slice::from_ref(step)))
    {
        return;
    }
    let more: Vec<String> = texts
        .iter()
        .filter_map(|text| {
            let (head, tail) = text.rsplit_once("draw a card")?;
            head.contains("draw a card")
                .then(|| format!("{head}draw an additional card{tail}"))
        })
        .collect();
    for text in more {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// The added phases of a step under "if it's your main phase" as printed after the condition: "there is an additional
/// combat phase after this phase", also "..., followed by an additional main phase"; this phase is a main phase then.
const GN1JS_MAIN_PHASES: [(&str, &str); 2] = [
    (
        "if it's your main phase, after this phase, there is an additional combat phase",
        "if it's your main phase, there is an additional combat phase after this phase",
    ),
    (
        "if it's your main phase, after this main phase, there is an additional combat phase followed by",
        "if it's your main phase, there is an additional combat phase after this phase, followed by",
    ),
];

/// Adds the wordings of added phases under "if it's your main phase" as [`GN1JS_MAIN_PHASES`] says them.
pub(super) fn gn1js_main_phases(texts: &mut Vec<String>) {
    let mut more = Vec::new();
    for text in texts.iter() {
        for (said, printed) in GN1JS_MAIN_PHASES {
            for (from, to) in [
                (said.to_owned(), printed.to_owned()),
                (gn1js_capital(said), gn1js_capital(printed)),
            ] {
                if text.contains(&from) {
                    more.push(text.replace(&from, &to));
                }
            }
        }
    }
    for text in more {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// The text with its first letter in capitals.
fn gn1js_capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// Adds the wordings of an ability whose last two steps are under the same condition as one step under it ("If at
/// least one Zombie card is milled this way, each opponent loses 2 life and you gain 2 life."), when the first step
/// leaves the condition as it was.
pub(super) fn gn1js_same_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let effects = ability.effects();
    let Some((
        Effect::If {
            condition,
            then: second,
            otherwise: second_otherwise,
        },
        before,
    )) = effects.split_last()
    else {
        return;
    };
    let Some((
        Effect::If {
            condition: first_condition,
            then: first,
            otherwise: first_otherwise,
        },
        head,
    )) = before.split_last()
    else {
        return;
    };
    if condition != first_condition
        || !first_otherwise.is_empty()
        || !second_otherwise.is_empty()
        || !super::gn1jb_steps::gn1jb_keeps(condition, first)
        || !super::written_memo::may_join()
    {
        return;
    }
    let mut steps = head.to_vec();
    steps.push(Effect::If {
        condition: condition.clone(),
        then: first.iter().chain(second).cloned().collect(),
        otherwise: Vec::new(),
    });
    super::written_memo::as_parts(|| {
        let Some(merged) = super::r5516_reflexive::r5516_with_steps(ability, &steps) else {
            return;
        };
        for text in written(&merged) {
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
    });
}

/// Adds "remove those counters" ("remove them") for a removal of all counters of the kind a condition just counted on
/// the card, and "transform it" after it: "Then if there are four or more charge counters on it, you may remove those
/// counters and transform it."
pub(super) fn gn1js_those_counters(texts: &mut Vec<String>) {
    let mut more = Vec::new();
    for text in texts.iter() {
        let Some(at) = text.find("remove all ") else {
            continue;
        };
        let (before, rest) = text.split_at(at);
        let Some((kind, tail)) = rest["remove all ".len()..].split_once(" counters from ~") else {
            continue;
        };
        let counted = [" on it", " on ~"]
            .iter()
            .any(|on| before.contains(&format!("{kind} counters{on}, ")));
        if !counted || kind.contains(' ') {
            continue;
        }
        let tail = tail.strip_prefix(" and transform ~").map_or_else(
            || tail.to_owned(),
            |after| format!(" and transform it{after}"),
        );
        for those in ["those counters", "them"] {
            more.push(format!("{before}remove {those}{tail}"));
        }
    }
    for text in more {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}
