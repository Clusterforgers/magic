//! pe1: the permission to play or cast the cards an earlier step of a resolving spell or ability exiled, milled or chose
//! (checker only), said after the steps before it: "You may play that card this turn.", "Until the end of your next turn,
//! you may play those cards.", "You may cast that card for as long as it remains exiled, and mana of any type can be
//! spent to cast that spell." (CR 601.2, 305.1); and a target card in a graveyard cast as the ability's first step ("you
//! may cast target artifact card from your graveyard this turn"). The exile the permission covers is worded by the other
//! writers or by `pe1_exiles`; the steps after the permission follow as a spell of their own writes them.

use super::super::super::facts::texts as facts_texts;
use super::super::super::selectors::{Form, phrase_text};
use super::super::super::wf27_writers::condition_texts;
use super::super::{capitalize, variants, written_variants};
use super::pe1_exiles::{Run, exile_runs, one_player};
use super::w5b_parts::w5b_graveyard_target;
use crate::ability::Ability;
use crate::compile::read::distinct::Distinct as _;
use crate::effect::Effect;
use crate::modify::{CastPermission, Duration, GameRule, SpendAs};
use crate::refs::{Pred, Ref, Selector, TargetSpec, ZoneKind};
use crate::value::Amount;
use mtg_core::card::CardType;

/// The most wordings taken of the steps around the permission.
const PE1_TAKE: usize = 8;

/// The cards a permission covers, as an earlier step of the ability named them.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Cards {
    /// One card, or several.
    one: bool,
    /// Whether they lie in exile (else in a graveyard).
    exiled: bool,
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
        }
        | Ability::Loyalty {
            targets, effects, ..
        } => Some((targets, effects)),
        _ => None,
    }
}

/// The ability with these targets and steps.
fn with_parts(ability: &Ability, kept_targets: Vec<TargetSpec>, kept: Vec<Effect>) -> Ability {
    let mut part = ability.clone();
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
        *targets = kept_targets;
        *effects = kept;
    }
    part
}

/// The ability with only these steps, and only the targets up to the last they name.
fn with_steps(ability: &Ability, targets: &[TargetSpec], kept: &[Effect]) -> Ability {
    let text = serde_json::to_string(kept).unwrap_or_default();
    let named = (0..targets.len())
        .rev()
        .find(|at| text.contains(&format!("{{\"Target\":{at}}}")))
        .map_or(0, |at| at + 1);
    with_parts(ability, targets[..named].to_vec(), kept.to_vec())
}

/// The wordings of the ability with `sentence` (opening in lower case, without its last period) for all its steps.
fn with_sentence(ability: &Ability, sentence: &str) -> Vec<String> {
    let stand = with_parts(
        ability,
        Vec::new(),
        vec![Effect::Draw {
            bind: None,
            who: Ref::You,
            count: Amount::one(),
        }],
    );
    let mut found: Vec<String> = variants(&stand)
        .iter()
        .filter_map(|text| {
            if let Some(head) = text.strip_suffix("Draw a card.") {
                Some(format!("{head}{}.", capitalize(sentence)))
            } else {
                text.strip_suffix("draw a card.")
                    .map(|head| format!("{head}{sentence}."))
            }
        })
        .collect();
    found.dedup();
    found
}

/// Whether the objects a reference names are one object, as the steps before and the targets say.
fn one_object(what: &Ref, before: &[Effect], targets: &[TargetSpec]) -> Option<bool> {
    match what {
        Ref::Target(at) => {
            let spec = targets.get(usize::from(*at))?;
            Some(spec.bounds.max == Some(Amount::one()))
        }
        Ref::Bound(name) => bound_cards(name, before, targets).map(|cards| cards.one),
        Ref::This | Ref::Triggering => Some(true),
        Ref::Each(_) => Some(false),
        _ => None,
    }
}

