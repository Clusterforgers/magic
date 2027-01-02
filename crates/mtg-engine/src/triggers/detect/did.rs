//! The events behind `TriggerPattern::Did`: each action of `mtg_cards::did::Action` is one arm of [`did_happened`], read off
//! the event itself or off what the batch already found about it.

use mtg_cards::ability::{Ability, LoyaltyCost};
use mtg_cards::assemble::mana_shape;
use mtg_cards::did::Action;
use mtg_cards::effect::Effect;
use mtg_cards::refs::{Ref, Selector};
use mtg_cards::trigger::TriggerPattern;
use mtg_core::ids::{ObjectId, PlayerId};

use super::{Happened, counted};
use crate::abilities::{AbilityRef, AbilitySource, Cause};
use crate::ability_reader;
use crate::characteristics::controller_of;
use crate::choose::Target;
use crate::events::{Event, ZoneCause};
use crate::object::GameObject;
use crate::resolve::Scope;
use crate::rules::PlayedAs;
use crate::state::GameState;
use crate::zones::Zone;

const fn did(action: Action, player: Option<PlayerId>, object: Option<ObjectId>) -> Happened {
    Happened::Did {
        r113_spent: Vec::new(),
        action,
        player,
        object,
        ability: None,
        amount: 0,
    }
}

/// A clash of `player`, its amount 1 when they won and 0 when they lost.
const fn clashed(player: PlayerId, won: bool) -> Happened {
    Happened::Did {
        r113_spent: Vec::new(),
        action: Action::Clashed,
        player: Some(player),
        object: None,
        ability: None,
        amount: if won { 1 } else { 0 },
    }
}

/// The ability the activation of the `index`th ability of `source` from `origin` put on the stack: the newest such ability
/// object on the stack after the batch.
fn activated_on_stack(
    post: &GameState,
    source: ObjectId,
    index: usize,
    origin: AbilitySource,
) -> Option<ObjectId> {
    post.stack().iter().rev().copied().find(|id| {
        post.object(*id)
            .and_then(GameObject::ability)
            .is_some_and(|ability| {
                ability.source().id == source
                    && ability.index() == index
                    && ability.origin() == origin
            })
    })
}

/// The creatures tapped to pay the cost of the crew or saddle ability just activated: each crews (saddles) as it is
/// tapped, before the ability resolves (CR 702.122b, 702.171c).
fn ce6_crewing(
    post: &GameState,
    source: ObjectId,
    index: usize,
    origin: AbilitySource,
) -> Vec<Happened> {
    let activated = activated_on_stack(post, source, index, origin).and_then(|id| post.object(id));
    let Some((activated, saddle)) = activated.and_then(|activated| {
        let Ability::Activated { effects, .. } = activated.ability()?.rules() else {
            return None;
        };
        effects.iter().find_map(|effect| match effect {
            Effect::Crewed { saddle } => Some((activated, *saddle)),
            _ => None,
        })
    }) else {
        return Vec::new();
    };
    activated
        .choices()
        .cost_picks()
        .iter()
        .flatten()
        .map(|creature| Happened::Ce6Crews {
            creature: *creature,
            of: source,
            saddle,
        })
        .collect()
}

/// The use of a permission that works once each turn, by the cast or land play of the card `object`, judged where
/// the card was before; its object is the permission's source.
fn used_permission(
    pre: &GameState,
    player: PlayerId,
    object: ObjectId,
    kind: (PlayedAs, Option<u8>),
) -> Option<Happened> {
    let from = pre.object(object)?.zone();
    let (source, _) = crate::rules::c11b_once_source(pre, player, object, from, kind)?;
    Some(did(
        Action::R8002UsedPermission,
        Some(player),
        Some(source.id),
    ))
}

