//! Combat rules that name creatures: Provoke ("blocks it if able"), "must be blocked", "can't attack or block alone", the
//! permissions to attack despite defender and to block while tapped, and targeting as though hexproof or shroud were absent.

use std::collections::BTreeMap;

use mtg_cards::keyword::Keyword;
use mtg_cards::modify::{Blocking, CombatQuirk, GameRule, TapPowerAs};
use mtg_cards::refs::{Ref, Selector};
use mtg_core::ids::{ObjectId, PlayerId};

use crate::decision::{BlockOptions, BlockerOption};
use crate::error::IllegalAnswer;
use crate::resolve::{ResolveError, Scope};
use crate::rules::Rule;
use crate::state::GameState;

/// Hexproof or shroud the players' spells and abilities ignore on the permanents and players named.
#[derive(Debug, Clone)]
struct Ignored {
    by: Vec<PlayerId>,
    what: Vec<ObjectId>,
    players: Vec<PlayerId>,
    shroud: bool,
}

/// The combat permissions and requirements in force.
#[derive(Debug, Default)]
pub(crate) struct QuirkRules {
    quirks: BTreeMap<ObjectId, Vec<CombatQuirk>>,
    provoked: Vec<(ObjectId, ObjectId)>,
    ignored: Vec<Ignored>,
}

impl QuirkRules {
    /// No rule in force.
    pub(crate) const NONE: QuirkRules = QuirkRules {
        quirks: BTreeMap::new(),
        provoked: Vec::new(),
        ignored: Vec::new(),
    };

    /// Puts a rule of this file in force; any other rule changes nothing.
    pub(crate) fn put(&mut self, rule: &Rule) {
        match rule {
            Rule::MustBlockAttacker { blockers, attacker } => self
                .provoked
                .extend(blockers.iter().map(|blocker| (blocker.id, attacker.id))),
            Rule::Combat { quirk, creatures } => {
                for creature in creatures {
                    let held = self.quirks.entry(creature.id).or_default();
                    if !held.contains(quirk) {
                        held.push(quirk.clone());
                    }
                }
            }
            Rule::IgnoreHexproof {
                by,
                what,
                players,
                shroud,
            } => self.ignored.push(Ignored {
                by: by.clone(),
                what: what.iter().map(|named| named.id).collect(),
                players: players.clone(),
                shroud: *shroud,
            }),
            _ => {}
        }
    }

