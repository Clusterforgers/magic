//! `Effect::Exile`: objects are exiled (CR 406, 701.13).

use mtg_cards::effect::Effect;
use mtg_cards::modify::Duration;
use mtg_cards::refs::{EXILED_SLOT, Ref};

use super::moved_as::count_entry;
use super::wrong_effect;
use crate::choose::{Questions, Stop, Target};
use crate::events::{Event, ZoneCause};
use crate::memory::Remembered;
use crate::object::{GameObject, ObjectKind, ObjectRef};
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::snapshot::snapshot;
use crate::zones::Zone;

/// Each object the effect names that is still where it was named moves to exile, all together, from whichever zone it
/// is in. Every move carries `ZoneCause::Exiled` and the step carries what the object was. Indestructible does not
/// matter. An ability, which is not an object that changes zones, the spell that is resolving (unless the effect names it as
/// `This`, "Exile ~.", or as the one that would enter, "exile it instead": it leaves the stack by its own effect and no
/// graveyard move follows), an object already in exile that no earlier step
/// named, a permanent that is phased out, one that has changed zones since it was named and a name that repeats are passed
/// over. The effect's `as` name
/// holds the objects exiled as the objects they become in exile (CR 400.7), so a later step can return them.
///
/// With the duration `WhileSourceOnBattlefield` ("until ~ leaves the battlefield") the move carries the source in its
/// cause, and the cards return once it has left (`exile_return.rs`, CR 610.3). A source that left the battlefield before
/// the effect resolves has ended the duration already, so nothing is exiled at all (CR 610.3c).
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::Exile {
        what,
        bind,
        duration,
    } = effect
    else {
        return Err(wrong_effect("Exile"));
    };
    let state = cx.state();
    let cause = match duration {
        None => ZoneCause::Exiled,
        Some(Duration::WhileSourceOnBattlefield) => {
            if !crate::exile_return::holds(state, cx.scope.source) {
                return Ok(Run::Done {
                    events: Vec::new(),
                    bound: bind
                        .iter()
                        .flat_map(|name| [(name.clone(), Vec::new()), count_entry(name, 0)])
                        .collect(),
                    snapshots: Vec::new(),
                    next: Next::Sibling,
                });
            }
            ZoneCause::ExiledUntil {
                by: cx.scope.source,
            }
        }
        Some(Duration::UntilOpponentBecomesMonarch) => ZoneCause::ExiledUntilMonarch {
            by: cx.scope.controller,
        },
        Some(_) => return Err(ResolveError::Unsupported("Exile.Duration")),
    };
    let mut events = Vec::new();
    let mut snapshots = Vec::new();
    let mut exiled = Vec::new();
    let mut piles = Vec::new();
    let mut named = cx.scope.live_objects(what)?;
    // "Exile that card" / "exile ~" after it died: the card it became in the graveyard, one zone change on (CR 400.7e), as
    // `Move` finds it.
    if matches!(what, Ref::This) && cx.scope.cause.is_some() {
        for reference in cx.scope.objects(what)? {
            if let Some(card) = cx
                .scope
                .cls2_found_again(reference)
                .filter(|card| matches!(card.zone(), Zone::Graveyard(_)))
                && !named.iter().any(|seen| seen.id() == card.id())
            {
                named.push(card);
            }
        }
    }
    for card in cx.scope.followed_cards(what) {
        if !named.iter().any(|seen| seen.id() == card.id()) {
            named.push(card);
        }
    }
    for object in named {
        // A spell exiles itself only by name ("Exile ~.") or in place of its own entering (CR 614.6); a group that reaches
        // it by its zone leaves it be.
        let resolving_spell = object.zone() == Zone::Stack
            && object.id() == cx.resolving.object()
            && !matches!(what, Ref::This | Ref::Triggering);
        if object.kind() == ObjectKind::Ability
            || resolving_spell
            || passes_over(object.zone(), what)
        {
            continue;
        }
        snapshots.extend(snapshot(state, object.id()));
        events.push(Event::ZoneChanged {
            object: object.id(),
            from: object.zone(),
            to: Zone::Exile,
            cause,
        });
        piles.push(object);
        exiled.push(Target::Object(ObjectRef {
            id: object.id(),
            counter: object.counter() + 1,
        }));
        // An effect that finds a merged permanent in exile finds each of its cards (CR 729.3).
        exiled.extend(
            crate::merged::become_apart(object)
                .into_iter()
                .map(Target::Object),
        );
    }
    match ce7_last_of_piles(cx, &piles) {
        Ok(ordered) => events.extend(ordered),
        Err(stop) => return Stop::settle(Err(stop)),
    }
    Ok(Run::Done {
        events,
        bound: bind
            .iter()
            .flat_map(|name| {
                [
                    (name.clone(), exiled.clone()),
                    count_entry(name, exiled.len()),
                ]
            })
            .collect(),
        snapshots,
        next: Next::Sibling,
    })
}

