//! cp3: a continuous effect of a resolving ability the way the print says it. The effect says a static ability's
//! predicate with the verbs of change ("has flying" as "gains flying", "is a Bear in addition to its other types" as
//! "becomes a Bear in addition to its other types") and its duration after the predicate or before the sentence ("for as
//! long as you control ~", "this combat", "until your next turn"; nothing for good). A change of control is "{player}
//! gains control of {object}".
//!
//! The writers word the rest of the ability around a stand-in whose words then give way to the effect's: the same
//! objects getting +7/+13 until end of turn when the writers word those objects, else a proliferate in the effect's place.

use super::render::capitalize;
use super::selectors::{Form, phrase_text};
use super::triggers::article;
use crate::ability::Ability;
use crate::compile::read::distinct::Distinct as _;
use crate::effect::Effect;
use crate::modify::{Duration, Modification};
use crate::refs::{Pred, Ref, Selector, TargetSpec, Targetable};
use crate::seek::Seek as _;
use crate::trigger::TriggerPattern;
use crate::value::Amount;
use mtg_core::card::CardType;

/// The stand-in change's words for one object and for a group.
const STAND_IN: [(&str, bool); 2] = [("gets +7/+13", false), ("get +7/+13", true)];

/// The words of the stand-in's duration after its change.
const UNTIL: &str = " until end of turn";

/// The words of the stand-in's duration before its sentence.
const FRONT: &str = "Until end of turn, ";

/// The wordings of the ability with its continuous effects that the writers have no words for in the print's words.
pub(super) fn cp3_effect_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Some(effects) = effects_of(ability) else {
        return;
    };
    let mut found = Vec::new();
    for (at, effect) in steps(effects) {
        let Effect::Continuous {
            affected,
            mods,
            duration,
        } = effect
        else {
            continue;
        };
        if !needs_words(affected, mods, duration) || is_stand_in(mods, duration) {
            continue;
        }
        // A card that becomes a creature for the turn is the animation writers' ("~ becomes a 2/2 creature until end of
        // turn. It's still a land."): more wordings of it would crowd out their rewrites.
        if *affected == Ref::This
            && *duration == Duration::UntilEndOfTurn
            && mods.contains(&Modification::AddType(CardType::Creature))
        {
            continue;
        }
        // A step a "you may" governs changes in place only: "you may have Treasures you control become ...".
        if at.1.is_some() {
            changed_in_place(ability, at, affected, mods, duration, written, &mut found);
            continue;
        }
        if let [Modification::SetController(new)] = mods.as_slice() {
            controlled(ability, at, affected, new, duration, written, &mut found);
            continue;
        }
        let before = found.len();
        changed_in_place(ability, at, affected, mods, duration, written, &mut found);
        if found.len() == before {
            let sentences = own_changes(ability, affected, mods, duration);
            own_sentence(ability, at, &sentences, written, &mut found);
        }
    }
    // A named card is "his" or "her" in the print where the writers say "its": "~ becomes a Dragon in addition to his
    // other types".
    let named: Vec<String> = found
        .iter()
        .filter(|text| text.contains("~ becomes") && text.contains(" its other types"))
        .flat_map(|text| {
            [" his other types", " her other types"]
                .map(|own| text.swap_all(" its other types", own))
        })
        .collect();
    texts.add_new(found.into_iter().chain(named));
}

/// The steps of an ability that resolves.
fn effects_of(ability: &Ability) -> Option<&[Effect]> {
    match ability {
        Ability::Spell { effects, .. }
        | Ability::Activated { effects, .. }
        | Ability::Loyalty { effects, .. }
        | Ability::Triggered { effects, .. } => Some(effects),
        _ => None,
    }
}

/// The targets of an ability that resolves.
fn targets_of(ability: &Ability) -> &[TargetSpec] {
    match ability {
        Ability::Spell { targets, .. }
        | Ability::Activated { targets, .. }
        | Ability::Loyalty { targets, .. }
        | Ability::Triggered { targets, .. } => targets,
        _ => &[],
    }
}

/// Where a step stands: its place among the ability's steps and its place among the steps of a "you may" there.
type Step = (usize, Option<usize>);

