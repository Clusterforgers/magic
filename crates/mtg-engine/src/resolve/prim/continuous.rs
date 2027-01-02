//! `Effect::Continuous`: a continuous effect begins (CR 611.2).

use std::sync::Arc;

use mtg_cards::ability::{Ability, Limit};
use mtg_cards::effect::Effect;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::Modification as Wanted;
use mtg_cards::refs::{Pred, Ref, Selector as PickSelector};
use mtg_cards::value::Amount;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::ids::{EffectId, ObjectId, PlayerId};

use super::wrong_effect;
use crate::choose::{ChoiceOption, OptionChooser, Optioned, pick_options};
use crate::effects::{Borrowed, ContinuousEffect, Modification, Selector};
use crate::events::Event;
use crate::object::{Chosen, GameObject, ObjectRef};
use crate::r111_lent::Lend;
use crate::resolve::{Cx, ResolveError, Run, Scope};
use crate::state::GameState;
use crate::text_change::TextWord;
use crate::zones::Zone;

/// The colours a player may choose, in the order of the five-colour wheel.
const COLORS: [Color; 5] = [
    Color::White,
    Color::Blue,
    Color::Black,
    Color::Red,
    Color::Green,
];

/// The card types a player may choose for "protection from the card type of your choice".
const CARD_TYPES: [CardType; 9] = [
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Instant,
    CardType::Kindred,
    CardType::Land,
    CardType::Planeswalker,
    CardType::Sorcery,
];

/// The player a "for as long as they're the monarch" effect follows, read as it begins; none for any other duration.
fn anchor(
    cx: &Cx<'_>,
    duration: &mtg_cards::modify::Duration,
) -> Result<Option<PlayerId>, ResolveError> {
    Ok(match duration {
        mtg_cards::modify::Duration::WhileMonarch(who) => cx.scope.players(who)?.first().copied(),
        _ => None,
    })
}

/// The duration with the attachment an `R6112bWhileAttached` effect follows fixed as the object it is now, and the player
/// a condition of `R113While` names fixed as that seat (CR 611.2b); any other duration as it is.
fn r6112b_fixed(
    cx: &Cx<'_>,
    duration: mtg_cards::modify::Duration,
) -> Result<mtg_cards::modify::Duration, ResolveError> {
    // The condition of `R113While` is read after this resolution, which alone knows the player a name of it stands for.
    if let mtg_cards::modify::Duration::R113While(held) = &duration {
        let fixed = serde_json::to_value(held).ok().and_then(|mut value| {
            super::rule::fix_named_player(&cx.scope, &mut value)
                .then(|| serde_json::from_value(value).ok())
                .flatten()
        });
        return Ok(fixed.map_or(duration, mtg_cards::modify::Duration::R113While));
    }
    let mtg_cards::modify::Duration::R6112bWhileAttached(by) = &duration else {
        return Ok(duration);
    };
    Ok(match cx.scope.objects(by)?.first() {
        Some(attachment) => mtg_cards::modify::Duration::R6112bWhileAttached(Box::new(
            Ref::R111Object(attachment.id),
        )),
        None => duration,
    })
}

/// The players the effects are begun for, each with the objects of theirs: the controller of the resolving spell or
/// ability for every object, or for `DuringItsControllersNextTurn` the controller of each object as the effect begins,
/// whose next turn it waits for.
fn l294_turn_holders(
    cx: &Cx<'_>,
    duration: &mtg_cards::modify::Duration,
    named: &[ObjectRef],
) -> Vec<(PlayerId, Vec<ObjectRef>)> {
    if !matches!(
        duration,
        mtg_cards::modify::Duration::DuringItsControllersNextTurn
            | mtg_cards::modify::Duration::UntilItsControllersNextUntapStep
    ) {
        return vec![(cx.controller(), named.to_vec())];
    }
    let mut holders: Vec<(PlayerId, Vec<ObjectRef>)> = Vec::new();
    for object in named {
        let player = crate::characteristics::controller_of(cx.state(), object.id)
            .unwrap_or_else(|| cx.controller());
        match holders.iter_mut().find(|(held, _)| *held == player) {
            Some((_, objects)) => objects.push(*object),
            None => holders.push((player, vec![*object])),
        }
    }
    holders
}

/// Each modification becomes one effect that applies to the permanents the reference names now and to no other object,
/// whatever happens to the set later (CR 611.2c). The effects take consecutive timestamps in the order of the card's
/// text (CR 613.7), and their amounts are worked out now. Naming no permanent begins nothing. A modification the engine
/// does not run refuses by name.
/// Whether the change takes all abilities away, the mana abilities kept or not.
const fn loses_abilities(wanted: &Wanted) -> bool {
    matches!(
        wanted,
        Wanted::LoseAbilities | Wanted::LoseAbilitiesExceptMana
    )
}

/// The objects the effect names as it begins: permanents and spells (what a spell gains stays with the permanent it
/// becomes, CR 608.3, `follow_spell`), and cards in a graveyard, in exile when it only adds keywords ("gains flashback
/// until end of turn", "If you do, it has affinity for artifacts" of a card cast from exile) or the permission to be cast
/// from there, or in a hand ("its foretell
/// cost is its mana cost reduced by {2}").
fn named_objects(
    cx: &Cx<'_>,
    affected: &mtg_cards::refs::Ref,
    mods: &[Wanted],
) -> Result<Vec<ObjectRef>, ResolveError> {
    let keywords_only = mods
        .iter()
        .all(|wanted| matches!(wanted, Wanted::AddKeyword(_)));
    // An exiled card gains an ability that works from exile ("If you do, it gains 'Whenever a land you control enters,
    // if ~ is exiled, ...'"): it keeps it while it stays there.
    let r112_works_in_exile = mods.iter().all(|wanted| {
        matches!(wanted, Wanted::GrantAbility(granted)
            if matches!(&**granted, mtg_cards::ability::Ability::Triggered { from: mtg_cards::refs::ZoneKind::Exile, .. }
                | mtg_cards::ability::Ability::Activated { from: mtg_cards::refs::ZoneKind::Exile, .. }
                | mtg_cards::ability::Ability::CostModifier { .. }))
    });
    // A card gains the permission to be cast from where it lies ("Each legendary card in your graveyard gains 'You may
    // play this card from your graveyard'").
    let permitted = |zone: Zone| {
        mods.iter().all(|wanted| {
            matches!(wanted, Wanted::GrantAbility(granted)
                if matches!(&**granted, mtg_cards::ability::Ability::Rule {
                    rule: mtg_cards::modify::GameRule::MayCast(_), from, ..
                } if matches!((from, zone),
                    (mtg_cards::refs::ZoneKind::Graveyard, Zone::Graveyard(_))
                        | (mtg_cards::refs::ZoneKind::Exile, Zone::Exile))))
        })
    };
    Ok(cx
        .scope
        .live_objects(affected)?
        .into_iter()
        .filter(|object| {
            matches!(object.zone(), Zone::Battlefield | Zone::Stack)
                || (keywords_only
                    && matches!(
                        object.zone(),
                        Zone::Graveyard(_) | Zone::Exile | Zone::Hand(_)
                    ))
                || (r112_works_in_exile && object.zone() == Zone::Exile)
                || permitted(object.zone())
        })
        .map(GameObject::reference)
        .collect())
}

