//! mp1: the optional steps and payments of a triggered ability written whole from the words of the same ability without
//! the option, so every step another writer words can be optional: "you may X.", "you may X. If you do, Y.", "you may
//! pay C. If you do, Y." and "When you do, Y." (CR 603.12), "you may C. If you don't, Z." and "Z unless you C." (CR
//! 118.12), "Z unless that player pays C.", "that player may pay C. If the player does, Y.", "defending player may
//! draw a card.", "any opponent may C. If a player does, Y." and "pay {1} for each card in your hand". The steps are
//! worded by the other writers in the frame of the ability, and this module words only what stands around them.

use crate::ability::Ability;
use crate::cost::Cost;
use crate::cost::CostItem;
use crate::effect::Effect;
use crate::refs::{Ref, TargetSpec};
use crate::value::{Amount, Condition};

/// The most wordings of one part taken.
const MP1_TAKE: usize = 24;

/// Words that open a step in the imperative, so "you may" goes in front of it.
const MP1_IMPERATIVE: [&str; 52] = [
    "add",
    "amass",
    "attach",
    "blight",
    "bolster",
    "cast",
    "choose",
    "collect",
    "conjure",
    "copy",
    "counter",
    "create",
    "destroy",
    "discard",
    "discover",
    "distribute",
    "double",
    "draw",
    "earthbend",
    "exchange",
    "exile",
    "fateseal",
    "forage",
    "gain",
    "goad",
    "incubate",
    "investigate",
    "learn",
    "look",
    "manifest",
    "mill",
    "open",
    "pay",
    "play",
    "populate",
    "proliferate",
    "put",
    "regenerate",
    "remove",
    "return",
    "reveal",
    "roll",
    "sacrifice",
    "scry",
    "search",
    "seek",
    "shuffle",
    "surveil",
    "support",
    "tap",
    "transform",
    "untap",
];

/// Verbs of another subject and their plain forms: "~ deals 3 damage" is "you may have ~ deal 3 damage".
const MP1_HAVE: [(&str, &str); 14] = [
    ("deals", "deal"),
    ("gets", "get"),
    ("gains", "gain"),
    ("becomes", "become"),
    ("fights", "fight"),
    ("loses", "lose"),
    ("connives", "connive"),
    ("explores", "explore"),
    ("draws", "draw"),
    ("discards", "discard"),
    ("mills", "mill"),
    ("creates", "create"),
    ("attacks", "attack"),
    ("blocks", "block"),
];

/// Words a sentence after "If you do," may open with in lower case.
const MP1_OPENERS: [&str; 26] = [
    "it", "its", "that", "those", "each", "target", "you", "your", "they", "their", "the", "this",
    "these", "another", "all", "up", "a", "an", "other", "any", "then", "until", "at", "when",
    "whenever", "~",
];

/// Adds the wordings of a triggered ability with an optional step or a payment.
pub(super) fn mp1_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if !super::written_memo::may_join() || !mp1_is_optional(ability) {
        return;
    }
    // The same rules in the words the writers read: each quality of a "neither not ... nor not ..." said as one.
    let found = match mp1_normal(ability) {
        Some(twin) => written(&twin),
        None => super::written_memo::as_parts(|| mp1_optional(ability, written)),
    };
    let searched: Vec<String> = found
        .iter()
        .flat_map(|text| mp1_search_forms(text))
        .collect();
    // A quoted ability in the middle of a sentence ends without its period in older texts: gains "~ can't be blocked"
    // until end of turn.
    let quoted: Vec<String> = found
        .iter()
        .filter(|text| text.contains(".\" "))
        .map(|text| text.replace(".\" ", "\" "))
        .collect();
    // The player of an attack is "that attacking player" when its choice opens the steps (Curse of Chaos).
    let attacks = matches!(
        ability,
        Ability::Triggered {
            when: crate::trigger::TriggerPattern::PlayerAttacks { .. },
            ..
        }
    );
    let attacking: Vec<String> = found
        .iter()
        .filter(|text| attacks && text.contains(", that player may "))
        .map(|text| text.replacen(", that player may ", ", that attacking player may ", 1))
        .collect();
    for text in found
        .into_iter()
        .chain(searched)
        .chain(quoted)
        .chain(attacking)
    {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// The trigger of an ability with other targets and steps.
fn mp1_with(ability: &Ability, targets: Vec<TargetSpec>, effects: Vec<Effect>) -> Option<Ability> {
    let Ability::Triggered {
        when,
        intervening_if,
        limit,
        from,
        ..
    } = ability
    else {
        return None;
    };
    Some(Ability::Triggered {
        when: when.clone(),
        intervening_if: intervening_if.clone(),
        limit: *limit,
        from: *from,
        targets,
        effects,
    })
}

/// The heads of the trigger as the writers word it ("When ~ enters, "): its wordings with one step, without the step.
fn mp1_heads(ability: &Ability, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    let draw = Effect::Draw {
        who: Ref::You,
        count: Amount::one(),
        bind: None,
    };
    let Some(probe) = mp1_with(ability, Vec::new(), vec![draw]) else {
        return Vec::new();
    };
    written(&probe)
        .into_iter()
        .filter_map(|text| text.strip_suffix("draw a card.").map(str::to_owned))
        .filter(|head| head.ends_with(", "))
        .take(MP1_TAKE)
        .collect()
}

/// The words of the steps after one of the heads, each with the head it follows: "draw a card.".
fn mp1_bodies(
    ability: &Ability,
    heads: &[String],
    targets: &[TargetSpec],
    effects: &[Effect],
    written: fn(&Ability) -> Vec<String>,
) -> Vec<(String, String)> {
    let Some(probe) = mp1_with(ability, targets.to_vec(), effects.to_vec()) else {
        return Vec::new();
    };
    written(&probe)
        .into_iter()
        .filter_map(|text| {
            let head = heads.iter().find(|head| text.starts_with(head.as_str()))?;
            Some((head.clone(), text[head.len()..].to_owned()))
        })
        .take(MP1_TAKE)
        .collect()
}

/// The wordings of the ability whose first step is optional or a payment.
fn mp1_optional(ability: &Ability, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    let Ability::Triggered {
        targets, effects, ..
    } = ability
    else {
        return Vec::new();
    };
    let Some((first, after)) = effects.split_first() else {
        return Vec::new();
    };
    let shape = match first {
        Effect::May {
            who: Ref::You,
            effects: inner,
        } => Mp1Shape::May { inner, after },
        Effect::May {
            who,
            effects: inner,
        } => Mp1Shape::Theirs { who, inner, after },
        Effect::Pay {
            who,
            cost,
            times,
            paid,
            unpaid,
        } if after.is_empty() => Mp1Shape::Pay {
            who,
            cost,
            times,
            paid,
            unpaid,
        },
        _ => return Vec::new(),
    };
    let heads = mp1_heads(ability, written);
    if heads.is_empty() {
        return Vec::new();
    }
    let parts = Mp1Parts {
        ability,
        heads: &heads,
        targets,
        written,
        nouns: mp1_nouns(ability),
    };
    match shape {
        Mp1Shape::May { inner, after } => parts.may(inner, after),
        Mp1Shape::Theirs { who, inner, after } => parts.theirs(who, inner, after),
        Mp1Shape::Pay {
            who,
            cost,
            times,
            paid,
            unpaid,
        } => parts.pay(who, cost, times, paid, unpaid),
    }
}

/// The optional first step of an ability.
enum Mp1Shape<'a> {
    /// "you may X", with the steps after it.
    May {
        inner: &'a [Effect],
        after: &'a [Effect],
    },
    /// "that player may X", with the steps after it.
    Theirs {
        who: &'a Ref,
        inner: &'a [Effect],
        after: &'a [Effect],
    },
    /// A payment and what follows it, or what it prevents.
    Pay {
        who: &'a Ref,
        cost: &'a Cost,
        times: &'a Amount,
        paid: &'a [Effect],
        unpaid: &'a [Effect],
    },
}

