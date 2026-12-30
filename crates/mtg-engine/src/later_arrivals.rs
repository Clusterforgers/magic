//! The groups a resolved spell or ability changes the rules for ("creatures can't block this turn"): an effect that
//! changes no characteristic and no controller applies to the objects that match when they are asked about, those that
//! arrive after it began among them (CR 611.2c).
//!
//! What the resolution chose or counted (a target, a bound player, X) is written into the group as it begins, since no
//! later reader can name it. A group that names objects by what happened to them ("destroyed this way", "attacking")
//! or by a name the resolution bound ("those creatures") is fixed as it is.

use mtg_cards::modify::{Duration, GameRule};
use mtg_cards::refs::{Pred, Ref, Selector};
use mtg_cards::value::Amount;
use mtg_core::ids::PlayerId;
use serde::{Deserialize, Serialize};

use crate::choose::Target;
use crate::object::{GameObject, ObjectRef};
use crate::resolve::{ResolveError, Scope};
use crate::rules::Rule;
use crate::state::GameState;
use crate::zones::Zone;

/// A group of objects judged whenever the rule that names it is read.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LaterArrivals {
    /// What the objects match.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub what: Selector,
    /// The player "you" names in it.
    pub controller: PlayerId,
    /// The object whose spell or ability made the rule.
    pub source: ObjectRef,
}

impl LaterArrivals {
    /// The group `who` names in `scope`, when objects that arrive later can join it.
    pub(crate) fn begin(scope: &Scope<'_>, who: &Ref) -> Option<LaterArrivals> {
        let Ref::Each(selector) = who else {
            return None;
        };
        Some(LaterArrivals {
            what: written(scope, selector, false)?,
            controller: scope.controller,
            source: scope.source,
        })
    }

    /// The objects of the group in `zone` now.
    pub(crate) fn members(&self, state: &GameState, zone: Zone) -> Vec<ObjectRef> {
        let scope = Scope::announcing(state, self.controller, self.source);
        state
            .zone(zone)
            .iter()
            .filter_map(|id| state.object(*id).map(GameObject::reference))
            .filter(|named| scope.selects(&self.what, *named).unwrap_or(false))
            .collect()
    }

    /// The one player whose permanents the group is, when it is one player's.
    pub(crate) fn whose(&self, state: &GameState) -> Option<PlayerId> {
        let scope = Scope::announcing(state, self.controller, self.source);
        self.what.0.iter().find_map(|pred| match pred {
            Pred::ControlledBy(who) => match scope.players(who).ok()?.as_slice() {
                [player] => Some(*player),
                _ => None,
            },
            _ => None,
        })
    }
}

/// The selector with what the resolution alone can read written in; none when it stays with the objects it names now.
fn written(scope: &Scope<'_>, selector: &Selector, negated: bool) -> Option<Selector> {
    selector
        .0
        .iter()
        .map(|pred| written_pred(scope, pred, negated))
        .collect::<Option<Vec<_>>>()
        .map(Selector)
}

fn written_pred(scope: &Scope<'_>, pred: &Pred, negated: bool) -> Option<Pred> {
    Some(match pred {
        // "Creatures dealt damage by ~ this turn": the turn is read whenever the group is, so a creature dealt damage
        // after the resolution joins it.
        Pred::DamagedBy(Ref::This)
        | Pred::Type(_)
        | Pred::Supertype(_)
        | Pred::Subtype(_)
        | Pred::Color(_)
        | Pred::Colorless
        | Pred::Token
        | Pred::Commander
        | Pred::Spell
        | Pred::Named(_)
        | Pred::HasKeyword(_)
        | Pred::HasCounter(_)
        | Pred::HasAnyCounter
        | Pred::R113Parity { .. } => pred.clone(),
        Pred::Not(inner) => Pred::Not(Box::new(written_pred(scope, inner, !negated)?)),
        Pred::AnyOf(any) => Pred::AnyOf(
            any.iter()
                .map(|one| written_pred(scope, one, negated))
                .collect::<Option<_>>()?,
        ),
        Pred::ControlledBy(who) => of_players(written_players(scope, who)?, Pred::ControlledBy),
        Pred::OwnedBy(who) => of_players(written_players(scope, who)?, Pred::OwnedBy),
        Pred::Compare { stat, op, to } => Pred::Compare {
            stat: *stat,
            op: *op,
            to: Amount::Fixed(i32::try_from(scope.amount(to).ok()?).ok()?),
        },
        // Both amounts read the object judged and nothing of the resolution.
        Pred::Test { left, right, .. } if reads_candidate(left) && reads_candidate(right) => {
            pred.clone()
        }
        // "Creatures named ~".
        Pred::SharesName(Ref::This) => {
            Pred::Named(scope.state.object(scope.source.id)?.card().name.clone())
        }
        // "Other creatures": everything but the objects named, which stay the ones named.
        Pred::Is(named) if negated => Pred::AnyOf(
            scope
                .objects(named)
                .ok()?
                .into_iter()
                .map(|object| Pred::Is(Ref::R111Object(object.id)))
                .collect(),
        ),
        Pred::ChosenAs(name) => scope
            .chosen_value(name)
            .and_then(crate::resolve::prim::rule::as_pred)?,
        _ => return None,
    })
}

