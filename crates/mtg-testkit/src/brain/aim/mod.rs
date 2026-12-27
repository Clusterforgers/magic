//! What a targeted card does to its target, read from its rules: it helps the side that has the target, it harms it, or
//! that depends on the game ([`Aim`]).
//!
//! The judgement tallies what each effect, static change, rule and trigger does to the target and its player
//! (`reader`, `effects`, `statics`) against what it costs them; one side outweighs the other twice over or the search
//! decides. The brains keep a card that helps to their own side and one that harms to the other ([`Aim::wants_own`]),
//! and hold a card whose only legal targets are on the wrong side ([`misaimed`]).

mod effects;
mod place;
mod reader;
mod statics;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::effect::{Destination, Effect, Place};
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::{Bounds, Pred, Ref, Selector, TargetSpec, Targetable};
use mtg_cards::value::Amount;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_engine::choose::{Target, TargetOptions, legal_targets, spec_words};
use mtg_engine::decision::PriorityAction;
use mtg_engine::zones::Zone;

use self::effects::lies_in;
pub(super) use self::effects::token_worth;
pub use self::place::{Narrowed, narrowed, placed};
pub(super) use self::reader::size;
use self::reader::{Mark, Reader};
use super::knobs::{Rule, follows};
use super::seen::Seen;

/// What a targeted card does to the side its target is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    /// It helps them: it belongs on the seat's own side.
    Good,
    /// It harms them: it belongs on an opponent's side.
    Bad,
    /// It depends on the game, or the card itself says whose the target is.
    Either,
}

impl Aim {
    /// Whether the seat's own side is the right one, `None` when either may be.
    pub const fn wants_own(self) -> Option<bool> {
        match self {
            Aim::Good => Some(true),
            Aim::Bad => Some(false),
            Aim::Either => None,
        }
    }
}

/// What a tally must reach before it says anything.
const LEAST: f64 = 0.5;
/// How many times one side of a tally must outweigh the other.
const OUTWEIGHS: f64 = 1.8;

/// The aim a tally of `good` and `bad` says.
fn verdict(good: f64, bad: f64) -> Aim {
    if good >= LEAST && good >= OUTWEIGHS * bad {
        Aim::Good
    } else if bad >= LEAST && bad >= OUTWEIGHS * good {
        Aim::Bad
    } else {
        Aim::Either
    }
}

/// What `card` does to what it is attached to: an Aura, a bestowed creature, a Role.
pub fn of_attached(card: &CardDefinition) -> Aim {
    let mut creature = true;
    let mut player = false;
    for rule in &card.rules {
        match rule.as_ref() {
            Ability::Keyword(Keyword::Enchant(selector)) => {
                if sided(selector) || elsewhere(selector) {
                    return Aim::Either;
                }
                creature = may_be_creature(selector);
            }
            Ability::Keyword(Keyword::EnchantPlayer { opponent: true }) => return Aim::Either,
            Ability::Keyword(Keyword::EnchantPlayer { .. }) => player = true,
            _ => {}
        }
    }
    let mut reader = Reader::new(Mark::Attached, creature);
    reader.player = player;
    for rule in &card.rules {
        reader.ability(rule);
    }
    match verdict(reader.good, reader.bad) {
        // A Curse says what it is where its triggers don't.
        Aim::Either if player && card.subtypes.iter().any(|kind| kind.0 == "Curse") => Aim::Bad,
        aim => aim,
    }
}

/// Whether `effects` give the lying card they take as target `index` back to its owner: to the hand or on top of the
/// library.
fn given_back(effects: &[Effect], index: u8) -> bool {
    effects.iter().any(|effect| {
        matches!(
            effect,
            Effect::Move {
                what: Ref::Target(at),
                to: Destination::Hand | Destination::Library { place: Place::Top, .. },
                ..
            } if *at == index
        )
    })
}

