//! Last known information: an object as it was, kept after it has changed or gone (CR 113.7a, 608.2h).

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::ZoneKind;
use mtg_cards::value::{Amount, CastWay, Condition, CounterKind};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaType;
use serde::{Deserialize, Serialize};

use crate::ability_reader::keyword_abilities;
use crate::characteristics::{Characteristics, base, seen_as};
use crate::keywords::keywords_of;
use crate::object::{FaceDown, GameObject, ObjectRef};
use crate::state::GameState;
use crate::zones::Zone;

/// How a spell was cast, which every player saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CastRecord {
    /// The kind of zone it was cast from.
    pub from: ZoneKind,
    /// Who cast it.
    pub by: PlayerId,
}

/// What a permanent keeps of how it came to be: facts of the cast or the craft its abilities read after it has left
/// (CR 608.2h).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CameBy {
    /// The conditions that held as it was cast (`Condition::AsCast`).
    pub held: Vec<Condition>,
    /// The amounts counted as it was cast (`Amount::CountedAsCast`), each with its number.
    pub counted: Vec<(Amount, i64)>,
    /// Whether it was cast at a time its caster couldn't have cast a sorcery.
    pub off_sorcery_timing: bool,
    /// The cards exiled to craft it (CR 702.167c).
    pub crafted: Vec<ObjectRef>,
}

