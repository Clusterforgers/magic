//! Cost increases and reductions (CR 601.2f, 118.7): what the cost modifiers in play do to the cost of a spell, after
//! X and the additional costs are added.
//!
//! The modifiers are the `Ability::CostModifier`s of the spell itself that name it (a card that is not in play has no
//! other static ability) and of the permanents of every player, read through the ability reader so a permanent that
//! lost its abilities lost them. Each one that applies to the spell
//! changes the cost by its mana as many times as its `per` counts, and the increases are added before the reductions
//! are taken away: a reduction of generic mana never goes below zero and one of colored mana removes a symbol of that
//! color or, when the cost has none left, one generic mana (CR 118.7c, 118.7d), unless it reduces colored mana only. Hybrid and Phyrexian symbols stay as they are.

use std::borrow::Cow;
use std::sync::Arc;

use mtg_cards::ability::{Ability, CostChange};
use mtg_cards::keyword::Keyword;
use mtg_cards::mana::ManaCostX;
use mtg_cards::modify::SpellBenefit;
use mtg_cards::refs::{Pred, Selector, TargetSpec};
use mtg_cards::value::{Amount, CastWay};
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaSymbol};

use super::{Ctx, What, targets};
use crate::ability_reader::{
    abilities_of, definition_has_cost_modifier, is_cost_modifier, may_hold,
};
use crate::characteristics::controller_of_object;
use crate::choose::{Ce8Tax, Choices, Target};
use crate::keywords::affinity;
use crate::object::{ObjectKind, ObjectRef};
use crate::resolve::{CastTargets, Judging, Scope};
use crate::rules::Rule;
use crate::spell_keywords::given_to_spell;
use crate::state::GameState;
use crate::zones::Zone;

/// The most times one modifier changes a cost: a count this large is more mana than any game has.
const MOST_TIMES: i64 = 100;

/// `mana` after every cost modifier that applies to the spell has changed it; an ability costs what it costs.
pub(super) fn apply(ctx: &Ctx<'_>, choices: &Choices, mana: Option<ManaCost>) -> Option<ManaCost> {
    let What::Spell(_) = ctx.what else {
        return mana;
    };
    // The colors of the total are drawn last, so an increase or reduction of a color reads the cost as printed.
    increased_and_reduced(ctx, choices, mana)
        .map(|cost| crate::cost_colors::redrawn(ctx.state, ctx.player, &cost))
}

/// `mana` after the increases and reductions that apply to the spell `ctx` announces.
fn increased_and_reduced(
    ctx: &Ctx<'_>,
    choices: &Choices,
    mana: Option<ManaCost>,
) -> Option<ManaCost> {
    let What::Spell(spell) = ctx.what else {
        return mana;
    };
    if !ctx.state.possible.costs {
        return mana;
    }
    // Before the X of a cost that counts it is announced, the spell is judged at the most X, which only takes more and
    // makes a reduction of its own that reads it larger ("{2} less for each counter removed this way").
    let judged;
    let choices = if choices.x.is_none() && ctx.needs.x == Some(super::x::XCost::Parts) {
        judged = Choices {
            x: super::parts::most(ctx, choices),
            ..choices.clone()
        };
        &judged
    } else {
        choices
    };
    let specs = targets::specs(ctx, choices);
    // Before its targets are chosen a spell is judged as if it found the targets a modifier asks for, among the ones
    // its specifications allow, so a step before the targets does not give up on a reduction the targets bring.
    let judging = (choices.targets.len() < specs.len()).then_some(specs.as_slice());
    modified(
        ctx.state, ctx.player, *spell, &specs, choices, mana, judging,
    )
}

/// The mana cost `player` pays for `spell` before anything is announced, at least: the printed cost with the
/// modifiers that need no announcement applied, which the priority decision judges against the mana they have.
pub(crate) fn cheapest<'a>(
    state: &GameState,
    player: PlayerId,
    spell: ObjectId,
    way: Option<CastWay>,
    printed: &'a ManaCost,
) -> Cow<'a, ManaCost> {
    if crate::rules::cost_colors_drawn(state, player) {
        let cost = increased_and_reduced_cheapest(state, player, spell, way, printed);
        return Cow::Owned(crate::cost_colors::redrawn(state, player, &cost));
    }
    increased_and_reduced_cheapest(state, player, spell, way, printed)
}

/// [`cheapest`] before the colors of the cost are drawn.
fn increased_and_reduced_cheapest<'a>(
    state: &GameState,
    player: PlayerId,
    spell: ObjectId,
    way: Option<CastWay>,
    printed: &'a ManaCost,
) -> Cow<'a, ManaCost> {
    if !state.possible.costs {
        return Cow::Borrowed(printed);
    }
    let choices = Choices {
        way,
        x: dk27_most_counted(state, player, spell),
        ..Choices::default()
    };
    let specs = possible_specs_in(state, spell, way);
    let cost = modified(
        state,
        player,
        spell,
        &[],
        &choices,
        Some(printed.clone()),
        Some(&specs),
    )
    .unwrap_or(ManaCost::ZERO);
    Cow::Owned(super::mp6_paid_less::mp6_paid_less(
        state, player, spell, &choices, printed, &specs, cost,
    ))
}

/// The X a spell with no `{X}` in its mana cost is judged at before anything is announced: the most its required
/// additional costs that count X can take ("you may remove any number of +1/+1 counters"), since more X only takes more
/// and a modifier of its own reads X as the number taken ("costs {2} less for each counter removed this way"). `None`
/// for a spell with an `{X}` or without such a cost.
fn dk27_most_counted(state: &GameState, player: PlayerId, spell: ObjectId) -> Option<u32> {
    let card = state.object(spell)?;
    if card.card().x_in_cost > 0 {
        return None;
    }
    let paying = crate::parts::Payer {
        state,
        player,
        source: spell,
        barred: &[],
        granter: None,
        pays: crate::r4707_pay_costs::PaysFor::Cost,
    };
    crate::ability_reader::printed_rules(card.card())
        .filter_map(|rule| match &**rule {
            Ability::AdditionalCost {
                cost,
                required: true,
                ..
            } => Some(cost.0.clone()),
            _ => None,
        })
        .flatten()
        .filter_map(|item| crate::parts::Part::read(&item).ok().flatten())
        .filter(crate::parts::Part::is_counted)
        .filter_map(|part| part.most(&paying))
        .min()
}

