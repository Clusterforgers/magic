//! Own answers: whether something a player could do now is a response to a spell or ability on the stack while their own
//! object is on top of it.
//!
//! Two readings decide, both of the rules of the cards and never of what a play would lead to. In doubt the answer is yes,
//! so the player is asked:
//! - **The top object is settled** ([`settled`]) when nothing its controller does before it resolves changes what it does
//!   for them or what they keep: a permanent that only arrives, cards drawn, a token, fixed damage. Then only a play that
//!   touches the stack, or what the object still minds, is a response. What counts the table ("each creature you control"),
//!   destroys or taps the player's own, untaps, asks for a discard, sacrifices or sets a rule is not settled, and there
//!   anything they can do is one that could not wait ([`draw_answers::only_waits`]).
//! - **A play touches the stack** ([`rule_touches`]) when its rules name a spell or an ability (counter, copy, new targets)
//!   or when they are none of the known effects that leave the stack alone.
//!
//! What a settled object still minds ([`Minds`]): a play that orders the library it takes cards from; one that removes from
//! everybody, before a permanent arrives; one that gives a keyword for damage, before an ability deals it; and one that
//! removes something while another player has a rule in play that could change how the object resolves.
//!
//! A play held back here is still there once the top object has resolved.

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::cost::CostItem;
use mtg_cards::effect::{Destination, Effect, TokenRef};
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::{GameRule, Modification};
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::trigger::{ReplaceBy, ReplaceWhen, TriggerPattern};
use mtg_cards::value::{Amount, Condition, StatKind};
use mtg_core::card::{CardType, Supertype};
use mtg_core::ids::{ObjectId, PlayerId};
use serde::Serialize;
use serde_json::Value;

use crate::ability_reader;
use crate::characteristics::controller_of_object;
use crate::choose::Target;
use crate::decision::PriorityOptions;
use crate::draw_answers;
use crate::object::{GameObject, ObjectKind};
use crate::state::GameState;
use crate::zones::Zone;

/// The words of a rule that speaks of a spell or an ability on the stack.
const OF_THE_STACK: [&str; 13] = [
    "Ability",
    "AbilityFrom",
    "CastBefore",
    "Counter",
    "FromSource",
    "R114TargetsOnlyOne",
    "R6104TargetsOnly",
    "SingleTarget",
    "Spell",
    "Stack",
    "TargetedBy",
    "Targeting",
    "TargetsOnlyOnePermanentOrPlayer",
];

/// Whether anything `player` could do now may be a response to a spell or ability on the stack, whose top object is theirs.
/// It is one in doubt, and wherever the top object is not theirs.
pub fn may_respond(state: &GameState, player: PlayerId, options: &PriorityOptions) -> bool {
    let top = state.stack().last().and_then(|id| state.object(*id));
    let Some(top) = top.filter(|top| top.controller() == player) else {
        return true;
    };
    // What could wait for another player's object waits for one's own.
    if draw_answers::only_waits(state, player, options) {
        return false;
    }
    if !settled(state, player, top) || board_touches(state, player) {
        return true;
    }
    // Ending or ignoring an effect, and paying to do what one says, can matter to anything.
    if !(options.endable.is_empty()
        && options.ignorable.is_empty()
        && options.r114_payable.is_empty())
    {
        return true;
    }
    let minds = Minds::of(state, player, top);
    let aimed = |id: ObjectId| {
        let mut targets = top.choices().targets.iter().flatten();
        targets.any(|target| matches!(target, Target::Object(held) if held.id == id))
    };
    let mut cards = options
        .castable
        .iter()
        .chain(&options.turnable)
        .copied()
        .chain(options.faces.iter().map(|face| face.card))
        .filter_map(|id| state.object(id));
    let of_a_card = cards.any(|object| {
        // A card on top of the library may be gone once the top object has resolved.
        object.zone() == Zone::Library(object.owner())
            || aimed(object.id())
            || card_touches(object.whole_card(), minds)
    });
    of_a_card
        || options
            .abilities
            .iter()
            .filter(|ability| !crate::payment_mana(state, **ability))
            .any(|address| {
                let rules = ability_reader::ability(state, *address);
                aimed(address.object)
                    || hears_its_use(state, address.object)
                    || rules.is_none_or(|rules| rule_touches(&rules, minds))
            })
}

