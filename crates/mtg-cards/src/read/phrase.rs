//! Noun phrases of the rules: who, which objects, how many, under what condition, for how long.

use super::{generic, more, parts, written};
use crate::compile::{every_zone, yours_in_every_zone};
use crate::modify::Duration;
use crate::refs::{Bounds, Pred, Ref, Selector, TargetSet, TargetSpec, Targetable, ZoneKind};
use crate::trigger::TriggerPattern;
use crate::value::{Amount, Cmp, Condition, CounterKind, StatKind};

/// What a phrase needs to know about the ability it sits in: the targets its `Target(n)` references name.
#[derive(Clone, Copy)]
pub(super) struct Ctx<'a> {
    /// The ability's target specifications.
    pub targets: &'a [TargetSpec],
    /// Whether the rules object is a spell as this is done, not a permanent.
    pub spell: bool,
    /// Whether what triggered the ability is a player ("that player").
    by_player: bool,
    /// How deep the phrases of targets nest, which stops a target that names itself.
    depth: u8,
}

impl<'a> Ctx<'a> {
    /// A context with the targets of an ability.
    pub(super) const fn new(targets: &'a [TargetSpec]) -> Self {
        Ctx {
            targets,
            spell: false,
            by_player: false,
            depth: 0,
        }
    }

    /// A context of a spell's own effects, where the source is the spell.
    pub(super) const fn spell(targets: &'a [TargetSpec]) -> Self {
        let mut ctx = Ctx::new(targets);
        ctx.spell = true;
        ctx
    }

    /// The same ability with the targets of one of its parts.
    pub(super) const fn with_targets<'b>(&self, targets: &'b [TargetSpec]) -> Ctx<'b> {
        Ctx {
            targets,
            spell: self.spell,
            by_player: self.by_player,
            depth: self.depth,
        }
    }

    /// The same ability, set off by this event.
    pub(super) fn set_off_by(self, when: &TriggerPattern) -> Self {
        Ctx {
            by_player: about_a_player(when),
            ..self
        }
    }

    /// A context with no targets.
    pub(super) const fn none() -> Ctx<'static> {
        Ctx {
            targets: &[],
            spell: false,
            by_player: false,
            depth: 0,
        }
    }

    /// The same targets, one level down.
    const fn deeper(self) -> Self {
        Ctx {
            depth: self.depth + 1,
            ..self
        }
    }
}

/// Whether the subject of an event is always a player: a step of their turn, their life, damage dealt to them.
fn about_a_player(when: &TriggerPattern) -> bool {
    match when {
        TriggerPattern::StepBegins { .. }
        | TriggerPattern::LifeGained { .. }
        | TriggerPattern::LifeLost { .. } => true,
        TriggerPattern::DealsDamage { to: Some(to), .. } => {
            matches!(to, Ref::You | Ref::Opponents | Ref::EachPlayer)
        }
        TriggerPattern::AnyOf(options) => options.iter().all(about_a_player),
        TriggerPattern::Batch(inner) => about_a_player(inner),
        _ => false,
    }
}

/// The source of the ability: a spell while it resolves, else a permanent.
const fn source_noun(ctx: &Ctx) -> &'static str {
    if ctx.spell {
        "this spell"
    } else {
        "this permanent"
    }
}

/// A player or object reference as words.
pub(super) fn who(ctx: &Ctx, reference: &Ref) -> String {
    match reference {
        Ref::You => "you".to_owned(),
        Ref::Opponents => "each opponent".to_owned(),
        Ref::EachPlayer => "each player".to_owned(),
        Ref::This => source_noun(ctx).to_owned(),
        Ref::Target(index) => target(ctx, *index),
        Ref::Triggering if ctx.by_player => "that player".to_owned(),
        Ref::Triggering => "what triggered this".to_owned(),
        Ref::TriggeringPlayer | Ref::R115Causer => "that player".to_owned(),
        Ref::TriggeringFirst => "the first of what triggered this".to_owned(),
        Ref::Dealer => "the source of the damage".to_owned(),
        Ref::DealerPlayer => "the player who controlled it".to_owned(),
        Ref::Against => "what it went against".to_owned(),
        Ref::Attached => "the permanent it is attached to".to_owned(),
        Ref::Granter => "the permanent that gave it this ability".to_owned(),
        Ref::AttachedPlayer => "the player it is attached to".to_owned(),
        Ref::Monarch => "the monarch".to_owned(),
        Ref::Spotlit => "the hero in the spotlight".to_owned(),
        Ref::Chosen => "the chosen object".to_owned(),
        Ref::Promised => "the opponent you promised a gift".to_owned(),
        Ref::R4700OtherChosen => "the other chosen player".to_owned(),
        Ref::R110Seat(seat) => format!("the player in seat {seat}"),
        Ref::R6112FixedPlayer(inner) => who(ctx, inner),
        Ref::R111LastDamagedYou(_) => {
            "the controller of the last source that dealt damage to you this turn".to_owned()
        }
        Ref::R111BlockedController { .. } => {
            "the player who controlled it when it became blocked".to_owned()
        }
        Ref::R111Object(id) => format!("the object {}", id.0),
        Ref::R6072Source { .. } => "the permanent that made it".to_owned(),
        Ref::CleMaker => "the permanent that made this token".to_owned(),
        Ref::Defending => "the defending player".to_owned(),
        Ref::Attacked => "the attacked player".to_owned(),
        Ref::Ce6Attacking => "the player you're attacking".to_owned(),
        Ref::AttackedThisTurn => "each opponent you attacked this turn".to_owned(),
        Ref::R6601HighestRollers => "each player who had the highest result".to_owned(),
        Ref::MostLife => "the player with the most life".to_owned(),
        Ref::Teammates => "your teammates".to_owned(),
        Ref::YourTeam => "your team".to_owned(),
        Ref::OtherPlayers => "each other player".to_owned(),
        Ref::R6501PlayersFromYou => "each player, starting with you".to_owned(),
        Ref::ActivePlayer => "the active player".to_owned(),
        Ref::Chooser => "the player choosing".to_owned(),
        Ref::Asker => "the player asking".to_owned(),
        Ref::ModesChooser => "the player who chose the modes".to_owned(),
        Ref::Bound(name) => format!("\u{201c}{name}\u{201d}"),
        Ref::Paid => "what was paid".to_owned(),
        Ref::Ce6GotCounters { .. } => {
            "the objects that had counters put on them this way".to_owned()
        }
        Ref::Convoked => "the creatures that convoked it".to_owned(),
        Ref::Affected => "the object it applies to".to_owned(),
        Ref::Candidate => "the object being judged".to_owned(),
        Ref::Remembered { on, slot } => format!("what {} remembers as {slot}", who(ctx, on)),
        Ref::LastExiledWith { on, .. } => format!("the last such card {} exiled", who(ctx, on)),
        Ref::R406PileTop { on } => format!("the top card of the pile {} exiled", who(ctx, on)),
        Ref::Delved => "the cards exiled with its delve".to_owned(),
        Ref::R114ChosenObject => "the chosen creature".to_owned(),
        Ref::R6702CraftedWith => "the exiled cards used to craft it".to_owned(),
        Ref::ControllerOf(inner) => format!("the controller of {}", who(ctx, inner)),
        Ref::OpponentsOf(inner) => format!("the opponents of {}", who(ctx, inner)),
        Ref::OwnerOf(inner) => format!("the owner of {}", who(ctx, inner)),
        Ref::PlayersWhere { who: players, test } => format!(
            "{} for whom \u{201c}{}\u{201d} holds",
            who(ctx, players),
            condition(ctx, test)
        ),
        Ref::OrController(inner) => format!("{} or its controller", who(ctx, inner)),
        Ref::R6602FromYou => "each player in turn order, starting with you".to_owned(),
        Ref::Seated { of, side, opponent } => format!(
            "the {} to the {} of {}",
            if *opponent { "opponent" } else { "player" },
            match side {
                crate::refs::Side::Left => "left",
                crate::refs::Side::Right => "right",
            },
            who(ctx, of)
        ),
        Ref::Arrived { of, .. } => format!("the card {} became", who(ctx, of)),
        Ref::Departed(of) => format!("{} as it was", who(ctx, of)),
        Ref::SourceOf(of) => format!("the source of {}", who(ctx, of)),
        Ref::Each(objects) => format!(
            "each {}",
            everywhere(objects, selector(ctx, objects), "any")
        ),
        Ref::Union(parts) => parts
            .iter()
            .map(|part| who(ctx, part))
            .collect::<Vec<_>>()
            .join(" and "),
    }
}