/// The loyalty counters a loyalty ability's cost removed: its fixed minus, or the X it was activated with; 0 for a plus
/// or zero cost and any other ability.
fn r5508_loyalty_removed(
    post: &GameState,
    rules: Option<&Ability>,
    on_stack: Option<ObjectId>,
) -> u32 {
    match rules {
        Some(Ability::Loyalty {
            cost: LoyaltyCost::Minus(n),
            ..
        }) => *n,
        Some(Ability::Loyalty {
            cost: LoyaltyCost::MinusX,
            ..
        }) => on_stack
            .and_then(|id| post.object(id))
            .and_then(|ability| ability.choices().x)
            .unwrap_or(0),
        _ => 0,
    }
}

/// Whether the activated ability has no {T} in its activation cost; a loyalty ability never has one.
fn without_tap(rules: &Ability) -> bool {
    match rules {
        Ability::Activated { cost, .. } => !cost.0.contains(&mtg_cards::cost::CostItem::Tap),
        Ability::Loyalty { .. } => true,
        _ => false,
    }
}

/// The action a move between zones is, from its cause.
const fn moved_action(cause: ZoneCause) -> Option<Action> {
    Some(match cause {
        ZoneCause::Destroyed | ZoneCause::Buried => Action::Destroyed,
        ZoneCause::Exiled
        | ZoneCause::ExiledUntil { .. }
        | ZoneCause::ExiledUntilMonarch { .. } => Action::Exiled,
        ZoneCause::Countered => Action::Countered,
        ZoneCause::Sacrificed => Action::Sacrificed,
        ZoneCause::Milled => Action::Milled,
        ZoneCause::Foretold => Action::Foretold,
        ZoneCause::Plotted => Action::Plotted,
        _ => return None,
    })
}

/// Whether `object` was on the battlefield before the batch and is the same object after it.
fn stayed(pre: &GameState, post: &GameState, object: ObjectId) -> bool {
    pre.object(object).is_some_and(|before| {
        before.zone() == Zone::Battlefield
            && post
                .object(object)
                .is_some_and(|after| after.reference() == before.reference())
    })
}