/// Whether the card of `source` acts on the stack when it is used, as some do that are cycled.
fn hears_its_use(state: &GameState, source: ObjectId) -> bool {
    state.object(source).is_none_or(|source| {
        let mut rules = ability_reader::printed_rules(source.whole_card());
        rules.any(|rule| hears_touching(rule))
    })
}

// --- The top object ---------------------------------------------------------------------------------------------------

/// Whether nothing `player` does before `top`, their own object, resolves changes what it does for them or what they keep.
fn settled(state: &GameState, player: PlayerId, top: &GameObject) -> bool {
    let scene = Scene { state, player, top };
    if let Some(ability) = top.ability() {
        return scene.all(ability.rules().effects());
    }
    if top.kind() == ObjectKind::Ability || !top.card().manual.is_empty() {
        return false;
    }
    let card = top.card();
    if is_brief(card) {
        let mut rules = ability_reader::printed_rules(card);
        return rules
            .all(|rule| !matches!(&**rule, Ability::Spell { .. }) || scene.all(rule.effects()));
    }
    arrives_alone(card) && !scene.doubles_a_legend(card)
}

/// Whether `card` is an instant or a sorcery.
fn is_brief(card: &CardDefinition) -> bool {
    card.types.contains(&CardType::Instant) || card.types.contains(&CardType::Sorcery)
}

/// Whether the permanent `card` becomes changes nothing by arriving that its controller could want to be ahead of. Its
/// triggers go on the stack after it and are judged there.
fn arrives_alone(card: &CardDefinition) -> bool {
    ability_reader::printed_rules(card).all(|rule| match &**rule {
        Ability::Triggered { .. } | Ability::Activated { .. } | Ability::Loyalty { .. } => true,
        Ability::Keyword(keyword) => !matches!(keyword, Keyword::Devour { .. }),
        // Whether it leads a deck, or how it is cast again later.
        Ability::Rule { rule, from, .. } => {
            matches!(rule, GameRule::CanBeCommander) || *from == ZoneKind::Graveyard
        }
        // Its own size and gifts, or those of what it is attached to.
        Ability::Static {
            affected: Ref::This | Ref::Attached,
            mods,
            ..
        } => !mods.iter().any(|change| {
            matches!(
                change,
                Modification::SetController(_)
                    | Modification::LoseAbilities
                    | Modification::LoseAbilitiesExceptMana
            )
        }),
        Ability::Replacement { when, by, .. } if enters_itself(when) => match by {
            ReplaceBy::Tapped | ReplaceBy::Untapped | ReplaceBy::Choose(_) => true,
            ReplaceBy::WithCounters { count, .. } => is_told(count),
            _ => false,
        },
        other => stands(other),
    })
}

/// Whether `when` is the arrival of the permanent itself.
fn enters_itself(when: &ReplaceWhen) -> bool {
    matches!(when, ReplaceWhen::Enters { what } if what.0.contains(&Pred::This))
}

/// The top object with the player who controls it.
struct Scene<'a> {
    state: &'a GameState,
    player: PlayerId,
    top: &'a GameObject,
}

