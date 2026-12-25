//! gn1q: combat rules of a group, the attached creature or the card itself written back, alone or with the condition
//! they hold under: "Creatures you control can attack as though they didn't have defender", "Each creature you control
//! assigns combat damage equal to its toughness rather than its power", "Enchanted creature's controller may have it
//! assign its combat damage as though it weren't blocked", "As long as ~ has a counter on it, it can attack as though it
//! didn't have defender".

use super::as_long_as;
use super::statics::subjects;
use crate::ability::Ability;
use crate::modify::{Blocking, CombatQuirk, GameRule, Modification, TapPowerAs};
use crate::seek::Seek as _;
use mtg_core::card::CardType;

use super::selectors::{Form, phrase_text};
use super::triggers::article;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::value::{Amount, Cmp, Condition, StatKind, TallyEvent};

/// What a combat rule says of its subject, after it: "can attack as though it didn't have defender".
fn predicate(quirk: &CombatQuirk, plural: bool) -> Option<String> {
    let (it, its, s) = if plural {
        ("they", "their", "")
    } else {
        ("it", "its", "s")
    };
    Some(match quirk {
        CombatQuirk::AttackDespiteDefender => {
            format!("can attack as though {it} didn't have defender")
        }
        CombatQuirk::AttackAsThoughHaste => format!("can attack as though {it} had haste"),
        CombatQuirk::AssignsByToughness => {
            format!("assign{s} combat damage equal to {its} toughness rather than {its} power")
        }
        CombatQuirk::MustBeBlocked(Blocking::AtLeastOne) => "must be blocked if able".to_owned(),
        CombatQuirk::AssignsNoCombatDamage => format!("assign{s} no combat damage"),
        CombatQuirk::BlockWhileTapped => format!("can block as though {it} were untapped"),
        CombatQuirk::CrewPower(TapPowerAs::Toughness) => {
            format!("crew{s} Vehicles using {its} toughness rather than {its} power")
        }
        CombatQuirk::CrewPower(TapPowerAs::Plus(more)) => {
            format!("crew{s} Vehicles as though {its} power were {more} greater")
        }
        CombatQuirk::TapPower(TapPowerAs::Toughness) => format!(
            "saddle{s} Mounts and crew{s} Vehicles using {its} toughness rather than {its} power"
        ),
        _ => return None,
    })
}

/// The sentences with their subject first: "Creatures you control can attack as though they didn't have defender".
fn sentences(who: &Ref, quirk: &CombatQuirk) -> Vec<(String, bool)> {
    if *quirk == CombatQuirk::AssignsAsUnblocked {
        return unblocked(who);
    }
    // Staff of the Ages: every creature with a landwalk ability is blocked as though it had none.
    if *quirk == CombatQuirk::IgnoreAllLandwalk
        && *who == Ref::Each(Selector(vec![Pred::Type(CardType::Creature)]))
    {
        return vec![(
            "Creatures with landwalk abilities can be blocked as though they didn't have those abilities".to_owned(),
            true,
        )];
    }
    subjects(who, true)
        .into_iter()
        .filter_map(|(subject, plural)| {
            Some((format!("{subject} {}", predicate(quirk, plural)?), plural))
        })
        .collect()
}