/// The target specifications and effects of `ability`, or of its mode `mode` when it is modal.
fn asked(ability: &Ability, mode: Option<u8>) -> Option<(&[TargetSpec], &[Effect])> {
    let Some(mode) = mode else {
        return Some((ability.targets(), ability.effects()));
    };
    let found = ability.effects().iter().find_map(|effect| match effect {
        Effect::Modal { modes, .. } => modes.get(usize::from(mode)),
        _ => None,
    })?;
    Some((found.targets.as_slice(), found.effects.as_slice()))
}

/// The least and the most damage one of `effects` deals to the target `index`, by the announced `x` and whichever way a
/// condition goes (a kicker); `None` for an effect that is no such damage or whose amount cannot be told.
fn dealt(effect: &Effect, index: u8, x: Option<u32>) -> Option<(u32, u32)> {
    match effect {
        Effect::DealDamage {
            source: None,
            to: Ref::Target(at),
            amount,
            ..
        } if *at == index => {
            let amount = match amount {
                Amount::Fixed(amount) => u32::try_from(*amount).ok()?,
                Amount::X => x?,
                _ => return None,
            };
            Some((amount, amount))
        }
        Effect::If {
            then, otherwise, ..
        } => {
            let ([then], [otherwise]) = (then.as_slice(), otherwise.as_slice()) else {
                return None;
            };
            let (a, b) = (dealt(then, index, x)?, dealt(otherwise, index, x)?);
            Some((a.0.min(b.0), a.1.max(b.1)))
        }
        _ => None,
    }
}

/// The least and the most damage `ability` deals to the target of its specification `spec` when that is all the harm it
/// does it.
fn damage(ability: &Ability, mode: Option<u8>, spec: usize, x: Option<u32>) -> Option<(u32, u32)> {
    let (targets, effects) = asked(ability, mode)?;
    let target = targets.get(spec)?;
    let index = u8::try_from(spec).ok()?;
    let mut found = None;
    let mut rest = Reader::new(Mark::Target(index), targets_creature(&target.what));
    for effect in effects {
        match dealt(effect, index, x) {
            Some(amount) if found.is_none() => found = Some(amount),
            _ => rest.effects(std::slice::from_ref(effect)),
        }
    }
    found.filter(|_| rest.bad < LEAST)
}

/// The least and the most damage the spell or ability choosing `options` deals to its target, `None` when it does it other harm, when the
/// amount cannot be told, or when any damage kills (deathtouch).
pub fn burn(seen: &Seen<'_>, options: &TargetOptions) -> Option<(u32, u32)> {
    let object = seen.state().object(options.source)?;
    if options.divide.is_some()
        || seen
            .body(options.source)
            .is_some_and(|body| body.keys.deathtouch)
    {
        return None;
    }
    let x = object.choices().x;
    let (mode, spec) = match options.mode {
        Some((mode, spec)) => (Some(mode), usize::from(spec)),
        None => (None, options.spec),
    };
    if let Some(ability) = object.ability() {
        return damage(ability.rules(), mode, spec, x);
    }
    let lies = seen.zone(options.source) == Some(Zone::Battlefield);
    let card = object.card();
    let mut found = None;
    // Which face or ability is announced is not shown: those that ask in these words must agree.
    for rule in std::iter::once(card)
        .chain(&card.faces)
        .flat_map(|card| &card.rules)
    {
        let kind = match rule.as_ref() {
            Ability::Spell { .. } => !lies,
            Ability::Activated { .. } | Ability::Loyalty { .. } => lies,
            _ => false,
        };
        let words = || {
            rule.targets()
                .get(spec)
                .is_some_and(|target| spec_words(target) == options.wording)
        };
        if !kind || !(mode.is_some() || words()) {
            continue;
        }
        let amount = damage(rule, mode, spec, x)?;
        if found.is_some_and(|held| held != amount) {
            return None;
        }
        found = Some(amount);
    }
    found
}