/// The cards the step that binds `name` named, the last such step before the permission.
fn bound_cards(name: &str, before: &[Effect], targets: &[TargetSpec]) -> Option<Cards> {
    let (at, step) = before
        .iter()
        .enumerate()
        .rev()
        .find(|(_, step)| binds(step) == Some(name))?;
    let earlier = &before[..at];
    Some(match step {
        Effect::ExileTop { who, count, .. } => Cards {
            one: count.is_one() && one_player(who),
            exiled: true,
        },
        Effect::Exile { what, .. } | Effect::ExileHidden { what, .. } => Cards {
            one: one_object(what, earlier, targets)?,
            exiled: true,
        },
        Effect::LookAtTop { who, count, .. } | Effect::Mill { who, count, .. } => Cards {
            one: count.is_one() && one_player(who),
            exiled: false,
        },
        Effect::Choose { from, count, .. } => {
            let exiled =
                serde_json::to_string(from).is_ok_and(|text| text.contains("{\"In\":\"Exile\"}"));
            Cards {
                one: count.max == Some(Amount::one()),
                exiled,
            }
        }
        _ => return None,
    })
}

/// The name a step binds the cards it moves, looks at or chooses to.
fn binds(step: &Effect) -> Option<&str> {
    match step {
        Effect::ExileTop { bind, .. }
        | Effect::Choose { bind, .. }
        | Effect::LookAtTop { bind, .. } => Some(bind),
        Effect::Exile { bind, .. }
        | Effect::ExileHidden { bind, .. }
        | Effect::Mill { bind, .. } => bind.as_deref(),
        _ => None,
    }
}

/// The cards the permission names (a bound name or a target) and the rest of its selector.
fn covered(permission: &CastPermission) -> Option<(Ref, Vec<Pred>)> {
    let mut rest: Vec<Pred> = Vec::new();
    let mut named = permission.only.clone();
    for pred in &permission.what.0 {
        match pred {
            Pred::Is(reference @ Ref::Bound(_)) if named.is_none() => {
                named = Some(reference.clone());
            }
            Pred::In(ZoneKind::Exile) => {}
            other => rest.push(other.clone()),
        }
    }
    // A land is never cast, so "nonland" in a permission to cast says nothing more.
    let nonland = Pred::Not(Box::new(Pred::Type(CardType::Land)));
    if !permission.play {
        rest.retain(|pred| *pred != nonland);
    }
    Some((named?, rest))
}

/// Whether the permission says nothing these sentences leave unsaid.
fn plain(permission: &CastPermission) -> bool {
    permission.who == Ref::You
        && !permission.flash
        && !permission.once
        && !permission.any_turn
        && permission.additional.is_none()
        && permission.rather.is_none()
        && !permission.any_cast
        && permission.riders.is_empty()
}

/// "that card", "those cards": the ways a sentence names the cards after the step that exiled them.
fn objects(cards: Cards) -> &'static [&'static str] {
    match (cards.one, cards.exiled) {
        (true, true) => &["that card", "it", "the exiled card"],
        (true, false) => &["that card", "it"],
        (false, true) => &[
            "those cards",
            "them",
            "the exiled cards",
            "those exiled cards",
            "cards exiled this way",
        ],
        (false, false) => &["those cards", "them"],
    }
}

/// The cards said after "from among": "them", "those cards", "the exiled cards".
fn among(cards: Cards) -> &'static [&'static str] {
    if cards.exiled {
        &[
            "them",
            "those cards",
            "the exiled cards",
            "those exiled cards",
            "cards exiled this way",
        ]
    } else {
        &["them", "those cards"]
    }
}

