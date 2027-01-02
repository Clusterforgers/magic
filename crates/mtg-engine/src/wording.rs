//! Words for what the rules data says, for the prompts of players: a target specification ("up to two target
//! creatures you control"), the event a triggered ability waits for ("When it enters the battlefield"), what a
//! discard or a sacrifice asks ("Discard a card."), a "may" ("Draw a card?") and a choice ("Choose an opponent.").
//!
//! They are hints for a person choosing, not rules: a predicate with no short phrase is left out.

use mtg_cards::effect::{Destination, Effect, Place};
use mtg_cards::refs::{
    AbilityKind, Bounds, Pred, Ref, Selector, TargetSet, TargetSpec, Targetable, ZoneKind,
};
use mtg_cards::trigger::{Step, TriggerPattern};
use mtg_cards::value::{Amount, CastWay, Cmp, Condition, CounterKind, DayNight, StatKind};
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;

use crate::choose::CardsTotal;
use crate::decision::TargetZone;

/// The name of no player in the pattern of a trigger a prevention sets off: "damage is prevented this way".
pub(crate) const THIS_WAY: &str = "~this way";

/// "a" or "an" ahead of `word`.
fn article(word: &str) -> &'static str {
    if word.starts_with(['a', 'e', 'i', 'o', 'u', 'A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    }
}

/// `noun` as one of its kind: "a creature", "an artifact", "another creature" for "other creature".
fn one(noun: &str) -> String {
    match noun.strip_prefix("other ") {
        Some(rest) => format!("another {rest}"),
        None => format!("{} {noun}", article(noun)),
    }
}

/// `text` with its first letter small, for a phrase that goes on another.
pub(crate) fn lower_first(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map_or_default(|first| first.to_lowercase().chain(letters).collect())
}

/// `n` of `noun` with its plural: "1 card", "3 cards".
pub(crate) fn number_of(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {}", plural(noun))
    }
}

fn lower(debug: &impl std::fmt::Debug) -> String {
    format!("{debug:?}").to_lowercase()
}

fn stat_word(stat: StatKind) -> &'static str {
    match stat {
        StatKind::Power => "power",
        StatKind::Toughness => "toughness",
        StatKind::ManaValue => "mana value",
        StatKind::Loyalty => "loyalty",
        StatKind::Colors => "colors",
        StatKind::BasicLandTypes => "basic land types",
        StatKind::Name => "name",
        StatKind::CreatureType => "creature type",
        StatKind::BasePower => "base power",
        StatKind::BaseToughness => "base toughness",
        StatKind::ManaSpent => "mana spent",
        StatKind::ColorsSpent => "colors of mana spent",
        StatKind::TreasureManaSpent => "mana from Treasures spent",
        StatKind::ArtifactManaSpent => "mana from artifact sources spent",
        StatKind::ColoredManaSymbols => "colored mana symbols",
        StatKind::R107GenericMana => "generic mana",
        StatKind::Kicks => "times kicked",
        StatKind::CounterKinds => "kinds of counters",
        StatKind::R374Types => "types",
        StatKind::R374CreatureTypes => "creature types",
        StatKind::R374Bushido => "bushido",
        StatKind::R374Toxic => "total toxic value",
        StatKind::R374ManaCost => "mana cost",
        StatKind::R4700ChosenColors => "chosen colors it is",
        StatKind::R374ColorSet => "color pairs",
        StatKind::Subtypes => "subtypes",
        StatKind::R6018PermanentTypes => "permanent types",
        StatKind::R6104LifePaid => "life paid to activate it",
        StatKind::R6500StationValue => "power it stations with",
        StatKind::R112ModesChosen => "number of times a mode was chosen",
    }
}

fn comparison(stat: StatKind, op: Cmp, to: impl std::fmt::Display) -> String {
    let stat = stat_word(stat);
    match op {
        Cmp::Eq => format!("with {stat} {to}"),
        Cmp::Ne => format!("with {stat} other than {to}"),
        Cmp::Lt => format!("with {stat} less than {to}"),
        Cmp::Le => format!("with {stat} {to} or less"),
        Cmp::Gt => format!("with {stat} greater than {to}"),
        Cmp::Ge => format!("with {stat} {to} or greater"),
    }
}

/// A compared amount in words: a number, or X; `None` for any other amount.
fn compared(to: &Amount) -> Option<String> {
    match to {
        Amount::Fixed(to) => Some(to.to_string()),
        Amount::X => Some("X".to_owned()),
        _ => None,
    }
}

fn counter_count(kind: &str, op: Cmp, to: u32) -> String {
    let number = match op {
        Cmp::Eq => format!("exactly {to}"),
        Cmp::Ne => format!("other than {to}"),
        Cmp::Lt => format!("fewer than {to}"),
        Cmp::Le => format!("{to} or fewer"),
        Cmp::Gt => format!("more than {to}"),
        Cmp::Ge => format!("{to} or more"),
    };
    format!("with {number} {kind} counters on it")
}

fn zone_phrase(kind: ZoneKind, yours: bool) -> String {
    owned_zone_phrase(kind, if yours { "your" } else { "a" })
}

/// The zone `kind` with its owner's word ahead of a zone a player owns: "in an opponent's graveyard".
fn owned_zone_phrase(kind: ZoneKind, whose: &str) -> String {
    let place = match kind {
        ZoneKind::Battlefield => return "on the battlefield".to_owned(),
        ZoneKind::Stack => return "on the stack".to_owned(),
        ZoneKind::Exile => return "in exile".to_owned(),
        ZoneKind::Hand => "hand",
        ZoneKind::Library => "library",
        ZoneKind::Graveyard => "graveyard",
        ZoneKind::Command => "command zone",
        ZoneKind::Outside => return "outside the game".to_owned(),
    };
    format!("in {whose} {place}")
}

/// The card types a permanent can have (CR 110.4).
const PERMANENT_TYPES: [CardType; 6] = [
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Land,
    CardType::Planeswalker,
];

/// "permanent" for a list of card types that names every type a permanent can have, "nonland permanent" for every one
/// but land (the "nonland" left out when the phrase says it already); `None` for any other list.
fn permanent_types(types: &[CardType], nonland_said: bool) -> Option<&'static str> {
    let has = |wanted: &CardType| types.contains(wanted);
    let all_but_land = PERMANENT_TYPES
        .iter()
        .filter(|kind| **kind != CardType::Land)
        .all(has);
    if !all_but_land || types.iter().any(|kind| !PERMANENT_TYPES.contains(kind)) {
        return None;
    }
    Some(if has(&CardType::Land) || nonland_said {
        "permanent"
    } else {
        "nonland permanent"
    })
}

/// The adjective of a state or designation a permanent is in ("tapped", "suspected").
fn state_word(pred: &Pred) -> Option<&'static str> {
    Some(match pred {
        Pred::Tapped => "tapped",
        Pred::Untapped => "untapped",
        Pred::Monstrous => "monstrous",
        Pred::Renowned => "renowned",
        Pred::Prepared => "prepared",
        Pred::Suspected => "suspected",
        Pred::Solved => "solved",
        Pred::Stickered => "stickered",
        Pred::Harnessed => "harnessed",
        Pred::R6008PaidBySpent => "whose mana cost the mana spent could pay",
        Pred::FoughtSinceYourLastUpkeep { .. } => "in combat since your last upkeep",
        Pred::DoubleFaced => "double-faced",
        Pred::Transformed => "transformed",
        Pred::Paired => "paired",
        _ => return None,
    })
}

/// A noun phrase for what a selector matches, split into the part that is pluralised and the part after it:
/// ("tapped creature", "you control").
pub(crate) fn phrase(selector: &Selector) -> (String, String) {
    phrase_of(selector, false)
}

/// [`phrase`] of cards of a zone the sentence names itself: ("white card", ""), ("creature card", "with flying").
fn card_phrase(selector: &Selector) -> (String, String) {
    phrase_of(selector, true)
}

/// [`phrase`], of `cards` when the zone they lie in is said elsewhere.
#[allow(clippy::too_many_lines)]
fn phrase_of(selector: &Selector, cards: bool) -> (String, String) {
    let (mut adjectives, mut nouns, mut tail) = (Vec::new(), Vec::new(), Vec::new());
    let (mut zone, mut yours, mut theirs, mut this) = (None, false, false, false);
    let nonland_said = selector
        .0
        .iter()
        .any(|pred| matches!(pred, Pred::Not(inner) if **inner == Pred::Type(CardType::Land)));
    for pred in &selector.0 {
        match pred {
            Pred::This => this = true,
            Pred::Other => adjectives.push("other".to_owned()),
            Pred::Type(card_type) => nouns.push(lower(card_type)),
            Pred::Subtype(subtype) => nouns.push(subtype.0.clone()),
            Pred::Supertype(supertype) => adjectives.push(lower(supertype)),
            Pred::Color(color) => adjectives.push(lower(color)),
            Pred::Colorless => adjectives.push("colorless".to_owned()),
            Pred::R702185Warped => adjectives.push("warped".to_owned()),
            Pred::Token => adjectives.push("token".to_owned()),
            Pred::Commander => nouns.push("commander".to_owned()),
            Pred::Spell => nouns.push("spell".to_owned()),
            Pred::Ability(AbilityKind::Activated) => nouns.push("activated ability".to_owned()),
            Pred::Ability(AbilityKind::Triggered) => nouns.push("triggered ability".to_owned()),
            Pred::Ability(AbilityKind::Cle2Loyalty) => nouns.push("loyalty ability".to_owned()),
            state if state_word(state).is_some() => {
                adjectives.extend(state_word(state).map(str::to_owned));
            }
            Pred::Not(inner) if matches!(**inner, Pred::Paired) => {
                adjectives.push("unpaired".to_owned());
            }
            Pred::Not(inner) if negated(inner).is_some() => adjectives.extend(negated(inner)),
            Pred::EnteredThisTurn => tail.push("that entered this turn".to_owned()),
            Pred::SummoningSick => tail.push("with summoning sickness".to_owned()),
            Pred::Clread21NewToController => tail.push(
                "its controller hasn't controlled continuously since the turn began".to_owned(),
            ),
            Pred::DiscardedThisTurn => tail.push("that was discarded this turn".to_owned()),
            Pred::MilledThisTurn => tail.push("that was milled this turn".to_owned()),
            Pred::DrawnThisTurn => tail.push("drawn this turn".to_owned()),
            Pred::LastDrawnThisTurn => tail.push("drawn last this turn".to_owned()),
            Pred::HasAdventure => tail.push("that has an Adventure".to_owned()),
            Pred::ArrivedFrom(origin) => tail.push(format!(
                "that was put there from {} this turn",
                zone_phrase(*origin, false)
                    .trim_start_matches("in ")
                    .trim_start_matches("on ")
            )),
            Pred::Attacking => adjectives.push("attacking".to_owned()),
            Pred::AttackingPlayer(Ref::AttachedPlayer) => {
                tail.push("attacking enchanted player".to_owned());
            }
            Pred::AttackingPlayer(Ref::You) => tail.push("attacking you".to_owned()),
            Pred::AttackingAlone => tail.push("attacking alone".to_owned()),
            Pred::Clread22BlockingAlone => tail.push("blocking alone".to_owned()),
            Pred::AttackingBattle => tail.push("attacking a battle".to_owned()),
            Pred::AttackingPlayerOrPlaneswalker(Ref::You) => {
                tail.push("attacking you or a planeswalker you control".to_owned());
            }
            Pred::Blocking => adjectives.push("blocking".to_owned()),
            Pred::Unblocked => adjectives.push("unblocked".to_owned()),
            Pred::Blocked => adjectives.push("blocked".to_owned()),
            Pred::ControlledBy(Ref::You) => tail.push("you control".to_owned()),
            Pred::ControlledBy(Ref::Opponents) => tail.push("an opponent controls".to_owned()),
            Pred::Not(inner) if **inner == Pred::ControlledBy(Ref::You) => {
                tail.push("you don't control".to_owned());
            }
            Pred::OwnedBy(Ref::You) => yours = true,
            Pred::OwnedBy(Ref::Opponents) => theirs = true,
            Pred::In(kind) => zone = Some(*kind),
            Pred::Named(name) => nouns.push(format!("card named {name}")),
            Pred::HasKeyword(keyword) => {
                tail.push(format!("with {}", keyword.shown_name().to_lowercase()));
            }
            Pred::HasKeywordNamed(name) => tail.push(format!("with {}", name.to_lowercase())),
            Pred::HasCounter(kind) => tail.push(format!("with a {} counter on it", kind.name())),
            Pred::WithSticker(kind) => tail.push(format!(
                "with {} {} sticker on it",
                kind.article(),
                kind.word()
            )),
            Pred::HasAnyCounter => tail.push("with a counter on it".to_owned()),
            Pred::CounterCount { kind, op, to } => {
                tail.push(counter_count(kind.name(), *op, *to));
            }
            Pred::Compare { stat, op, to } => {
                tail.extend(compared(to).map(|to| comparison(*stat, *op, to)));
            }
            Pred::AnyOf(any) if any_basic_type(any) => {
                if !nouns.iter().any(|noun| noun == "land") {
                    nouns.push("land".to_owned());
                }
                tail.push("with a basic land type".to_owned());
            }
            Pred::AnyOf(any)
                if any
                    .iter()
                    .all(|p| matches!(p, Pred::Type(_) | Pred::Subtype(_) | Pred::Token)) =>
            {
                nouns.push(any_of_noun(any, nonland_said));
            }
            Pred::AnyOf(any) if on_the_stack(any).is_some() => nouns.extend(on_the_stack(any)),
            Pred::AnyOf(any) => adjectives.extend(either_word(any)),
            Pred::SingleTarget => tail.push("with a single target".to_owned()),
            Pred::TargetsOnlyOnePermanentOrPlayer => {
                tail.push("that targets only a single permanent or player".to_owned());
            }
            Pred::Not(inner) => tail.extend(without(inner)),
            _ => {}
        }
    }
    tail.extend(owner_and_zone(zone, yours, theirs));
    // "instant or sorcery spell": the type stands before what it is a kind of.
    nouns.sort_by_key(|noun| noun == "spell");
    let lies = if cards {
        zone.or(Some(ZoneKind::Exile))
    } else {
        zone
    };
    // "another nonland permanent", never "a nonland other permanent".
    adjectives.sort_by_key(|adjective| adjective != "other");
    adjectives.push(head_noun(&nouns, lies, this));
    (adjectives.join(" "), tail.join(" "))
}

/// The noun of a list of spells and abilities: "spell or ability", "activated or triggered ability", "instant spell or
/// sorcery spell"; `None` for a list that holds anything else.
fn on_the_stack(any: &[Pred]) -> Option<String> {
    let has = |wanted: AbilityKind| {
        any.iter()
            .any(|pred| matches!(pred, Pred::Ability(kind) if *kind == wanted))
    };
    if !any.iter().all(|pred| {
        matches!(
            pred,
            Pred::Spell | Pred::Ability(AbilityKind::Activated | AbilityKind::Triggered)
        )
    }) {
        return None;
    }
    let ability = match (has(AbilityKind::Activated), has(AbilityKind::Triggered)) {
        (true, true) if any.contains(&Pred::Spell) => Some("ability"),
        (true, true) => Some("activated or triggered ability"),
        (true, false) => Some("activated ability"),
        (false, true) => Some("triggered ability"),
        (false, false) => None,
    };
    let words: Vec<&str> = any
        .contains(&Pred::Spell)
        .then_some("spell")
        .into_iter()
        .chain(ability)
        .collect();
    Some(words.join(" or "))
}

/// The noun of a list of card types, subtypes and tokens: "permanent" or "nonland permanent" for the types of a permanent,
/// else "artifact or creature".
fn any_of_noun(any: &[Pred], nonland_said: bool) -> String {
    let types: Vec<CardType> = any
        .iter()
        .filter_map(|p| match p {
            Pred::Type(card_type) => Some(*card_type),
            _ => None,
        })
        .collect();
    if types.len() == any.len()
        && let Some(word) = permanent_types(&types, nonland_said)
    {
        return word.to_owned();
    }
    let words: Vec<String> = any
        .iter()
        .filter_map(|p| match p {
            Pred::Type(card_type) => Some(lower(card_type)),
            Pred::Subtype(subtype) => Some(subtype.0.clone()),
            Pred::Token => Some("token".to_owned()),
            _ => None,
        })
        .collect();
    listed_or(&words)
}

/// Whether a list is the five basic land types, which a card calls "a basic land type".
fn any_basic_type(any: &[Pred]) -> bool {
    let basics = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    any.len() == basics.len()
        && basics.iter().all(|basic| {
            any.iter()
                .any(|pred| matches!(pred, Pred::Subtype(subtype) if subtype.0 == *basic))
        })
}

/// The words as a card lists them: "artifact or creature", "Forest, Plains, or Island".
pub(crate) fn listed_or<W: AsRef<str>>(words: &[W]) -> String {
    let words: Vec<&str> = words.iter().map(AsRef::as_ref).collect();
    match words.as_slice() {
        [rest @ .., last] if rest.len() > 1 => format!("{}, or {last}", rest.join(", ")),
        words => words.join(" or "),
    }
}

