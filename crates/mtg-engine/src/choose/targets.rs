//! `ChooseTargets`: who and what a target specification may name, the decision that picks them, and the
//! recheck on resolution that uses the same rule (CR 115, 608.2b).

use std::borrow::Cow;

use mtg_cards::refs::{
    AbilityKind, Bounds, Pred, Ref, Selector, TargetSet, TargetSpec, Targetable,
};
use mtg_cards::value::{Amount, CastWay, Cmp, StatKind};
use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use super::in_turn::{Chain, List, Read, Search, apart_from, reads_of};
use super::{Choice, Choices, Target};
use crate::abilities::Cause;
use crate::answers::Outcome;
use crate::error::{EngineError, IllegalAnswer};
use crate::events::Event;
use crate::keywords;
use crate::object::{GameObject, ObjectRef};
use crate::resolve::{ResolveError, Scope};
use crate::snapshot::Snapshot;
use crate::state::GameState;
use crate::wording;
use crate::zones::Zone;

/// `spec` before X is chosen, without what depends on it: a comparison with X is left out, since some X may allow what
/// the rest of it allows. The announcement asks the real question once X is known.
fn before_x(spec: &TargetSpec) -> TargetSpec {
    TargetSpec {
        what: without_x(&spec.what),
        // An exact count of X is not known yet: some X has as many targets as it asks.
        bounds: if reads_x_count(spec) {
            Bounds::up_to(None)
        } else {
            spec.bounds.clone()
        },
        ..spec.clone()
    }
}

/// The most lists of targets [`unmet_in_turn`] works out before it takes the specifications for met.
const LISTS: usize = 1 << 11;
/// The most targets it tries.
const TRIED: usize = 1 << 16;

/// The first of `specs` that no choice of the targets before it can meet, `x` being the X announced, if it is (CR 601.2c):
/// one with too few legal targets, or one that asks for another target, or one that shares something with an earlier
/// target, where none is left ("target creature onto another target creature" with one creature to target).
pub(crate) fn unmet_in_turn(
    state: &GameState,
    source: ObjectId,
    controller: PlayerId,
    specs: &[TargetSpec],
    cause: Option<&Cause>,
    x: Option<u32>,
    by: Option<AbilityKind>,
) -> Option<usize> {
    let relaxed: Vec<TargetSpec>;
    let specs = if x.is_some() {
        specs
    } else {
        relaxed = specs.iter().map(before_x).collect();
        &relaxed
    };
    let options = |spec: &TargetSpec, index: usize, earlier: Option<&[Vec<Target>]>| {
        options_for(
            state,
            source,
            controller,
            index,
            spec,
            false,
            cause,
            x,
            None,
            &[],
            None,
            earlier,
            by,
        )
    };
    let unmet = |index: &usize| {
        let told = specs
            .get(*index)
            .and_then(|spec| can_be_met(state, source, controller, spec, cause, x, by));
        let listed =
            || (specs.get(*index)).is_some_and(|spec| options(spec, *index, None).is_some());
        debug_assert!(told.is_none_or(|met| met == listed()), "{specs:?}");
        !told.unwrap_or_else(listed)
    };
    if let Some(alone) = (0..specs.len()).find(unmet) {
        return Some(alone);
    }
    let last = specs
        .iter()
        .rposition(|spec| !earlier_read(spec).is_empty())?;
    let apart: Vec<TargetSpec> = specs.iter().map(without_apart).collect();
    let chain = InTurn {
        state,
        specs,
        list: |earlier: &[Vec<Target>], index: usize| {
            options(apart.get(index)?, index, Some(earlier))
        },
    };
    Search::new(chain, last, LISTS, TRIED).dead_end(&mut Vec::new())
}

/// The specifications of one ability or mode, whose questions `list` makes.
struct InTurn<'a, F> {
    state: &'a GameState,
    specs: &'a [TargetSpec],
    list: F,
}

impl<F: Fn(&[Vec<Target>], usize) -> Option<TargetOptions>> Chain for InTurn<'_, F> {
    fn list(&self, earlier: &[Vec<Target>], index: usize) -> Option<List> {
        (self.list)(earlier, index).map(|options| List::of(options, false))
    }

    fn reads(&self, earlier: &[Vec<Target>], index: usize) -> Vec<Read> {
        reads_of(self.state, &self.specs[index], 0, earlier)
    }

    fn taken(&self, earlier: &[Vec<Target>], index: usize) -> Vec<Target> {
        apart_from(&self.specs[index], 0, earlier)
    }

    fn is_read(&self, index: usize) -> bool {
        (self.specs.iter()).any(|spec| earlier_read(spec).contains(&index))
    }

    fn is_open(&self, _: usize) -> bool {
        false
    }
}

/// The kind of ability that targets with `rules` (hexproof from activated and triggered abilities, CR 702.11d); `None`
/// for a spell or no ability.
pub(crate) fn r118_kind_of(rules: Option<&mtg_cards::ability::Ability>) -> Option<AbilityKind> {
    use mtg_cards::ability::Ability;
    match rules? {
        Ability::Activated { .. } | Ability::Loyalty { .. } => Some(AbilityKind::Activated),
        Ability::Triggered { .. } => Some(AbilityKind::Triggered),
        _ => None,
    }
}

/// Whether what `spec` may target depends on X: a comparison against X among its predicates.
pub(crate) fn reads_x(spec: &TargetSpec) -> bool {
    without_x(&spec.what) != spec.what || reads_x_count(spec)
}

/// Whether the targets of `specs`, asked as `source` is announced, depend on X: one of them [`reads_x`], or `source` is a
/// card being cast whose mana value, X included, decides what protection shuts it out of.
pub(crate) fn any_reads_x(state: &GameState, source: ObjectId, specs: &[TargetSpec]) -> bool {
    !specs.is_empty()
        && (specs.iter().any(reads_x) || keywords::protection::x_decides(state, source))
}

/// Whether how many targets `spec` takes depends on X: an exact count such as "X target creature cards".
fn reads_x_count(spec: &TargetSpec) -> bool {
    spec.bounds.min == Amount::X
}

/// Whether every one of `specs` can be met when the X announced is `x` (CR 601.2c): each has enough legal targets.
pub(crate) fn targets_met(
    state: &GameState,
    source: ObjectId,
    controller: PlayerId,
    specs: &[TargetSpec],
    cause: Option<&Cause>,
    x: Option<u32>,
    by: Option<AbilityKind>,
) -> bool {
    unmet_in_turn(state, source, controller, specs, cause, x, by).is_none()
}

/// `what` without the comparisons against X among its predicates.
fn without_x(what: &Targetable) -> Targetable {
    match what {
        Targetable::Object(selector) => Targetable::Object(Selector(
            selector
                .0
                .iter()
                .filter(|pred| !matches!(pred, Pred::Compare { to, .. } if crate::price::builds_on_x(to)))
                .cloned()
                .collect(),
        )),
        Targetable::Either(kinds) => Targetable::Either(kinds.iter().map(without_x).collect()),
        Targetable::Together { what, rule } => Targetable::Together {
            what: Box::new(without_x(what)),
            rule: rule.clone(),
        },
        Targetable::Another { what, earlier } => Targetable::Another {
            what: Box::new(without_x(what)),
            earlier: earlier.clone(),
        },
        Targetable::ChosenBy { who, what } => Targetable::ChosenBy {
            who: who.clone(),
            what: Box::new(without_x(what)),
        },
        Targetable::AtRandom(what) => Targetable::AtRandom(Box::new(without_x(what))),
        Targetable::R112OpponentChooses(what) => {
            Targetable::R112OpponentChooses(Box::new(without_x(what)))
        }
        other => other.clone(),
    }
}

/// The targets a player may choose for one target specification of a spell or ability being put on the stack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TargetOptions {
    /// The spell or ability.
    pub source: ObjectId,
    /// Which of its target specifications this is, from 0.
    pub spec: usize,
    /// Everything that may be chosen.
    pub legal: Vec<Target>,
    /// The fewest targets to choose.
    pub min: u32,
    /// The most targets to choose, never more than there are to choose from.
    pub max: u32,
    /// Whether the cast or activation may still be backed out of: nothing is logged until it is paid for.
    pub can_cancel: bool,
    /// What the specification asks for in the words of a card: "target creature you control".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<String>", optional))]
    pub wording: String,
    /// Whether the targets are for a triggered ability that goes on the stack, which cannot be backed out of: a player
    /// who chooses none removes it (CR 603.3d).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub triggered: bool,
    /// For targets chosen for each of several players, the player each legal target belongs to, in the order of `legal`:
    /// no two targets may belong to one player. Empty for any other specification.
    #[serde(default, skip_serializing_if = "crate::choose::none_listed")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<PlayerId>>", optional))]
    pub apart: Box<Vec<PlayerId>>,
    /// For a specification whose targets must share or differ in something, how; `None` for any other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub together: Option<Together>,
    /// For a specification whose targets' mana values may add up to at most a number, that number and the mana value
    /// of each legal target; `None` for any other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub total: Option<Total>,
    /// The legal objects the cost of the same spell or ability already takes and moves (sacrificed, exiled, returned):
    /// such a target is a new object by then and the spell or ability will not reach it (CR 400.7, 608.2b).
    #[serde(default, skip_serializing_if = "crate::choose::none_listed")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub paid: Box<Vec<ObjectId>>,
    /// For a specification of a mode of a modal spell or ability, the mode's index on the card and the specification's
    /// index among that mode's; `None` for any other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mode: Option<(u8, u8)>,
    /// For a specification whose targets share an amount (CR 601.2d), what is shared: the targets may be answered with
    /// their shares (`TargetChoice::Shares`), which is then the whole division. `None` for any other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub divide: Option<Box<SharedAmount>>,
    /// Whether choosing none keeps the target the spell or ability has: a new target for a copy, or for a spell whose
    /// targets another effect lets change.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub keeps: bool,
    /// Why fewer targets are offered than the card allows; `None` when nothing is left out for the cast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ce7_why: Option<Box<Ce7Fewer>>,
    /// What this specification may target but not now, because a later one of the same spell or ability would have no
    /// legal target beside it (CR 601.2c); no answer may name one.
    #[serde(default, skip_serializing_if = "crate::choose::none_listed")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BarredTarget>>", optional))]
    pub barred: Box<Vec<BarredTarget>>,
}