/// "draws" for "draw": the verb after a subject other than you.
fn third(verb: &str) -> String {
    let consonant_y = verb.ends_with('y')
        && verb
            .chars()
            .rev()
            .nth(1)
            .is_some_and(|c| !"aeiou".contains(c));
    if consonant_y {
        format!("{}ies", &verb[..verb.len() - 1])
    } else if verb.ends_with(['s', 'x', 'z']) || verb.ends_with("ch") || verb.ends_with("sh") {
        format!("{verb}es")
    } else {
        format!("{verb}s")
    }
}

/// A player and what they do: "you draw a card", "each opponent draws a card".
pub(super) fn verb(ctx: &Ctx, player: &Ref, base: &str, rest: &str) -> String {
    let tail = if rest.is_empty() {
        String::new()
    } else {
        format!(" {rest}")
    };
    if player.is_you() {
        format!("you {base}{tail}")
    } else {
        format!("{} {}{tail}", who(ctx, player), third(base))
    }
}

/// "your" or "target player's": a reference as a possessive.
pub(super) fn whose(ctx: &Ctx, reference: &Ref) -> String {
    match reference {
        Ref::You => "your".to_owned(),
        other => format!("{}'s", who(ctx, other)),
    }
}

/// What a target is called where nothing says what it is: "the target", "the second target".
pub fn nth_target(index: u8) -> String {
    match index {
        0 => "the target".to_owned(),
        1 => "the second target".to_owned(),
        2 => "the third target".to_owned(),
        _ => format!("target {}", u16::from(index) + 1),
    }
}

/// The target the n-th specification asks for, "the target" when the ability has no such specification.
fn target(ctx: &Ctx, index: u8) -> String {
    match ctx.targets.get(usize::from(index)) {
        Some(spec) if ctx.depth < 3 => spec_text(&ctx.deeper(), spec),
        // A delayed ability names the targets of the one that set it up, which it doesn't hold.
        _ => nth_target(index),
    }
}

/// A target specification: "target creature", "up to two target creatures", "any target".
pub(super) fn spec_text(ctx: &Ctx, spec: &TargetSpec) -> String {
    let (min, max) = (&spec.bounds.min, &spec.bounds.max);
    let one = Bounds::default();
    let counted = spec.bounds != one;
    let single = targetable(ctx, &spec.what, false);
    let text = if counted {
        let many = targetable(ctx, &spec.what, true);
        match (min, max) {
            (Amount::Fixed(0), Some(most)) => format!("up to {} {many}", amount(ctx, most)),
            (Amount::Fixed(0), None) => format!("any number of {many}"),
            (Amount::Fixed(1), None) => format!("one or more {many}"),
            (least, Some(most)) if least == most => format!("{} {many}", amount(ctx, least)),
            (least, Some(most)) => {
                format!("{} to {} {many}", amount(ctx, least), amount(ctx, most))
            }
            (least, None) => format!("at least {} {many}", amount(ctx, least)),
        }
    } else {
        single
    };
    match &spec.divide {
        Some(total) => format!("{text}, dividing {} among them", amount(ctx, total)),
        None => text,
    }
}

/// What a target can be, as one thing or as several.
fn targetable(ctx: &Ctx, what: &Targetable, plural: bool) -> String {
    let noun = |text: &str| {
        if plural {
            format!("target {}", pluralize(text))
        } else {
            format!("target {text}")
        }
    };
    match what {
        Targetable::AnyTarget if plural => "targets".to_owned(),
        Targetable::AnyTarget => "any target".to_owned(),
        Targetable::Player => noun("player"),
        Targetable::Opponent => noun("opponent"),
        Targetable::Object(objects) if plural => format!("target {}", selectors(ctx, objects)),
        Targetable::Object(objects) => noun(&selector(ctx, objects)),
        Targetable::Either(options) => options
            .iter()
            .map(|option| targetable(ctx, option, plural))
            .enumerate()
            .map(|(at, text)| match text.strip_prefix("target ") {
                Some(rest) if at > 0 => rest.to_owned(),
                _ => text,
            })
            .collect::<Vec<_>>()
            .join(" or "),
        Targetable::Together { what, rule } => {
            format!("{} {}", targetable(ctx, what, plural), together(ctx, rule))
        }
        Targetable::Another { what, .. } => {
            let inner = targetable(ctx, what, plural);
            match inner.strip_prefix("target ") {
                Some(rest) => format!("another target {rest}"),
                None => format!("another {inner}"),
            }
        }
        Targetable::PerPlayer { players, what } => format!(
            "{} controlled by each of {}",
            noun(&selector(ctx, what)),
            who(ctx, players)
        ),
        Targetable::ChosenBy { who: chooser, what } => format!(
            "{} chosen by {}",
            targetable(ctx, what, plural),
            who(ctx, chooser)
        ),
        Targetable::AtRandom(what) => format!("{} chosen at random", targetable(ctx, what, plural)),
        Targetable::R112OpponentChooses(what) => {
            format!("{} of an opponent's choice", targetable(ctx, what, plural))
        }
        Targetable::PlayerAmong(among) => noun(&format!("player among {}", who(ctx, among))),
        Targetable::Clread23AsChosen(among) => noun(&format!(
            "player among {} as the target is chosen",
            who(ctx, among)
        )),
    }
}