/// Every target specification `spell` may announce: its enchant restriction as an Aura spell, else the targets of its
/// spell ability in each of its modes.
pub(crate) fn possible_specs(state: &GameState, spell: ObjectId) -> Vec<TargetSpec> {
    if let Some(spec) = crate::attach::cast_target(state, spell) {
        return vec![spec];
    }
    let Some((_, rules)) = crate::resolve::spell_ability(state, spell) else {
        return Vec::new();
    };
    match crate::choose::modal_of(&rules) {
        Some(modal) => modal
            .modes
            .iter()
            .flat_map(|mode| mode.targets.iter().cloned())
            .collect(),
        None => rules.targets().to_vec(),
    }
}

/// Every target specification `spell` may announce when it is cast in `way`: the creature a bestowed card enchants
/// (CR 702.103b) or a mutating spell is put with (CR 702.140a), none for a spell that has no targets that way.
fn possible_specs_in(state: &GameState, spell: ObjectId, way: Option<CastWay>) -> Vec<TargetSpec> {
    match way {
        Some(CastWay::Bestow) => vec![crate::attach::bestow_target()],
        Some(CastWay::Mutate) => vec![crate::merged::target_spec()],
        Some(CastWay::Overload) => Vec::new(),
        Some(way) if way.casts_face_down() => Vec::new(),
        _ => possible_specs(state, spell),
    }
}

/// A cost modifier in play.
struct Modifier {
    /// The object whose ability it is.
    source: ObjectRef,
    /// Who controls it: the player "you" names.
    controller: PlayerId,
    ability: Arc<Ability>,
}

/// The cost modifiers that may apply to `spell`, cast by `caster`: its own, and those of the permanents and emblems of
/// the players still in the game.
fn gathered(state: &GameState, spell: ObjectId, caster: PlayerId) -> Vec<Modifier> {
    let mut found = Vec::new();
    let emblems = state
        .players()
        .iter()
        .flat_map(|player| state.zone(Zone::Command(player.id())).iter().copied())
        .filter(|id| {
            state
                .object(*id)
                .is_some_and(|object| object.kind() == ObjectKind::Emblem)
        });
    for id in std::iter::once(spell)
        .chain(state.zone(Zone::Battlefield).iter().copied())
        .chain(emblems)
    {
        let Some(object) = state
            .object(id)
            .filter(|object| object.kind() != ObjectKind::Ability)
        else {
            continue;
        };
        if !may_hold(
            state,
            object,
            definition_has_cost_modifier,
            is_cost_modifier,
        ) {
            continue;
        }
        let controller = if id == spell {
            caster
        } else {
            controller_of_object(state, object)
        };
        if !state.is_alive(controller) {
            continue;
        }
        for (_, ability) in abilities_of(state, id) {
            // A card that is not in play has no static ability but the ones that name the spell it is (CR 604.3).
            let works = match &*ability {
                Ability::CostModifier { applies_to, .. } => {
                    id != spell || applies_to.0.contains(&Pred::This)
                }
                _ => false,
            };
            if works {
                found.push(Modifier {
                    source: object.reference(),
                    controller,
                    ability,
                });
            }
        }
    }
    found.extend(given_affinity(state, spell, caster));
    found.extend(next_spell_costs(state, spell, caster));
    found.extend(spell_cost_rules(state, spell));
    found
}

/// Whether something makes the spell cost more by what it targets ("spells that target this cost {2} more").
pub(super) fn ce8_taxes_targets(ctx: &Ctx<'_>, spell: ObjectId) -> bool {
    ctx.state.possible.costs
        && gathered(ctx.state, spell, ctx.player).iter().any(|modifier| {
            matches!(&*modifier.ability, Ability::CostModifier { applies_to, change: CostChange::Increase, .. }
                if applies_to.0.iter().any(ce8_reads_targets))
        })
}

/// Whether something makes the spell cost more for each of its targets ("cost {1} more for each target").
pub(super) fn ce8_taxes_each(ctx: &Ctx<'_>, spell: ObjectId) -> bool {
    ctx.state.possible.costs
        && gathered(ctx.state, spell, ctx.player)
            .iter()
            .any(|modifier| {
                modifier.source.id != spell
                    && matches!(
                        &*modifier.ability,
                        Ability::CostModifier {
                            change: CostChange::Increase,
                            per: Amount::CastTargets,
                            ..
                        }
                    )
            })
}

/// What makes the spell cost more by the targets of `legal` chosen next, after `choices`: each modifier once, with the
/// targets that bring it; one the earlier targets brought is no tax of these.
pub(super) fn ce8_taxes(
    ctx: &Ctx<'_>,
    spell: ObjectId,
    choices: &Choices,
    legal: &[Target],
) -> Vec<Ce8Tax> {
    let specs = targets::specs(ctx, choices);
    let applying = |targets: Vec<Target>| {
        let mut trial = choices.clone();
        trial.targets.push(targets);
        let judging = (trial.targets.len() < specs.len()).then_some(specs.as_slice());
        let mut found: Vec<(ObjectRef, u32, u32, usize)> = Vec::new();
        each_change(
            ctx.state,
            ctx.player,
            spell,
            &specs,
            &trial,
            judging,
            |modifier, change, part, _, life| {
                if change == CostChange::Increase
                    && matches!(&*modifier.ability, Ability::CostModifier { applies_to, .. }
                        if applies_to.0.iter().any(ce8_reads_targets))
                {
                    let tax = (modifier.source, part.mana_value(), life);
                    let same = (found.iter())
                        .filter(|(source, mana, life, _)| (*source, *mana, *life) == tax)
                        .count();
                    found.push((tax.0, tax.1, tax.2, same));
                }
            },
        );
        found
    };
    let anyway = applying(Vec::new());
    let mut taxes: Vec<((ObjectRef, u32, u32, usize), Ce8Tax)> = Vec::new();
    for target in legal {
        for key in applying(vec![*target]) {
            if anyway.contains(&key) {
                continue;
            }
            match taxes.iter_mut().find(|(other, _)| *other == key) {
                Some((_, tax)) => tax.on.push(*target),
                None => taxes.push((
                    key,
                    Ce8Tax {
                        mana: key.1,
                        life: key.2,
                        on: vec![*target],
                    },
                )),
            }
        }
    }
    taxes.into_iter().map(|(_, tax)| tax).collect()
}