/// The steps of the ability with where each stands, the steps of a "you may" of yours included.
fn steps(effects: &[Effect]) -> Vec<(Step, &Effect)> {
    let mut found = Vec::new();
    for (at, effect) in effects.iter().enumerate() {
        match effect {
            Effect::May {
                who,
                effects,
                bind: None,
            } if who.is_you() => found.extend(
                effects
                    .iter()
                    .enumerate()
                    .map(|(inner, effect)| ((at, Some(inner)), effect)),
            ),
            _ => found.push(((at, None), effect)),
        }
    }
    found
}

/// The ability with one step in place of another.
fn with_effect(ability: &Ability, (at, inner): Step, effect: Effect) -> Ability {
    let mut standing = ability.clone();
    if let Ability::Spell { effects, .. }
    | Ability::Activated { effects, .. }
    | Ability::Loyalty { effects, .. }
    | Ability::Triggered { effects, .. } = &mut standing
        && let Some(step) = effects.get_mut(at)
    {
        match (step, inner) {
            (Effect::May { effects, .. }, Some(inner)) => {
                if let Some(step) = effects.get_mut(inner) {
                    *step = effect;
                }
            }
            (step, None) => *step = effect,
            _ => {}
        }
    }
    standing
}

/// Whether the effect has a piece the writers have no words for: a duration other than the turn's, a type it adds, a
/// player other than you gaining control, or objects of the trigger event.
fn needs_words(affected: &Ref, mods: &[Modification], duration: &Duration) -> bool {
    let turn = matches!(
        duration,
        Duration::UntilEndOfTurn | Duration::UntilYourNextTurn | Duration::UntilYourNextUpkeep
    );
    let types = mods.iter().any(|change| {
        matches!(
            change,
            Modification::AddSubtype(_) | Modification::AddType(_)
        )
    });
    let other_player = matches!(mods, [Modification::SetController(new)] if *new != Ref::You);
    let event_objects = matches!(
        affected,
        Ref::Dealer | Ref::Triggering | Ref::TriggeringFirst
    ) || blockers(affected);
    !turn || types || other_player || event_objects
}

/// Whether the change is a stand-in of this writer, whose words the writers give without it.
fn is_stand_in(mods: &[Modification], duration: &Duration) -> bool {
    *duration == Duration::UntilEndOfTurn
        && matches!(
            mods,
            [Modification::ModifyPT {
                power: Amount::Fixed(7),
                toughness: Amount::Fixed(13),
            } | Modification::SetController(Ref::You)]
        )
}

/// Whether the objects are the creatures blocking the card.
fn blockers(affected: &Ref) -> bool {
    matches!(affected, Ref::Each(Selector(preds))
        if preds.contains(&Pred::Blocks(Ref::This)) && preds.len() <= 2)
}

/// The writers' words for the same objects getting +7/+13 until end of turn, with the effect's predicate and duration in
/// the stand-in's place.
fn changed_in_place(
    ability: &Ability,
    at: Step,
    affected: &Ref,
    mods: &[Modification],
    duration: &Duration,
    written: fn(&Ability) -> Vec<String>,
    found: &mut Vec<String>,
) {
    let stand_in = Effect::Continuous {
        affected: affected.clone(),
        mods: vec![Modification::ModifyPT {
            power: Amount::Fixed(7),
            toughness: Amount::Fixed(13),
        }],
        duration: Duration::UntilEndOfTurn,
    };
    for text in written(&with_effect(ability, at, stand_in)) {
        for (words, plural) in STAND_IN {
            let Some(place) = text.find(words) else {
                continue;
            };
            if garbled_option(&text[..place]) {
                continue;
            }
            let land = lands(ability, affected);
            // "that's still a land" only where the objects are lands.
            let predicates = predicates(mods, plural);
            for predicate in predicates
                .iter()
                .filter(|text| land || !text.contains(" still "))
            {
                found.extend(in_place(&text, place, words, predicate, duration));
                // Targets in a group each change: "up to three target lands you control each become 2/2 creatures".
                let clause = text[..place].rsplit(['.', ',']).next().unwrap_or("");
                if plural && clause.contains("target ") {
                    let each = format!("each {predicate}");
                    found.extend(in_place(&text, place, words, &each, duration));
                }
            }
            for animation in animations(mods, plural) {
                for animation in [animation.clone(), format!("each {animation}")] {
                    found.extend(still_land(
                        &text,
                        place,
                        (words, plural),
                        &animation,
                        duration,
                        land,
                    ));
                }
            }
        }
    }
}