/// The players a group is told apart by: a word that names the same players later as it is, any others as the seats of
/// the players it names now ("each player who does", "that player").
pub(crate) fn written_players(scope: &Scope<'_>, who: &Ref) -> Option<Vec<Ref>> {
    if matches!(
        who,
        Ref::You | Ref::YourTeam | Ref::Opponents | Ref::OtherPlayers | Ref::EachPlayer
    ) {
        return Some(vec![who.clone()]);
    }
    let named = scope.players(who).ok()?;
    if named.is_empty() {
        // A seat no player has names nobody: one side of "that player or that planeswalker's controller".
        return Some(vec![Ref::R110Seat(u8::MAX)]);
    }
    named
        .into_iter()
        .map(|player| crate::resolve::prim::continuous::r110_seat_of(player).map(Ref::R110Seat))
        .collect()
}

/// The fact asked of one of the players.
pub(crate) fn of_players(mut players: Vec<Ref>, fact: fn(Ref) -> Pred) -> Pred {
    if players.len() == 1 {
        fact(players.remove(0))
    } else {
        Pred::AnyOf(players.into_iter().map(fact).collect())
    }
}

/// Whether the amount reads the object judged alone.
fn reads_candidate(amount: &Amount) -> bool {
    match amount {
        Amount::Fixed(_) => true,
        Amount::Stat { of, .. } => *of == Ref::Candidate,
        Amount::Half { of, .. } | Amount::Times { of, .. } => reads_candidate(of),
        _ => false,
    }
}

/// The rule `rule` of a resolved spell or ability over the group its subject names, when objects that arrive later join
/// it (CR 611.2c); none when it stays with what it names now: a subject that is no such group, or a duration that follows
/// the objects or the players named.
pub(crate) fn begin_rule(
    scope: &Scope<'_>,
    wanted: &GameRule,
    lowered: &Rule,
    duration: &Duration,
) -> Result<Option<Rule>, ResolveError> {
    if matches!(
        duration,
        Duration::WhileTapped
            | Duration::TheirNextTurn
            | Duration::DuringItsControllersNextTurn
            | Duration::UntilItsControllersNextCombatEnds
    ) {
        return Ok(None);
    }
    let mut attacked = Vec::new();
    let who = match wanted {
        GameRule::MustAttack(who)
        | GameRule::MustBlock(who)
        | GameRule::CantBeCountered(who)
        | GameRule::CantBeRegenerated(who)
        | GameRule::DamageStaysOn(who)
        | GameRule::MustBlockAttacker { who, .. }
        | GameRule::Combat { who, .. }
        | GameRule::Cant { who, .. }
        | GameRule::IgnoreHexproof {
            what: Some(who), ..
        } => who,
        GameRule::MustAttackPlayers { who, players } => {
            attacked = scope.players(players)?.into_iter().take(1).collect();
            if attacked.is_empty() {
                return Ok(None);
            }
            who
        }
        GameRule::R6702MustAttackOneOf { who, players } => {
            attacked = scope.players(players)?;
            if attacked.is_empty() {
                return Ok(None);
            }
            who
        }
        _ => return Ok(None),
    };
    Ok(
        LaterArrivals::begin(scope, who).map(|group| Rule::Arriving {
            rule: Box::new(lowered.clone()),
            group: Box::new(group),
            attacked: attacked.first().copied(),
            or_attacked: attacked.get(1..).unwrap_or_default().to_vec(),
        }),
    )
}

/// The rule over the objects of the group as they are now; `attacked` are the players each of them must attack one of.
pub(crate) fn rule_now(
    state: &GameState,
    rule: &Rule,
    group: &LaterArrivals,
    attacked: &[PlayerId],
) -> Rule {
    let mut now = rule.clone();
    match &mut now {
        Rule::MustAttack(named)
        | Rule::MustBlock(named)
        | Rule::CantBeRegenerated(named)
        | Rule::DamageStaysOn(named)
        | Rule::MustBlockAttacker {
            blockers: named, ..
        }
        | Rule::Combat {
            creatures: named, ..
        }
        | Rule::IgnoreHexproof { what: named, .. } => {
            *named = group.members(state, Zone::Battlefield);
        }
        Rule::CantBeCountered(named) => *named = group.members(state, Zone::Stack),
        Rule::MustAttackPlayers(pairs) => {
            *pairs = group
                .members(state, Zone::Battlefield)
                .into_iter()
                .flat_map(|creature| attacked.iter().map(move |player| (creature, *player)))
                .collect();
        }
        Rule::Cant { who, .. } => {
            let zone = if group.what.0.contains(&Pred::Spell) {
                Zone::Stack
            } else {
                Zone::Battlefield
            };
            *who = group
                .members(state, zone)
                .into_iter()
                .map(Target::Object)
                .collect();
        }
        _ => {}
    }
    now
}