    /// The combat rules on the creature.
    pub(crate) fn of(&self, id: ObjectId) -> &[CombatQuirk] {
        self.quirks.get(&id).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn has(&self, id: ObjectId, wanted: impl Fn(&CombatQuirk) -> bool) -> bool {
        self.quirks
            .get(&id)
            .is_some_and(|held| held.iter().any(wanted))
    }
}

/// The rule a combat `GameRule` of this file stands for in `scope`: the creatures, players and permanents it names now.
pub(crate) fn lower(scope: &Scope<'_>, wanted: &GameRule) -> Result<Rule, ResolveError> {
    let objects = |who: &Ref| crate::rules::lower_objects(scope, who);
    let (by, what, players, shroud) = match wanted {
        GameRule::MustBlockAttacker { who, attacker } => {
            // An attacker that is gone (a first target no longer legal) leaves nothing to block: a requirement of no one.
            let Some(attacker) = objects(attacker)?.into_iter().next() else {
                return Ok(Rule::MustBlock(Vec::new()));
            };
            return Ok(Rule::MustBlockAttacker {
                blockers: objects(who)?,
                attacker,
            });
        }
        GameRule::Combat { who, quirk } => {
            return Ok(Rule::Combat {
                quirk: quirk.clone(),
                creatures: objects(who)?,
            });
        }
        GameRule::IgnoreHexproof {
            by,
            what,
            players,
            shroud,
        } => (by, what, players, shroud),
        _ => return Err(ResolveError::Invalid("not a combat rule".into())),
    };
    let permanents = match what {
        Some(what) => crate::rules::lower_objects(scope, what)?,
        None => Vec::new(),
    };
    let players = match players {
        Some(players) => scope.players(players)?,
        None => Vec::new(),
    };
    Ok(Rule::IgnoreHexproof {
        by: scope.players(by)?,
        what: permanents,
        players,
        shroud: *shroud,
    })
}

/// Whether the attacker can be blocked by the blocker as though it did not have the landwalk ability `land` names (CR 702.14).
pub(crate) fn landwalk_ignored(
    state: &GameState,
    attacker: ObjectId,
    blocker: ObjectId,
    land: &Selector,
) -> bool {
    let quirks = &state.rules().quirks;
    quirks.has(attacker, |q| match q {
        CombatQuirk::IgnoreAllLandwalk => true,
        CombatQuirk::IgnoreLandwalk(ignored) => ignored == land,
        _ => false,
    }) || quirks.has(blocker, |q| matches!(q, CombatQuirk::BlockIgnoringLandwalk))
}

/// Whether a rule lets the blocker block the attacker as though it had reach: the attacker is one the rule's selector
/// picks, judged for the blocker's controller ("~ can block Dragons as though it had reach").
pub(crate) fn rmt6_blocks_as_though_reach(
    state: &GameState,
    attacker: ObjectId,
    blocker: ObjectId,
) -> bool {
    let (Some(held), Some(attacking)) = (state.object(blocker), state.object(attacker)) else {
        return false;
    };
    let controller = crate::characteristics::controller_of_object(state, held);
    let scope = Scope::announcing(state, controller, held.reference());
    state.rules().quirks.has(blocker, |quirk| match quirk {
        CombatQuirk::BlockAsThoughReach(attackers) => scope
            .selects(attackers, attacking.reference())
            .unwrap_or(false),
        _ => false,
    })
}

/// What a creature counts for when it is tapped to crew or saddle (CR 702.122): its power, or its toughness when a rule
/// says so, and the greater amounts rules add to it (`CombatQuirk::CrewPower` only to a crew cost); never below nothing. A crew cost (`crew`) counts its power as many
/// times as a rule says (`CombatQuirk::R122CrewStationTimes`).
pub(crate) fn tap_value(
    state: &GameState,
    id: ObjectId,
    power: i32,
    toughness: i32,
    crew: bool,
) -> u32 {
    let quirks = &state.rules().quirks;
    let by_toughness = quirks.has(id, |q| {
        matches!(q, CombatQuirk::TapPower(TapPowerAs::Toughness))
            || (crew && matches!(q, CombatQuirk::CrewPower(TapPowerAs::Toughness)))
    });
    let more: i64 = quirks.quirks.get(&id).map_or(0, |held| {
        held.iter()
            .map(|q| match q {
                CombatQuirk::TapPower(TapPowerAs::Plus(more)) => i64::from(*more),
                CombatQuirk::CrewPower(TapPowerAs::Plus(more)) if crew => i64::from(*more),
                _ => 0,
            })
            .sum()
    });
    let base = if by_toughness {
        i64::from(toughness)
    } else if crew {
        i64::from(power).saturating_mul(r122_power_times(state, id))
    } else {
        i64::from(power)
    };
    u32::try_from((base + more).max(0)).unwrap_or(u32::MAX)
}

/// Whether the creature may attack as though it did not have defender.
pub fn attacks_despite_defender(state: &GameState, id: ObjectId) -> bool {
    state
        .rules()
        .quirks
        .has(id, |q| matches!(q, CombatQuirk::AttackDespiteDefender))
}

/// Whether the creature may attack as though it had haste.
pub(crate) fn attacks_as_though_haste(state: &GameState, id: ObjectId) -> bool {
    state
        .rules()
        .quirks
        .has(id, |q| matches!(q, CombatQuirk::AttackAsThoughHaste))
}

/// Whether the creature may block as though it were untapped.
pub(crate) fn blocks_while_tapped(state: &GameState, id: ObjectId) -> bool {
    state
        .rules()
        .quirks
        .has(id, |q| matches!(q, CombatQuirk::BlockWhileTapped))
}

/// Whether the permanent's controller may choose not to untap it during their untap step (CR 502.3).
pub(crate) fn may_stay_tapped(state: &GameState, id: ObjectId) -> bool {
    state
        .rules()
        .quirks
        .has(id, |q| matches!(q, CombatQuirk::MayStayTapped))
}

/// Whether the creature assigns no combat damage (CR 510.1).
pub(crate) fn assigns_no_combat_damage(state: &GameState, id: ObjectId) -> bool {
    state
        .rules()
        .quirks
        .has(id, |q| matches!(q, CombatQuirk::AssignsNoCombatDamage))
}

/// Whether the creature's controller may have it assign combat damage as though it were not blocked (CR 510.1c).
pub(crate) fn assigns_as_unblocked(state: &GameState, id: ObjectId) -> bool {
    state
        .rules()
        .quirks
        .has(id, |q| matches!(q, CombatQuirk::AssignsAsUnblocked))
}

/// Whether a rule makes the creature assign combat damage equal to its toughness (CR 510.1a).
pub(crate) fn assigns_by_toughness(state: &GameState, id: ObjectId) -> bool {
    state
        .rules()
        .quirks
        .has(id, |q| matches!(q, CombatQuirk::AssignsByToughness))
}

/// How many times its power a creature counts for when it crews or stations (`CombatQuirk::R122CrewStationTimes`); 1 without one.
pub(crate) fn r122_power_times(state: &GameState, id: ObjectId) -> i64 {
    state.rules().quirks.quirks.get(&id).map_or(1, |held| {
        held.iter()
            .map(|q| match q {
                CombatQuirk::R122CrewStationTimes(times) => i64::from(*times),
                _ => 1,
            })
            .product()
    })
}

/// Whether the creature stations using its toughness rather than its power (CR 702.184a).
pub(crate) fn r6500_stations_by_toughness(state: &GameState, id: ObjectId) -> bool {
    state
        .rules()
        .quirks
        .has(id, |q| matches!(q, CombatQuirk::R6500StationsByToughness))
}

/// Whether the creature assigns combat damage as though its negative power were positive.
pub(crate) fn r377_assigns_as_positive(state: &GameState, id: ObjectId) -> bool {
    state
        .rules()
        .quirks
        .has(id, |q| matches!(q, CombatQuirk::AssignsAsThoughPositive))
}

/// Whether the creature can't attack unless another creature attacks too.
pub(crate) fn cant_attack_alone(state: &GameState, id: ObjectId) -> bool {
    state
        .rules()
        .quirks
        .has(id, |q| matches!(q, CombatQuirk::CantAttackAlone))
}

/// Whether the creature can't block unless another creature blocks too.
pub(crate) fn cant_block_alone(state: &GameState, id: ObjectId) -> bool {
    state
        .rules()
        .quirks
        .has(id, |q| matches!(q, CombatQuirk::CantBlockAlone))
}

/// How the attacker must be blocked, if a rule says it must be.
pub(crate) fn must_be_blocked(state: &GameState, attacker: ObjectId) -> Option<Blocking> {
    let held = state.rules().quirks.quirks.get(&attacker)?;
    held.iter()
        .filter_map(|quirk| match quirk {
            CombatQuirk::MustBeBlocked(how) => Some(*how),
            _ => None,
        })
        .max_by_key(|how| matches!(how, Blocking::Every))
}

/// The attackers the creature must block if able: those a Provoke names and those that must be blocked by every creature
/// able to.
pub(crate) fn provoked_attackers(state: &GameState, blocker: ObjectId) -> Vec<ObjectId> {
    state
        .rules()
        .quirks
        .provoked
        .iter()
        .filter(|(held, _)| *held == blocker)
        .map(|(_, attacker)| *attacker)
        .collect()
}

/// Whether a hexproof or shroud keyword of the permanent `holder` (or the player, for `Holder::Player`) does not keep the
/// spell or ability of `controller` from targeting it.
pub(crate) fn ignores_protection(
    state: &GameState,
    holder: Holder,
    keyword: &Keyword,
    controller: PlayerId,
) -> bool {
    let shroud = matches!(keyword, Keyword::Shroud);
    // Hexproof from a quality is a kind of hexproof (CR 702.11f).
    if !shroud && !matches!(keyword, Keyword::Hexproof | Keyword::HexproofFrom(_)) {
        return false;
    }
    state.rules().quirks.ignored.iter().any(|rule| {
        (!shroud || rule.shroud)
            && rule.by.contains(&controller)
            && match holder {
                Holder::Object(id) => rule.what.contains(&id),
                Holder::Player(id) => rule.players.contains(&id),
            }
    })
}

/// What a protection keyword belongs to.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Holder {
    /// A permanent.
    Object(ObjectId),
    /// A player.
    Player(PlayerId),
}