/// The actions `event` is, given what the batch already found about it (`fresh`). `pre` and `post` are the states before
/// and after the batch.
#[allow(clippy::too_many_lines)] // one arm for each event
pub(super) fn did_happened(
    pre: &GameState,
    post: &GameState,
    event: &Event,
    fresh: &[Happened],
) -> Vec<Happened> {
    // The player an object belongs to: its controller, or its owner off the battlefield; what left the battlefield is
    // read from the state before.
    let player_of = |id: ObjectId, back: bool| {
        let (first, second) = if back { (pre, post) } else { (post, pre) };
        controller_of(first, id)
            .or_else(|| controller_of(second, id))
            .or_else(|| {
                first
                    .object(id)
                    .or_else(|| second.object(id))
                    .map(GameObject::owner)
            })
    };
    let of =
        |action: Action, id: ObjectId| did(action, player_of(id, action.looks_back()), Some(id));
    let mut found = Vec::new();
    match event {
        Event::AbilityActivated {
            player,
            source,
            ability,
            origin,
        } => {
            found.extend(activated(pre, post, *player, source.id, *ability, *origin));
            found.extend(ce6_crewing(post, source.id, *ability, *origin));
        }
        Event::Fought { object, .. } => found.push(of(Action::Fought, *object)),
        Event::Enlisted { object, player, .. } => {
            found.push(did(Action::Enlisted, Some(*player), Some(*object)));
        }
        Event::ManaAbilityActivated {
            player,
            source,
            r113_spent_from,
            r114_made,
            ..
        } => {
            let mut activated = did(Action::ActivatedAny, Some(*player), Some(source.id));
            if let Happened::Did { r113_spent, .. } = &mut activated {
                r113_spent.clone_from(r113_spent_from);
            }
            found.push(activated);
            // A mana ability resolves as it is activated (CR 605.3a), with the mana its source made.
            let mut resolved = did(
                Action::R114ManaAbilityResolved,
                Some(*player),
                Some(source.id),
            );
            if let Happened::Did { amount, .. } = &mut resolved {
                *amount = *r114_made;
            }
            found.push(resolved);
        }
        Event::AbilityTriggered(triggered) => found.push(did(
            Action::AbilityTriggered,
            Some(triggered.controller),
            Some(triggered.source.id),
        )),
        Event::StickerPut {
            player,
            object,
            sheet,
            sticker,
            ..
        } => {
            let at = crate::un34_stickers::StickerAt {
                player: *player,
                sheet: *sheet,
                sticker: *sticker,
            };
            if let Some(kind) = post.sticker(at).map(mtg_cards::ability::Sticker::kind) {
                let amount = crate::un34_stickers::kind_code(kind);
                for action in std::iter::once(Action::PutSticker).chain(Action::sticker_put(kind)) {
                    found.push(Happened::Did {
                        r113_spent: Vec::new(),
                        action,
                        player: Some(*player),
                        object: Some(*object),
                        ability: None,
                        amount,
                    });
                }
            }
        }
        Event::LandPlayed {
            player,
            object,
            face,
            through,
        } => {
            found.push(did(Action::PlayedLand, Some(*player), Some(*object)));
            found.extend(used_permission(
                pre,
                *player,
                *object,
                (PlayedAs::Land(*face), *through),
            ));
        }
        Event::SpellCast {
            player,
            object,
            choices,
        } => found.extend(used_permission(
            pre,
            *player,
            *object,
            (PlayedAs::cast(choices), choices.through()),
        )),
        // What enters with its back face up (night, "return it transformed") does not transform (CR 701.27a).
        Event::Transformed { object, .. } if stayed(pre, post, *object) => {
            found.push(of(Action::Transformed, *object));
        }
        Event::Flipped { object } => found.push(of(Action::Flipped, *object)),
        Event::Unattached { object } => found.push(of(Action::Unattached, *object)),
        Event::Paired { object, .. } => found.push(of(Action::Paired, *object)),
        Event::Regenerated { object, .. } => found.push(of(Action::Regenerated, *object)),
        Event::Scried(scried) => {
            found.push(Happened::Did {
                r113_spent: Vec::new(),
                action: Action::Scried,
                player: Some(scried.player),
                object: None,
                ability: None,
                amount: u32::try_from(scried.top.len() + scried.bottom.len()).unwrap_or(u32::MAX),
            });
            if !scried.bottom.is_empty() {
                found.push(Happened::Did {
                    r113_spent: Vec::new(),
                    action: Action::R6103ScriedToBottom,
                    player: Some(scried.player),
                    object: None,
                    ability: None,
                    amount: u32::try_from(scried.bottom.len()).unwrap_or(u32::MAX),
                });
            }
        }
        Event::Surveilled(surveilled) => {
            found.push(did(Action::Surveilled, Some(surveilled.player), None));
        }
        Event::CardsFound(found_cards)
            if matches!(found_cards.zone, Zone::Library(_)) && !found_cards.goes_on =>
        {
            found.push(did(Action::SearchedLibrary, Some(found_cards.player), None));
            if found_cards.zone == Zone::Library(found_cards.player) {
                found.push(did(
                    Action::SearchedOwnLibrary,
                    Some(found_cards.player),
                    None,
                ));
            }
        }
        Event::LibraryShuffled { player, .. } => {
            found.push(did(Action::Shuffled, Some(*player), None));
        }
        Event::PlayerLost { player, .. } => found.push(did(Action::LostGame, Some(*player), None)),
        Event::Learned { player } => found.push(did(Action::Learned, Some(*player), None)),
        Event::EvidenceCollected { player } => {
            found.push(did(Action::CollectedEvidence, Some(*player), None));
        }
        Event::Clashed { player, won, .. } => found.push(clashed(*player, *won)),
        Event::VotesFinished { .. } => found.push(Happened::Did {
            r113_spent: Vec::new(),
            action: Action::FinishedVoting,
            player: None,
            object: None,
            ability: None,
            amount: u32::try_from(post.r379_votes.len()).unwrap_or(u32::MAX),
        }),
        Event::Discovered {
            player,
            value,
            card,
        } => found.push(Happened::Did {
            r113_spent: Vec::new(),
            action: Action::Discovered,
            player: Some(*player),
            object: *card,
            ability: None,
            amount: *value,
        }),
        Event::DreadManifested { player, card } => {
            found.push(did(Action::ManifestedDread, Some(*player), *card));
        }
        Event::GiftGiven { player, .. } => found.push(did(Action::GaveGift, Some(*player), None)),
        Event::UpkeepSettled {
            player,
            object,
            echo,
            paid,
            r119_mana,
        } => {
            let action = match (echo, paid) {
                (false, true) => Some(Action::PaidCumulativeUpkeep),
                (false, false) => Some(Action::DeclinedCumulativeUpkeep),
                (true, true) => Some(Action::PaidEcho),
                (true, false) => None,
            };
            found.extend(action.map(|action| {
                let mut settled = did(action, Some(*player), Some(*object));
                // "For each {B} or {R} spent this way" reads the payment's mana off the trigger.
                if let Happened::Did { r113_spent, .. } = &mut settled
                    && !r119_mana.is_empty()
                {
                    r113_spent.push(mtg_cards::spend::SpentFrom {
                        traits: mtg_cards::spend::SpendTraits::default(),
                        count: u32::try_from(r119_mana.len()).unwrap_or(u32::MAX),
                        r113_mana: r119_mana.clone(),
                    });
                }
                settled
            }));
        }
        Event::Foraged { player } => found.push(did(Action::Foraged, Some(*player), None)),
        Event::Bent { player, element } => {
            let action = match element {
                crate::events::Bending::Water => Action::Waterbent,
                crate::events::Bending::Earth => Action::Earthbent,
                crate::events::Bending::Fire => Action::Firebent,
                crate::events::Bending::Air => Action::Airbent,
            };
            found.push(did(action, Some(*player), None));
        }
        // The flipper loses a flip whose call missed (CR 705.2); a won flip is `CoinFlipWon`.
        Event::CoinFlipped {
            player,
            won: false,
            uncalled: false,
            ..
        } => found.push(did(Action::LostCoinFlip, Some(*player), None)),
        Event::Solved { object } => found.push(did(
            Action::SolvedCase,
            controller_of(post, *object),
            Some(*object),
        )),
        Event::Explored {
            object,
            player,
            land: Some(land),
        } => found.push(did(
            if *land {
                Action::ExploredLand
            } else {
                Action::ExploredNonland
            },
            Some(*player),
            Some(*object),
        )),
        Event::LifePaid { player, amount, .. } => found.push(Happened::Did {
            r113_spent: Vec::new(),
            action: Action::PaidLife,
            player: Some(*player),
            object: None,
            ability: None,
            amount: *amount,
        }),
        Event::Exploited {
            object,
            sacrificed,
            player,
        } if pre.object(*sacrificed).is_some_and(|o| !o.is_token()) => {
            found.push(did(Action::ExploitedNontoken, Some(*player), Some(*object)));
            found.extend(r5510_non_human(pre, *object, *sacrificed, *player));
        }
        Event::Exploited {
            object,
            sacrificed,
            player,
        } => found.extend(r5510_non_human(pre, *object, *sacrificed, *player)),
        Event::CountersChanged(changed) => {
            if let Some(object) = crate::rmt8_turns::evolved(pre, post, changed) {
                found.push(of(Action::Evolved, object));
            }
        }
        _ => {}
    }
    found.extend(from_found(fresh, pre.resolving().is_some(), &of));
    found
}