/// What the wordings of the parts are made from.
struct Mp1Parts<'a> {
    ability: &'a Ability,
    heads: &'a [String],
    targets: &'a [TargetSpec],
    written: fn(&Ability) -> Vec<String>,
    nouns: Vec<&'static str>,
}

impl Mp1Parts<'_> {
    /// The words of these steps with the ability's targets after each head.
    fn bodies(&self, effects: &[Effect]) -> Vec<(String, String)> {
        mp1_bodies(
            self.ability,
            self.heads,
            self.targets,
            effects,
            self.written,
        )
    }

    /// The words of the steps after the steps `before`, each with its head and the words of `before`: the sentences
    /// that follow those of `before` when the two are written together with these targets.
    fn after(
        &self,
        targets: &[TargetSpec],
        before: &[Effect],
        then: &[Effect],
    ) -> Vec<(String, String, String)> {
        let firsts = mp1_bodies(self.ability, self.heads, targets, before, self.written);
        let both: Vec<Effect> = before.iter().chain(then).cloned().collect();
        let mut found = Vec::new();
        for (head, body) in mp1_bodies(self.ability, self.heads, targets, &both, self.written) {
            for (first_head, first) in &firsts {
                if *first_head != head {
                    continue;
                }
                if let Some(rest) = body
                    .strip_prefix(first.as_str())
                    .and_then(|rest| rest.strip_prefix(' '))
                {
                    found.push((head.clone(), first.clone(), rest.to_owned()));
                }
            }
        }
        found
    }

    /// "you may X.", "you may X. If you do, Y.", "you may X. When you do, Y." and "you may X. Y.".
    fn may(&self, inner: &[Effect], after: &[Effect]) -> Vec<String> {
        let Some((steps, follow)) = mp1_follow(inner, after) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        match follow {
            Mp1Follow::Nothing => {
                for (head, body) in self.bodies(steps) {
                    if let Some(may) = mp1_may_sentence(&body) {
                        out.push(format!("{head}{may}"));
                    }
                }
            }
            Mp1Follow::IfYouDo(then_steps) => {
                for (head, first, then) in self.after(self.targets, steps, &then_steps) {
                    if let (Some(may), Some(then)) = (mp1_may_sentence(&first), mp1_lowered(&then))
                    {
                        for then in mp1_forms(&then, &then_steps, &self.nouns) {
                            out.push(format!("{head}{may} If you do, {then}"));
                        }
                    }
                }
            }
            Mp1Follow::WhenYouDo(own, then_steps) => {
                let Some((targets, then_steps)) = self.with_reflexive(&own, &then_steps) else {
                    return out;
                };
                for (head, first, then) in self.after(&targets, steps, &then_steps) {
                    if let (Some(may), Some(then)) = (mp1_may_sentence(&first), mp1_lowered(&then))
                    {
                        out.push(format!("{head}{may} When you do, {then}"));
                    }
                }
            }
            Mp1Follow::Then(then_steps) => {
                for (head, first, then) in self.after(self.targets, steps, then_steps) {
                    if let Some(may) = mp1_may_sentence(&first) {
                        out.push(format!("{head}{may} {then}"));
                    }
                }
            }
        }
        out
    }

    /// "defending player may draw a card." and "that player may X. If they do, Y.": an optional step of another player.
    fn theirs(&self, who: &Ref, inner: &[Effect], after: &[Effect]) -> Vec<String> {
        let Some((steps, follow)) = mp1_follow(inner, after) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for name in self.payers(who) {
            match &follow {
                Mp1Follow::Nothing => {
                    for (head, body) in self.bodies(steps) {
                        if let Some(may) = mp1_their_may(&body, &name, steps) {
                            out.push(format!("{head}{may}"));
                        }
                    }
                }
                Mp1Follow::IfYouDo(then_steps) => {
                    for (head, first, then) in self.after(self.targets, steps, then_steps) {
                        let (Some(may), Some(then)) =
                            (mp1_their_may(&first, &name, steps), mp1_lowered(&then))
                        else {
                            continue;
                        };
                        for then in mp1_forms(&then, then_steps, &self.nouns)
                            .iter()
                            .flat_map(|then| mp1_they(then))
                        {
                            for did in ["they do", "the player does", "that player does"] {
                                out.push(format!("{head}{may} If {did}, {then}"));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// The ability's targets with a reflexive trigger's targets after them, and the trigger's steps naming them so.
    fn with_reflexive(
        &self,
        own: &[TargetSpec],
        steps: &[Effect],
    ) -> Option<(Vec<TargetSpec>, Vec<Effect>)> {
        let by = i64::try_from(self.targets.len()).ok()?;
        let mut value = serde_json::to_value((own, steps)).ok()?;
        crate::assemble::shift_targets(&mut value, by).then_some(())?;
        let (own, steps): (Vec<TargetSpec>, Vec<Effect>) = serde_json::from_value(value).ok()?;
        Some((self.targets.iter().cloned().chain(own).collect(), steps))
    }

    /// A payment: "you may pay C. If you do, Y.", "When you do, Y.", "you may C. If you don't, Z.", "Z unless you C.",
    /// "Z unless that player pays C." and "any opponent may C. If a player does, Y.".
    fn pay(
        &self,
        who: &Ref,
        cost: &Cost,
        times: &Amount,
        paid: &[Effect],
        unpaid: &[Effect],
    ) -> Vec<String> {
        let mut out = Vec::new();
        let phrases = mp1_times(
            mp1_cost_phrases(cost, *who != Ref::You, self.written),
            times,
        );
        for phrase in &phrases {
            self.pay_as(phrase, who, paid, unpaid, &mut out);
        }
        // The steps the payment buys may count its number again as "that many" (cp1).
        if let Some(again) = super::cp1_optional::cp1_that_many(cost, paid) {
            for phrase in &phrases {
                self.pay_as(phrase, who, &again, unpaid, &mut out);
            }
        }
        out
    }

    /// [`Self::pay`] with the payment in these words.
    fn pay_as(
        &self,
        phrase: &str,
        who: &Ref,
        paid: &[Effect],
        unpaid: &[Effect],
        out: &mut Vec<String>,
    ) {
        match (who, paid, unpaid) {
            (
                Ref::You,
                [
                    Effect::Reflexive {
                        targets,
                        effects,
                        condition: None,
                    },
                ],
                [],
            ) => {
                for (head, body) in self.reflexive(targets, effects) {
                    out.push(format!("{head}you may {phrase}. When you do, {body}"));
                }
            }
            (Ref::You, [_, ..], []) => {
                for (head, body) in self.bodies(paid) {
                    for body in mp1_forms(&body, paid, &self.nouns) {
                        out.push(format!("{head}you may {phrase}. If you do, {body}"));
                    }
                }
            }
            (Ref::You, [], [_, ..]) => {
                for (head, body) in self.bodies(unpaid) {
                    for form in mp1_forms(&body, unpaid, &self.nouns) {
                        out.push(format!("{head}you may {phrase}. If you don't, {form}"));
                    }
                    if let Some(unless) = mp1_unless(&body, &format!("you {phrase}")) {
                        out.push(format!("{head}{unless}"));
                    }
                }
            }
            (Ref::You, [_, ..], [_, ..]) => {
                for ((head, yes), (no_head, no)) in
                    self.bodies(paid).iter().zip(self.bodies(unpaid))
                {
                    if *head == no_head {
                        out.push(format!(
                            "{head}you may {phrase}. If you do, {yes} Otherwise, {no}"
                        ));
                    }
                }
            }
            (payer, [_, ..], [])
                if !matches!(payer, Ref::You | Ref::Opponents | Ref::EachPlayer) =>
            {
                self.theirs_paid(phrase, payer, paid, out);
            }
            (payer, [], [_, ..]) if *payer != Ref::You => {
                self.theirs_unpaid(phrase, payer, unpaid, out);
            }
            (Ref::Opponents | Ref::EachPlayer, [_, ..], []) => {
                let any = if *who == Ref::Opponents {
                    "any opponent"
                } else {
                    "any player"
                };
                let phrase = mp1_their_choice(phrase);
                for (head, body) in self.bodies(paid) {
                    for body in mp1_forms(&body, paid, &self.nouns) {
                        out.push(format!(
                            "{head}{any} may {phrase}. If a player does, {body}"
                        ));
                        out.push(format!("{head}{any} may {phrase}. If they do, {body}"));
                    }
                }
            }
            _ => {}
        }
    }

    /// "that player may pay C. If they do, Y.": another player's payment and the steps it buys.
    fn theirs_paid(&self, phrase: &str, payer: &Ref, paid: &[Effect], out: &mut Vec<String>) {
        for name in self.payers(payer) {
            for (head, body) in self.bodies(paid) {
                for body in mp1_forms(&body, paid, &self.nouns)
                    .iter()
                    .flat_map(|body| mp1_they(body))
                {
                    for did in ["they do", "the player does", "that player does"] {
                        out.push(format!("{head}{name} may {phrase}. If {did}, {body}"));
                    }
                }
            }
        }
    }

    /// "Z unless that player pays C." and "that player may pay C. If they don't, Z.": another player's payment and the
    /// steps it stops; a payment any of several players may make is only "unless".
    fn theirs_unpaid(&self, phrase: &str, payer: &Ref, unpaid: &[Effect], out: &mut Vec<String>) {
        let one = !matches!(payer, Ref::Opponents | Ref::EachPlayer);
        // A sacrifice of another player's is "of their choice" in newer wordings.
        let chosen = mp1_their_choice(phrase);
        let said: Vec<&str> = if chosen == phrase {
            vec![phrase]
        } else {
            vec![phrase, chosen.as_str()]
        };
        for name in self.payers(payer) {
            for (head, body) in self.bodies(unpaid) {
                if one {
                    for form in mp1_forms(&body, unpaid, &self.nouns)
                        .iter()
                        .flat_map(|body| mp1_they(body))
                    {
                        for did in ["they don't", "the player doesn't", "that player doesn't"] {
                            out.push(format!("{head}{name} may {phrase}. If {did}, {form}"));
                        }
                    }
                }
                for form in mp1_renamed(&body, unpaid, &self.nouns) {
                    for verb in &said {
                        let verb = if name == "they" {
                            Some((*verb).to_owned())
                        } else {
                            mp1_third_person(verb)
                        };
                        let Some(verb) = verb else { continue };
                        out.extend(
                            mp1_unless(&form, &format!("{name} {verb}"))
                                .map(|unless| format!("{head}{unless}")),
                        );
                    }
                }
            }
        }
    }

    /// The words of a reflexive trigger's steps, its targets after the ability's own.
    fn reflexive(&self, own: &[TargetSpec], steps: &[Effect]) -> Vec<(String, String)> {
        let Some((targets, steps)) = self.with_reflexive(own, steps) else {
            return Vec::new();
        };
        mp1_bodies(self.ability, self.heads, &targets, &steps, self.written)
    }
}

/// "sacrifice a creature" as another player's choice: "sacrifice a creature of their choice".
fn mp1_their_choice(phrase: &str) -> String {
    if phrase.starts_with("sacrifice ") && !phrase.contains(" of their choice") {
        format!("{phrase} of their choice")
    } else {
        phrase.to_owned()
    }
}

/// "sacrifice ~ unless you sacrifice two lands.": the step that happens unless the cost is paid.
fn mp1_unless(body: &str, payer: &str) -> Option<String> {
    let step = body.strip_suffix('.')?;
    (mp1_sentences(body) == 1).then(|| format!("{step} unless {payer}."))
}

/// The one sentence of an optional step in the words of a choice: "you may draw a card.", "you may have ~ deal 3
/// damage to any target.".
fn mp1_may_sentence(body: &str) -> Option<String> {
    let step = body.strip_suffix('.')?;
    if mp1_sentences(body) != 1 || step.contains(" may ") {
        return None;
    }
    if let Some(rest) = step.strip_prefix("you ") {
        // "you draw a card and you lose 1 life": every verb of "you" is optional together.
        return Some(format!("you may {}.", rest.replace(" and you ", " and ")));
    }
    let first = step.split(' ').next()?;
    if MP1_IMPERATIVE.contains(&first) {
        return Some(format!("you may {step}."));
    }
    mp1_have(step).map(|have| format!("you may have {have}."))
}

/// "~ deals 3 damage to any target" as "~ deal 3 damage to any target", the verbs of the subject in their plain form.
fn mp1_have(step: &str) -> Option<String> {
    let (at, third, plain) = MP1_HAVE
        .iter()
        .filter_map(|(third, plain)| {
            step.find(&format!(" {third} "))
                .map(|at| (at, *third, *plain))
        })
        .min_by_key(|(at, _, _)| *at)?;
    let subject = &step[..at];
    // The subject is a noun phrase: no comma, no verb of its own.
    if subject.contains(',')
        || subject.contains(" and ")
        || subject
            .split(' ')
            .any(|word| MP1_IMPERATIVE.contains(&word))
    {
        return None;
    }
    let mut rest = step[at + third.len() + 2..].to_owned();
    for (third, plain) in MP1_HAVE {
        rest = rest.replace(&format!(" and {third} "), &format!(" and {plain} "));
    }
    Some(format!("{subject} {plain} {rest}"))
}

/// The sentences of a text, those in quotes left out.
fn mp1_sentences(text: &str) -> usize {
    let mut quoted = false;
    let mut count = 0;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            '.' if !quoted && chars.peek().is_none_or(|next| *next == ' ') => count += 1,
            _ => {}
        }
    }
    count
}

/// A sentence after "If you do," with its first word in lower case: "draw a card.", "it gains haste.".
fn mp1_lowered(text: &str) -> Option<String> {
    let word = text.split([' ', ',']).next()?;
    let lower = word.to_lowercase();
    (MP1_IMPERATIVE.contains(&lower.as_str()) || MP1_OPENERS.contains(&lower.as_str()))
        .then(|| format!("{lower}{}", &text[word.len()..]))
}

impl Mp1Parts<'_> {
    /// The words of the player who may pay to stop a step: "that player", "its controller", "target opponent"; the
    /// player of an attack is "that attacking player".
    fn payers(&self, payer: &Ref) -> Vec<String> {
        match payer {
            Ref::Triggering | Ref::TriggeringPlayer => {
                let mut names = vec!["that player".to_owned(), "they".to_owned()];
                if let Ability::Triggered {
                    when: crate::trigger::TriggerPattern::PlayerAttacks { .. },
                    ..
                } = self.ability
                {
                    names.push("that attacking player".to_owned());
                }
                names
            }
            Ref::ControllerOf(of) if matches!(**of, Ref::Triggering) => {
                vec!["its controller".to_owned(), "that player".to_owned()]
            }
            Ref::ControllerOf(of) if matches!(**of, Ref::Target(0)) => {
                vec!["its controller".to_owned()]
            }
            Ref::Target(0) => match self.targets {
                [spec] => super::selectors::spec_text(spec).into_iter().collect(),
                _ => Vec::new(),
            },
            Ref::EachPlayer => vec!["any player".to_owned()],
            // The upkeep of the enchanted permanent's controller is that player's (cp1).
            Ref::ControllerOf(of) if matches!(**of, Ref::Attached) => {
                vec!["that player".to_owned(), "they".to_owned()]
            }
            Ref::Defending => vec!["defending player".to_owned()],
            _ => Vec::new(),
        }
    }
}

/// A payment's verb said of another player: "pay {3}" as "pays {3}", "sacrifice a creature" as "sacrifices ...".
fn mp1_third_person(phrase: &str) -> Option<String> {
    let (verb, rest) = phrase.split_once(' ')?;
    if verb == "have" {
        return Some(format!("has {rest}"));
    }
    Some(format!("{verb}s {rest}"))
}

/// The words of a payment after "you may" or "unless you": "pay {2}", "blight 1", "tap it", "discard your hand", "pay
/// {1} and 3 life"; of another player's payment (`theirs`) with "they control" and "their graveyard".
fn mp1_cost_phrases(
    cost: &Cost,
    theirs: bool,
    written: fn(&Ability) -> Vec<String>,
) -> Vec<String> {
    let mut found: Vec<String> = super::payments::phrase(cost).into_iter().collect();
    // The parts no cost writer words, in the words of the step they are or of the card (cp1).
    found.extend(super::cp1_optional::cp1_cost_phrases(cost, written));
    if let Some(parts) = cost
        .0
        .iter()
        .map(mp1_item_phrase)
        .collect::<Option<Vec<String>>>()
    {
        let joined = match parts.as_slice() {
            [one] => Some(one.clone()),
            [mana, life] if mana.starts_with("pay {") && life.starts_with("pay ") => {
                Some(format!("{mana} and {}", &life[4..]))
            }
            [first, second] => Some(format!("{first} and {second}")),
            _ => None,
        };
        found.extend(joined);
    }
    // The card itself is "it" in a payment: "tap it", "remove a menace counter from it", "exile it"; and "it" is the card
    // named again.
    let pronouns: Vec<String> = found
        .iter()
        .filter_map(|phrase| {
            if phrase.contains('~') {
                Some(phrase.replace("~'s", "its").replace('~', "it"))
            } else {
                mp1_replace_word(phrase, "it", "~")
            }
        })
        .collect();
    found.extend(pronouns);
    if theirs {
        found = found
            .iter()
            .map(|phrase| {
                phrase
                    .replace(" you control", " they control")
                    .replace(" your graveyard", " their graveyard")
                    .replace(" your hand", " their hand")
            })
            .collect();
    }
    let mut unique = Vec::new();
    for phrase in found {
        if !unique.contains(&phrase) {
            unique.push(phrase);
        }
    }
    unique
}

/// One part of a payment as the verb phrase of its payer.
pub(super) fn mp1_item_phrase(item: &CostItem) -> Option<String> {
    let one = Cost(vec![item.clone()]);
    Some(match item {
        CostItem::Blight(Amount::Fixed(n)) => format!("blight {n}"),
        CostItem::CollectEvidence(n) => format!("collect evidence {n}"),
        CostItem::Discard {
            count: Amount::Count(selector),
            filter: None,
        } if mp1_is_hand(selector) => "discard your hand".to_owned(),
        CostItem::TapPermanents { filter, count }
            if count.is_one() && filter.0 == [crate::refs::Pred::This] =>
        {
            "tap ~".to_owned()
        }
        _ => match super::payments::phrase(&one) {
            Some(phrase) => phrase,
            None => mp1_lower(&super::costs::text(&one)?)?,
        },
    })
}

/// Whether the selector is the cards of your hand.
fn mp1_is_hand(selector: &crate::refs::Selector) -> bool {
    use crate::refs::{Pred, ZoneKind};
    let mut preds = selector.0.clone();
    preds.sort_by_key(|pred| serde_json::to_string(pred).unwrap_or_default());
    let mut hand = vec![Pred::In(ZoneKind::Hand), Pred::OwnedBy(Ref::You)];
    hand.sort_by_key(|pred| serde_json::to_string(pred).unwrap_or_default());
    preds == hand
}

/// The text with its first letter in lower case.
fn mp1_lower(text: &str) -> Option<String> {
    let mut chars = text.chars();
    let first = chars.next()?;
    Some(format!("{}{}", first.to_lowercase(), chars.as_str()))
}

/// The nouns a sentence after "If you do," may name the object of the trigger with where the other writers say "it":
/// a type the trigger's object has ("that creature" for a creature that dies, never "that land" for an artifact that
/// enters), "that permanent" on the battlefield, "that card" in another zone, "that spell" cast and "that spell or
/// ability" that targets.
fn mp1_nouns(ability: &Ability) -> Vec<&'static str> {
    let Ability::Triggered { when, .. } = ability else {
        return Vec::new();
    };
    let Ok(value) = serde_json::to_value(when) else {
        return Vec::new();
    };
    let mut types = Vec::new();
    mp1_types(&value, &mut types);
    let text = value.to_string();
    let has = |keys: &[&str]| keys.iter().any(|key| text.contains(key));
    let mut nouns = Vec::new();
    for (kind, noun) in [
        ("Creature", "that creature"),
        ("Artifact", "that artifact"),
        ("Land", "that land"),
    ] {
        if types.contains(&kind) {
            nouns.push(noun);
        }
    }
    if has(&["\"to\":\"Battlefield\""]) {
        nouns.push("that permanent");
    }
    if has(&[
        "\"to\":\"Graveyard\"",
        "\"to\":\"Hand\"",
        "\"to\":\"Exile\"",
        "\"Discarded\"",
        "\"Milled\"",
    ]) {
        nouns.push("that card");
    }
    if has(&["\"SpellCast\"", "\"SpellCopied\""]) {
        nouns.push("that spell");
    }
    if has(&["BecomesTarget\""]) {
        nouns.push("that spell or ability");
    }
    nouns
}

/// The card types a trigger's selectors ask for, leaving out those it asks not to have ("noncreature").
fn mp1_types<'a>(value: &'a serde_json::Value, types: &mut Vec<&'a str>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, inner) in map {
                match (key.as_str(), inner) {
                    ("Not", _) => {}
                    ("Type", serde_json::Value::String(kind)) => types.push(kind),
                    _ => mp1_types(inner, types),
                }
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                mp1_types(item, types);
            }
        }
        _ => {}
    }
}
/// The words of steps after "If you do," and the same words naming the object again as the card does: the object of
/// the trigger as "that creature" where the writers say "it", and the card itself as "it" after it is named once.
fn mp1_renamed(body: &str, steps: &[Effect], nouns: &[&str]) -> Vec<String> {
    let mut found = vec![body.to_owned()];
    let json = serde_json::to_string(steps).unwrap_or_default();
    let names_this = json.contains("\"This\"");
    let names_triggering = json.contains("\"Triggering\"");
    let names_other = json.contains("\"Target\"") || json.contains("\"Bound\"");
    if names_other {
        return found;
    }
    match (names_this, names_triggering) {
        (false, true) => {
            for noun in nouns {
                found.extend(mp1_replace_word(body, "it", noun));
            }
        }
        (true, false) => {
            found.extend(mp1_replace_word(body, "it", "~"));
            if let Some(last) = body.rfind(" ~").filter(|at| Some(*at) != body.find(" ~")) {
                found.push(format!("{} it{}", &body[..last], &body[last + 2..]));
            }
        }
        _ => {}
    }
    found
}