/// The targets of a later specification, offered with those asked for now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LaterTargets {
    /// What may be chosen.
    pub options: TargetOptions,
    /// The questions of the same answer, 0 the one asked now, whose targets it may not name again ("another target").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<u32>>", optional))]
    pub apart: Vec<u32>,
}

/// The targets one of the choices asked for leads to, offered with the choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ChoiceTargets {
    /// The answer that makes the choice: a mode or a way to cast.
    pub choice: crate::decision::Answer,
    /// The targets asked for once it is made.
    pub options: TargetOptions,
}

/// A target that cannot be chosen, because none would be left for a later target of the same spell or ability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BarredTarget {
    /// The target.
    pub target: Target,
    /// The later target that would have no legal choice, in the words of a card: "another target creature with the
    /// same controller".
    pub wants: String,
}

/// What one cost modifier adds once any of its targets is chosen ("spells that target this cost {2} more").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Ce8Tax {
    /// The mana it adds.
    pub mana: u32,
    /// The life it adds.
    pub life: u32,
    /// The legal targets that bring it, once for all of them together.
    pub on: Vec<Target>,
}

/// Why a spell or ability being put on the stack is offered fewer targets than its card allows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Ce7Fewer {
    /// The player can pay for this many targets at most.
    PaidFor(u8),
    /// Only with these targets can the spell be cast now.
    OnlyNow,
    /// The other targets add more to the cost than the player can pay.
    Ce8Taxed,
    /// Each target can be paid for, some of them together cannot: what they add may take this much.
    Ce8Capped {
        /// The most mana the taxes may add up to.
        mana: u32,
        /// The most life the taxes may add up to.
        life: u32,
        /// The taxes.
        taxes: Vec<Ce8Tax>,
    },
}

impl TargetOptions {
    /// Leaves out the legal targets `keep` refuses, and what is told of each of them beside it.
    pub(crate) fn retain(&mut self, keep: impl FnMut(&Target) -> bool) {
        fn cut<T>(list: &mut Vec<T>, kept: &[bool]) {
            if list.len() == kept.len() {
                let mut at = kept.iter();
                list.retain(|_| at.next().copied().unwrap_or(true));
            }
        }
        let kept: Vec<bool> = self.legal.iter().map(keep).collect();
        if kept.iter().all(|keep| *keep) {
            return;
        }
        cut(&mut self.legal, &kept);
        cut(&mut self.apart, &kept);
        if let Some(together) = &mut self.together {
            cut(&mut together.keys, &kept);
        }
        if let Some(total) = &mut self.total {
            cut(&mut total.values, &kept);
        }
    }

    /// Whether the legal target at `at` can be one of as many as must be chosen, by the rule that binds them together.
    pub(crate) fn joins_a_set(&self, at: usize) -> bool {
        let least = usize::try_from(self.min).unwrap_or(usize::MAX);
        if least < 2 {
            return true;
        }
        if let Some(Together { alike, keys, bits }) = &self.together
            && let Some(key) = keys.get(at)
        {
            let joined = if *bits {
                let with = |bit: u32| {
                    keys.iter()
                        .filter(|other| (**other >> bit) & 1 == 1)
                        .count()
                };
                (0..u64::BITS).any(|bit| (key >> bit) & 1 == 1 && with(bit) >= least)
            } else if *alike {
                keys.iter().filter(|other| *other == key).count() >= least
            } else {
                keys.iter().collect::<std::collections::BTreeSet<_>>().len() >= least
            };
            if !joined {
                return false;
            }
        }
        let Some(Total { most, values }) = &self.total else {
            return true;
        };
        let Some(own) = values.get(at) else {
            return true;
        };
        let mut others: Vec<i64> = (values.iter().enumerate())
            .filter(|(other, _)| *other != at)
            .map(|(_, value)| i64::from(*value))
            .collect();
        others.sort_unstable();
        let least_sum: i64 = others.iter().take(least - 1).sum();
        i64::from(*own) + least_sum <= i64::from(*most)
    }

    /// Whether what `targets` add to the cost can be paid for together.
    pub fn ce8_pays_for(&self, targets: &[Target]) -> bool {
        let Some(Ce7Fewer::Ce8Capped { mana, life, taxes }) = self.ce7_why.as_deref() else {
            return true;
        };
        let (mut more, mut lost) = (0u32, 0u32);
        for tax in taxes {
            if tax.on.iter().any(|target| targets.contains(target)) {
                more = more.saturating_add(tax.mana);
                lost = lost.saturating_add(tax.life);
            }
        }
        more <= *mana && lost <= *life
    }
}

/// An amount the targets of one specification share, each at least one (CR 601.2d).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SharedAmount {
    /// The amount; all of it is given out, unless `up_to`.
    pub total: u32,
    /// What is divided in the words of a card ("Divide 3 damage among the targets.").
    pub text: String,
    /// Whether less than the whole amount may be given out ("distribute up to three +1/+1 counters").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub up_to: bool,
    /// The least share that destroys each legal target, in the order of `legal`, with what it is now; `None` for a player
    /// and one that a share of this size cannot destroy. Empty when no damage is divided.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Option<u32>>>", optional))]
    pub lethal: Vec<Option<u32>>,
}

/// A target specification in the words of a card: "target creature you control", "any target".
pub fn spec_words(spec: &TargetSpec) -> String {
    crate::wording::spec(spec)
}

/// A most for the mana values of the chosen targets added up ("with total mana value 3 or less").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Total {
    /// The most the values (mana values or powers) may add up to.
    pub most: u32,
    /// The value of each legal target, in the order of `legal`; a power below zero takes from the total (the Slaughter
    /// the Strong ruling).
    pub values: Vec<i32>,
}

/// How the targets chosen for one specification relate: a key per legal target, in the order of `legal`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Together {
    /// Whether every target must have the same key; else no two may.
    pub alike: bool,
    /// The key of each legal target: its controller (owner, outside the battlefield), name or mana value.
    pub keys: Vec<u64>,
    /// Whether a key is a set of bits, of which the chosen targets must have one in common (their creature types), so
    /// that two alike with a third need not be alike with each other.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub bits: bool,
}

impl TargetOptions {
    /// The targets a chooser may take any of together: the first legal target of each player when no two may belong to
    /// one player, else every legal target.
    pub fn c10_dice_choosable(&self) -> &[Target] {
        if self.apart.is_empty() && self.together.is_none() {
            return &self.legal;
        }
        let each = usize::try_from(self.max).unwrap_or(usize::MAX);
        self.legal.get(..each).unwrap_or(&self.legal)
    }
}

/// The answer to a target decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum TargetChoice {
    /// These targets, each once, between `min` and `max` of them, all among the legal ones.
    Targets(Vec<Target>),
    /// These targets with the share of each, for a specification that divides an amount (`divide`): the same targets as
    /// with `Targets`, at least one for each and all of the amount in sum.
    Shares(Vec<(Target, u32)>),
    /// Back out of the cast or activation (when `can_cancel`).
    Cancel,
    /// No target for a triggered ability, which is then removed instead of going on the stack (when `triggered`): the
    /// table's answer for a seat whose time ran out (`Engine::apply_late`), refused from a player, who has a legal target.
    Remove,
}

/// Whether the targets must be controlled by the opponent who chooses them ("target creature of an opponent's choice they
/// control").
pub(crate) fn of_the_chooser(what: &Targetable) -> bool {
    matches!(what, Targetable::Object(selector) if selector.0.contains(&Pred::ControlledBy(Ref::Chooser)))
}

/// `what` with no word on who controls it, when that is the player choosing.
fn without_chooser(what: &Targetable) -> Targetable {
    match what {
        Targetable::Object(selector) => Targetable::Object(Selector(
            selector
                .0
                .iter()
                .filter(|pred| **pred != Pred::ControlledBy(Ref::Chooser))
                .cloned()
                .collect(),
        )),
        other => other.clone(),
    }
}

/// The player who controls the object `target`; none for a player.
pub(crate) fn controls(state: &GameState, target: Target) -> Option<PlayerId> {
    target
        .object()
        .and_then(|object| crate::characteristics::controller_of(state, object.id))
}

fn candidates(scope: &Scope<'_>, what: &Targetable) -> Result<Vec<Target>, ResolveError> {
    let state = scope.state;
    let players = || state.alive_players().map(Target::Player);
    Ok(match what {
        Targetable::AnyTarget => players()
            .chain(
                state
                    .zone(Zone::Battlefield)
                    .iter()
                    .filter_map(|id| state.object(*id))
                    .filter(|o| scope.can_be_dealt_damage(o.reference()))
                    .map(|o| Target::Object(o.reference())),
            )
            .collect(),
        Targetable::Player => players().collect(),
        Targetable::Opponent => players()
            .filter(|t| {
                t.player()
                    .is_some_and(|p| scope.state.is_opponent(scope.controller, p))
            })
            .collect(),
        // The players the reference names now, in seat order: those still in the game.
        Targetable::PlayerAmong(among) | Targetable::Clread23AsChosen(among) => {
            let named = scope.refs(among)?;
            players().filter(|t| named.contains(t)).collect()
        }
        Targetable::Object(selector) => scope
            .matching(selector)?
            .into_iter()
            .map(Target::Object)
            .collect(),
        Targetable::PerPlayer { players, what } => scope
            .matching(&Targetable::c10_dice_per_player_objects(players, what))?
            .into_iter()
            .map(Target::Object)
            .collect(),
        // "They control" is any opponent until one is picked, and again as the target is rechecked.
        Targetable::R112OpponentChooses(what) if of_the_chooser(what) => {
            let mut all = candidates(scope, &without_chooser(what))?;
            all.retain(|target| {
                controls(state, *target)
                    .is_some_and(|player| state.is_opponent(scope.controller, player))
            });
            all
        }
        Targetable::Together { what, .. }
        | Targetable::ChosenBy { what, .. }
        | Targetable::R112OpponentChooses(what)
        | Targetable::AtRandom(what) => candidates(scope, what)?,
        Targetable::Another { what, earlier } => {
            let mut taken = Vec::new();
            for index in earlier {
                taken.extend(scope.refs(&Ref::Target(*index)).unwrap_or_default());
            }
            let mut all = candidates(scope, what)?;
            all.retain(|target| !taken.contains(target));
            all
        }
        Targetable::Either(kinds) => {
            let mut all = Vec::new();
            for kind in kinds {
                all.extend(candidates(scope, kind)?);
            }
            all
        }
    })
}