/// The objects of `named` that can have what `modification` gives: no effect begins that gives a keyword to an object that
/// can't have it, so the object is without it once the lock ends too (CR 113.11).
fn rul5_can_have(
    state: &GameState,
    named: &[ObjectRef],
    modification: &Modification,
) -> Vec<ObjectRef> {
    let Modification::AddKeyword(given) = modification else {
        return named.to_vec();
    };
    let locked = |object: &ObjectRef| {
        state.layers().get(object.id).is_some_and(|held| {
            held.applied.iter().any(|applied| {
                matches!(&applied.modification, Modification::LockKeyword(keyword) if crate::keywords::goes_with(keyword, given))
            })
        })
    };
    named
        .iter()
        .filter(|object| !locked(object))
        .copied()
        .collect()
}

pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::Continuous {
        affected,
        mods,
        duration,
    } = effect
    else {
        return Err(wrong_effect("Continuous"));
    };
    let state = cx.state();
    let named = named_objects(cx, affected, mods)?;
    let arriving = mods
        .iter()
        .any(restricts)
        .then(|| arriving(cx, affected, duration))
        .flatten();
    if named.is_empty() && arriving.is_none() {
        return Ok(Run::events(Vec::new()));
    }
    let mut chosen = match pick_options(cx, &choosers(cx, mods))? {
        Optioned::Ask(decision) => return Ok(Run::Ask(decision)),
        Optioned::Done(taken) => taken.into_iter(),
    };
    let mut events = spells_taken(cx, &named, mods)?;
    // The loss of all abilities takes the first timestamp of the effect, so what the same effect gives stays whatever the
    // order of its list (CR 613.1f).
    let (lost, kept): (Vec<_>, Vec<_>) = mods.iter().partition(|wanted| loses_abilities(wanted));
    let mut modifications = Vec::new();
    for wanted in lost.into_iter().chain(kept) {
        let modification = match wanted {
            Wanted::AddProtectionFromChosenColor => {
                let color = chosen
                    .next()
                    .and_then(|(_, index)| COLORS.get(index).copied())
                    .ok_or_else(|| ResolveError::Invalid("no color was chosen".into()))?;
                Modification::AddKeyword(Keyword::Protection(PickSelector(vec![Pred::Color(
                    color,
                )])))
            }
            Wanted::AddProtectionFromChosenCardType => {
                let card_type = chosen
                    .next()
                    .and_then(|(_, index)| CARD_TYPES.get(index).copied())
                    .ok_or_else(|| ResolveError::Invalid("no card type was chosen".into()))?;
                Modification::AddKeyword(Keyword::Protection(PickSelector(vec![Pred::Type(
                    card_type,
                )])))
            }
            // The ability that is resolving, at the address it was activated from; one that names no ability takes none away.
            Wanted::LoseThisAbility => match this_ability(cx) {
                Some(address) => Modification::LoseAbility(address),
                None => continue,
            },
            // The source's own printed ability that equals the one named; a source without it loses nothing.
            Wanted::LosePrinted(body) => match printed_address(cx, &named, body) {
                Some(address) => Modification::LoseAbility(address),
                None => continue,
            },
            other => match lower(&cx.scope, other)? {
                Modification::AddKeyword(keyword) => Modification::AddKeyword(
                    super::mp5_chosen_keyword::clread22_begun(&cx.scope, keyword)?,
                ),
                made => made,
            },
        };
        // Each part of the effect takes its own objects: a bonus those there, the restriction beside it later ones too.
        modifications.push((
            modification,
            arriving.as_ref().filter(|_| restricts(wanted)),
        ));
    }
    let marked = r6112b_fixed(cx, crate::effects::r109_mark_duration(state, duration))?;
    let duration = &marked;
    let anchor = anchor(cx, duration)?;
    let mut made = 0u64;
    let apart = arriving.is_none();
    for (player, objects) in
        clread15_each_alone(duration, apart, l294_turn_holders(cx, duration, &named))
    {
        for (modification, open) in &modifications {
            let objects = rul5_can_have(state, &objects, modification);
            if objects.is_empty() && open.is_none() {
                continue;
            }
            events.push(Event::EffectCreated {
                effect: Box::new(
                    ContinuousEffect::new(
                        EffectId(state.next_effect + made),
                        open.map_or_else(
                            || Selector::Objects(objects),
                            |group| Selector::Arriving(Box::new(group.clone())),
                        ),
                        modification.clone(),
                        duration.clone(),
                        state.next_timestamp + made,
                    )
                    .from_source(cx.scope.source)
                    .anchored(anchor)
                    .begun(player, crate::effects::began_turn(state, duration, player)),
                ),
            });
            made += 1;
        }
    }
    Ok(Run::events(events))
}

/// The objects of an effect that follows what lies on each of them (a counter, an Aura, being tapped), one effect each:
/// "for as long as each of those lands has an awakening counter on it" ends for the land that loses its counter and goes
/// on for the others (CR 611.2b). So does one through "their controllers' next untap steps", a step for each controller, when
/// it is over the objects named (`apart`).
fn clread15_each_alone(
    duration: &mtg_cards::modify::Duration,
    apart: bool,
    held: Vec<(PlayerId, Vec<ObjectRef>)>,
) -> Vec<(PlayerId, Vec<ObjectRef>)> {
    use mtg_cards::modify::Duration;
    let alone = match duration {
        Duration::WhileTapped
        | Duration::WhileHasCounter(_)
        | Duration::WhileEnchanted
        | Duration::R113While(_)
        | Duration::R6112bWhileAttached(_) => true,
        Duration::NextUntapStep => apart,
        _ => false,
    };
    if !alone {
        return held;
    }
    held.into_iter()
        .flat_map(|(player, objects)| {
            objects
                .into_iter()
                .map(move |object| (player, vec![object]))
        })
        .collect()
}

/// What is chosen as the effect begins, once for each change: the color or card type of "protection from the color of your
/// choice".
fn choosers(cx: &Cx<'_>, mods: &[Wanted]) -> Vec<OptionChooser> {
    mods.iter()
        .filter_map(|wanted| match wanted {
            Wanted::AddProtectionFromChosenColor => Some(OptionChooser {
                player: cx.controller(),
                options: COLORS.iter().copied().map(ChoiceOption::Color).collect(),
                text: "Choose a color.".into(),
            }),
            Wanted::AddProtectionFromChosenCardType => Some(OptionChooser {
                player: cx.controller(),
                options: CARD_TYPES
                    .iter()
                    .map(|card_type| ChoiceOption::Label(format!("{card_type:?}")))
                    .collect(),
                text: "Choose a card type.".into(),
            }),
            _ => None,
        })
        .collect()
}