/// What `ability` does to the target of its specification `spec`, one of the mode `mode` when it is modal.
pub fn of_ability(card: &CardDefinition, ability: &Ability, mode: Option<u8>, spec: usize) -> Aim {
    let Some((targets, effects)) = asked(ability, mode) else {
        return Aim::Either;
    };
    let Some(target) = targets.get(spec) else {
        return Aim::Either;
    };
    let index = u8::try_from(spec).unwrap_or(u8::MAX);
    if forced(&target.what) {
        let unsided = matches!(&target.what, Targetable::Object(selector) if !sided(selector));
        return if follows(Rule::Reads) && unsided && given_back(effects, index) {
            Aim::Good
        } else {
            Aim::Either
        };
    }
    // An Aura or Equipment that moves itself does to its new host what it does to any.
    if effects.iter().any(|effect| {
        matches!(effect, Effect::Attach { what: Ref::This, to: Ref::Target(at), .. } if *at == index)
    }) {
        return of_attached(card);
    }
    let mut reader = Reader::new(Mark::Target(index), targets_creature(&target.what));
    if let Ability::Triggered { when, .. } = ability {
        reader.triggered(when, false, effects);
    } else {
        reader.effects(effects);
    }
    verdict(reader.good, reader.bad)
}

/// What one use of `ability` brings the player who uses it, in the worth the aims are read in: what it gives them
/// whatever it aims at, and the most it does for or to a target.
pub fn use_worth(ability: &Ability) -> f64 {
    let read = |mark: Mark, creature: bool| {
        let mut reader = Reader::new(mark, creature);
        reader.effects(ability.effects());
        (reader.yours, reader.good.max(reader.bad))
    };
    let specs = ability.targets().iter().zip(0_u8..);
    let (own, _) = read(Mark::Target(0), false);
    let aimed =
        specs.map(|(spec, index)| read(Mark::Target(index), targets_creature(&spec.what)).1);
    own + aimed.sum::<f64>()
}

/// Whether the selector selects creatures, among others perhaps.
fn may_be_creature(selector: &Selector) -> bool {
    let mut narrowed = false;
    for pred in &selector.0 {
        match pred {
            Pred::Type(CardType::Creature) => return true,
            Pred::AnyOf(parts) => {
                return parts
                    .iter()
                    .any(|part| may_be_creature(&Selector(vec![part.clone()])));
            }
            Pred::R117AllOf(parts) => return may_be_creature(&Selector(parts.clone())),
            Pred::Type(_) | Pred::Subtype(_) => narrowed = true,
            _ => {}
        }
    }
    !narrowed
}

/// Whether the selector itself says on whose side its objects are.
fn sided(selector: &Selector) -> bool {
    selector.0.iter().any(|pred| match pred {
        Pred::ControlledBy(_) | Pred::OwnedBy(_) => true,
        Pred::Not(inner) => matches!(**inner, Pred::ControlledBy(_) | Pred::OwnedBy(_)),
        _ => false,
    })
}

/// Whether the selector selects cards that lie outside the battlefield and the stack.
fn elsewhere(selector: &Selector) -> bool {
    selector
        .0
        .iter()
        .any(|pred| matches!(pred, Pred::In(zone) if lies_in(*zone)))
}

/// Whether the specification leaves no side to choose: it names one, someone else chooses, or it takes cards that lie in
/// a graveyard or in exile.
fn forced(what: &Targetable) -> bool {
    match what {
        Targetable::AnyTarget | Targetable::Player => false,
        Targetable::Object(selector) => sided(selector) || elsewhere(selector),
        Targetable::Either(kinds) => kinds.iter().any(forced),
        Targetable::Together { what, .. } | Targetable::Another { what, .. } => forced(what),
        _ => true,
    }
}

/// Whether the specification asks for creatures.
fn targets_creature(what: &Targetable) -> bool {
    match what {
        Targetable::Object(selector) => may_be_creature(selector),
        Targetable::Together { what, .. } | Targetable::Another { what, .. } => {
            targets_creature(what)
        }
        _ => false,
    }
}