/// Everything `spec` lets a spell or ability of `source`, controlled by `controller`, target right now.
///
/// One rule serves both choosing and the recheck on resolution (CR 608.2b): a target is still legal when it
/// is still in this list. An object that changed zones is a new object, so it is not. A selector the engine
/// cannot evaluate matches nothing, so the spell is not offered. A target its keywords protect from `controller`
/// (hexproof) is left out, so a recheck on resolution drops it too.
pub fn legal_targets(
    state: &GameState,
    spec: &TargetSpec,
    source: ObjectId,
    controller: PlayerId,
) -> Vec<Target> {
    legal_for(state, spec, source, controller, None, None, None, &[], None)
}

/// What a target of the specification is rechecked against on resolution (CR 608.2b): the specification itself, or any
/// player where the choice alone asked for more (`Targetable::Clread23AsChosen`).
pub(crate) fn clread23_rechecked(spec: &TargetSpec) -> Cow<'_, TargetSpec> {
    match &spec.what {
        Targetable::Clread23AsChosen(_) => Cow::Owned(TargetSpec {
            what: Targetable::Player,
            ..spec.clone()
        }),
        _ => Cow::Borrowed(spec),
    }
}

/// The specification without "controlled by the same player as target N" where that target is gone: a target it was
/// chosen with stays legal, for only what has changed about itself makes it illegal (CR 608.2b).
pub(crate) fn clj3_without_departed<'a>(
    state: &GameState,
    spec: &'a TargetSpec,
    earlier: &[Vec<Target>],
) -> Cow<'a, TargetSpec> {
    let of_departed = |pred: &Pred| {
        let Pred::ControlledBy(Ref::ControllerOf(of)) = pred else {
            return false;
        };
        let Ref::Target(index) = &**of else {
            return false;
        };
        earlier.get(usize::from(*index)).is_some_and(|set| {
            set.iter().filter_map(|target| target.object()).any(|then| {
                state
                    .object(then.id)
                    .is_none_or(|now| now.reference() != then)
            })
        })
    };
    let Targetable::Object(selector) = &spec.what else {
        return Cow::Borrowed(spec);
    };
    if !selector.0.iter().any(of_departed) {
        return Cow::Borrowed(spec);
    }
    let mut kept = selector.clone();
    kept.0.retain(|pred| !of_departed(pred));
    Cow::Owned(TargetSpec {
        what: Targetable::Object(kept),
        ..spec.clone()
    })
}

/// [`legal_targets`] for an ability that triggered: what it triggered on is what "that player" in the specification
/// names. `x` is the X announced, which a filter may read, and `modes_by` who chose the modes (`Ref::ModesChooser`).
// Every argument is a different thing the legal targets depend on.
#[allow(clippy::too_many_arguments)]
pub(crate) fn legal_for(
    state: &GameState,
    spec: &TargetSpec,
    source: ObjectId,
    controller: PlayerId,
    cause: Option<&Cause>,
    x: Option<u32>,
    modes_by: Option<PlayerId>,
    earlier: &[Vec<Target>],
    by: Option<AbilityKind>,
) -> Vec<Target> {
    let source = state.object(source).map_or(
        ObjectRef {
            id: source,
            counter: 0,
        },
        GameObject::reference,
    );
    legal_from(
        state,
        spec,
        source,
        &[],
        controller,
        cause,
        x,
        modes_by,
        earlier,
        by,
    )
}

/// [`legal_for`] for a source named by its reference, with the snapshots that say how objects were when they have gone:
/// a resolving ability reads the source it came from as it was (CR 608.2h), which protection from a colour needs.
/// `earlier` are the targets chosen for the specifications before this one (of its mode), which a filter reads as
/// `Target(0)` onwards (CR 601.2c: "another target creature that player controls").
// Every argument is a different thing the legal targets depend on.
#[allow(clippy::too_many_arguments)]
pub(crate) fn legal_from(
    state: &GameState,
    spec: &TargetSpec,
    source: ObjectRef,
    known: &[&Snapshot],
    controller: PlayerId,
    cause: Option<&Cause>,
    x: Option<u32>,
    modes_by: Option<PlayerId>,
    earlier: &[Vec<Target>],
    by: Option<AbilityKind>,
) -> Vec<Target> {
    let mut legal = legal_up_to(
        state, spec, source, known, controller, cause, x, modes_by, earlier, by, None,
    );
    legal.sort_unstable();
    legal.dedup();
    legal
}

/// The legal targets of [`legal_from`] in no order, some twice; with `enough`, the first that many of a [`plain`]
/// specification.
#[allow(clippy::too_many_arguments)]
fn legal_up_to(
    state: &GameState,
    spec: &TargetSpec,
    source: ObjectRef,
    known: &[&Snapshot],
    controller: PlayerId,
    cause: Option<&Cause>,
    x: Option<u32>,
    modes_by: Option<PlayerId>,
    earlier: &[Vec<Target>],
    by: Option<AbilityKind>,
    enough: Option<usize>,
) -> Vec<Target> {
    let announced = Choices {
        x,
        modes_by: modes_by.and_then(|player| u8::try_from(player.index()).ok()),
        targets: earlier.to_vec(),
        ..Choices::default()
    };
    let mut scope = Scope::announcing(state, controller, source);
    scope.choices = &announced;
    scope.cause = cause;
    // A reflexive trigger reads what the payment before it took (`Ref::Paid`) and the names its targets name.
    let mut paid = crate::resolve::Bindings::default();
    if let Some(cause) = cause {
        paid.extend(cause.bound.iter().cloned());
        if !cause.r111_paid.is_empty() {
            paid.insert(
                crate::resolve::R5520_PAID.to_owned(),
                cause.r111_paid.clone(),
            );
        }
    }
    if !paid.is_empty() {
        scope.bindings = &paid;
    }
    scope.snapshots = cause
        .iter()
        .flat_map(|c| c.snapshots.iter())
        .chain(known.iter().copied())
        .collect();
    // A card named by no kind of ability is one whose cast is being announced, from wherever it lies.
    let cast_by = state
        .object(source.id)
        .filter(|card| {
            by.is_none()
                && card.counter() == source.counter
                && !matches!(
                    card.zone(),
                    crate::zones::Zone::Stack | crate::zones::Zone::Battlefield
                )
        })
        .map(|_| controller);
    let origin = keywords::Source {
        object: source,
        snapshots: &scope.snapshots,
        r6097_colorless: false,
        cast_by,
        cast_x: cast_by.and(x),
    };
    let forbidden = |target: Target| {
        crate::prohibit::forbidden(
            state,
            crate::prohibit::Doing::BeTargeted {
                target,
                by: source,
                cast_by,
            },
        )
    };
    // A spell is on the stack before its targets are chosen (CR 601.2a), so the card is no target in the zone it is cast
    // from: Regrowth cast from a graveyard finds every card there but itself.
    let mp5_itself = (cast_by.is_some() && cause.is_none()).then_some(source.id);
    let allowed = |target: &Target| match target {
        Target::Object(object) => {
            mp5_itself != Some(object.id)
                && !crate::w17b_statics::w17b_shielded_in_graveyard(state, object.id)
                && !forbidden(Target::Object(*object))
                && !r377_walls_shut_out(state, &spec.what, object.id)
                && (!crate::attach::r3034_aura_spell(state, source.id)
                    || !crate::characteristics::r3034_cant_be_enchanted(state, object.id))
                && !keywords::protects(state, object.id, source.id, controller, by)
                && !keywords::protected_from(state, keywords::Holder::Object(object.id), origin)
        }
        Target::Player(player) => {
            !keywords::protects_player(state, *player, controller)
                && !crate::spirits::shielded(state, *player, controller)
                && !keywords::hexproof::ep23_player_hexproof_from(
                    state, *player, source.id, controller,
                )
                && !forbidden(Target::Player(*player))
                && !keywords::protected_from(state, keywords::Holder::Player(*player), origin)
        }
    };
    if let Some(enough) = enough {
        return first_of(&scope, &spec.what, enough, allowed);
    }
    let mut legal = candidates(&scope, &spec.what).unwrap_or_default();
    legal.retain(allowed);
    legal
}

/// The first `enough` of the [`candidates`] of a [`plain`] specification that `allowed` lets through.
fn first_of(
    scope: &Scope<'_>,
    what: &Targetable,
    enough: usize,
    allowed: impl Fn(&Target) -> bool,
) -> Vec<Target> {
    let state = scope.state;
    let dealt = |object: ObjectRef| scope.can_be_dealt_damage(object);
    let on_the_table = || {
        let here = state.zone(Zone::Battlefield).iter();
        here.filter_map(|id| state.object(*id))
            .map(GameObject::reference)
    };
    match what {
        Targetable::AnyTarget => state
            .alive_players()
            .map(Target::Player)
            .chain(on_the_table().filter(|o| dealt(*o)).map(Target::Object))
            .filter(allowed)
            .take(enough)
            .collect(),
        Targetable::Object(selector) => scope
            .each_matching(selector)
            .map(Target::Object)
            .filter(allowed)
            .take(enough)
            .collect(),
        _ => Vec::new(),
    }
}

/// Whether what `spec` may target and how many it takes is told by each object alone, so [`first_of`] finds whether it can
/// be met: any target, or objects by predicates that name no other object and can always be judged.
fn plain(spec: &TargetSpec) -> bool {
    fn judged(pred: &Pred) -> bool {
        match pred {
            Pred::Type(_)
            | Pred::Supertype(_)
            | Pred::Subtype(_)
            | Pred::Color(_)
            | Pred::Colorless
            | Pred::Token
            | Pred::Commander
            | Pred::Spell
            | Pred::Other
            | Pred::Tapped
            | Pred::Untapped
            | Pred::In(_)
            | Pred::HasKeyword(_)
            | Pred::ControlledBy(Ref::You)
            | Pred::OwnedBy(Ref::You) => true,
            Pred::Not(inner) => judged(inner),
            Pred::AnyOf(any) => any.iter().all(judged),
            _ => false,
        }
    }
    let told = match &spec.what {
        Targetable::AnyTarget => true,
        Targetable::Object(selector) => selector.0.iter().all(judged),
        _ => false,
    };
    told && matches!(spec.bounds.min, Amount::Fixed(_))
        && matches!(spec.bounds.max, None | Some(Amount::Fixed(_)))
}

