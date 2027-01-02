//! `Effect::CopySpell`: copies of spells on the stack are put on the stack above them (CR 707.10).

use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::modify::Modification;
use mtg_cards::refs::Ref;
use mtg_core::ids::{ObjectId, PlayerId};

use super::retarget::{Original, Retargeted, retarget};
use super::wrong_effect;
use crate::choose::{ChoiceOption, Choices, Questions, Stop, Target};
use crate::copies::{KeptSpell, SpellCopy};
use crate::events::Event;
use crate::object::ObjectKind;
use crate::r114_sole_target::{SpellSeen, r114_sole_target};
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::zones::Zone;

/// Each spell the effect names that is still on the stack is copied `count` times, one copy after the other, so the last
/// copy is on top. A copy is not cast: no cast trigger sees it, nothing is paid and no `SpellCast` is logged. It is a
/// token spell with the copiable values of the face the spell is in use as (CR 707.10, 707.8) and the exceptions of the
/// effect, and the modes, X, optional costs and targets of the original. The player `who` names (the controller of the effect by default) controls it and,
/// when the effect lets them, may choose new targets for it (`retarget`). A spell that has left the stack or is an
/// ability is passed over, except the source spell of a delayed ability that kept it ("copy this spell", epic): the copy
/// is made from the spell as it resolved (`copy_kept`).
///
/// A step with k questions runs k + 1 times; every copy's questions are read from the journal in the order of the copies.
/// A replacement that adds copies (`ReplaceWhen::CopiesSpell`) adds them after the others, each with new targets.
#[allow(clippy::too_many_lines)]
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::CopySpell {
        who,
        what,
        count,
        new_targets,
        except,
        each_target,
        each_player,
    } = effect
    else {
        return Err(wrong_effect("CopySpell"));
    };
    let state = cx.state();
    let Some(player) = cx
        .scope
        .players(who)?
        .into_iter()
        .find(|player| state.is_alive(*player))
    else {
        return Ok(Run::events(Vec::new()));
    };
    let copies = u32::try_from(cx.times(count)?).unwrap_or(u32::MAX);
    // A copy of a spell one or more times may be replaced by more copies, each with new targets (Twinning Staff).
    let added = if copies > 0 || each_target.is_some() {
        crate::replace::r5516_copies::r5516_added_copies(state, player)?
    } else {
        0
    };
    let spells: Vec<_> = cx
        .scope
        .r603_stack_objects(what)?
        .into_iter()
        .filter(|spell| spell.zone() == Zone::Stack && spell.kind() != ObjectKind::Ability)
        .filter(|spell| !r302_uncopyable(spell.card()))
        .collect();
    if spells.is_empty()
        && let Some(kept) = left_spell(cx, what)?
    {
        let each = each_target.as_ref().map(|at| (at, *each_player));
        return copy_kept(
            cx,
            player,
            kept,
            (copies, added),
            *new_targets,
            each,
            except,
        );
    }
    let mut answers = cx.journal().iter();
    let mut planned = Vec::new();
    for spell in &spells {
        // An Aura, bestowed or mutating spell holds its one announced target outside a `Spell` ability (CR 303.4a,
        // 702.103b, 702.140a); its copy may choose a new one like any spell (CR 707.10c).
        let target_rules = crate::resolve::spell_target_rules(state, spell.id());
        let mut made = copies;
        if let Some(selector) = each_target {
            let Some(ability) = &target_rules else {
                continue;
            };
            let seen = SpellSeen {
                origin: spell.reference(),
                ability: &**ability,
                choices: spell.choices(),
                judge: crate::characteristics::controller_of(state, spell.id()).unwrap_or(player),
            };
            let choices = each_target_choices(cx, (player, *each_player), seen, selector)?;
            let choices = match in_order(cx, player, &mut answers, choices) {
                Ok(choices) => choices,
                Err(stop) => return Stop::settle(Err(stop)),
            };
            made = u32::try_from(choices.len()).unwrap_or(u32::MAX);
            planned.extend(choices.into_iter().map(|choices| (*spell, choices, false)));
            if made == 0 {
                continue;
            }
        }
        let start = if each_target.is_some() { made } else { 0 };
        let total = if made > 0 {
            made.saturating_add(added)
        } else {
            0
        };
        for n in start..total {
            // An added copy may always get new targets.
            let new_targets = *new_targets || n >= made;
            // A permanent spell with no target announces what the original did.
            let (choices, chose) = if let Some(ability) = &target_rules {
                let original = Original {
                    id: spell.id(),
                    name: spell.card().name.as_str(),
                    choices: spell.choices(),
                    ability,
                    origin: spell.reference(),
                    cause: None,
                };
                match retarget(cx, player, &mut answers, original, new_targets)? {
                    (Retargeted::Ask(decision), _) => return Ok(Run::Ask(decision)),
                    (Retargeted::Done(choices), chose) => (choices, chose),
                }
            } else {
                let mut choices = spell.choices().clone();
                choices.forget_cost_picks();
                (choices, false)
            };
            planned.push((*spell, choices, chose));
        }
    }
    if answers.next().is_some() {
        return Err(ResolveError::Invalid(
            "an answer was given to a copy of a spell that was not asked".into(),
        ));
    }
    let mut events = Vec::with_capacity(planned.len());
    for (id, (spell, mut choices, chose_targets)) in (state.next_object().get()..).zip(planned) {
        let (mut definition, parts) = crate::copies::spell_values(spell);
        for modification in except {
            if !definition.except(&r116_fixed(cx, modification)?) {
                return Err(ResolveError::Unsupported("Effect.CopySpell.Except"));
            }
        }
        // A definition of the part the spell is in use as leaves the copy in use as a part of nothing.
        if !parts {
            choices.face = None;
        }
        events.push(Event::SpellCopied(Box::new(SpellCopy {
            object: ObjectId(id),
            of: spell.reference(),
            controller: player,
            definition: Arc::new(definition),
            choices,
            chose_targets,
            left: false,
        })));
    }
    Ok(Run::Done {
        events,
        bound: Vec::new(),
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}

/// The spell the resolving delayed ability kept as it was set up, when its source spell has left the stack (epic).
fn kept_spell<'a>(cx: &'a Cx<'_>) -> Option<&'a KeptSpell> {
    let state = cx.state();
    let id = state.object(cx.resolving.object())?.ability()?.delayed()?;
    state
        .delayed()
        .iter()
        .find(|waiting| waiting.id() == id)?
        .kept()
}

/// The spell `what` names as it last was on the stack, when it has left it: the one a delayed ability kept of its source
/// ("copy this spell", epic), else the one the turn kept ("copy that spell" after another effect returned it to its
/// owner's hand). The copy is made by last known information (CR 608.2h, 707.10).
fn left_spell<'a>(cx: &'a Cx<'_>, what: &Ref) -> Result<Option<&'a KeptSpell>, ResolveError> {
    if *what == Ref::This
        && let Some(kept) = kept_spell(cx)
    {
        return Ok(Some(kept));
    }
    let left = &cx.state().tallies.left_spells;
    Ok(cx
        .scope
        .r603_stack_refs(what)?
        .into_iter()
        .find_map(|named| left.iter().rev().find(|kept| kept.of == named)))
}

/// Whether the spell says "This spell can't be copied." (CR 707.10): no effect makes a copy of it.
pub(super) fn r302_uncopyable(definition: &mtg_cards::CardDefinition) -> bool {
    crate::ability_reader::printed_rules(definition).any(|rule| {
        matches!(
            &**rule,
            Ability::Rule {
                rule: mtg_cards::modify::GameRule::CantBeCopied,
                ..
            }
        )
    })
}

/// An exception of a copy with its amounts counted as the copy is made ("has starting loyalty X", CR 707.9b): the copy's
/// characteristics are fixed values.
fn r116_fixed(cx: &Cx<'_>, modification: &Modification) -> Result<Modification, ResolveError> {
    let fixed =
        |amount: &mtg_cards::value::Amount| -> Result<mtg_cards::value::Amount, ResolveError> {
            Ok(mtg_cards::value::Amount::Fixed(
                i32::try_from(cx.scope.amount(amount)?.max(0)).unwrap_or(i32::MAX),
            ))
        };
    Ok(match modification {
        Modification::SetLoyalty(amount) => Modification::SetLoyalty(fixed(amount)?),
        Modification::SetPT { power, toughness } => Modification::SetPT {
            power: fixed(power)?,
            toughness: fixed(toughness)?,
        },
        other => other.clone(),
    })
}

/// Copies of the spell a delayed ability kept, `copies` of them and `added` more with new targets, made the way copies of a spell on the stack are: with the
/// exceptions of the effect, and the modes, X and targets of the original, which the controller may change when the effect
/// lets them, or the targets `each` names as [`each_target_choices`] says. The copy goes on top of the stack
/// (CR 702.50a, 707.10).
fn copy_kept(
    cx: &Cx<'_>,
    player: PlayerId,
    kept: &KeptSpell,
    (copies, added): (u32, u32),
    new_targets: bool,
    each: Option<(&mtg_cards::refs::Selector, bool)>,
    except: &[Modification],
) -> Result<Run, ResolveError> {
    let state = cx.state();
    if r302_uncopyable(&kept.definition) {
        return Ok(Run::events(Vec::new()));
    }
    let mut definition = (*kept.definition).clone();
    for modification in except {
        if !definition.except(&r116_fixed(cx, modification)?) {
            return Err(ResolveError::Unsupported("Effect.CopySpell.Except"));
        }
    }
    let ability = crate::ability_reader::printed_rules(&kept.definition)
        .find(|rule| matches!(***rule, Ability::Spell { .. }));
    let mut answers = cx.journal().iter();
    let mut planned = Vec::new();
    let mut start = 0;
    if let (Some((selector, players)), Some(ability)) = (each, ability) {
        let seen = SpellSeen {
            origin: kept.of,
            ability: &**ability,
            choices: &kept.choices,
            judge: player,
        };
        let choices = each_target_choices(cx, (player, players), seen, selector)?;
        let choices = match in_order(cx, player, &mut answers, choices) {
            Ok(choices) => choices,
            Err(stop) => return Stop::settle(Err(stop)),
        };
        start = u32::try_from(choices.len()).unwrap_or(u32::MAX);
        planned.extend(choices.into_iter().map(|choices| (choices, false)));
    }
    let copies = if each.is_some() { start } else { copies };
    let total = if copies > 0 {
        copies.saturating_add(added)
    } else {
        0
    };
    for n in start..total {
        let planned_copy = if let Some(ability) = ability {
            let original = Original {
                id: kept.of.id,
                name: kept.definition.name.as_str(),
                choices: &kept.choices,
                ability,
                origin: kept.of,
                cause: None,
            };
            match retarget(
                cx,
                player,
                &mut answers,
                original,
                new_targets || n >= copies,
            )? {
                (Retargeted::Ask(decision), _) => return Ok(Run::Ask(decision)),
                (Retargeted::Done(choices), chose) => (choices, chose),
            }
        } else {
            (kept.choices.clone(), false)
        };
        planned.push(planned_copy);
    }
    if answers.next().is_some() {
        return Err(ResolveError::Invalid(
            "an answer was given to a copy of a spell that was not asked".into(),
        ));
    }
    let definition = Arc::new(definition);
    let events = (state.next_object().get()..)
        .zip(planned)
        .map(|(id, (choices, chose_targets))| {
            Event::SpellCopied(Box::new(SpellCopy {
                object: ObjectId(id),
                of: kept.of,
                controller: player,
                definition: Arc::clone(&definition),
                choices,
                chose_targets,
                left: true,
            }))
        })
        .collect();
    Ok(Run::Done {
        events,
        bound: Vec::new(),
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}

/// The choices of the copies of `spell` "for each other object `selector` names that the spell could target" (CR 707.10c):
/// a spell whose targets are all one object (once, or in several places: "if all of those targets are" that creature)
/// gets one copy for each such other object that is a legal target in each of those places, and each copy targets a
/// different one there; each other player it could target gets one too when `players` is set. What the spell could target
/// is judged for the spell's controller, whoever controls the copies; "the copy targets ~" names the target of the copy,
/// so it is judged for `player`, who controls that (CR 109.5, 707.10e).
/// A spell with no target or with two different ones gets none.
pub(super) fn each_target_choices(
    cx: &Cx<'_>,
    (player, players): (mtg_core::ids::PlayerId, bool),
    mut seen: SpellSeen<'_, &Ability>,
    selector: &mtg_cards::refs::Selector,
) -> Result<Vec<(Target, Choices)>, ResolveError> {
    use mtg_cards::refs::Pred;
    let state = cx.state();
    if let [Pred::This | Pred::Is(_)] = &selector.0[..] {
        seen.judge = player;
    }
    let Some(sole) = r114_sole_target(state, &seen) else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for target in &sole.legal {
        let wanted = match target {
            Target::Object(object) => cx.scope.selects(selector, *object)?,
            Target::Player(_) => players,
        };
        if *target == sole.only || !wanted {
            continue;
        }
        found.push((*target, sole.retargeted(seen.choices, *target)));
    }
    Ok(found)
}

/// The copies "for each other" target in the order they go on the stack: `player`, who controls them, says which
/// resolves first (CR 405.3, 707.10). Those for permanents are put in order by what they target; while a copy for a
/// player is left, the player then says which of the copies resolves next, or that those for permanents all do.
pub(super) fn in_order(
    cx: &Cx<'_>,
    player: PlayerId,
    answers: &mut std::slice::Iter<'_, (PlayerId, crate::choose::Choice)>,
    copies: Vec<(Target, Choices)>,
) -> Result<Vec<Choices>, Stop> {
    let mut questions = Questions::from_rest(cx, answers.clone());
    let (mut on_objects, mut on_players): (Vec<_>, Vec<_>) = copies
        .into_iter()
        .partition(|(target, _)| target.object().is_some());
    if on_objects.len() > 1 {
        let text = "Put the copies in order by what they target: the first one resolves first.";
        let ids: Vec<ObjectId> = (on_objects.iter())
            .filter_map(|(target, _)| target.object().map(|object| object.id))
            .collect();
        let order = questions.order(player, ids, text.to_owned())?;
        on_objects.sort_by_key(|(target, _)| {
            target
                .object()
                .and_then(|object| order.iter().position(|id| *id == object.id))
        });
    }
    let mut first_to_last = Vec::with_capacity(on_objects.len() + on_players.len());
    while !on_players.is_empty() && on_objects.len() + on_players.len() > 1 {
        // Of several permanents the whole rest or the next one; then each player.
        let mut options = Vec::new();
        if on_objects.len() > 1 {
            options.push(ChoiceOption::Label(
                "All the copies for permanents".to_owned(),
            ));
        }
        if let Some((Target::Object(next), _)) = on_objects.first() {
            let name = cx
                .state()
                .object(next.id)
                .map_or_else(String::new, |object| object.card().name.clone());
            options.push(ChoiceOption::Label(format!("The copy for {name}")));
        }
        let before = options.len();
        options.extend(on_players.iter().filter_map(|(target, _)| match target {
            Target::Player(aimed) => Some(ChoiceOption::Player(*aimed)),
            Target::Object(_) => None,
        }));
        let text = "Choose what the copy that resolves next targets.";
        let picked = questions.option(player, options, text.to_owned())?;
        match picked.checked_sub(before) {
            Some(at) => first_to_last.push(on_players.remove(at)),
            None if picked == 0 && before > 1 => first_to_last.append(&mut on_objects),
            None => first_to_last.push(on_objects.remove(0)),
        }
    }
    first_to_last.append(&mut on_objects);
    first_to_last.append(&mut on_players);
    *answers = questions.rest();
    Ok(first_to_last
        .into_iter()
        .rev()
        .map(|(_, choices)| choices)
        .collect())
}