/// The actions the batch already found about an event, one `by_effect` of a resolution or not: moves by their cause, keyword
/// actions, tokens and doors.
fn from_found(
    fresh: &[Happened],
    by_effect: bool,
    of: &dyn Fn(Action, ObjectId) -> Happened,
) -> Vec<Happened> {
    let mut found = Vec::new();
    for happened in fresh {
        match happened {
            Happened::Moved {
                object,
                from,
                cause: Some(cause),
                ..
            } => {
                // Only the special action exiles a card from a hand as it is foretold (CR 702.143b); a card an effect
                // makes foretold was not foretold by anyone.
                let foretelling = !matches!(cause, ZoneCause::Foretold)
                    || (matches!(from, Zone::Hand(_)) && !by_effect);
                if let Some(action) = moved_action(*cause).filter(|_| foretelling) {
                    found.push(of(action, *object));
                }
            }
            Happened::DoorUnlocked {
                player,
                object,
                fully,
                ..
            } => {
                found.push(did(Action::Unlocked, Some(*player), Some(*object)));
                if *fully {
                    found.push(did(Action::FullyUnlocked, Some(*player), Some(*object)));
                }
            }
            Happened::Created { object, .. } => found.push(of(Action::TokenCreated, *object)),
            // The amount of an investigation is which time of the turn it is, which "for the first time" reads.
            Happened::Investigated { player, nth } => found.push(Happened::Did {
                r113_spent: Vec::new(),
                action: Action::Investigated,
                player: Some(*player),
                object: None,
                ability: None,
                amount: *nth,
            }),
            Happened::Proliferated { player } => {
                found.push(did(Action::Proliferated, Some(*player), None));
            }
            Happened::Amassed { player } => found.push(did(Action::Amassed, Some(*player), None)),
            Happened::Bolstered { player } => {
                found.push(did(Action::Bolstered, Some(*player), None));
            }
            Happened::DiceRolled { player, .. } => {
                found.push(did(Action::Rolled, Some(*player), None));
            }
            Happened::Copied { player, spell } => {
                found.push(did(Action::CopiedSpell, Some(*player), Some(*spell)));
            }
            Happened::Explored { object, player } => {
                found.push(did(Action::Explored, Some(*player), Some(*object)));
            }
            Happened::Connived { object, player } => {
                found.push(did(Action::Connived, Some(*player), Some(*object)));
            }
            Happened::Exerted { object, player } => {
                found.push(did(Action::Exerted, Some(*player), Some(*object)));
            }
            Happened::Monstrous { object, player, .. } => {
                found.push(did(Action::BecameMonstrous, Some(*player), Some(*object)));
            }
            Happened::Renowned { object, player } => {
                found.push(did(Action::BecameRenowned, Some(*player), Some(*object)));
            }
            Happened::Exploited { object, player, .. } => {
                found.push(did(Action::Exploited, Some(*player), Some(*object)));
            }
            Happened::Mutated { object, player } => {
                found.push(did(Action::Mutated, Some(*player), Some(*object)));
            }
            Happened::Adapted { object, player } => {
                found.push(did(Action::Adapted, Some(*player), Some(*object)));
            }
            Happened::TurnedFaceUp { object, player, .. } => {
                found.push(did(Action::TurnedFaceUp, Some(*player), Some(*object)));
            }
            _ => {}
        }
    }
    found
}