/// Whether the predicate asks what a spell targets.
fn ce8_reads_targets(pred: &Pred) -> bool {
    match pred {
        Pred::Targeting(_) | Pred::TargetsPlayer(_) => true,
        Pred::AnyOf(parts) => parts.iter().any(ce8_reads_targets),
        _ => false,
    }
}

/// The cost changes of the `SpellCost` rules in force: each one is a modifier of its controller, whatever the caster.
fn spell_cost_rules(state: &GameState, spell: ObjectId) -> Vec<Modifier> {
    let Some(target) = state
        .object(spell)
        .map(crate::object::GameObject::reference)
    else {
        return Vec::new();
    };
    let statics =
        state
            .rules()
            .static_spell_costs
            .iter()
            .filter_map(|(rule, controller, source)| {
                let Rule::SpellCost {
                    applies_to,
                    change,
                    mana,
                    per,
                } = rule
                else {
                    return None;
                };
                Some(cost_modifier(
                    *source,
                    *controller,
                    (applies_to, *change, mana, per),
                ))
            });
    let effects = state
        .rule_effects
        .iter()
        .filter(|effect| state.is_alive(effect.controller))
        .filter_map(|effect| {
            let Rule::SpellCost {
                applies_to,
                change,
                mana,
                per,
            } = &effect.rule
            else {
                return None;
            };
            // The spell or permanent that made the rule may be gone (a sorcery in the graveyard is a new object); the
            // rule still reads "you" as its controller. One that reads what its source exiled keeps it (CR 611.2a).
            let source = effect
                .source
                .filter(|source| {
                    crate::memory::reads_left_exile(&effect.rule)
                        || state
                            .object(source.id)
                            .is_some_and(|object| object.reference() == *source)
                })
                .unwrap_or(target);
            Some(cost_modifier(
                source,
                effect.controller,
                (applies_to, *change, mana, per),
            ))
        });
    statics.chain(effects).collect()
}

/// The cost modifier a `SpellCost` rule of `controller` stands for, from `source`.
fn cost_modifier(
    source: ObjectRef,
    controller: PlayerId,
    (applies_to, change, mana, per): (&Selector, CostChange, &ManaCostX, &Amount),
) -> Modifier {
    Modifier {
        source,
        controller,
        ability: Arc::new(Ability::CostModifier {
            targeting: None,
            applies_to: applies_to.clone(),
            change,
            mana: mana.clone(),
            per: per.clone(),
            condition: None,
            activating: None,
            by: None,
            least: 0,
            life: 0,
        }),
    }
}

/// The cost changes of the `NextSpell` rules in force for `caster`: each one is a modifier of the spell it selects. A
/// spell given undaunted costs {1} less for each opponent, as one that prints it (CR 702.125a).
fn next_spell_costs(state: &GameState, spell: ObjectId, caster: PlayerId) -> Vec<Modifier> {
    let Some(target) = state
        .object(spell)
        .map(crate::object::GameObject::reference)
    else {
        return Vec::new();
    };
    state
        .rule_effects
        .iter()
        .filter(|effect| effect.controller == caster)
        .filter_map(|effect| {
            let undaunted = (
                CostChange::Reduce,
                ManaCostX::new(0, ManaCost::from_symbols([ManaSymbol::Generic(1)])),
                Amount::Players(mtg_cards::refs::Ref::Opponents),
            );
            let (change, mana, per) = match &effect.rule {
                Rule::NextSpell {
                    benefit: SpellBenefit::Cost { change, mana, per },
                    ..
                } => (change, mana, per),
                Rule::NextSpell {
                    benefit: SpellBenefit::Keyword(Keyword::Undaunted),
                    ..
                } => (&undaunted.0, &undaunted.1, &undaunted.2),
                _ => return None,
            };
            let Rule::NextSpell { what, .. } = &effect.rule else {
                return None;
            };
            let applies_to = if what.is_empty() {
                Selector(vec![Pred::Spell])
            } else {
                what.clone()
            };
            Some(Modifier {
                source: effect.source.unwrap_or(target),
                controller: caster,
                ability: Arc::new(Ability::CostModifier {
                    targeting: None,
                    applies_to,
                    change: *change,
                    mana: mana.clone(),
                    per: per.clone(),
                    condition: None,
                    activating: None,
                    by: None,
                    least: 0,
                    life: 0,
                }),
            })
        })
        .collect()
}

/// The reductions of the affinity that static abilities give to `spell` ("Enchantment spells you cast have affinity for
/// Auras"): a modifier of the spell itself, as the affinity it prints is.
fn given_affinity(state: &GameState, spell: ObjectId, caster: PlayerId) -> Vec<Modifier> {
    let Some(source) = state
        .object(spell)
        .map(crate::object::GameObject::reference)
    else {
        return Vec::new();
    };
    given_to_spell(state, caster, spell)
        .into_iter()
        .filter_map(|keyword| match keyword {
            Keyword::Affinity(kind) => Some(Modifier {
                source,
                controller: caster,
                ability: Arc::new(affinity::reduction(&kind)),
            }),
            _ => None,
        })
        .collect()
}

/// `mana` with the cost modifiers of the game applied to `spell`, which `player` casts with `choices` announced: the
/// increases first, then the reductions (CR 601.2f). A spell with no mana cost has one only when something increases
/// it; no modifier makes the cost less than zero.
pub(crate) fn modified(
    state: &GameState,
    player: PlayerId,
    spell: ObjectId,
    specs: &[TargetSpec],
    choices: &Choices,
    mana: Option<ManaCost>,
    judging: Option<&[TargetSpec]>,
) -> Option<ManaCost> {
    let Some(Changes {
        mut more,
        less,
        colored,
        floor,
        total,
        ..
    }) = changes(state, player, spell, specs, choices, judging)
    else {
        return mana;
    };
    // The commander tax is an increase of the cost like any other (CR 903.8).
    let tax = if crate::r5500_tax_life::r5500_tax_life(state, spell).is_some() {
        0
    } else {
        crate::commanders::tax_for(state, spell) + crate::satchel::tax_for(state, spell)
    };
    if tax > 0 {
        more = joined(
            more,
            &ManaCost::from_symbols(vec![ManaSymbol::Generic(tax)]),
        );
    }
    let mana = if more.symbols().is_empty() {
        mana
    } else {
        Some(joined(mana.unwrap_or(ManaCost::ZERO), &more))
    };
    let mana = match mana {
        Some(cost) if !less.symbols().is_empty() || !colored.symbols().is_empty() => {
            let left = reduced_colored(&cost, &colored);
            let first = super::ce8_scarce_half::order(state, player, &left, &less, choices);
            let taken = reduced_from(&left, &less, &first);
            Some(floored(&cost, taken, floor))
        }
        other => other,
    };
    raised(mana, total)
}