impl crate::decision::AttackOptions {
    /// Refuses a declaration whose only attacker can't attack alone.
    pub(crate) fn check_attack_alone(&self, attackers: &[ObjectId]) -> Result<(), IllegalAnswer> {
        match attackers {
            [only] if self.cant_alone.contains(only) => Err(IllegalAnswer::NotAlone("attacker")),
            _ => Ok(()),
        }
    }
}

impl BlockOptions {
    /// Refuses a declaration whose only blocker can't block alone.
    pub(crate) fn check_block_alone(
        &self,
        blocks: &[(ObjectId, ObjectId)],
    ) -> Result<(), IllegalAnswer> {
        let blockers = crate::w14c_block_capacity::w14c_distinct_blockers(blocks);
        match blockers.as_slice() {
            [only] if self.cant_alone.contains(only) => Err(IllegalAnswer::NotAlone("blocker")),
            _ => Ok(()),
        }
    }

    /// The attackers among `blockers` that something could still block: they are blocked by none in `blocks`, and a
    /// creature could be added to or moved into their block without leaving another requirement unmet.
    pub fn unmet_must_be_blocked(&self, blocks: &[(ObjectId, ObjectId)]) -> bool {
        self.must_be_blocked.iter().any(|attacker| {
            !blocks.iter().any(|(_, held)| held == attacker)
                && self
                    .blockers
                    .iter()
                    .any(|option| self.could_serve(option, *attacker, blocks))
        })
    }