/// Whether an effect that exiles `what` leaves a card in this zone be.
///
/// A phased-out permanent is treated as though it does not exist (CR 702.26b): an ability already on the stack cannot
/// exile it, so "exile this, then return it" leaves it phased out with its counters. A card in exile that an earlier step
/// named is exiled again: it changes no zone and is a new object (CR 406.7).
fn passes_over(zone: Zone, what: &Ref) -> bool {
    match zone {
        Zone::PhasedOut => true,
        Zone::Exile => !matches!(what, Ref::Bound(_)),
        _ => false,
    }
}

/// The cards of each merged or melded permanent among `piles` in the order in which the ability's controller has them
/// exiled, remembered by a source that asks which was the last (CR 613.7m; the Duplicant ruling): nothing for any other
/// source, and no question for a permanent of one card.
fn ce7_last_of_piles(cx: &Cx<'_>, piles: &[&GameObject]) -> Result<Vec<Event>, Stop> {
    let source = cx.scope.source;
    let state = cx.state();
    let mut questions = Questions::new(cx);
    let mut events = Vec::new();
    for object in piles.iter().filter(|object| object.merged().is_some()) {
        let cards = crate::merged::ce6_cards_in(object);
        let asks = cards.len() > 1
            && state.object(source.id).is_some_and(|by| {
                by.counter() == source.counter
                    && by.zone() == Zone::Battlefield
                    && crate::ability_reader::ce7_reads_last_exiled(by.card())
            });
        if !asks {
            continue;
        }
        let mut became = crate::merged::become_apart(object);
        became.push(ObjectRef {
            id: object.id(),
            counter: object.counter() + 1,
        });
        let text = "Put the exiled cards in order: the last one counts as exiled last.";
        let order = questions.order(cx.controller(), cards, text.to_owned())?;
        let objects: Vec<ObjectRef> = order
            .iter()
            .filter_map(|id| became.iter().find(|card| card.id == *id).copied())
            .collect();
        events.push(Event::Remembered(Box::new(Remembered {
            source,
            slot: EXILED_SLOT.to_owned(),
            objects,
            values: Vec::new(),
            replace: false,
        })));
    }
    Ok(events)
}

#[cfg(test)]
mod tests {
    //! Goal: an exile moves each object it names that is still where it was named to exile, from the battlefield, a graveyard, a hand, a library or the stack, all together, with the cause and as the object was, whether or not it is indestructible; abilities, the resolving spell (unless it exiles itself by name), objects already exiled, permanents that are phased out, names of objects that have changed zones and names that repeat are passed over; a chosen target is exiled while it is legal and the steps after it still read it as it was; the objects exiled are bound to the effect name as the objects they become in exile.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use mtg_cards::keyword::Keyword;
    use mtg_cards::refs::{Bounds, Selector, TargetSpec, Targetable};
    use mtg_core::card::CardType;
    use mtg_core::ids::{ObjectId, PlayerId};
    use rstest::rstest;