/// The owner and zone at the end of a phrase; a zone a player owns names the owner in it: "in an opponent's graveyard".
fn owner_and_zone(zone: Option<ZoneKind>, yours: bool, theirs: bool) -> Vec<String> {
    match zone {
        Some(
            kind @ (ZoneKind::Hand | ZoneKind::Library | ZoneKind::Graveyard | ZoneKind::Command),
        ) if theirs => vec![owned_zone_phrase(kind, "an opponent's")],
        Some(kind) if theirs => vec!["an opponent owns".to_owned(), zone_phrase(kind, yours)],
        Some(kind) => vec![zone_phrase(kind, yours)],
        None if theirs => vec!["an opponent owns".to_owned()],
        None if yours => vec!["you own".to_owned()],
        None => Vec::new(),
    }
}

/// "nonblack", "nonland": the adjective of a negated color or card type; `None` for any other predicate.
fn negated(inner: &Pred) -> Option<String> {
    match inner {
        Pred::Color(color) => Some(format!("non{}", lower(color))),
        Pred::Type(card_type) => Some(format!("non{}", lower(card_type))),
        Pred::Supertype(supertype) => Some(format!("non{}", lower(supertype))),
        Pred::Subtype(subtype) => Some(format!("non-{}", subtype.0)),
        Pred::Token => Some("nontoken".to_owned()),
        Pred::Attacking => Some("nonattacking".to_owned()),
        _ => None,
    }
}

/// "without flying": the end of a phrase for a keyword or a counter something must not have.
fn without(inner: &Pred) -> Option<String> {
    match inner {
        Pred::HasKeyword(keyword) => {
            Some(format!("without {}", keyword.shown_name().to_lowercase()))
        }
        Pred::HasKeywordNamed(name) => Some(format!("without {}", name.to_lowercase())),
        Pred::HasAnyCounter => Some("without counters on it".to_owned()),
        Pred::OwnedBy(Ref::You) => Some("you don't own".to_owned()),
        _ => None,
    }
}

/// "attacking or blocking", "white or black": a list of what a word before the noun says; `None` when it holds anything else.
fn either_word(any: &[Pred]) -> Option<String> {
    let words: Vec<String> = any
        .iter()
        .map(|pred| match pred {
            Pred::Attacking => Some("attacking".to_owned()),
            Pred::Blocking => Some("blocking".to_owned()),
            Pred::Blocked => Some("blocked".to_owned()),
            Pred::Unblocked => Some("unblocked".to_owned()),
            Pred::Color(color) => Some(lower(color)),
            Pred::Colorless => Some("colorless".to_owned()),
            Pred::Supertype(supertype) => Some(lower(supertype)),
            Pred::Not(inner) => negated(inner),
            state => state_word(state).map(str::to_owned),
        })
        .collect::<Option<_>>()?;
    Some(listed_or(&words))
}

/// The noun of a phrase: "permanent" for the source itself, "card" or "permanent" with no noun, and the nouns, with
/// "card" after them for a card outside the battlefield and the stack ("creature card in your graveyard").
fn head_noun(nouns: &[String], zone: Option<ZoneKind>, this: bool) -> String {
    if this {
        "permanent".to_owned()
    } else if nouns.is_empty() {
        if zone.is_some() { "card" } else { "permanent" }.to_owned()
    } else if zone.is_some_and(|kind| !matches!(kind, ZoneKind::Battlefield | ZoneKind::Stack))
        && !nouns
            .iter()
            .any(|noun| noun == "spell" || noun.starts_with("card"))
    {
        format!("{} card", nouns.join(" "))
    } else {
        nouns.join(" ")
    }
}

fn join(head: &str, tail: &str) -> String {
    if tail.is_empty() {
        head.to_owned()
    } else {
        format!("{head} {tail}")
    }
}

/// What a selector matches as a noun phrase: "creature you control".
fn noun(selector: &Selector) -> String {
    let (head, tail) = phrase(selector);
    join(&head, &tail)
}

/// A selector as the subject of a clause: "it" for the source itself, else "a creature you control".
pub(crate) fn subject(selector: &Selector) -> String {
    if selector.0 == [Pred::This] {
        return "it".to_owned();
    }
    let noun = noun(selector);
    one(&noun)
}

/// What stands after "spell" in "a spell from exile", "a spell that targets it": where it was cast from, how and at what;
/// `None` for a quality the noun says.
fn spell_rider(pred: &Pred, by: &Ref) -> Option<String> {
    let from = |zone: &ZoneKind| match zone {
        ZoneKind::Exile => "exile".to_owned(),
        ZoneKind::Hand | ZoneKind::Library if *by == Ref::You => format!("your {}", lower(zone)),
        ZoneKind::Hand | ZoneKind::Library => format!("their {}", lower(zone)),
        ZoneKind::Command => "the command zone".to_owned(),
        zone => one(&lower(zone)),
    };
    let origin = |pred: &Pred| match pred {
        Pred::CastFrom(zone)
        | Pred::WasCast {
            from: Some(zone), ..
        } => Some(from(zone)),
        _ => None,
    };
    let chosen = |pred: &Pred| match pred {
        Pred::Targeting(what) if what.is_empty() => Some("a permanent".to_owned()),
        Pred::Targeting(what) => Some(subject(&on_the_battlefield(what))),
        Pred::TargetsPlayer(Ref::You) => Some("you".to_owned()),
        Pred::TargetsPlayer(Ref::Opponents) => Some("an opponent".to_owned()),
        Pred::TargetsPlayer(Ref::EachPlayer) => Some("a player".to_owned()),
        _ => None,
    };
    match pred {
        Pred::Kicked => Some("that was kicked".to_owned()),
        Pred::XInCost => Some("with {X} in its mana cost".to_owned()),
        Pred::R114TargetsOnlyOne(what) => Some(format!(
            "that targets only {}",
            subject(&on_the_battlefield(what))
        )),
        Pred::Not(inner) => origin(inner).map(|from| format!("from anywhere other than {from}")),
        // A spell of another's hand is not from yours: "from anywhere other than your hand".
        Pred::AnyOf(any) => match any.as_slice() {
            [Pred::Not(from), Pred::Not(own)] if **own == Pred::OwnedBy(Ref::You) => {
                origin(from).map(|from| format!("from anywhere other than {from}"))
            }
            any => {
                let any: Vec<String> = any.iter().map(chosen).collect::<Option<_>>()?;
                Some(format!("that targets {}", listed_or(&any)))
            }
        },
        pred => origin(pred)
            .map(|from| format!("from {from}"))
            .or_else(|| chosen(pred).map(|what| format!("that targets {what}"))),
    }
}

/// The selector without "on the battlefield", which a permanent goes without saying.
fn on_the_battlefield(what: &Selector) -> Selector {
    let said = |pred: &&Pred| **pred != Pred::In(ZoneKind::Battlefield);
    Selector(what.0.iter().filter(said).cloned().collect())
}

/// Who, as the subject of a verb that takes an "s" after a third person: ("you", "") or ("an opponent", "s").
fn who(by: &Ref) -> (&'static str, &'static str) {
    match by {
        Ref::You => ("you", ""),
        Ref::Opponents => ("an opponent", "s"),
        _ => ("a player", "s"),
    }
}

fn kind_of(what: &Targetable) -> (String, String) {
    match what {
        Targetable::AnyTarget => ("target".to_owned(), String::new()),
        Targetable::Player | Targetable::PlayerAmong(_) | Targetable::Clread23AsChosen(_) => {
            ("player".to_owned(), String::new())
        }
        Targetable::Opponent => ("opponent".to_owned(), String::new()),
        Targetable::Object(selector) => phrase(selector),
        Targetable::PerPlayer { players, what } => {
            phrase(&Targetable::c10_dice_per_player_objects(players, what))
        }
        Targetable::Together { what, rule } => {
            let (head, tail) = kind_of(what);
            let rule = match rule {
                TargetSet::SameController => "controlled by the same player".to_owned(),
                TargetSet::DifferentControllers => "controlled by different players".to_owned(),
                TargetSet::DifferentNames => "with different names".to_owned(),
                TargetSet::DifferentManaValues => "with different mana values".to_owned(),
                TargetSet::DifferentPowers => "with different powers".to_owned(),
                TargetSet::DifferentColorSets => "with different colors".to_owned(),
                TargetSet::OneOfEachType(_) => "of different types".to_owned(),
                TargetSet::SameToughness => "with equal toughness".to_owned(),
                TargetSet::SharedCreatureType => "of the creature type of your choice".to_owned(),
                TargetSet::TotalManaValueAtMost(Amount::Fixed(most)) => {
                    format!("with total mana value {most} or less")
                }
                TargetSet::TotalManaValueAtMost(_) => "with total mana value X or less".to_owned(),
                TargetSet::TotalPowerAtMost(Amount::Fixed(most)) => {
                    format!("with total power {most} or less")
                }
                TargetSet::TotalPowerAtMost(_) => "with total power X or less".to_owned(),
                // No rule of targets.
                TargetSet::AllOrNone
                | TargetSet::TotalPowerAtLeast(_)
                | TargetSet::CardTypesAtLeast(_) => String::new(),
            };
            (head, join(&tail, &rule).trim_start().to_owned())
        }
        Targetable::Another { what, .. } => {
            let (head, tail) = kind_of(what);
            (format!("other {head}"), tail)
        }
        Targetable::ChosenBy { what, .. }
        | Targetable::R112OpponentChooses(what)
        | Targetable::AtRandom(what) => kind_of(what),
        Targetable::Either(kinds) => (
            kinds
                .iter()
                .map(|kind| join(&kind_of(kind).0, &kind_of(kind).1))
                .collect::<Vec<_>>()
                .join(" or "),
            String::new(),
        ),
    }
}

/// Where a target of `what` is looked for: a spell or an ability on the stack, a card in the zone its selector names,
/// a player, else a permanent.
pub(crate) fn target_zone(what: &Targetable) -> TargetZone {
    let of_selector = |selector: &Selector| {
        for pred in &selector.0 {
            match pred {
                Pred::Spell | Pred::Ability(_) => return TargetZone::Stack,
                Pred::AnyOf(any) if on_the_stack(any).is_some() => return TargetZone::Stack,
                Pred::In(kind) => {
                    return match kind {
                        ZoneKind::Battlefield => TargetZone::Battlefield,
                        ZoneKind::Stack => TargetZone::Stack,
                        ZoneKind::Graveyard => TargetZone::Graveyard,
                        ZoneKind::Exile => TargetZone::Exile,
                        ZoneKind::Hand
                        | ZoneKind::Library
                        | ZoneKind::Command
                        | ZoneKind::Outside => TargetZone::Elsewhere,
                    };
                }
                _ => {}
            }
        }
        TargetZone::Battlefield
    };
    match what {
        Targetable::AnyTarget => TargetZone::Battlefield,
        Targetable::Player
        | Targetable::Opponent
        | Targetable::PlayerAmong(_)
        | Targetable::Clread23AsChosen(_) => TargetZone::Player,
        Targetable::Object(selector) | Targetable::PerPlayer { what: selector, .. } => {
            of_selector(selector)
        }
        Targetable::Together { what, .. }
        | Targetable::Another { what, .. }
        | Targetable::ChosenBy { what, .. }
        | Targetable::R112OpponentChooses(what)
        | Targetable::AtRandom(what) => target_zone(what),
        Targetable::Either(kinds) => kinds
            .iter()
            .map(target_zone)
            .find(|zone| *zone != TargetZone::Player)
            .unwrap_or(TargetZone::Player),
    }
}

/// What a target of `spec` must be, as a player is told it has none: "a creature spell you control on the stack",
/// "two creatures on the battlefield", "a creature card in a graveyard", "an opponent"; with where it is looked for.
pub(crate) fn target_need(target: &TargetSpec) -> (String, TargetZone) {
    let zone = target_zone(&target.what);
    let words = spec(target);
    let bare = if words == "any target" {
        "a creature, player, planeswalker or battle".to_owned()
    } else {
        let bare = words.replacen("target ", "", 1);
        let counted = [
            "one ", "two ", "three ", "four ", "five ", "up to ", "X ", "another ",
        ]
        .iter()
        .any(|start| bare.starts_with(start))
            || bare.starts_with("any ");
        if counted { bare } else { one(&bare) }
    };
    let place = match zone {
        TargetZone::Stack if !bare.contains("stack") => " on the stack",
        TargetZone::Battlefield if !bare.contains("battlefield") && words != "any target" => {
            " on the battlefield"
        }
        _ => "",
    };
    (format!("{bare}{place}"), zone)
}

/// `words` with "other" ahead of "target", as a card says it: "another target creature", "2 other target creatures".
fn other_first(words: &str) -> String {
    match words.strip_prefix("target other ") {
        Some(rest) => format!("another target {rest}"),
        None => words.replacen("target other ", "other target ", 1),
    }
}

/// A target specification in the words of a card: "target creature you control", "up to two target players",
/// "any target".
pub(crate) fn spec(spec: &TargetSpec) -> String {
    other_first(&spec_words(spec))
}

/// The words of `spec` with "other" where its selector says it.
fn spec_words(spec: &TargetSpec) -> String {
    if let Targetable::Another { what, .. } = &spec.what {
        let inner = self::spec(&TargetSpec {
            what: (**what).clone(),
            ..spec.clone()
        });
        return match inner.strip_prefix("any ") {
            Some(rest) => format!("another {rest}"),
            None if inner.contains("target ") => {
                other_first(&inner.replacen("target ", "target other ", 1))
            }
            None => inner.replacen("target", "other target", 1),
        };
    }
    let (head, tail) = kind_of(&spec.what);
    let any = matches!(spec.what, Targetable::AnyTarget);
    let one = |head: &str| {
        if any {
            "any target".to_owned()
        } else {
            join(&format!("target {head}"), &tail)
        }
    };
    let several = |head: &str| {
        if any {
            "targets".to_owned()
        } else if head.contains(" or ") && !head.ends_with(" spell") {
            join(&format!("target {}", plural(head)), &tail)
        } else {
            join(&format!("target {head}s"), &tail)
        }
    };
    if spec.bounds == Bounds::exactly(&Amount::X) {
        return format!("X {}", several(&head));
    }
    // Of a number that hangs on something ("if this spell was kicked"), the one that asks for a target.
    let asked = |amount: &Amount| match amount {
        Amount::When {
            then, otherwise, ..
        } => match (&**then, &**otherwise) {
            (Amount::Fixed(0), some @ Amount::Fixed(_))
            | (some @ Amount::Fixed(_), Amount::Fixed(0)) => some.clone(),
            _ => amount.clone(),
        },
        _ => amount.clone(),
    };
    let min = match asked(&spec.bounds.min) {
        Amount::Fixed(min) => u32::try_from(min).unwrap_or(0),
        _ => 0,
    };
    match spec.bounds.max.as_ref().map(asked) {
        Some(Amount::Fixed(1)) if min == 1 => one(&head),
        Some(Amount::Fixed(1)) => {
            format!("up to one {}", one(&head).replace("any target", "target"))
        }
        Some(Amount::Fixed(n)) if i64::from(min) == i64::from(n) => {
            format!("{n} {}", several(&head))
        }
        Some(Amount::Fixed(n)) if min == 0 => format!("up to {n} {}", several(&head)),
        Some(Amount::Fixed(2)) if min == 1 => format!("one or two {}", several(&head)),
        Some(Amount::Fixed(n)) => format!("{min} to {n} {}", several(&head)),
        _ if min == 0 => format!("any number of {}", several(&head)),
        _ if min == 1 => format!("one or more {}", several(&head)),
        _ => format!("{min} or more {}", several(&head)),
    }
}

fn step_words(step: Step) -> &'static str {
    match step {
        Step::Untap => "untap step",
        Step::Upkeep => "upkeep",
        Step::Draw => "draw step",
        Step::Main1 => "precombat main phase",
        Step::BeginCombat => "combat",
        Step::DeclareAttackers => "declare attackers step",
        Step::DeclareBlockers => "declare blockers step",
        Step::FirstStrikeDamage => "first-strike damage step",
        Step::CombatDamage => "combat damage step",
        Step::EndCombat => "end of combat step",
        Step::Main2 => "postcombat main phase",
        Step::SecondMain => "second main phase",
        Step::End => "end step",
        Step::Cleanup => "cleanup step",
    }
}

/// The state a state trigger waits for, as a card says it after "When": "you control no Islands", "you have no cards
/// in hand", "you have 10 or less life"; a state with no short phrase is "its state is true".
fn state_words(condition: &Condition) -> String {
    match condition {
        Condition::Compare {
            left: Amount::Count(selector),
            op: Cmp::Eq,
            right: Amount::Fixed(0),
        } => {
            if selector.0.contains(&Pred::In(ZoneKind::Hand))
                && selector.0.contains(&Pred::OwnedBy(Ref::You))
            {
                return "you have no cards in hand".to_owned();
            }
            let (head, tail) = phrase(selector);
            if tail == "you control" {
                format!("you control no {}", plural(&head))
            } else {
                format!("there are no {}", join(&plural(&head), &tail))
            }
        }
        Condition::Compare {
            left: Amount::Life(Ref::You),
            op: op @ (Cmp::Le | Cmp::Ge),
            right: Amount::Fixed(life),
        } => format!(
            "you have {life} or {} life",
            if *op == Cmp::Le { "less" } else { "more" }
        ),
        _ => "its state is true".to_owned(),
    }
}