/// What the members of a set have in common or may not share: "with different names".
pub(super) fn together(ctx: &Ctx, rule: &TargetSet) -> String {
    match rule {
        TargetSet::SameController => "controlled by the same player".to_owned(),
        TargetSet::DifferentControllers => "controlled by different players".to_owned(),
        TargetSet::DifferentNames => "with different names".to_owned(),
        TargetSet::DifferentManaValues => "with different mana values".to_owned(),
        TargetSet::DifferentPowers => "with different powers".to_owned(),
        TargetSet::DifferentColorSets => "with different colors".to_owned(),
        TargetSet::OneOfEachType(_) => "of different types".to_owned(),
        TargetSet::SameToughness => "with equal toughness".to_owned(),
        TargetSet::SharedCreatureType => "of the creature type of your choice".to_owned(),
        TargetSet::TotalManaValueAtMost(most) => {
            format!("with total mana value {} or less", amount(ctx, most))
        }
        TargetSet::TotalPowerAtMost(most) => {
            format!("with total power {} or less", amount(ctx, most))
        }
        TargetSet::AllOrNone => "all of them or none".to_owned(),
        TargetSet::TotalPowerAtLeast(least) => {
            format!("with total power {} or greater", amount(ctx, least))
        }
        TargetSet::CardTypesAtLeast(least) => {
            format!("with {} or more card types among them", amount(ctx, least))
        }
    }
}

/// "creature" to "creatures": the last word takes an s.
fn pluralize(noun: &str) -> String {
    if noun.ends_with('s') {
        noun.to_owned()
    } else {
        format!("{noun}s")
    }
}

/// Where a part of a selector goes in the phrase.
enum Part {
    /// Before the noun ("tapped", "red").
    Before(String),
    /// A subtype, the most specific noun.
    Subtype(String),
    /// A card type.
    Type(String),
    /// What kind of object it is ("spell", "activated ability").
    Kind(String),
    /// After the noun ("you control", "with flying").
    After(String),
}

/// A selector as a noun phrase: "tapped creature you control".
pub(super) fn selector(ctx: &Ctx, objects: &Selector) -> String {
    written::settle(
        noun_phrase(ctx, objects, false, default_noun(objects)),
        || written::selector(ctx, objects, false),
    )
}

/// A selector as a plural noun phrase: "tapped creatures you control".
pub(super) fn selectors(ctx: &Ctx, objects: &Selector) -> String {
    written::settle(
        noun_phrase(ctx, objects, true, default_noun(objects)),
        || written::selector(ctx, objects, true),
    )
}

/// A selector of the source of damage as a noun phrase: a selector that names no kind of object is any source, a spell
/// as well as a permanent ("other source you control").
pub(super) fn source(ctx: &Ctx, objects: &Selector) -> String {
    noun_phrase(ctx, objects, false, "source")
}

/// The words of a selector that names one object, which takes no article: "this permanent", "what was paid".
pub(super) fn the_one(ctx: &Ctx, objects: &Selector) -> Option<String> {
    match objects.0.as_slice() {
        [Pred::This] => Some(who(ctx, &Ref::This)),
        [Pred::Is(one)] => Some(who(ctx, one)),
        _ => None,
    }
}

/// A selector as a noun phrase with its article: "a permanent", "an artifact you control".
pub(super) fn a_selector(ctx: &Ctx, objects: &Selector) -> String {
    if let Some(one) = the_one(ctx, objects) {
        return one;
    }
    let noun = selector(ctx, objects);
    format!("{} {noun}", article(&noun))
}

/// A selector of cards in a library with its article: "a nonland card with a different name than target spell", "a
/// creature card".
pub(super) fn a_card(ctx: &Ctx, objects: &Selector) -> String {
    let phrase = named_kind(ctx, objects, "card", false);
    format!("{} {phrase}", article(&phrase))
}

/// A selector as a phrase that always ends in the kind of thing it picks: "nonland cards", "instant spells".
pub(super) fn named_kind(ctx: &Ctx, objects: &Selector, kind: &str, plural: bool) -> String {
    let (mut before, mut subtypes, mut types, mut after) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for part in placed(ctx, objects) {
        match part {
            Part::Before(text) => before.push(text),
            Part::Subtype(text) => subtypes.push(text),
            Part::Type(text) | Part::Kind(text) if text != kind => types.push(text),
            Part::Type(_) | Part::Kind(_) => {}
            Part::After(text) => after.push(text),
        }
    }
    subtypes.extend(types);
    subtypes.push(if plural {
        pluralize(kind)
    } else {
        kind.to_owned()
    });
    before
        .into_iter()
        .chain([subtypes.join(" ")])
        .chain(after)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The parts of a selector over every zone: "you control, and those you own that aren't on the battlefield".
fn in_every_zone(ctx: &Ctx, objects: &Selector) -> Vec<Part> {
    let [yours, elsewhere] = yours_in_every_zone();
    let mut said = Vec::new();
    let mut owned = false;
    for pred in &objects.0 {
        if *pred == yours || *pred == Pred::ControlledBy(Ref::You) {
            owned = true;
        } else if *pred != elsewhere && !every_zone(pred) {
            said.push(part(ctx, pred));
        }
    }
    said.push(Part::After(
        if owned {
            "you control, and those you own that aren't on the battlefield"
        } else {
            "in every zone"
        }
        .to_owned(),
    ));
    said
}

/// The parts of a selector in its order, a hand, library or graveyard and its owner as one: "in your library", "in
/// target player's hand".
fn placed(ctx: &Ctx, objects: &Selector) -> Vec<Part> {
    if objects.0.iter().any(every_zone) {
        return in_every_zone(ctx, objects);
    }
    let zone = objects.0.iter().find_map(|pred| match pred {
        Pred::In(ZoneKind::Hand) => Some("hand"),
        Pred::In(ZoneKind::Library) => Some("library"),
        Pred::In(ZoneKind::Graveyard) => Some("graveyard"),
        _ => None,
    });
    let owner = objects.0.iter().find_map(|pred| match pred {
        Pred::OwnedBy(Ref::Opponents) => Some("an opponent's".to_owned()),
        Pred::OwnedBy(Ref::EachPlayer) => Some("a player's".to_owned()),
        Pred::OwnedBy(owner) => Some(whose(ctx, owner)),
        _ => None,
    });
    let (Some(zone), Some(owner)) = (zone, owner) else {
        return objects.0.iter().map(|pred| part(ctx, pred)).collect();
    };
    let top = zone == "library" && objects.0.contains(&Pred::TopOfLibrary);
    objects
        .0
        .iter()
        .filter_map(|pred| match pred {
            Pred::OwnedBy(_) => None,
            Pred::TopOfLibrary if top => None,
            Pred::In(ZoneKind::Library) if top => {
                Some(Part::After(format!("on top of {owner} library")))
            }
            Pred::In(ZoneKind::Hand | ZoneKind::Library | ZoneKind::Graveyard) => {
                Some(Part::After(format!("in {owner} {zone}")))
            }
            other => Some(part(ctx, other)),
        })
        .collect()
}

/// The phrase of every object a selector picks: with no owner named, "a graveyard" is each of them ("any", "all").
fn everywhere(objects: &Selector, phrase: String, every: &str) -> String {
    let owned = |pred: &Pred| matches!(pred, Pred::OwnedBy(_) | Pred::ControlledBy(_));
    if objects.0.iter().any(owned) {
        return phrase;
    }
    let (one, all) = match (objects.0.contains(&Pred::In(ZoneKind::Graveyard)), every) {
        (false, _) => return phrase,
        (true, "all") => ("in a graveyard", "in all graveyards"),
        (true, _) => ("in a graveyard", "in any graveyard"),
    };
    phrase.replacen(one, all, 1)
}

/// The noun the objects of a selector are called when it names none: a card outside the battlefield, else a permanent.
fn default_noun(objects: &Selector) -> &'static str {
    let elsewhere = objects
        .0
        .iter()
        .any(|pred| matches!(pred, Pred::In(zone) if *zone != ZoneKind::Battlefield));
    if elsewhere {
        "card"
    } else if names_objects(objects) {
        "one"
    } else {
        "permanent"
    }
}