/// What a `Did` pattern finds in `happened`: the player and the object, when the action has them, as the subjects.
pub(super) fn matching_did(
    pattern: &TriggerPattern,
    happened: &Happened,
    scope: &Scope<'_>,
) -> Option<Cause> {
    let (
        TriggerPattern::Did { action, who, what },
        Happened::Did {
            action: done,
            player,
            object,
            ability,
            amount,
            r113_spent,
        },
    ) = (pattern, happened)
    else {
        return None;
    };
    if action != done {
        return None;
    }
    let state = scope.state;
    let anyone = matches!(who, Ref::EachPlayer);
    if !anyone
        && !player.is_some_and(|player| scope.players(who).is_ok_and(|p| p.contains(&player)))
    {
        return None;
    }
    let reference = object.and_then(|id| state.object(id).map(GameObject::reference));
    // "An ability of an artifact they control": the player who did it is the one the selector's `R115Causer` names.
    let caused = scope.caused.or_else(|| {
        player.map(|player| crate::triggers::CausedBy {
            player,
            object: None,
            activating: None,
            r109_casting: None,
        })
    });
    if !chosen(&scope.clone().with_caused(caused), what, reference)? {
        return None;
    }
    let mut subjects: Vec<Target> = player
        .iter()
        .map(|player| Target::Player(*player))
        .collect();
    subjects.extend(reference.map(Target::Object));
    let mut cause = counted(state, subjects, *amount);
    // "Copy that ability": the ability activated did it (`Ref::Dealer`), as the spell or ability that targets does.
    cause.source = *ability;
    // "If mana from a Treasure was spent to activate it": the sources of the activation's mana.
    cause.r113_spent_from.clone_from(r113_spent);
    Some(cause)
}