/// Whether a "you may" runs into the stand-in's subject in one sentence without "have": "you may Treasures you control get
/// +7/+13" is no print's wording.
fn garbled_option(head: &str) -> bool {
    head.rfind("you may ").is_some_and(|at| {
        let rest = &head[at + "you may ".len()..];
        !rest.starts_with("have ") && !rest.contains(". ")
    })
}

/// The stand-in text with the predicate in place of the stand-in's words at `place` and the duration in place of the
/// stand-in's, after the predicate or before the sentence.
fn in_place(
    text: &str,
    place: usize,
    words: &str,
    predicate: &str,
    duration: &Duration,
) -> Vec<String> {
    let mut found = Vec::new();
    let tail = &text[place + words.len()..];
    if let Some(rest) = tail.strip_prefix(UNTIL) {
        let start = [". ", "— "]
            .iter()
            .filter_map(|stop| text[..place].rfind(stop).map(|at| at + stop.len()))
            .max();
        let subject = start.map_or("", |start| &text[start..place]);
        for back in backs(duration) {
            found.push(format!("{}{predicate}{back}{rest}", &text[..place]));
        }
        // The duration before the sentence when the subject opens it: "Until end of turn, ~ becomes a Dragon ...".
        if let Some(start) = start
            && !subject.contains(", ")
        {
            for front in fronts(duration).iter().filter(|front| !front.is_empty()) {
                found.push(format!(
                    "{}{front}{}{predicate}{rest}",
                    &text[..start],
                    lowered_first(subject)
                ));
            }
        }
    }
    let lower = FRONT.to_lowercase();
    for (front_words, upper) in [(FRONT, true), (lower.as_str(), false)] {
        let Some(front_at) = text[..place].rfind(front_words) else {
            continue;
        };
        let (head, middle) = (
            &text[..front_at],
            &text[front_at + front_words.len()..place],
        );
        for front in fronts(duration) {
            let sentence = format!("{front}{middle}{predicate}{tail}");
            let sentence = if upper {
                capitalize(&sentence)
            } else {
                lowered_first(&sentence)
            };
            found.push(format!("{head}{sentence}"));
        }
    }
    found
}

/// The stand-in text with a land made a creature in place of the stand-in's words, the sentence that it is still a land
/// after it.
fn still_land(
    text: &str,
    place: usize,
    (words, plural): (&str, bool),
    animation: &str,
    duration: &Duration,
    land: bool,
) -> Vec<String> {
    let Some(rest) = text[place + words.len()..].strip_prefix(UNTIL) else {
        return Vec::new();
    };
    let start = text[..place].rfind(". ").map_or(0, |at| at + 2);
    let subject = &text[start..place];
    let still = if !land && !subject.contains("land") {
        return Vec::new();
    } else if plural {
        ". They're still lands"
    } else {
        ". It's still a land"
    };
    let mut found: Vec<String> = backs(duration)
        .into_iter()
        .map(|back| format!("{}{animation}{back}{still}{rest}", &text[..place]))
        .collect();
    // "Until your next turn, it becomes a 5/5 Elemental creature with haste. It's still a land."
    if start > 0 && !subject.contains(", ") {
        for front in fronts(duration).iter().filter(|front| !front.is_empty()) {
            found.push(format!(
                "{}{front}{}{animation}{still}{rest}",
                &text[..start],
                lowered_first(subject)
            ));
        }
    }
    found
}

/// Whether the objects the change applies to are lands: a land target, a group of lands.
fn lands(ability: &Ability, affected: &Ref) -> bool {
    let land = Pred::Type(CardType::Land);
    let named = |preds: &[Pred]| {
        preds.iter().any(|pred| {
            *pred == land
                || matches!(pred, Pred::Subtype(kind) if super::cp3_continuous::is_basic_land_type(kind))
        })
    };
    match affected {
        Ref::Target(index) => targets_of(ability).get(usize::from(*index)).is_some_and(
            |spec| matches!(&spec.what, Targetable::Object(Selector(preds)) if named(preds)),
        ),
        Ref::Each(Selector(preds)) => named(preds),
        _ => false,
    }
}