/// Whether the change restricts the objects it is over and changes none of their characteristics.
fn restricts(wanted: &Wanted) -> bool {
    matches!(
        wanted,
        Wanted::CantAttack
            | Wanted::CantAttackYou { .. }
            | Wanted::CantBlock
            | Wanted::CanBlockOnly(_)
            | Wanted::DoesntUntap
            | Wanted::CantBeBlocked
            | Wanted::CantBeBlockedBy { .. }
            | Wanted::MinBlockers(_)
    )
}

/// The group of an effect that restricts the objects it names ("creatures can't block this turn"): it reaches those that
/// arrive later too (CR 611.2c). A duration that follows the objects
/// named, or that differs from one controller to the next, keeps the objects named now, and so does goading.
fn arriving(
    cx: &Cx<'_>,
    affected: &Ref,
    duration: &mtg_cards::modify::Duration,
) -> Option<crate::later_arrivals::LaterArrivals> {
    use mtg_cards::modify::Duration;
    if matches!(
        duration,
        Duration::WhileTapped
            | Duration::WhileHasCounter(_)
            | Duration::WhileEnchanted
            | Duration::R6112bWhileAttached(_)
            | Duration::R113While(_)
            | Duration::DuringItsControllersNextTurn
            | Duration::UntilItsControllersNextUntapStep
    ) {
        return None;
    }
    let group = crate::later_arrivals::LaterArrivals::begin(&cx.scope, affected)?;
    // "Their next untap step" of one player is one step; of several it is a step for each permanent.
    if *duration == Duration::NextUntapStep && group.whose(cx.state()).is_none() {
        return None;
    }
    Some(group)
}

/// The spells and abilities on the stack whose control the effect gains (CR 110.2): each changes controller at once, so
/// it resolves for the new controller and a permanent spell enters under their control ("gain control of target spell").
fn spells_taken(
    cx: &Cx<'_>,
    named: &[ObjectRef],
    mods: &[Wanted],
) -> Result<Vec<Event>, ResolveError> {
    let Some(Wanted::SetController(who)) = mods
        .iter()
        .find(|wanted| matches!(wanted, Wanted::SetController(_)))
    else {
        return Ok(Vec::new());
    };
    let state = cx.state();
    let on_stack: Vec<ObjectId> = named
        .iter()
        .filter(|named| {
            state
                .object(named.id)
                .is_some_and(|object| object.zone() == Zone::Stack)
        })
        .map(|named| named.id)
        .collect();
    if on_stack.is_empty() {
        return Ok(Vec::new());
    }
    let Some(player) = cx.scope.players(who)?.first().copied() else {
        return Ok(Vec::new());
    };
    Ok(on_stack
        .into_iter()
        .filter(|id| {
            state
                .object(*id)
                .is_some_and(|object| object.controller() != player)
        })
        .map(|object| Event::SpellControlGained { object, player })
        .collect())
}

/// What a static ability makes of the value its source chose as it entered: the creature type it adds or the colour it
/// sets. A source that chose nothing of the kind gives no modification.
fn entered(scope: &Scope<'_>, wanted: &Wanted) -> Result<Modification, ResolveError> {
    match (wanted, scope.entered_choice()) {
        (
            Wanted::AddChosenSubtype,
            Some(
                Chosen::CreatureType(kind)
                | Chosen::LandType(kind)
                | Chosen::R121NameAndType(_, kind),
            ),
        ) => Ok(Modification::AddSubtype(kind.clone())),
        (
            Wanted::R121SetChosenName,
            Some(Chosen::Name(name) | Chosen::R121NameAndType(name, _)),
        ) => Ok(Modification::SetName(name.clone())),
        (Wanted::SetChosenColor, Some(Chosen::Color(color))) => {
            Ok(Modification::SetColors(std::iter::once(*color).collect()))
        }
        (Wanted::AddChosenColor, Some(Chosen::Color(color))) => {
            Ok(Modification::AddColors(std::iter::once(*color).collect()))
        }
        (Wanted::Lc4ChosenColorWords, Some(Chosen::Color(color))) => Ok(Modification::ChangeText {
            from: crate::text_change::TextWord::Lc4EveryColor,
            to: crate::text_change::TextWord::Color(*color),
        }),
        (Wanted::R6001AddChosenAbilities, Some(Chosen::Words(words))) => {
            Ok(Modification::AddKeywords(
                words
                    .iter()
                    .filter_map(|word| match word.as_str() {
                        "first strike" => Some(Keyword::FirstStrike),
                        "vigilance" => Some(Keyword::Vigilance),
                        "lifelink" => Some(Keyword::Lifelink),
                        _ => None,
                    })
                    .collect(),
            ))
        }
        _ => Err(ResolveError::Invalid(
            "the source chose no value of the kind".into(),
        )),
    }
}

/// The seat of a chosen player as a fixed reference ("protection from the chosen player" stays from that player once
/// the source has gone).
pub(crate) fn r110_seat_of(player: mtg_core::ids::PlayerId) -> Option<u8> {
    u8::try_from(player.index()).ok()
}

/// The keyword with the colour, creature type, land type or card name the source chose as it entered written into a protection
/// quality or a landwalk: the holder of a granted keyword (an Aura's host, a creature of a lord) made no choice, so "the
/// chosen color" is fixed by the source that grants it.
pub(crate) fn chosen_in(scope: &Scope<'_>, keyword: &Keyword) -> Keyword {
    let Some(chosen) = scope.entered_choice() else {
        return keyword.clone();
    };
    let fixed = |pred: &Pred| match (pred, chosen) {
        (Pred::ChosenColor, Chosen::Color(color)) => Pred::Color(*color),
        (
            Pred::ChosenSubtype,
            Chosen::CreatureType(subtype)
            | Chosen::LandType(subtype)
            | Chosen::R6700PlaneswalkerType(subtype),
        ) => Pred::Subtype(subtype.clone()),
        (Pred::ChosenSubtype, Chosen::CardType(kind)) => Pred::Type(*kind),
        (Pred::ChosenName, Chosen::Name(name)) => Pred::Named(name.clone()),
        (Pred::ControlledBy(Ref::Chosen), Chosen::Player(player)) => r110_seat_of(*player)
            .map_or_else(
                || pred.clone(),
                |seat| Pred::ControlledBy(Ref::R110Seat(seat)),
            ),
        _ => pred.clone(),
    };
    match (keyword, chosen) {
        (Keyword::Protection(quality), _) => {
            Keyword::Protection(PickSelector(quality.0.iter().map(fixed).collect()))
        }
        (Keyword::ProtectionSparing { from, spares }, _) => Keyword::ProtectionSparing {
            from: PickSelector(from.0.iter().map(fixed).collect()),
            spares: spares.clone(),
        },
        // The land type is the one the landwalk names.
        (Keyword::Landwalk(land), Chosen::LandType(subtype)) => Keyword::Landwalk(PickSelector(
            land.0
                .iter()
                .map(|pred| match pred {
                    Pred::ChosenSubtype => Pred::Subtype(subtype.clone()),
                    other => other.clone(),
                })
                .collect(),
        )),
        _ => keyword.clone(),
    }
}