/// The text with the first whole word `word` replaced.
fn mp1_replace_word(text: &str, word: &str, by: &str) -> Option<String> {
    let mut start = 0;
    while let Some(found) = text[start..].find(word) {
        let at = start + found;
        let end = at + word.len();
        let before = text[..at].chars().next_back();
        let after = text[end..].chars().next();
        let alone = before.is_none_or(|c| c == ' ')
            && after.is_none_or(|c| c == ' ' || c == '.' || c == ',');
        if alone {
            return Some(format!("{}{by}{}", &text[..at], &text[end..]));
        }
        start = end;
    }
    None
}

/// What follows the optional steps.
enum Mp1Follow<'a> {
    /// Nothing.
    Nothing,
    /// "If you do, Y.": the steps run when the optional steps were done.
    IfYouDo(Vec<Effect>),
    /// "When you do, Y.": a reflexive trigger with its own targets (CR 603.12).
    WhenYouDo(Vec<TargetSpec>, Vec<Effect>),
    /// "Y.": steps that run either way.
    Then(&'a [Effect]),
}

/// The optional steps and what follows them: an "if you do" inside the choice or after it, a reflexive trigger, or
/// steps that run either way.
fn mp1_follow<'a>(
    inner: &'a [Effect],
    after: &'a [Effect],
) -> Option<(&'a [Effect], Mp1Follow<'a>)> {
    if after.is_empty()
        && let Some((
            Effect::If {
                condition,
                then,
                otherwise,
            },
            steps,
        )) = inner.split_last()
        && otherwise.is_empty()
        && !steps.is_empty()
        && mp1_did(condition, steps)
    {
        return Some((steps, mp1_done(then, steps)?));
    }
    match after {
        [] => Some((inner, Mp1Follow::Nothing)),
        [
            Effect::If {
                condition: Condition::Performed,
                then,
                otherwise,
            },
        ] if otherwise.is_empty() => Some((inner, mp1_done(then, inner)?)),
        [
            Effect::Reflexive {
                targets,
                effects,
                condition: None,
            },
        ] => Some((
            inner,
            Mp1Follow::WhenYouDo(targets.clone(), effects.clone()),
        )),
        _ if !after
            .iter()
            .any(|step| matches!(step, Effect::If { .. } | Effect::Reflexive { .. })) =>
        {
            Some((inner, Mp1Follow::Then(after)))
        }
        _ => None,
    }
}