/// Whether the specification `spec` of an ability can be met whatever was chosen before it: what [`options_for`] says,
/// without the list of every legal target; `None` where the first few do not tell ([`plain`]).
fn can_be_met(
    state: &GameState,
    source: ObjectId,
    controller: PlayerId,
    spec: &TargetSpec,
    cause: Option<&Cause>,
    x: Option<u32>,
    by: Option<AbilityKind>,
) -> Option<bool> {
    if !plain(spec) {
        return None;
    }
    let fixed = |amount: &Amount| match most_divided(amount) {
        Amount::Fixed(n) => u32::try_from(*n).unwrap_or(0),
        _ => u32::MAX,
    };
    let most = [&spec.bounds.max, &spec.divide]
        .into_iter()
        .flatten()
        .map(fixed)
        .min()
        .unwrap_or(u32::MAX);
    let enough = usize::try_from(fixed(&spec.bounds.min).min(most)).unwrap_or(usize::MAX);
    if enough == 0 {
        return Some(true);
    }
    let from = state.object(source).map_or(
        ObjectRef {
            id: source,
            counter: 0,
        },
        GameObject::reference,
    );
    let found = legal_up_to(
        state,
        spec,
        from,
        &[],
        controller,
        cause,
        x,
        None,
        &[],
        by,
        Some(enough),
    );
    Some(found.len() == enough)
}

/// Whether a rule keeps an object from being the target of a spec that can target only Walls.
fn r377_walls_shut_out(state: &GameState, what: &Targetable, object: ObjectId) -> bool {
    r377_walls_only(what)
        && crate::prohibit::forbidden(
            state,
            crate::prohibit::Doing::BeTargetedByWallsOnly { object },
        )
}

/// Whether a specification can target only Walls: each kind of object it allows is a Wall.
fn r377_walls_only(what: &Targetable) -> bool {
    match what {
        Targetable::Object(selector) => selector
            .0
            .iter()
            .any(|pred| matches!(pred, Pred::Subtype(subtype) if subtype.0 == "Wall")),
        Targetable::Either(kinds) => !kinds.is_empty() && kinds.iter().all(r377_walls_only),
        Targetable::Together { what, .. } => r377_walls_only(what),
        _ => false,
    }
}

/// Whether `target` is among the legal targets of `spec`.
pub fn is_legal(
    state: &GameState,
    spec: &TargetSpec,
    target: Target,
    source: ObjectId,
    controller: PlayerId,
) -> bool {
    legal_targets(state, spec, source, controller).contains(&target)
}

/// The decision for the specification `index`, or `None` when it cannot be met: fewer legal targets than its minimum.
/// `earlier` are the targets of the specifications before it (of its mode); `None` while they are not chosen yet, when
/// what reads them is left out of the specification, since some choice of them may allow what the rest allows.
// Every argument is a different thing the legal targets depend on; the callers each have them all.
#[allow(clippy::too_many_arguments)]
pub(crate) fn options_for(
    state: &GameState,
    source: ObjectId,
    controller: PlayerId,
    index: usize,
    spec: &TargetSpec,
    can_cancel: bool,
    cause: Option<&Cause>,
    x: Option<u32>,
    modes_by: Option<PlayerId>,
    paid: &[usize],
    way: Option<CastWay>,
    earlier: Option<&[Vec<Target>]>,
    by: Option<AbilityKind>,
) -> Option<TargetOptions> {
    let relaxed;
    let spec = if earlier.is_some() {
        spec
    } else {
        relaxed = TargetSpec {
            what: without_earlier_reads(&spec.what),
            ..spec.clone()
        };
        &relaxed
    };
    let legal = legal_for(
        state,
        spec,
        source,
        controller,
        cause,
        x,
        modes_by,
        earlier.unwrap_or(&[]),
        by,
    );
    let available = u32::try_from(legal.len()).unwrap_or(u32::MAX);
    let (legal, apart) = c10_dice_first_of_each(&legal, c10_dice_apart(state, spec, &legal));
    let (legal, together, available) = group_together(state, spec, legal, available);
    let amount_of = |amount: &Amount| -> Option<u32> {
        if let Amount::Fixed(n) = amount {
            return Some(u32::try_from(*n).unwrap_or(0));
        }
        let announced = Choices {
            x,
            modes_by: modes_by.and_then(|player| u8::try_from(player.index()).ok()),
            // "up to X target cards, where X is the number of permanents target opponent controls"
            targets: earlier.unwrap_or(&[]).to_vec(),
            optional_costs: paid.to_vec(),
            way,
            ..Choices::default()
        };
        // A trigger's bounds may be its count ("up to X target creatures, where X is the number of cards milled").
        let mut scope = Scope::of_source(state, controller, source, cause);
        scope.choices = &announced;
        Some(u32::try_from(scope.amount(amount).ok()?).unwrap_or(0))
    };
    let max = match &spec.bounds.max {
        None => u32::MAX,
        Some(amount) => amount_of(amount)?,
    };
    // Every target of a divided amount gets at least one (CR 601.2d), so there are never more targets than the amount.
    let max = match spec.divide.as_ref().map(most_divided) {
        Some(Amount::Fixed(n)) => max.min(u32::try_from(*n).unwrap_or(0)),
        _ => max,
    };
    // A specification whose most is zero asks for nothing, whatever its least is (a target only a promised gift adds).
    let min = amount_of(&spec.bounds.min)?.min(max);
    let (min, max) = c10_dice_per_player_bounds(&apart, min, max);
    let (legal, total, available) = match &spec.what {
        Targetable::Together {
            rule: TargetSet::TotalManaValueAtMost(most),
            ..
        } => totalled(state, legal, amount_of(most)?, min, rmt1_mana_value)?,
        Targetable::Together {
            rule: TargetSet::TotalPowerAtMost(most),
            ..
        } => totalled(state, legal, amount_of(most)?, min, rmt1_power)?,
        _ => (legal, None, available),
    };
    if available < min {
        return None;
    }
    Some(TargetOptions {
        source,
        spec: index,
        legal,
        min,
        max: max.min(available),
        can_cancel,
        wording: wording::spec(spec),
        triggered: false,
        apart: Box::new(apart),
        together,
        total,
        paid: Box::default(),
        mode: None,
        divide: None,
        keeps: false,
        ce7_why: None,
        barred: Box::default(),
    })
}

/// The legal targets of a specification whose values may add up to at most `most`, without those over it beside every
/// value below zero, with the value of each and how many can be chosen together; `None` when not even the `min` smallest
/// fit.
fn totalled(
    state: &GameState,
    legal: Vec<Target>,
    most: u32,
    min: u32,
    stat: fn(&GameState, ObjectId) -> i32,
) -> Option<(Vec<Target>, Option<Total>, u32)> {
    let value = |target: &Target| target.object().map_or(0, |object| stat(state, object.id));
    let below: i64 = legal
        .iter()
        .map(|target| i64::from(value(target).min(0)))
        .sum();
    let (legal, values): (Vec<Target>, Vec<i32>) = legal
        .into_iter()
        .map(|target| (target, value(&target)))
        .filter(|(_, value)| i64::from(*value) + below <= i64::from(most))
        .unzip();
    let mut sorted = values.clone();
    sorted.sort_unstable();
    let mut sum = 0i64;
    let mut together = 0u32;
    for value in sorted {
        sum += i64::from(value);
        if sum > i64::from(most) {
            break;
        }
        together += 1;
    }
    if together < min {
        return None;
    }
    Some((legal, Some(Total { most, values }), together))
}

/// The mana value of the object, 0 when it is gone.
fn rmt1_mana_value(state: &GameState, id: ObjectId) -> i32 {
    state.object(id).map_or(0, |object| {
        i32::try_from(object.mana_value()).unwrap_or(i32::MAX)
    })
}

/// The power of the object as it is now (a card outside the battlefield has its printed power), 0 when it has none.
fn rmt1_power(state: &GameState, id: ObjectId) -> i32 {
    crate::characteristics::characteristics(state, id)
        .and_then(|chars| chars.power)
        .unwrap_or(0)
}

/// The total the targets of a specification keep to, for new targets of one on the stack (CR 115.7e): `legal` cut to
/// those that can be part of a choice of `count`, with the value of each. `None` when `count` of them never fit, and no
/// total for a specification without one. `most` counts the amount of the specification.
pub(crate) fn ce6_kept_total(
    state: &GameState,
    spec: &TargetSpec,
    legal: Vec<Target>,
    count: usize,
    most: impl Fn(&Amount) -> Option<u32>,
) -> Option<(Vec<Target>, Option<Total>)> {
    let (amount, stat): (_, fn(&GameState, ObjectId) -> i32) = match &spec.what {
        Targetable::Together {
            rule: TargetSet::TotalManaValueAtMost(amount),
            ..
        } => (amount, rmt1_mana_value),
        Targetable::Together {
            rule: TargetSet::TotalPowerAtMost(amount),
            ..
        } => (amount, rmt1_power),
        _ => return Some((legal, None)),
    };
    let min = u32::try_from(count).unwrap_or(u32::MAX);
    totalled(state, legal, most(amount)?, min, stat).map(|(legal, total, _)| (legal, total))
}

/// The power of a creature as a key, negative values kept apart from positive ones.
fn r4709_power_key(state: &GameState, id: ObjectId) -> u64 {
    let power = crate::characteristics::characteristics(state, id)
        .and_then(|chars| chars.power)
        .unwrap_or(0);
    u64::from_ne_bytes(i64::from(power).to_ne_bytes())
}

/// The colors of an object as a key: each color one bit.
fn r6008_colors_key(state: &GameState, id: ObjectId) -> u64 {
    crate::characteristics::characteristics(state, id).map_or(0, |chars| {
        chars
            .colors
            .iter()
            .fold(0, |key, color| key | (1 << (color as u64)))
    })
}