impl Scene<'_> {
    /// Whether every one of `effects` is settled.
    fn all(&self, effects: &[Effect]) -> bool {
        !effects.is_empty() && effects.iter().all(|effect| self.one(effect))
    }

    /// Whether every one of `effects`, which may be none, is settled.
    fn rest(&self, effects: &[Effect]) -> bool {
        effects.is_empty() || self.all(effects)
    }

    /// Whether `effect` does the same for the player whatever they do first.
    fn one(&self, effect: &Effect) -> bool {
        match effect {
            // The last cards of a library, or the last life, are worth a response.
            Effect::Draw { who, count, .. } | Effect::Mill { who, count, .. } => {
                let left = self.state.zone(Zone::Library(self.player)).len();
                self.spares(who, count, left)
            }
            Effect::LoseLife { who, amount } => {
                let life = self
                    .state
                    .player(self.player)
                    .map_or(0, crate::player::Player::life);
                self.spares(who, amount, usize::try_from(life).unwrap_or(0))
            }
            Effect::Scry { count, .. }
            | Effect::Surveil { count, .. }
            | Effect::LookAtTop { count, .. }
            | Effect::ExileTop { count, .. }
            | Effect::Manifest {
                count,
                from: None,
                cards: None,
                ..
            }
            | Effect::GainLife { amount: count, .. } => is_told(count),
            Effect::RevealUntil { filter, .. } | Effect::ExileUntil { filter, .. } => {
                !counts(filter)
            }
            Effect::Search { of, zone, also, .. } => {
                of.is_none() && zone.is_library() && also.is_empty()
            }
            Effect::Choose { from, .. } => is_found(from) || is_of_the_library(from),
            Effect::Reveal { what }
            | Effect::Manifest {
                cards: Some(what), ..
            } => is_found(what),
            Effect::Shuffle { .. } | Effect::Crewed { .. } => true,
            Effect::Move { what, to, .. } => {
                let known = matches!(
                    to,
                    Destination::Hand
                        | Destination::Library { .. }
                        | Destination::Battlefield { .. }
                        | Destination::BattlefieldFaceDown { .. }
                );
                known && (is_found(what) || self.is_theirs(what))
            }
            Effect::CreateToken { token, count, .. } => {
                let copies = matches!(token, TokenRef::CopyOf { of, .. } if is_one(of));
                is_told(count) && (copies || is_plain_token(token))
            }
            Effect::PutCounters { on, count, .. } => is_told(count) && is_one(on),
            Effect::RemoveCounters { from, count, .. } => is_told(count) && is_one(from),
            Effect::Counter { what, .. }
            | Effect::CopySpell { what, .. }
            | Effect::CopyAbility { what, .. } => is_one(what),
            Effect::DealDamage {
                source: None,
                to,
                amount,
                excess: None,
                ..
            } => is_told(amount) && self.is_theirs(to),
            Effect::Destroy { what, .. } | Effect::Tap { what, .. } => self.is_theirs(what),
            // Until its source leaves: a source that is gone first exiles for good.
            Effect::Exile { what, duration, .. } => {
                let itself = *what == Ref::This && self.top.ability().is_none();
                duration.is_none() && (itself || self.is_theirs(what))
            }
            Effect::Discard { who, .. } => self.is_theirs(who),
            Effect::Attach { what, to, .. } => is_one(what) && is_one(to),
            Effect::Continuous { affected, mods, .. } => {
                is_one(affected) && mods.iter().all(|change| leaves_all_else(change, true))
            }
            Effect::May { effects, .. } | Effect::Together { effects } => self.all(effects),
            Effect::If {
                condition,
                then,
                otherwise,
            } => is_told_already(condition) && self.all(then) && self.rest(otherwise),
            Effect::Pay {
                cost, paid, unpaid, ..
            } => {
                let mana = |item: &CostItem| matches!(item, CostItem::Mana(_));
                cost.0.iter().all(mana) && self.all(paid) && self.rest(unpaid)
            }
            _ => false,
        }
    }

    /// Whether taking `amount` from `who` leaves the player some of the `held` they have, or is not about them.
    fn spares(&self, who: &Ref, amount: &Amount, held: usize) -> bool {
        self.number(amount)
            .is_some_and(|amount| self.is_theirs(who) || held > amount.saturating_add(1))
    }

    /// `amount` when it is a number already: fixed or the announced X.
    fn number(&self, amount: &Amount) -> Option<usize> {
        match amount {
            Amount::Fixed(count) => usize::try_from(*count).ok(),
            Amount::X => usize::try_from(self.top.announced_x()?).ok(),
            _ => None,
        }
    }

    /// Whether `what` names opponents, or targets of which none is the player, a teammate or something of theirs.
    fn is_theirs(&self, what: &Ref) -> bool {
        let ours = |player: PlayerId| self.state.are_teammates(self.player, player);
        match what {
            Ref::Opponents => true,
            Ref::Target(_) => {
                let mut targets = self.top.choices().targets.iter().flatten().peekable();
                targets.peek().is_some()
                    && targets.all(|target| match target {
                        Target::Player(player) => !ours(*player),
                        Target::Object(held) => self.state.object(held.id).is_some_and(|object| {
                            !ours(controller_of_object(self.state, object)) && !ours(object.owner())
                        }),
                    })
            }
            _ => false,
        }
    }

    /// Whether `card` is legendary and the player has a permanent of its name, which one of the two will cost them.
    fn doubles_a_legend(&self, card: &CardDefinition) -> bool {
        card.supertypes.contains(&Supertype::Legendary)
            && self.state.zone(Zone::Battlefield).iter().any(|id| {
                self.state.object(*id).is_some_and(|object| {
                    object.card().name == card.name
                        && controller_of_object(self.state, object) == self.player
                })
            })
    }
}