/// A selector as a noun phrase, in the singular or the plural.
fn noun_phrase(ctx: &Ctx, selector: &Selector, plural: bool, default: &str) -> String {
    let (mut before, mut subtypes, mut types, mut kinds, mut after) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for part in placed(ctx, selector) {
        match part {
            Part::Before(text) => before.push(text),
            Part::Subtype(text) => subtypes.push(text),
            Part::Type(text) => types.push(text),
            Part::Kind(text) => kinds.push(text),
            Part::After(text) => after.push(text),
        }
    }
    let mut nouns = subtypes;
    nouns.extend(types);
    nouns.extend(kinds);
    let noun = if nouns.is_empty() {
        default.to_owned()
    } else {
        nouns.join(" ")
    };
    let noun = if plural { pluralize(&noun) } else { noun };
    before
        .into_iter()
        .chain([noun])
        .chain(after)
        .collect::<Vec<_>>()
        .join(" ")
}

/// "a" or "an" before a noun.
fn article(noun: &str) -> &'static str {
    if noun.starts_with(['a', 'e', 'i', 'o', 'u', 'A', 'E', 'I', 'O']) {
        "an"
    } else {
        "a"
    }
}

/// A name of a type or colour from its variant: `Creature` is "creature".
fn lower<T: std::fmt::Debug>(value: &T) -> String {
    generic::words(&format!("{value:?}"))
}

/// One predicate of a selector, placed in the phrase.
fn part(ctx: &Ctx, pred: &Pred) -> Part {
    match pred {
        Pred::This => Part::Kind(source_noun(ctx).to_owned()),
        Pred::Other => Part::Before("other".to_owned()),
        Pred::Is(of @ (Ref::Bound(_) | Ref::Remembered { .. })) => {
            Part::After(format!("among {}", who(ctx, of)))
        }
        Pred::Is(of @ Ref::Attached) => Part::After(format!("that is {}", who(ctx, of))),
        Pred::Is(reference) => Part::Kind(who(ctx, reference)),
        Pred::Type(card_type) => Part::Type(lower(card_type)),
        Pred::Supertype(supertype) => Part::Before(lower(supertype)),
        Pred::Subtype(subtype) => Part::Subtype(subtype.0.clone()),
        Pred::Color(color) => Part::Before(lower(color)),
        Pred::Colorless => Part::Before("colorless".to_owned()),
        Pred::OutsideCommanderIdentity => {
            Part::After("of a color outside your commander's color identity".to_owned())
        }
        Pred::Token => Part::Before("token".to_owned()),
        Pred::Commander => Part::Before("commander".to_owned()),
        Pred::Spell => Part::Kind("spell".to_owned()),
        Pred::Dungeon => Part::Kind("dungeon".to_owned()),
        Pred::Emblem => Part::Kind("emblem".to_owned()),
        Pred::R112Modal => Part::Before("modal".to_owned()),
        Pred::R119CanBeBeamedUp => Part::After("that can be beamed up".to_owned()),
        Pred::Ability(kind) => Part::Kind(format!("{} ability", lower(kind))),
        Pred::Tapped => Part::Before("tapped".to_owned()),
        Pred::Untapped => Part::Before("untapped".to_owned()),
        Pred::Attacking => Part::Before("attacking".to_owned()),
        Pred::Blocking => Part::Before("blocking".to_owned()),
        Pred::Unblocked => Part::Before("unblocked".to_owned()),
        Pred::Blocked => Part::Before("blocked".to_owned()),
        Pred::FaceDown => Part::Before("face-down".to_owned()),
        Pred::ControlledBy(Ref::You) => Part::After("you control".to_owned()),
        Pred::ControlledBy(Ref::YourTeam) => Part::After("your team controls".to_owned()),
        Pred::ControlledBy(Ref::Opponents) => Part::After("an opponent controls".to_owned()),
        Pred::ControlledBy(owner) => Part::After(format!("controlled by {}", who(ctx, owner))),
        Pred::OwnedBy(Ref::You) => Part::After("you own".to_owned()),
        Pred::OwnedBy(Ref::Opponents) => Part::After("an opponent owns".to_owned()),
        Pred::OwnedBy(owner) => Part::After(format!("owned by {}", who(ctx, owner))),
        Pred::In(zone) => Part::After(format!("in {}", zone_text(*zone))),
        Pred::CastFrom(zone) => Part::After(format!("cast from {}", zone_text(*zone))),
        Pred::HasKeyword(keyword) => Part::After(format!("with {}", parts::keyword(ctx, keyword))),
        Pred::HasCounter(counter) => {
            Part::After(format!("with a {} counter", counter_text(counter)))
        }
        Pred::HasAnyCounter => Part::After("with a counter".to_owned()),
        Pred::SingleTarget => Part::After("with a single target".to_owned()),
        Pred::TargetsOnlyOnePermanentOrPlayer => {
            Part::After("that targets only a single permanent or player".to_owned())
        }
        Pred::Targeting(what) => Part::After(format!("that targets {}", selector(ctx, what))),
        Pred::ChosenAs(name) => Part::After(format!("with \u{201c}{name}\u{201d}")),
        Pred::TopOfLibrary => Part::After("on top of that library".to_owned()),
        Pred::Named(name) => Part::After(format!("named {name}")),
        Pred::OriginallyPrintedIn(set) => Part::After(format!(
            "with a name originally printed in the {} expansion",
            set.title()
        )),
        Pred::Compare { stat, op, to } => {
            Part::After(format!("with {}", compared(ctx, *stat, *op, to)))
        }
        Pred::SharesName(of) => Part::After(format!("with the same name as {}", who(ctx, of))),
        Pred::AttackingPlayerOrPlaneswalker(Ref::You) => {
            Part::After("attacking you or a planeswalker you control".to_owned())
        }
        Pred::AttackingPlayerOrPlaneswalker(player) => {
            let player = who(ctx, player);
            Part::After(format!(
                "attacking {player} or a planeswalker {player} controls"
            ))
        }
        Pred::Not(inner) => negated(ctx, inner),
        Pred::HasAttached(what) if attached_word(what).is_some() => {
            Part::Before(attached_word(what).unwrap_or_default().to_owned())
        }
        Pred::AnyOf(options) => any_of(ctx, options),
        other => {
            Part::After(more::quality(ctx, other).unwrap_or_else(|| generic::node(ctx, other)))
        }
    }
}