/// `mana` raised with generic mana to `total` when it is less, a spell cast for no mana too ("Each spell that would cost
/// less than three mana to cast costs three mana to cast").
fn raised(mana: Option<ManaCost>, total: u32) -> Option<ManaCost> {
    let short = total.saturating_sub(mana.as_ref().map_or(0, ManaCost::mana_value));
    if short == 0 {
        return mana;
    }
    Some(
        mana.unwrap_or(ManaCost::ZERO)
            .with(ManaSymbol::Generic(short)),
    )
}

/// `mana` of the spell `ctx` announces raised to the least total a modifier asks for, once every other change is made.
pub(super) fn raised_to_least(
    ctx: &Ctx<'_>,
    choices: &Choices,
    mana: Option<ManaCost>,
) -> Option<ManaCost> {
    let What::Spell(spell) = ctx.what else {
        return mana;
    };
    if !ctx.state.possible.costs {
        return mana;
    }
    let specs = targets::specs(ctx, choices);
    let judging = (choices.targets.len() < specs.len()).then_some(specs.as_slice());
    let total =
        changes(ctx.state, ctx.player, *spell, &specs, choices, judging).map_or(0, |all| all.total);
    raised(mana, total)
}

/// The life the cost modifiers that apply to the spell add to its cost ("cost an additional 3 life to cast"), read with
/// the targets announced; nothing for an ability.
pub(super) fn life(ctx: &Ctx<'_>, choices: &Choices) -> u32 {
    let What::Spell(spell) = ctx.what else {
        return 0;
    };
    let taxed = crate::r5500_tax_life::r5500_tax_life(ctx.state, *spell).unwrap_or(0);
    if !ctx.state.possible.costs {
        return taxed;
    }
    let specs = targets::specs(ctx, choices);
    let judging = (choices.targets.len() < specs.len()).then_some(specs.as_slice());
    changes(ctx.state, ctx.player, *spell, &specs, choices, judging)
        .map_or(0, |all| all.life)
        .saturating_add(taxed)
}

/// What the cost modifiers that apply to a spell change, the commander tax aside.
struct Changes {
    /// The mana the increases add.
    more: ManaCost,
    /// The mana the reductions take away.
    less: ManaCost,
    /// The colored mana the reductions of colored mana alone take away.
    colored: ManaCost,
    /// The least mana the reductions leave.
    floor: u32,
    /// The least mana the total is, whatever else changes it.
    total: u32,
    /// The life the increases add.
    life: u32,
}

/// The changes of the modifiers that apply to `spell`, which `player` casts with `choices` announced; `None` when the
/// spell is gone.
fn changes(
    state: &GameState,
    player: PlayerId,
    spell: ObjectId,
    specs: &[TargetSpec],
    choices: &Choices,
    judging: Option<&[TargetSpec]>,
) -> Option<Changes> {
    // A modifier is asked about the spell the way of casting makes of the card: an Aura when bestowed, a 2/2 creature
    // without a color when face down, the smaller creature when prototyped (CR 601.3e, 702.103d, 708.4, 718.3).
    let view = state
        .object(spell)
        .is_some_and(|card| card.cast_way() != choices.way && card.face_down.is_none())
        .then(|| crate::ways::as_cast(state, spell, choices.way))
        .flatten();
    let state = view.as_ref().unwrap_or(state);
    let (mut more, mut less, mut floor) = (ManaCost::ZERO, ManaCost::ZERO, 0u32);
    let mut colored = ManaCost::ZERO;
    let (mut life, mut total) = (0u32, 0u32);
    each_change(
        state,
        player,
        spell,
        specs,
        choices,
        judging,
        |_, change, part, least, each| match change {
            CostChange::Increase => {
                more = joined(std::mem::replace(&mut more, ManaCost::ZERO), &part);
                life = life.saturating_add(each);
                total = total.max(least);
            }
            CostChange::Reduce | CostChange::R122ReduceOrGeneric => {
                floor = floor.max(least);
                less = joined(std::mem::replace(&mut less, ManaCost::ZERO), &part);
            }
            CostChange::ReduceColored => {
                floor = floor.max(least);
                colored = joined(std::mem::replace(&mut colored, ManaCost::ZERO), &part);
            }
        },
    )?;
    Some(Changes {
        more,
        less,
        colored,
        floor,
        total,
        life,
    })
}

/// One cost modifier's change to the cost of a spell, with the object it comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CostChangeBy {
    /// The object whose ability or rule changes the cost; the spell itself for its own ("costs {1} less for each").
    pub source: ObjectRef,
    /// More or less.
    pub change: CostChange,
    /// The mana it adds or takes away.
    pub mana: ManaCost,
    /// The life it adds.
    pub life: u32,
}

/// Each cost modifier that changes what `player` pays for `spell` before anything is announced (as [`cheapest`] judges
/// it), with its source; the commander tax aside, and nothing while no cost can change.
#[must_use]
pub fn cost_changes_by_source(
    state: &GameState,
    player: PlayerId,
    spell: ObjectId,
) -> Vec<CostChangeBy> {
    let mut found = Vec::new();
    if !state.possible.costs {
        return found;
    }
    let choices = Choices {
        x: dk27_most_counted(state, player, spell),
        ..Choices::default()
    };
    let specs = possible_specs(state, spell);
    each_change(
        state,
        player,
        spell,
        &[],
        &choices,
        Some(&specs),
        |modifier, change, mana, _, life| {
            if !mana.symbols().is_empty() || life > 0 {
                found.push(CostChangeBy {
                    source: modifier.source,
                    change,
                    mana,
                    life,
                });
            }
        },
    );
    found
}