/// The text with its first letter in lower case.
fn lowered_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

/// The predicates of the change: the static ability's words in any order of its parts, with the verbs of change and
/// without, and the types it gives in one phrase ("becomes a 2/2 Warrior creature").
fn predicates(mods: &[Modification], plural: bool) -> Vec<String> {
    let mut found = Vec::new();
    let mut orders = vec![mods.to_vec()];
    if let [first, second] = mods {
        orders.push(vec![second.clone(), first.clone()]);
    }
    if let [first, second, third] = mods {
        orders.push(vec![third.clone(), second.clone(), first.clone()]);
    }
    for order in &orders {
        for predicate in super::statics::predicate_variants(order, plural, false, true) {
            found.add_new([changed(&predicate), predicate]);
        }
    }
    for text in kinds(mods, plural) {
        if (text.contains(" in addition to ") || text.contains(" still ")) && !found.contains(&text)
        {
            found.push(text);
        }
    }
    if let [Modification::DoesntUntap] = mods {
        found.push(if plural {
            "don't untap during their controllers' untap steps".to_owned()
        } else {
            "doesn't untap during its controller's untap step".to_owned()
        });
    }
    found
}

/// A land made a creature in one phrase, said only with the sentence that it is still a land: "become 2/2 Warrior
/// creatures until end of turn. They're still lands." Without it the phrase sets the card types (CR 205.1a).
fn animations(mods: &[Modification], plural: bool) -> Vec<String> {
    kinds(mods, plural)
        .into_iter()
        .filter(|text| !text.contains(" in addition to ") && !text.contains(" still "))
        .collect()
}

/// The types the change gives in one phrase, with the colors it sets and the keywords it adds: an object made a
/// creature "becomes a 2/2 Warrior creature" ("artifact creatures with base power and toughness 5/5", "a Treefolk
/// creature with haste"), other types "become a blue Crab in addition to its other types and gains hexproof".
fn kinds(mods: &[Modification], plural: bool) -> Vec<String> {
    let mut stats = None;
    let (mut colors, mut subtypes, mut types, mut keywords) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for change in mods {
        match change {
            Modification::SetPT {
                power: Amount::Fixed(power),
                toughness: Amount::Fixed(toughness),
            } => stats = Some(format!("{power}/{toughness}")),
            Modification::SetColors(set) => colors.extend(
                set.iter()
                    .map(|color| super::selectors::color_name(*color).to_lowercase()),
            ),
            Modification::AddSubtype(kind) => subtypes.push(kind.0.clone()),
            Modification::AddType(kind) => {
                types.push(super::selectors::type_name(*kind).to_lowercase());
            }
            Modification::AddKeyword(keyword) => keywords
                .push(super::selectors::keyword_text(keyword).map(|word| word.to_lowercase())),
            _ => return Vec::new(),
        }
    }
    let keywords: Option<Vec<String>> = keywords.into_iter().collect();
    let Some(keywords) = keywords else {
        return Vec::new();
    };
    if subtypes.len() + types.len() < 2 && stats.is_none() && colors.is_empty() {
        return Vec::new();
    }
    let creature = types.iter().any(|kind| kind == "creature");
    types.retain(|kind| kind != "creature");
    let (verb, s) = if plural {
        ("become", "s")
    } else {
        ("becomes", "")
    };
    let mut found = Vec::new();
    if creature {
        let words = |stats: Option<&str>| -> String {
            let mut parts: Vec<String> = stats.map(str::to_owned).into_iter().collect();
            parts.extend(colors.iter().cloned());
            parts.extend(subtypes.iter().cloned());
            parts.extend(types.iter().cloned());
            parts.push(format!("creature{s}"));
            let phrase = parts.join(" ");
            if plural {
                phrase
            } else {
                format!("{} {phrase}", article(&phrase))
            }
        };
        let with = |extra: Option<String>| -> String {
            let mut parts: Vec<String> = keywords.clone();
            parts.extend(extra);
            if parts.is_empty() {
                String::new()
            } else {
                format!(" with {}", parts.join(" and "))
            }
        };
        let mut phrases = vec![format!("{verb} {}{}", words(stats.as_deref()), with(None))];
        if let Some(stats) = &stats {
            let base = format!("base power and toughness {stats}");
            phrases.push(format!("{verb} {}{}", words(None), with(Some(base))));
        }
        // The types it keeps said after the phrase: "in addition to its other types", "that's still a land".
        let (their, still) = if plural {
            ("their", "that are still lands")
        } else {
            ("its", "that's still a land")
        };
        for phrase in phrases {
            found.push(format!("{phrase} in addition to {their} other types"));
            found.push(format!("{phrase} {still}"));
            found.push(phrase);
        }
        return found;
    }
    if stats.is_some() {
        return Vec::new();
    }
    found.push(other_types(&colors, &subtypes, &types, &keywords, plural));
    found
}