/// An object as it was at one moment; the engine keeps one in the places listed in `docs/cards-dsl.md` only.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[allow(clippy::struct_excessive_bools)]
pub struct Snapshot {
    /// The object.
    pub id: ObjectId,
    /// Its zone-change counter then: the snapshot describes this object and no later one.
    pub counter: u32,
    /// Who controlled it.
    pub controller: PlayerId,
    /// Who owned it.
    pub owner: PlayerId,
    /// Where it was.
    pub zone: Zone,
    /// What it was, with every continuous effect applied.
    pub characteristics: Characteristics,
    /// The keywords it had once layer 6 was through with it: those it prints and those effects gave, less those
    /// effects took away (CR 613.1f), which last-known information reads (CR 608.2h).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(type = "Array<unknown>", optional))]
    pub keywords: Vec<Keyword>,
    /// The counters on it, by kind.
    pub counters: Vec<(CounterKind, u32)>,
    /// The objects attached to it, in id order.
    pub attachments: Vec<ObjectId>,
    /// Why it lay face down, when it did: the characteristics above are for the players who may look at it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub face_down: Option<FaceDown>,
    /// The X it was cast with, as the object remembers it (CR 107.3m): a spell on the stack and the permanent it became.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub x: Option<u32>,
    /// The optional costs it was cast with, by index (kicker, buyback and the like), as the object remembers them: its
    /// triggered abilities read them after it has left.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<usize>>", optional))]
    pub paid: Vec<usize>,
    /// The alternative cost it was cast for, as the object remembers it: its triggered abilities read it after it has left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub way: Option<CastWay>,
    /// The kind of zone it was cast from and who cast it: a turn's record of a spell reads them after it has resolved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cast: Option<CastRecord>,
    /// The mana spent to cast it, as the object remembers it: its triggered abilities read it after it has left.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<mtg_core::mana::ManaType>>", optional)
    )]
    pub spent: Vec<ManaType>,
    /// The sources of that mana.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<mtg_cards::spend::SpentFrom>>", optional)
    )]
    pub spent_from: Vec<mtg_cards::spend::SpentFrom>,
    /// The creatures that convoked its spell (CR 702.51).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectRef>>", optional))]
    pub convoked: Vec<ObjectRef>,
    /// The face of a card with several faces it was in use as (the back face of a transformed permanent); left out for
    /// the card as a whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub face: Option<u8>,
    /// The copiable values it had when it was a copy of another object (CR 707.2), or of its cards together when it
    /// was a merged permanent (CR 729.2a), which a token or a copy made from it after it left reads; absent for any other
    /// object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub copy: Option<Arc<CardDefinition>>,
    /// What it was made of when it was a merged permanent (CR 729): the characteristics of its topmost card (or of the
    /// copy effect it was under) with the abilities of the other cards, which its abilities read after it has left;
    /// absent for any other object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub merged: Option<Arc<CardDefinition>>,
    /// The other cards of a merged permanent as the objects they become when it leaves (CR 729.3, 713.8c): "that card" then
    /// names them too; empty for any other object.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub apart: Vec<ObjectRef>,
    /// Whether it was a token, for a merged permanent (CR 731.2d); absent for any other object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub merged_token: Option<bool>,
    /// How many times it had mutated when it left (CR 702.140), which "the number of times this creature has mutated"
    /// reads; absent for an object that never merged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub mutations: Option<u32>,
    /// The permanent it was attached to, as the object it was then: what "enchanted creature" names once the Aura has
    /// left (CR 112.7a, 608.2h).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub host: Option<ObjectRef>,
    /// The player it was attached to: what "enchanted player" names once the Aura has left (CR 113.7a, 608.2h).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub host_player: Option<PlayerId>,
    /// Whether it was suspected (CR 701.60): "if the sacrificed creature was suspected" reads it after it has left.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub suspected: bool,
    /// Whether it was tapped: "if this artifact is untapped" reads it after it has left (CR 608.2h).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub tapped: bool,
    /// What it was attacking (CR 508.1): "if it was attacking" reads it after it has left; absent for any other object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub attacking: Option<crate::combat::AttackTarget>,
    /// Whether it was blocking (CR 509.1g): "if it was blocking" reads it after it has left.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub blocking: bool,
    /// Whether it was the only attacking or the only blocking creature (CR 506.5): "if it was attacking or blocking
    /// alone" reads it after it has left.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub alone: bool,
    /// What it chose as it entered or since (a chosen type, player, color or name), which "the chosen ..." reads after
    /// it has left (CR 608.2h, 113.7a); absent when it chose nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub chosen: Option<crate::object::Chosen>,
    /// The printed side it showed (its name, cost, subtypes) when that was not its card as a whole: the values of a copy
    /// effect, of a merged permanent or of the face in use, which it no longer shows once it has left (CR 608.2h).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub shown: Option<Arc<CardDefinition>>,
    /// Its mana value, without the X of a spell on the stack (CR 202.3, 712.8e).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub mana_value: Option<u32>,
    /// What it kept of its cast or its craft; absent when there was nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub came_by: Option<Box<CameBy>>,
}

impl Snapshot {
    /// The reference that names the object this snapshot describes.
    pub const fn reference(&self) -> ObjectRef {
        ObjectRef {
            id: self.id,
            counter: self.counter,
        }
    }
}

/// The object `id` as it is now, or `None` when there is no such object.
pub fn snapshot(state: &GameState, id: ObjectId) -> Option<Snapshot> {
    let object = state.object(id)?;
    let (characteristics, controller) = seen_as(state, id)?;
    let keywords = keywords_of(state, id);
    Some(made_of(
        state,
        object,
        (characteristics.into_owned(), controller),
        keywords,
    ))
}

/// The object `id`, which comes to be in the event being folded and stands in no zone's list yet, as it is now: the layers
/// leave such an object out, so it is as it is printed and no pass over them is worked out for it.
pub(crate) fn of_new(state: &GameState, id: ObjectId) -> Option<Snapshot> {
    let shot = as_printed(state, id);
    // A clone works out layers of its own, so the state's still wait for the next reading.
    debug_assert!(
        snapshot(&state.clone(), id) == shot,
        "{id:?} is not as it is printed"
    );
    shot
}