/// The permanents on the battlefield before and after the batch whose controller differs: the controller is the result
/// of the layers (CR 613.1b), which no event carries, so it is read off the two states when an event could change it.
pub(super) fn controller_changes(
    pre: &GameState,
    post: &GameState,
    events: &[Event],
) -> Vec<Happened> {
    let may_change = events.iter().any(|event| {
        matches!(
            event,
            Event::EffectCreated { .. }
                | Event::EffectExpired { .. }
                | Event::ZoneChanged { .. }
                | Event::Attached { .. }
                | Event::Unattached { .. }
                | Event::PlayerLost { .. }
                | Event::ObjectLeftGame { .. }
        )
    });
    if !may_change {
        return Vec::new();
    }
    pre.objects()
        .filter(|object| object.zone() == Zone::Battlefield)
        .filter_map(|object| {
            let before = controller_of(pre, object.id())?;
            // A permanent that left the battlefield is out of its controller's control too (the Khârn the Betrayer ruling).
            let lost = || did(Action::R112LostControl, Some(before), Some(object.id()));
            let stayed = post.object(object.id()).is_some_and(|now| {
                now.zone() == Zone::Battlefield && now.counter() == object.counter()
            });
            if !stayed {
                return Some(vec![lost()]);
            }
            let after = controller_of(post, object.id())?;
            (before != after).then(|| {
                let mut found = vec![
                    did(Action::ChangedController, Some(after), Some(object.id())),
                    lost(),
                ];
                if post.is_opponent(before, after) {
                    found.push(did(
                        Action::ControlTakenByOpponent,
                        Some(before),
                        Some(object.id()),
                    ));
                }
                found
            })
        })
        .flatten()
        .collect()
}

/// Whether the object, if there is one, is among what the selector picks; an empty selector picks anything.
fn chosen(
    scope: &Scope<'_>,
    what: &Selector,
    reference: Option<crate::object::ObjectRef>,
) -> Option<bool> {
    if what.is_empty() {
        return Some(true);
    }
    scope.selects(what, reference?).ok()
}