/// The activated abilities the objects `from` names have now (`r111_lent`): a permanent's as the layers have made it so
/// far (granted ones and its land types' mana abilities included), a card elsewhere as printed (and the mana ability of a
/// basic land). `lend` says which of them are given.
fn borrowed(
    scope: &Scope<'_>,
    from: &mtg_cards::refs::Ref,
    lend: Lend,
) -> Result<Vec<Borrowed>, ResolveError> {
    let mut found = Vec::new();
    for donor in scope.objects(from)? {
        let Some(object) = scope.state.object(donor.id) else {
            continue;
        };
        // "That card's abilities" of a card cast face down are the ones it had where it was cast from.
        let cast_face_down = *from == Ref::Triggering
            && object.zone() == Zone::Stack
            && object.face_down().is_some();
        let held = scope.layered.map(|view| view.get(donor.id));
        match if cast_face_down { Some(None) } else { held } {
            Some(Some(held)) => {
                let abilities: Vec<_> = held
                    .abilities
                    .iter()
                    .map(|held| (held.address, Arc::clone(&held.body)))
                    .collect();
                found.extend(crate::r111_lent::lent(
                    donor.id,
                    object.card(),
                    &abilities,
                    &held.chars.abilities,
                    lend,
                ));
            }
            Some(None) => {
                let card = if cast_face_down {
                    &object.def
                } else {
                    object.card()
                };
                for (index, body) in crate::ability_reader::lendable(card) {
                    if lend.gives(&body) {
                        found.push(Borrowed {
                            donor: donor.id,
                            index,
                            body,
                            r111_current: false,
                        });
                    }
                }
            }
            None => found.extend(crate::r111_lent::lent_now(scope.state, donor.id, lend)),
        }
    }
    Ok(found)
}

/// The lent ability with the limit of once each turn (CR 602.5b); one with a limit for the whole game keeps it.
fn once_each_turn(mut lent: Borrowed) -> Borrowed {
    if let Ability::Activated { limit, .. } = Arc::make_mut(&mut lent.body)
        && *limit != Some(Limit::OncePerGame)
    {
        *limit = Some(Limit::OncePerTurn);
    }
    lent
}

/// The activated abilities the cards `from` names lend (`borrowed`), and after them their printed triggered abilities,
/// each with its index among the rules of its card.
fn r6702_borrowed_with_triggers(
    scope: &Scope<'_>,
    from: &mtg_cards::refs::Ref,
) -> Result<Vec<Borrowed>, ResolveError> {
    let mut found = borrowed(scope, from, Lend::P160Any)?;
    for donor in scope.objects(from)? {
        let Some(object) = scope.state.object(donor.id) else {
            continue;
        };
        for (index, body) in crate::ability_reader::r6702_lendable_triggers(object.card()) {
            found.push(Borrowed {
                donor: donor.id,
                index,
                body,
                r111_current: false,
            });
        }
    }
    Ok(found)
}

/// The land or creature type a permanent becomes, as chosen under the name `wanted` gives.
fn chosen_types(scope: &Scope<'_>, wanted: &Wanted) -> Result<Modification, ResolveError> {
    match wanted {
        Wanted::SetLandTypesChosen(name) => match scope.chosen_value(name) {
            Some(Chosen::LandType(land)) => Ok(Modification::SetLandTypes(vec![land.clone()])),
            _ => Err(ResolveError::Invalid("no land type was chosen".into())),
        },
        Wanted::SetCreatureTypesChosen(name) => match scope.chosen_value(name) {
            Some(Chosen::CreatureType(kind)) => {
                Ok(Modification::SetCreatureTypes(vec![kind.clone()]))
            }
            _ => Err(ResolveError::Invalid("no creature type was chosen".into())),
        },
        Wanted::AddCreatureTypeChosen(name) => match scope.chosen_value(name) {
            Some(Chosen::CreatureType(kind)) => Ok(Modification::AddSubtype(kind.clone())),
            _ => Err(ResolveError::Invalid("no creature type was chosen".into())),
        },
        Wanted::AddLandTypeChosen(name) => match scope.chosen_value(name) {
            Some(Chosen::LandType(land)) => Ok(Modification::AddSubtype(land.clone())),
            _ => Err(ResolveError::Invalid("no land type was chosen".into())),
        },
        _ => Err(ResolveError::Invalid("no chosen type".into())),
    }
}

/// The word of a text change chosen under `name`: a color, a basic land type or a creature type.
fn chosen_word(scope: &Scope<'_>, name: &str) -> Result<TextWord, ResolveError> {
    match scope.chosen_value(name) {
        Some(Chosen::Color(color)) => Ok(TextWord::Color(*color)),
        Some(Chosen::LandType(kind) | Chosen::CreatureType(kind)) => {
            Ok(TextWord::Subtype(kind.clone()))
        }
        _ => Err(ResolveError::Invalid("no word was chosen".into())),
    }
}

/// What a change of power or toughness by `wanted` adds: an amount that is worked out counts as 0 below zero (CR 107.1b), as
/// the X of "-X/-X" does, unless it doubles the power or toughness (CR 701.10b); a printed number stays as it is.
fn ce6_change(wanted: &Amount, worked_out: i32) -> i32 {
    match wanted {
        Amount::Stat { .. }
        | Amount::Total { .. }
        | Amount::Greatest { .. }
        | Amount::Bound(_)
        | Amount::Half { .. } => worked_out.max(0),
        Amount::Times { by, .. } if *by < 0 => worked_out.min(0),
        Amount::Times { of, .. } => {
            if ce6_change(of, worked_out) == worked_out {
                worked_out
            } else {
                0
            }
        }
        _ => worked_out,
    }
}