/// Whether `amount` is told before the object resolves, or by what it does itself: no count of the table.
fn is_told(amount: &Amount) -> bool {
    matches!(
        amount,
        Amount::Fixed(_)
            | Amount::X
            | Amount::Kicks
            | Amount::LifeLostThisWay
            | Amount::DamageDealtThisWay
            | Amount::Stat {
                of: Ref::Triggering | Ref::This | Ref::Paid,
                stat: StatKind::ManaValue,
            }
    )
}

/// Whether nothing a player does while the object waits changes `condition`: how often it resolved, or what kind of thing
/// it is about.
fn is_told_already(condition: &Condition) -> bool {
    match condition {
        Condition::Compare { left, right, .. } => {
            (is_told(left) || matches!(left, Amount::ResolvedThisTurn)) && is_told(right)
        }
        Condition::Matches { subject, selector } => is_one(subject) && !counts(selector),
        _ => false,
    }
}

/// Whether `selector` asks for more than what kind of card a thing is.
fn counts(selector: &Selector) -> bool {
    fn kind(pred: &Pred) -> bool {
        match pred {
            Pred::Type(_) | Pred::Subtype(_) | Pred::Supertype(_) | Pred::Color(_) => true,
            Pred::SharesSubtype(what) => is_one(what),
            Pred::Compare {
                stat: StatKind::ManaValue,
                to,
                ..
            } => is_told(to),
            Pred::Not(one) => kind(one),
            Pred::AnyOf(all) => all.iter().all(kind),
            _ => false,
        }
    }
    !selector.0.iter().all(kind)
}

/// Whether `what` is something the effects before it found.
pub(crate) fn is_found(what: &Ref) -> bool {
    match what {
        Ref::Bound(_) => true,
        Ref::Union(all) => all.iter().all(is_found),
        _ => false,
    }
}

/// Whether `from` is cards of a library.
pub(crate) fn is_of_the_library(from: &Ref) -> bool {
    matches!(from, Ref::Each(selector) if selector.0.contains(&Pred::In(ZoneKind::Library)))
}

/// Whether `what` is one thing that is known by now: a target, or the source.
fn is_one(what: &Ref) -> bool {
    matches!(
        what,
        Ref::Target(_) | Ref::This | Ref::Triggering | Ref::Attached | Ref::Bound(_)
    )
}

// --- A play -----------------------------------------------------------------------------------------------------------

/// What a settled object still minds of a play that leaves the stack alone.
#[derive(Debug, Clone, Copy, Default)]
#[allow(clippy::struct_excessive_bools)] // independent facts, each its own question
struct Minds {
    /// It takes cards from the top of the library, so what orders or shuffles it matters.
    top: bool,
    /// It searches or shuffles the library, so what orders it matters.
    order: bool,
    /// It brings permanents, so what removes from everybody matters.
    arrives: bool,
    /// It is an ability that deals damage, so what its source gains matters.
    strikes: bool,
    /// Another player's permanent has a rule that could change how it resolves, so what removes one matters.
    ruled: bool,
}

impl Minds {
    /// What `top`, an object of `player`, minds.
    fn of(state: &GameState, player: PlayerId, top: &GameObject) -> Minds {
        const TOP: [&str; 9] = [
            "Draw",
            "ExileTop",
            "ExileUntil",
            "LookAtTop",
            "Manifest",
            "Mill",
            "RevealUntil",
            "Scry",
            "Surveil",
        ];
        let does = |words: &[&str]| match top.ability() {
            Some(ability) => names(ability.rules().effects(), words),
            None => ability_reader::printed_rules(top.card()).any(|rule| {
                matches!(&**rule, Ability::Spell { .. }) && names(rule.effects(), words)
            }),
        };
        let ability = top.ability().is_some();
        Minds {
            top: does(&TOP),
            order: does(&["Search", "Shuffle"]),
            arrives: does(&["Battlefield", "CreateToken", "Manifest"])
                || !(ability || is_brief(top.card())),
            strikes: ability && does(&["DealDamage"]),
            ruled: is_ruled(state, player),
        }
    }