/// "You may have ~ assign its combat damage as though it weren't blocked", "Enchanted creature's controller may have it
/// assign ...", "for each creature you control, you may have that creature assign ...".
fn unblocked(who: &Ref) -> Vec<(String, bool)> {
    const TAIL: &str = "assign its combat damage as though it weren't blocked";
    match who {
        Ref::This => vec![(format!("You may have ~ {TAIL}"), false)],
        Ref::Attached => ["Enchanted", "Equipped"]
            .iter()
            .map(|how| {
                (
                    format!("{how} creature's controller may have it {TAIL}"),
                    false,
                )
            })
            .collect(),
        Ref::Each(_) => subjects(who, false)
            .into_iter()
            .filter(|(_, plural)| *plural)
            .map(|(group, _)| {
                let group = lower_first(&group);
                (
                    format!(
                        "for each {}, you may have that creature {TAIL}",
                        singular(&group)
                    ),
                    true,
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// "creatures you control" as "creature you control": the group's noun in the singular.
fn singular(group: &str) -> String {
    group.swap_once("creatures", "creature")
}

/// The text with its first letter in lower case.
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

/// Every wording of a combat rule and its condition; empty for any other rule or a quirk with no wording here.
pub(super) fn gn1q_combat_texts(rule: &GameRule, condition: Option<&Condition>) -> Vec<String> {
    let GameRule::Combat { who, quirk } = rule else {
        return Vec::new();
    };
    if condition.is_none()
        && let Some((one, held)) = folded(who)
    {
        return gn1q_combat_texts(
            &GameRule::Combat {
                who: one,
                quirk: quirk.clone(),
            },
            Some(&held),
        );
    }
    let written = sentences(who, quirk);
    let Some(condition) = condition else {
        return written.into_iter().map(|(text, _)| text).collect();
    };
    let mut helds = as_long_as::texts(condition);
    helds.extend(keyword_held(condition));
    helds.extend(counters_held(condition));
    helds.extend(gn1qa_held(condition));
    let mut texts = Vec::new();
    for (sentence, plural) in &written {
        // A condition before the rule names a single subject again as "it": "As long as ~ is monstrous, it can ...".
        let mut fronts = vec![lower_first(sentence)];
        if !plural {
            for noun in ["~ ", "Equipped creature ", "Enchanted creature "] {
                if let Some(rest) = sentence.strip_prefix(noun) {
                    fronts.push(format!("it {rest}"));
                }
            }
        }
        let attached = ["equipped ", "enchanted "]
            .into_iter()
            .find(|word| lower_first(sentence).starts_with(word));
        for held in &helds {
            // The condition names the attached creature with the word the sentence uses.
            let other = ["equipped ", "enchanted "]
                .into_iter()
                .find(|word| held.starts_with(word));
            if other.is_some() && other != attached {
                continue;
            }
            for front in &fronts {
                texts.push(format!("as long as {held}, {front}"));
            }
            texts.push(format!("{sentence} as long as {held}"));
        }
        if *condition == Condition::YourTurn {
            texts.push(format!("During your turn, {}", lower_first(sentence)));
        }
    }
    texts
}

/// "Each creature you control with defender assigns combat damage equal to its toughness rather than its power and can
/// attack as though it didn't have defender.": two combat rules of one subject in one sentence.
pub(super) fn gn1q_combat_pair_texts(first: &Ability, second: &Ability) -> Vec<String> {
    let combat = |ability: &Ability| match ability {
        Ability::Rule {
            rule: GameRule::Combat { who, quirk },
            condition: None,
            from: ZoneKind::Battlefield,
        } => Some((who.clone(), quirk.clone())),
        _ => None,
    };
    let (Some((who, one)), Some((other, two))) = (combat(first), combat(second)) else {
        return Vec::new();
    };
    if who != other {
        return Vec::new();
    }
    let seconds = super::written_variants(second);
    let mut out = Vec::new();
    for plural in [false, true] {
        let (Some(head), Some(tail)) = (predicate(&one, plural), predicate(&two, plural)) else {
            continue;
        };
        for a in super::written_variants(first) {
            let a = a.trim_end_matches('.');
            let Some(subject) = a.strip_suffix(&head) else {
                continue;
            };
            let same = seconds
                .iter()
                .any(|b| b.trim_end_matches('.').strip_suffix(&tail) == Some(subject));
            let text = format!("{subject}{head} and {tail}.");
            if same && !out.contains(&text) {
                out.push(text);
            }
        }
    }
    out
}

/// A group that is the card itself or the attached creature under a quality ("each of ~ with a +1/+1 counter on it",
/// "the equipped creature with defender") as that one object and the quality it must have.
fn folded(who: &Ref) -> Option<(Ref, Condition)> {
    let Ref::Each(Selector(preds)) = who else {
        return None;
    };
    let one = if preds.contains(&Pred::This) {
        Ref::This
    } else if preds.contains(&Pred::Is(Ref::Attached)) {
        Ref::Attached
    } else {
        return None;
    };
    let creature = Pred::Type(CardType::Creature);
    let quality: Vec<Pred> = preds
        .iter()
        .filter(|pred| {
            **pred != Pred::This && **pred != Pred::Is(Ref::Attached) && **pred != creature
        })
        .cloned()
        .collect();
    (!quality.is_empty()).then(|| {
        (
            one.clone(),
            Condition::Matches {
                subject: one,
                selector: Selector(quality),
            },
        )
    })
}

/// "equipped creature has defender": the one creature with a keyword, after "as long as".
fn keyword_held(condition: &Condition) -> Vec<String> {
    let Condition::Matches { subject, selector } = condition else {
        return Vec::new();
    };
    let [Pred::HasKeyword(keyword)] = selector.0.as_slice() else {
        return Vec::new();
    };
    let Some(name) = super::selectors::keyword_text(keyword) else {
        return Vec::new();
    };
    let nouns: &[&str] = match subject {
        Ref::This => &["~"],
        Ref::Attached => &["equipped creature", "enchanted creature"],
        _ => &[],
    };
    nouns
        .iter()
        .map(|noun| format!("{noun} has {name}"))
        .collect()
}

/// "~ has a counter on it", "~ has three or more judgment counters on it": the counters on the card, after "as long as".
fn counters_held(condition: &Condition) -> Vec<String> {
    let Condition::Matches {
        subject: Ref::This,
        selector,
    } = condition
    else {
        return Vec::new();
    };
    match selector.0.as_slice() {
        [Pred::HasAnyCounter] => vec!["~ has a counter on it".to_owned()],
        [Pred::CounterCount { kind, op, to }] => i32::try_from(*to).map_or_default(|to| {
            as_long_as::texts(&Condition::Compare {
                left: Amount::Counters {
                    on: Ref::This,
                    counter: kind.clone(),
                },
                op: *op,
                right: Amount::Fixed(to),
            })
        }),
        _ => Vec::new(),
    }
}

/// "As long as you control three or more artifacts, ~ gets +2/+2 and can attack as though it didn't have defender.": a
/// static or rule and a combat rule of the card under one condition that does not name it; the combat rule may hold
/// the condition in its group ("each of ~ that is monstrous").
pub(super) fn gn1q_held_pair_texts(first: &Ability, second: &Ability) -> Vec<String> {
    let Ability::Rule {
        rule: GameRule::Combat { who, quirk },
        condition,
        from: ZoneKind::Battlefield,
    } = second
    else {
        return Vec::new();
    };
    let (who, held) = match (condition, folded(who)) {
        (Some(held), _) => (who.clone(), held.clone()),
        (None, Some(found)) => found,
        (None, None) => return Vec::new(),
    };
    let rule = Ability::Rule {
        rule: GameRule::Combat {
            who,
            quirk: quirk.clone(),
        },
        condition: Some(held.clone()),
        from: ZoneKind::Battlefield,
    };
    let mut out = super::r303c_writers::r303c_pair_texts(first, &rule, written);
    let (Some(one), Some(two)) = (unconditioned(first), unconditioned(&rule)) else {
        return out;
    };
    let seconds = written(&two);
    for a in written(&one) {
        let Some(a) = a
            .trim_end_matches('.')
            .strip_prefix("~ ")
            .map(str::to_owned)
        else {
            continue;
        };
        for b in &seconds {
            let Some(b) = b.trim_end_matches('.').strip_prefix("~ ") else {
                continue;
            };
            for condition in as_long_as::texts(&held) {
                let text = format!("As long as {condition}, ~ {a} and {b}.");
                if !out.contains(&text) {
                    out.push(text);
                }
            }
        }
    }
    out
}

/// The ability without its condition; `None` for one of another kind or without one.
fn unconditioned(ability: &Ability) -> Option<Ability> {
    let mut twin = ability.clone();
    match &mut twin {
        Ability::Static { condition, .. } | Ability::Rule { condition, .. } => condition.take()?,
        _ => return None,
    };
    Some(twin)
}

/// The wordings of an ability, and "~ has trample" for keywords of the card the keyword line says otherwise.
fn written(ability: &Ability) -> Vec<String> {
    let mut texts = super::written_variants(ability);
    if let Ability::Static {
        affected: Ref::This,
        mods,
        condition: None,
        defining: false,
        from: ZoneKind::Battlefield,
    } = ability
    {
        let names: Option<Vec<String>> = mods
            .iter()
            .map(|modification| match modification {
                Modification::AddKeyword(keyword) => super::selectors::keyword_text(keyword),
                _ => None,
            })
            .collect();
        if let Some(names) = names.filter(|names| names.len() == 1) {
            texts.push(format!("~ has {}", names.join(" and ")));
        }
        if let [
            Modification::ModifyPT {
                power: Amount::Fixed(power),
                toughness: Amount::Fixed(toughness),
            },
        ] = mods.as_slice()
            && *power >= 0
            && *toughness >= 0
        {
            texts.push(format!("~ gets +{power}/+{toughness}"));
        }
    }
    texts
}

/// The conditions a combat rule holds under that `as_long_as` does not word: "you've cast an instant or sorcery spell
/// this turn", "there are two or more counters among creatures you control", "equipped creature's toughness is greater
/// than its power".
fn gn1qa_held(condition: &Condition) -> Vec<String> {
    match condition {
        Condition::Compare {
            left,
            op: Cmp::Ge,
            right: Amount::Fixed(at_least),
        } => u32::try_from(*at_least)
            .ok()
            .filter(|at_least| *at_least >= 1)
            .map_or_default(|at_least| match left {
                Amount::Tally {
                    event: TallyEvent::SpellCast,
                    who: Ref::EachPlayer,
                    filter,
                } => spells_cast(filter, at_least),
                Amount::AnyCounters(Ref::Each(group)) => counters_among(group, at_least),
                _ => Vec::new(),
            }),
        Condition::Matches { subject, selector } => match selector.0.as_slice() {
            [Pred::Test { left, op, right }] => stats_test(subject, left, *op, right),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// A count as a card says it: "two", "11".
fn many(number: u32) -> String {
    super::amounts::count_word(number)
        .filter(|_| number <= 10)
        .map_or_else(|| number.to_string(), str::to_owned)
}

/// "you've cast an instant or sorcery spell this turn", "you've cast two or more spells this turn": the spells the
/// controller cast this turn, counted among every player's casts by "you control".
fn spells_cast(filter: &Selector, at_least: u32) -> Vec<String> {
    let yours = Pred::ControlledBy(Ref::You);
    if !filter.0.contains(&yours) {
        return Vec::new();
    }
    let mut kind = vec![Pred::Spell];
    kind.extend(filter.0.iter().filter(|pred| **pred != yours).cloned());
    let kind = Selector(kind);
    let spells = if at_least == 1 {
        phrase_text(&kind, Form::Subject).map(|one| format!("{} {one}", article(&one)))
    } else {
        phrase_text(&kind, Form::All).map(|all| format!("{} or more {all}", many(at_least)))
    };
    spells.map_or_default(|spells| vec![format!("you've cast {spells} this turn")])
}

/// "there are two or more counters among creatures you control": counters of any kind on the group, all told.
fn counters_among(group: &Selector, at_least: u32) -> Vec<String> {
    let Some(among) = phrase_text(group, Form::All) else {
        return Vec::new();
    };
    let counters = if at_least == 1 {
        "is a counter".to_owned()
    } else {
        format!("are {} or more counters", many(at_least))
    };
    vec![format!("there {counters} among {among}")]
}

/// "equipped creature's toughness is greater than its power": the one creature's power set against its toughness.
fn stats_test(subject: &Ref, left: &Amount, op: Cmp, right: &Amount) -> Vec<String> {
    let stat = |amount: &Amount| match amount {
        Amount::Stat {
            of: Ref::Candidate,
            stat: StatKind::Power,
        } => Some("power"),
        Amount::Stat {
            of: Ref::Candidate,
            stat: StatKind::Toughness,
        } => Some("toughness"),
        _ => None,
    };
    let (Some(left), Some(right)) = (stat(left), stat(right)) else {
        return Vec::new();
    };
    let (more, less) = match op {
        _ if left == right => return Vec::new(),
        Cmp::Gt => (left, right),
        Cmp::Lt => (right, left),
        _ => return Vec::new(),
    };
    let nouns: &[&str] = match subject {
        Ref::This => &["~"],
        Ref::Attached => &["equipped creature", "enchanted creature"],
        _ => &[],
    };
    nouns
        .iter()
        .flat_map(|noun| {
            [
                format!("{noun}'s {more} is greater than its {less}"),
                format!("{noun}'s {less} is less than its {more}"),
            ]
        })
        .collect()
}