/// What the engine applies for a modification of the card: its amounts worked out and the player it names found in
/// `scope`. An effect of a spell or ability does this as it begins and a static ability whenever the state changes, so
/// both run the same modification.
#[allow(clippy::too_many_lines)] // one arm for each kind of modification
pub(crate) fn lower(scope: &Scope<'_>, wanted: &Wanted) -> Result<Modification, ResolveError> {
    let amount = |amount: &Amount| -> Result<i32, ResolveError> {
        i32::try_from(scope.amount(amount)?).map_err(|_| {
            ResolveError::Invalid("a change of power or toughness is out of range".into())
        })
    };
    Ok(match wanted {
        Wanted::ModifyPT { power, toughness } => Modification::ModifyPowerToughness {
            power: ce6_change(power, amount(power)?),
            toughness: ce6_change(toughness, amount(toughness)?),
        },
        Wanted::SetPT { power, toughness } => Modification::SetPowerToughness {
            power: amount(power)?,
            toughness: amount(toughness)?,
        },
        Wanted::SetPower(value) => Modification::SetPower(amount(value)?),
        Wanted::SetToughness(value) => Modification::SetToughness(amount(value)?),
        Wanted::SwitchPT => Modification::SwitchPowerToughness,
        Wanted::AddType(ty) => Modification::AddType(*ty),
        Wanted::RemoveType(ty) => Modification::RemoveType(*ty),
        Wanted::SetTypes(types) => Modification::SetTypes(types.iter().copied().collect()),
        Wanted::AddSupertype(supertype) => Modification::AddSupertype(*supertype),
        Wanted::RemoveSupertype(supertype) => Modification::RemoveSupertype(*supertype),
        Wanted::SetName(name) => Modification::SetName(name.clone()),
        Wanted::R2013AllCreatureNames => Modification::R2013AllCreatureNames,
        Wanted::ThisAbility | Wanted::SetLoyalty(_) => {
            return Err(ResolveError::Unsupported(
                "Mod.ThisAbility outside the exceptions of a copy",
            ));
        }
        Wanted::AddSubtype(subtype) => Modification::AddSubtype(subtype.clone()),
        Wanted::R2051RemoveSubtype(subtype) => Modification::R2051RemoveSubtype(subtype.clone()),
        Wanted::SetCreatureTypes(types) => Modification::SetCreatureTypes(types.clone()),
        Wanted::Cle2SetArtifactTypes(types) => Modification::Cle2SetArtifactTypes(types.clone()),
        // The creature types the other object has now (Duplicant reads the last creature card it exiled).
        Wanted::SetCreatureTypesOf(from) => {
            let donor = scope.objects(from)?.into_iter().next().ok_or_else(|| {
                ResolveError::Invalid("no object to take the creature types of".into())
            })?;
            let chars = crate::characteristics::characteristics(scope.state, donor.id)
                .ok_or_else(|| ResolveError::Invalid("the object is gone".into()))?;
            if chars.all_creature_types {
                return Ok(Modification::AddAllCreatureTypes);
            }
            let printed = scope
                .state
                .object(donor.id)
                .map_or_default(|object| object.card().subtypes.clone());
            let mut types: Vec<mtg_core::card::Subtype> = Vec::new();
            let held = if chars.creature_types_set {
                chars.subtypes.clone()
            } else {
                printed.into_iter().chain(chars.subtypes.clone()).collect()
            };
            for subtype in held {
                if subtype.is_creature_type() && !types.contains(&subtype) {
                    types.push(subtype);
                }
            }
            Modification::SetCreatureTypes(types)
        }
        Wanted::SetLandTypesNthChosen(at) => match scope.entered_choice() {
            Some(Chosen::LandTypes(types)) => match types.get(usize::from(*at)) {
                Some(land) => Modification::SetLandTypes(vec![land.clone()]),
                None => return Err(ResolveError::Invalid("no such land type was chosen".into())),
            },
            _ => return Err(ResolveError::Invalid("no land types were chosen".into())),
        },
        Wanted::SetLandTypes(types) => Modification::SetLandTypes(types.clone()),
        Wanted::AddAllCreatureTypes => Modification::AddAllCreatureTypes,
        Wanted::SetColorsChosen(name) => match scope.chosen_value(name) {
            Some(Chosen::Color(color)) => {
                Modification::SetColors(std::iter::once(*color).collect())
            }
            Some(Chosen::Colors(colors)) => {
                Modification::SetColors(colors.iter().copied().collect())
            }
            _ => return Err(ResolveError::Invalid("no color was chosen".into())),
        },
        Wanted::SetLandTypesChosen(_)
        | Wanted::SetCreatureTypesChosen(_)
        | Wanted::AddCreatureTypeChosen(_)
        | Wanted::AddLandTypeChosen(_) => chosen_types(scope, wanted)?,
        Wanted::ChangeTextChosen { from, to } => Modification::ChangeText {
            from: chosen_word(scope, from)?,
            to: chosen_word(scope, to)?,
        },
        Wanted::ChangeTextChosenTo { from, to } => Modification::ChangeText {
            from: chosen_word(scope, from)?,
            to: crate::text_change::TextWord::Subtype(mtg_core::card::Subtype(to.clone())),
        },
        Wanted::R612ExchangeTextBoxes => Modification::R612ExchangeTextBoxes,
        Wanted::AddChosenSubtype
        | Wanted::SetChosenColor
        | Wanted::AddChosenColor
        | Wanted::R6001AddChosenAbilities
        | Wanted::Lc4ChosenColorWords
        | Wanted::R121SetChosenName => entered(scope, wanted)?,
        // The color its owner chose for it as a commander, read by its id in any zone; none was chosen for another card.
        Wanted::SetCommanderColor => {
            match crate::r404_commander_color::chosen(scope.state, scope.source.id) {
                Some(color) => Modification::SetColors(std::iter::once(color).collect()),
                None => {
                    return Err(ResolveError::Invalid(
                        "no color was chosen for this commander".into(),
                    ));
                }
            }
        }
        Wanted::SetColors(colors) => Modification::SetColors(colors.iter().copied().collect()),
        Wanted::AddColors(colors) => Modification::AddColors(colors.iter().copied().collect()),
        Wanted::AddKeyword(keyword) => Modification::AddKeyword(
            super::mp5_chosen_keyword::written(scope, chosen_in(scope, keyword)),
        ),
        Wanted::R6601KeywordX { keyword, count } => {
            let number = u32::try_from(scope.amount(count)?.max(0)).unwrap_or(u32::MAX);
            let numbered = keyword
                .r6601_numbered(number)
                .ok_or(ResolveError::Unsupported(
                    "Mod.R6601KeywordX of a keyword without a number",
                ))?;
            Modification::AddKeyword(numbered)
        }
        Wanted::LockKeyword(keyword) => Modification::LockKeyword(keyword.clone()),
        Wanted::RemoveKeyword(keyword) => Modification::RemoveKeyword(keyword.clone()),
        Wanted::RemoveKeywordKind(kind) => Modification::RemoveKeywordKind(*kind),
        Wanted::GrantAbility(granted) => {
            Modification::GrantAbility(super::rule::r6112_fixed_ability(scope, granted))
        }
        Wanted::LoseAbilities => Modification::LoseAbilities,
        Wanted::LoseAbilitiesExceptMana => Modification::LoseAbilitiesExceptMana,
        Wanted::LoseThisAbility | Wanted::LosePrinted(_) | Wanted::R707CopyOf { .. } => {
            return Err(not_resolving());
        }
        Wanted::GainAbilitiesOf(from) => {
            Modification::GainAbilities(borrowed(scope, from, Lend::P160Any)?)
        }
        Wanted::GainAbilitiesOfOnceEachTurn(from) => Modification::GainAbilities(
            borrowed(scope, from, Lend::P160Any)?
                .into_iter()
                .map(once_each_turn)
                .collect(),
        ),
        Wanted::R111GainNonManaAbilitiesOf(from) => {
            Modification::GainAbilities(borrowed(scope, from, Lend::NonMana)?)
        }
        Wanted::Ce7GainNonLoyaltyAbilitiesOf(from) => {
            Modification::GainAbilities(borrowed(scope, from, Lend::Ce7NonLoyalty)?)
        }
        Wanted::P160GainLoyaltyAbilitiesOf(from) => {
            Modification::GainAbilities(borrowed(scope, from, Lend::P160Loyalty)?)
        }
        Wanted::R6702GainActivatedAndTriggeredOf(from) => {
            Modification::GainAbilities(r6702_borrowed_with_triggers(scope, from)?)
        }
        Wanted::R114StickerAbilitiesOf(from) => Modification::R114StickerAbilities(
            crate::un34_stickers::r114_ability_stickers_on(scope.state, &scope.objects(from)?),
        ),
        // Each listed keyword one of the objects has, with its variant ("hexproof from white" for hexproof).
        Wanted::KeywordsOf { from, keywords } => {
            let mut given: Vec<Keyword> = Vec::new();
            for donor in scope.objects(from)? {
                for held in crate::keywords::keywords_of(scope.state, donor.id) {
                    let listed = keywords.iter().any(|wanted| r5511_variant_of(held, wanted));
                    if listed && !given.contains(held) {
                        given.push(held.clone());
                    }
                }
            }
            Modification::AddKeywords(given)
        }
        // A reference that names several players names the first in turn order from the active player.
        Wanted::SetController(who) => {
            Modification::SetController(*scope.players(who)?.first().ok_or_else(|| {
                ResolveError::Invalid("a change of control names no player".into())
            })?)
        }
        Wanted::AddProtectionFromChosenColor | Wanted::AddProtectionFromChosenCardType => {
            return Err(ResolveError::Unsupported(
                "Mod.AddProtectionFromChosen outside an effect",
            ));
        }
        Wanted::CantAttack => Modification::CantAttack,
        Wanted::CantAttackYou(attacked) => Modification::CantAttackYou {
            you: scope.controller,
            attacked: *attacked,
        },
        Wanted::R6601CantAttackPlayers(who) => Modification::R6601CantAttackPlayers {
            players: scope.players(who)?,
        },
        Wanted::CantAttackOwner(attacked) => Modification::CantAttackOwner {
            attacked: *attacked,
        },
        Wanted::CantBeBlockedUnlessAttackingOwner => {
            Modification::CantBeBlockedUnlessAttackingOwner
        }
        Wanted::CantBlock => Modification::CantBlock,
        Wanted::R1012ControlKept => Modification::R1012ControlKept,
        Wanted::R3034CantBeEnchanted => Modification::R3034CantBeEnchanted,
        Wanted::DoesntUntap => Modification::DoesntUntap,
        Wanted::R6700KeepsLastLoyalty => Modification::R6700KeepsLastLoyalty,
        Wanted::CantBeTurnedFaceUp => Modification::CantBeTurnedFaceUp,
        Wanted::R119CantBeBeamedUp => Modification::R119CantBeBeamedUp,
        Wanted::CantBeBlocked => Modification::CantBeBlocked,
        Wanted::Goaded => Modification::Goaded {
            by: scope.controller,
        },
        Wanted::CantBeBlockedBy(blockers) => Modification::CantBeBlockedBy {
            by: super::mp5_chosen_keyword::written_in(
                scope,
                super::r112_piles::r112_fix_bound(scope, blockers),
            ),
            controller: scope.controller,
            source: scope.source,
        },
        Wanted::CanBlockOnly(only) => Modification::CanBlockOnly {
            only: super::mp5_chosen_keyword::written_in(
                scope,
                super::r112_piles::r112_fix_bound(scope, only),
            ),
            controller: scope.controller,
            source: scope.source,
        },
        Wanted::MinBlockers(count) => Modification::MinBlockers(*count),
        Wanted::MaxBlockers(count) => Modification::MaxBlockers(*count),
        Wanted::BlockedByAll => Modification::BlockedByAll,
        Wanted::BlocksAdditional(count) => Modification::BlocksAdditional(*count),
        Wanted::BlocksAdditionalPer(per) => Modification::BlocksAdditional(blocks_per(scope, per)?),
    })
}