/// The toughness of a creature as a key, negative values kept apart from positive ones.
fn r377_toughness_key(state: &GameState, id: ObjectId) -> u64 {
    let toughness = crate::characteristics::characteristics(state, id)
        .and_then(|chars| chars.toughness)
        .unwrap_or(0);
    u64::from_ne_bytes(i64::from(toughness).to_ne_bytes())
}

/// The targets chosen before `spec`, by the place of their specification, that say what it may target.
pub(crate) fn earlier_read(spec: &TargetSpec) -> Vec<usize> {
    fn collect(what: &Targetable, found: &mut Vec<usize>) {
        match what {
            Targetable::Object(selector) => {
                for pred in &selector.0 {
                    earlier_targets(pred, found);
                }
            }
            Targetable::Either(kinds) => kinds.iter().for_each(|kind| collect(kind, found)),
            Targetable::Another { what, earlier } => {
                found.extend(earlier.iter().map(|index| usize::from(*index)));
                collect(what, found);
            }
            Targetable::Together { what, .. }
            | Targetable::ChosenBy { what, .. }
            | Targetable::AtRandom(what)
            | Targetable::R112OpponentChooses(what) => collect(what, found),
            _ => {}
        }
    }
    let mut found = Vec::new();
    collect(&spec.what, &mut found);
    found
}

/// What a specification reads of a target chosen before it, besides that it is another one ([`is_apart`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ReadOf {
    /// Nothing.
    Nothing,
    /// Who controls it.
    Controller,
    /// Which one it is.
    Itself,
}

/// What `spec` reads of the target of the specification at `earlier`.
pub(crate) fn read_of(spec: &TargetSpec, earlier: usize) -> ReadOf {
    fn of_pred(pred: &Pred, earlier: usize) -> ReadOf {
        let here = |by: &Ref| matches!(by, Ref::Target(index) if usize::from(*index) == earlier);
        match pred {
            Pred::ControlledBy(Ref::ControllerOf(by)) if here(by) => ReadOf::Controller,
            _ if names_apart(pred) => ReadOf::Nothing,
            _ => {
                let mut found = Vec::new();
                earlier_targets(pred, &mut found);
                if found.contains(&earlier) {
                    ReadOf::Itself
                } else {
                    ReadOf::Nothing
                }
            }
        }
    }
    fn of_kind(what: &Targetable, earlier: usize) -> ReadOf {
        match what {
            Targetable::Object(selector) => (selector.0.iter())
                .map(|pred| of_pred(pred, earlier))
                .max()
                .unwrap_or(ReadOf::Nothing),
            Targetable::Another { what, .. } => of_kind(what, earlier),
            _ => ReadOf::Itself,
        }
    }
    if earlier_read(spec).contains(&earlier) {
        of_kind(&spec.what, earlier)
    } else {
        ReadOf::Nothing
    }
}

/// Whether the predicate says "another target" than an earlier one.
fn names_apart(pred: &Pred) -> bool {
    matches!(pred, Pred::Not(inner) if matches!(&**inner, Pred::Is(Ref::Target(_))))
}

/// `spec` without what makes its target another one than those before it ([`is_apart`]).
pub(crate) fn without_apart(spec: &TargetSpec) -> TargetSpec {
    fn kind_without_apart(what: &Targetable) -> Targetable {
        match what {
            Targetable::Another { what, .. } => kind_without_apart(what),
            Targetable::Object(selector) => {
                let kept = selector.0.iter().filter(|pred| !names_apart(pred));
                Targetable::Object(Selector(kept.cloned().collect()))
            }
            other => other.clone(),
        }
    }
    TargetSpec {
        what: kind_without_apart(&spec.what),
        ..spec.clone()
    }
}

/// The earlier targets the predicate is about, by the place of their specification, added to `found`.
fn earlier_targets(pred: &Pred, found: &mut Vec<usize>) {
    fn of(by: &Ref, found: &mut Vec<usize>) {
        match by {
            Ref::Target(index) => found.push(usize::from(*index)),
            Ref::ControllerOf(inner)
            | Ref::OwnerOf(inner)
            | Ref::OrController(inner)
            | Ref::OpponentsOf(inner)
            | Ref::Departed(inner) => of(inner, found),
            _ => {}
        }
    }
    let mut counted = |amount: &Amount| {
        if let Amount::Stat { of: by, .. } = amount {
            of(by, found);
        }
    };
    match pred {
        Pred::Compare { to, .. } => counted(to),
        Pred::Test { left, right, .. } => {
            counted(left);
            counted(right);
        }
        Pred::ControlledBy(by)
        | Pred::OwnedBy(by)
        | Pred::Is(by)
        | Pred::SharesType(by)
        | Pred::SharesTypeOf { with: by, .. }
        | Pred::SharesSubtype(by)
        | Pred::SharesLandType(by)
        | Pred::SharesName(by)
        | Pred::SharesColor(by)
        | Pred::SharesManaValue(by)
        | Pred::AttachedTo(by)
        | Pred::BlockedThisTurnBy(by)
        | Pred::Ce6BlockedThisCombatBy(by)
        | Pred::Ce6PlayedBy(by)
        | Pred::BlockedBy(by)
        | Pred::Blocks(by) => of(by, found),
        Pred::Not(inner) => earlier_targets(inner, found),
        Pred::AnyOf(either) | Pred::R117AllOf(either) => {
            for pred in either {
                earlier_targets(pred, found);
            }
        }
        _ => {}
    }
}

/// Whether `spec` asks for another target than the one of the specification `earlier`.
pub(crate) fn is_apart(spec: &TargetSpec, earlier: usize) -> bool {
    fn kind_is_apart(what: &Targetable, earlier: usize) -> bool {
        let named = |index: &u8| usize::from(*index) == earlier;
        match what {
            Targetable::Another {
                what,
                earlier: from,
            } => from.iter().any(named) || kind_is_apart(what, earlier),
            Targetable::Object(selector) => selector.0.iter().any(|pred| {
                matches!(pred, Pred::Not(inner)
                    if matches!(&**inner, Pred::Is(Ref::Target(index)) if named(index)))
            }),
            _ => false,
        }
    }
    kind_is_apart(&spec.what, earlier)
}

/// Whether the predicate is about an earlier target.
fn reads_earlier(pred: &Pred) -> bool {
    let mut found = Vec::new();
    earlier_targets(pred, &mut found);
    !found.is_empty()
}

/// What `spec` asks for in the words of a card, with how it hangs on the targets before it: "another target creature
/// with the same controller".
pub(crate) fn wanted_words(spec: &TargetSpec) -> String {
    let mut words = spec_words(spec);
    let mut kinds = vec![&spec.what];
    let mut preds: Vec<&Pred> = Vec::new();
    while let Some(kind) = kinds.pop() {
        match kind {
            Targetable::Object(selector) => preds.extend(&selector.0),
            Targetable::Either(either) => kinds.extend(either),
            Targetable::Another { what, .. }
            | Targetable::Together { what, .. }
            | Targetable::ChosenBy { what, .. }
            | Targetable::AtRandom(what)
            | Targetable::R112OpponentChooses(what) => kinds.push(what),
            _ => {}
        }
    }
    let another = |pred: &&&Pred| matches!(pred, Pred::Not(inner) if matches!(**inner, Pred::Is(Ref::Target(_))));
    if preds.iter().any(|pred| another(&pred)) && !words.contains("other ") {
        words = match words.strip_prefix("target ") {
            Some(rest) => format!("another target {rest}"),
            None => words.replacen("target", "other target", 1),
        };
    }
    let tie = (preds.iter())
        .filter(|pred| !another(pred) && reads_earlier(pred))
        .map(|pred| tie_words(pred))
        .next();
    words + tie.unwrap_or_default()
}

/// One more target of `spec` beside one chosen for it, in the words of a card: "another target creature controlled by the
/// same player".
pub(crate) fn one_more_words(spec: &TargetSpec) -> String {
    let words = spec_words(&TargetSpec {
        bounds: Bounds::exactly(&Amount::Fixed(1)),
        ..spec.clone()
    });
    match words.strip_prefix("target ") {
        Some(rest) => format!("another target {rest}"),
        None => words,
    }
}

/// How a target hangs on an earlier one through `pred`, after its noun.
fn tie_words(pred: &Pred) -> &'static str {
    match pred {
        Pred::ControlledBy(Ref::ControllerOf(_)) => " with the same controller",
        Pred::ControlledBy(Ref::OpponentsOf(_)) => " an opponent of that player controls",
        Pred::ControlledBy(_) => " that player controls",
        Pred::OwnedBy(Ref::ControllerOf(_)) => " its controller owns",
        Pred::OwnedBy(_) => " that player owns",
        Pred::SharesType(_) | Pred::SharesTypeOf { .. } => " that shares a card type with it",
        Pred::SharesSubtype(_) => " that shares a creature type with it",
        Pred::SharesName(_) => " with the same name",
        Pred::SharesColor(_) => " that shares a color with it",
        Pred::SharesManaValue(_) => " with the same mana value",
        Pred::AttachedTo(_) => " attached to it",
        Pred::BlockedThisTurnBy(_) | Pred::Ce6BlockedThisCombatBy(_) => " it blocked",
        Pred::Not(inner) if matches!(**inner, Pred::SharesSubtype(_)) => {
            " that shares no creature type with it"
        }
        Pred::Test {
            op: Cmp::Le, right, ..
        } => match right {
            Amount::Stat {
                stat: StatKind::Power,
                ..
            } => " with no more power than it",
            Amount::Stat {
                stat: StatKind::ManaValue,
                ..
            } => " with no greater mana value than it",
            _ => " that goes with it",
        },
        _ => " that goes with it",
    }
}

/// Without what reads the targets of earlier specifications, for a check made before they are chosen: a predicate
/// about an earlier target, and "another" around a kind.
fn without_earlier_reads(what: &Targetable) -> Targetable {
    match what {
        Targetable::Object(selector) => Targetable::Object(Selector(
            selector
                .0
                .iter()
                .filter(|pred| !reads_earlier(pred))
                .cloned()
                .collect(),
        )),
        Targetable::Either(kinds) => {
            Targetable::Either(kinds.iter().map(without_earlier_reads).collect())
        }
        Targetable::Together { what, rule } => Targetable::Together {
            what: Box::new(without_earlier_reads(what)),
            rule: rule.clone(),
        },
        Targetable::Another { what, .. } => without_earlier_reads(what),
        Targetable::ChosenBy { who, what } => Targetable::ChosenBy {
            who: who.clone(),
            what: Box::new(without_earlier_reads(what)),
        },
        Targetable::AtRandom(what) => Targetable::AtRandom(Box::new(without_earlier_reads(what))),
        Targetable::R112OpponentChooses(what) => {
            Targetable::R112OpponentChooses(Box::new(without_earlier_reads(what)))
        }
        other => other.clone(),
    }
}