    /// Whether `effect`, which leaves the stack alone, changes what the object minds.
    fn changed_by(self, effect: &Effect) -> bool {
        const STRIKE: [&str; 5] = ["DealsDamage", "Deathtouch", "Infect", "Lifelink", "Wither"];
        const REMOVES: [&str; 11] = [
            "DealDamage",
            "Destroy",
            "DivideDamage",
            "Exile",
            "Fight",
            "LoseAbilities",
            "ModifyPT",
            "Move",
            "PhaseOut",
            "Sacrifice",
            "SetController",
        ];
        let library = match effect {
            Effect::Scry { .. }
            | Effect::Surveil { .. }
            | Effect::LookAtTop { .. }
            | Effect::Mill { .. }
            | Effect::Move {
                to: Destination::Library { .. },
                ..
            } => self.top || self.order,
            Effect::Search { .. } | Effect::Shuffle { .. } => self.top,
            _ => false,
        };
        let from_all = self.arrives && names(effect, &["Each"]);
        library
            || (self.strikes && names(effect, &STRIKE))
            || ((self.ruled || from_all) && names(effect, &REMOVES))
    }
}

/// Whether a permanent of another player has a rule or a replacement that is about more than itself.
fn is_ruled(state: &GameState, player: PlayerId) -> bool {
    let about_others = |rules: &Ability| match rules {
        Ability::Replacement { when, .. } => !enters_itself(when),
        Ability::Rule { rule, .. } => !matches!(rule, GameRule::CanBeCommander),
        _ => false,
    };
    state.zone(Zone::Battlefield).iter().any(|id| {
        state
            .object(*id)
            .is_some_and(|object| !state.are_teammates(player, controller_of_object(state, object)))
            && ability_reader::abilities_of(state, *id)
                .iter()
                .any(|(_, rules)| about_others(rules))
    })
}

/// Whether a trigger of the player's own permanents or emblems acts on another object of the stack when it hears a play.
fn board_touches(state: &GameState, player: PlayerId) -> bool {
    let zones = [Zone::Battlefield, Zone::Command(player)];
    zones
        .into_iter()
        .flat_map(|zone| state.zone(zone))
        .any(|id| {
            state
                .object(*id)
                .is_some_and(|object| controller_of_object(state, object) == player)
                && ability_reader::abilities_of(state, *id)
                    .iter()
                    .any(|(_, rules)| hears_touching(rules))
        })
}

/// Whether `rule` is a trigger that acts on an object of the stack other than the one it hears ("copy that spell").
fn hears_touching(rule: &Ability) -> bool {
    let Ability::Triggered {
        targets, effects, ..
    } = rule
    else {
        return false;
    };
    let of_what_it_hears = |effect: &Effect| {
        matches!(
            effect,
            Effect::CopySpell {
                what: Ref::Triggering,
                ..
            } | Effect::CopyAbility {
                what: Ref::Triggering,
                ..
            }
        )
    };
    names_the_stack(targets)
        || effects
            .iter()
            .any(|effect| !of_what_it_hears(effect) && names_the_stack(effect))
}

/// Whether casting `card`, or turning it up, may touch the stack or what its top object minds: any of its faces.
fn card_touches(card: &CardDefinition, minds: Minds) -> bool {
    let touches = |face: &CardDefinition| {
        !face.manual.is_empty()
            || ability_reader::printed_rules(face).any(|rule| rule_touches(rule, minds))
    };
    touches(card) || card.faces.iter().any(touches)
}