/// What the spell or ability choosing `options` does to its target.
pub fn of_options(seen: &Seen<'_>, options: &TargetOptions) -> Aim {
    let Some(object) = seen.state().object(options.source) else {
        return Aim::Either;
    };
    let card = object.card();
    let (mode, spec) = match options.mode {
        Some((mode, spec)) => (Some(mode), usize::from(spec)),
        None => (None, options.spec),
    };
    if let Some(ability) = object.ability() {
        return lent(seen, options, ability.rules())
            .unwrap_or_else(|| of_ability(card, ability.rules(), mode, spec));
    }
    // A spell being announced lies where it is cast from until it is on the stack.
    if seen.zone(options.source) != Some(Zone::Battlefield) {
        if object.bestowed() || (attaches(card) && !has_spell(card)) {
            return of_attached(card);
        }
        let spell = card.rules.iter().find(|rule| {
            matches!(rule.as_ref(), Ability::Spell { targets, effects } if asks(targets, effects))
        });
        if let Some(rule) = spell {
            return lent(seen, options, rule).unwrap_or_else(|| of_ability(card, rule, mode, spec));
        }
        if card
            .rules
            .iter()
            .any(|rule| matches!(rule.as_ref(), Ability::Keyword(Keyword::Bestow(_))))
        {
            return of_attached(card);
        }
    }
    // Which face is cast or which ability is announced is not shown, so those that ask in these words must agree.
    let mut found: Option<Aim> = None;
    for card in std::iter::once(card).chain(&card.faces) {
        for rule in &card.rules {
            if !matches!(
                rule.as_ref(),
                Ability::Spell { .. } | Ability::Activated { .. } | Ability::Loyalty { .. }
            ) {
                continue;
            }
            let fits = mode.is_some()
                || rule
                    .targets()
                    .get(spec)
                    .is_some_and(|target| spec_words(target) == options.wording);
            if !fits {
                continue;
            }
            let aim = of_ability(card, rule, mode, spec);
            if found.is_some_and(|held| held != aim) {
                return Aim::Either;
            }
            found = Some(aim);
        }
    }
    found.unwrap_or(Aim::Either)
}

/// What the Aura or Equipment that `ability` attaches to the target asked for does to it, when an earlier target names it
/// ("attach target Aura you control to target creature").
fn lent(seen: &Seen<'_>, options: &TargetOptions, ability: &Ability) -> Option<Aim> {
    let at = ability.effects().iter().find_map(|effect| match effect {
        Effect::Attach {
            what: Ref::Target(what),
            to: Ref::Target(to),
            ..
        } if usize::from(*to) == options.spec && what < to => Some(usize::from(*what)),
        _ => None,
    })?;
    let chosen = &seen.state().object(options.source)?.choices().targets;
    let attached = chosen.get(at)?.first()?.object()?.id;
    Some(of_attached(seen.card(attached)?))
}

/// Whether `card` is an Aura.
fn attaches(card: &CardDefinition) -> bool {
    card.rules.iter().any(|rule| {
        matches!(
            rule.as_ref(),
            Ability::Keyword(Keyword::Enchant(_) | Keyword::EnchantPlayer { .. })
        )
    })
}

/// Whether `card` has the rules of an instant or sorcery.
fn has_spell(card: &CardDefinition) -> bool {
    card.rules
        .iter()
        .any(|rule| matches!(rule.as_ref(), Ability::Spell { .. }))
}

/// Whether a spell with these asks for targets, itself or in a mode.
fn asks(targets: &[TargetSpec], effects: &[Effect]) -> bool {
    !targets.is_empty()
        || effects
            .iter()
            .any(|effect| matches!(effect, Effect::Modal { .. }))
}

/// Whether `target` is on the seat's own side.
pub fn own(seen: &Seen<'_>, target: Target) -> bool {
    match target {
        Target::Player(player) => seen.is_teammate(player),
        Target::Object(object) => seen
            .controller(object.id)
            .is_some_and(|player| seen.is_teammate(player)),
    }
}