/// Leaves out of `legal` the objects an earlier specification took, when `spec` says "another target": a `Not` of an
/// `Is` of an earlier `Target` among its predicates (CR 115.3). The selector alone cannot tell, as the targets are
/// chosen one specification after the other.
pub(crate) fn without_earlier(spec: &TargetSpec, chosen: &[Vec<Target>], legal: &mut Vec<Target>) {
    let Targetable::Object(selector) = &spec.what else {
        return;
    };
    for pred in &selector.0 {
        if let Pred::Not(inner) = pred
            && let Pred::Is(Ref::Target(earlier)) = &**inner
            && let Some(taken) = chosen.get(usize::from(*earlier))
        {
            legal.retain(|target| !taken.contains(target));
        }
    }
}

/// Whether the specification asks for any choice at all: a specification that allows no targets, or has none
/// to offer and needs none, is passed over.
pub(crate) fn asks(options: &TargetOptions) -> bool {
    options.max > 0 && !options.legal.is_empty()
}

/// Checks the answer against the options it answers. While a cast or activation is being announced the targets are
/// kept for it; otherwise they are the new targets of a copy and are logged as the chooser's answer.
pub(crate) fn answer(
    player: PlayerId,
    options: &TargetOptions,
    choice: TargetChoice,
    announcing: bool,
) -> Result<Outcome, EngineError> {
    let (targets, shares) = match choice {
        TargetChoice::Cancel if options.can_cancel => return Ok(Outcome::CancelCast),
        TargetChoice::Cancel => return Err(IllegalAnswer::NotOffered("cancel").into()),
        TargetChoice::Remove if options.triggered => return Ok(Outcome::DropTrigger),
        TargetChoice::Remove => return Err(IllegalAnswer::NotOffered("remove").into()),
        TargetChoice::Targets(targets) => (targets, None),
        TargetChoice::Shares(shares) if announcing => {
            let amount = options
                .divide
                .as_ref()
                .ok_or(IllegalAnswer::NotOffered("shares"))?;
            check_shares(&shares, amount)?;
            (
                shares.iter().map(|(target, _)| *target).collect(),
                Some(shares),
            )
        }
        TargetChoice::Shares(_) => return Err(IllegalAnswer::NotOffered("shares").into()),
    };
    for (at, target) in targets.iter().enumerate() {
        if targets[..at].contains(target) {
            return Err(IllegalAnswer::Duplicate("target").into());
        }
        if !options.legal.contains(target) {
            return Err(IllegalAnswer::NotOffered("target").into());
        }
    }
    c10_dice_check_apart(options, &targets)?;
    check_together(options, &targets)?;
    check_total(options, &targets)?;
    ce8_check_taxes(options, &targets)?;
    let count = u32::try_from(targets.len()).unwrap_or(u32::MAX);
    let wanted = if count < options.min {
        Some(options.min)
    } else if count > options.max {
        Some(options.max)
    } else {
        None
    };
    if let Some(expected) = wanted {
        return Err(IllegalAnswer::WrongCount {
            expected: usize::try_from(expected).unwrap_or(usize::MAX),
            got: targets.len(),
        }
        .into());
    }
    if let Some(shares) = shares {
        return Ok(Outcome::Shares(shares));
    }
    if announcing {
        return Ok(Outcome::Targets(targets));
    }
    Ok(Outcome::Events(vec![Event::ChoiceMade {
        player,
        choice: Choice::Targets(targets),
    }]))
}

/// The amount itself, or the most of one that may be divided in part.
fn most_divided(amount: &Amount) -> &Amount {
    match amount {
        Amount::DividedUpTo(most) => most,
        all => all,
    }
}

/// Checks that every target gets at least one and the shares add up to the whole amount, or to less where that is
/// allowed; no target shares nothing.
fn check_shares(shares: &[(Target, u32)], amount: &SharedAmount) -> Result<(), IllegalAnswer> {
    if shares.iter().any(|(_, share)| *share == 0) {
        return Err(IllegalAnswer::NotOffered("share of nothing"));
    }
    let got = shares
        .iter()
        .fold(0u32, |sum, (_, share)| sum.saturating_add(*share));
    let fits = got == amount.total || (amount.up_to && got < amount.total);
    if !fits && !shares.is_empty() {
        return Err(IllegalAnswer::WrongTotal {
            expected: amount.total,
            got,
        });
    }
    Ok(())
}

/// The player each legal target of a `PerPlayer` specification belongs to: the controller of a permanent, the owner of a
/// card elsewhere. Empty for any other specification.
fn c10_dice_apart(state: &GameState, spec: &TargetSpec, legal: &[Target]) -> Vec<PlayerId> {
    if !matches!(spec.what, Targetable::PerPlayer { .. }) {
        return Vec::new();
    }
    legal
        .iter()
        .map(|target| match target {
            Target::Player(player) => *player,
            Target::Object(object) => state.object(object.id).map_or(PlayerId(0), |o| {
                if o.zone() == Zone::Battlefield {
                    crate::characteristics::controller_of_object(state, o)
                } else {
                    o.owner()
                }
            }),
        })
        .collect()
}

/// The legal targets with the first one of each player in front, in their order, and whose each is; unchanged when no
/// player is named. A chooser that takes the first `max` of them takes one of each player.
fn c10_dice_first_of_each(legal: &[Target], apart: Vec<PlayerId>) -> (Vec<Target>, Vec<PlayerId>) {
    if apart.is_empty() {
        return (legal.to_vec(), apart);
    }
    let mut seen = Vec::new();
    let (mut front, mut back) = (Vec::new(), Vec::new());
    for (target, player) in legal.iter().zip(&apart) {
        if seen.contains(player) {
            back.push((*target, *player));
        } else {
            seen.push(*player);
            front.push((*target, *player));
        }
    }
    front.extend(back);
    front.into_iter().unzip()
}

/// The bounds of a specification chosen for each of several players: at most one target of each player who has one,
/// and one of each when the specification asks for at least one.
fn c10_dice_per_player_bounds(apart: &[PlayerId], min: u32, max: u32) -> (u32, u32) {
    if apart.is_empty() {
        return (min, max);
    }
    let mut players = apart.to_vec();
    players.sort_unstable();
    players.dedup();
    let each = u32::try_from(players.len()).unwrap_or(u32::MAX);
    (
        if min > 0 { each } else { 0 },
        if max > 0 { each } else { 0 },
    )
}

/// The key `rule` reads from a legal target.
pub(crate) fn together_key(state: &GameState, rule: &TargetSet, target: &Target) -> u64 {
    match target {
        Target::Player(player) => player.get(),
        Target::Object(object) => object_key(state, rule, object.id),
    }
}

/// The key `rule` reads from an object; `u64::MAX` for one that is gone.
pub(crate) fn object_key(state: &GameState, rule: &TargetSet, id: ObjectId) -> u64 {
    let Some(object) = state.object(id) else {
        return u64::MAX;
    };
    match rule {
        TargetSet::SameController | TargetSet::DifferentControllers => {
            let who = if object.zone() == Zone::Battlefield {
                crate::characteristics::controller_of_object(state, object)
            } else {
                object.owner()
            };
            who.get()
        }
        TargetSet::DifferentNames => {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            std::hash::Hash::hash(&object.card().name, &mut hasher);
            std::hash::Hasher::finish(&hasher)
        }
        TargetSet::DifferentManaValues | TargetSet::TotalManaValueAtMost(_) => {
            u64::from(object.mana_value())
        }
        TargetSet::TotalPowerAtMost(_) => {
            u64::try_from(rmt1_power(state, object.id())).unwrap_or(0)
        }
        TargetSet::DifferentPowers => r4709_power_key(state, object.id()),
        TargetSet::DifferentColorSets => r6008_colors_key(state, object.id()),
        TargetSet::SameToughness => r377_toughness_key(state, object.id()),
        // Read for the whole list at once (`share_a_type`, `resolve::value::least_or_none`).
        TargetSet::SharedCreatureType
        | TargetSet::OneOfEachType(_)
        | TargetSet::AllOrNone
        | TargetSet::TotalPowerAtLeast(_)
        | TargetSet::CardTypesAtLeast(_) => 0,
    }
}

/// The most creature types a key tells apart: a number every client reads whole.
const KEYED_TYPES: usize = 52;

/// The legal targets that have a creature type, those of the commonest type in front, each with the types it has as the
/// bits of its key, and how many have that type (CR 601.2c: the type is chosen with the targets).
fn share_a_type(state: &GameState, legal: &[Target]) -> (Vec<Target>, Option<Together>, u32) {
    let typed: Vec<(Target, Vec<mtg_core::card::Subtype>, bool)> = legal
        .iter()
        .filter_map(|target| {
            let Target::Object(object) = target else {
                return None;
            };
            let (types, all) = crate::characteristics::creature_types(state, object.id);
            (all || !types.is_empty()).then_some((*target, types, all))
        })
        .collect();
    let mut sizes: Vec<(&mtg_core::card::Subtype, usize)> = Vec::new();
    for subtype in typed.iter().flat_map(|(_, types, _)| types) {
        match sizes.iter_mut().find(|(seen, _)| *seen == subtype) {
            Some(entry) => entry.1 += 1,
            None => sizes.push((subtype, 1)),
        }
    }
    sizes.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
    sizes.truncate(KEYED_TYPES);
    let every = (1u64 << sizes.len().max(1)) - 1;
    let key = |types: &[mtg_core::card::Subtype], all: bool| {
        if all {
            return every;
        }
        sizes
            .iter()
            .enumerate()
            .filter(|(_, (subtype, _))| types.contains(subtype))
            .fold(0, |key, (at, _)| key | 1 << at)
    };
    let keyed = typed
        .iter()
        .map(|(target, types, all)| (*target, key(types, *all)));
    let (front, back): (Vec<_>, Vec<_>) = keyed.partition(|(_, key)| key & 1 == 1);
    let count = u32::try_from(front.len()).unwrap_or(u32::MAX);
    let (legal, keys) = front.into_iter().chain(back).unzip();
    let together = Together {
        alike: true,
        keys,
        bits: true,
    };
    (legal, Some(together), count)
}