/// Types other than creature added in one phrase: "becomes a blue Crab in addition to its other types and gains hexproof".
fn other_types(
    colors: &[String],
    subtypes: &[String],
    types: &[String],
    keywords: &[String],
    plural: bool,
) -> String {
    let (verb, s) = if plural {
        ("become", "s")
    } else {
        ("becomes", "")
    };
    let mut parts = colors.to_vec();
    parts.extend(subtypes.iter().map(|kind| {
        if plural {
            super::subtypes::plural_subtype(kind)
        } else {
            kind.clone()
        }
    }));
    parts.extend(types.iter().map(|kind| format!("{kind}{s}")));
    let phrase = parts.join(" ");
    let phrase = if plural {
        phrase
    } else {
        format!("{} {phrase}", article(&phrase))
    };
    let their = if plural { "their" } else { "its" };
    let gains = if plural { "gain" } else { "gains" };
    let text = format!("{verb} {phrase} in addition to {their} other types");
    if keywords.is_empty() {
        text
    } else {
        format!("{text} and {gains} {}", keywords.join(" and "))
    }
}

/// The predicate with the verbs of change at the start of each of its parts: "has" as "gains", "is a" as "becomes a";
/// base power and toughness stay "has".
fn changed(predicate: &str) -> String {
    const SWAPS: [(&str, &str); 8] = [
        ("has base power", "has base power"),
        ("have base power", "have base power"),
        ("has ", "gains "),
        ("have ", "gain "),
        ("is a ", "becomes a "),
        ("is an ", "becomes an "),
        ("are ", "become "),
        ("is ", "is "),
    ];
    let mut out = String::new();
    let mut rest = predicate;
    let mut quoted = false;
    let mut start = true;
    while !rest.is_empty() {
        if start
            && !quoted
            && let Some((from, to)) = SWAPS.iter().find(|(from, _)| rest.starts_with(from))
        {
            out.push_str(to);
            rest = &rest[from.len()..];
            start = false;
            continue;
        }
        let Some(next) = rest.chars().next() else {
            break;
        };
        if next == '"' {
            quoted = !quoted;
        }
        out.push(next);
        rest = &rest[next.len_utf8()..];
        start = !quoted && (out.ends_with(", ") || out.ends_with(" and "));
    }
    out
}

/// The duration's words after the predicate.
fn backs(duration: &Duration) -> Vec<String> {
    let words: &[&str] = match duration {
        Duration::Forever => &[""],
        Duration::UntilEndOfTurn => &[" until end of turn", " this turn"],
        Duration::UntilYourNextTurn => &[" until your next turn"],
        Duration::UntilYourNextUpkeep => &[" until your next upkeep"],
        Duration::UntilEndOfCombat => &[" this combat", " until end of combat"],
        Duration::WhileYouControlSource => &[" for as long as you control ~"],
        Duration::WhileSourceOnBattlefield => &[" for as long as ~ remains on the battlefield"],
        Duration::Ce7UntilSourceLeaves => &[" until ~ leaves the battlefield"],
        Duration::WhileSourceTapped => &[" for as long as ~ remains tapped"],
        Duration::WhileHasCounter(counter) => {
            let Some(kind) = super::counters::kind_text(counter) else {
                return Vec::new();
            };
            let counter = format!("{} {kind} counter", article(kind));
            return vec![
                format!(" for as long as it has {counter} on it"),
                format!(" for as long as that creature has {counter} on it"),
            ];
        }
        _ => &[],
    };
    words.iter().map(|word| (*word).to_owned()).collect()
}