/// Only the resolution of an activated ability knows which ability it is (`run`).
fn not_resolving() -> ResolveError {
    ResolveError::Invalid("only a resolving ability loses this ability".into())
}

/// How many more creatures a block capacity counted by `per` lets the creature block, worked out now.
fn blocks_per(scope: &Scope<'_>, per: &Amount) -> Result<u32, ResolveError> {
    Ok(u32::try_from(scope.amount(per)?.max(0)).unwrap_or(u32::MAX))
}

/// The address of the ability printed on the source's card that equals `body`, when the effect names the source alone.
fn printed_address(
    cx: &Cx<'_>,
    named: &[ObjectRef],
    body: &mtg_cards::ability::Ability,
) -> Option<crate::abilities::AbilityRef> {
    let source = cx.scope.source;
    let [only] = named else {
        return None;
    };
    (only.id == source.id).then_some(())?;
    crate::ability_reader::printed(cx.state().object(source.id)?)
        .find(|(_, rule)| ***rule == *body)
        .map(|(address, _)| address)
}

/// The address of the activated ability that is resolving, on the object it was activated from.
fn this_ability(cx: &Cx<'_>) -> Option<crate::abilities::AbilityRef> {
    let ability = cx.state().object(cx.resolving.object)?.ability()?;
    Some(crate::abilities::AbilityRef {
        object: ability.source().id,
        ability: ability.index(),
        source: ability.origin(),
    })
}

/// Whether `held` is the keyword `wanted` or one of its variants: "hexproof from white" is a hexproof, a protection or a
/// landwalk of any quality is one of its kind (Soulflayer's rulings).
fn r5511_variant_of(held: &Keyword, wanted: &Keyword) -> bool {
    held == wanted
        || matches!(
            (wanted, held),
            (Keyword::Hexproof, Keyword::HexproofFrom(_))
                | (
                    Keyword::Protection(_),
                    Keyword::Protection(_) | Keyword::ProtectionSparing { .. }
                )
                | (Keyword::Landwalk(_), Keyword::Landwalk(_))
        )
}

#[cfg(test)]
mod tests {
    //! Goal: a continuous effect begins as the card says: one effect for each modification, in the order of the text, with the next ids and timestamps of the state, naming the permanents the reference names now and no object that has since changed zones or is not a permanent, with its source, controller, turn and duration, its amounts worked out at that moment, and the modifications the engine does not run refuse by their own names.
    use mtg_cards::refs::{Bounds, Selector as Pick, TargetSpec, Targetable};
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::choose::{Choices, Target};
    use crate::fixtures::{creature, state};
    use crate::resolve::{Resolving, Scope};
    use crate::state::GameState;