/// "enchanted" and "equipped": the words for a permanent with an Aura or an Equipment of any kind attached.
fn attached_word(what: &Selector) -> Option<&'static str> {
    match what.0.as_slice() {
        [Pred::Subtype(subtype)] => match subtype.0.as_str() {
            "Aura" => Some("enchanted"),
            "Equipment" => Some("equipped"),
            _ => None,
        },
        _ => None,
    }
}

/// "blue or black" before the noun while each choice stands there, else every choice with its own: "artifact or
/// creature you control".
fn any_of(ctx: &Ctx, options: &[Pred]) -> Part {
    let before = options
        .iter()
        .map(|option| match part(ctx, option) {
            Part::Before(text) => Some(text),
            _ => None,
        })
        .collect::<Option<Vec<_>>>();
    match before {
        Some(words) if !words.is_empty() => Part::Before(words.join(" or ")),
        _ => Part::Kind(
            options
                .iter()
                .map(|option| selector(ctx, &Selector(vec![option.clone()])))
                .collect::<Vec<_>>()
                .join(" or "),
        ),
    }
}

/// "non" before a type or colour, "not" before anything else.
fn negated(ctx: &Ctx, inner: &Pred) -> Part {
    if *inner == Pred::This {
        return Part::Before("other".to_owned());
    }
    if let Pred::SharesName(of) = inner {
        return Part::After(format!("with a different name than {}", who(ctx, of)));
    }
    // "None of: not a land, not basic" is "basic land".
    if let Pred::AnyOf(options) = inner
        && let Some(all) = (options.iter())
            .map(|option| match option {
                Pred::Not(one) => Some(one.as_ref().clone()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
        && !all.is_empty()
    {
        return Part::Kind(selector(ctx, &Selector(all)));
    }
    if let Pred::AnyOf(options) = inner
        && let Part::Before(text) = any_of(ctx, options)
    {
        return Part::After(format!("that isn't {text}"));
    }
    match part(ctx, inner) {
        Part::Type(text) | Part::Before(text) => Part::Before(format!("non{text}")),
        Part::Subtype(text) => Part::Before(format!("non-{text}")),
        Part::Kind(text) | Part::After(text) => Part::After(match text.as_str() {
            "you control" => "you don't control".to_owned(),
            "you own" => "you don't own".to_owned(),
            _ => without(&text),
        }),
    }
}

/// "that isn't", "without": the opposite of the words after a noun.
fn without(text: &str) -> String {
    const OPPOSITES: [(&str, &str); 6] = [
        ("that is ", "that isn't "),
        ("that was ", "that wasn't "),
        ("that can ", "that can't "),
        ("that shares a ", "that shares no "),
        ("with a ", "without a "),
        ("with an ", "without an "),
    ];
    OPPOSITES
        .iter()
        .find_map(|(with, without)| Some(format!("{without}{}", text.strip_prefix(with)?)))
        .unwrap_or_else(|| format!("not {text}"))
}

/// A sum as words: "a + b", a negative part as "- 1".
fn sum(ctx: &Ctx, parts: &[Amount]) -> String {
    let mut shown = parts.iter().map(|part| match part {
        Amount::Fixed(number) if *number < 0 => (" - ", number.unsigned_abs().to_string()),
        other => (" + ", amount(ctx, other)),
    });
    let first = parts.first().map_or_default(|part| amount(ctx, part));
    shown.next();
    shown.fold(first, |text, (sign, part)| format!("{text}{sign}{part}"))
}

/// A zone as words.
pub(super) fn zone_text(zone: ZoneKind) -> &'static str {
    match zone {
        ZoneKind::Battlefield => "the battlefield",
        ZoneKind::Hand => "a hand",
        ZoneKind::Library => "a library",
        ZoneKind::Graveyard => "a graveyard",
        ZoneKind::Stack => "the stack",
        ZoneKind::Exile => "exile",
        ZoneKind::Command => "the command zone",
        ZoneKind::Outside => "outside the game",
    }
}

/// A kind of counter as words.
pub(crate) fn counter_text(counter: &CounterKind) -> String {
    match counter {
        CounterKind::PlusOnePlusOne => "+1/+1".to_owned(),
        CounterKind::MinusOneMinusOne => "-1/-1".to_owned(),
        CounterKind::Loyalty => "loyalty".to_owned(),
        CounterKind::Poison => "poison".to_owned(),
        CounterKind::Charge => "charge".to_owned(),
        CounterKind::Other(name) => name.clone(),
    }
}

/// A characteristic as words.
fn stat_text(stat: StatKind) -> &'static str {
    match stat {
        StatKind::Power => "power",
        StatKind::Toughness => "toughness",
        StatKind::ManaValue => "mana value",
        StatKind::Loyalty => "loyalty",
        StatKind::Colors => "number of colors",
        StatKind::BasicLandTypes => "number of basic land types",
        StatKind::Name => "name",
        StatKind::CreatureType => "creature type",
        StatKind::BasePower => "base power",
        StatKind::BaseToughness => "base toughness",
        StatKind::ManaSpent => "mana spent",
        StatKind::ColorsSpent => "number of colors of mana spent",
        StatKind::TreasureManaSpent => "mana from Treasures spent",
        StatKind::ArtifactManaSpent => "mana from artifact sources spent",
        StatKind::ColoredManaSymbols => "number of colored mana symbols in its mana cost",
        StatKind::R107GenericMana => "amount of generic mana in its mana cost",
        StatKind::Kicks => "number of times kicked",
        StatKind::CounterKinds => "kinds of counters",
        StatKind::R374Types => "number of types",
        StatKind::R374CreatureTypes => "number of creature types",
        StatKind::R374Bushido => "bushido",
        StatKind::R374Toxic => "total toxic value",
        StatKind::R374ManaCost => "mana cost",
        StatKind::R374ColorSet => "color combination",
        StatKind::R4700ChosenColors => "number of the chosen colors it is",
        StatKind::Subtypes => "subtypes",
        StatKind::R6018PermanentTypes => "permanent types",
        StatKind::R6104LifePaid => "life paid to activate it",
        StatKind::R6500StationValue => "power it stations with",
        StatKind::R112ModesChosen => "number of times a mode was chosen",
    }
}

/// "mana value 4 or less": a characteristic within a bound.
pub(super) fn compared(ctx: &Ctx, stat: StatKind, op: Cmp, to: &Amount) -> String {
    format!("{} {}", stat_text(stat), limit(op, &amount(ctx, to)))
}

/// "2 or less", "at most the number of Islands you control": a bound on a value, as a selector says it.
fn limit(op: Cmp, right: &str) -> String {
    let counted = right.contains(' ');
    match op {
        Cmp::Eq if counted => format!("equal to {right}"),
        Cmp::Le if counted => format!("at most {right}"),
        Cmp::Ge if counted => format!("at least {right}"),
        Cmp::Eq => right.to_owned(),
        Cmp::Ne => format!("other than {right}"),
        Cmp::Lt => format!("less than {right}"),
        Cmp::Le => format!("{right} or less"),
        Cmp::Gt => format!("more than {right}"),
        Cmp::Ge => format!("{right} or more"),
    }
}

/// "is at least 3": a comparison with its right side.
pub(super) fn comparison(op: Cmp, right: &str) -> String {
    let word = match op {
        Cmp::Eq => "is",
        Cmp::Ne => "is not",
        Cmp::Lt => "is less than",
        Cmp::Le => "is at most",
        Cmp::Gt => "is more than",
        Cmp::Ge => "is at least",
    };
    format!("{word} {right}")
}

/// An amount as words: a number, X, or what it counts.
pub(super) fn amount(ctx: &Ctx, value: &Amount) -> String {
    written::settle(amount_typed(ctx, value), || written::amount(ctx, value))
}

/// [`amount`] in the words of the sheet alone.
fn amount_typed(ctx: &Ctx, value: &Amount) -> String {
    match value {
        Amount::Fixed(number) => number.to_string(),
        Amount::X => "X".to_owned(),
        Amount::Count(objects) => format!(
            "the number of {}",
            everywhere(objects, selectors(ctx, objects), "all")
        ),
        Amount::CountOf { of, filter } => {
            format!("the number of {}", members(ctx, of, filter, true))
        }
        Amount::Stat { of, stat } => format!("{} of {}", stat_text(*stat), who(ctx, of)),
        Amount::Life(player) => format!("{} life total", whose(ctx, player)),
        Amount::Counters { on, counter } => {
            format!(
                "the number of {} counters on {}",
                counter_text(counter),
                who(ctx, on)
            )
        }
        Amount::AnyCounters(on) => format!("the number of counters on {}", who(ctx, on)),
        Amount::Sum(parts) => sum(ctx, parts),
        Amount::Times { by, of } => format!("{by} times {}", amount(ctx, of)),
        Amount::TwoToThe(of) => format!("2 to the power of {}", amount(ctx, of)),
        Amount::Half { of, up } => {
            format!(
                "half of {}, rounded {}",
                amount(ctx, of),
                if *up { "up" } else { "down" }
            )
        }
        Amount::Divided => "the share dealt to this target".to_owned(),
        Amount::EvenShare(total) => format!("an even share of {}", amount(ctx, total)),
        Amount::TargetCount(_) => "the number of targets".to_owned(),
        Amount::Greatest { of, stat } => {
            format!(
                "the greatest {} among {}",
                stat_text(*stat),
                selectors(ctx, of)
            )
        }
        Amount::GreatestCast {
            who: who_text_of,
            of,
            stat,
        } => format!(
            "the greatest {} among {} {} cast this turn",
            stat_text(*stat),
            selectors(ctx, of),
            who(ctx, who_text_of)
        ),
        Amount::Total { of, stat } => {
            format!("the total {} of {}", stat_text(*stat), selectors(ctx, of))
        }
        Amount::Triggering => "the amount from the triggering event".to_owned(),
        Amount::Distinct { of, stat } => format!(
            "the number of different {} among {}",
            match stat {
                StatKind::BasicLandTypes => "basic land types".to_owned(),
                StatKind::Colors => "colors".to_owned(),
                other => format!("{}s", stat_text(*other)),
            },
            selectors(ctx, of)
        ),
        Amount::Players(players) => format!("the number of players in {}", who(ctx, players)),
        Amount::Random { min, max } => format!("a number from {min} to {max} chosen at random"),
        Amount::CommanderColors(player) => format!(
            "the number of colors in {} commanders' color identity",
            whose(ctx, player)
        ),
        other => more::amount(ctx, other).unwrap_or_else(|| generic::node(ctx, other)),
    }
}

/// "a card" or "3 cards": a count of a noun.
pub(super) fn counted(ctx: &Ctx, count: &Amount, noun: &str) -> String {
    match count {
        Amount::Fixed(1) => format!("a {noun}"),
        Amount::Fixed(number) => format!("{number} {}", pluralize(noun)),
        Amount::X => format!("X {}", pluralize(noun)),
        other => format!("{} equal to {}", pluralize(noun), amount(ctx, other)),
    }
}

/// A condition as words.
pub(super) fn condition(ctx: &Ctx, cond: &Condition) -> String {
    written::settle(condition_typed(ctx, cond), || written::condition(ctx, cond))
}

/// [`condition`] in the words of the sheet alone.
fn condition_typed(ctx: &Ctx, cond: &Condition) -> String {
    match cond {
        Condition::Not(inner) => format!("it is not so that {}", condition(ctx, inner)),
        Condition::All(parts) => parts
            .iter()
            .map(|part| condition(ctx, part))
            .collect::<Vec<_>>()
            .join(" and "),
        Condition::Any(parts) => parts
            .iter()
            .map(|part| condition(ctx, part))
            .collect::<Vec<_>>()
            .join(" or "),
        Condition::Compare {
            left: Amount::Count(objects),
            op: Cmp::Eq,
            right: Amount::Fixed(1),
        } if objects.0 == [Pred::This] => format!("{} is on the battlefield", source_noun(ctx)),
        Condition::CountOf {
            subject,
            selector: objects,
            op,
            right,
        } => count_of(ctx, subject, objects, *op, right),
        Condition::Compare { left, op, right } => {
            format!(
                "{} {}",
                amount(ctx, left),
                comparison(*op, &amount(ctx, right))
            )
        }
        Condition::Matches {
            subject,
            selector: objects,
        } => {
            // With no kind named it is "one that ...": a spell is no permanent.
            let bare = placed(ctx, objects)
                .iter()
                .all(|part| matches!(part, Part::After(_)));
            if bare {
                let one = noun_phrase(ctx, objects, false, "one");
                return format!("{} is {one}", who(ctx, subject));
            }
            let noun = selector(ctx, objects);
            format!("{} is {} {noun}", who(ctx, subject), article(&noun))
        }
        Condition::Kicked => "this spell was kicked".to_owned(),
        Condition::EnteredAs(word) => format!("{word} was chosen as it entered"),
        Condition::AdditionalCostPaid => "the additional cost was paid".to_owned(),
        Condition::AsCast(inner) => format!("{} as this spell was cast", condition(ctx, inner)),
        Condition::R401OnCast(inner) => {
            format!("{} once the spell is announced", condition(ctx, inner))
        }
        Condition::R401Targets(what) => format!("the spell targets {}", selector(ctx, what)),
        Condition::AtTrigger(inner) => {
            format!("{} (checked as it triggers only)", condition(ctx, inner))
        }
        Condition::YourTurn => "it is your turn".to_owned(),
        Condition::PaidToIgnore => "you paid to ignore this effect this turn".to_owned(),
        Condition::PaidToIgnoreBy(players) => {
            format!("{} paid to ignore this effect this turn", who(ctx, players))
        }
        Condition::ExtraTurn => "it is an extra turn".to_owned(),
        Condition::Among(players) => format!("you are among {}", who(ctx, players)),
        Condition::IsDay => "it is day".to_owned(),
        Condition::IsNight => "it is night".to_owned(),
        Condition::InCombat => "it is combat".to_owned(),
        Condition::Monarch(Ref::You) => "you are the monarch".to_owned(),
        Condition::Monarch(player) => format!("{} is the monarch", who(ctx, player)),
        Condition::RingTempted {
            who: players,
            times,
        } => format!(
            "the Ring has tempted {} {times} or more times this game",
            who(ctx, players)
        ),
        Condition::CompletedNamedDungeon {
            who: players,
            dungeon,
        } => {
            format!("{} completed {dungeon}", who(ctx, players))
        }
        Condition::FastestPlayer(players) => format!(
            "the speed of {} is greater than each other player's speed",
            who(ctx, players)
        ),
        other => more::condition(ctx, other).unwrap_or_else(|| generic::node(ctx, other)),
    }
}

/// Whether a selector only lists objects by the names an earlier step gave them.
fn names_objects(objects: &Selector) -> bool {
    let named = |pred: &Pred| matches!(pred, Pred::Is(_));
    objects.0.iter().any(|pred| match pred {
        Pred::AnyOf(options) => options.iter().all(named),
        other => named(other),
    })
}

/// "“sacrificed” that are Forests": the named objects that pass a filter, with their verb.
fn members(ctx: &Ctx, of: &Ref, filter: &Selector, plural: bool) -> String {
    let group = match of {
        // Named objects ("“revealed”") take no plural of their own.
        Ref::Each(objects) if !names_objects(objects) => {
            format!(
                "the {}",
                everywhere(objects, selectors(ctx, objects), "all")
            )
        }
        _ => {
            let named = who(ctx, of);
            named.strip_prefix("each ").unwrap_or(&named).to_owned()
        }
    };
    if filter.0.is_empty() {
        return group;
    }
    let kind = match of {
        Ref::Each(objects) if !names_objects(objects) => default_noun(objects),
        _ => "card",
    };
    if plural {
        format!("{group} that are {}", noun_phrase(ctx, filter, true, kind))
    } else {
        let one = noun_phrase(ctx, filter, false, kind);
        format!("{group} is {} {one}", article(&one))
    }
}

/// "at least one of “revealed” is a card named ...", "none of “sacrificed” is a Forest": how many of the named objects
/// pass a filter.
fn count_of(ctx: &Ctx, of: &Ref, filter: &Selector, op: Cmp, right: &Amount) -> String {
    let head = match (op, right) {
        (Cmp::Eq | Cmp::Le, Amount::Fixed(0)) | (Cmp::Lt, Amount::Fixed(1)) => "none of",
        (Cmp::Eq, Amount::Fixed(1)) => "exactly one of",
        (Cmp::Ge, Amount::Fixed(1)) | (Cmp::Gt | Cmp::Ne, Amount::Fixed(0)) => "at least one of",
        _ => {
            return format!(
                "the number of {} {}",
                members(ctx, of, filter, true),
                comparison(op, &amount(ctx, right))
            );
        }
    };
    if filter.0.is_empty() {
        return format!(
            "the number of {} {}",
            members(ctx, of, filter, true),
            comparison(op, &amount(ctx, right))
        );
    }
    format!("{head} {}", members(ctx, of, filter, false))
}

/// How long an effect lasts.
pub(super) fn duration(value: &Duration) -> String {
    match value {
        Duration::UntilEndOfTurn => "until end of turn".to_owned(),
        Duration::UntilEndOfCombat => "until end of combat".to_owned(),
        Duration::R109ThatCombat(_) => "during that added combat phase".to_owned(),
        Duration::UntilYourNextTurn => "until your next turn".to_owned(),
        Duration::UntilYourNextEndStep => "until your next end step".to_owned(),
        Duration::R513UntilNextEndStep => "until the next end step".to_owned(),
        Duration::UntilYourNextUpkeep => "until your next upkeep".to_owned(),
        Duration::UntilEndOfYourNextUpkeep => "until the end of your next upkeep".to_owned(),
        Duration::UntilEndOfYourNextTurn => "until the end of your next turn".to_owned(),
        Duration::DuringItsControllersNextTurn => "during its controller's next turn".to_owned(),
        Duration::UntilItsControllersNextCombatEnds => {
            "during its controller's next combat phase".to_owned()
        }
        Duration::UntilEndOfCombatOnYourNextTurn => {
            "until end of combat on your next turn".to_owned()
        }
        Duration::WhileSourceOnBattlefield => "while this stays on the battlefield".to_owned(),
        Duration::Ce7UntilSourceLeaves => "until this leaves the battlefield".to_owned(),
        Duration::WhileYouControlSource => "while you control this".to_owned(),
        Duration::WhileSourceTapped => "while this stays tapped".to_owned(),
        Duration::WhileSourceAttached => "while this stays attached to it".to_owned(),
        Duration::WhileYouControlSourceTapped => {
            "while you control this and it stays tapped".to_owned()
        }
        Duration::UntilOpponentBecomesMonarch => "until an opponent becomes the monarch".to_owned(),
        Duration::NextUntapStep => "until the next untap step".to_owned(),
        Duration::Clread17UntilExilesAnother => "until another card is exiled with this".to_owned(),
        Duration::UntilTurnSkipped => "until the turn is skipped".to_owned(),
        Duration::UntilSkipped => "until it is skipped".to_owned(),
        Duration::UntilSkippedThisTurn => "until it is skipped this turn".to_owned(),
        Duration::TheirNextTurn => "during their next turn".to_owned(),
        Duration::UntilTheirNextTurn => "until that player's next turn".to_owned(),
        Duration::R113UntilTheirNextEndStep => "until that player's next end step".to_owned(),
        Duration::UntilCastFromExile => "until this card is cast from exile".to_owned(),
        Duration::UntilCreatureSpellCast => "until a player casts a creature spell".to_owned(),
        Duration::UntilEndOfTurnOrRolled(n) => {
            format!("until end of turn, or until any player rolls a {n}, whichever comes first")
        }
        Duration::R6700UntilEndOfTheirNextTurn(_) => {
            "until the end of that player's next turn".to_owned()
        }
        Duration::Clread23UntilEndOfNextTurn => "until the end of the next turn".to_owned(),
        Duration::R122WhilePlayerHasCounter(_, counter) => {
            format!(
                "for as long as that player has a {} counter",
                counter.name()
            )
        }
        Duration::R113While(_) => "for as long as its condition holds".to_owned(),
        Duration::R611WhileOnTop(_) => {
            "until end of turn, for as long as that card stays on top of its library".to_owned()
        }
        Duration::R6112bWhileAttached(_) => {
            "for as long as that attachment stays attached to it".to_owned()
        }
        Duration::WhileHasCounter(counter) => {
            format!("while it has a {} counter", counter_text(counter))
        }
        Duration::WhileEnchanted => "while it is enchanted".to_owned(),
        Duration::WhileTapped => "while it stays tapped".to_owned(),
        Duration::WhileMonarch(_) => "while that player is the monarch".to_owned(),
        Duration::UntilItsControllersNextUntapStep => {
            "until its controller's next untap step".to_owned()
        }
        Duration::UntilPaid(cost) => format!("until you pay {cost}"),
        Duration::Forever => "permanently".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    //! Goal: references, selectors, amounts and conditions read as the English a player expects, whichever of their parts a card uses.
    use rstest::rstest;

    use super::*;

    fn selector_of(json: &str) -> String {
        selector(&Ctx::none(), &serde_json::from_str(json).unwrap())
    }

    #[rstest]
    #[case::empty("[]", "permanent")]
    #[case::creature(r#"[{"Type":"Creature"}]"#, "creature")]
    #[case::yours(
        r#"[{"Type":"Creature"},{"ControlledBy":"You"}]"#,
        "creature you control"
    )]
    #[case::other_tapped(r#"["Other","Tapped",{"Type":"Land"}]"#, "other tapped land")]
    #[case::subtype_first(r#"[{"Type":"Creature"},{"Subtype":"Goblin"}]"#, "Goblin creature")]
    #[case::noncreature(
        r#"[{"Not":{"Type":"Creature"}},{"Type":"Artifact"}]"#,
        "noncreature artifact"
    )]
    #[case::spell(r#"[{"Type":"Enchantment"},"Spell"]"#, "enchantment spell")]
    #[case::keyword(
        r#"[{"Type":"Creature"},{"HasKeyword":"Flying"}]"#,
        "creature with flying"
    )]
    #[case::any_of(
        r#"[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"}]}]"#,
        "artifact or creature"
    )]
    #[case::power(
        r#"[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Le","to":2}}]"#,
        "creature with power 2 or less"
    )]
    #[case::colors(
        r#"[{"AnyOf":[{"Color":"Blue"},{"Color":"Black"}]},"Spell"]"#,
        "blue or black spell"
    )]
    #[case::neither(
        r#"[{"Not":{"AnyOf":[{"Color":"Blue"},{"Color":"Black"}]}},{"Type":"Creature"}]"#,
        "creature that isn't blue or black"
    )]
    #[case::all_of(
        r#"[{"Not":{"AnyOf":[{"Not":{"Type":"Land"}},{"Not":{"Supertype":"Basic"}}]}}]"#,
        "basic land"
    )]
    #[case::equipped(
        r#"[{"Type":"Creature"},{"HasAttached":[{"Subtype":"Equipment"}]}]"#,
        "equipped creature"
    )]
    #[case::attached(
        r#"[{"Type":"Creature"},{"HasAttached":[{"Subtype":"Aura"},{"ControlledBy":"You"}]}]"#,
        "creature with an Aura you control attached"
    )]
    fn selectors_read_as_noun_phrases(#[case] json: &str, #[case] shown: &str) {
        assert_eq!(selector_of(json), shown);
    }

    #[rstest]
    #[case::any(r#"{"what":"AnyTarget"}"#, "any target")]
    #[case::player(r#"{"what":"Player"}"#, "target player")]
    #[case::creature(r#"{"what":{"Object":[{"Type":"Creature"}]}}"#, "target creature")]
    #[case::up_to(
        r#"{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":2}}"#,
        "up to 2 target creatures"
    )]
    #[case::any_number(
        r#"{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":null}}"#,
        "any number of target creatures"
    )]
    #[case::either(
        r#"{"what":{"Either":[{"Object":[{"Type":"Creature"}]},"Player"]}}"#,
        "target creature or player"
    )]
    fn target_specifications_read_with_their_bounds(#[case] json: &str, #[case] shown: &str) {
        let spec: TargetSpec = serde_json::from_str(json).unwrap();
        assert_eq!(spec_text(&Ctx::none(), &spec), shown);
    }

    #[test]
    fn a_target_that_names_itself_does_not_loop() {
        let spec: TargetSpec = serde_json::from_str(
            r#"{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}]}}"#,
        )
        .unwrap();
        let specs = [spec];
        let shown = who(&Ctx::new(&specs), &Ref::Target(0));
        assert!(
            shown.starts_with("target creature controlled by"),
            "{shown}"
        );
    }

    #[rstest]
    #[case::fixed("3", "3")]
    #[case::x(r#""X""#, "X")]
    #[case::count(r#"{"Count":[{"Type":"Creature"}]}"#, "the number of creatures")]
    #[case::count_yours(
        r#"{"Count":[{"Type":"Artifact"},{"ControlledBy":"You"}]}"#,
        "the number of artifacts you control"
    )]
    #[case::count_cards(
        r#"{"Count":[{"In":"Graveyard"},{"OwnedBy":"You"}]}"#,
        "the number of cards in your graveyard"
    )]
    #[case::life(r#"{"Life":"You"}"#, "your life total")]
    #[case::sum(r#"{"Sum":[{"TargetCount":0},-1]}"#, "the number of targets - 1")]
    #[case::fallback(r#"{"Devotion":["Black"]}"#, "your devotion to black")]
    fn amounts_read_as_numbers_or_what_they_count(#[case] json: &str, #[case] shown: &str) {
        let amount_value: Amount = serde_json::from_str(json).unwrap();
        assert_eq!(amount(&Ctx::none(), &amount_value), shown);
    }

    #[test]
    fn a_count_reads_with_its_noun() {
        assert_eq!(counted(&Ctx::none(), &Amount::Fixed(1), "card"), "a card");
        assert_eq!(counted(&Ctx::none(), &Amount::Fixed(3), "card"), "3 cards");
        assert_eq!(counted(&Ctx::none(), &Amount::X, "card"), "X cards");
    }

    #[rstest]
    #[case::e15f_a_word_chosen_as_it_entered(
        r#"{"EnteredAs":"Khans"}"#,
        "Khans was chosen as it entered"
    )]
    #[case::kicked(r#""Kicked""#, "this spell was kicked")]
    fn e15f_conditions_read_as_clauses(#[case] json: &str, #[case] shown: &str) {
        let cond: Condition = serde_json::from_str(json).unwrap();
        assert_eq!(condition(&Ctx::none(), &cond), shown);
    }
}