/// The game with the card `spell` out of the zone it is cast from, when a modifier may count that zone: the card is on
/// the stack before its cost is worked out (CR 601.2a, 601.2f), so it is no card in the hand or the graveyard, and a
/// creature as large as its controller's hand is one smaller. The card still knows the zone it is cast from.
fn as_on_stack(state: &GameState, spell: ObjectId, modifiers: &[Modifier]) -> Option<GameState> {
    let zone = state.object(spell)?.zone();
    let counted = match zone {
        Zone::Hand(_) => "\"Hand\"",
        Zone::Graveyard(_) => "\"Graveyard\"",
        Zone::Exile => "\"Exile\"",
        _ => return None,
    };
    let reads = |modifier: &Modifier| {
        let Ability::CostModifier { per, condition, .. } = &*modifier.ability else {
            return false;
        };
        if matches!(per, Amount::Fixed(_)) && condition.is_none() {
            return false;
        }
        // The words of the data: the zone itself, or a size that may be counted from it.
        serde_json::to_string(&(per, condition)).is_ok_and(|words| {
            [counted, "\"Power\"", "\"Toughness\""]
                .iter()
                .any(|word| words.contains(word))
        })
    };
    if !modifiers.iter().any(reads) {
        return None;
    }
    let mut view = state.clone();
    view.zones.remove(zone, spell);
    view.layers.reset();
    Some(view)
}

/// Calls `found` with each modifier that applies to `spell`, which `player` casts with `choices` announced: what it does,
/// the mana it changes the cost by, the least mana a reduction leaves or an increase asks for and the life an increase adds. `None` when the
/// spell is gone.
fn each_change(
    state: &GameState,
    player: PlayerId,
    spell: ObjectId,
    specs: &[TargetSpec],
    choices: &Choices,
    judging: Option<&[TargetSpec]>,
    mut found: impl FnMut(&Modifier, CostChange, ManaCost, u32, u32),
) -> Option<()> {
    let target = state
        .object(spell)
        .map(crate::object::GameObject::reference)?;
    let announced = Choices::default();
    let gathered = gathered(state, spell, player);
    let as_spell = (!gathered.is_empty())
        .then(|| crate::rf1a_on_stack::as_spell(state, player, spell))
        .flatten();
    let on_stack = as_on_stack(state, spell, &gathered);
    let state = on_stack.as_ref().unwrap_or(state);
    for modifier in gathered {
        let Ability::CostModifier {
            targeting: None,
            applies_to,
            change,
            mana: unit,
            per,
            condition,
            activating: None,
            by: None,
            least,
            life: each,
        } = &*modifier.ability
        else {
            continue;
        };
        // What the spell announced is what its own modifiers read ("for each target beyond the first"); another
        // object's modifier reads the game as it is.
        let own = modifier.source.id == spell;
        // "That spell" and "its controller" of a modifier name the spell being cast (`Ref::Affected`).
        let read = std::cell::Cell::new(false);
        let raises = *change == CostChange::Increase;
        let judging = judging.map(|specs| Judging {
            // Another mode may do without the targets of this one.
            specs: if raises && mode_is_open(state, spell, choices) {
                &[]
            } else {
                specs
            },
            least: raises,
        });
        let scope = Scope {
            casting: Some((spell, player)),
            cast_targets: Some(CastTargets { choices, judging }),
            as_spell: as_spell.as_ref(),
            affected: None,
            candidate: std::cell::Cell::new(None),
            choices: if own { choices } else { &announced },
            specs: if own {
                specs.iter().collect()
            } else {
                Vec::new()
            },
            ..Scope::announcing(state, modifier.controller, modifier.source)
        }
        .with_affected(target, &read);
        if !scope.selects(applies_to, target).unwrap_or(false)
            || condition
                .as_ref()
                .is_some_and(|condition| !scope.holds(condition).unwrap_or(false))
        {
            continue;
        }
        let times = u32::try_from(scope.amount(per).unwrap_or(0).clamp(0, MOST_TIMES)).unwrap_or(0);
        let part = repeated(unit, times);
        let life = match change {
            CostChange::Increase => each.saturating_mul(times),
            CostChange::Reduce | CostChange::ReduceColored | CostChange::R122ReduceOrGeneric => 0,
        };
        found(&modifier, *change, part, *least, life);
    }
    Some(())
}

/// Whether `spell` has modes and none is chosen yet.
fn mode_is_open(state: &GameState, spell: ObjectId, choices: &Choices) -> bool {
    choices.modes.is_empty()
        && crate::resolve::spell_ability(state, spell)
            .is_some_and(|(_, rules)| crate::choose::modal_of(&rules).is_some())
}

/// `cost` less `less`, as a spell's reductions take it (an activated ability's own reductions, `c11a_less`).
pub(crate) fn c11a_reduced(cost: &ManaCost, less: &ManaCost) -> ManaCost {
    reduced(cost, less)
}

/// `after`, a reduction of `before`, raised to `least` mana (or to what `before` was when that is less): "This effect can't
/// reduce the mana in that cost to less than one mana."
pub(crate) fn floored(before: &ManaCost, after: ManaCost, least: u32) -> ManaCost {
    let wanted = least.min(before.mana_value());
    match wanted.checked_sub(after.mana_value()) {
        Some(short) if short > 0 => after.with(ManaSymbol::Generic(short)),
        _ => after,
    }
}

/// The mana of `unit` `times` over; an `{X}` in it has no value here and is left out.
fn repeated(unit: &ManaCostX, times: u32) -> ManaCost {
    (0..times).fold(ManaCost::ZERO, |all, _| joined(all, unit.rest()))
}

/// `cost` with every symbol of `more` added.
fn joined(cost: ManaCost, more: &ManaCost) -> ManaCost {
    more.symbols()
        .iter()
        .fold(cost, |cost, symbol| cost.with(*symbol))
}