    use super::*;
    use crate::abilities::PutOnStack;
    use crate::choose::{Choices, Target};
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::object::ObjectRef;
    use crate::resolve::{Bindings, Resolving, Scope};
    use crate::state::GameState;

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    fn titan() -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Titan")
                .with_type(CardType::Creature)
                .with_power_toughness(5, 5)
                .with_rules(Ability::Keyword(Keyword::Indestructible)),
        )
    }

    fn totem() -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Totem")
                .with_type(CardType::Artifact)
                .with_rules(Ability::Activated {
                    cost: mtg_cards::cost::Cost(Vec::new()),
                    timing: mtg_cards::ability::Timing::Instant,
                    condition: None,
                    limit: None,
                    by: mtg_cards::ability::Activators::Controller,
                    from: mtg_cards::refs::ZoneKind::Battlefield,
                    uncopiable: false,
                    targets: Vec::new(),
                    effects: Vec::new(),
                }),
        )
    }

    /// Seat 0 controls the Source, a Wolf and a Totem and holds a Spell and a Ritual; seat 1 controls a Bear, an Ogre and
    /// an indestructible Titan and holds a Charm.
    fn game() -> GameState {
        state(
            vec![
                vec![creature("Spell", 1, 1), creature("Ritual", 1, 1)],
                vec![creature("Charm", 1, 1)],
            ],
            vec![
                vec![creature("Source", 1, 1), creature("Wolf", 2, 2), totem()],
                vec![creature("Bear", 2, 2), creature("Ogre", 3, 4), titan()],
            ],
        )
    }

    fn effect(json: &str) -> Effect {
        serde_json::from_str(json).unwrap()
    }

    fn named(game: &GameState, name: &str) -> ObjectRef {
        game.objects()
            .find(|o| o.card().name == name)
            .map(crate::object::GameObject::reference)
            .unwrap()
    }

    fn on(spec: &str) -> TargetSpec {
        TargetSpec {
            what: Targetable::Object(Selector(serde_json::from_str(spec).unwrap())),
            bounds: Bounds::default(),
            divide: None,
        }
    }

    /// Runs `effect` as the Source's resolution, or as `resolving`'s when it is given.
    fn run_with(
        game: &GameState,
        resolving: Option<ObjectRef>,
        bindings: &Bindings,
        chosen: Vec<Vec<Target>>,
        specs: &[TargetSpec],
        effect: &Effect,
    ) -> Result<Run, ResolveError> {
        let source = resolving.unwrap_or_else(|| named(game, "Source"));
        let resolving = Resolving::begin(source.id);
        let choices = Choices {
            targets: chosen,
            ..Choices::default()
        };
        let mut scope = Scope::announcing(game, ME, source);
        scope.bindings = bindings;
        scope.choices = &choices;
        scope.specs = specs.iter().collect();
        let cx = Cx {
            scope,
            resolving: &resolving,
        };
        run(&cx, effect)
    }

    fn exile_each(game: &GameState, filter: &str) -> Run {
        let exile = effect(&format!(r#"{{"Exile":{{"what":{{"Each":{filter}}}}}}}"#));
        run_with(game, None, &Bindings::new(), Vec::new(), &[], &exile).unwrap()
    }

    /// The moves a finished run proposes, as (object, from, to), and the objects its snapshots describe.
    fn exiled(run: Run) -> (Vec<(ObjectId, Zone, Zone)>, Vec<ObjectId>) {
        let Run::Done {
            events,
            bound,
            snapshots,
            next,
        } = run
        else {
            panic!("the effect is done");
        };
        assert!(bound.is_empty() && next == Next::Sibling);
        let moves = events
            .into_iter()
            .map(|event| match event {
                Event::ZoneChanged {
                    object,
                    from,
                    to,
                    cause: ZoneCause::Exiled,
                } => (object, from, to),
                other => panic!("only exiles were expected, got {other:?}"),
            })
            .collect();
        (moves, snapshots.into_iter().map(|shot| shot.id).collect())
    }

    fn names(game: &GameState, moves: &[(ObjectId, Zone, Zone)]) -> Vec<String> {
        moves
            .iter()
            .map(|(id, ..)| game.object(*id).unwrap().card().name.clone())
            .collect()
    }

    #[rstest]
    #[case::every_creature(
        r#"[{"Type":"Creature"}]"#,
        &["Source", "Wolf", "Bear", "Ogre", "Titan"]
    )]
    #[case::theirs_only(r#"[{"ControlledBy":"Opponents"}]"#, &["Bear", "Ogre", "Titan"])]
    #[case::an_artifact(r#"[{"Type":"Artifact"}]"#, &["Totem"])]
    #[case::by_name(r#"[{"Named":"Titan"}]"#, &["Titan"])]
    #[case::nothing_matches(r#"[{"Type":"Land"}]"#, &[])]
    #[case::hands(r#"[{"In":"Hand"}]"#, &["Spell", "Ritual", "Charm"])]
    #[case::a_hand_of_one_owner(r#"[{"In":"Hand"},{"OwnedBy":"Opponents"}]"#, &["Charm"])]
    #[case::libraries_of_the_table(r#"[{"In":"Library"},{"Named":"Library 0"}]"#, &["Library 0", "Library 0"])]
    fn all_selects_what_matches_wherever_it_is_and_indestructible_does_not_matter(
        #[case] filter: &str,
        #[case] expected: &[&str],
    ) {
        let game = game();
        let (moves, shots) = exiled(exile_each(&game, filter));
        assert_eq!(names(&game, &moves), expected);
        for (object, from, to) in &moves {
            assert_eq!(*from, game.object(*object).unwrap().zone());
            assert_eq!(*to, Zone::Exile);
        }
        assert_eq!(
            shots,
            moves.iter().map(|(object, ..)| *object).collect::<Vec<_>>(),
            "each object is kept as it was"
        );
    }

    #[test]
    fn a_graveyard_card_goes_from_the_graveyard() {
        let mut game = game();
        let bear = named(&game, "Bear");
        apply_event(
            &mut game,
            &Event::CreatureDied {
                object: bear.id,
                cause: crate::events::DeathCause::LethalDamage,
            },
        )
        .unwrap();
        let (moves, _) = exiled(exile_each(&game, r#"[{"In":"Graveyard"}]"#));
        assert_eq!(moves, [(bear.id, Zone::Graveyard(FOE), Zone::Exile)]);
    }

    #[test]
    fn a_spell_on_the_stack_is_exiled_and_the_resolving_one_is_not() {
        let mut game = game();
        let (spell, ritual) = (named(&game, "Spell"), named(&game, "Ritual"));
        for object in [spell, ritual] {
            apply_event(
                &mut game,
                &Event::SpellCast {
                    player: ME,
                    object: object.id,
                    choices: Choices::default(),
                },
            )
            .unwrap();
        }
        // The Ritual is on top, so it is the one resolving and the one that names the spells on the stack.
        let ritual = game.object(ritual.id).unwrap().reference();
        let exile = effect(r#"{"Exile":{"what":{"Each":["Spell"]}}}"#);
        let run = run_with(
            &game,
            Some(ritual),
            &Bindings::new(),
            Vec::new(),
            &[],
            &exile,
        )
        .unwrap();
        let (moves, shots) = exiled(run);
        assert_eq!(moves, [(spell.id, Zone::Stack, Zone::Exile)]);
        assert_eq!(shots, [spell.id]);
    }

    #[rstest]
    #[case::named_as_this(r#"{"Exile":{"what":"This"}}"#, true)]
    #[case::reached_by_its_zone(r#"{"Exile":{"what":{"Each":["Spell"]}}}"#, false)]
    #[case::reached_as_a_target(r#"{"Exile":{"what":{"Target":0}}}"#, false)]
    fn the_resolving_spell_leaves_the_stack_only_when_it_exiles_itself(
        #[case] json: &str,
        #[case] exiles_itself: bool,
    ) {
        let mut game = game();
        let ritual = named(&game, "Ritual");
        apply_event(
            &mut game,
            &Event::SpellCast {
                player: ME,
                object: ritual.id,
                choices: Choices::default(),
            },
        )
        .unwrap();
        let ritual = game.object(ritual.id).unwrap().reference();
        let specs = [on(r#"[{"In":"Stack"}]"#)];
        let run = run_with(
            &game,
            Some(ritual),
            &Bindings::new(),
            vec![vec![Target::Object(ritual)]],
            &specs,
            &effect(json),
        )
        .unwrap();
        let (moves, shots) = exiled(run);
        let expected: Vec<_> = exiles_itself
            .then_some((ritual.id, Zone::Stack, Zone::Exile))
            .into_iter()
            .collect();
        assert_eq!(moves, expected);
        assert_eq!(shots, expected.iter().map(|m| m.0).collect::<Vec<_>>());
    }

    #[rstest]
    #[case::as_this(r#"{"Exile":{"what":"This"}}"#)]
    #[case::as_a_bound_name(r#"{"Exile":{"what":{"Bound":"them"}}}"#)]
    #[case::as_a_target(r#"{"Exile":{"what":{"Target":0}}}"#)]
    fn a_permanent_that_is_phased_out_is_not_exiled_by_a_name_that_still_names_it(
        #[case] json: &str,
    ) {
        let mut game = game();
        let source = named(&game, "Source");
        apply_event(
            &mut game,
            &Event::PermanentPhasedOut {
                object: source.id,
                controller: ME,
                indirect: false,
                until: None,
                tapped: false,
                r112_visit: None,
            },
        )
        .unwrap();
        let bindings: Bindings = [("them".to_owned(), vec![Target::Object(source)])].into();
        let run = run_with(
            &game,
            None,
            &bindings,
            vec![vec![Target::Object(source)]],
            &[on(r#"[{"Type":"Creature"}]"#)],
            &effect(json),
        )
        .unwrap();
        assert_eq!(exiled(run).0, []);
    }

    #[test]
    fn an_ability_on_the_stack_does_not_change_zones() {
        let mut game = game();
        let totem = named(&game, "Totem");
        let ability = game.next_object();
        let put = PutOnStack {
            origin: crate::abilities::AbilitySource::default(),
            object: ability,
            source: totem,
            snapshot: crate::snapshot::snapshot(&game, totem.id).unwrap(),
            ability: 0,
            controller: ME,
            choices: Choices::default(),
            cause: None,
            delayed: None,
        };
        apply_event(&mut game, &Event::AbilityPutOnStack(Box::new(put))).unwrap();
        let named_ability: Bindings = [(
            "ability".to_owned(),
            vec![Target::Object(game.object(ability).unwrap().reference())],
        )]
        .into();
        let exile = effect(r#"{"Exile":{"what":{"Bound":"ability"}}}"#);
        let run = run_with(&game, None, &named_ability, Vec::new(), &[], &exile).unwrap();
        assert_eq!(exiled(run).0, []);
        let (moves, _) = exiled(exile_each(&game, r#"[{"In":"Stack"}]"#));
        assert_eq!(moves, []);
        let (moves, _) = exiled(exile_each(&game, r#"[{"Type":"Artifact"}]"#));
        assert_eq!(names(&game, &moves), ["Totem"], "its source is exiled");
    }

    #[test]
    fn what_is_already_exiled_or_has_changed_zones_or_repeats_is_passed_over() {
        let mut game = game();
        let (bear, ogre, wolf) = (
            named(&game, "Bear"),
            named(&game, "Ogre"),
            named(&game, "Wolf"),
        );
        let bindings: Bindings = [(
            "them".to_owned(),
            vec![
                Target::Object(bear),
                Target::Object(ogre),
                Target::Object(ogre),
                Target::Object(wolf),
                Target::Player(FOE),
            ],
        )]
        .into();
        for object in [bear, wolf] {
            apply_event(
                &mut game,
                &Event::ZoneChanged {
                    object: object.id,
                    from: Zone::Battlefield,
                    to: Zone::Exile,
                    cause: ZoneCause::Exiled,
                },
            )
            .unwrap();
        }
        // The Wolf is exiled again under its new counter: it is a new object that nothing named.
        let exile = effect(r#"{"Exile":{"what":{"Bound":"them"}}}"#);
        let run = run_with(&game, None, &bindings, Vec::new(), &[], &exile).unwrap();
        assert_eq!(
            exiled(run).0,
            [(ogre.id, Zone::Battlefield, Zone::Exile)],
            "the Ogre once; the Bear and the Wolf left; the player is no object"
        );
        // What is exiled stays: naming the exiled cards by selector moves nothing.
        let (moves, _) = exiled(exile_each(&game, r#"[{"In":"Exile"}]"#));
        assert_eq!(moves, []);
    }

    #[rstest]
    #[case::a_legal_target(r#"[{"Type":"Creature"}]"#, true)]
    #[case::a_target_that_is_not_what_the_spec_asks_for(r#"[{"Type":"Artifact"}]"#, false)]
    fn a_target_is_exiled_only_while_it_is_legal(#[case] spec: &str, #[case] exiled_it: bool) {
        let game = game();
        let ogre = named(&game, "Ogre");
        let exile = effect(r#"{"Exile":{"what":{"Target":0}}}"#);
        let run = run_with(
            &game,
            None,
            &Bindings::new(),
            vec![vec![Target::Object(ogre)]],
            &[on(spec)],
            &exile,
        )
        .unwrap();
        assert_eq!(
            exiled(run).0,
            if exiled_it {
                vec![(ogre.id, Zone::Battlefield, Zone::Exile)]
            } else {
                Vec::new()
            }
        );
    }

    #[test]
    fn the_snapshot_is_the_object_as_it_was_with_its_controller() {
        let mut game = game();
        let bear = named(&game, "Bear");
        game.objects.get_mut(&bear.id).unwrap().controller = ME;
        let Run::Done { snapshots, .. } = exile_each(&game, r#"[{"Named":"Bear"}]"#) else {
            panic!("the effect is done");
        };
        let shot = &snapshots[0];
        assert_eq!((shot.reference(), shot.zone), (bear, Zone::Battlefield));
        assert_eq!((shot.controller, shot.owner), (ME, FOE));
        assert_eq!(shot.characteristics.power, Some(2));
    }

    #[rstest]
    #[case::the_source_itself(r#""This""#, &["Source"])]
    #[case::two_permanents(r#"{"Each":[{"Named":"Bear"}]}"#, &["Bear"])]
    #[case::nothing_named(r#"{"Each":[{"Named":"Nobody"}]}"#, &[])]
    fn the_objects_exiled_are_bound_as_the_objects_they_become_in_exile(
        #[case] what: &str,
        #[case] names: &[&str],
    ) {
        let game = game();
        let exile = effect(&format!(r#"{{"Exile":{{"what":{what},"as":"gone"}}}}"#));
        let Run::Done { bound, .. } =
            run_with(&game, None, &Bindings::new(), Vec::new(), &[], &exile).unwrap()
        else {
            panic!("the exile is done");
        };
        let expected: Vec<Target> = names
            .iter()
            .map(|name| {
                let now = named(&game, name);
                Target::Object(ObjectRef {
                    id: now.id,
                    counter: now.counter + 1,
                })
            })
            .collect();
        // The name is bound even when nothing was exiled, so a later step finds it, and the number exiled is kept with it.
        let kept = super::count_entry("gone", names.len());
        assert_eq!(bound, [("gone".to_owned(), expected), kept]);
    }

    #[test]
    fn an_exile_without_a_name_binds_nothing() {
        let game = game();
        let exile = effect(r#"{"Exile":{"what":"This"}}"#);
        let Run::Done { bound, .. } =
            run_with(&game, None, &Bindings::new(), Vec::new(), &[], &exile).unwrap()
        else {
            panic!("the exile is done");
        };
        assert_eq!(bound, []);
    }

    #[test]
    fn another_effect_is_a_bug_in_the_dispatch() {
        let game = game();
        let refused = run_with(
            &game,
            None,
            &Bindings::new(),
            Vec::new(),
            &[],
            &effect(r#"{"Draw":{}}"#),
        );
        assert!(matches!(refused, Err(ResolveError::Invalid(_))));
    }
}