/// What the player does with the cards: "play that card", "cast it", "cast creature spells from among them", "play
/// one of those cards"; with `looks`, "look at and play those cards".
fn acts(cards: Cards, permission: &CastPermission, rest: &[Pred], looks: bool) -> Vec<String> {
    let verb = match (permission.play, looks) {
        (true, false) => "play",
        (false, false) => "cast",
        (true, true) => "look at and play",
        (false, true) => "look at and cast",
    };
    let mut out = Vec::new();
    match (permission.limit, rest.is_empty()) {
        (None, true) => {
            out.extend(
                objects(cards)
                    .iter()
                    .map(|object| format!("{verb} {object}")),
            );
            if !cards.one && !looks {
                let spells = if permission.play {
                    "play lands and cast spells"
                } else {
                    "cast spells"
                };
                out.extend(
                    among(cards)
                        .iter()
                        .map(|cards| format!("{spells} from among {cards}")),
                );
            }
        }
        (Some(1), true) if !cards.one => {
            out.extend(
                ["one of them", "one of those cards"]
                    .iter()
                    .map(|object| format!("{verb} {object}")),
            );
        }
        (None, false) if !cards.one && !permission.play && !looks => {
            let mut with_spell = vec![Pred::Spell];
            with_spell.extend(rest.iter().cloned());
            if let Some(spells) = phrase_text(&Selector(with_spell), Form::All) {
                out.extend(
                    among(cards)
                        .iter()
                        .map(|cards| format!("cast {spells} from among {cards}")),
                );
            }
        }
        // "you may cast it if it's a creature spell": the one card cast only as a spell of the kinds.
        (None, false) if cards.one && !permission.play && !looks => {
            if let Some(kind) = phrase_text(&Selector(rest.to_vec()), Form::Subject) {
                let article = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
                    "an"
                } else {
                    "a"
                };
                out.extend(
                    objects(cards)
                        .iter()
                        .map(|object| format!("cast {object} if it's {article} {kind} spell")),
                );
            }
        }
        _ => {}
    }
    out
}

/// The words of the duration said after the sentence and before it, for the cards.
fn durations(duration: &Duration, cards: Cards) -> (Vec<&'static str>, Vec<&'static str>) {
    match duration {
        Duration::UntilEndOfTurn => (
            vec!["this turn", "until end of turn"],
            vec!["Until end of turn"],
        ),
        Duration::UntilEndOfYourNextTurn => (
            vec!["until the end of your next turn"],
            vec!["Until the end of your next turn"],
        ),
        Duration::UntilYourNextTurn => (vec!["until your next turn"], vec!["Until your next turn"]),
        Duration::UntilYourNextEndStep => (
            vec!["until your next end step"],
            vec!["Until your next end step"],
        ),
        Duration::UntilYourNextUpkeep => (
            vec!["until the beginning of your next upkeep"],
            vec!["Until the beginning of your next upkeep"],
        ),
        Duration::WhileYouControlSource => (
            vec!["for as long as you control ~"],
            vec!["For as long as you control ~"],
        ),
        Duration::Clread17UntilExilesAnother if cards.exiled && cards.one => {
            (vec!["until you exile another card with ~"], Vec::new())
        }
        // A card that leaves exile is a new object the permission no longer covers (CR 400.7).
        Duration::Forever if cards.exiled && cards.one => (
            vec![
                "for as long as it remains exiled",
                "for as long as that card remains exiled",
            ],
            vec![
                "For as long as it remains exiled",
                "For as long as that card remains exiled",
            ],
        ),
        Duration::Forever if cards.exiled => (
            vec![
                "for as long as they remain exiled",
                "for as long as those cards remain exiled",
            ],
            vec![
                "For as long as they remain exiled",
                "For as long as those cards remain exiled",
            ],
        ),
        _ => (Vec::new(), Vec::new()),
    }
}

/// The mana the spells may be paid with, said after the permission: ", and mana of any type can be spent to cast that
/// spell" (CR 609.4b).
fn mana_words(spend: SpendAs, cards: Cards) -> Vec<String> {
    let (mana, kind) = match spend {
        SpendAs::Normal => return vec![String::new()],
        SpendAs::AnyType => ("mana", "type"),
        SpendAs::AnyColor => ("mana", "color"),
        SpendAs::ColorlessAsAnyColor => ("colorless mana", "color"),
        SpendAs::SnowAsAnyColor => ("mana from snow sources", "color"),
    };
    let spells: &[&str] = if cards.one {
        &["that spell", "it"]
    } else {
        &["those spells", "them"]
    };
    let mut out = Vec::new();
    for spell in spells {
        let spend_it =
            format!("you may spend {mana} as though it were mana of any {kind} to cast {spell}");
        out.push(format!(", and {spend_it}"));
        out.push(format!(" and {spend_it}"));
        if spend == SpendAs::AnyType {
            out.push(format!(
                ", and mana of any type can be spent to cast {spell}"
            ));
            out.push(format!(
                " and mana of any type can be spent to cast {spell}"
            ));
        }
    }
    out.push(format!(
        ". If you cast a spell this way, you may spend {mana} as though it were mana of any {kind} to cast it"
    ));
    if spend == SpendAs::AnyType {
        out.push(
            ". If you cast a spell this way, mana of any type can be spent to cast it".to_owned(),
        );
        out.push(". Mana of any type can be spent to cast a spell this way".to_owned());
        out.push(". Mana of any type can be spent to cast spells this way".to_owned());
    }
    out
}