/// Whether `rule`, of a card played now or of an ability used now, may touch the stack or what its top object minds.
fn rule_touches(rule: &Ability, minds: Minds) -> bool {
    match rule {
        Ability::Spell { targets, effects }
        | Ability::Activated {
            targets, effects, ..
        }
        | Ability::Loyalty {
            targets, effects, ..
        } => names_the_stack(targets) || !leave_the_stack(effects, minds),
        Ability::Triggered {
            when,
            targets,
            effects,
            ..
        } => !hears_itself(when) || names_the_stack(targets) || !leave_the_stack(effects, minds),
        other => !stands(other),
    }
}

/// Whether a rule of a permanent that is neither a trigger nor an ability to use leaves the stack, and what is about to
/// resolve, as they are.
fn stands(rule: &Ability) -> bool {
    match rule {
        Ability::Static { affected, mods, .. } => {
            let one = is_one(affected);
            !names_the_stack(affected) && mods.iter().all(|change| leaves_all_else(change, one))
        }
        Ability::Replacement { when, by, .. } => {
            enters_itself(when) && matches!(by, ReplaceBy::Tapped | ReplaceBy::Untapped)
        }
        Ability::Keyword(keyword) => !matters_to_the_stack(keyword),
        // One that works elsewhere than on the battlefield is about how the card itself is cast.
        Ability::Rule { rule, from, .. } => {
            matches!(rule, GameRule::CanBeCommander) || !from.is_battlefield()
        }
        Ability::Spell { .. }
        | Ability::CostModifier { .. }
        | Ability::AdditionalCost { .. }
        | Ability::FreeCast { .. }
        | Ability::FreeActivation { .. }
        | Ability::AltCast { .. }
        | Ability::CastOnly { .. }
        | Ability::CantTargetAsCast { .. }
        | Ability::OpeningHand
        | Ability::OpeningHandWith { .. } => true,
        _ => false,
    }
}

/// The keywords that hear or change what resolves after them, or cast or copy something unknown.
fn matters_to_the_stack(keyword: &Keyword) -> bool {
    matches!(
        keyword,
        Keyword::Cascade
            | Keyword::Ripple(_)
            | Keyword::Epic
            | Keyword::Evolve
            | Keyword::Soulbond
            | Keyword::Devour { .. }
            | Keyword::Splice { .. }
            | Keyword::Macro { .. }
            | Keyword::MacroX { .. }
    )
}

/// Whether `when` hears the card itself, or a step that comes later.
fn hears_itself(when: &TriggerPattern) -> bool {
    let this = |what: &Selector| what.0.contains(&Pred::This);
    match when {
        TriggerPattern::ZoneChange { what, .. }
        | TriggerPattern::Attacks { what }
        | TriggerPattern::AttacksAlone { what }
        | TriggerPattern::DealsDamage { source: what, .. } => this(what),
        TriggerPattern::StepBegins { .. } | TriggerPattern::PhaseBegins { .. } => true,
        TriggerPattern::AnyOf(all) => all.iter().all(hears_itself),
        _ => false,
    }
}