/// The steps after "if you do": a reflexive trigger ("When you do") when they are one, its bound name for what the
/// optional step took renamed to that step's own.
fn mp1_done<'a>(then: &[Effect], steps: &[Effect]) -> Option<Mp1Follow<'a>> {
    match then {
        [
            Effect::Reflexive {
                targets,
                effects,
                condition: None,
            },
        ] => Some(Mp1Follow::WhenYouDo(targets.clone(), effects.clone())),
        [
            Effect::Bind {
                what: Ref::Bound(took),
                bind,
                adds: false,
            },
            Effect::Reflexive {
                targets,
                effects,
                condition: None,
            },
        ] if mp1_binds(steps, took) => {
            let json = serde_json::to_string(effects).ok()?;
            let renamed = json.replace(
                &format!("{{\"Bound\":\"{bind}\"}}"),
                &format!("{{\"Bound\":\"{took}\"}}"),
            );
            Some(Mp1Follow::WhenYouDo(
                targets.clone(),
                serde_json::from_str(&renamed).ok()?,
            ))
        }
        _ if !then
            .iter()
            .any(|step| matches!(step, Effect::Reflexive { .. } | Effect::Bind { .. })) =>
        {
            Some(Mp1Follow::IfYouDo(then.to_vec()))
        }
        _ => None,
    }
}