    /// Whether `option` could block `attacker`, which nothing blocks, without breaking a rule or giving up a requirement
    /// of its own.
    pub(crate) fn could_serve(
        &self,
        option: &BlockerOption,
        attacker: ObjectId,
        blocks: &[(ObjectId, ObjectId)],
    ) -> bool {
        if !option.can_block.contains(&attacker) {
            return false;
        }
        let held = blocks
            .iter()
            .filter(|(blocker, at)| *at == attacker && *blocker != option.object)
            .count();
        if held >= self.limit_for(attacker) {
            return self.r509_takes_place(option, attacker, blocks);
        }
        let needed = self.needed_for(attacker);
        let busy: Vec<ObjectId> = blocks
            .iter()
            .filter(|(blocker, _)| *blocker == option.object)
            .map(|(_, held)| *held)
            .collect();
        if busy.is_empty() {
            let blocking = crate::w14c_block_capacity::w14c_distinct_blockers(blocks).len();
            if self.most.is_some_and(|most| blocking >= most) {
                return false;
            }
            // A creature that can't block alone serves only beside another blocker, one already declared or one more
            // that fits under the limit, and under the attacker's own limit when it blocks the same attacker.
            if self.cant_alone.contains(&option.object) {
                let partner = blocking > 0
                    || self.blockers.iter().any(|other| {
                        other.object != option.object
                            && other.can_block.iter().any(|held| {
                                let needed = self.needed_for(*held);
                                if *held == attacker {
                                    needed <= 2 && self.limit_for(attacker) >= 2
                                } else {
                                    needed <= 1
                                }
                            })
                    });
                if !partner
                    || self
                        .most
                        .is_some_and(|most| blocking + 2 > most && blocking == 0)
                {
                    return false;
                }
            }
            if !self.joined_by_enough(option.object, attacker, blocks) {
                return false;
            }
            let free = self
                .blockers
                .iter()
                .filter(|other| {
                    other.object != option.object
                        && other.can_block.contains(&attacker)
                        && !blocks.iter().any(|(held, _)| *held == other.object)
                })
                .count();
            // The creatures it takes to block the attacker must fit under the limit on the declaration too.
            let fits = self.most.is_none_or(|most| blocking + needed <= most);
            return fits && free + 1 >= needed;
        }
        // One that may block another attacker beside those it blocks gives nothing up.
        if self.has_room(option, attacker, blocks) {
            return true;
        }
        // Moving a creature that blocks only because it must, the only blocker of an attacker that must be blocked, one
        // of the two an attacker that must be blocked by two or more needs, or the only blocker of the kind an attacker
        // must be blocked by trades one requirement for another.
        needed <= 1
            && !self.required.contains(&option.object)
            && busy.iter().all(|held| {
                let others = blocks
                    .iter()
                    .filter(|(blocker, at)| at == held && *blocker != option.object)
                    .count();
                let several = self.r6001_needed(*held);
                // Leaving must not strand the others short of the blockers the attacker needs either.
                (others == 0 || others >= self.needed_for(*held))
                    && (others > 0 || !self.must_be_blocked.contains(held))
                    && (several <= 1 || others >= several || others + 1 < several)
                    && !self.r5502_alone_of_kind(option.object, *held, blocks)
            })
    }

    /// Whether the join rules of `blocker` ("can't block unless a creature with greater power also blocks") leave it free to
    /// block `attacker`: enough of the creatures they count block already or could be declared beside it. No requirement
    /// is met by a declaration that breaks a restriction (CR 509.1c).
    fn joined_by_enough(
        &self,
        blocker: ObjectId,
        attacker: ObjectId,
        blocks: &[(ObjectId, ObjectId)],
    ) -> bool {
        let blocking = crate::w14c_block_capacity::w14c_distinct_blockers(blocks);
        // How many more creatures may block beside this one, in all and the same attacker.
        let room = self.most.map_or(usize::MAX, |most| {
            most.saturating_sub(blocking.len().saturating_add(1))
        });
        let held = blocks.iter().filter(|(_, at)| *at == attacker).count();
        let beside = self.limit_for(attacker).saturating_sub(held + 1);
        self.joins
            .iter()
            .filter(|rule| rule.object == blocker)
            .all(|rule| {
                let (declared, idle): (Vec<ObjectId>, Vec<ObjectId>) = rule
                    .among
                    .iter()
                    .copied()
                    .partition(|other| blocking.contains(other));
                let (mut elsewhere, mut same) = (0usize, 0usize);
                for other in idle {
                    let Some(other) = self.blockers.iter().find(|held| held.object == other) else {
                        continue;
                    };
                    // A creature with a join rule of its own is no sure partner.
                    if crate::r286_joins::r286_bound(&self.joins, other.object) {
                        continue;
                    }
                    let alone = |at: &ObjectId| *at != attacker && self.needed_for(*at) <= 1;
                    if other.can_block.iter().any(alone) {
                        elsewhere += 1;
                    } else if other.can_block.contains(&attacker) {
                        same += 1;
                    }
                }
                let more = (elsewhere + same.min(beside)).min(room);
                declared.len() + more >= usize::try_from(rule.at_least).unwrap_or(usize::MAX)
            })
    }

    /// Whether `option`, which blocks nothing, could take the place of a creature that blocks `attacker` though no rule
    /// makes it, `attacker` having as many blockers as it may: the declaration with the one for the other breaks no
    /// restriction (CR 509.1c).
    fn r509_takes_place(
        &self,
        option: &BlockerOption,
        attacker: ObjectId,
        blocks: &[(ObjectId, ObjectId)],
    ) -> bool {
        if blocks.iter().any(|(blocker, _)| *blocker == option.object) {
            return false;
        }
        blocks
            .iter()
            .filter(|(blocker, at)| *at == attacker && !self.required.contains(blocker))
            .any(|given_up| {
                let swapped: Vec<(ObjectId, ObjectId)> = blocks
                    .iter()
                    .map(|pair| {
                        if pair == given_up {
                            (option.object, attacker)
                        } else {
                            *pair
                        }
                    })
                    .collect();
                crate::combat::r509_check_restrictions(self, &swapped).is_ok()
            })
    }