/// `cost` less the colored symbols of `less`, each taking one such symbol from the cost, or a hybrid or Phyrexian one with
/// that color, if it has one; whatever finds nothing to reduce is lost ("This effect reduces only the amount of colored mana you pay.").
fn reduced_colored(cost: &ManaCost, less: &ManaCost) -> ManaCost {
    let mut rest: Vec<ManaSymbol> = cost.symbols().to_vec();
    let colors = less.symbols().iter().copied();
    let left = cls3_taken(
        &mut rest,
        colors.filter(|symbol| matches!(symbol, ManaSymbol::Colored(_))),
        |have, less| have == less,
    );
    let left = cls3_taken(&mut rest, left.into_iter(), |have, less| {
        !have.can_pay_life() && cls3_half(have, less)
    });
    cls3_taken(&mut rest, left.into_iter(), cls3_half);
    ManaCost::from_symbols(rest)
}

/// Whether `less` is one of the ways to pay the symbol `have`: its player announces which half of a hybrid symbol they pay
/// before the cost is reduced (CR 601.2b, 601.2f).
fn cls3_half(have: ManaSymbol, less: ManaSymbol) -> bool {
    match less {
        ManaSymbol::Colored(color) => have.colors().contains(color),
        ManaSymbol::Colorless => matches!(
            have,
            ManaSymbol::Colorless
                | ManaSymbol::ColorlessHybrid(_)
                | ManaSymbol::ColorlessPhyrexian
                | ManaSymbol::ColorlessHybridPhyrexian(_)
        ),
        _ => false,
    }
}

/// Takes out of `cost` one symbol for each of `less` that `fits` it, as many as can be taken together (`{W}{U}` takes both
/// of `{W/B}{W/U}`), and returns the ones that found none.
fn cls3_taken(
    cost: &mut Vec<ManaSymbol>,
    less: impl Iterator<Item = ManaSymbol>,
    fits: impl Fn(ManaSymbol, ManaSymbol) -> bool,
) -> Vec<ManaSymbol> {
    /// Finds a symbol for `one`, moving those that hold one already to another where that frees it.
    fn place(
        one: ManaSymbol,
        cost: &[ManaSymbol],
        held: &mut [Option<ManaSymbol>],
        tried: &mut [bool],
        fits: &impl Fn(ManaSymbol, ManaSymbol) -> bool,
    ) -> bool {
        for at in 0..cost.len() {
            if tried[at] || !fits(cost[at], one) {
                continue;
            }
            tried[at] = true;
            if held[at].is_none_or(|other| place(other, cost, held, tried, fits)) {
                held[at] = Some(one);
                return true;
            }
        }
        false
    }
    let mut held = vec![None; cost.len()];
    let left = less
        .filter(|one| !place(*one, cost, &mut held, &mut vec![false; cost.len()], &fits))
        .collect();
    let mut taken = held.iter().map(Option::is_some);
    cost.retain(|_| !taken.next().unwrap_or(false));
    left
}

/// `cost` less `less` (CR 118.7): generic mana comes off the generic part, down to nothing; a colored or colorless symbol
/// takes one such symbol from the cost, a hybrid one with that half too, or, when the cost has none left, one generic
/// mana. A Phyrexian symbol is taken last, since life pays it. What finds no generic part comes off the two generic mana a
/// monocolored hybrid symbol may be paid with ([`off_mono_hybrids`]).
pub(super) fn reduced(cost: &ManaCost, less: &ManaCost) -> ManaCost {
    reduced_from(cost, less, &[])
}

/// [`reduced`], with the two generic mana of the monocolored hybrid symbols taken in the order of the colors in `first`.
fn reduced_from(cost: &ManaCost, less: &ManaCost, first: &[Color]) -> ManaCost {
    let mut generic = cost.generic();
    let mut left_over = 0_u32;
    let mut rest: Vec<ManaSymbol> = cost
        .symbols()
        .iter()
        .copied()
        .filter(|symbol| !matches!(symbol, ManaSymbol::Generic(_)))
        .collect();
    let mut typed = Vec::new();
    for symbol in less.symbols() {
        match symbol {
            ManaSymbol::Generic(n) => {
                left_over = left_over.saturating_add(n.saturating_sub(generic));
                generic = generic.saturating_sub(*n);
            }
            ManaSymbol::Colored(_) | ManaSymbol::Colorless => typed.push(*symbol),
            _ => {}
        }
    }
    let left = cls3_taken(&mut rest, typed.into_iter(), |have, less| have == less);
    let mut left = cls3_taken(&mut rest, left.into_iter(), |have, less| {
        !have.can_pay_life() && cls3_half(have, less)
    });
    let from_generic = u32::try_from(left.len()).unwrap_or(u32::MAX).min(generic);
    generic -= from_generic;
    left.drain(..usize::try_from(from_generic).unwrap_or(left.len()));
    let left = cls3_taken(&mut rest, left.into_iter(), cls3_half);
    left_over = left_over.saturating_add(u32::try_from(left.len()).unwrap_or(u32::MAX));
    let half_paid = off_mono_hybrids(&mut rest, left_over, first);
    ManaCost::from_symbols(rest).with(ManaSymbol::Generic(generic.saturating_add(half_paid)))
}

/// Takes `less` generic mana off the monocolored hybrid symbols of `rest`, as if each were paid with its two generic mana,
/// and returns the generic mana that stays of the last one. A symbol less two is free, and one less one is a generic mana,
/// which its color pays too, so nothing a player could pay with the colors alone is lost. The colors in `first` go first.
fn off_mono_hybrids(rest: &mut Vec<ManaSymbol>, less: u32, first: &[Color]) -> u32 {
    let place = |color: &Color| first.iter().position(|one| one == color);
    let mut left = less;
    while left > 0
        && let Some((at, _)) = rest
            .iter()
            .enumerate()
            .filter_map(|(at, symbol)| match symbol {
                ManaSymbol::MonoHybrid(color) => Some((at, place(color))),
                _ => None,
            })
            .min_by_key(|(_, place)| *place)
    {
        rest.remove(at);
        if left == 1 {
            return 1;
        }
        left -= 2;
    }
    0
}

#[cfg(test)]
mod tests {
    //! Goal: a cost reduction takes generic mana from the generic part down to nothing and a colored symbol from a
    //! matching symbol, hybrid ones among them, else from the generic part unless it reduces colored mana only, an increase adds its mana beside every kind of symbol, and a modifier's mana is repeated
    //! as often as it counts.
    use rstest::rstest;