/// The duration's words before the sentence, a comma after them.
fn fronts(duration: &Duration) -> Vec<String> {
    match duration {
        Duration::Forever => vec![String::new()],
        // The print opens with "As long as", never "For as long as":
        // "As long as this enchantment remains on the battlefield, ...".
        Duration::WhileSourceOnBattlefield => {
            vec!["As long as ~ remains on the battlefield, ".to_owned()]
        }
        _ => backs(duration)
            .into_iter()
            .filter(|back| !back.starts_with(" this "))
            .map(|back| format!("{}, ", capitalize(back.trim_start())))
            .collect(),
    }
}

/// A change of control: the writers' words for the objects with "gain control of", the player and the duration in
/// place; or the whole sentence in the effect's place.
fn controlled(
    ability: &Ability,
    at: Step,
    affected: &Ref,
    new: &Ref,
    duration: &Duration,
    written: fn(&Ability) -> Vec<String>,
    found: &mut Vec<String>,
) {
    let players = players(ability, new);
    if players.is_empty() {
        return;
    }
    let stand_in = Effect::Continuous {
        affected: affected.clone(),
        mods: vec![Modification::SetController(Ref::You)],
        duration: Duration::UntilEndOfTurn,
    };
    for text in written(&with_effect(ability, at, stand_in)) {
        for lead in ["gain control of ", "Gain control of "] {
            let Some(place) = text.find(lead) else {
                continue;
            };
            let rest = &text[place + lead.len()..];
            let Some(until) = rest.find(UNTIL) else {
                continue;
            };
            let (object, tail) = (&rest[..until], &rest[until + UNTIL.len()..]);
            for player in &players {
                for back in backs(duration) {
                    let sentence = format!("{player}{object}{back}");
                    let sentence = if lead.starts_with('G') {
                        capitalize(&sentence)
                    } else {
                        sentence
                    };
                    found.push(format!("{}{sentence}{tail}", &text[..place]));
                }
            }
        }
    }
    let mut sentences = Vec::new();
    for object in objects(ability, affected) {
        for player in &players {
            for back in backs(duration) {
                sentences.push(format!("{player}{object}{back}"));
            }
            for front in fronts(duration) {
                sentences.push(format!("{front}{player}{object}"));
            }
        }
    }
    own_sentence(ability, at, &sentences, written, found);
}

/// The words for a player gaining control, up to "of".
fn players(ability: &Ability, new: &Ref) -> Vec<String> {
    let when = match ability {
        Ability::Triggered { when, .. } => Some(when),
        _ => None,
    };
    let words: Vec<&str> = match new {
        Ref::You => vec!["gain control of "],
        Ref::Triggering => match when {
            // The player dealt damage or casting the spell; a creature dealt damage controls nothing.
            Some(TriggerPattern::DealsDamage { to, .. }) if !matches!(to, Some(Ref::Each(_))) => {
                vec!["that player gains control of "]
            }
            Some(TriggerPattern::SpellCast { .. }) => vec!["that player gains control of "],
            _ => Vec::new(),
        },
        Ref::ControllerOf(of) if **of == Ref::Dealer => match when {
            Some(TriggerPattern::DealsDamage {
                to: Some(Ref::You),
                combat: Some(true),
                ..
            }) => vec![
                "that creature's controller gains control of ",
                "the attacking player gains control of ",
            ],
            Some(TriggerPattern::DealsDamage { .. }) => {
                vec!["that creature's controller gains control of "]
            }
            Some(TriggerPattern::BecomesTarget { .. }) => {
                vec!["that spell or ability's controller gains control of "]
            }
            _ => Vec::new(),
        },
        Ref::Target(index) => match targets_of(ability)
            .get(usize::from(*index))
            .map(|spec| &spec.what)
        {
            Some(Targetable::Opponent) => vec!["target opponent gains control of "],
            Some(Targetable::Player) => vec!["target player gains control of "],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    words.into_iter().map(str::to_owned).collect()
}

/// The words for objects of the trigger event or of the card that the writers name no other way: the creature a damage
/// trigger's source dealt damage to is "the other creature".
fn objects(ability: &Ability, affected: &Ref) -> Vec<String> {
    let damage = matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::DealsDamage { .. },
            ..
        }
    );
    match affected {
        Ref::This => vec!["~".to_owned()],
        Ref::Triggering if damage => {
            vec!["that creature".to_owned(), "the other creature".to_owned()]
        }
        Ref::Triggering | Ref::TriggeringFirst => vec!["that creature".to_owned()],
        _ if blockers(affected) => vec![
            "all creatures blocking ~".to_owned(),
            "all creatures blocking it".to_owned(),
        ],
        Ref::Each(Selector(preds))
            if preds.iter().any(|pred| matches!(pred, Pred::TargetedBy(_))) =>
        {
            vec!["that creature".to_owned()]
        }
        Ref::Each(selector) => phrase_text(selector, Form::All)
            .map_or_else(Vec::new, |group| vec![format!("all {group}")]),
        _ => Vec::new(),
    }
}