/// Whether the condition asks if the optional steps were done: "if you do", or whether the step that binds a name
/// moved something ("if a creature was sacrificed this way").
fn mp1_did(condition: &Condition, steps: &[Effect]) -> bool {
    if super::cp1_optional::cp1_did(condition, steps) {
        return true;
    }
    match condition {
        Condition::Performed => true,
        Condition::Compare {
            left: Amount::Bound(moved),
            op: crate::value::Cmp::Ge,
            right: Amount::Fixed(1),
        } => moved
            .strip_suffix("~moved")
            .is_some_and(|name| mp1_binds(&steps[steps.len() - 1..], name)),
        _ => false,
    }
}

/// Whether one of the steps binds the name.
fn mp1_binds(steps: &[Effect], name: &str) -> bool {
    serde_json::to_string(steps).is_ok_and(|json| json.contains(&format!("\"as\":\"{name}\"")))
}

/// The sentences of steps after "If you do," as the card lists them in one sentence: "tap ~ and put a +1/+1 counter on
/// it.", "tap ~, you gain 3 life, and you draw a card."; an imperative after a step of "you" keeps the "you".
fn mp1_joined(body: &str) -> Option<String> {
    let text = body.strip_suffix('.')?;
    let parts = mp1_split(text);
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let mut clauses = vec![parts[0].to_owned()];
    for part in &parts[1..] {
        let lowered = mp1_lowered(part)?;
        let first = lowered.split(' ').next().unwrap_or_default();
        // An imperative after a clause of another subject is said with "you": "~ deals 2 damage to that player and you
        // tap that creature".
        let before = clauses
            .last()
            .and_then(|clause| clause.split(' ').next())
            .unwrap_or_default();
        let clause = if MP1_IMPERATIVE.contains(&first) && !MP1_IMPERATIVE.contains(&before) {
            format!("you {lowered}")
        } else {
            lowered
        };
        clauses.push(clause);
    }
    Some(match clauses.as_slice() {
        [first, second] => format!("{first} and {second}."),
        [first, second, third] => format!("{first}, {second}, and {third}."),
        _ => return None,
    })
}