/// What the targets of one specification must have in common, asked again when new ones are chosen (CR 115.7e).
pub(crate) struct SetRules {
    /// The legal targets, the ones that may be chosen together in front.
    pub(crate) legal: Vec<Target>,
    /// `TargetOptions::apart`.
    pub(crate) apart: Vec<PlayerId>,
    /// `TargetOptions::together`.
    pub(crate) together: Option<Together>,
    /// How many can be chosen together.
    pub(crate) available: usize,
}

/// The rules `spec` has for its targets as a set, over the legal targets given.
pub(crate) fn set_rules(state: &GameState, spec: &TargetSpec, legal: &[Target]) -> SetRules {
    let (legal, apart) = c10_dice_first_of_each(legal, c10_dice_apart(state, spec, legal));
    let mut owners = apart.clone();
    owners.sort_unstable();
    owners.dedup();
    let available = if apart.is_empty() {
        legal.len()
    } else {
        owners.len()
    };
    let available = u32::try_from(available).unwrap_or(u32::MAX);
    let (legal, together, available) = group_together(state, spec, legal, available);
    SetRules {
        legal,
        apart,
        together,
        available: usize::try_from(available).unwrap_or(usize::MAX),
    }
}

/// The legal targets of a `Together` specification with the ones that can be chosen together in front (the largest
/// group sharing a key, or the first of each key), the keys in that order, and how many can be chosen together;
/// unchanged, and `available`, for any other specification.
fn group_together(
    state: &GameState,
    spec: &TargetSpec,
    legal: Vec<Target>,
    available: u32,
) -> (Vec<Target>, Option<Together>, u32) {
    let Targetable::Together { rule, .. } = &spec.what else {
        return (legal, None, available);
    };
    if matches!(
        rule,
        TargetSet::TotalManaValueAtMost(_) | TargetSet::TotalPowerAtMost(_)
    ) {
        return (legal, None, available);
    }
    if *rule == TargetSet::SharedCreatureType {
        return share_a_type(state, &legal);
    }
    let alike = matches!(rule, TargetSet::SameController | TargetSet::SameToughness);
    let keyed: Vec<(Target, u64)> = legal
        .iter()
        .map(|target| (*target, together_key(state, rule, target)))
        .collect();
    let mut sizes: Vec<(u64, usize)> = Vec::new();
    for (_, key) in &keyed {
        match sizes.iter_mut().find(|(seen, _)| seen == key) {
            Some(entry) => entry.1 += 1,
            None => sizes.push((*key, 1)),
        }
    }
    let (front, count) = if alike {
        let mut best: Option<(u64, usize)> = None;
        for entry in &sizes {
            if best.is_none_or(|top| entry.1 > top.1) {
                best = Some(*entry);
            }
        }
        let Some((best, size)) = best else {
            return (legal, None, 0);
        };
        let (mut front, back): (Vec<_>, Vec<_>) =
            keyed.into_iter().partition(|(_, key)| *key == best);
        front.extend(back);
        (front, size)
    } else {
        let mut taken = Vec::new();
        let (mut front, mut back) = (Vec::new(), Vec::new());
        for (target, key) in keyed {
            if taken.contains(&key) {
                back.push((target, key));
            } else {
                taken.push(key);
                front.push((target, key));
            }
        }
        let count = front.len();
        front.extend(back);
        (front, count)
    };
    let (legal, keys) = front.into_iter().unzip();
    (
        legal,
        Some(Together {
            alike,
            keys,
            bits: false,
        }),
        u32::try_from(count).unwrap_or(u32::MAX),
    )
}

/// Refuses targets that break the rule of a `Together` specification.
fn check_together(options: &TargetOptions, targets: &[Target]) -> Result<(), EngineError> {
    let Some(together) = &options.together else {
        return Ok(());
    };
    let mut seen: Vec<u64> = Vec::new();
    let mut common = u64::MAX;
    for target in targets {
        let Some(key) = options
            .legal
            .iter()
            .position(|legal| legal == target)
            .and_then(|at| together.keys.get(at))
        else {
            continue;
        };
        let clash = if together.bits {
            common &= key;
            common == 0 && targets.len() > 1
        } else if together.alike {
            seen.first().is_some_and(|first| first != key)
        } else {
            seen.contains(key)
        };
        if clash {
            return Err(IllegalAnswer::Duplicate("target that breaks the set rule").into());
        }
        seen.push(*key);
    }
    Ok(())
}

/// Refuses targets that cost more together than the player can pay (CR 601.2f).
fn ce8_check_taxes(options: &TargetOptions, targets: &[Target]) -> Result<(), EngineError> {
    if options.ce8_pays_for(targets) {
        return Ok(());
    }
    Err(IllegalAnswer::NotOffered("targets that cost more together than can be paid").into())
}

/// Refuses targets whose mana values add up to more than the options allow.
fn check_total(options: &TargetOptions, targets: &[Target]) -> Result<(), EngineError> {
    let Some(total) = &options.total else {
        return Ok(());
    };
    let sum: i64 = targets
        .iter()
        .filter_map(|target| options.legal.iter().position(|legal| legal == target))
        .filter_map(|at| total.values.get(at))
        .map(|value| i64::from(*value))
        .sum();
    if sum > i64::from(total.most) {
        return Err(IllegalAnswer::NotOffered("targets over the total mana value").into());
    }
    Ok(())
}