    const ME: PlayerId = PlayerId(0);

    fn game() -> GameState {
        state(
            vec![vec![creature("Pump", 0, 0)], vec![]],
            vec![
                vec![creature("Source", 1, 1), creature("Wolf", 2, 2)],
                vec![creature("Bear", 2, 2), creature("Ogre", 3, 4)],
            ],
        )
    }

    fn named(game: &GameState, name: &str) -> ObjectRef {
        game.objects()
            .find(|o| o.card().name == name)
            .map(GameObject::reference)
            .unwrap()
    }

    fn effect(json: &str) -> Effect {
        serde_json::from_str(json).unwrap()
    }

    fn creature_spec() -> TargetSpec {
        TargetSpec {
            what: Targetable::Object(Pick(vec![mtg_cards::refs::Pred::Type(
                mtg_core::card::CardType::Creature,
            )])),
            bounds: Bounds::default(),
            divide: None,
        }
    }

    /// Runs `effect` as the Source's with `chosen` as the targets of one creature specification.
    fn run_with(
        game: &GameState,
        chosen: Vec<Target>,
        effect: &Effect,
    ) -> Result<Run, ResolveError> {
        let source = named(game, "Source");
        let resolving = Resolving::begin(source.id);
        let choices = Choices {
            targets: vec![chosen],
            ..Choices::default()
        };
        let spec = creature_spec();
        let mut scope = Scope::announcing(game, ME, source);
        scope.choices = &choices;
        scope.specs = vec![&spec];
        let cx = Cx {
            scope,
            resolving: &resolving,
        };
        run(&cx, effect)
    }

    fn begun(run: Run) -> Vec<ContinuousEffect> {
        let Run::Done {
            events,
            bound,
            snapshots,
            ..
        } = run
        else {
            panic!("the effect is done");
        };
        assert!(bound.is_empty() && snapshots.is_empty());
        events
            .into_iter()
            .map(|event| match event {
                Event::EffectCreated { effect } => *effect,
                other => panic!("only effects begin, got {other:?}"),
            })
            .collect()
    }

    /// A lock on flying is in play as a pump that also gives a keyword begins: what the effect gives stays the same after
    /// the lock is gone, so what it can't give never begins.
    #[rstest]
    #[case::the_locked_keyword("Bear", r#"{"AddKeyword":"Flying"}"#, 1)]
    #[case::another_keyword("Bear", r#"{"AddKeyword":"Haste"}"#, 2)]
    #[case::no_keyword("Bear", r#"{"AddType":"Artifact"}"#, 2)]
    #[case::a_creature_without_the_lock("Ogre", r#"{"AddKeyword":"Flying"}"#, 2)]
    fn a_keyword_the_object_cannot_have_is_never_given(
        #[case] target: &str,
        #[case] given: &str,
        #[case] effects: usize,
    ) {
        let mut game = game();
        let bear = Target::Object(named(&game, "Bear"));
        let lock = r#"{"Continuous":{"affected":{"Target":0},"mods":[{"LockKeyword":"Flying"}],"duration":"UntilEndOfTurn"}}"#;
        for begun in begun(run_with(&game, vec![bear], &effect(lock)).unwrap()) {
            let created = Event::EffectCreated {
                effect: Box::new(begun),
            };
            crate::fold::apply_event(&mut game, &created).unwrap();
        }
        let pump = format!(
            r#"{{"Continuous":{{"affected":{{"Target":0}},"mods":[{{"ModifyPT":{{"power":1,"toughness":0}}}},{given}],"duration":"UntilEndOfTurn"}}}}"#
        );
        let target = Target::Object(named(&game, target));
        let made = begun(run_with(&game, vec![target], &effect(&pump)).unwrap());
        assert_eq!(made.len(), effects);
    }

    const GROWTH: &str = r#"{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":3,"toughness":3}}],"duration":"UntilEndOfTurn"}}"#;

    #[test]
    fn a_pump_names_what_was_targeted_and_begins_now() {
        let mut game = game();
        game.turn.number = 4;
        let bear = named(&game, "Bear");
        let made = begun(run_with(&game, vec![Target::Object(bear)], &effect(GROWTH)).unwrap());
        let source = named(&game, "Source");
        assert_eq!(
            made,
            [ContinuousEffect::new(
                EffectId(0),
                Selector::Objects(vec![bear]),
                Modification::ModifyPowerToughness {
                    power: 3,
                    toughness: 3
                },
                mtg_cards::modify::Duration::UntilEndOfTurn,
                1,
            )
            .from_source(source)
            .begun(ME, 4)]
        );
    }

    #[test]
    fn the_modifications_take_the_next_ids_and_timestamps_in_the_order_of_the_text() {
        let mut game = game();
        game.next_effect = 7;
        game.next_timestamp = 40;
        let rush = effect(
            r#"{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Haste"},{"ModifyPT":{"power":1,"toughness":0}},{"AddKeyword":"Flying"}],"duration":"Forever"}}"#,
        );
        let wolf = named(&game, "Wolf");
        let made = begun(run_with(&game, vec![Target::Object(wolf)], &rush).unwrap());
        let seen: Vec<_> = made
            .iter()
            .map(|e| (e.id.0, e.timestamp, e.layer, e.selector.clone()))
            .collect();
        assert_eq!(
            seen,
            [
                (
                    7,
                    40,
                    Some(crate::effects::Layer::Ability),
                    Selector::Objects(vec![wolf])
                ),
                (
                    8,
                    41,
                    Some(crate::effects::Layer::PtModify),
                    Selector::Objects(vec![wolf])
                ),
                (
                    9,
                    42,
                    Some(crate::effects::Layer::Ability),
                    Selector::Objects(vec![wolf])
                ),
            ]
        );
        assert!(
            made.iter()
                .all(|e| e.duration == mtg_cards::modify::Duration::Forever)
        );
    }

    #[rstest]
    #[case::my_creatures(r#"[{"Type":"Creature"},{"ControlledBy":"You"}]"#, &["Source", "Wolf"])]
    #[case::theirs(r#"[{"Type":"Creature"},{"ControlledBy":"Opponents"}]"#, &["Bear", "Ogre"])]
    #[case::the_big_ones(r#"[{"Compare":{"stat":"Power","op":"Ge","to":3}}]"#, &["Ogre"])]
    #[case::nothing_matches(r#"[{"Type":"Land"}]"#, &[])]
    #[case::cards_in_hand_are_not_permanents(r#"[{"In":"Hand"}]"#, &[])]
    fn a_selector_names_the_permanents_it_matches_now_and_all_are_one_effect(
        #[case] filter: &str,
        #[case] expected: &[&str],
    ) {
        let game = game();
        let all = effect(&format!(
            r#"{{"Continuous":{{"affected":{{"Each":{filter}}},"mods":[{{"ModifyPT":{{"power":1,"toughness":1}}}}],"duration":"UntilEndOfTurn"}}}}"#
        ));
        let made = begun(run_with(&game, Vec::new(), &all).unwrap());
        let Some(first) = made.first() else {
            assert!(expected.is_empty(), "something was named");
            return;
        };
        assert_eq!(made.len(), 1, "one modification is one effect");
        let Selector::Objects(objects) = &first.selector else {
            panic!("the objects are named");
        };
        let mut names: Vec<_> = objects
            .iter()
            .map(|o| game.object(o.id).unwrap().card().name.clone())
            .collect();
        names.sort();
        let mut want: Vec<_> = expected.iter().map(ToString::to_string).collect();
        want.sort();
        assert_eq!(names, want);
    }