    /// Adds to `blocks` a creature for each attacker that must be blocked and has none, if one is free.
    pub(crate) fn serve_must_be_blocked(&self, blocks: &mut Vec<(ObjectId, ObjectId)>) {
        for attacker in &self.must_be_blocked {
            if blocks.iter().any(|(_, held)| held == attacker) {
                continue;
            }
            let free = self.blockers.iter().find(|option| {
                option.can_block.contains(attacker) && self.has_room(option, *attacker, blocks)
            });
            if let Some(option) = free {
                blocks.push((option.object, *attacker));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a creature a rule makes block an attacker (Provoke, "all creatures able to block it") is offered that attacker
    //! and is required to block it, an attacker that must be blocked is blocked by some creature unless every creature that
    //! could is busy with a requirement of its own, no rule leaves the declaration without a legal answer and the default
    //! answer is always legal, a creature that can't attack or block alone is never declared alone, a creature attacks
    //! despite defender and blocks while tapped when a rule says so, and a hexproof or shroud permanent or player is
    //! targetable by the players a rule names.
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use mtg_cards::modify::GameRule;
    use mtg_cards::refs::Ref;
    use mtg_core::card::CardType;
    use mtg_core::ids::EffectId;
    use rstest::rstest;

    use super::*;
    use crate::combat::{
        AttackTarget, attack_options, block_options, check_attackers, check_blockers,
    };
    use crate::effects::Duration;
    use crate::events::Event;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::resolve::Scope;
    use crate::rules::{RuleEffect, lower_rule};
    use crate::turn::Step;

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    fn keyworded(name: &str, keyword: Keyword) -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new(name)
                .with_type(CardType::Creature)
                .with_power_toughness(2, 2)
                .with_rules(Ability::Keyword(keyword)),
        )
    }

    fn id(game: &GameState, name: &str) -> ObjectId {
        game.objects()
            .find(|o| o.card().name == name)
            .map(crate::object::GameObject::id)
            .unwrap()
    }

    fn name_of(game: &GameState, object: ObjectId) -> String {
        game.object(object).unwrap().card().name.clone()
    }

    /// Seat 0 controls `me`, seat 1 `foe`; seat 0 declares attackers.
    fn game_with(me: Vec<Arc<CardDefinition>>, foe: Vec<Arc<CardDefinition>>) -> GameState {
        let mut game = state(vec![vec![], vec![]], vec![me, foe]);
        game.turn.step = Step::DeclareAttackers;
        game
    }

    fn game() -> GameState {
        game_with(
            vec![creature("Wolf", 2, 2), creature("Fox", 1, 1)],
            vec![
                creature("Bear", 2, 2),
                creature("Cub", 1, 1),
                creature("Boar", 3, 3),
            ],
        )
    }

    fn rule(game: &mut GameState, rule: Rule) {
        let effect = RuleEffect {
            id: EffectId(game.next_effect),
            rule,
            duration: Duration::Forever,
            source: None,
            controller: ME,
            turn: 1,
        };
        let event = Event::RuleCreated {
            effect: effect.into(),
        };
        apply_event(game, &event).unwrap();
    }

    fn refs(game: &GameState, names: &[&str]) -> Vec<crate::object::ObjectRef> {
        names
            .iter()
            .map(|name| game.object(id(game, name)).unwrap().reference())
            .collect()
    }

    fn provoke(game: &mut GameState, blockers: &[&str], attacker: &str) {
        let wanted = Rule::MustBlockAttacker {
            blockers: refs(game, blockers),
            attacker: refs(game, &[attacker])[0],
        };
        rule(game, wanted);
    }

    fn quirk(game: &mut GameState, quirk: CombatQuirk, names: &[&str]) {
        let creatures = refs(game, names);
        rule(game, Rule::Combat { quirk, creatures });
    }

    fn tap(game: &mut GameState, name: &str) {
        let object = id(game, name);
        apply_event(game, &Event::PermanentTapped { object }).unwrap();
    }

    /// The named creatures of seat 0 attack seat 1, which declares blockers.
    fn attacked_by(game: &mut GameState, names: &[&str]) {
        let attackers = names
            .iter()
            .map(|name| (id(game, name), AttackTarget::Player(FOE)))
            .collect();
        let event = Event::AttackersDeclared {
            player: ME,
            attackers,
        };
        apply_event(game, &event).unwrap();
        game.turn.step = Step::DeclareBlockers;
    }

    fn attacked(game: &mut GameState) {
        attacked_by(game, &["Wolf", "Fox"]);
    }

    /// Every declaration the options offer, as "Blocker>Attacker" sets, with whether the check accepts it.
    fn declarations(game: &GameState) -> Vec<(BTreeSet<String>, bool)> {
        let options = block_options(game, FOE);
        let mut all: Vec<Vec<(ObjectId, ObjectId)>> = vec![Vec::new()];
        for option in &options.blockers {
            let mut next = Vec::new();
            for held in &all {
                next.push(held.clone());
                for attacker in &option.can_block {
                    let mut more = held.clone();
                    more.push((option.object, *attacker));
                    next.push(more);
                }
            }
            all = next;
        }
        all.into_iter()
            .map(|blocks| {
                let ok = check_blockers(&options, &blocks).is_ok();
                let words = blocks
                    .iter()
                    .map(|(b, a)| format!("{}>{}", name_of(game, *b), name_of(game, *a)))
                    .collect();
                (words, ok)
            })
            .collect()
    }

    fn legal(game: &GameState) -> Vec<BTreeSet<String>> {
        declarations(game)
            .into_iter()
            .filter_map(|(words, ok)| ok.then_some(words))
            .collect()
    }

    /// The default answer is legal, and some answer is.
    fn assert_playable(game: &GameState) {
        let options = block_options(game, FOE);
        let default = options.legal_blocks();
        assert_eq!(check_blockers(&options, &default), Ok(()), "{default:?}");
        assert_ne!(legal(game), Vec::<BTreeSet<String>>::new());
    }

    #[rstest]
    #[case::one(&["Bear"], "Wolf", &["Bear>Wolf"])]
    #[case::two(&["Bear", "Cub"], "Fox", &["Bear>Fox", "Cub>Fox"])]
    #[case::all_three(&["Bear", "Cub", "Boar"], "Wolf", &["Bear>Wolf", "Cub>Wolf", "Boar>Wolf"])]
    fn a_provoked_creature_blocks_the_attacker_and_every_legal_declaration_has_it(
        #[case] blockers: &[&str],
        #[case] attacker: &str,
        #[case] must: &[&str],
    ) {
        let mut game = game();
        attacked(&mut game);
        provoke(&mut game, blockers, attacker);
        assert_playable(&game);
        let all = legal(&game);
        assert!(
            all.iter()
                .all(|words| must.iter().all(|m| words.contains(*m)))
        );
        // The others stay free: a declaration with one more block is legal where a free creature remains.
        assert_eq!(
            all.iter().any(|words| words.len() > must.len()),
            blockers.len() < 3
        );
        assert_eq!(block_options(&game, FOE).required.len(), blockers.len());
    }

    #[test]
    fn a_provoked_creature_that_cannot_block_the_attacker_is_free() {
        let mut game = game();
        attacked(&mut game);
        provoke(&mut game, &["Bear"], "Wolf");
        tap(&mut game, "Bear");
        assert_eq!(block_options(&game, FOE).required, Vec::<ObjectId>::new());
        assert_playable(&game);
    }

    #[test]
    fn a_provoked_creature_is_offered_the_attacker_it_must_block_only() {
        let mut game = game();
        attacked(&mut game);
        provoke(&mut game, &["Bear"], "Wolf");
        let options = block_options(&game, FOE);
        let find = |name: &str| {
            options
                .blockers
                .iter()
                .find(|o| o.object == id(&game, name))
                .unwrap()
        };
        assert_eq!(find("Bear").can_block, [id(&game, "Wolf")]);
        assert_eq!(find("Cub").can_block.len(), 2);
    }

    /// Provoke, "must be blocked" and "can't block alone" together, whichever creatures they bind.
    #[rstest]
    #[case::alone_and_provoked(&["Bear"], &["Bear"], &[])]
    #[case::alone_and_must_be_blocked(&[], &["Bear", "Cub", "Boar"], &["Wolf"])]
    #[case::alone_provoked_and_must_be_blocked(&["Bear"], &["Bear"], &["Wolf", "Fox"])]
    #[case::two_provoked_one_alone(&["Bear", "Cub"], &["Cub"], &["Fox"])]
    #[case::all_alone(&["Bear", "Cub", "Boar"], &["Bear", "Cub", "Boar"], &["Wolf", "Fox"])]
    fn the_automatic_blocks_are_accepted_when_the_requirements_clash(
        #[case] provoked: &[&str],
        #[case] alone: &[&str],
        #[case] must_be_blocked: &[&str],
    ) {
        let mut game = game();
        attacked(&mut game);
        if !provoked.is_empty() {
            provoke(&mut game, provoked, "Wolf");
        }
        quirk(&mut game, CombatQuirk::CantBlockAlone, alone);
        if !must_be_blocked.is_empty() {
            quirk(
                &mut game,
                CombatQuirk::MustBeBlocked(Blocking::AtLeastOne),
                must_be_blocked,
            );
        }
        let options = block_options(&game, FOE);
        let chosen = options.legal_blocks();
        assert_eq!(check_blockers(&options, &chosen), Ok(()), "{chosen:?}");
        assert_playable(&game);
    }

    #[test]
    fn two_provoked_creatures_on_one_attacker_that_must_be_blocked_are_never_stuck() {
        let mut game = game();
        attacked(&mut game);
        provoke(&mut game, &["Bear", "Cub"], "Wolf");
        quirk(
            &mut game,
            CombatQuirk::MustBeBlocked(Blocking::AtLeastOne),
            &["Wolf"],
        );
        assert_playable(&game);
        let all = legal(&game);
        assert!(
            all.iter()
                .all(|w| w.contains("Bear>Wolf") && w.contains("Cub>Wolf"))
        );
    }

    #[test]
    fn provoke_with_a_menace_attacker_brings_a_free_creature() {
        let mut game = game_with(
            vec![keyworded("Brute", Keyword::Menace), creature("Fox", 1, 1)],
            vec![creature("Bear", 2, 2), creature("Cub", 1, 1)],
        );
        attacked_by(&mut game, &["Brute"]);
        provoke(&mut game, &["Bear"], "Brute");
        assert_playable(&game);
        assert_eq!(block_options(&game, FOE).required_blocks().len(), 2);
        tap(&mut game, "Cub");
        assert_eq!(
            block_options(&game, FOE).required,
            Vec::<ObjectId>::new(),
            "no second blocker: the attacker can't be blocked"
        );
        assert_playable(&game);
    }

    #[rstest]
    #[case::some(Blocking::AtLeastOne)]
    #[case::every(Blocking::Every)]
    fn an_attacker_that_must_be_blocked_is_blocked(#[case] how: Blocking) {
        let mut game = game();
        attacked(&mut game);
        quirk(&mut game, CombatQuirk::MustBeBlocked(how), &["Wolf"]);
        assert_playable(&game);
        let all = legal(&game);
        match how {
            Blocking::AtLeastOne => {
                assert!(all.iter().all(|w| w.iter().any(|b| b.ends_with(">Wolf"))));
                assert!(all.iter().any(|w| w.len() == 3));
            }
            Blocking::Every => assert!(all.iter().all(|w| {
                ["Bear>Wolf", "Cub>Wolf", "Boar>Wolf"]
                    .iter()
                    .all(|b| w.contains(*b))
            })),
        }
    }

    #[test]
    fn an_attacker_that_must_be_blocked_is_dropped_when_its_only_blocker_must_block_another() {
        let mut game = game_with(
            vec![creature("Wolf", 2, 2), creature("Fox", 1, 1)],
            vec![creature("Bear", 2, 2)],
        );
        attacked(&mut game);
        quirk(
            &mut game,
            CombatQuirk::MustBeBlocked(Blocking::AtLeastOne),
            &["Wolf"],
        );
        provoke(&mut game, &["Bear"], "Fox");
        assert_playable(&game);
        assert_eq!(
            block_options(&game, FOE).must_be_blocked,
            Vec::<ObjectId>::new()
        );
        assert_eq!(legal(&game), [["Bear>Fox".to_owned()].into()]);
    }

    #[test]
    fn two_attackers_that_must_be_blocked_by_one_creature_leave_one_unblocked() {
        let mut game = game_with(
            vec![creature("Wolf", 2, 2), creature("Fox", 1, 1)],
            vec![creature("Bear", 2, 2)],
        );
        attacked(&mut game);
        quirk(
            &mut game,
            CombatQuirk::MustBeBlocked(Blocking::AtLeastOne),
            &["Wolf", "Fox"],
        );
        assert_playable(&game);
        let all = legal(&game);
        assert_eq!(all.len(), 2, "{all:?}");
        assert!(all.iter().all(|words| words.len() == 1));
    }

    #[rstest]
    #[case::alone(&[("Bear", "Wolf")], false)]
    #[case::with_another(&[("Bear", "Wolf"), ("Cub", "Fox")], true)]
    #[case::the_other_alone(&[("Cub", "Fox")], true)]
    #[case::nothing(&[], true)]
    fn a_creature_that_cant_block_alone_is_never_the_only_blocker(
        #[case] declared: &[(&str, &str)],
        #[case] ok: bool,
    ) {
        let mut game = game();
        attacked(&mut game);
        quirk(&mut game, CombatQuirk::CantBlockAlone, &["Bear"]);
        let options = block_options(&game, FOE);
        let blocks: Vec<(ObjectId, ObjectId)> = declared
            .iter()
            .map(|(b, a)| (id(&game, b), id(&game, a)))
            .collect();
        assert_eq!(check_blockers(&options, &blocks).is_ok(), ok);
    }

    #[test]
    fn a_creature_that_cant_block_alone_is_not_forced_by_a_requirement() {
        let mut game = game_with(vec![creature("Wolf", 2, 2)], vec![creature("Bear", 2, 2)]);
        attacked_by(&mut game, &["Wolf"]);
        quirk(&mut game, CombatQuirk::CantBlockAlone, &["Bear"]);
        provoke(&mut game, &["Bear"], "Wolf");
        assert_eq!(block_options(&game, FOE).required, Vec::<ObjectId>::new());
        assert_playable(&game);
    }

    #[rstest]
    #[case::alone(&["Wolf"], false)]
    #[case::with_another(&["Wolf", "Fox"], true)]
    #[case::the_other_alone(&["Fox"], true)]
    #[case::none(&[], true)]
    fn a_creature_that_cant_attack_alone_is_never_the_only_attacker(
        #[case] declared: &[&str],
        #[case] ok: bool,
    ) {
        let mut game = game();
        quirk(&mut game, CombatQuirk::CantAttackAlone, &["Wolf"]);
        let options = attack_options(&game, ME);
        let ids: Vec<ObjectId> = declared.iter().map(|name| id(&game, name)).collect();
        let answer: Vec<(ObjectId, AttackTarget)> = ids
            .iter()
            .map(|o| (*o, AttackTarget::Player(FOE)))
            .collect();
        assert_eq!(check_attackers(&options, &answer).is_ok(), ok);
    }

    #[test]
    fn a_creature_that_cant_attack_alone_and_must_attack_is_not_forced_to() {
        let mut game = game();
        quirk(&mut game, CombatQuirk::CantAttackAlone, &["Wolf"]);
        let wolf = refs(&game, &["Wolf"]);
        rule(&mut game, Rule::MustAttack(wolf));
        assert_eq!(attack_options(&game, ME).required, Vec::<ObjectId>::new());
        assert_eq!(attack_options(&game, ME).required_attack(), Vec::new());
    }

    #[rstest]
    #[case::without_the_rule(false)]
    #[case::with_the_rule(true)]
    fn a_creature_with_defender_attacks_when_a_rule_says_so(#[case] ruled: bool) {
        let mut game = game_with(
            vec![keyworded("Wall", Keyword::Defender), creature("Fox", 1, 1)],
            vec![creature("Bear", 2, 2)],
        );
        if ruled {
            quirk(&mut game, CombatQuirk::AttackDespiteDefender, &["Wall"]);
        }
        let wall = id(&game, "Wall");
        let options = attack_options(&game, ME);
        assert_eq!(options.attackers.iter().any(|a| a.object == wall), ruled);
    }

    #[rstest]
    #[case::without_the_rule(false)]
    #[case::with_the_rule(true)]
    fn a_tapped_creature_blocks_when_a_rule_says_so(#[case] ruled: bool) {
        let mut game = game();
        attacked(&mut game);
        tap(&mut game, "Bear");
        if ruled {
            quirk(&mut game, CombatQuirk::BlockWhileTapped, &["Bear"]);
        }
        let bear = id(&game, "Bear");
        let options = block_options(&game, FOE);
        assert_eq!(options.blockers.iter().any(|o| o.object == bear), ruled);
    }

    #[rstest]
    #[case::hexproof_ignored(Keyword::Hexproof, false, ME, false)]
    #[case::shroud_kept(Keyword::Shroud, false, ME, true)]
    #[case::shroud_ignored_when_named(Keyword::Shroud, true, ME, false)]
    fn a_rule_lets_its_players_target_through_hexproof_and_shroud(
        #[case] keyword: Keyword,
        #[case] shroud: bool,
        #[case] by: PlayerId,
        #[case] protected: bool,
    ) {
        let mut game = game_with(
            vec![creature("Wolf", 2, 2)],
            vec![keyworded("Shade", keyword)],
        );
        let shade = id(&game, "Shade");
        let what = refs(&game, &["Shade"]);
        let wanted = Rule::IgnoreHexproof {
            by: vec![ME],
            what,
            players: vec![FOE],
            shroud,
        };
        rule(&mut game, wanted);
        let source = id(&game, "Wolf");
        assert_eq!(
            crate::keywords::protects(&game, shade, source, by, None),
            protected
        );
    }

    #[test]
    fn a_rule_for_other_players_leaves_hexproof_alone() {
        let mut game = game_with(
            vec![creature("Wolf", 2, 2)],
            vec![keyworded("Shade", Keyword::Hexproof)],
        );
        let shade = id(&game, "Shade");
        let what = refs(&game, &["Shade"]);
        let wanted = Rule::IgnoreHexproof {
            by: vec![FOE],
            what,
            players: Vec::new(),
            shroud: false,
        };
        rule(&mut game, wanted);
        let source = id(&game, "Wolf");
        assert!(crate::keywords::protects(&game, shade, source, ME, None));
    }

    #[test]
    fn a_player_with_hexproof_is_targetable_through_a_rule() {
        let mut game = game();
        let wanted = Rule::PlayersHave {
            who: vec![FOE],
            keyword: Keyword::Hexproof,
        };
        rule(&mut game, wanted);
        assert!(crate::keywords::protects_player(&game, FOE, ME));
        let wanted = Rule::IgnoreHexproof {
            by: vec![ME],
            what: Vec::new(),
            players: vec![FOE],
            shroud: false,
        };
        rule(&mut game, wanted);
        assert!(!crate::keywords::protects_player(&game, FOE, ME));
    }

    #[rstest]
    #[case::cant_attack_alone(CombatQuirk::CantAttackAlone)]
    #[case::must_be_blocked(CombatQuirk::MustBeBlocked(Blocking::Every))]
    #[case::block_tapped(CombatQuirk::BlockWhileTapped)]
    fn the_data_of_a_rule_names_the_creatures_it_is_about(#[case] quirk: CombatQuirk) {
        let game = game();
        let wolf = game.object(id(&game, "Wolf")).unwrap().reference();
        let scope = Scope::announcing(&game, ME, wolf);
        let wanted = GameRule::Combat {
            who: Ref::This,
            quirk: quirk.clone(),
        };
        let lowered = lower_rule(&scope, &wanted).unwrap();
        assert_eq!(
            lowered,
            Rule::Combat {
                quirk,
                creatures: vec![wolf]
            }
        );
    }

    #[test]
    fn the_data_of_provoke_names_the_creatures_and_the_attacker() {
        let game = game();
        let wolf = game.object(id(&game, "Wolf")).unwrap().reference();
        let scope = Scope::announcing(&game, ME, wolf);
        let wanted = GameRule::MustBlockAttacker {
            who: Ref::This,
            attacker: Ref::This,
        };
        assert_eq!(
            lower_rule(&scope, &wanted).unwrap(),
            Rule::MustBlockAttacker {
                blockers: vec![wolf],
                attacker: wolf
            }
        );
    }

    #[test]
    fn a_block_of_an_attacker_that_is_gone_requires_nothing() {
        let game = game();
        let wolf = game.object(id(&game, "Wolf")).unwrap().reference();
        let scope = Scope::announcing(&game, ME, wolf);
        let wanted = GameRule::MustBlockAttacker {
            who: Ref::This,
            attacker: Ref::Target(0),
        };
        assert_eq!(
            lower_rule(&scope, &wanted).unwrap(),
            Rule::MustBlock(Vec::new())
        );
    }
}