/// Refuses two targets of one player when the options say whose each is.
fn c10_dice_check_apart(options: &TargetOptions, targets: &[Target]) -> Result<(), EngineError> {
    let mut seen = Vec::new();
    for target in targets {
        let at = options.legal.iter().position(|legal| legal == target);
        if let Some(player) = at.and_then(|at| options.apart.get(at)) {
            if seen.contains(player) {
                return Err(IllegalAnswer::Duplicate("target of one player").into());
            }
            seen.push(*player);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Goal: what a specification lets a spell target is the same list for choosing and for the recheck: players and creatures, opponents, selectors, unions, never what has left the game or changed zones, and the answer to a target decision is accepted exactly when it is built from that list within the bounds.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_core::card::CardType;
    use mtg_core::ids::ObjectId;
    use rstest::rstest;

    use super::*;
    use crate::events::{Event, ZoneCause};
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::player::LossReason;

    fn relic() -> Arc<CardDefinition> {
        Arc::new(CardDefinition::new("Relic").with_type(CardType::Artifact))
    }

    /// Seat 0: a Bear, a Relic, and a spell and a Cub in hand; seat 1: an Ogre.
    fn game() -> GameState {
        state(
            vec![vec![relic(), creature("Cub", 1, 1)], vec![]],
            vec![
                vec![creature("Bear", 2, 2), relic()],
                vec![creature("Ogre", 3, 4)],
            ],
        )
    }

    fn spec(json: &str) -> TargetSpec {
        serde_json::from_str(json).unwrap()
    }

    fn describe(game: &GameState, targets: &[Target]) -> Vec<String> {
        targets
            .iter()
            .map(|t| match t {
                Target::Player(p) => format!("player {}", p.get()),
                Target::Object(o) => game.object(o.id).unwrap().card().name.clone(),
            })
            .collect()
    }

    /// The source is the Relic in seat 0's hand, standing for a spell.
    fn legal(game: &GameState, json: &str) -> Vec<String> {
        let spell = game.zone(Zone::Hand(PlayerId(0)))[0];
        describe(game, &legal_targets(game, &spec(json), spell, PlayerId(0)))
    }

    /// The options for `min` targets among as many players as the rule names keys or values for.
    fn bound(min: u32, together: Option<Together>, total: Option<Total>) -> TargetOptions {
        let count = (together.as_ref().map(|rule| rule.keys.len()))
            .or(total.as_ref().map(|rule| rule.values.len()))
            .unwrap_or(3);
        let game = game();
        let creatures = spec(r#"{"what":{"Object":[{"Type":"Creature"}]}}"#);
        let mut options = options_for(
            &game,
            ObjectId(99),
            PlayerId(0),
            0,
            &creatures,
            false,
            None,
            None,
            None,
            &[],
            None,
            None,
            None,
        )
        .unwrap();
        options.legal = (0..count as u64)
            .map(|id| Target::Player(PlayerId(id)))
            .collect();
        (options.min, options.max) = (min, u32::try_from(count).unwrap());
        (options.together, options.total) = (together, total);
        options
    }

    /// Each rule a set of targets answers to, and which of the targets some set of the fewest can hold.
    #[rstest]
    #[case::one_of_one_controller_is_alone(2, Some((true, false, &[1, 1, 2][..])), None, &[true, true, false])]
    #[case::one_target_needs_no_other(1, Some((true, false, &[1, 1, 2][..])), None, &[true, true, true])]
    #[case::three_of_one_controller(3, Some((true, false, &[1, 1, 2, 2, 2][..])), None, &[false, false, true, true, true])]
    #[case::two_of_two_controllers(2, Some((false, false, &[1, 1, 2][..])), None, &[true, true, true])]
    #[case::all_of_one_controller_and_two_wanted(2, Some((false, false, &[1, 1][..])), None, &[false, false])]
    #[case::a_type_in_common(2, Some((true, true, &[0b011, 0b110, 0b1000][..])), None, &[true, true, false])]
    #[case::within_a_total(2, None, Some((4, &[1, 2, 4][..])), &[true, true, false])]
    #[case::a_power_below_zero_makes_room(2, None, Some((4, &[-1, 3, 5][..])), &[true, true, true])]
    fn a_target_is_offered_where_a_set_can_hold_it(
        #[case] min: u32,
        #[case] together: Option<(bool, bool, &[u64])>,
        #[case] total: Option<(u32, &[i32])>,
        #[case] joined: &[bool],
    ) {
        let together = together.map(|(alike, bits, keys)| Together {
            alike,
            bits,
            keys: keys.to_vec(),
        });
        let total = total.map(|(most, values)| Total {
            most,
            values: values.to_vec(),
        });
        let mut options = bound(min, together, total);
        let joins: Vec<bool> = (0..options.legal.len())
            .map(|at| options.joins_a_set(at))
            .collect();
        assert_eq!(joins, joined);
        // What is told of each target goes with it when others are left out.
        let kept: Vec<Target> = (options.legal.iter().zip(joined))
            .filter_map(|(target, joined)| joined.then_some(*target))
            .collect();
        options.retain(|target| kept.contains(target));
        assert_eq!(options.legal, kept);
        for told in [
            options.together.map(|rule| rule.keys.len()),
            options.total.map(|rule| rule.values.len()),
        ]
        .into_iter()
        .flatten()
        {
            assert_eq!(told, kept.len());
        }
    }

    #[rstest]
    #[case::any_target(r#"{"what":"AnyTarget"}"#, &["player 0", "player 1", "Bear", "Ogre"])]
    #[case::a_player(r#"{"what":"Player"}"#, &["player 0", "player 1"])]
    #[case::an_opponent(r#"{"what":"Opponent"}"#, &["player 1"])]
    #[case::creatures(r#"{"what":{"Object":[{"Type":"Creature"}]}}"#, &["Bear", "Ogre"])]
    #[case::your_creatures(r#"{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}"#, &["Bear"])]
    #[case::artifacts(r#"{"what":{"Object":[{"Type":"Artifact"}]}}"#, &["Relic"])]
    #[case::a_player_or_an_artifact(r#"{"what":{"Either":["Player",{"Object":[{"Type":"Artifact"}]}]}}"#, &["player 0", "player 1", "Relic"])]
    #[case::a_kind_listed_twice_is_listed_once(r#"{"what":{"Either":["Player","AnyTarget"]}}"#, &["player 0", "player 1", "Bear", "Ogre"])]
    #[case::mp5_cards_in_a_hand_but_the_spell_itself(r#"{"what":{"Object":[{"In":"Hand"}]}}"#, &["Cub"])]
    #[case::a_selector_the_engine_cannot_read_matches_nothing(r#"{"what":{"Object":[{"Compare":{"stat":"Loyalty","op":"Ge","to":1}}]}}"#, &[])]
    fn a_specification_lists_what_it_lets_a_spell_target(
        #[case] json: &str,
        #[case] expected: &[&str],
    ) {
        assert_eq!(legal(&game(), json), expected);
        // Whether so many targets are there is told by the first of them as by the whole list.
        let game = game();
        let spell = game.zone(Zone::Hand(PlayerId(0)))[0];
        for (min, most) in (0..=5).flat_map(|min| [None, Some(0), Some(2)].map(|most| (min, most)))
        {
            let mut wanted = spec(json);
            wanted.bounds.min = Amount::Fixed(min);
            wanted.bounds.max = most.map(Amount::Fixed);
            let me = PlayerId(0);
            let whole = options_for(
                &game,
                spell,
                me,
                0,
                &wanted,
                false,
                None,
                None,
                None,
                &[],
                None,
                None,
                None,
            );
            let told = can_be_met(&game, spell, me, &wanted, None, None, None);
            assert_eq!(told.is_some(), plain(&wanted));
            assert!(
                told.is_none_or(|met| met == whole.is_some()),
                "{min} to {most:?} of {expected:?}"
            );
        }
    }

    #[test]
    fn a_player_who_lost_is_not_a_target_and_neither_is_an_object_that_changed_zones() {
        let mut game = game();
        let ogre = game.zone(Zone::Battlefield)[2];
        let any = spec(r#"{"what":"AnyTarget"}"#);
        let spell = game.zone(Zone::Hand(PlayerId(0)))[0];
        let before = legal_targets(&game, &any, spell, PlayerId(0));
        assert!(before.contains(&Target::Object(game.object(ogre).unwrap().reference())));
        let old = game.object(ogre).unwrap().reference();
        apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: ogre,
                from: Zone::Battlefield,
                to: Zone::Graveyard(PlayerId(1)),
                cause: ZoneCause::Destroyed,
            },
        )
        .unwrap();
        apply_event(
            &mut game,
            &Event::PlayerLost {
                player: PlayerId(1),
                reason: LossReason::Conceded,
            },
        )
        .unwrap();
        let after = legal_targets(&game, &any, spell, PlayerId(0));
        assert_eq!(describe(&game, &after), ["player 0", "Bear"]);
        assert!(!is_legal(
            &game,
            &any,
            Target::Object(old),
            spell,
            PlayerId(0)
        ));
        assert!(!is_legal(
            &game,
            &any,
            Target::Player(PlayerId(1)),
            spell,
            PlayerId(0)
        ));
        assert!(is_legal(
            &game,
            &any,
            Target::Player(PlayerId(0)),
            spell,
            PlayerId(0)
        ));
    }

    #[test]
    fn a_stale_reference_is_not_the_object_it_names() {
        let game = game();
        let spell = game.zone(Zone::Hand(PlayerId(0)))[0];
        let any = spec(r#"{"what":"AnyTarget"}"#);
        let bear = game
            .object(game.zone(Zone::Battlefield)[0])
            .unwrap()
            .reference();
        assert!(is_legal(
            &game,
            &any,
            Target::Object(bear),
            spell,
            PlayerId(0)
        ));
        let stale = ObjectRef {
            counter: bear.counter + 1,
            ..bear
        };
        assert!(!is_legal(
            &game,
            &any,
            Target::Object(stale),
            spell,
            PlayerId(0)
        ));
    }

    #[rstest]
    #[case::exactly_one(r#"{"what":"AnyTarget"}"#, Some((1, 1)))]
    #[case::up_to_two(r#"{"what":"AnyTarget","bounds":{"min":0,"max":2}}"#, Some((0, 2)))]
    #[case::any_number(r#"{"what":"AnyTarget","bounds":{"min":0,"max":null}}"#, Some((0, 4)))]
    #[case::more_than_there_are(r#"{"what":"AnyTarget","bounds":{"min":1,"max":9}}"#, Some((1, 4)))]
    #[case::too_few_to_meet_the_minimum(r#"{"what":"Opponent","bounds":{"min":2,"max":2}}"#, None)]
    #[case::none_to_choose_from_but_none_needed(r#"{"what":{"Object":[{"Type":"Land"}]},"bounds":{"min":0,"max":1}}"#, Some((0, 0)))]
    #[case::none_to_choose_from_and_one_needed(r#"{"what":{"Object":[{"Type":"Land"}]}}"#, None)]
    fn the_decision_offers_the_bounds_within_what_is_legal(
        #[case] json: &str,
        #[case] expected: Option<(u32, u32)>,
    ) {
        let game = game();
        let spell = game.zone(Zone::Hand(PlayerId(0)))[0];
        let options = options_for(
            &game,
            spell,
            PlayerId(0),
            0,
            &spec(json),
            true,
            None,
            None,
            None,
            &[],
            None,
            None,
            None,
        );
        assert_eq!(options.map(|o| (o.min, o.max)), expected);
    }

    fn options(min: u32, max: u32, can_cancel: bool) -> TargetOptions {
        TargetOptions {
            source: ObjectId(0),
            spec: 0,
            legal: vec![
                Target::Player(PlayerId(0)),
                Target::Player(PlayerId(1)),
                Target::Object(ObjectRef {
                    id: ObjectId(5),
                    counter: 0,
                }),
            ],
            min,
            max,
            can_cancel,
            wording: String::new(),
            triggered: false,
            apart: Box::default(),
            together: None,
            total: None,
            paid: Box::default(),
            mode: None,
            divide: None,
            keeps: false,
            ce7_why: None,
            barred: Box::default(),
        }
    }

    fn answered(options: &TargetOptions, choice: TargetChoice) -> Result<Outcome, IllegalAnswer> {
        match answer(PlayerId(0), options, choice, true) {
            Err(EngineError::Illegal(illegal)) => Err(illegal),
            Err(other) => panic!("{other}"),
            Ok(outcome) => Ok(outcome),
        }
    }

    #[rstest]
    #[case::one_target(1, 1, vec![0], true)]
    #[case::the_last_one(1, 1, vec![2], true)]
    #[case::two_when_two_are_allowed(1, 2, vec![0, 1], true)]
    #[case::none_when_none_are_needed(0, 1, vec![], true)]
    #[case::none_when_one_is_needed(1, 1, vec![], false)]
    #[case::too_many(1, 1, vec![0, 1], false)]
    #[case::the_same_twice(1, 2, vec![1, 1], false)]
    fn targets_are_accepted_when_legal_distinct_and_within_the_bounds(
        #[case] min: u32,
        #[case] max: u32,
        #[case] picks: Vec<usize>,
        #[case] accepted: bool,
    ) {
        let options = options(min, max, true);
        let chosen: Vec<Target> = picks.iter().map(|at| options.legal[*at]).collect();
        let result = answered(&options, TargetChoice::Targets(chosen.clone()));
        match (accepted, result) {
            (true, Ok(Outcome::Targets(taken))) => assert_eq!(taken, chosen),
            (false, Err(_)) => {}
            (_, other) => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_target_that_was_not_offered_is_refused() {
        let options = options(1, 1, true);
        let stranger = Target::Object(ObjectRef {
            id: ObjectId(9),
            counter: 0,
        });
        assert_eq!(
            answered(&options, TargetChoice::Targets(vec![stranger])).unwrap_err(),
            IllegalAnswer::NotOffered("target")
        );
    }

    #[test]
    fn backing_out_is_free_while_the_cast_can_be_cancelled_and_refused_after() {
        assert!(matches!(
            answered(&options(1, 1, true), TargetChoice::Cancel),
            Ok(Outcome::CancelCast)
        ));
        assert_eq!(
            answered(&options(1, 1, false), TargetChoice::Cancel).unwrap_err(),
            IllegalAnswer::NotOffered("cancel")
        );
    }

    #[rstest]
    #[case::something_to_choose(1, 1, 3, true)]
    #[case::nothing_to_choose(0, 0, 3, false)]
    #[case::nothing_to_choose_from(0, 1, 0, false)]
    fn a_specification_with_nothing_to_choose_is_passed_over(
        #[case] min: u32,
        #[case] max: u32,
        #[case] legal: usize,
        #[case] asked: bool,
    ) {
        let mut options = options(min, max, true);
        options.legal.truncate(legal);
        assert_eq!(asks(&options), asked);
    }
}