/// The words of steps after "If you do," in every way the card may say them: as written, joined into one sentence,
/// and with the objects named again.
fn mp1_forms(body: &str, steps: &[Effect], nouns: &[&str]) -> Vec<String> {
    let mut found = mp1_renamed(body, steps, nouns);
    if let Some(joined) = mp1_joined(body) {
        for form in mp1_renamed(&joined, steps, nouns) {
            if !found.contains(&form) {
                found.push(form);
            }
        }
    }
    found
}

/// Whether the ability is a trigger whose first step is optional or a payment.
fn mp1_is_optional(ability: &Ability) -> bool {
    matches!(
        ability,
        Ability::Triggered { effects, .. }
            if matches!(effects.first(), Some(Effect::May { .. } | Effect::Pay { .. }))
    )
}

/// The ability with its selectors in the shapes the writers word, or `None` when they are so already: "not (not a land
/// or not basic)" is a basic land (`R117AllOf`, its qualities among the others of a selector), and a search for at most
/// as many cards as the library holds of its kind is a search for any number of them.
fn mp1_normal(ability: &Ability) -> Option<Ability> {
    let before = serde_json::to_value(ability).ok()?;
    let mut value = before.clone();
    mp1_normal_value(&mut value, None);
    (value != before)
        .then(|| serde_json::from_value(value).ok())
        .flatten()
}