/// The effect's own sentences when the writers word no change of the same objects: the objects of the trigger event
/// and the card, with the predicate and the duration.
fn own_changes(
    ability: &Ability,
    affected: &Ref,
    mods: &[Modification],
    duration: &Duration,
) -> Vec<String> {
    let mut found = Vec::new();
    for (subject, plural) in subjects(ability, affected) {
        for predicate in predicates(mods, plural) {
            for back in backs(duration) {
                found.push(format!("{subject} {predicate}{back}"));
            }
            for front in fronts(duration) {
                found.push(format!("{front}{subject} {predicate}"));
            }
        }
    }
    found
}

/// The subjects for objects of the trigger event and for the card: "that creature" for the object that did what the
/// trigger waits for ("it" when that object is the one the trigger names), "each creature blocking it".
fn subjects(ability: &Ability, affected: &Ref) -> Vec<(String, bool)> {
    let when = match ability {
        Ability::Triggered { when, .. } => Some(when),
        _ => None,
    };
    let one = |words: &[&str]| -> Vec<(String, bool)> {
        words
            .iter()
            .map(|word| ((*word).to_owned(), false))
            .collect()
    };
    match affected {
        Ref::This => one(&["~", "it"]),
        Ref::Triggering | Ref::TriggeringFirst => one(&["that creature"]),
        Ref::Dealer => match when {
            Some(TriggerPattern::BecomesBlocked { .. }) => {
                one(&["that creature", "the blocking creature"])
            }
            Some(TriggerPattern::Blocks { .. } | TriggerPattern::DealsDamage { .. }) => {
                one(&["it", "that creature"])
            }
            _ => Vec::new(),
        },
        _ if blockers(affected) => vec![
            ("each creature blocking it".to_owned(), false),
            ("each creature blocking ~".to_owned(), false),
            ("creatures blocking it".to_owned(), true),
            ("all creatures blocking ~".to_owned(), true),
        ],
        _ => super::statics::subjects(affected, false),
    }
}

/// The writers' words for the ability with a proliferate in the effect's place, each sentence in the proliferate's.
fn own_sentence(
    ability: &Ability,
    at: Step,
    sentences: &[String],
    written: fn(&Ability) -> Vec<String>,
    found: &mut Vec<String>,
) {
    if sentences.is_empty() || has_proliferate(ability) {
        return;
    }
    let stand_in = Effect::Proliferate {
        who: Ref::You,
        bind: None,
    };
    for text in written(&with_effect(ability, at, stand_in)) {
        for (words, upper) in [("Proliferate", true), ("proliferate", false)] {
            let Some(place) = text.find(words) else {
                continue;
            };
            let (head, tail) = (&text[..place], &text[place + words.len()..]);
            // A sentence of its own stands where a step does, never after "you may".
            if !upper
                && ![", ", "then ", "and "]
                    .iter()
                    .any(|join| head.ends_with(join))
            {
                continue;
            }
            for sentence in sentences {
                let sentence = if upper {
                    capitalize(sentence)
                } else {
                    lowered_first(sentence)
                };
                found.push(format!("{head}{sentence}{tail}"));
            }
        }
    }
}

/// Whether a step of the ability proliferates, so a proliferate stands in for nothing.
fn has_proliferate(ability: &Ability) -> bool {
    effects_of(ability).is_some_and(|effects| {
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::Proliferate { .. }))
    })
}