/// Whether every one of `effects` is known to leave alone the spells and abilities on the stack and what the top one minds.
fn leave_the_stack(effects: &[Effect], minds: Minds) -> bool {
    let all = |effects: &[Effect]| leave_the_stack(effects, minds);
    effects.iter().all(|effect| {
        let known = match effect {
            Effect::Draw { .. }
            | Effect::Discard { .. }
            | Effect::Scry { .. }
            | Effect::Surveil { .. }
            | Effect::Mill { .. }
            | Effect::LookAtTop { .. }
            | Effect::LookAtHand { .. }
            | Effect::Search { .. }
            | Effect::Shuffle { .. }
            | Effect::Reveal { .. }
            | Effect::Choose { .. }
            | Effect::ChooseValue { .. }
            | Effect::Destroy { .. }
            | Effect::Regenerate { .. }
            | Effect::RemoveFromCombat { .. }
            | Effect::Exile { .. }
            | Effect::Manifest { .. }
            | Effect::Sacrifice { .. }
            | Effect::DealDamage { .. }
            | Effect::DivideDamage { .. }
            | Effect::GainLife { .. }
            | Effect::LoseLife { .. }
            | Effect::AddMana { .. }
            | Effect::PutCounters { .. }
            | Effect::RemoveCounters { .. }
            | Effect::MoveCounters { .. }
            | Effect::MultiplyCounters { .. }
            | Effect::Proliferate { .. }
            | Effect::Tap { .. }
            | Effect::Untap { .. }
            | Effect::TapOrUntap { .. }
            | Effect::PhaseOut { .. }
            | Effect::Attach { .. }
            | Effect::Unattach { .. }
            | Effect::Transform { .. }
            | Effect::Goad { .. }
            | Effect::Fight { .. }
            | Effect::Adapt { .. }
            | Effect::Monstrosity { .. }
            | Effect::Crewed { .. } => true,
            Effect::Move { to, .. } => matches!(
                to,
                Destination::Hand
                    | Destination::Graveyard
                    | Destination::Command
                    | Destination::Library { .. }
                    | Destination::Battlefield { .. }
            ),
            Effect::CreateToken { token, .. } => is_plain_token(token),
            Effect::Continuous { affected, mods, .. } => {
                let one = is_one(affected);
                mods.iter().all(|change| leaves_all_else(change, one))
            }
            Effect::If {
                then, otherwise, ..
            } => all(then) && all(otherwise),
            Effect::May { effects, .. }
            | Effect::Together { effects }
            | Effect::RepeatEach { effects, .. } => all(effects),
            Effect::Pay { paid, unpaid, .. } => all(paid) && all(unpaid),
            Effect::Reflexive {
                targets, effects, ..
            } => !names_the_stack(targets) && all(effects),
            Effect::Modal { modes, .. } => modes
                .iter()
                .all(|mode| !names_the_stack(&mode.targets) && all(&mode.effects)),
            _ => false,
        };
        // Of an effect that holds others, those are judged one by one.
        let holds_others = matches!(
            effect,
            Effect::If { .. }
                | Effect::May { .. }
                | Effect::Together { .. }
                | Effect::Pay { .. }
                | Effect::RepeatEach { .. }
                | Effect::Reflexive { .. }
                | Effect::Modal { .. }
        );
        known && !names_the_stack(effect) && (holds_others || !minds.changed_by(effect))
    })
}

/// Whether `change` gives a permanent size, a keyword, a type or a color and takes nothing from any other: with `one` it
/// is made to one known permanent, where less power or toughness is known too.
fn leaves_all_else(change: &Modification, one: bool) -> bool {
    match change {
        Modification::ModifyPT { power, toughness } => {
            one || matches!((power, toughness), (Amount::Fixed(0..), Amount::Fixed(0..)))
        }
        Modification::SetPT { .. } => one,
        Modification::AddKeyword(_)
        | Modification::AddProtectionFromChosenColor
        | Modification::AddType(_)
        | Modification::AddSubtype(_)
        | Modification::AddColors(_)
        | Modification::CantBeBlocked
        | Modification::CantBlock
        | Modification::CantAttack
        | Modification::DoesntUntap => true,
        // What a trigger about the permanent itself does comes later.
        Modification::GrantAbility(rule) => {
            matches!(&**rule, Ability::Triggered { .. }) && !rule_touches(rule, Minds::default())
        }
        _ => false,
    }
}

/// Whether `token` is told in full and has no rule that hears or changes what comes after it.
fn is_plain_token(token: &TokenRef) -> bool {
    match token {
        TokenRef::Named(_) => true,
        TokenRef::Custom(token) => token
            .abilities
            .iter()
            .all(|rule| !rule_touches(rule, Minds::default())),
        _ => false,
    }
}

/// Whether `part` of a rule speaks of a spell or an ability on the stack.
fn names_the_stack(part: &(impl Serialize + ?Sized)) -> bool {
    names(part, &OF_THE_STACK)
}

/// Whether `part` of a rule holds one of `words`, as a variant or on its own; in doubt it does.
pub(crate) fn names(part: &(impl Serialize + ?Sized), words: &[&str]) -> bool {
    fn holds(value: &Value, words: &[&str]) -> bool {
        match value {
            Value::String(text) => words.contains(&text.as_str()),
            Value::Array(all) => all.iter().any(|one| holds(one, words)),
            Value::Object(all) => all
                .iter()
                .any(|(key, one)| words.contains(&key.as_str()) || holds(one, words)),
            _ => false,
        }
    }
    serde_json::to_value(part).map_or(true, |value| holds(&value, words))
}