    use super::*;

    fn cost(text: &str) -> ManaCost {
        ManaCost::parse(text).unwrap()
    }

    #[rstest]
    #[case::one_generic("{2}{R}", "{1}", "{1}{R}")]
    #[case::all_generic("{2}{R}", "{2}", "{R}")]
    #[case::floor_at_zero_generic("{2}{R}", "{5}", "{R}")]
    #[case::nothing_generic_to_take("{R}{R}", "{1}", "{R}{R}")]
    #[case::to_nothing("{2}", "{2}", "")]
    #[case::the_color_it_names("{1}{R}{G}", "{R}", "{1}{G}")]
    #[case::a_color_the_cost_lacks("{2}{G}", "{R}", "{1}{G}")]
    #[case::every_color("{7}{U}{U}", "{W}{U}{B}{R}{G}", "{3}{U}")]
    #[case::color_then_generic("{2}{U}", "{U}{U}", "{1}")]
    #[case::down_to_the_colors("{R}{R}", "{U}{U}", "{R}{R}")]
    #[case::only_one_symbol_of_a_color("{R}{R}", "{R}", "{R}")]
    #[case::colorless("{1}{C}", "{C}", "{1}")]
    #[case::generic_and_color("{3}{R}", "{1}{R}", "{2}")]
    #[case::hybrid_stays("{2}{W/U}", "{2}", "{W/U}")]
    #[case::the_half_of_a_hybrid("{W/U}", "{W}", "")]
    #[case::the_half_before_the_generic("{1}{W/U}", "{U}", "{1}")]
    #[case::the_plain_symbol_first("{W}{W/U}", "{W}", "{W/U}")]
    #[case::the_color_of_a_mono_hybrid("{1}{2/W}", "{W}", "{1}")]
    #[case::the_colorless_half("{1}{C/W}", "{C}", "{1}")]
    #[case::no_half_that_fits("{1}{W/U}", "{R}", "{W/U}")]
    #[case::a_phyrexian_when_nothing_else_is_left("{W/P}", "{W}", "")]
    #[case::phyrexian_stays("{1}{W/P}", "{1}", "{W/P}")]
    #[case::the_generic_before_a_phyrexian("{1}{W/P}", "{W}", "{W/P}")]
    #[case::mono_hybrid_stays("{2/W}{1}", "{1}", "{2/W}")]
    #[case::one_off_a_mono_hybrid("{2/B}{2/B}{2/B}", "{1}", "{1}{2/B}{2/B}")]
    #[case::two_off_a_mono_hybrid("{2/B}{2/B}{2/B}", "{2}", "{2/B}{2/B}")]
    #[case::more_than_the_mono_hybrids("{2/B}{R}", "{5}", "{R}")]
    #[case::generic_before_the_mono_hybrid("{1}{2/B}", "{2}", "{1}")]
    fn a_reduction_takes_what_it_names(
        #[case] before: &str,
        #[case] less: &str,
        #[case] after: &str,
    ) {
        assert_eq!(reduced(&cost(before), &cost(less)), cost(after));
    }

    #[rstest]
    #[case::plain("{1}{B}{B}", "{1}{B/P}{B/P}")]
    #[case::another_color("{2}{R}", "{2}{R}")]
    #[case::generic("{3}", "{3}")]
    #[case::the_half_of_a_hybrid("{1}{W/B}{B/G}", "{1}{W/B/P}{B/G/P}")]
    #[case::a_hybrid_of_other_colors("{W/U}", "{W/U}")]
    #[case::the_color_of_a_monocolored_hybrid("{2/B}{2/W}", "{2/B/P}{2/W}")]
    #[case::the_color_of_a_colorless_hybrid("{C/B}{C/W}", "{C/B/P}{C/W}")]
    #[case::phyrexian_already("{B/P}", "{B/P}")]
    fn two_life_for_a_color_pays_each_symbol_that_can_be_that_color(
        #[case] before: &str,
        #[case] after: &str,
    ) {
        let paid = cost(before).with_phyrexian(mtg_core::color::Color::Black);
        assert_eq!(paid, cost(after));
        assert_eq!(paid.with_phyrexian(mtg_core::color::Color::Black), paid);
    }

    #[rstest]
    #[case::the_color("{2}{U}", "{U}", "{2}")]
    #[case::a_color_the_cost_lacks("{3}{R}", "{U}", "{3}{R}")]
    #[case::one_of_two("{2}{R}", "{B}{R}", "{2}")]
    #[case::twice_the_color("{2}{U}", "{U}{U}", "{2}")]
    #[case::the_half_of_a_hybrid("{1}{U/R}", "{U}", "{1}")]
    #[case::both_halves_of_two("{2}{W/U}{W/U}", "{W}{U}{B}{R}{G}", "{2}")]
    #[case::one_color_of_two_hybrids("{2}{W/U}{W/U}", "{W}", "{2}{W/U}")]
    #[case::the_halves_that_go_together("{W/U}{W/B}", "{W}{U}", "")]
    #[case::the_halves_in_the_other_order("{W/B}{W/U}", "{U}{W}", "")]
    #[case::the_plain_symbol_first("{W/U}{W}", "{W}", "{W/U}")]
    #[case::a_mono_hybrid("{2/B}{2/B}", "{B}", "{2/B}")]
    #[case::a_phyrexian("{1}{B/P}", "{B}", "{1}")]
    #[case::a_hybrid_before_a_phyrexian("{B/P}{B/R}", "{B}", "{B/P}")]
    #[case::no_half_that_fits("{1}{W/U}", "{R}", "{1}{W/U}")]
    fn a_reduction_of_colored_mana_alone_takes_no_generic(
        #[case] before: &str,
        #[case] less: &str,
        #[case] after: &str,
    ) {
        assert_eq!(reduced_colored(&cost(before), &cost(less)), cost(after));
    }

    #[rstest]
    #[case::none("{1}", 0, "")]
    #[case::once("{1}", 1, "{1}")]
    #[case::three_times("{1}", 3, "{3}")]
    #[case::a_color_three_times("{R}", 3, "{R}{R}{R}")]
    #[case::mixed_twice("{1}{U}", 2, "{2}{U}{U}")]
    fn a_modifier_changes_the_cost_as_often_as_it_counts(
        #[case] unit: &str,
        #[case] times: u32,
        #[case] expected: &str,
    ) {
        let unit: ManaCostX = unit.parse().unwrap();
        assert_eq!(repeated(&unit, times), cost(expected));
    }