/// [`mp1_normal`] over a JSON value; `key` is the key the value is held under.
fn mp1_normal_value(value: &mut serde_json::Value, key: Option<&str>) {
    use serde_json::Value;
    match value {
        Value::Object(map) => {
            for (inner_key, inner) in map.iter_mut() {
                mp1_normal_value(inner, Some(inner_key.as_str()));
            }
            if let Some(Value::Array(sides)) = map.get("Not").and_then(|not| not.get("AnyOf"))
                && sides.len() > 1
                && let Some(all) = sides
                    .iter()
                    .map(|side| side.get("Not").cloned())
                    .collect::<Option<Vec<Value>>>()
            {
                *value = serde_json::json!({ "R117AllOf": all });
                return;
            }
            if let Some(search) = map.get_mut("Search") {
                mp1_any_number(search);
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                mp1_normal_value(item, None);
            }
            // The qualities of one side of an either-or stay together; in a selector they are its own.
            if key != Some("AnyOf") && key != Some("R117AllOf") {
                let mut flat = Vec::with_capacity(items.len());
                for item in items.drain(..) {
                    match item.get("R117AllOf").and_then(Value::as_array) {
                        Some(all) => flat.extend(all.iter().cloned()),
                        None => flat.push(item),
                    }
                }
                *items = flat;
            }
        }
        _ => {}
    }
}

/// A search for at most the number of cards of its kind in the library: any number of them.
fn mp1_any_number(search: &mut serde_json::Value) {
    let Some(filter) = search
        .get("filter")
        .and_then(serde_json::Value::as_array)
        .cloned()
    else {
        return;
    };
    let Some(count) = search.get_mut("count") else {
        return;
    };
    let Some(counted) = count
        .get("max")
        .and_then(|max| max.get("Count"))
        .and_then(serde_json::Value::as_array)
    else {
        return;
    };
    let library = serde_json::json!({ "In": "Library" });
    let kind_of = |pred: &serde_json::Value| {
        *pred == library || *pred == serde_json::json!({ "OwnedBy": "You" })
    };
    let same = counted.contains(&library)
        && filter.iter().all(|pred| counted.contains(pred))
        && counted
            .iter()
            .all(|pred| kind_of(pred) || filter.contains(pred));
    if same {
        count["max"] = serde_json::Value::Null;
    }
}

/// A search for one of two kinds of card as cards say it: "a Bird or basic land card" and "a basic land card or a Gate
/// card" for the writers' "a Bird card or basic land card", the kinds in either order; "any number of cards that have
/// mana value 9" for "... cards with mana value 9".
fn mp1_search_forms(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    if !text.contains("search your library for ") {
        return found;
    }
    if let Some((first, second, start, end)) = mp1_either(text) {
        let (before, after) = (&text[..start], &text[end..]);
        for (x, y) in [(first, second), (second, first)] {
            let (ax, ay) = (mp1_article(x), mp1_article(y));
            found.push(format!("{before}{ax} {x} or {y} card{after}"));
            found.push(format!("{before}{ax} {x} card or {ay} {y} card{after}"));
            found.push(format!("{before}{ax} {x} card or {y} card{after}"));
        }
    }
    if text.contains(" cards with mana value ") {
        found.push(text.replace(" cards with mana value ", " cards that have mana value "));
    }
    found
}