/// The object `id` as it is with no effect applied to it.
pub(crate) fn as_printed(state: &GameState, id: ObjectId) -> Option<Snapshot> {
    let object = state.object(id)?;
    let seen = (base(object), object.controller());
    Some(made_of(state, object, seen, keyword_abilities(state, id)))
}

/// The snapshot of `object`, which the layers made what `seen` says with the keywords `keywords`.
fn made_of(
    state: &GameState,
    object: &GameObject,
    (characteristics, controller): (Characteristics, PlayerId),
    keywords: Vec<&Keyword>,
) -> Snapshot {
    let id = object.id();
    Snapshot {
        id,
        counter: object.counter(),
        controller,
        owner: object.owner(),
        zone: object.zone(),
        characteristics,
        keywords: keywords.into_iter().cloned().collect(),
        counters: object.permanent().map_or_else(
            || {
                object
                    .card_counters
                    .iter()
                    .map(|(kind, count)| (kind.clone(), *count))
                    .collect()
            },
            |permanent| {
                permanent
                    .counters()
                    .map(|(kind, count)| (kind.clone(), count))
                    .collect()
            },
        ),
        attachments: state.attachments_of(id),
        face_down: object.face_down(),
        x: object.announced_x(),
        paid: object.paid_costs().to_vec(),
        way: object.cast_way(),
        cast: object
            .cast_record()
            .map(|(from, by)| CastRecord { from, by }),
        spent: object.mana_spent().to_vec(),
        spent_from: object.mana_spent_from().to_vec(),
        convoked: object.convoked().to_vec(),
        // A copy of a Room is in use as the door unlocked on it, which its own card has no face for.
        face: object.face().or_else(|| {
            let doors = object.permanent().map(|permanent| permanent.doors)?;
            object.cle_room().and_then(|_| doors.face())
        }),
        copy: copiable(object),
        merged: object.merged().map(|cards| match object.copy_effect() {
            Some(copy) => Arc::clone(copy.shared()),
            None => cards.shared(),
        }),
        apart: crate::merged::become_apart(object),
        merged_token: object.merged().map(|_| object.is_token()),
        mutations: object.merged().map(crate::merged::Merged::mutations),
        host: (object.zone() == Zone::Battlefield)
            .then(|| {
                object
                    .permanent()
                    .and_then(crate::object::PermanentState::attached_to)
            })
            .flatten(),
        host_player: state.player_host_of(id),
        tapped: object
            .permanent()
            .is_some_and(crate::object::PermanentState::tapped),
        suspected: object
            .permanent()
            .is_some_and(crate::object::PermanentState::suspected),
        attacking: state
            .combat()
            .attackers()
            .iter()
            .find(|attacker| attacker.object() == id)
            .map(crate::combat::Attacker::target),
        blocking: state.combat().is_blocking(id),
        alone: state.combat().is_attacking_alone(id) || state.combat().is_blocking_alone(id),
        chosen: object
            .permanent()
            .and_then(crate::object::PermanentState::chosen)
            .cloned(),
        shown: shown(object),
        mana_value: Some(object.mana_value()),
        came_by: came_by(object),
    }
}

/// What the object keeps of its cast or its craft, when there is anything.
fn came_by(object: &crate::object::GameObject) -> Option<Box<CameBy>> {
    let crafted = object
        .permanent()
        .map_or(&[][..], |permanent| &permanent.r6702_crafted);
    let nothing = object.held_as_cast.is_empty()
        && object.counted_as_cast.is_empty()
        && !object.off_sorcery_timing
        && crafted.is_empty();
    (!nothing).then(|| {
        Box::new(CameBy {
            held: object.held_as_cast.clone(),
            counted: object.counted_as_cast.clone(),
            off_sorcery_timing: object.off_sorcery_timing,
            crafted: crafted.to_vec(),
        })
    })
}