/// The actions an `AbilityActivated` of the `index`th ability of `source` from `origin` is: an activation that isn't of
/// a mana ability, of any ability, of its kinds (exhaust, boast) and of a loyalty ability.
fn activated(
    pre: &GameState,
    post: &GameState,
    player: PlayerId,
    source: ObjectId,
    index: usize,
    origin: AbilitySource,
) -> Vec<Happened> {
    let address = AbilityRef {
        object: source,
        ability: index,
        source: origin,
    };
    let rules = ability_reader::ability(pre, address);
    let mana = rules.as_ref().is_some_and(|rules| rules.is_mana_ability());
    // "Without {T} in its activation cost" counts a mana ability too: a mana ability that does not tap logs this event
    // beside `ManaAbilityActivated`.
    let untapped = rules
        .as_deref()
        .is_some_and(without_tap)
        .then(|| Happened::Did {
            r113_spent: Vec::new(),
            action: Action::ActivatedWithoutTap,
            player: Some(player),
            object: Some(source),
            ability: activated_on_stack(post, source, index, origin)
                .and_then(|id| post.object(id))
                .map(GameObject::reference),
            amount: 0,
        });
    // A mana ability of a shape the payment runs logs its activation as `ManaAbilityActivated`, and this event stands
    // for it only for a limit; one of another shape is announced, and this event is its activation.
    if mana {
        let announced = rules
            .as_ref()
            .is_some_and(|rules| mana_shape(rules).is_none());
        let mut found = if announced {
            vec![did(Action::ActivatedAny, Some(player), Some(source))]
        } else {
            Vec::new()
        };
        // "Whenever you activate an exhaust ability" counts one that is a mana ability too.
        found.extend(
            rules
                .as_deref()
                .map_or_default(Action::activation_kinds)
                .into_iter()
                .map(|kind| did(kind, Some(player), Some(source))),
        );
        found.extend(untapped);
        return found;
    }
    let on_stack = activated_on_stack(post, source, index, origin);
    let kinds = rules.as_deref().map_or_default(Action::activation_kinds);
    let loyalty = rules
        .as_deref()
        .is_some_and(|rules| matches!(rules, Ability::Loyalty { .. }));
    let removed = r5508_loyalty_removed(post, rules.as_deref(), on_stack);
    // What the cost sacrificed is read from the ability on the stack after the activation.
    let sacrificing = on_stack
        .and_then(|id| post.object(id))
        .is_some_and(crate::r6104_activation_facts::r6104_paid_by_sacrifice);
    let adding = ability_reader::keyword_adding(pre, address);
    let eternalize = matches!(
        adding,
        Some(mtg_cards::keyword::Keyword::Eternalize(_) | mtg_cards::keyword::Keyword::Embalm(_))
    );
    let outlast = matches!(adding, Some(mtg_cards::keyword::Keyword::Outlast(_)));
    let ninjutsu = matches!(
        adding,
        Some(
            mtg_cards::keyword::Keyword::Ninjutsu(_)
                | mtg_cards::keyword::Keyword::CommanderNinjutsu(_)
        )
    );
    let exhaust = kinds.contains(&Action::ActivatedExhaust);
    // The mana the activation spent, which the ability on the stack keeps (CR 601.2h, 602.2b).
    let spent: Vec<mtg_cards::spend::SpentFrom> = on_stack
        .and_then(|id| post.object(id))
        .map_or_default(|object| object.choices.spent_from().to_vec());
    [Action::Activated, Action::ActivatedAny]
        .into_iter()
        .chain(kinds)
        .chain(eternalize.then_some(Action::ActivatedEternalizeOrEmbalm))
        .chain(outlast.then_some(Action::ActivatedOutlast))
        .chain(ninjutsu.then_some(Action::ActivatedNinjutsu))
        .chain(exhaust.then_some(Action::ActivatedExhaustNotMana))
        .chain(sacrificing.then_some(Action::R6104ActivatedSacrificing))
        .chain(loyalty.then_some(Action::ActivatedLoyalty))
        .map(|action| Happened::Did {
            r113_spent: spent.clone(),
            action,
            player: Some(player),
            object: Some(source),
            ability: on_stack
                .and_then(|id| post.object(id))
                .map(GameObject::reference),
            // The loyalty counters removed to activate it ("if you removed two or more loyalty counters to activate it").
            amount: if action == Action::ActivatedLoyalty {
                removed
            } else {
                0
            },
        })
        .chain(untapped)
        .collect()
}

/// "Whenever a creature you control exploits a non-Human creature": the action when the creature sacrificed was not a
/// Human as it last was on the battlefield, with its power then as the amount (none below 0).
fn r5510_non_human(
    pre: &GameState,
    object: ObjectId,
    sacrificed: ObjectId,
    player: PlayerId,
) -> Option<Happened> {
    let (types, every) = crate::characteristics::creature_types(pre, sacrificed);
    if every || types.iter().any(|subtype| subtype.0 == "Human") {
        return None;
    }
    let power = crate::characteristics::characteristics(pre, sacrificed)?
        .power
        .unwrap_or(0);
    Some(Happened::Did {
        r113_spent: Vec::new(),
        action: Action::ExploitedNonHuman,
        player: Some(player),
        object: Some(object),
        ability: None,
        amount: u32::try_from(power).unwrap_or(0),
    })
}