    #[test]
    fn a_target_that_became_a_new_object_is_not_named() {
        let mut game = game();
        let bear = named(&game, "Bear");
        game.objects.get_mut(&bear.id).unwrap().counter += 1;
        let made = begun(run_with(&game, vec![Target::Object(bear)], &effect(GROWTH)).unwrap());
        assert!(made.is_empty(), "the creature that was targeted is gone");
    }

    #[test]
    fn the_amounts_are_worked_out_when_the_effect_begins() {
        let game = game();
        let growth = effect(
            r#"{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"}]},"toughness":-2}}],"duration":"UntilEndOfTurn"}}"#,
        );
        let ogre = named(&game, "Ogre");
        let made = begun(run_with(&game, vec![Target::Object(ogre)], &growth).unwrap());
        assert_eq!(
            made[0].modification,
            Modification::ModifyPowerToughness {
                power: 4,
                toughness: -2
            }
        );
    }

    fn granted() -> Arc<mtg_cards::ability::Ability> {
        Arc::new(
            serde_json::from_str(r#"{"Activated":{"cost":["Tap"],"effects":[{"Draw":{}}]}}"#)
                .unwrap(),
        )
    }

    #[rstest]
    #[case::set(r#"{"SetPT":{"power":1,"toughness":2}}"#, Modification::SetPowerToughness { power: 1, toughness: 2 })]
    #[case::set_from_an_amount(r#"{"SetPT":{"power":{"Count":[{"Type":"Creature"}]},"toughness":0}}"#, Modification::SetPowerToughness { power: 4, toughness: 0 })]
    #[case::switch(r#""SwitchPT""#, Modification::SwitchPowerToughness)]
    #[case::a_type(
        r#"{"AddType":"Artifact"}"#,
        Modification::AddType(mtg_core::card::CardType::Artifact)
    )]
    #[case::a_type_removed(
        r#"{"RemoveType":"Creature"}"#,
        Modification::RemoveType(mtg_core::card::CardType::Creature)
    )]
    #[case::a_subtype(r#"{"AddSubtype":"Elf"}"#, Modification::AddSubtype(mtg_core::card::Subtype("Elf".into())))]
    #[case::colours(r#"{"SetColors":["Blue","Red"]}"#, Modification::SetColors(mtg_core::color::ColorSet::EMPTY.with(mtg_core::color::Color::Blue).with(mtg_core::color::Color::Red)))]
    #[case::no_colour(
        r#"{"SetColors":[]}"#,
        Modification::SetColors(mtg_core::color::ColorSet::EMPTY)
    )]
    #[case::a_keyword(
        r#"{"AddKeyword":"Haste"}"#,
        Modification::AddKeyword(mtg_cards::keyword::Keyword::Haste)
    )]
    #[case::a_keyword_removed(
        r#"{"RemoveKeyword":"Flying"}"#,
        Modification::RemoveKeyword(mtg_cards::keyword::Keyword::Flying)
    )]
    #[case::a_granted_ability(
        r#"{"GrantAbility":{"Activated":{"cost":["Tap"],"effects":[{"Draw":{}}]}}}"#,
        Modification::GrantAbility(granted())
    )]
    #[case::every_ability_lost(r#""LoseAbilities""#, Modification::LoseAbilities)]
    #[case::control_to_the_controller(
        r#"{"SetController":"You"}"#,
        Modification::SetController(ME)
    )]
    #[case::control_to_the_opponent(
        r#"{"SetController":"Opponents"}"#,
        Modification::SetController(PlayerId(1))
    )]
    #[case::control_to_the_owner(
        r#"{"SetController":{"OwnerOf":{"Target":0}}}"#,
        Modification::SetController(PlayerId(1))
    )]
    #[case::not_attacking(r#""CantAttack""#, Modification::CantAttack)]
    #[case::not_blocking(r#""CantBlock""#, Modification::CantBlock)]
    fn every_modification_of_the_card_becomes_the_one_the_engine_applies(
        #[case] modification: &str,
        #[case] expected: Modification,
    ) {
        let game = game();
        let bear = named(&game, "Bear");
        let asked = effect(&format!(
            r#"{{"Continuous":{{"affected":{{"Target":0}},"mods":[{modification}],"duration":"UntilEndOfTurn"}}}}"#
        ));
        let made = begun(run_with(&game, vec![Target::Object(bear)], &asked).unwrap());
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].modification, expected);
        assert_eq!(
            made[0].layer,
            expected.layer(),
            "the layer follows the modification"
        );
    }

    #[test]
    fn a_restriction_on_being_blocked_keeps_who_and_what_it_was_made_by() {
        let game = game();
        let bear = named(&game, "Bear");
        let source = named(&game, "Source");
        let small = Pick(vec![
            mtg_cards::refs::Pred::Type(mtg_core::card::CardType::Creature),
            mtg_cards::refs::Pred::Compare {
                stat: mtg_cards::value::StatKind::Power,
                op: mtg_cards::value::Cmp::Le,
                to: mtg_cards::value::Amount::Fixed(2),
            },
        ]);
        let cases = [
            (r#""CantBeBlocked""#, Modification::CantBeBlocked),
            (
                r#"{"CantBeBlockedBy":[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Le","to":2}}]}"#,
                Modification::CantBeBlockedBy {
                    by: small,
                    controller: ME,
                    source,
                },
            ),
        ];
        for (modification, expected) in cases {
            let asked = effect(&format!(
                r#"{{"Continuous":{{"affected":{{"Target":0}},"mods":[{modification}],"duration":"UntilEndOfTurn"}}}}"#
            ));
            let made = begun(run_with(&game, vec![Target::Object(bear)], &asked).unwrap());
            assert_eq!(made.len(), 1);
            assert_eq!(made[0].modification, expected);
            assert_eq!(made[0].layer, None, "a restriction has no layer");
        }
    }

    #[test]
    fn a_change_of_control_that_names_no_player_is_refused() {
        let game = game();
        let asked = effect(
            r#"{"Continuous":{"affected":"This","mods":[{"SetController":{"Each":[{"Type":"Land"}]}}],"duration":"UntilEndOfTurn"}}"#,
        );
        assert!(matches!(
            run_with(&game, Vec::new(), &asked),
            Err(ResolveError::Invalid(_))
        ));
    }
}