/// The specification of the target an Aura spell takes, if `card` is an Aura.
fn host_spec(card: &CardDefinition) -> Option<TargetSpec> {
    let what = card.rules.iter().find_map(|rule| match rule.as_ref() {
        Ability::Keyword(Keyword::Enchant(selector)) => Some(Targetable::Object(selector.clone())),
        Ability::Keyword(Keyword::EnchantPlayer { opponent }) => Some(if *opponent {
            Targetable::Opponent
        } else {
            Targetable::Player
        }),
        _ => None,
    })?;
    Some(TargetSpec {
        what,
        bounds: Bounds::exactly(&Amount::Fixed(1)),
        divide: None,
    })
}

/// Whether `spec`, aimed with `aim` by `source`, has targets now but too few on the right side for the least it takes.
fn wrong_side_only(seen: &Seen<'_>, source: ObjectId, spec: &TargetSpec, aim: Aim) -> bool {
    let Some(wants_own) = aim.wants_own() else {
        return false;
    };
    let legal = legal_targets(seen.state(), spec, source, seen.seat());
    let least = match spec.bounds.min {
        Amount::Fixed(least) => usize::try_from(least).unwrap_or(0),
        _ => 1,
    };
    let right = legal
        .iter()
        .filter(|target| own(seen, **target) == wants_own)
        .count();
    right < least && legal.len() >= least
}

/// Whether `play` casts a spell or activates an ability that must take a target and can take it only on the wrong side:
/// a gift with only opposing targets, a removal with only own ones. The seat holds such a play.
pub fn misaimed(seen: &Seen<'_>, play: &PriorityAction) -> bool {
    let (id, rule) = match play {
        PriorityAction::CastSpell(id) => (*id, None),
        PriorityAction::Activate(ability)
            if ability.source == mtg_engine::abilities::AbilitySource::Printed =>
        {
            (ability.object, Some(ability.ability))
        }
        _ => return false,
    };
    let Some(card) = seen.card(id) else {
        return false;
    };
    let asked =
        |ability: &Ability| {
            ability.targets().iter().enumerate().any(|(at, spec)| {
                wrong_side_only(seen, id, spec, of_ability(card, ability, None, at))
            })
        };
    if let Some(at) = rule {
        return card.rules.get(at).is_some_and(|ability| asked(ability));
    }
    if let Some(spec) = host_spec(card)
        && !has_spell(card)
    {
        return wrong_side_only(seen, id, &spec, of_attached(card));
    }
    // A card with more than one face may be cast another way.
    card.faces.is_empty()
        && card
            .rules
            .iter()
            .any(|ability| matches!(ability.as_ref(), Ability::Spell { .. }) && asked(ability))
}

/// What a play that is [`misaimed`] must gain before a search makes it.
pub const MISAIMED: f64 = 20.0;

/// [`MISAIMED`] for a play that is, else 0.
pub fn misaim_cost(seen: &Seen<'_>, play: &PriorityAction) -> f64 {
    if misaimed(seen, play) { MISAIMED } else { 0.0 }
}

/// Whether the mode `mode` of the spell or ability announced from `source` must take a target it can take only on the
/// wrong side.
pub fn mode_misaimed(seen: &Seen<'_>, source: ObjectId, mode: usize) -> bool {
    let Some(object) = seen.state().object(source) else {
        return false;
    };
    let card = object.card();
    let bad = |rule: &Ability| {
        let targets = rule.effects().iter().find_map(|effect| match effect {
            Effect::Modal { modes, .. } => modes.get(mode).map(|mode| &mode.targets),
            _ => None,
        });
        let index = u8::try_from(mode).ok();
        targets.is_some_and(|targets| {
            targets.iter().enumerate().any(|(at, spec)| {
                wrong_side_only(seen, source, spec, of_ability(card, rule, index, at))
            })
        })
    };
    match object.ability() {
        Some(ability) => bad(ability.rules()),
        None => card.rules.iter().any(|rule| bad(rule)),
    }
}