/// The clause of one pattern, such as "it enters the battlefield", and whether it speaks of the source itself.
#[allow(clippy::too_many_lines)]
fn clause(pattern: &TriggerPattern) -> (String, bool) {
    match pattern {
        TriggerPattern::State { condition } => (state_words(condition), true),
        TriggerPattern::ZoneChange { what, from, to } => {
            let moves = match (from, to) {
                (_, Some(ZoneKind::Battlefield)) => "enters the battlefield".to_owned(),
                (Some(ZoneKind::Battlefield), Some(ZoneKind::Graveyard)) => "dies".to_owned(),
                (Some(ZoneKind::Battlefield), None) => "leaves the battlefield".to_owned(),
                (None, Some(ZoneKind::Graveyard)) => "is put into a graveyard".to_owned(),
                (Some(ZoneKind::Library), Some(ZoneKind::Hand)) => "is drawn".to_owned(),
                (Some(from), Some(to)) => format!(
                    "moves from {} to {}",
                    zone_phrase(*from, false).trim_start_matches("in "),
                    zone_phrase(*to, false).trim_start_matches("in ")
                ),
                _ => "changes zones".to_owned(),
            };
            (format!("{} {moves}", subject(what)), what.0 == [Pred::This])
        }
        TriggerPattern::Attacks { what } => {
            (format!("{} attacks", subject(what)), what.0 == [Pred::This])
        }
        TriggerPattern::AttacksAlone { what } => (
            format!("{} attacks alone", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::AttacksPlayer { what, at } => {
            let whom = match at {
                Ref::MostLife => "the player with the most life",
                Ref::AttachedPlayer => "enchanted player",
                Ref::You => "you",
                Ref::Monarch => "the monarch",
                Ref::Spotlit => "the hero in the spotlight",
                Ref::Chosen => "the chosen player",
                _ => "a player",
            };
            (format!("{} attacks {whom}", subject(what)), false)
        }
        TriggerPattern::AttacksPlayerOrPlaneswalker { what, at } => {
            let whom = match at {
                Ref::You => "you or a planeswalker you control",
                _ => "a player or a planeswalker they control",
            };
            (format!("{} attacks {whom}", subject(what)), false)
        }
        TriggerPattern::PlayerAttacked { who: attacked } => {
            let text = match attacked {
                Ref::You => "you are attacked".to_owned(),
                Ref::AttachedPlayer => "enchanted player is attacked".to_owned(),
                other => format!("{} is attacked", who(other).0),
            };
            (text, false)
        }
        TriggerPattern::PlayerAttacks { by, at } => {
            let (name, s) = match by {
                Ref::AttachedPlayer => ("enchanted player", "s"),
                other => who(other),
            };
            let whom = match at {
                Ref::AttachedPlayer => "enchanted player",
                Ref::You => "you",
                _ => "a player",
            };
            (
                format!("{name} attack{s} {whom} with one or more creatures"),
                false,
            )
        }
        TriggerPattern::BecomesTarget { what, by } => {
            let whose = match by.0.as_slice() {
                [Pred::ControlledBy(Ref::Opponents)] => " an opponent controls",
                [Pred::ControlledBy(Ref::You)] => " you control",
                _ => "",
            };
            (
                format!(
                    "{} becomes the target of a spell or ability{whose}",
                    subject(what)
                ),
                what.0 == [Pred::This],
            )
        }
        TriggerPattern::R1043Loses { who: player, .. } => {
            let (name, _) = who(player);
            (format!("{name} loses the game"), false)
        }
        TriggerPattern::R115ChoosesTargets { .. } => {
            ("a player chooses one or more targets".to_owned(), false)
        }
        TriggerPattern::PlayerBecomesTarget { who: player, by } => {
            let (name, _) = who(player);
            let whose = match by.0.as_slice() {
                [Pred::ControlledBy(Ref::Opponents)] => " an opponent controls",
                [Pred::ControlledBy(Ref::You)] => " you control",
                _ => "",
            };
            let verb = if name == "you" { "become" } else { "becomes" };
            (
                format!("{name} {verb} the target of a spell or ability{whose}"),
                false,
            )
        }
        TriggerPattern::PutOnStack { what } => {
            let thing = if what.is_empty() {
                "a spell or ability".to_owned()
            } else {
                let noun = noun(what);
                format!("{} {noun} spell or ability", article(&noun))
            };
            (format!("{thing} is put onto the stack"), false)
        }
        TriggerPattern::SpellCast { what, by } | TriggerPattern::SpellCopied { what, by } => {
            let (who, s) = who(by);
            let (riders, plain): (Vec<_>, Vec<_>) = (what.0.iter())
                .map(|pred| (pred, spell_rider(pred, by)))
                .partition(|(_, rider)| rider.is_some());
            let plain = Selector(plain.into_iter().map(|(pred, _)| pred.clone()).collect());
            let spell = if plain.is_empty() {
                "a spell".to_owned()
            } else {
                let noun = noun(&plain);
                format!("{} {noun} spell", article(&noun))
            };
            let riders: Vec<String> = riders.into_iter().filter_map(|(_, rider)| rider).collect();
            let spell = join(&spell, &riders.join(" "));
            let verb = if matches!(pattern, TriggerPattern::SpellCast { .. }) {
                "cast"
            } else if s.is_empty() {
                "copy"
            } else {
                "copie"
            };
            (format!("{who} {verb}{s} {spell}"), false)
        }
        TriggerPattern::Sacrificed { what, by } => {
            let (who, s) = who(by);
            (format!("{who} sacrifice{s} {}", subject(what)), false)
        }
        TriggerPattern::Milled { what, by, .. } => {
            let (who, s) = who(by);
            (format!("{who} mill{s} {}", subject(what)), false)
        }
        TriggerPattern::R110ThatCombatBegins(_) => {
            ("the beginning of that combat".to_owned(), false)
        }
        TriggerPattern::StepBegins { step, whose } => {
            let owner = match whose {
                Ref::You => "your",
                Ref::Opponents => "an opponent's",
                Ref::Monarch => "the monarch's",
                Ref::Spotlit => "the spotlit hero's",
                Ref::Chosen => "the chosen player's",
                _ => "each",
            };
            let when = if *step == Step::BeginCombat {
                format!("the beginning of combat on {owner} turn").replace("each turn", "each turn")
            } else {
                format!("the beginning of {owner} {}", step_words(*step))
            };
            (when, false)
        }
        TriggerPattern::DealsDamage {
            source,
            to: Some(hit @ (Ref::This | Ref::Each(_))),
            combat: None,
        } if source.is_empty() => {
            let recipient = match hit {
                Ref::Each(what) => subject(what),
                _ => "it".to_owned(),
            };
            (format!("{recipient} is dealt damage"), *hit == Ref::This)
        }
        TriggerPattern::R120DealsExactly { source, amount } => (
            format!(
                "{} deals damage and one permanent or player is dealt exactly {amount} of it",
                subject(source)
            ),
            false,
        ),
        TriggerPattern::DealsToughnessDamage { source, combat } => {
            let kind = match combat {
                Some(true) => "combat damage",
                Some(false) => "noncombat damage",
                None => "damage",
            };
            (
                format!(
                    "{} deals {kind} to a creature equal to its toughness",
                    subject(source)
                ),
                false,
            )
        }
        TriggerPattern::DealtExcess { what, combat } => {
            let kind = match combat {
                Some(true) => "excess combat damage",
                Some(false) => "excess noncombat damage",
                None => "excess damage",
            };
            (format!("{} is dealt {kind}", subject(what)), false)
        }
        TriggerPattern::DealsDamage { source, combat, .. } => {
            let kind = match combat {
                Some(true) => "combat damage",
                Some(false) => "noncombat damage",
                None => "damage",
            };
            (
                format!("{} deals {kind}", subject(source)),
                source.0 == [Pred::This],
            )
        }
        TriggerPattern::LifeGained { who: by } => {
            let (name, s) = who(by);
            (format!("{name} gain{s} life"), false)
        }
        TriggerPattern::DamagePrevented {
            who: Ref::Bound(name),
        } if name == THIS_WAY => ("damage is prevented this way".to_owned(), false),
        TriggerPattern::DamagePrevented { who: by } => {
            let (name, _) = who(by);
            (
                format!("damage that would be dealt to {name} is prevented"),
                false,
            )
        }
        TriggerPattern::LifeLost { who: by } => {
            let (name, s) = who(by);
            (format!("{name} lose{s} life"), false)
        }
        TriggerPattern::PlayerCountersPut { who: by, .. } => {
            let (name, s) = who(by);
            (format!("{name} get{s} counters"), false)
        }
        TriggerPattern::Ventured {
            who: by,
            room: None,
        } => {
            let (name, s) = who(by);
            (format!("{name} venture{s} into the dungeon"), false)
        }
        TriggerPattern::Ventured { room: Some(_), .. } => ("you enter this room".to_owned(), false),
        TriggerPattern::Visit {} => ("you visit this Attraction".to_owned(), true),
        TriggerPattern::P170bCranked {} => ("you crank this Contraption".to_owned(), true),
        TriggerPattern::RolledToVisit { who: by } => {
            let (name, s) = who(by);
            (format!("{name} roll{s} to visit Attractions"), false)
        }
        TriggerPattern::OpenedAttraction { who: by } => {
            let (name, s) = who(by);
            (format!("{name} open{s} an Attraction"), false)
        }
        TriggerPattern::VisitedAttraction { who: by, what } => {
            let (name, s) = who(by);
            let which = if what.is_empty() {
                "an Attraction"
            } else {
                "that Attraction"
            };
            (format!("{name} visit{s} {which}"), false)
        }
        TriggerPattern::Prize {} => ("you claim the prize of this Attraction".to_owned(), true),
        TriggerPattern::PhaseBegins {} => ("this phase begins".to_owned(), true),
        TriggerPattern::ClaimedPrize { who: by } => {
            let (name, s) = who(by);
            (format!("{name} claim{s} the prize of an Attraction"), false)
        }
        TriggerPattern::DoorUnlocked {
            door: Some(_),
            fully: false,
            ..
        } => ("you unlock this door".to_owned(), true),
        TriggerPattern::DoorUnlocked { who: by, .. } => {
            let (name, s) = who(by);
            (format!("{name} fully unlock{s} a Room"), false)
        }
        TriggerPattern::CompletedDungeon { who: by } => {
            let (name, s) = who(by);
            (format!("{name} complete{s} a dungeon"), false)
        }
        TriggerPattern::TakesInitiative { who: by } => {
            let (name, s) = who(by);
            (format!("{name} take{s} the initiative"), false)
        }
        TriggerPattern::BecomesMonarch { who: by } => {
            let (name, s) = who(by);
            (format!("{name} become{s} the monarch"), false)
        }
        TriggerPattern::DayNightChanges { to } => (
            match to {
                None => "day becomes night or night becomes day".to_owned(),
                Some(DayNight::Day) => "night becomes day".to_owned(),
                Some(DayNight::Night) => "day becomes night".to_owned(),
            },
            false,
        ),
        TriggerPattern::Did {
            action, who: by, ..
        } => {
            let (name, s) = who(by);
            let (plural, singular) = action.verbs();
            (
                format!("{name} {}", if s.is_empty() { plural } else { singular }),
                false,
            )
        }
        TriggerPattern::RingTempts { who: by, bearer } => {
            let (name, s) = who(by);
            if bearer.is_empty() {
                (format!("the Ring tempts {name}"), false)
            } else {
                (
                    format!(
                        "{name} choose{s} {} as {} Ring-bearer",
                        subject(bearer),
                        if s.is_empty() { "your" } else { "their" }
                    ),
                    false,
                )
            }
        }
        TriggerPattern::Proliferated { who: by } => {
            let (name, s) = who(by);
            (format!("{name} proliferate{s}"), false)
        }
        TriggerPattern::W15cClashWon { who: by } => {
            let (name, s) = who(by);
            (format!("{name} win{s} a clash"), false)
        }
        TriggerPattern::CoinFlipWon { who: by } => {
            let (name, s) = who(by);
            (format!("{name} win{s} a coin flip"), false)
        }
        TriggerPattern::DiceRolled {
            who: by,
            highest,
            results,
            at_least,
            on_a_die,
            natural,
            each,
        } => {
            let (name, s) = who(by);
            let what = if !results.is_empty() {
                let numbers: Vec<String> = results.iter().map(u32::to_string).collect();
                let natural = if *natural { "natural " } else { "" };
                format!("a {natural}{}", numbers.join(" or "))
            } else if *at_least > 0 {
                let on = if *on_a_die { " on a die" } else { "" };
                format!("a {at_least} or higher{on}")
            } else if *highest {
                "a die's highest natural result".to_owned()
            } else if *each {
                "a die".to_owned()
            } else {
                "one or more dice".to_owned()
            };
            (format!("{name} roll{s} {what}"), false)
        }
        TriggerPattern::Amassed { who: by } => {
            let (name, s) = who(by);
            (
                format!("{name} amass{}", if s.is_empty() { "" } else { "es" }),
                false,
            )
        }
        TriggerPattern::W11cCrime { who: by } => {
            let (name, s) = who(by);
            (format!("{name} commit{s} a crime"), false)
        }
        TriggerPattern::R116Dilemma { who: by } => {
            let (name, s) = who(by);
            (format!("{name} face{s} a dilemma"), false)
        }
        TriggerPattern::R120RandomAction { who: by } => {
            let (name, s) = who(by);
            (
                format!(
                    "{name} discard{s} cards, select{s} targets or choose{s} modes at random, flip{s} coins or \
                     roll{s} dice (once for each instruction)"
                ),
                false,
            )
        }
        TriggerPattern::R120AssistedCast { who: by } => {
            let (name, s) = who(by);
            (
                format!("{name} cast{s} a spell another player spent mana to cast"),
                false,
            )
        }
        TriggerPattern::Expend { who: by, n } => {
            let (name, s) = who(by);
            (format!("{name} expend{s} {n}"), false)
        }
        TriggerPattern::Bolstered { who: by } => {
            let (name, s) = who(by);
            (
                format!("{name} bolster{}", if s.is_empty() { "" } else { "s" }),
                false,
            )
        }
        TriggerPattern::FirstDrawRevealed { .. } => (
            "you reveal the first card you drew this turn this way".to_owned(),
            false,
        ),
        TriggerPattern::Surveilled { who: by } => {
            let (name, s) = who(by);
            (
                format!("{name} surveil{}", if s.is_empty() { "" } else { "s" }),
                false,
            )
        }
        TriggerPattern::ZoneChangeExcept {
            what,
            except,
            owner,
            nor,
            to,
        } => {
            let place = |kind: ZoneKind| {
                zone_phrase(kind, false)
                    .trim_start_matches("in ")
                    .trim_start_matches("on ")
                    .to_owned()
            };
            let mut not = match owner {
                Some(Ref::You) => zone_phrase(*except, true),
                Some(Ref::Opponents) => owned_zone_phrase(*except, "an opponent's"),
                _ => place(*except),
            }
            .trim_start_matches("in ")
            .to_owned();
            if let Some(nor) = nor {
                not = format!("{not} or {}", place(*nor));
            }
            let moves = match to {
                Some(to) => format!("moves to {} from anywhere but {not}", place(*to)),
                None => format!("leaves a zone other than {not}"),
            };
            (format!("{} {moves}", subject(what)), false)
        }
        TriggerPattern::ResolvedToGraveyard { what } => (
            format!("{} resolves and is put into a graveyard", subject(what)),
            false,
        ),
        TriggerPattern::Drew {
            who: by,
            what,
            first_in_draw_step,
        } => {
            let (name, s) = who(by);
            let card = if what.is_empty() {
                "a card".to_owned()
            } else {
                subject(what)
            };
            let step = match first_in_draw_step {
                Some(true) => " first in a draw step",
                Some(false) => " other than the first in a draw step",
                None => "",
            };
            (format!("{name} draw{s} {card}{step}"), false)
        }
        TriggerPattern::Discarded { what, by } => {
            let (name, s) = who(by);
            let card = if what.is_empty() {
                "a card".to_owned()
            } else {
                subject(what)
            };
            (format!("{name} discard{s} {card}"), false)
        }
        TriggerPattern::Tapped { what } => (
            format!("{} becomes tapped", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::TappedNotAttacking { what } => (
            format!(
                "{} becomes tapped, if it isn't being declared as an attacker",
                subject(what)
            ),
            what.0 == [Pred::This],
        ),
        TriggerPattern::PhasedOut { what } => (
            format!("{} phases out", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::PhasedIn { what } => (
            format!("{} phases in", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::Untapped { what, untap_step } => (
            format!(
                "{} becomes untapped{}",
                subject(what),
                if *untap_step {
                    " during your untap step"
                } else {
                    ""
                }
            ),
            what.0 == [Pred::This],
        ),
        TriggerPattern::Explored { what } => (
            format!("{} explores", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::R6401Mentors { what } => (
            format!("{} mentors a creature", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::Ce6Crews { what, saddle } => (
            format!(
                "{} {}",
                subject(what),
                if *saddle {
                    "saddles a Mount"
                } else {
                    "crews a Vehicle"
                }
            ),
            what.0 == [Pred::This],
        ),
        TriggerPattern::BecomesMonstrous { what } => (
            format!("{} becomes monstrous", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::BecomesRenowned { what } => (
            format!("{} becomes renowned", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::Exploits { what } => (
            format!("{} exploits a creature", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::Exerted { what } => (
            format!("{} is exerted", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::BecomesCrewed { what } => (
            format!("{} becomes crewed", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::BecomesSaddled { what } => (
            format!("{} becomes saddled", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::BecomesLevel { what, level } => (
            format!("{} becomes level {level}", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::TurnedFaceUp { what } => (
            format!("{} is turned face up", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::Mutates { what } => {
            (format!("{} mutates", subject(what)), what.0 == [Pred::This])
        }
        TriggerPattern::Adapted { what } => {
            (format!("{} adapts", subject(what)), what.0 == [Pred::This])
        }
        TriggerPattern::Connived { what } => (
            format!("{} connives", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::Cycled { what, by } => {
            let (name, s) = who(by);
            let card = if what.is_empty() {
                "a card".to_owned()
            } else {
                subject(what)
            };
            (format!("{name} cycle{s} {card}"), what.0 == [Pred::This])
        }
        TriggerPattern::CountersRemoved { what, .. } => {
            let from = if what.is_empty() {
                "a permanent".to_owned()
            } else {
                subject(what)
            };
            (format!("counters are removed from {from}"), false)
        }
        TriggerPattern::Chapter { number } => {
            (format!("its lore counters reach chapter {number}"), true)
        }
        TriggerPattern::FinalChapter { what, resolves } => (
            format!(
                "the final chapter ability of {} {}",
                subject(what),
                if *resolves { "resolves" } else { "triggers" }
            ),
            false,
        ),
        TriggerPattern::NthCounterPut { counter, number } => {
            let kind = match counter {
                mtg_cards::value::CounterKind::PlusOnePlusOne => "+1/+1",
                mtg_cards::value::CounterKind::MinusOneMinusOne => "-1/-1",
                mtg_cards::value::CounterKind::Loyalty => "loyalty",
                mtg_cards::value::CounterKind::Poison => "poison",
                mtg_cards::value::CounterKind::Charge => "charge",
                mtg_cards::value::CounterKind::Other(name) => name.as_str(),
            };
            (format!("its {kind} counters reach {number}"), true)
        }
        TriggerPattern::Attached { what, to } => {
            let attachment = if what.is_empty() {
                "an attachment".to_owned()
            } else {
                subject(what)
            };
            let host = if to.is_empty() {
                "a permanent".to_owned()
            } else {
                subject(to)
            };
            (
                format!("{attachment} becomes attached to {host}"),
                what.0 == [Pred::This],
            )
        }
        TriggerPattern::Unattached { what, from } => {
            let attachment = if what.is_empty() {
                "an attachment".to_owned()
            } else {
                subject(what)
            };
            let host = if from.is_empty() {
                "a permanent".to_owned()
            } else {
                subject(from)
            };
            (
                format!("{attachment} becomes unattached from {host}"),
                what.0 == [Pred::This],
            )
        }
        TriggerPattern::TappedForMana {
            what,
            by,
            produced,
            chosen_color,
        } => {
            let (name, s) = who(by);
            let made = produced.map_or_else(
                || {
                    if *chosen_color {
                        "mana of the chosen color".to_owned()
                    } else {
                        "mana".to_owned()
                    }
                },
                |mana| format!("{{{}}}", mana.symbol()),
            );
            (format!("{name} tap{s} {} for {made}", subject(what)), false)
        }
        TriggerPattern::Blocks { what, blocking } => {
            let blocked = if blocking.is_empty() {
                String::new()
            } else {
                format!(" one or more {}", subject(blocking))
            };
            (
                format!("{} blocks{blocked}", subject(what)),
                what.0 == [Pred::This],
            )
        }
        TriggerPattern::BecomesBlocked { what, by, once } => {
            let blocker = match (by.is_empty(), once) {
                (true, _) => String::new(),
                (false, true) => format!(" by one or more {}", subject(by)),
                (false, false) => format!(" by {}", subject(by)),
            };
            (
                format!("{} becomes blocked{blocker}", subject(what)),
                what.0 == [Pred::This],
            )
        }
        TriggerPattern::Unblocked { what } => (
            format!("{} attacks and isn't blocked", subject(what)),
            what.0 == [Pred::This],
        ),
        TriggerPattern::GroupAttacks { what, at_least, .. } => {
            let (head, tail) = phrase(what);
            (
                format!(
                    "{} attack",
                    join(&format!("{at_least} or more {}", plural(&head)), &tail)
                ),
                false,
            )
        }
        TriggerPattern::GroupAttacksAt {
            what,
            at,
            at_least,
            walkers,
            ..
        } => {
            let (head, tail) = phrase(what);
            let (whom, _) = who(at);
            let walkers = if *walkers {
                " or a planeswalker that player controls"
            } else {
                ""
            };
            (
                format!(
                    "{} attack {whom}{walkers}",
                    join(&format!("{at_least} or more {}", plural(&head)), &tail)
                ),
                false,
            )
        }
        TriggerPattern::Clread17GroupAttacksWalker { what, of } => {
            let (head, tail) = phrase(what);
            let (whom, _) = who(of);
            (
                format!(
                    "{} attack a planeswalker {whom} controls",
                    join(&format!("one or more {}", plural(&head)), &tail)
                ),
                false,
            )
        }
        TriggerPattern::CountersPut { what, .. } => {
            let on = if what.is_empty() {
                "a permanent".to_owned()
            } else {
                subject(what)
            };
            (format!("counters are put on {on}"), false)
        }
        TriggerPattern::Batch(inner) => (
            format!("one or more events happen together: {}", clause(inner).0),
            false,
        ),
        TriggerPattern::AllPlayers(inner) => {
            (format!("{}, once for all players", clause(inner).0), false)
        }
        TriggerPattern::Nth { event, nth } => {
            (format!("{} (time {nth} this turn)", clause(event).0), false)
        }
        TriggerPattern::Caused { inner, .. } => (
            format!("{}, caused by a spell or ability", clause(inner).0),
            false,
        ),
        TriggerPattern::R603Exactly { event, amount } => {
            (format!("{} (exactly {amount})", clause(event).0), false)
        }
        TriggerPattern::R111AbilityTriggered { cause, of_it } => (
            format!(
                "{} causes a triggered ability{} to trigger",
                clause(cause).0,
                if *of_it { " of it" } else { "" }
            ),
            false,
        ),
        TriggerPattern::R6701WhileActivating { inner, kind } => (
            format!(
                "{} while you're activating a {kind:?} ability",
                clause(inner).0
            ),
            false,
        ),
        TriggerPattern::R109WhileCasting { inner, way } => (
            format!(
                "{} while you're casting a spell with {}",
                clause(inner).0,
                format!("{way:?}").to_lowercase()
            ),
            false,
        ),
        // A trigger set off by the step before it, which waits for no event (CR 603.12).
        TriggerPattern::AnyOf(patterns) if patterns.is_empty() => ("you do".to_owned(), true),
        TriggerPattern::AnyOf(patterns) => {
            let clauses: Vec<(String, bool)> = patterns.iter().map(clause).collect();
            (
                clauses
                    .iter()
                    .map(|(text, _)| text.as_str())
                    .collect::<Vec<_>>()
                    .join(" or "),
                clauses.iter().all(|(_, this)| *this),
            )
        }
    }
}

/// The event a triggered ability waits for, as its card would say it: "When it enters the battlefield", "Whenever
/// an opponent casts a spell", "At the beginning of your upkeep".
pub(crate) fn pattern(pattern: &TriggerPattern) -> String {
    let (text, itself) = clause(pattern);
    if text.starts_with("the beginning of") {
        return format!("At {text}");
    }
    format!("{} {text}", if itself { "When" } else { "Whenever" })
}

/// The words of a trigger that a keyword adds: the keyword's name, then the event as a card would say it in the
/// middle of a sentence ("Ward: whenever it becomes the target of a spell or ability").
pub(crate) fn keyword_trigger(keyword: &str, said: &str) -> String {
    let mut letters = said.chars();
    let rest: String = letters
        .next()
        .map_or_default(|first| first.to_lowercase().chain(letters).collect());
    format!("{keyword}: {rest}")
}

/// The plural of a noun phrase made of one or more alternatives: "creatures or planeswalkers".
fn plural(head: &str) -> String {
    // "creature or Vehicle cards": the cards are several, not their kinds.
    if let Some(kinds) = head.strip_suffix(" card") {
        return format!("{kinds} cards");
    }
    let (kinds, joint, last) = match (head.rsplit_once(", or "), head.rsplit_once(" or ")) {
        (Some((kinds, last)), _) => (kinds, ", or ", last),
        (None, Some((kinds, last))) => (kinds, " or ", last),
        (None, None) => return plural_of(head),
    };
    let kinds: Vec<String> = kinds.split(", ").map(plural_of).collect();
    format!("{}{joint}{}", kinds.join(", "), plural_of(last))
}

/// The plural of a noun: "creatures", "Plains".
fn plural_of(noun: &str) -> String {
    if noun.is_empty() || noun.ends_with("Plains") {
        noun.to_owned()
    } else {
        format!("{noun}s")
    }
}

/// What a discard asks of the player who chooses, as a card says it: "Discard a card.", "Discard 2 cards."
pub(crate) fn discard(count: usize) -> String {
    if count == 1 {
        "Discard a card.".to_owned()
    } else {
        format!("Discard {count} cards.")
    }
}

/// What a discard of cards that match a filter asks: "Discard a creature card.", "Discard 2 land cards."
pub(crate) fn discard_matching(filter: &Selector, count: usize) -> String {
    let (head, tail) = card_phrase(filter);
    if count == 1 {
        format!("Discard {}.", one(&join(&head, &tail)))
    } else {
        format!("Discard {count} {}.", join(&format!("{head}s"), &tail))
    }
}

/// What a sacrifice asks of the player who chooses: "Sacrifice a creature or planeswalker.", "Sacrifice 2 creatures."
pub(crate) fn sacrifice(filter: &Selector, count: usize) -> String {
    if count == 1 {
        return format!("Sacrifice {}.", subject(filter));
    }
    let (head, tail) = phrase(filter);
    format!("Sacrifice {count} {}.", join(&plural(&head), &tail))
}

/// What a cost that removes counters from among several permanents asks: "Remove 3 counters from among creatures you
/// control", "Remove a +1/+1 counter from a creature you control".
pub(crate) fn counters_among(filter: &Selector, counter: Option<&str>, count: u32) -> String {
    let kind = counter.map_or_else(|| "counter".to_owned(), |kind| format!("{kind} counter"));
    // Whoever pays controls them, whether the cost says so or not.
    let filter = Selector(
        (filter.0.iter())
            .filter(|pred| !matches!(pred, Pred::ControlledBy(Ref::You)))
            .cloned()
            .collect(),
    );
    let (head, tail) = phrase(&filter);
    let tail = join("", &tail);
    let from = |noun: &str| format!("{} you control", join(noun, tail.trim_start()));
    if count == 1 {
        return format!("Remove {} from {}", one(&kind), one(&from(&head)));
    }
    format!("Remove {count} {kind}s from among {}", from(&plural(&head)))
}

/// What a vote on objects asks: "Vote for a nonland permanent an opponent controls."
pub(crate) fn vote(from: &Ref) -> String {
    match from {
        // What lies on the battlefield is a permanent: the word says where it is.
        Ref::Each(selector) => {
            let named = selector
                .0
                .iter()
                .filter(|pred| **pred != Pred::In(ZoneKind::Battlefield))
                .cloned()
                .collect();
            format!("Vote for {}.", subject(&Selector(named)))
        }
        _ => "Vote for one.".to_owned(),
    }
}

/// "Choose 2 lands to keep; you sacrifice the rest.": the question of a balance of permanents.
pub(crate) fn r370_keep(filter: &Selector, count: usize) -> String {
    format!(
        "Choose {} to keep; you sacrifice the rest.",
        counted(filter, count, "you control")
    )
}

/// "Sacrifice up to 3 lands.": the question of a sacrifice that may stop short.
pub(crate) fn sacrifice_up_to(filter: &Selector, count: usize) -> String {
    let (head, tail) = phrase(filter);
    if count == 1 {
        return format!("Sacrifice up to one {}.", join(&head, &tail));
    }
    format!("Sacrifice up to {count} {}.", join(&plural(&head), &tail))
}

/// `count` of what `filter` describes, with `place` after them: "a creature you control", "2 creatures you control".
pub(crate) fn counted(filter: &Selector, count: usize, extra: &str) -> String {
    let (head, tail) = phrase(filter);
    // A filter that names the controller already says what `extra` would add ("you control").
    let tail = if tail.is_empty() {
        extra.to_owned()
    } else if extra.is_empty() || tail.contains(extra) {
        tail
    } else {
        format!("{tail} {extra}")
    };
    if count == 1 {
        one(&join(&head, &tail))
    } else {
        format!("{count} {}", join(&plural(&head), &tail))
    }
}

/// What a cost that exiles cards from the payer's graveyard asks: "Exile a creature card from your graveyard."
pub(crate) fn exile_from_graveyard(filter: &Selector, count: usize) -> String {
    take_cards("Exile", filter, count, "graveyard")
}

/// What a cost that exiles cards from the payer's hand asks: "Exile a red card from your hand."
pub(crate) fn exile_from_hand(filter: &Selector, count: usize) -> String {
    take_cards("Exile", filter, count, "hand")
}

/// What a cost that reveals cards from the payer's hand asks: "Reveal a Giant card from your hand."
pub(crate) fn reveal_from_hand(filter: &Selector, count: usize) -> String {
    take_cards("Reveal", filter, count, "hand")
}

/// "Exile a creature card from your graveyard.": `count` cards that match `filter` from `place`, a zone of the payer.
fn take_cards(verb: &str, filter: &Selector, count: usize, place: &str) -> String {
    let (kind, _) = card_phrase(filter);
    let what = if count == 1 {
        one(&kind)
    } else {
        format!("{count} {kind}s")
    };
    format!("{verb} {what} from your {place}.")
}

/// `head` with "untapped" where a card says it: "untapped creature", "other untapped creature".
fn untapped(head: &str) -> String {
    match head.strip_prefix("other ") {
        Some(rest) => format!("other untapped {rest}"),
        None => format!("untapped {head}"),
    }
}

/// What a cost that taps permanents the payer controls asks: "Tap an untapped creature you control."
pub(crate) fn tap_untapped(filter: &Selector, count: usize) -> String {
    let (head, tail) = phrase(filter);
    let untapped = untapped(&head);
    let what = if count == 1 {
        one(&join(&untapped, &tail))
    } else {
        format!("{count} {}", join(&plural(&untapped), &tail))
    };
    format!("Tap {what} you control.")
}

/// What a cost that taps permanents for their power asks: "Tap any number of untapped creatures you control with total
/// power 3 or more."
pub(crate) fn tap_power(filter: &Selector, power: usize) -> String {
    let (head, tail) = phrase(filter);
    let untapped = join(&plural(&untapped(&head)), &tail);
    format!("Tap any number of {untapped} you control with total power {power} or more.")
}

/// What a cost that returns permanents the payer controls to hand asks: "Return a land you control to its owner's hand."
pub(crate) fn return_to_hand(filter: &Selector, count: usize) -> String {
    let what = counted(filter, count, "you control");
    let owner = if count == 1 { "its" } else { "their" };
    format!("Return {what} to {owner} owner's hand.")
}

/// What a search asks of the player who chooses, as a card says it: "Search your library for a basic land card.",
/// "Search your library for up to 2 basic land cards." `most` is `usize::MAX` for any number.
pub(crate) fn search(zone: ZoneKind, filter: &Selector, min: usize, most: usize) -> String {
    search_zones(&[zone], filter, min, most)
}

/// [`search`] for a number of cards or none: "Search your library for exactly 2 creature cards, or none."
pub(crate) fn search_exactly(zone: ZoneKind, filter: &Selector, most: usize) -> String {
    let words = search_zones(&[zone], filter, most, most);
    match words.split_once(&format!(" for {most} ")) {
        Some((place, cards)) => {
            let cards = cards.trim_end_matches('.');
            format!("{place} for exactly {most} {cards}, or none.")
        }
        None => words,
    }
}

/// [`choose_objects`] of any number that makes a least total, or none: "Choose any number of cards in your graveyard with 4
/// or more card types among them, or none."
pub(crate) fn choose_least(from: &Ref, laid_out: bool, total: &CardsTotal) -> String {
    let most = usize::MAX;
    let words = if laid_out {
        choose_cards(from, 0, most)
    } else {
        choose_objects(from, 0, most)
    };
    let words = words
        .trim_end_matches('.')
        .replacen(&format!("up to {most}"), "any number of", 1);
    let least = total.most;
    if total.kinds.is_empty() {
        format!(
            "{words} with total {} {least} or greater, or none.",
            total.stat
        )
    } else {
        format!(
            "{words} with {least} or more {} among them, or none.",
            total.stat
        )
    }
}

/// The name of a zone a search looks in, with "your" for the zones of the searcher.
fn search_place(zone: ZoneKind) -> &'static str {
    match zone {
        ZoneKind::Library => "your library",
        ZoneKind::Hand => "your hand",
        ZoneKind::Graveyard => "your graveyard",
        ZoneKind::Exile => "exile",
        ZoneKind::Battlefield => "the battlefield",
        ZoneKind::Stack => "the stack",
        ZoneKind::Command => "your command zone",
        ZoneKind::Outside => "outside the game",
    }
}

/// The zones of a search as a card lists them: "your library, hand, and/or graveyard".
pub(crate) fn search_places(zones: &[ZoneKind]) -> String {
    match zones {
        [] => String::new(),
        [only] => search_place(*only).to_owned(),
        [first, rest @ ..] => {
            let names: Vec<&str> = rest
                .iter()
                .map(|zone| search_place(*zone).trim_start_matches("your "))
                .collect();
            match names.as_slice() {
                [] => search_place(*first).to_owned(),
                [only] => format!("{} and/or {only}", search_place(*first)),
                [init @ .., last] => {
                    format!(
                        "{}, {}, and/or {last}",
                        search_place(*first),
                        init.join(", ")
                    )
                }
            }
        }
    }
}

/// [`search`] of several zones: "Search your library, hand, and/or graveyard for a Rune card."
pub(crate) fn search_zones(
    zones: &[ZoneKind],
    filter: &Selector,
    min: usize,
    most: usize,
) -> String {
    let place = search_places(zones);
    let described = Selector(
        filter
            .0
            .iter()
            .filter(|pred| !matches!(pred, Pred::In(_) | Pred::OwnedBy(Ref::You)))
            .cloned()
            .collect(),
    );
    let (kind, tail) = card_phrase(&described);
    let what = if most == 1 {
        one(&join(&kind, &tail))
    } else {
        let several = match kind.strip_prefix("card named ") {
            Some(named) => format!("cards named {named}"),
            None => format!("{kind}s"),
        };
        let several = join(&several, &tail);
        if most == usize::MAX {
            format!("any number of {several}")
        } else if min == most {
            format!("{most} {several}")
        } else {
            format!("up to {most} {several}")
        }
    };
    format!("Search {place} for {what}.")
}

/// What an Aura asks as it enters the battlefield without being cast (CR 303.4g).
pub(crate) const ENCHANT: &str = "Choose what the Aura enchants.";

/// What a scry asks about the cards looked at.
pub(crate) const SCRY: &str = "Put any number of the cards on the bottom of your library.";

/// The question about cards that may begin the game on the battlefield.
pub(crate) const OPENING_HAND: &str = "Choose the cards to begin the game on the battlefield.";

/// The question of the cards exiled from the hand after a card began the game on the battlefield (Gemstone Caverns).
pub(crate) const DK26_OPENING_EXILE: &str = "Choose the cards to exile from your hand.";

/// What the opening asks when a card of the hand may be revealed from it (CR 103.6).
pub(crate) const OPENING_REVEAL: &str =
    "Choose the cards to reveal from your opening hand or to begin the game on the battlefield.";

/// What a surveil asks about the cards looked at.
pub(crate) const SURVEIL: &str = "Put any number of the cards into your graveyard.";

/// What an optional reveal of the first card drawn this turn asks as the card is drawn.
pub(crate) const R4708_REVEAL_FIRST_DRAW: &str =
    "Choose the card to reveal as you draw it, or none.";

/// What a surveil asks before looking when a replacement offers more cards.
pub(crate) fn r4708_surveil_more(more: usize) -> String {
    format!("Look at {more} more cards as you surveil?")
}

/// What a player is asked whose scry of `wanted` cards one replacement adds `added` cards to and another replaces by
/// drawing that many cards: whether the cards are added first.
pub(crate) fn r5500_scry_more_first(wanted: usize, added: usize) -> String {
    format!(
        "Scry {} cards instead of {wanted} before the scry is replaced by drawing? Yes draws {}, no draws {wanted}.",
        wanted.saturating_add(added),
        wanted.saturating_add(added)
    )
}

/// What a proliferate asks about the permanents with counters.
pub(crate) const PROLIFERATE: &str =
    "Proliferate: choose any number of permanents; each gets one more of every kind of counter it has.";

/// What a time travel asks first: the suspended cards and permanents with time counters to give one more.
pub(crate) const C8_TIME_ADD: &str = "Time travel: choose any number to add a time counter to.";

/// What a time travel asks then: the rest to take a time counter from.
pub(crate) const C8_TIME_REMOVE: &str =
    "Time travel: choose any number to remove a time counter from.";

/// What a proliferate asks about a player who holds counters: `holder` is one of them, `proliferating` the one who chooses.
pub(crate) fn proliferate_player(proliferating: PlayerId, holder: PlayerId) -> String {
    if proliferating == holder {
        "Proliferate yourself: another counter of each kind you have?".to_owned()
    } else {
        format!(
            "Proliferate seat {}: another counter of each kind they have?",
            holder.index() + 1
        )
    }
}

/// What several creatures that explore together ask before each of them.
pub(crate) const EXPLORES_NEXT: &str = "Choose which creature explores next.";
/// What several creatures that connive together ask before each of them.
pub(crate) const CONNIVES_NEXT: &str = "Choose which creature connives next.";
/// What an explore asks about the revealed card that is not a land.
pub(crate) const EXPLORE: &str = "You may put the revealed card into your graveyard.";

/// What the order of cards put into a library asks: "Put the cards on top of your library in any order."
pub(crate) fn library_order(place: Place) -> String {
    let place = match place {
        Place::Bottom => "on the bottom of".to_owned(),
        Place::Below(below) => format!("beneath the top {below} cards of"),
        Place::Top | Place::Shuffled => "on top of".to_owned(),
    };
    format!("Put the cards {place} your library in any order.")
}

/// "a card" or "3 cards".
fn cards(count: i32) -> String {
    if count == 1 {
        "a card".to_owned()
    } else {
        format!("{count} cards")
    }
}

/// What one effect that the player who decides does to themselves reads like as a verb phrase: "draw a card", "gain 3
/// life". An effect with no short phrase yet, or one done to or by someone else, has none.
fn verb_phrase(effect: &Effect) -> Option<String> {
    Some(match effect {
        Effect::Draw {
            who: Ref::You,
            count: Amount::Fixed(n),
            ..
        } => format!("draw {}", cards(*n)),
        Effect::Discard {
            who: Ref::You,
            count: Amount::Fixed(n),
            random: false,
            filter: None,
            by: None,
            optional: false,
            bind: None,
        } => format!("discard {}", cards(*n)),
        Effect::Mill {
            who: Ref::You,
            count: Amount::Fixed(n),
            ..
        } => format!("mill {}", cards(*n)),
        Effect::Scry {
            who: Ref::You,
            count: Amount::Fixed(n),
        } => format!("scry {n}"),
        Effect::Surveil {
            who: Ref::You,
            count: Amount::Fixed(n),
            ..
        } => format!("surveil {n}"),
        Effect::GainLife {
            who: Ref::You,
            amount: Amount::Fixed(n),
        } => format!("gain {n} life"),
        Effect::LoseLife {
            who: Ref::You,
            amount: Amount::Fixed(n),
        } => format!("lose {n} life"),
        _ => return None,
    })
}

/// The question of the pairing of soulbond: the creature that entered is the partner, or the player picks one first.
fn pairing(effects: &[Effect]) -> Option<&'static str> {
    match effects {
        [
            Effect::Pair {
                with: Ref::Triggering,
                ..
            },
        ] => Some("Pair this creature with the creature that entered?"),
        [
            Effect::Choose { .. },
            Effect::Pair {
                with: Ref::Bound(_),
                ..
            },
        ] => Some("Pair this creature with another creature?"),
        _ => None,
    }
}

/// The question of a "you may": every step in words, else what its first step takes or gives.
pub(crate) fn may(effects: &[Effect]) -> String {
    let whole = may_whole(effects);
    if whole.is_empty() {
        return step(effects).unwrap_or_default();
    }
    whole
}

/// The question of a "may": what the effects do as a card says it ("Draw a card?", "Draw a card and gain 3 life?").
/// It is empty when an effect has no phrase yet, and the prompt then asks in general words.
pub(crate) fn may_whole(effects: &[Effect]) -> String {
    if let Some(question) = pairing(effects) {
        return question.to_owned();
    }
    // Ripple: the cards looked at are revealed at once.
    if let [
        Effect::LookAtTop {
            who: Ref::You,
            count: Amount::Fixed(count),
            ..
        },
        Effect::Reveal { .. },
        ..,
    ] = effects
    {
        return if *count == 1 {
            "Reveal the top card of your library?".to_owned()
        } else {
            format!("Reveal the top {count} cards of your library?")
        };
    }
    // A noted card is copied and the copy cast.
    if let [
        Effect::R6008CopyNoted {
            who: Ref::You,
            bind,
        },
        Effect::CastFromZone {
            what: Ref::Bound(copy),
            free: true,
            play: false,
            ..
        },
    ] = effects
        && copy == bind
    {
        return "Create a copy of the noted card and cast it without paying its mana cost?"
            .to_owned();
    }
    // Partner with: the named card is put from the asked player's library into their hand.
    if let [
        Effect::Search {
            zone: ZoneKind::Library,
            filter,
            bind,
            ..
        },
        Effect::Move {
            what: Ref::Bound(moved),
            to: Destination::Hand,
            ..
        },
    ] = effects
        && moved == bind
        && let [Pred::Named(name)] = filter.0.as_slice()
    {
        return format!("Put {name} into your hand from your library?");
    }
    let phrases: Option<Vec<String>> = effects.iter().map(verb_phrase).collect();
    let Some(mut phrases) = phrases.filter(|phrases| !phrases.is_empty()) else {
        return step(effects).unwrap_or_default();
    };
    let last = phrases.pop().unwrap_or_default();
    let mut text = if phrases.is_empty() {
        last
    } else {
        format!("{} and {last}", phrases.join(", "))
    };
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    format!("{text}?")
}

/// "a loyalty counter" or "3 +1/+1 counters".
pub(crate) fn some_counters(kind: &CounterKind, count: i32) -> String {
    let noun = format!("{} counter", kind.name());
    if count == 1 {
        one(&noun)
    } else {
        format!("{count} {noun}s")
    }
}

/// The question of a "you may" whose first step says what is taken or given, whatever follows from it: "Put a land card from
/// your hand onto the battlefield?", "Sacrifice a creature?", "Tap or untap the target?"
fn step(effects: &[Effect]) -> Option<String> {
    chosen_step(effects)
        .or_else(|| first_step(effects))
        .or_else(|| library_step(effects))
}

/// Whether `what` is the card on top of the library of the one who chooses, or what was looked at there.
fn top_card(what: &Ref) -> bool {
    let looked = |name: &str| name == "top";
    match what {
        Ref::Bound(name) => looked(name),
        Ref::Each(Selector(preds)) => {
            preds.contains(&Pred::In(ZoneKind::Library))
                && preds.iter().all(|pred| match pred {
                    Pred::Is(Ref::Bound(name)) => looked(name),
                    Pred::In(ZoneKind::Library) | Pred::OwnedBy(Ref::You) | Pred::TopOfLibrary => {
                        true
                    }
                    _ => false,
                })
                && preds.len() > 1
        }
        _ => false,
    }
}

/// [`step`] for what is done with a library: a look at its top, a search, and where the card seen there goes.
fn library_step(effects: &[Effect]) -> Option<String> {
    let top = |count: i32| match count {
        1 => "the top card of your library".to_owned(),
        _ => format!("the top {count} cards of your library"),
    };
    Some(match effects {
        [
            Effect::LookAtTop {
                who: Ref::You,
                count: Amount::Fixed(count),
                ..
            },
            ..,
        ] => format!("Look at {}?", top(*count)),
        [
            Effect::ExileTop {
                who: Ref::You,
                count: Amount::Fixed(count),
                sealed: false,
                bottom: false,
                ..
            },
            ..,
        ] => format!("Exile {}?", top(*count)),
        [
            Effect::Search {
                who,
                of: None,
                zone: ZoneKind::Library,
                also,
                filter,
                count,
                ..
            },
            ..,
        ] if also.is_empty() && matches!(who, Ref::You | Ref::Bound(_)) => {
            let (head, tail) = card_phrase(filter);
            let kind = join(&head, &tail);
            match count.max {
                Some(Amount::Fixed(1)) => format!("Search your library for {}?", one(&kind)),
                Some(Amount::Fixed(most)) => format!(
                    "Search your library for up to {most} {}?",
                    join(&plural(&head), &tail)
                ),
                _ => format!("Search your library for {}?", join(&plural(&head), &tail)),
            }
        }
        [Effect::Move { what, to, .. }]
        | [Effect::Reveal { .. }, Effect::Move { what, to, .. }]
            if top_card(what) =>
        {
            let place = match to {
                Destination::Hand => "into your hand",
                Destination::Graveyard => "into your graveyard",
                Destination::Battlefield { tapped: false, .. } => "onto the battlefield",
                Destination::Battlefield { tapped: true, .. } => "onto the battlefield tapped",
                Destination::Library {
                    place: Place::Bottom,
                    // An order is for several cards.
                    order: None,
                } => "on the bottom of your library",
                _ => return None,
            };
            format!("Put that card {place}?")
        }
        _ => return None,
    })
}

/// [`step`] for a card or permanent chosen first, then moved or given counters.
fn chosen_step(effects: &[Effect]) -> Option<String> {
    Some(match effects {
        [
            Effect::Choose {
                who: Ref::You,
                from: Ref::Each(from),
                bind,
                ..
            },
            Effect::Move {
                what: Ref::Bound(moved),
                to: Destination::Battlefield { tapped, .. },
                ..
            },
            rest @ ..,
        ] if moved == bind && from.0.contains(&Pred::In(ZoneKind::Hand)) => {
            let (kind, _) = card_phrase(from);
            let attacks = matches!(rest, [Effect::JoinAttack { .. }, ..]);
            let how = match (tapped, attacks) {
                (true, true) => " tapped and attacking",
                (true, false) => " tapped",
                (false, _) => "",
            };
            format!(
                "Put {} from your hand onto the battlefield{how}?",
                one(&kind)
            )
        }
        [
            Effect::Choose {
                who,
                from: Ref::Each(from),
                bind,
                ..
            },
            Effect::PutCounters {
                on: Ref::Bound(on),
                counter,
                count: Amount::Fixed(count),
                by,
            },
        ] if on == bind && by.as_ref().is_none_or(|by| by == who) => {
            // Each of several players is asked about their own: "you" is whoever reads the question.
            let own = |pred: &Pred| match pred {
                Pred::ControlledBy(whose) if whose == who => Pred::ControlledBy(Ref::You),
                other => other.clone(),
            };
            let from = Selector(from.0.iter().map(own).collect());
            format!(
                "Put {} on {}?",
                some_counters(counter, *count),
                subject(&from)
            )
        }
        _ => return None,
    })
}

/// [`step`] for a step that names what it is done to.
fn first_step(effects: &[Effect]) -> Option<String> {
    Some(match effects {
        [
            Effect::Move {
                what: Ref::Target(_),
                to: Destination::Hand,
                ..
            },
        ] => "Return the target to its owner's hand?".to_owned(),
        [
            Effect::Move {
                what: Ref::Triggering,
                to:
                    Destination::Library {
                        place: Place::Below(above),
                        ..
                    },
                ..
            },
        ] => format!(
            "Put it into its owner's library under the top {}?",
            cards(i32::try_from(*above).unwrap_or(i32::MAX))
        ),
        [
            Effect::TapOrUntap {
                what: Ref::Target(_),
            },
        ] => "Tap or untap the target?".to_owned(),
        [
            Effect::RemoveCounters {
                from: Ref::This,
                counter: Some(counter),
                count: Amount::Fixed(count),
                ..
            },
            ..,
        ] => format!(
            "Remove {} from this permanent?",
            some_counters(counter, *count)
        ),
        [
            Effect::MoveCounters {
                from: Ref::This,
                to: Ref::Triggering,
                ..
            },
        ] => "Move a counter from this permanent onto the other one?".to_owned(),
        [Effect::PutSticker { on, .. }] => format!("Put a sticker on {}?", subject(on)),
        [
            Effect::Sacrifice {
                who: Ref::You,
                filter,
                count: Amount::Fixed(1),
                ..
            },
            ..,
        ] => format!("Sacrifice {}?", subject(filter)),
        _ => return None,
    })
}

/// The question of a payment an effect offers, as a card says it, from the parts of its cost: "Pay {2}?", "Pay {1} and
/// discard a card?"
pub(crate) fn pay(parts: &[String]) -> String {
    let mut question = String::new();
    let mut pays = false;
    for (at, part) in parts.iter().enumerate() {
        // One verb for all that is paid: "Pay {1} and 3 life?"
        let price = part.strip_prefix("Pay ").filter(|_| pays && at > 0);
        pays = part.starts_with("Pay ");
        if let Some(price) = price {
            question.push_str(" and ");
            question.push_str(price);
            continue;
        }
        if at > 0 {
            question.push_str(if at + 1 == parts.len() { " and " } else { ", " });
        }
        let mut letters = part.chars();
        match (at, letters.next()) {
            (0, Some(first)) => question.push(first),
            (_, Some(first)) => question.extend(first.to_lowercase()),
            _ => {}
        }
        question.push_str(letters.as_str());
    }
    question.push('?');
    question
}

/// The question of a cast an effect allows: "Cast Lightning Bolt without paying its mana cost?"
/// `alternative` is the way and the mana of a cost the card names (madness, miracle).
pub(crate) fn cast(name: &str, free: bool, alternative: Option<(CastWay, &str)>) -> String {
    if let Some((way, cost)) = alternative {
        let way = match way {
            CastWay::Miracle => "miracle",
            CastWay::R122SuspendCost => "suspend",
            CastWay::Alternative => {
                // Written as a sentence of its own ("Pay 4 life", "Discard a card"), a price other than mana reads on.
                let cost = cost.strip_prefix("Pay ").unwrap_or(cost);
                return if cost.starts_with('{') || cost.ends_with(" life") {
                    format!("Cast {name} by paying {cost} rather than its mana cost?")
                } else {
                    format!("Cast {name} for another cost than its mana cost: {cost}?")
                };
            }
            _ => "madness",
        };
        format!("Cast {name} for its {way} cost {cost}?")
    } else if free {
        format!("Cast {name} without paying its mana cost?")
    } else {
        format!("Cast {name}?")
    }
}

/// The question of the next of the cards an effect casts one at a time (CR 608.2g): "Choose a spell to cast without
/// paying its mana cost, or none.", as `P160CastWithin` asks, or a card to play when lands are played too; a cast "if
/// able" offers no none.
pub(crate) fn r6082g_next_cast(free: bool, play: bool, must: bool) -> String {
    let paying = if free {
        " without paying its mana cost"
    } else {
        ""
    };
    let none = if must { "." } else { ", or none." };
    let what = if play {
        "a card to play"
    } else {
        "a spell to cast"
    };
    format!("Choose {what}{paying}{none}")
}

/// The question of a play an effect allows: "Play Forest without paying its mana cost?"
pub(crate) fn play(name: &str, free: bool) -> String {
    if free {
        format!("Play {name} without paying its mana cost?")
    } else {
        format!("Play {name}?")
    }
}

/// What a choice among players asks: "Choose an opponent." or "Choose a player."
pub(crate) fn choose_player(from: &Ref) -> String {
    match from {
        Ref::Opponents => "Choose an opponent.".to_owned(),
        _ => "Choose a player.".to_owned(),
    }
}

/// What a choice of objects asks, from the fewest to the most: "Choose a creature in your hand.", "Choose 2 cards in
/// your hand.", "Choose up to 2 cards."
pub(crate) fn choose_objects(from: &Ref, min: usize, most: usize) -> String {
    let phrase = match from {
        Ref::Each(selector) if crate::resolve::prim::clj2_sources::among_sources(from) => {
            let (head, tail) = phrase(&Selector(selector.0.iter().skip(1).cloned().collect()));
            let head = match head.strip_suffix("permanent") {
                Some(rest) => format!("{rest}source of damage"),
                None => format!("{head} source of damage"),
            };
            (head, tail)
        }
        Ref::Each(selector) => phrase(selector),
        _ => ("card".to_owned(), String::new()),
    };
    choose_of(phrase, min, most)
}

/// [`choose_objects`] among cards that are laid before the player, off the battlefield: a library or a pile they come from
/// is not said ("Choose up to one land card.").
pub(crate) fn choose_cards(from: &Ref, min: usize, most: usize) -> String {
    let Ref::Each(selector) = from else {
        return choose_objects(from, min, most);
    };
    let zone = selector.0.iter().any(|pred| {
        matches!(pred, Pred::In(kind) if !matches!(kind, ZoneKind::Library | ZoneKind::Battlefield))
    });
    let said: Vec<Pred> = selector
        .0
        .iter()
        .filter(|pred| zone || !matches!(pred, Pred::In(_) | Pred::OwnedBy(_)))
        .cloned()
        .collect();
    choose_of(card_phrase(&Selector(said)), min, most)
}

fn choose_of((head, tail): (String, String), min: usize, most: usize) -> String {
    if most == 1 {
        let noun = join(&head, &tail);
        return if min == 1 {
            format!("Choose {}.", one(&noun))
        } else {
            format!("Choose up to one {noun}.")
        };
    }
    let up_to = if min == most { "" } else { "up to " };
    format!("Choose {up_to}{most} {}.", join(&plural(&head), &tail))
}

/// Where a permanent goes that two events of one moment move: "Put Exquisite Archangel into exile? Otherwise it goes to a
/// graveyard."
pub(crate) fn which_move(name: &str, to: &str, instead: &str) -> String {
    format!("Put {name} into {to}? Otherwise it goes to {instead}.")
}

/// What a permanent that enters as a copy asks: "Choose a creature for this to enter as a copy of."
pub(crate) fn enters_as_copy(of: &Selector) -> String {
    format!("Choose {} for this to enter as a copy of.", subject(of))
}

/// What a permanent that enters as others are sacrificed asks: "Choose creatures you control to sacrifice."
pub(crate) fn sacrifice_as_enters(of: &Selector) -> String {
    let (head, tail) = phrase(of);
    let head = match head.strip_prefix("other ") {
        Some(rest) if head != "other " => format!("other {}", plural(rest)),
        _ => plural(&head),
    };
    format!("Choose any number of {} to sacrifice.", join(&head, &tail))
}

/// The question of a Two-Headed Giant team whose players' life totals an effect sets to `total` (CR 810.9d).
pub(crate) fn tm1e_team_life(total: i64) -> String {
    format!(
        "Your team chooses one of its players: that player's life total becomes {total}, and only that player gains or loses the life."
    )
}

#[cfg(test)]
mod tests {
    //! Goal: target specifications, trigger patterns and the questions of discards, sacrifices, choices and library orders read as the cards say them, for the shapes the corpus and the prompts use, and a predicate with no phrase is left out instead of breaking the sentence.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::mana("{2}{R}", "Cast Shock by paying {2}{R} rather than its mana cost?")]
    #[case::energy("Pay {E}{E}", "Cast Shock by paying {E}{E} rather than its mana cost?")]
    #[case::life("Pay 4 life", "Cast Shock by paying 4 life rather than its mana cost?")]
    #[case::a_discard(
        "Discard a card",
        "Cast Shock for another cost than its mana cost: Discard a card?"
    )]
    fn a_cast_for_another_cost_names_the_price(#[case] cost: &str, #[case] expected: &str) {
        assert_eq!(
            cast("Shock", false, Some((CastWay::Alternative, cost))),
            expected
        );
    }

    #[rstest]
    #[case::on_top(Place::Top, "Put the cards on top of your library in any order.")]
    #[case::on_the_bottom(
        Place::Bottom,
        "Put the cards on the bottom of your library in any order."
    )]
    #[case::beneath_the_top(
        Place::Below(2),
        "Put the cards beneath the top 2 cards of your library in any order."
    )]
    fn the_order_of_cards_put_into_a_library_says_where(
        #[case] place: Place,
        #[case] expected: &str,
    ) {
        assert_eq!(library_order(place), expected);
    }

    #[rstest]
    #[case::generic(&["Pay {2}"], "Pay {2}?")]
    #[case::coloured(&["Pay {1}{R}"], "Pay {1}{R}?")]
    #[case::hybrid(&["Pay {G/W}{G/W}"], "Pay {G/W}{G/W}?")]
    #[case::life(&["Pay 2 life"], "Pay 2 life?")]
    #[case::a_discard(&["Discard a card"], "Discard a card?")]
    #[case::mana_and_energy(&["Pay {1}", "Pay {E}{E}"], "Pay {1} and {E}{E}?")]
    #[case::three_parts(&["Pay {1}", "Pay 2 life", "Sacrifice a creature"], "Pay {1} and 2 life and sacrifice a creature?")]
    fn a_payment_is_offered_with_its_cost_as_printed(
        #[case] parts: &[&str],
        #[case] expected: &str,
    ) {
        let parts: Vec<String> = parts.iter().map(|part| (*part).to_owned()).collect();
        assert_eq!(pay(&parts), expected);
    }

    fn target(json: &str) -> String {
        spec(&serde_json::from_str(json).unwrap())
    }

    fn words(json: &str) -> String {
        pattern(&serde_json::from_str(json).unwrap())
    }

    #[rstest]
    #[case::one(1, "Discard a card.")]
    #[case::two(2, "Discard 2 cards.")]
    #[case::many(7, "Discard 7 cards.")]
    fn a_discard_asks_for_the_cards_it_takes(#[case] count: usize, #[case] expected: &str) {
        assert_eq!(discard(count), expected);
    }

    #[rstest]
    #[case::a_colour(r#"[{"Color":"White"}]"#, 1, "Discard a white card.")]
    #[case::two_of_a_type(r#"[{"Type":"Land"}]"#, 2, "Discard 2 land cards.")]
    #[case::any(r"[]", 1, "Discard a card.")]
    fn a_discard_of_some_cards_calls_them_cards(
        #[case] filter: &str,
        #[case] count: usize,
        #[case] expected: &str,
    ) {
        let filter = serde_json::from_str(filter).unwrap();
        assert_eq!(discard_matching(&filter, count), expected);
        assert_eq!(
            exile_words(&filter, count),
            expected
                .replace("Discard", "Exile")
                .replace('.', " from your hand.")
        );
    }

    fn exile_words(filter: &Selector, count: usize) -> String {
        take_cards("Exile", filter, count, "hand")
    }

    #[rstest]
    #[case::not_yours(
        r#"{"Each":[{"Not":{"Type":"Land"}},{"Not":{"ControlledBy":"You"}}]}"#,
        "Vote for a nonland permanent you don't control."
    )]
    #[case::a_creature(r#"{"Each":[{"Type":"Creature"}]}"#, "Vote for a creature.")]
    #[case::on_the_battlefield(
        r#"{"Each":[{"Not":{"Type":"Land"}},{"In":"Battlefield"}]}"#,
        "Vote for a nonland permanent."
    )]
    #[case::no_words(r#"{"Bound":"x"}"#, "Vote for one.")]
    fn a_vote_says_what_is_voted_for(#[case] from: &str, #[case] expected: &str) {
        assert_eq!(vote(&serde_json::from_str(from).unwrap()), expected);
    }

    #[rstest]
    #[case::attacking_or_blocking(
        r#"[{"Type":"Creature"},{"AnyOf":["Attacking","Blocking"]}]"#,
        "attacking or blocking creature"
    )]
    #[case::two_colors(
        r#"[{"Type":"Creature"},{"AnyOf":[{"Color":"White"},{"Color":"Black"}]}]"#,
        "white or black creature"
    )]
    #[case::nonbasic(r#"[{"Type":"Land"},{"Not":{"Supertype":"Basic"}}]"#, "nonbasic land")]
    #[case::nontoken(r#"[{"Type":"Creature"},{"Not":"Token"}]"#, "nontoken creature")]
    #[case::of_no_type(
        r#"[{"Type":"Creature"},{"Not":{"Subtype":"Human"}}]"#,
        "non-Human creature"
    )]
    #[case::without_a_keyword(
        r#"[{"Type":"Creature"},{"Not":{"HasKeyword":"Flying"}}]"#,
        "creature without flying"
    )]
    fn a_target_says_every_quality_it_needs(#[case] what: &str, #[case] expected: &str) {
        let asked = target(&format!(r#"{{"what":{{"Object":{what}}}}}"#));
        assert!(asked.ends_with(&format!("target {expected}")), "{asked}");
    }

    /// The target of a kicked spell is one, not "any number of" ("if this spell was kicked, instead ...").
    #[rstest]
    #[case::unless_kicked(0, 1)]
    #[case::when_kicked(1, 0)]
    fn a_target_that_hangs_on_the_kicker_is_one(#[case] then: u32, #[case] otherwise: u32) {
        let count =
            format!(r#"{{"When":{{"condition":"Kicked","then":{then},"otherwise":{otherwise}}}}}"#);
        assert_eq!(
            target(&format!(
                r#"{{"what":{{"Object":[{{"Type":"Creature"}}]}},"bounds":{{"min":{count},"max":{count}}}}}"#
            )),
            target(r#"{"what":{"Object":[{"Type":"Creature"}]}}"#)
        );
    }

    #[rstest]
    #[case::one_or_two(1, "2", "one or two target creatures or planeswalkers")]
    #[case::one_or_more(1, "null", "one or more target creatures or planeswalkers")]
    #[case::two_or_more(2, "null", "2 or more target creatures or planeswalkers")]
    fn several_targets_of_two_kinds_are_plural(
        #[case] min: u32,
        #[case] max: &str,
        #[case] expected: &str,
    ) {
        assert_eq!(
            target(&format!(
                r#"{{"what":{{"Object":[{{"AnyOf":[{{"Type":"Creature"}},{{"Type":"Planeswalker"}}]}}]}},"bounds":{{"min":{min},"max":{max}}}}}"#
            )),
            expected
        );
    }

    #[rstest]
    #[case::a_basic_land(
        "Library",
        r#"[{"Supertype":"Basic"},{"Type":"Land"}]"#,
        1,
        1,
        "Search your library for a basic land card."
    )]
    #[case::up_to_two(
        "Library",
        r#"[{"Supertype":"Basic"},{"Type":"Land"}]"#,
        0,
        2,
        "Search your library for up to 2 basic land cards."
    )]
    #[case::exactly_two(
        "Library",
        r#"[{"Supertype":"Basic"},{"Type":"Land"}]"#,
        2,
        2,
        "Search your library for 2 basic land cards."
    )]
    #[case::any_number(
        "Library",
        r#"[{"Type":"Creature"}]"#,
        0,
        usize::MAX,
        "Search your library for any number of creature cards."
    )]
    #[case::land_types(
        "Library",
        r#"[{"AnyOf":[{"Subtype":"Plains"},{"Subtype":"Island"}]}]"#,
        1,
        1,
        "Search your library for a Plains or Island card."
    )]
    #[case::a_supertype(
        "Library",
        r#"[{"Supertype":"Legendary"},{"Type":"Creature"}]"#,
        1,
        1,
        "Search your library for a legendary creature card."
    )]
    #[case::a_name(
        "Library",
        r#"[{"Named":"Wolf"}]"#,
        1,
        1,
        "Search your library for a card named Wolf."
    )]
    #[case::several_names(
        "Library",
        r#"[{"Named":"Wolf"}]"#,
        0,
        4,
        "Search your library for up to 4 cards named Wolf."
    )]
    #[case::any_card("Library", "[]", 1, 1, "Search your library for a card.")]
    #[case::the_zone_in_the_filter_is_the_zone_searched(
        "Library",
        r#"[{"In":"Library"},{"Type":"Land"}]"#,
        1,
        1,
        "Search your library for a land card."
    )]
    #[case::a_graveyard(
        "Graveyard",
        r#"[{"Type":"Creature"}]"#,
        1,
        1,
        "Search your graveyard for a creature card."
    )]
    #[case::a_hand(
        "Hand",
        r#"[{"Type":"Instant"}]"#,
        1,
        1,
        "Search your hand for an instant card."
    )]
    fn a_search_asks_for_the_cards_it_looks_for(
        #[case] zone: &str,
        #[case] filter: &str,
        #[case] min: usize,
        #[case] most: usize,
        #[case] expected: &str,
    ) {
        let zone = serde_json::from_str(&format!("\"{zone}\"")).unwrap();
        let filter = serde_json::from_str(filter).unwrap();
        assert_eq!(search(zone, &filter, min, most), expected);
    }

    #[rstest]
    #[case::one(&["Library"], "your library")]
    #[case::two(&["Library", "Hand"], "your library and/or hand")]
    #[case::three(&["Library", "Hand", "Graveyard"], "your library, hand, and/or graveyard")]
    #[case::another_order(&["Graveyard", "Hand", "Library"], "your graveyard, hand, and/or library")]
    #[case::exile_among_them(&["Library", "Exile"], "your library and/or exile")]
    fn the_zones_of_a_search_are_listed_as_a_card_lists_them(
        #[case] zones: &[&str],
        #[case] expected: &str,
    ) {
        let zones: Vec<ZoneKind> = zones
            .iter()
            .map(|zone| serde_json::from_str(&format!("\"{zone}\"")).unwrap())
            .collect();
        assert_eq!(search_places(&zones), expected);
        let filter = serde_json::from_str(r#"[{"Subtype":"Rune"}]"#).unwrap();
        assert_eq!(
            search_zones(&zones, &filter, 1, 1),
            format!("Search {expected} for a Rune card.")
        );
    }

    #[rstest]
    #[case::two_kinds(
        r#"[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}]"#,
        1,
        "Sacrifice a creature or planeswalker."
    )]
    #[case::a_creature(r#"[{"Type":"Creature"}]"#, 1, "Sacrifice a creature.")]
    #[case::yours(
        r#"[{"Type":"Creature"},{"ControlledBy":"You"}]"#,
        1,
        "Sacrifice a creature you control."
    )]
    #[case::an_artifact(r#"[{"Type":"Artifact"}]"#, 1, "Sacrifice an artifact.")]
    #[case::anything(r"[]", 1, "Sacrifice a permanent.")]
    #[case::itself(r#"["This"]"#, 1, "Sacrifice it.")]
    #[case::two_creatures(r#"[{"Type":"Creature"}]"#, 2, "Sacrifice 2 creatures.")]
    #[case::two_of_two_kinds(
        r#"[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}]"#,
        2,
        "Sacrifice 2 creatures or planeswalkers."
    )]
    #[case::three_tapped_lands(
        r#"[{"Type":"Land"},{"Tapped":null}]"#,
        3,
        "Sacrifice 3 tapped lands."
    )]
    fn a_sacrifice_asks_for_the_permanents_it_takes(
        #[case] filter: &str,
        #[case] count: usize,
        #[case] expected: &str,
    ) {
        assert_eq!(
            sacrifice(&serde_json::from_str(filter).unwrap(), count),
            expected
        );
    }

    #[rstest]
    #[case::any_target(r#"{"what":"AnyTarget"}"#, "any target")]
    #[case::a_player(r#"{"what":"Player"}"#, "target player")]
    #[case::an_opponent(r#"{"what":"Opponent"}"#, "target opponent")]
    #[case::a_creature(r#"{"what":{"Object":[{"Type":"Creature"}]}}"#, "target creature")]
    #[case::yours(
        r#"{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}"#,
        "target creature you control"
    )]
    #[case::a_card_in_your_graveyard(
        r#"{"what":{"Object":[{"In":"Graveyard"},{"OwnedBy":"You"}]}}"#,
        "target card in your graveyard"
    )]
    #[case::coloured_and_tapped(
        r#"{"what":{"Object":[{"Color":"White"},{"Tapped":null},{"Type":"Creature"}]}}"#,
        "target white tapped creature"
    )]
    #[case::small(
        r#"{"what":{"Object":[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Le","to":2}}]}}"#,
        "target creature with power 2 or less"
    )]
    #[case::two_kinds(
        r#"{"what":{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}]}}"#,
        "target creature or planeswalker"
    )]
    #[case::in_an_opponents_graveyard(
        r#"{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"}]},{"Compare":{"stat":"ManaValue","op":"Eq","to":"X"}},{"In":"Graveyard"},{"OwnedBy":"Opponents"}]}}"#,
        "target artifact or creature card with mana value X in an opponent's graveyard"
    )]
    #[case::an_opponent_owns(
        r#"{"what":{"Object":[{"Type":"Creature"},{"OwnedBy":"Opponents"}]}}"#,
        "target creature an opponent owns"
    )]
    #[case::a_nonland_permanent_card(
        r#"{"what":{"Object":[{"Not":{"Type":"Land"}},{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Planeswalker"},{"Type":"Battle"}]},{"In":"Graveyard"},{"OwnedBy":"You"}]}}"#,
        "target nonland permanent card in your graveyard"
    )]
    #[case::a_nonland_permanent_card_as_the_compiler_writes_it(
        r#"{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Battle"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"},{"Type":"Planeswalker"}]},{"Not":{"Type":"Land"}},{"In":"Graveyard"},{"OwnedBy":"You"}]}}"#,
        "target nonland permanent card in your graveyard"
    )]
    #[case::a_permanent_card_without_its_nonland(
        r#"{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Planeswalker"},{"Type":"Battle"}]},{"In":"Graveyard"}]}}"#,
        "target nonland permanent card in a graveyard"
    )]
    #[case::every_permanent_type(
        r#"{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"},{"Type":"Planeswalker"},{"Type":"Battle"}]},{"In":"Exile"}]}}"#,
        "target permanent card in exile"
    )]
    #[case::with_a_counter(
        r#"{"what":{"Object":[{"Type":"Creature"},{"HasCounter":"+1/+1"}]}}"#,
        "target creature with a +1/+1 counter on it"
    )]
    #[case::with_a_named_counter_you_control(
        r#"{"what":{"Object":[{"Type":"Enchantment"},{"ControlledBy":"You"},{"HasCounter":{"Other":"quest"}}]}}"#,
        "target enchantment you control with a quest counter on it"
    )]
    #[case::up_to_one(
        r#"{"what":"Player","bounds":{"min":0,"max":1}}"#,
        "up to one target player"
    )]
    #[case::up_to_two(
        r#"{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":2}}"#,
        "up to 2 target creatures"
    )]
    #[case::exactly_two(r#"{"what":"Player","bounds":{"min":2,"max":2}}"#, "2 target players")]
    #[case::any_number(
        r#"{"what":{"Object":[{"Type":"Artifact"}]},"bounds":{"min":0,"max":null}}"#,
        "any number of target artifacts"
    )]
    #[case::either(
        r#"{"what":{"Either":["Player",{"Object":[{"Type":"Creature"}]}]}}"#,
        "target player or creature"
    )]
    fn a_target_specification_reads_as_a_card_says_it(#[case] json: &str, #[case] expected: &str) {
        assert_eq!(target(json), expected);
    }

    #[rstest]
    #[case::enters(
        r#"{"ZoneChange":{"what":["This"],"to":"Battlefield"}}"#,
        "When it enters the battlefield"
    )]
    #[case::dies(
        r#"{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}}"#,
        "When it dies"
    )]
    #[case::another_dies(
        r#"{"ZoneChange":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}],"from":"Battlefield","to":"Graveyard"}}"#,
        "Whenever a creature you control dies"
    )]
    #[case::lands(
        r#"{"ZoneChange":{"what":[{"Type":"Land"},{"ControlledBy":"You"}],"to":"Battlefield"}}"#,
        "Whenever a land you control enters the battlefield"
    )]
    #[case::attacks(r#"{"Attacks":{"what":["This"]}}"#, "When it attacks")]
    #[case::opponent_casts(
        r#"{"SpellCast":{"by":"Opponents"}}"#,
        "Whenever an opponent casts a spell"
    )]
    #[case::you_cast(
        r#"{"SpellCast":{"what":[{"Type":"Instant"}],"by":"You"}}"#,
        "Whenever you cast an instant spell"
    )]
    #[case::you_cast_from_elsewhere(
        r#"{"SpellCast":{"what":[{"AnyOf":[{"Not":{"WasCast":{"from":"Hand"}}},{"Not":{"OwnedBy":"You"}}]}],"by":"You"}}"#,
        "Whenever you cast a spell from anywhere other than your hand"
    )]
    #[case::cast_from_their_hand(
        r#"{"SpellCast":{"what":[{"Type":"Creature"},{"CastFrom":"Hand"}],"by":"Opponents"}}"#,
        "Whenever an opponent casts a creature spell from their hand"
    )]
    #[case::cast_from_exile(
        r#"{"SpellCast":{"what":[{"WasCast":{"from":"Exile"}}],"by":"You"}}"#,
        "Whenever you cast a spell from exile"
    )]
    #[case::cast_from_a_graveyard(
        r#"{"SpellCast":{"what":[{"WasCast":{"from":"Graveyard"}}],"by":"EachPlayer"}}"#,
        "Whenever a player casts a spell from a graveyard"
    )]
    #[case::cast_at_it(
        r#"{"SpellCast":{"what":[{"Targeting":["This"]}],"by":"You"}}"#,
        "Whenever you cast a spell that targets it"
    )]
    #[case::cast_at_an_opponent_or_their_creature(
        r#"{"SpellCast":{"what":[{"AnyOf":[{"TargetsPlayer":"Opponents"},{"Targeting":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}]}],"by":"You"}}"#,
        "Whenever you cast a spell that targets an opponent or a creature an opponent controls"
    )]
    #[case::kicked(
        r#"{"SpellCast":{"what":["Kicked"],"by":"You"}}"#,
        "Whenever you cast a spell that was kicked"
    )]
    #[case::when_you_do(r#"{"AnyOf":[]}"#, "When you do")]
    #[case::prevented_this_way(
        r#"{"DamagePrevented":{"who":{"Bound":"~this way"}}}"#,
        "Whenever damage is prevented this way"
    )]
    #[case::damage_to_you_prevented(
        r#"{"DamagePrevented":{"who":"You"}}"#,
        "Whenever damage that would be dealt to you is prevented"
    )]
    #[case::sacrificed(
        r#"{"Sacrificed":{"what":[{"Subtype":"Clue"}],"by":"You"}}"#,
        "Whenever you sacrifice a Clue"
    )]
    #[case::upkeep(
        r#"{"StepBegins":{"step":"Upkeep","whose":"You"}}"#,
        "At the beginning of your upkeep"
    )]
    #[case::any_end_step(
        r#"{"StepBegins":{"step":"End"}}"#,
        "At the beginning of each end step"
    )]
    #[case::combat(
        r#"{"StepBegins":{"step":"BeginCombat","whose":"Opponents"}}"#,
        "At the beginning of combat on an opponent's turn"
    )]
    #[case::target(
        r#"{"BecomesTarget":{"what":["This"]}}"#,
        "When it becomes the target of a spell or ability"
    )]
    #[case::target_of_you(
        r#"{"BecomesTarget":{"what":["This"],"by":[{"ControlledBy":"You"}]}}"#,
        "When it becomes the target of a spell or ability you control"
    )]
    #[case::target_of_an_opponent(
        r#"{"BecomesTarget":{"what":["This"],"by":[{"ControlledBy":"Opponents"}]}}"#,
        "When it becomes the target of a spell or ability an opponent controls"
    )]
    #[case::either(
        r#"{"AnyOf":[{"ZoneChange":{"what":["This"],"to":"Battlefield"}},{"Attacks":{"what":["This"]}}]}"#,
        "When it enters the battlefield or it attacks"
    )]
    #[case::no_islands(
        r#"{"State":{"condition":{"Compare":{"left":{"Count":[{"Subtype":"Island"},{"ControlledBy":"You"}]},"op":"Eq","right":0}}}}"#,
        "When you control no Islands"
    )]
    #[case::no_other_creatures(
        r#"{"State":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]},"op":"Eq","right":0}}}}"#,
        "When you control no other creatures"
    )]
    #[case::no_cards_in_hand(
        r#"{"State":{"condition":{"Compare":{"left":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"op":"Eq","right":0}}}}"#,
        "When you have no cards in hand"
    )]
    #[case::no_creatures_at_all(
        r#"{"State":{"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"}]},"op":"Eq","right":0}}}}"#,
        "When there are no creatures"
    )]
    #[case::little_life(
        r#"{"State":{"condition":{"Compare":{"left":{"Life":"You"},"op":"Le","right":10}}}}"#,
        "When you have 10 or less life"
    )]
    #[case::a_state_with_no_phrase(
        r#"{"State":{"condition":"YourTurn"}}"#,
        "When its state is true"
    )]
    #[case::combat_damage(
        r#"{"DealsDamage":{"source":["This"],"combat":true}}"#,
        "When it deals combat damage"
    )]
    #[case::damage_by_a_creature(
        r#"{"DealsDamage":{"source":[{"Type":"Creature"}]}}"#,
        "Whenever a creature deals damage"
    )]
    #[case::dealt_damage(
        r#"{"DealsDamage":{"source":[],"to":"This"}}"#,
        "When it is dealt damage"
    )]
    #[case::a_creature_dealt_damage(
        r#"{"DealsDamage":{"source":[],"to":{"Each":[{"Type":"Creature"}]}}}"#,
        "Whenever a creature is dealt damage"
    )]
    #[case::nth_target(
        r#"{"Nth":{"event":{"BecomesTarget":{"what":["This"],"by":[{"ControlledBy":"You"}]}},"nth":1}}"#,
        "Whenever it becomes the target of a spell or ability you control (time 1 this turn)"
    )]
    #[case::nth_attack(
        r#"{"Nth":{"event":{"Attacks":{"what":["This"]}},"nth":2}}"#,
        "Whenever it attacks (time 2 this turn)"
    )]
    #[case::nth_damage(
        r#"{"Nth":{"event":{"DealsDamage":{"source":[],"to":"This"}},"nth":1}}"#,
        "Whenever it is dealt damage (time 1 this turn)"
    )]
    #[case::noncombat_damage(
        r#"{"DealsDamage":{"source":[{"Type":"Creature"}],"combat":false}}"#,
        "Whenever a creature deals noncombat damage"
    )]
    #[case::you_gain_life(r#"{"LifeGained":{"who":"You"}}"#, "Whenever you gain life")]
    #[case::a_player_gains_life(r#"{"LifeGained":{}}"#, "Whenever a player gains life")]
    #[case::an_opponent_loses_life(
        r#"{"LifeLost":{"who":"Opponents"}}"#,
        "Whenever an opponent loses life"
    )]
    #[case::you_draw(r#"{"Drew":{"who":"You"}}"#, "Whenever you draw a card")]
    #[case::you_discard(r#"{"Discarded":{"by":"You"}}"#, "Whenever you discard a card")]
    #[case::you_discard_a_land(
        r#"{"Discarded":{"what":[{"Type":"Land"}],"by":"You"}}"#,
        "Whenever you discard a land"
    )]
    #[case::becoming_tapped(r#"{"Tapped":{"what":["This"]}}"#, "When it becomes tapped")]
    #[case::tapping_a_land_for_mana(
        r#"{"TappedForMana":{"what":[{"Type":"Land"}],"by":"You"}}"#,
        "Whenever you tap a land for mana"
    )]
    #[case::blocking(r#"{"Blocks":{"what":["This"]}}"#, "When it blocks")]
    #[case::becoming_blocked(r#"{"BecomesBlocked":{"what":["This"]}}"#, "When it becomes blocked")]
    #[case::w2e_unblocked(
        r#"{"Unblocked":{"what":["This"]}}"#,
        "When it attacks and isn't blocked"
    )]
    #[case::w2e_copied(
        r#"{"SpellCopied":{"by":"Opponents"}}"#,
        "Whenever an opponent copies a spell"
    )]
    #[case::w2e_copy_instant(
        r#"{"SpellCopied":{"what":[{"Type":"Instant"}],"by":"You"}}"#,
        "Whenever you copy an instant spell"
    )]
    #[case::attacking_together(
        r#"{"GroupAttacks":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}],"at_least":2}}"#,
        "Whenever 2 or more creatures you control attack"
    )]
    #[case::counters_put(
        r#"{"CountersPut":{"what":[{"Type":"Creature"}]}}"#,
        "Whenever counters are put on a creature"
    )]
    #[case::untapped(
        r#"{"Untapped":{"what":[{"Type":"Creature"}]}}"#,
        "Whenever a creature becomes untapped"
    )]
    #[case::this_untaps(r#"{"Untapped":{"what":["This"]}}"#, "When it becomes untapped")]
    #[case::counters_removed(
        r#"{"CountersRemoved":{"what":["This"]}}"#,
        "Whenever counters are removed from it"
    )]
    #[case::a_chapter(
        r#"{"Chapter":{"number":3}}"#,
        "When its lore counters reach chapter 3"
    )]
    #[case::counters_removed_anywhere(
        r#"{"CountersRemoved":{}}"#,
        "Whenever counters are removed from a permanent"
    )]
    #[case::an_aura_attached_to_this(
        r#"{"Attached":{"what":[{"Subtype":"Aura"}],"to":["This"]}}"#,
        "Whenever an Aura becomes attached to it"
    )]
    #[case::this_attached(
        r#"{"Attached":{"what":["This"],"to":[{"Type":"Creature"}]}}"#,
        "When it becomes attached to a creature"
    )]
    #[case::you_cycle(r#"{"Cycled":{"by":"You"}}"#, "Whenever you cycle a card")]
    #[case::a_player_cycles(r#"{"Cycled":{}}"#, "Whenever a player cycles a card")]
    #[case::you_cycle_this(r#"{"Cycled":{"what":["This"],"by":"You"}}"#, "When you cycle it")]
    #[case::you_become_the_monarch(
        r#"{"BecomesMonarch":{"who":"You"}}"#,
        "Whenever you become the monarch"
    )]
    #[case::an_opponent_becomes_the_monarch(
        r#"{"BecomesMonarch":{"who":"Opponents"}}"#,
        "Whenever an opponent becomes the monarch"
    )]
    #[case::day_or_night_changes(
        r#"{"DayNightChanges":{}}"#,
        "Whenever day becomes night or night becomes day"
    )]
    #[case::night_becomes_day(r#"{"DayNightChanges":{"to":"Day"}}"#, "Whenever night becomes day")]
    #[case::day_becomes_night(
        r#"{"DayNightChanges":{"to":"Night"}}"#,
        "Whenever day becomes night"
    )]
    #[case::you_proliferate(r#"{"Proliferated":{"who":"You"}}"#, "Whenever you proliferate")]
    #[case::you_win_a_flip(r#"{"CoinFlipWon":{"who":"You"}}"#, "Whenever you win a coin flip")]
    #[case::you_win_a_clash(r#"{"W15cClashWon":{"who":"You"}}"#, "Whenever you win a clash")]
    #[case::a_player_wins_a_flip(r#"{"CoinFlipWon":{}}"#, "Whenever a player wins a coin flip")]
    #[case::you_amass(r#"{"Amassed":{"who":"You"}}"#, "Whenever you amass")]
    #[case::you_bolster(r#"{"Bolstered":{"who":"You"}}"#, "Whenever you bolster")]
    #[case::w11c_you_commit_a_crime(
        r#"{"W11cCrime":{"who":"You"}}"#,
        "Whenever you commit a crime"
    )]
    #[case::r116_you_face_a_dilemma(
        r#"{"R116Dilemma":{"who":"You"}}"#,
        "Whenever you face a dilemma"
    )]
    #[case::r116_you_face_a_dilemma(
        r#"{"R116Dilemma":{"who":"You"}}"#,
        "Whenever you face a dilemma"
    )]
    #[case::r116_an_opponent_faces_a_dilemma(
        r#"{"R116Dilemma":{"who":"Opponents"}}"#,
        "Whenever an opponent faces a dilemma"
    )]
    #[case::w11c_an_opponent_commits_a_crime(
        r#"{"W11cCrime":{"who":"Opponents"}}"#,
        "Whenever an opponent commits a crime"
    )]
    #[case::you_expend(r#"{"Expend":{"who":"You","n":4}}"#, "Whenever you expend 4")]
    #[case::an_opponent_expends(
        r#"{"Expend":{"who":"Opponents","n":8}}"#,
        "Whenever an opponent expends 8"
    )]
    #[case::an_opponent_bolsters(
        r#"{"Bolstered":{"who":"Opponents"}}"#,
        "Whenever an opponent bolsters"
    )]
    #[case::this_becomes_monstrous(
        r#"{"BecomesMonstrous":{"what":["This"]}}"#,
        "When it becomes monstrous"
    )]
    #[case::this_vehicle_becomes_crewed(
        r#"{"BecomesCrewed":{"what":["This"]}}"#,
        "When it becomes crewed"
    )]
    #[case::a_vehicle_you_control_becomes_crewed(
        r#"{"BecomesCrewed":{"what":[{"ControlledBy":"You"}]}}"#,
        "Whenever a permanent you control becomes crewed"
    )]
    #[case::this_mount_becomes_saddled(
        r#"{"BecomesSaddled":{"what":["This"]}}"#,
        "When it becomes saddled"
    )]
    #[case::the_first_crew_each_turn(
        r#"{"Nth":{"event":{"BecomesCrewed":{"what":["This"]}},"nth":1}}"#,
        "Whenever it becomes crewed (time 1 this turn)"
    )]
    #[case::this_class_becomes_level_two(
        r#"{"BecomesLevel":{"what":["This"],"level":2}}"#,
        "When it becomes level 2"
    )]
    #[case::a_creature_adapts(
        r#"{"Adapted":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}]}}"#,
        "Whenever a creature you control adapts"
    )]
    #[case::an_opponent_amasses(
        r#"{"Amassed":{"who":"Opponents"}}"#,
        "Whenever an opponent amasses"
    )]
    #[case::a_player_becomes_the_monarch(
        r#"{"BecomesMonarch":{}}"#,
        "Whenever a player becomes the monarch"
    )]
    #[case::attacking_the_monarch(
        r#"{"AttacksPlayer":{"what":[{"Type":"Creature"}],"at":"Monarch"}}"#,
        "Whenever a creature attacks the monarch"
    )]
    #[case::attacking_the_player_with_the_most_life(
        r#"{"AttacksPlayer":{"what":["This"],"at":"MostLife"}}"#,
        "Whenever it attacks the player with the most life"
    )]
    #[case::attacking_alone(
        r#"{"AttacksAlone":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}]}}"#,
        "Whenever a creature you control attacks alone"
    )]
    #[case::the_monarchs_end_step(
        r#"{"StepBegins":{"step":"End","whose":"Monarch"}}"#,
        "At the beginning of the monarch's end step"
    )]
    #[case::entering_from_anywhere_but_a_hand(
        r#"{"ZoneChangeExcept":{"what":[{"Type":"Land"}],"except":"Hand","to":"Battlefield"}}"#,
        "Whenever a land moves to the battlefield from anywhere but a hand"
    )]
    #[case::entering_from_anywhere_but_your_hand(
        r#"{"ZoneChangeExcept":{"what":[{"Type":"Land"}],"except":"Hand","owner":"You","to":"Battlefield"}}"#,
        "Whenever a land moves to the battlefield from anywhere but your hand"
    )]
    #[case::entering_from_anywhere_but_an_opponents_graveyard(
        r#"{"ZoneChangeExcept":{"what":[{"Type":"Land"}],"except":"Graveyard","owner":"Opponents","to":"Battlefield"}}"#,
        "Whenever a land moves to the battlefield from anywhere but an opponent's graveyard"
    )]
    fn a_trigger_pattern_reads_as_a_card_says_it(#[case] json: &str, #[case] expected: &str) {
        assert_eq!(words(json), expected);
    }

    #[rstest]
    #[case::attacks("Battle cry", "Whenever it attacks", "Battle cry: whenever it attacks")]
    #[case::cast(
        "Prowess",
        "Whenever you cast a noncreature spell",
        "Prowess: whenever you cast a noncreature spell"
    )]
    #[case::nothing("Ward", "", "Ward: ")]
    fn a_keywords_trigger_is_told_by_the_keyword(
        #[case] keyword: &str,
        #[case] said: &str,
        #[case] expected: &str,
    ) {
        assert_eq!(keyword_trigger(keyword, said), expected);
    }

    fn may_words(json: &str) -> String {
        may(&serde_json::from_str::<Vec<Effect>>(json).unwrap())
    }

    #[rstest]
    #[case::a_look(
        r#"[{"LookAtTop":{"count":1,"as":"top"}}]"#,
        "Look at the top card of your library?"
    )]
    #[case::a_look_at_more(
        r#"[{"LookAtTop":{"count":5,"as":"top"}}]"#,
        "Look at the top 5 cards of your library?"
    )]
    #[case::exiled(
        r#"[{"ExileTop":{"count":1,"as":"top"}}]"#,
        "Exile the top card of your library?"
    )]
    #[case::a_search(
        r#"[{"Search":{"filter":[{"Supertype":"Basic"},{"Type":"Land"}],"as":"l"}},{"Shuffle":{}}]"#,
        "Search your library for a basic land card?"
    )]
    #[case::a_search_for_more(
        r#"[{"Search":{"filter":[{"Type":"Creature"}],"count":{"min":0,"max":2},"as":"l"}},{"Shuffle":{}}]"#,
        "Search your library for up to 2 creature cards?"
    )]
    #[case::seen_to_the_graveyard(
        r#"[{"Move":{"what":{"Bound":"top"},"to":"Graveyard"}}]"#,
        "Put that card into your graveyard?"
    )]
    #[case::the_top_to_the_bottom(
        r#"[{"Move":{"what":{"Each":[{"In":"Library"},{"OwnedBy":"You"},"TopOfLibrary"]},"to":{"Library":{"place":"Bottom"}}}}]"#,
        "Put that card on the bottom of your library?"
    )]
    #[case::shown_then_kept(
        r#"[{"Reveal":{"what":{"Bound":"top"}}},{"Move":{"what":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}}]},"to":"Hand"}}]"#,
        "Put that card into your hand?"
    )]
    #[case::seen_in_play(
        r#"[{"Move":{"what":{"Bound":"top"},"to":{"Battlefield":{"tapped":true}}}}]"#,
        "Put that card onto the battlefield tapped?"
    )]
    #[case::each_player_on_their_own(
        r#"[{"Choose":{"who":{"Bound":"p"},"from":{"Each":[{"Type":"Creature"},{"ControlledBy":{"Bound":"p"}}]},"as":"c"}},{"PutCounters":{"on":{"Bound":"c"},"counter":"+1/+1","count":2,"by":{"Bound":"p"}}}]"#,
        "Put 2 +1/+1 counters on a creature you control?"
    )]
    #[case::a_noted_card_copied_and_cast(
        r#"[{"R6008CopyNoted":{"as":"copy"}},{"CastFromZone":{"what":{"Bound":"copy"},"free":true}}]"#,
        "Create a copy of the noted card and cast it without paying its mana cost?"
    )]
    #[case::another_card_says_nothing(
        r#"[{"Move":{"what":{"Bound":"pile"},"to":"Graveyard"}}]"#,
        ""
    )]
    fn a_may_about_a_library_says_what_is_done_with_it(#[case] json: &str, #[case] expected: &str) {
        assert_eq!(may_words(json), expected);
    }

    #[rstest]
    #[case::draw("[{\"Draw\":{}}]", "Draw a card?")]
    #[case::draw_more("[{\"Draw\":{\"count\":3}}]", "Draw 3 cards?")]
    #[case::discard("[{\"Discard\":{}}]", "Discard a card?")]
    #[case::mill("[{\"Mill\":{\"count\":2}}]", "Mill 2 cards?")]
    #[case::scry("[{\"Scry\":{\"count\":2}}]", "Scry 2?")]
    #[case::life("[{\"GainLife\":{\"amount\":4}}]", "Gain 4 life?")]
    #[case::lose("[{\"LoseLife\":{\"amount\":1}}]", "Lose 1 life?")]
    #[case::two(
        "[{\"Draw\":{}},{\"GainLife\":{\"amount\":1}}]",
        "Draw a card and gain 1 life?"
    )]
    #[case::three(
        "[{\"Draw\":{}},{\"Discard\":{}},{\"LoseLife\":{\"amount\":1}}]",
        "Draw a card, discard a card and lose 1 life?"
    )]
    #[case::done_to_another("[{\"Draw\":{\"who\":\"Opponents\"}}]", "")]
    #[case::a_random_discard("[{\"Discard\":{\"random\":true}}]", "")]
    #[case::an_amount_that_is_not_a_number("[{\"Draw\":{\"count\":\"X\"}}]", "")]
    #[case::one_effect_without_words("[{\"Draw\":{}},{\"Untap\":{\"what\":\"This\"}}]", "")]
    #[case::no_effect("[]", "")]
    #[case::a_land_from_the_hand(
        r#"[{"Choose":{"from":{"Each":[{"In":"Hand"},{"OwnedBy":"You"},{"Type":"Land"}]},"as":"c"}},{"Move":{"what":{"Bound":"c"},"to":{"Battlefield":{}}}}]"#,
        "Put a land card from your hand onto the battlefield?"
    )]
    #[case::into_the_attack(
        r#"[{"Choose":{"from":{"Each":[{"In":"Hand"},{"OwnedBy":"You"},{"Type":"Creature"}]},"as":"c"}},{"Move":{"what":{"Bound":"c"},"to":{"Battlefield":{"tapped":true}},"as":"m"}},{"JoinAttack":{"what":{"Bound":"m"}}}]"#,
        "Put a creature card from your hand onto the battlefield tapped and attacking?"
    )]
    #[case::another_card_is_moved(
        r#"[{"Choose":{"from":{"Each":[{"In":"Hand"},{"OwnedBy":"You"}]},"as":"c"}},{"Move":{"what":{"Bound":"d"},"to":{"Battlefield":{}}}}]"#,
        ""
    )]
    #[case::a_counter_on_a_chosen_one(
        r#"[{"Choose":{"from":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"as":"c"}},{"PutCounters":{"on":{"Bound":"c"},"counter":"loyalty"}}]"#,
        "Put a loyalty counter on a creature you control?"
    )]
    #[case::back_to_the_hand(
        r#"[{"Move":{"what":{"Target":0},"to":"Hand"}}]"#,
        "Return the target to its owner's hand?"
    )]
    #[case::third_from_the_top(
        r#"[{"Move":{"what":"Triggering","to":{"Library":{"place":{"Below":2}}}}}]"#,
        "Put it into its owner's library under the top 2 cards?"
    )]
    #[case::tap_or_untap(
        r#"[{"TapOrUntap":{"what":{"Target":0}}}]"#,
        "Tap or untap the target?"
    )]
    #[case::a_counter_removed(
        r#"[{"RemoveCounters":{"from":"This","counter":{"Other":"menace"}}},{"Draw":{}}]"#,
        "Remove a menace counter from this permanent?"
    )]
    #[case::a_counter_moved(
        r#"[{"MoveCounters":{"from":"This","to":"Triggering"}}]"#,
        "Move a counter from this permanent onto the other one?"
    )]
    #[case::a_sticker(
        r#"[{"PutSticker":{"on":[{"Not":{"Type":"Land"}},{"OwnedBy":"You"}]}}]"#,
        "Put a sticker on a nonland permanent you own?"
    )]
    #[case::a_sacrifice_first(
        r#"[{"Sacrifice":{"filter":[{"Type":"Creature"}],"as":"s"}},{"BecomeMonarch":{}}]"#,
        "Sacrifice a creature?"
    )]
    #[case::pairing_with_the_creature_that_entered(
        r#"[{"Pair":{"what":"This","with":"Triggering"}}]"#,
        "Pair this creature with the creature that entered?"
    )]
    #[case::pairing_with_a_chosen_creature(
        r#"[{"Choose":{"from":"This","as":"partner"}},{"Pair":{"what":"This","with":{"Bound":"partner"}}}]"#,
        "Pair this creature with another creature?"
    )]
    #[case::partner_with_fetches_the_named_card(
        r#"[{"Search":{"who":{"Target":0},"filter":[{"Named":"Okaun, Eye of Chaos"}],"as":"partner"}},{"Move":{"what":{"Bound":"partner"},"to":"Hand"}}]"#,
        "Put Okaun, Eye of Chaos into your hand from your library?"
    )]
    #[case::a_search_for_a_type_is_not_named(
        r#"[{"Search":{"filter":[{"Type":"Land"}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":"Hand"}}]"#,
        "Search your library for a land card?"
    )]
    fn a_may_asks_what_its_effects_do_or_nothing(#[case] json: &str, #[case] expected: &str) {
        assert_eq!(may_words(json), expected);
    }

    #[rstest]
    #[case::opponents(r#""Opponents""#, "Choose an opponent.")]
    #[case::everyone(r#""EachPlayer""#, "Choose a player.")]
    #[case::a_target(r#"{"Target":0}"#, "Choose a player.")]
    fn a_choice_among_players_asks_for_one(#[case] from: &str, #[case] expected: &str) {
        assert_eq!(
            choose_player(&serde_json::from_str(from).unwrap()),
            expected
        );
    }

    fn objects(from: &str, min: usize, most: usize) -> String {
        choose_objects(&serde_json::from_str(from).unwrap(), min, most)
    }

    #[rstest]
    #[case::a_card_in_hand(
        r#"{"Each":[{"In":"Hand"},{"OwnedBy":"You"}]}"#,
        1,
        1,
        "Choose a card in your hand."
    )]
    #[case::two_cards(
        r#"{"Each":[{"In":"Hand"},{"OwnedBy":"You"}]}"#,
        2,
        2,
        "Choose 2 cards in your hand."
    )]
    #[case::up_to_two(
        r#"{"Each":[{"In":"Hand"},{"OwnedBy":"You"}]}"#,
        0,
        2,
        "Choose up to 2 cards in your hand."
    )]
    #[case::a_creature(
        r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#,
        1,
        1,
        "Choose a creature you control."
    )]
    #[case::of_what_was_found(r#"{"Bound":"found"}"#, 1, 1, "Choose a card.")]
    #[case::some_of_what_was_found(r#"{"Bound":"found"}"#, 2, 2, "Choose 2 cards.")]
    #[case::an_unpaired_creature_of_the_player(
        r#"{"Each":[{"Type":"Creature"},"Other",{"ControlledBy":"You"},{"Not":"Paired"}]}"#,
        1,
        1,
        "Choose another unpaired creature you control."
    )]
    fn a_choice_of_objects_asks_for_what_it_takes(
        #[case] from: &str,
        #[case] min: usize,
        #[case] most: usize,
        #[case] expected: &str,
    ) {
        assert_eq!(objects(from, min, most), expected);
    }

    #[rstest]
    #[case::out_of_a_pile(
        r#"{"Each":[{"Type":"Land"},{"In":"Library"}]}"#,
        0,
        1,
        "Choose up to one land card."
    )]
    #[case::of_a_graveyard(
        r#"{"Each":[{"Type":"Land"},{"In":"Graveyard"},{"OwnedBy":"You"}]}"#,
        0,
        2,
        "Choose up to 2 land cards in your graveyard."
    )]
    fn cards_laid_out_are_called_cards(
        #[case] from: &str,
        #[case] min: usize,
        #[case] most: usize,
        #[case] expected: &str,
    ) {
        assert_eq!(
            choose_cards(&serde_json::from_str(from).unwrap(), min, most),
            expected
        );
    }

    #[rstest]
    #[case(&["heads", "tails"], "heads or tails")]
    #[case(&["Forest", "Plains", "Island"], "Forest, Plains, or Island")]
    #[case(&["haste"], "haste")]
    fn words_to_choose_from_are_listed_as_a_card_lists_them(
        #[case] words: &[&str],
        #[case] expected: &str,
    ) {
        assert_eq!(listed_or(words), expected);
    }
}