/// The two kinds of "a X card or Y card" in a search, and where the words begin and end.
fn mp1_either(text: &str) -> Option<(&str, &str, usize, usize)> {
    let or = text.find(" card or ")?;
    let head = &text[..or];
    let start = head
        .rfind(" a ")
        .map(|at| at + 1)
        .max(head.rfind(" an ").map(|at| at + 1))?;
    let first = head[start..].split_once(' ')?.1;
    let rest = &text[or + " card or ".len()..];
    let second_end = rest.find(" card")?;
    let second = rest[..second_end]
        .strip_prefix("a ")
        .or_else(|| rest[..second_end].strip_prefix("an "))
        .unwrap_or(&rest[..second_end]);
    if first.contains(',') || second.contains(',') || second.contains(" or ") {
        return None;
    }
    let end = or + " card or ".len() + second_end + " card".len();
    Some((first, second, start, end))
}

/// The indefinite article of a phrase: "an" before a vowel, "a" otherwise.
fn mp1_article(phrase: &str) -> &'static str {
    if phrase.starts_with(['a', 'e', 'i', 'o', 'u', 'A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    }
}

/// Another player's optional step as one sentence: "defending player draws a card." as "defending player may draw a
/// card."; a step of yours as "defending player may have you draw a card.", and a step no player performs ("put a
/// +1/+1 counter on ~.") as "that player may put a +1/+1 counter on ~.".
fn mp1_their_may(body: &str, name: &str, steps: &[Effect]) -> Option<String> {
    if mp1_sentences(body) != 1 || body.contains(" may ") {
        return None;
    }
    let first = body.split(' ').next()?;
    if MP1_IMPERATIVE.contains(&first) {
        let anyone = steps.iter().all(|step| {
            matches!(
                step,
                Effect::PutCounters { .. } | Effect::Tap { .. } | Effect::Untap { .. }
            )
        });
        return Some(if anyone {
            format!("{name} may {body}")
        } else {
            format!("{name} may have you {body}")
        });
    }
    let rest = body.strip_prefix(name)?.strip_prefix(' ')?;
    let (verb, tail) = rest.split_once(' ')?;
    Some(format!("{name} may {} {tail}", mp1_plain_verb(verb)?))
}

/// The steps of another player said with "they": "that player draws a card." also as "they draw a card.".
fn mp1_they(body: &str) -> Vec<String> {
    let mut found = vec![body.to_owned()];
    for subject in ["that player ", "the player "] {
        let Some((verb, tail)) = body
            .strip_prefix(subject)
            .and_then(|rest| rest.split_once(' '))
        else {
            continue;
        };
        if let Some(plain) = mp1_plain_verb(verb) {
            found.push(format!("they {plain} {tail}"));
        }
    }
    found
}

/// The plain form of a verb said of one player: "draws" as "draw", "has" as "have".
pub(super) fn mp1_plain_verb(verb: &str) -> Option<String> {
    if verb == "has" {
        return Some("have".to_owned());
    }
    if let Some((_, plain)) = MP1_HAVE.iter().find(|(said, _)| *said == verb) {
        return Some((*plain).to_owned());
    }
    let plain = verb.strip_suffix('s')?;
    (plain.len() > 1 && !plain.ends_with('s')).then(|| plain.to_owned())
}

/// A payment of mana once for each of something: "pay {1} for each card in your hand"; other payments only once.
fn mp1_times(phrases: Vec<String>, times: &Amount) -> Vec<String> {
    if times.is_one() {
        return phrases;
    }
    let mut eaches = Vec::new();
    for each in mp1_each_texts(times) {
        if each.contains('~') {
            eaches.push(each.replace('~', "it"));
        }
        eaches.push(each);
    }
    let mut found = Vec::new();
    for phrase in phrases.iter().filter(|phrase| phrase.starts_with("pay {")) {
        for each in &eaches {
            found.push(format!("{phrase} for each {each}"));
        }
    }
    found
}

/// The sentences of a text without its last period, split at each ". " outside quotes.
fn mp1_split(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut start, mut quoted) = (0, false);
    for (at, ch) in text.char_indices() {
        if ch == '"' {
            quoted = !quoted;
        } else if ch == '.' && !quoted && text[at + 1..].starts_with(' ') {
            parts.push(&text[start..at]);
            start = at + 2;
        }
    }
    parts.push(&text[start..]);
    parts
}

/// What a payment is made for each of, as the card words it after "for each ": the qualities of a counted selector are
/// a set, so each order of a few of them is tried.
fn mp1_each_texts(times: &Amount) -> Vec<String> {
    let mut found: Vec<String> = super::amounts::for_each_text(times).into_iter().collect();
    if let Amount::Count(selector) = times
        && (2..=3).contains(&selector.0.len())
    {
        let preds = &selector.0;
        let orders: &[&[usize]] = if preds.len() == 2 {
            &[&[1, 0]]
        } else {
            &[&[0, 2, 1], &[1, 0, 2], &[1, 2, 0], &[2, 0, 1], &[2, 1, 0]]
        };
        for order in orders {
            let turned = Amount::Count(crate::refs::Selector(
                order.iter().map(|at| preds[*at].clone()).collect(),
            ));
            if let Some(text) = super::amounts::for_each_text(&turned)
                && !found.contains(&text)
            {
                found.push(text);
            }
        }
    }
    found
}