/// The sentences of the permission, without the last period.
fn sentences(
    cards: Cards,
    permission: &CastPermission,
    rest: &[Pred],
    duration: &Duration,
    looks: bool,
) -> Vec<String> {
    if !plain(permission) {
        return Vec::new();
    }
    let acts = acts(cards, permission, rest, looks);
    let (mut after, mut before) = durations(duration, cards);
    // A condition on the turn stands before the sentence and says the whole duration: "During any turn you attacked
    // with a token, you may play that card."; any other follows the act: "you may play it if you control a Kavu".
    let mut turns: Vec<String> = Vec::new();
    let mut ifs: Vec<String> = vec![String::new()];
    if let Some(when) = &permission.when {
        let mut said = facts_texts(when);
        said.add_new(condition_texts(when));
        turns = said
            .iter()
            .filter_map(|text| text.strip_suffix(" this turn"))
            .map(|text| format!("During any turn {text}"))
            .collect();
        ifs = said
            .iter()
            .filter(|text| !text.ends_with(" this turn"))
            .map(|text| format!(" if {text}"))
            .collect();
        if !turns.is_empty() {
            if *duration != Duration::Forever || !cards.exiled {
                return Vec::new();
            }
            (after, before) = (Vec::new(), Vec::new());
        }
    }
    let free = match (permission.free, cards.one) {
        (false, _) => "",
        (true, true) => " without paying its mana cost",
        (true, false) => " without paying their mana costs",
    };
    let manas = mana_words(permission.spend_as, cards);
    let mut out = Vec::new();
    for act in &acts {
        for mana in &manas {
            for turn in &turns {
                out.push(format!("{turn}, you may {act}{free}{mana}"));
            }
            for when in &ifs {
                for lead in &before {
                    out.push(format!("{lead}, you may {act}{free}{when}{mana}"));
                }
                for tail in &after {
                    out.push(format!("You may {act}{free} {tail}{when}{mana}"));
                    if !free.is_empty() {
                        out.push(format!("You may {act} {tail}{free}{when}{mana}"));
                    }
                }
            }
        }
    }
    out
}

/// The text with its first letter in upper case.
fn upper_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The wordings of the steps before the permission, each a whole ability text up to its last period, and whether the
/// permission says the look at the cards: as the other writers word them, and with a run at their end that `pe1_exiles`
/// says.
fn openings(ability: &Ability, targets: &[TargetSpec], before: &[Effect]) -> Vec<(String, bool)> {
    let mut found: Vec<(String, bool)> = written_variants(&with_steps(ability, targets, before))
        .into_iter()
        .take(PE1_TAKE)
        .map(|text| (text, false))
        .collect();
    for Run {
        start,
        texts: runs,
        looks,
    } in exile_runs(before, targets)
    {
        let prefix = &before[..start];
        if prefix.is_empty() {
            for run in &runs {
                found.extend(
                    with_sentence(ability, run)
                        .into_iter()
                        .map(|text| (text, looks)),
                );
            }
            continue;
        }
        let heads: Vec<String> = written_variants(&with_steps(ability, targets, prefix))
            .into_iter()
            .take(PE1_TAKE)
            .collect();
        for head in &heads {
            for run in &runs {
                found.push((format!("{head} {}.", upper_first(run)), looks));
                if let Some(bare) = head.strip_suffix('.') {
                    found.push((format!("{bare}, then {run}."), looks));
                }
            }
        }
    }
    found
}