    #[rstest]
    #[case::generic("{R}", "{1}", "{1}{R}")]
    #[case::beside_generic("{2}{R}", "{1}", "{3}{R}")]
    #[case::a_color("{2}{R}", "{U}", "{2}{U}{R}")]
    #[case::beside_hybrid("{W/U}", "{2}", "{2}{W/U}")]
    #[case::beside_phyrexian("{1}{G/P}", "{1}", "{2}{G/P}")]
    #[case::onto_nothing("", "{1}", "{1}")]
    fn an_increase_adds_its_mana(#[case] before: &str, #[case] more: &str, #[case] after: &str) {
        assert_eq!(joined(cost(before), &cost(more)), cost(after));
    }

    /// Seat 0 holds the Viper, "{5}{B}: this spell costs {1} less for each permanent sacrificed this way (X)", and
    /// seat 1 controls a Bystander with "creature spells cost {1} less for each X".
    fn ep22_game() -> (GameState, ObjectId) {
        let own =
            r#"{"CostModifier":{"applies_to":["This"],"change":"Reduce","mana":"{1}","per":"X"}}"#;
        let others = r#"{"CostModifier":{"applies_to":[{"Type":"Creature"}],"change":"Reduce","mana":"{1}","per":"X"}}"#;
        let viper = mtg_cards::CardDefinition::new("Viper")
            .with_type(mtg_core::card::CardType::Creature)
            .with_power_toughness(3, 3)
            .with_rules(serde_json::from_str(own).unwrap());
        let bystander = mtg_cards::CardDefinition::new("Bystander")
            .with_type(mtg_core::card::CardType::Enchantment)
            .with_rules(serde_json::from_str(others).unwrap());
        let game = crate::fixtures::state(
            vec![vec![std::sync::Arc::new(viper)], vec![]],
            vec![vec![], vec![std::sync::Arc::new(bystander)]],
        );
        let spell = game
            .objects()
            .find(|o| o.card().name == "Viper")
            .unwrap()
            .id();
        (game, spell)
    }

    #[rstest]
    #[case::none_sacrificed(None, "{5}{B}")]
    #[case::x_of_zero(Some(0), "{5}{B}")]
    #[case::two_sacrificed(Some(2), "{3}{B}")]
    #[case::more_than_the_generic(Some(9), "{B}")]
    fn ep22_a_spell_s_own_modifier_reads_the_x_it_announces(
        #[case] x: Option<u32>,
        #[case] expected: &str,
    ) {
        let (game, spell) = ep22_game();
        let choices = Choices {
            x,
            ..Choices::default()
        };
        let found = modified(
            &game,
            PlayerId(0),
            spell,
            &[],
            &choices,
            Some(cost("{5}{B}")),
            None,
        );
        assert_eq!(found, Some(cost(expected)));
    }

    /// A spell of {9} with `per` or `condition` for its own reduction, one of three cards in the zone it is cast from,
    /// beside a creature as large as its controller's hand.
    #[rstest]
    #[case::cards_in_hand(r#""per":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}"#, false, "{7}")]
    #[case::the_graveyard_from_the_hand(
        r#""per":{"Count":[{"In":"Graveyard"},{"OwnedBy":"You"}]}"#,
        false,
        "{9}"
    )]
    #[case::cards_in_the_graveyard(
        r#""per":{"Count":[{"In":"Graveyard"},{"OwnedBy":"You"}]}"#,
        true,
        "{7}"
    )]
    #[case::the_hand_from_the_graveyard(
        r#""per":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}"#,
        true,
        "{9}"
    )]
    #[case::the_greatest_power(
        r#""per":{"Greatest":{"of":[{"Type":"Creature"},{"In":"Battlefield"}],"stat":"Power"}}"#,
        false,
        "{7}"
    )]
    #[case::three_cards_there(r#""condition":{"Compare":{"left":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"op":"Ge","right":3}}"#, false, "{9}")]
    #[case::two_cards_there(r#""condition":{"Compare":{"left":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"op":"Ge","right":2}}"#, false, "{8}")]
    fn the_spell_is_no_card_of_the_zone_it_is_cast_from(
        #[case] reads: &str,
        #[case] graveyard: bool,
        #[case] expected: &str,
    ) {
        let own = format!(
            r#"{{"CostModifier":{{"applies_to":["This"],"change":"Reduce","mana":"{{1}}",{reads}}}}}"#
        );
        let spell = mtg_cards::CardDefinition::new("Spell")
            .with_type(mtg_core::card::CardType::Creature)
            .with_power_toughness(1, 1)
            .with_rules(serde_json::from_str(&own).unwrap());
        let size = r#"{"Static":{"affected":"This","mods":[{"SetPT":{"power":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"toughness":9}}]}}"#;
        let sized = mtg_cards::CardDefinition::new("Sized")
            .with_type(mtg_core::card::CardType::Creature)
            .with_power_toughness(0, 9)
            .with_rules(serde_json::from_str(size).unwrap());
        let other = |n: usize| crate::fixtures::creature(&format!("Other {n}"), 1, 1);
        let mut game = crate::fixtures::state(
            vec![vec![std::sync::Arc::new(spell), other(1), other(2)], vec![]],
            vec![vec![std::sync::Arc::new(sized)], vec![]],
        );
        let me = PlayerId(0);
        if graveyard {
            for id in game.zone(Zone::Hand(me)).to_vec() {
                let event = crate::events::Event::ZoneChanged {
                    object: id,
                    from: Zone::Hand(me),
                    to: Zone::Graveyard(me),
                    cause: crate::events::ZoneCause::Moved,
                };
                crate::fold::apply_event(&mut game, &event).unwrap();
            }
        }
        let id = game
            .objects()
            .find(|object| object.card().name == "Spell")
            .unwrap()
            .id();
        let choices = Choices::default();
        let found = modified(&game, me, id, &[], &choices, Some(cost("{9}")), None);
        assert_eq!(found, Some(cost(expected)));
    }
}