/// The card the object shows, when that is not its own.
fn shown(object: &crate::object::GameObject) -> Option<Arc<CardDefinition>> {
    let card = object.card();
    if std::ptr::eq(card, Arc::as_ptr(&object.def)) {
        return None;
    }
    let copied = object.copy_effect().map(crate::copies::CopyEffect::shared);
    Some(match copied {
        Some(copied) if std::ptr::eq(card, Arc::as_ptr(copied)) => Arc::clone(copied),
        _ => Arc::new(card.clone()),
    })
}

/// The copiable values the object leaves for a copy of it: those of its copy effect, or of a merged permanent as the
/// cards together (CR 707.2, 729.2a).
fn copiable(object: &crate::object::GameObject) -> Option<Arc<CardDefinition>> {
    match (object.copy_effect(), object.merged()) {
        (Some(copy), _) => Some(Arc::clone(copy.shared())),
        (None, Some(cards)) => Some(Arc::new(cards.copiable_card().copiable())),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a snapshot says what an object was with every continuous effect applied, names the object it describes by its zone-change counter, and the counter moves with every change of zone and with nothing else.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use mtg_cards::refs::{Pred, Selector as Select};
    use mtg_core::card::CardType;
    use mtg_core::ids::EffectId;
    use rstest::rstest;

    use super::*;
    use crate::effects::{ContinuousEffect, Duration, Modification, Selector};
    use crate::events::{Event, ZoneCause};
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::keywords::keywords_of;
    use crate::resolve::Scope;
    use crate::turn::Step;

    fn game() -> GameState {
        state(
            vec![vec![creature("Spell", 0, 0)], vec![]],
            vec![vec![creature("Bear", 2, 2)], vec![creature("Ogre", 3, 4)]],
        )
    }

    fn bear(game: &GameState) -> ObjectId {
        game.zone(Zone::Battlefield)[0]
    }

    fn moved(object: ObjectId, from: Zone, to: Zone) -> Event {
        Event::ZoneChanged {
            object,
            from,
            to,
            cause: ZoneCause::Moved,
        }
    }

    #[test]
    fn a_snapshot_records_who_owned_and_controlled_what_and_where() {
        let game = game();
        let shot = snapshot(&game, bear(&game)).unwrap();
        assert_eq!(shot.id, bear(&game));
        assert_eq!(shot.counter, 0);
        assert_eq!((shot.owner, shot.controller), (PlayerId(0), PlayerId(0)));
        assert_eq!(shot.zone, Zone::Battlefield);
        assert!(shot.characteristics.types.contains(CardType::Creature));
        assert_eq!(
            (shot.characteristics.power, shot.characteristics.toughness),
            (Some(2), Some(2))
        );
        assert!(shot.counters.is_empty() && shot.attachments.is_empty());
        assert_eq!(
            shot.reference(),
            game.object(bear(&game)).unwrap().reference()
        );
    }

    #[test]
    fn a_snapshot_has_the_continuous_effects_applied() {
        let mut game = game();
        let id = bear(&game);
        let effect = ContinuousEffect::new(
            EffectId(0),
            Selector::objects(&game, [id]),
            Modification::ModifyPowerToughness {
                power: 3,
                toughness: 3,
            },
            Duration::UntilEndOfTurn,
            0,
        );
        apply_event(
            &mut game,
            &Event::EffectCreated {
                effect: effect.into(),
            },
        )
        .unwrap();
        let shot = snapshot(&game, id).unwrap();
        assert_eq!(shot.characteristics.power, Some(5));
        // The printed card did not change; the snapshot is of the derived object.
        assert_eq!(game.object(id).unwrap().card().power, Some(2));
    }

    /// What a scope that knows the snapshot reads of the object once it has left: name, mana value, whether it is a Wall.
    fn read_after(game: &mut GameState, id: ObjectId) -> (i64, Vec<bool>) {
        let shot = snapshot(game, id).unwrap();
        let from = game.object(id).unwrap().zone();
        apply_event(game, &moved(id, from, Zone::Graveyard(PlayerId(0)))).unwrap();
        let scope = Scope {
            snapshots: vec![&shot],
            ..Scope::announcing(game, PlayerId(0), shot.reference())
        };
        let named = |json: &str| {
            let selector: Select = serde_json::from_str(json).unwrap();
            scope.selects(&selector, shot.reference()).unwrap()
        };
        let value = |least: i64| {
            named(&format!(
                r#"[{{"Compare":{{"stat":"ManaValue","op":"Eq","to":{least}}}}}]"#
            ))
        };
        (
            (0..20).find(|n| value(*n)).unwrap(),
            vec![
                named(r#"[{"Named":"Golem"}]"#),
                named(r#"[{"Subtype":"Golem"}]"#),
                named(r#"[{"Named":"Bear"}]"#),
            ],
        )
    }

    #[rstest]
    #[case::the_card_itself(false, (2, vec![false, false, true]))]
    #[case::a_copy(true, (6, vec![true, true, false]))]
    fn what_left_is_read_by_the_printed_side_it_showed(
        #[case] copy: bool,
        #[case] wanted: (i64, Vec<bool>),
    ) {
        let printed = |name: &str, cost: &str, subtype: &str| {
            let mut card = CardDefinition::new(name)
                .with_type(CardType::Creature)
                .with_subtype(subtype)
                .with_power_toughness(2, 2);
            card.mana_cost = Some(mtg_core::mana::ManaCost::parse(cost).unwrap());
            Arc::new(card)
        };
        let bear = printed("Bear", "{1}{G}", "Bear");
        let golem = printed("Golem", "{6}", "Golem");
        let mut game = state(vec![vec![], vec![]], vec![vec![bear, golem], vec![]]);
        let ids = game.zone(Zone::Battlefield).to_vec();
        if copy {
            let of = game.object(ids[1]).unwrap().reference();
            let definition = crate::copies::copiable_values(&game, of, None).unwrap();
            let event = Event::BecameCopy(crate::copies::BecameCopy {
                object: ids[0],
                of,
                definition: Arc::new(definition),
                until_end_of_turn: false,
                until_next_turn_of: None,
                attached_by: None,
                r6104_while_tapped: None,
                ce8_until_left: None,
                r707_static: None,
                r115_until_face_down: false,
                r513_until_end_step: false,
            });
            apply_event(&mut game, &event).unwrap();
        }
        assert_eq!(read_after(&mut game, ids[0]), wanted);
    }

    #[test]
    fn there_is_no_snapshot_of_what_does_not_exist() {
        assert!(snapshot(&game(), ObjectId(999)).is_none());
    }

    #[rstest]
    #[case::to_the_graveyard(Zone::Graveyard(PlayerId(0)), 1)]
    #[case::to_exile(Zone::Exile, 1)]
    #[case::to_a_hand(Zone::Hand(PlayerId(0)), 1)]
    fn every_change_of_zone_makes_a_new_object(#[case] to: Zone, #[case] counter: u32) {
        let mut game = game();
        let id = bear(&game);
        let before = game.object(id).unwrap().reference();
        apply_event(&mut game, &moved(id, Zone::Battlefield, to)).unwrap();
        let after = game.object(id).unwrap().reference();
        assert_eq!(after.counter, counter);
        assert_ne!(before, after);
        // And back again is yet another object.
        apply_event(&mut game, &moved(id, to, Zone::Battlefield)).unwrap();
        assert_eq!(game.object(id).unwrap().counter(), counter + 1);
    }

    #[test]
    fn nothing_but_a_change_of_zone_moves_the_counter() {
        let mut game = game();
        let id = bear(&game);
        let events = [
            Event::PermanentTapped { object: id },
            Event::PermanentUntapped { object: id },
            Event::DamageCleared,
            Event::PriorityGranted {
                player: PlayerId(0),
            },
            Event::StepBegan { step: Step::Main2 },
            Event::LifeGained {
                player: PlayerId(0),
                amount: 3,
            },
        ];
        for event in &events {
            apply_event(&mut game, event).unwrap();
        }
        assert_eq!(game.object(id).unwrap().counter(), 0);
    }

    #[test]
    fn a_spell_and_its_card_are_one_object_whose_counter_moves_when_it_is_cast() {
        let mut game = game();
        let card = game.zone(Zone::Hand(PlayerId(0)))[0];
        assert_eq!(game.object(card).unwrap().counter(), 0);
        apply_event(
            &mut game,
            &Event::SpellCast {
                player: PlayerId(0),
                object: card,
                choices: crate::choose::Choices::default(),
            },
        )
        .unwrap();
        assert_eq!(game.object(card).unwrap().counter(), 1);
        assert_eq!(game.object(card).unwrap().zone(), Zone::Stack);
    }

    fn printing(keywords: &[Keyword]) -> Arc<CardDefinition> {
        let mut card = CardDefinition::new("Flier")
            .with_type(CardType::Creature)
            .with_power_toughness(2, 2);
        for keyword in keywords {
            card = card.with_rules(Ability::Keyword(keyword.clone()));
        }
        Arc::new(card)
    }

    /// Seat 0 controls a creature that prints flying and lifelink.
    fn flier() -> (GameState, ObjectId) {
        let game = state(
            vec![vec![], vec![]],
            vec![
                vec![printing(&[Keyword::Flying, Keyword::Lifelink])],
                vec![],
            ],
        );
        let id = game.zone(Zone::Battlefield)[0];
        (game, id)
    }

    fn change(game: &mut GameState, id: ObjectId, modification: Modification, n: u64) {
        let effect = ContinuousEffect::new(
            EffectId(n),
            Selector::objects(game, [id]),
            modification,
            Duration::UntilEndOfTurn,
            n,
        );
        apply_event(
            game,
            &Event::EffectCreated {
                effect: effect.into(),
            },
        )
        .unwrap();
    }

    #[rstest]
    #[case::as_printed(&[], &[Keyword::Flying, Keyword::Lifelink])]
    #[case::one_given(
        &[Modification::AddKeyword(Keyword::Haste)],
        &[Keyword::Flying, Keyword::Lifelink, Keyword::Haste]
    )]
    #[case::one_given_twice(
        &[Modification::AddKeyword(Keyword::Haste), Modification::AddKeyword(Keyword::Haste)],
        &[Keyword::Flying, Keyword::Lifelink, Keyword::Haste]
    )]
    #[case::one_printed_given_again(
        &[Modification::AddKeyword(Keyword::Flying)],
        &[Keyword::Flying, Keyword::Lifelink]
    )]
    #[case::one_taken_away(&[Modification::RemoveKeyword(Keyword::Flying)], &[Keyword::Lifelink])]
    #[case::one_taken_away_that_was_not_there(
        &[Modification::RemoveKeyword(Keyword::Haste)],
        &[Keyword::Flying, Keyword::Lifelink]
    )]
    #[case::locked_away(&[Modification::LockKeyword(Keyword::Flying)], &[Keyword::Lifelink])]
    #[case::locked_before_it_is_given(
        &[Modification::LockKeyword(Keyword::Haste), Modification::AddKeyword(Keyword::Haste)],
        &[Keyword::Flying, Keyword::Lifelink]
    )]
    #[case::locked_after_it_is_given(
        &[Modification::AddKeyword(Keyword::Haste), Modification::LockKeyword(Keyword::Haste)],
        &[Keyword::Flying, Keyword::Lifelink]
    )]
    #[case::locked_one_of_two_given(
        &[Modification::LockKeyword(Keyword::Haste), Modification::AddKeyword(Keyword::Flying), Modification::AddKeyword(Keyword::Haste)],
        &[Keyword::Flying, Keyword::Lifelink]
    )]
    #[case::every_ability_taken_away(&[Modification::LoseAbilities], &[])]
    #[case::given_after_the_loss(
        &[Modification::LoseAbilities, Modification::AddKeyword(Keyword::Haste)],
        &[Keyword::Haste]
    )]
    #[case::given_before_the_loss(
        &[Modification::AddKeyword(Keyword::Haste), Modification::LoseAbilities],
        &[]
    )]
    #[case::given_and_taken_away(
        &[Modification::AddKeyword(Keyword::Haste), Modification::RemoveKeyword(Keyword::Haste)],
        &[Keyword::Flying, Keyword::Lifelink]
    )]
    fn a_snapshot_holds_the_keywords_the_object_had_after_layer_6(
        #[case] effects: &[Modification],
        #[case] expected: &[Keyword],
    ) {
        let (mut game, id) = flier();
        for (n, modification) in effects.iter().enumerate() {
            change(&mut game, id, modification.clone(), n as u64 + 1);
        }
        assert_eq!(snapshot(&game, id).unwrap().keywords, expected);
    }

    #[test]
    fn a_card_that_is_not_a_permanent_has_the_keywords_it_prints() {
        let game = state(
            vec![vec![printing(&[Keyword::Haste])], vec![]],
            vec![vec![], vec![]],
        );
        let card = game.zone(Zone::Hand(PlayerId(0)))[0];
        assert_eq!(snapshot(&game, card).unwrap().keywords, [Keyword::Haste]);
    }

    #[test]
    fn the_keywords_are_left_out_of_the_data_while_there_are_none() {
        let (game, id) = flier();
        let with = serde_json::to_value(snapshot(&game, id).unwrap()).unwrap();
        assert_eq!(with["keywords"], serde_json::json!(["Flying", "Lifelink"]));
        let bare = state(
            vec![vec![], vec![]],
            vec![vec![creature("Bear", 2, 2)], vec![]],
        );
        let none = serde_json::to_value(snapshot(&bare, bare.zone(Zone::Battlefield)[0]).unwrap())
            .unwrap();
        assert!(none.get("keywords").is_none(), "{none}");
        let again: Snapshot = serde_json::from_value(with).unwrap();
        assert_eq!(again, snapshot(&game, id).unwrap());
    }

    #[rstest]
    #[case::given_before_it_left(
        Some(Modification::AddKeyword(Keyword::Haste)),
        Keyword::Haste,
        true
    )]
    #[case::printed_and_kept(None, Keyword::Flying, true)]
    #[case::printed_and_taken_away(
        Some(Modification::RemoveKeyword(Keyword::Flying)),
        Keyword::Flying,
        false
    )]
    #[case::printed_and_lost(Some(Modification::LoseAbilities), Keyword::Lifelink, false)]
    #[case::never_had(None, Keyword::Haste, false)]
    fn last_known_information_reads_the_keywords_the_object_had_not_the_ones_its_card_prints(
        #[case] effect: Option<Modification>,
        #[case] keyword: Keyword,
        #[case] had: bool,
    ) {
        let (mut game, id) = flier();
        if let Some(modification) = effect {
            change(&mut game, id, modification, 1);
        }
        let source = game.object(id).unwrap().reference();
        let shot = snapshot(&game, id).unwrap();
        apply_event(
            &mut game,
            &moved(id, Zone::Battlefield, Zone::Graveyard(PlayerId(0))),
        )
        .unwrap();
        // The card in the graveyard prints flying and lifelink whatever happened to the permanent it was.
        assert_eq!(
            keywords_of(&game, id),
            [&Keyword::Flying, &Keyword::Lifelink]
        );
        let scope = Scope {
            snapshots: vec![&shot],
            ..Scope::announcing(&game, PlayerId(0), source)
        };
        let selector = Select(vec![Pred::HasKeyword(keyword)]);
        assert_eq!(scope.selects(&selector, shot.reference()).unwrap(), had);
    }
}