/// "you may cast target artifact card from your graveyard this turn", "choose target artifact card in your graveyard.
/// You may cast that card this turn": the permission as the first step, over its one target, a card in a graveyard.
fn graveyard_target(
    ability: &Ability,
    targets: &[TargetSpec],
    permission: &CastPermission,
    rest: &[Pred],
    duration: &Duration,
) -> Vec<String> {
    let one = Cards {
        one: true,
        exiled: false,
    };
    if targets.len() != 1
        || !rest.is_empty()
        || permission.limit.is_some()
        || permission.spend_as != SpendAs::Normal
        || permission.from != Some(ZoneKind::Graveyard)
        || !plain(permission)
    {
        return Vec::new();
    }
    let verb = if permission.play { "play" } else { "cast" };
    let free = if permission.free {
        " without paying its mana cost"
    } else {
        ""
    };
    let (after, before) = durations(duration, one);
    let Ok(value) = serde_json::to_value(targets) else {
        return Vec::new();
    };
    let mut sentences = Vec::new();
    for target in w5b_graveyard_target(&value) {
        for tail in &after {
            sentences.push(format!(
                "you may {verb} {target} from your graveyard{free} {tail}"
            ));
            sentences.push(format!(
                "choose {target} in your graveyard. You may {verb} that card{free} {tail}"
            ));
        }
        for lead in &before {
            sentences.push(format!(
                "{}, you may {verb} {target} from your graveyard{free}",
                lead.to_lowercase()
            ));
        }
    }
    sentences
        .iter()
        .flat_map(|sentence| with_sentence(ability, sentence))
        .collect()
}

/// Adds the wordings of an ability whose permission covers the cards a step before it exiled, milled or chose, or its
/// one target in a graveyard.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Some((targets, effects)) = steps(ability) else {
        return;
    };
    let Some(at) = effects.iter().position(|step| {
        matches!(
            step,
            Effect::Rule {
                rule: GameRule::MayCast(_),
                ..
            }
        )
    }) else {
        return;
    };
    let (before, rest) = effects.split_at(at);
    let [
        Effect::Rule {
            rule: GameRule::MayCast(permission),
            duration,
        },
        after @ ..,
    ] = rest
    else {
        return;
    };
    let Some((named, kinds)) = covered(permission) else {
        return;
    };
    if before.is_empty() && after.is_empty() && named == Ref::Target(0) {
        let found = graveyard_target(ability, targets, permission, &kinds, duration);
        texts.add_new(found);
        return;
    }
    let Ref::Bound(name) = &named else {
        return;
    };
    // The cards are the ones the last step that binds a name bound: "that card" names nothing older.
    if before.iter().rev().find_map(binds) != Some(name.as_str()) {
        return;
    }
    let Some(cards) = bound_cards(name, before, targets) else {
        return;
    };
    let zone = if cards.exiled {
        ZoneKind::Exile
    } else {
        ZoneKind::Graveyard
    };
    if permission.from != Some(zone) {
        return;
    }
    let tails: Vec<String> = if after.is_empty() {
        vec![String::new()]
    } else {
        let first =
            !serde_json::to_string(&effects[..=at]).is_ok_and(|text| text.contains("{\"Target\":"));
        let spell = Ability::Spell {
            targets: if first { targets.to_vec() } else { Vec::new() },
            effects: after.to_vec(),
        };
        written_variants(&spell)
            .into_iter()
            .take(PE1_TAKE)
            .map(|text| format!(" {text}"))
            .collect()
    };
    let plain_said = sentences(cards, permission, &kinds, duration, false);
    if plain_said.is_empty() {
        return;
    }
    let looked_said = sentences(cards, permission, &kinds, duration, true);
    for (head, looks) in openings(ability, targets, before) {
        let said = if looks { &looked_said } else { &plain_said };
        for sentence in said {
            for tail in &tails {
                let text = format!("{head} {}.{tail}", upper_first(sentence));
                if !texts.contains(&text) {
                    texts.push(text);
                }
            }
        }
    }
}
