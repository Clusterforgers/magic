//! `ReplaceBy::AsEnters` (CR 614.1c, 614.12): effects that happen as a permanent enters, before it is on the
//! battlefield ("As ~ enters, discard your hand"). Their events come first in the batch and the permanent then
//! enters as it would have; other replacements still apply to both. Counters the effects put on the entering card are
//! the counters it enters with ("If you do, it enters with four +1/+1 counters on it", CR 122.6): they go on the
//! permanent it becomes, just after its entering, whatever zone it enters from.

use mtg_cards::effect::Effect;

use mtg_cards::value::{Amount, CounterKind};

use super::w5d_instead::Ran;
use super::{Applied, Candidate, Item, Origin, Pass, Slot, Unit, slots_of};
use crate::choose::Target;
use crate::counters::CountersChanged;
use crate::events::Event;
use crate::object::ObjectRef;
use crate::resolve::{Inline, r304_run_then_count};

impl Pass<'_> {
    /// Runs `effects` for the permanent entering at `at`, putting their events in front of its entering and the counters
    /// they put on it after.
    pub(super) fn r304_as_enters(
        &mut self,
        at: usize,
        candidate: &Candidate,
        effects: &[Effect],
        unit: &Unit,
        applied: Vec<Origin>,
    ) -> Applied {
        let entering = self.r614_entering(at, unit);
        let events = match self.r614_run(at, candidate, effects, unit, entering) {
            Ran::Events(events) => events,
            Ran::Ask(decision) => return Applied::Ask(decision),
            Ran::Kept => Vec::new(),
        };
        let events = self.w9c_fresh_tokens(events);
        let (mut with, events) = r614_enters_with(events, entering);
        with.extend(self.clread17_exiled_as_it_enters(&events, entering));
        self.r614_splice(at, events, with, applied);
        Applied::Done
    }

    /// Puts the effects' `events` in front of the entering at `at` and `with`, the counters the permanent enters with,
    /// after it; the entering and those counters carry the replacements `applied` so far.
    fn r614_splice(
        &mut self,
        at: usize,
        events: Vec<Event>,
        with: Vec<Event>,
        applied: Vec<Origin>,
    ) {
        // The effects' events are new events: no replacement has applied to them yet (CR 614.5 is about the entering).
        let mut slots = slots_of(events);
        let counters: Vec<Slot> = with
            .into_iter()
            .map(|event| Slot {
                item: Item::One(event),
                applied: applied.clone(),
                frozen: false,
            })
            .collect();
        let mut entering = self.slots[at].clone();
        entering.applied = applied;
        slots.push(entering);
        slots.extend(counters);
        self.slots.splice(at..=at, slots);
    }

    /// The permanent remembers the cards its own effects exiled as it entered as exiled with it.
    fn clread17_exiled_as_it_enters(
        &self,
        events: &[Event],
        entering: Option<(ObjectRef, ObjectRef)>,
    ) -> Option<Event> {
        crate::memory::clread17_exiled_with(entering?.1, events, self.state)
    }

    /// The card entering at `at` as it is and the permanent it becomes, for a replacement of its entering; none when the
    /// unit is no entering (a permanent that transforms stays the object it was).
    fn r614_entering(&self, at: usize, unit: &Unit) -> Option<(ObjectRef, ObjectRef)> {
        let Unit::Enter { object, .. } = unit else {
            return None;
        };
        let card = self.state.object(*object)?.reference();
        Some((card, self.r614_becomes(at, *object)?))
    }
}

/// What `events` do to the permanent the entering card becomes, apart from the other events: the counters they put on it,
/// the form they give it (`Effect::BecomeCopy` of itself) and what they have it remember, which belongs to the permanent and not to the card it was (CR 400.7, 607.2d).
fn r614_enters_with(
    events: Vec<Event>,
    entering: Option<(ObjectRef, ObjectRef)>,
) -> (Vec<Event>, Vec<Event>) {
    let Some((card, permanent)) = entering else {
        return (Vec::new(), events);
    };
    let mut events = events;
    for event in &mut events {
        if let Event::Remembered(remembered) = event
            && remembered.source == card
            && !crate::memory::cle_is_lasting(&remembered.slot)
        {
            remembered.source = permanent;
        }
    }
    events.into_iter().partition(|event| {
        matches!(event, Event::CountersChanged(changed) if changed.on == Target::Object(permanent))
            || matches!(event, Event::Remembered(remembered) if remembered.source == permanent)
            || matches!(event, Event::BecameCopy(copy) if copy.object == permanent.id)
    })
}

impl Pass<'_> {
    /// Runs `effects` for the permanent entering at `at`, in front of its entering, then has it enter with `count`
    /// counters of the kind, the count read after the effects; the counters go on the permanent it becomes (CR 400.7),
    /// after those the effects put on it.
    pub(super) fn r304_as_enters_with(
        &mut self,
        at: usize,
        candidate: &Candidate,
        (effects, counter, count): (&[Effect], &CounterKind, &Amount),
        unit: &Unit,
        applied: Vec<Origin>,
    ) -> Applied {
        let cause = self.w5d_cause(at, unit);
        let entering = self.r614_entering(at, unit);
        let state = self.state;
        let answers = &mut self.answers;
        let (events, number) = match r304_run_then_count(
            state,
            (candidate.controller, candidate.object),
            &cause,
            (effects, count),
            &mut || answers.next().cloned(),
            entering,
        ) {
            Ok((Inline::Events(events), number)) => (events, number),
            Ok((Inline::Ask(decision), _)) => return Applied::Ask(decision),
            Ok((Inline::Declined | Inline::R115Continue { .. }, _)) | Err(_) => (Vec::new(), 0),
        };
        let events = self.w9c_fresh_tokens(events);
        let (mut with, events) = r614_enters_with(events, entering);
        with.extend(self.clread17_exiled_as_it_enters(&events, entering));
        if let (Some((_, permanent)), Ok(delta)) = (entering, i32::try_from(number))
            && delta > 0
        {
            with.push(Event::CountersChanged(CountersChanged {
                on: Target::Object(permanent),
                counter: counter.clone(),
                delta,
            }));
        }
        self.r614_splice(at, events, with, applied);
        Applied::Done
    }
}

#[cfg(test)]
mod tests {
    //! Goal: effects as a permanent enters happen before it enters, in the same batch (the lands are sacrificed, the
    //! life is lost), and only for the permanent with the ability; a permanent without it enters unchanged; counters
    //! those effects put on the card (outright, paid for, chosen or under a condition) go on the permanent it becomes,
    //! from whatever zone it enters, none when declined or unpaid, and the steps after them read the game as before.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use mtg_cards::value::CounterKind;
    use mtg_core::card::CardType;
    use mtg_core::ids::{ObjectId, PlayerId};
    use rstest::rstest;

    use super::super::{Processed, process};
    use crate::events::{Event, ZoneCause};
    use crate::fixtures::{creature, state};
    use crate::state::GameState;
    use crate::zones::Zone;

    const SACRIFICE: &str = r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsEnters":[{"Sacrifice":{"filter":[{"Type":"Land"},{"ControlledBy":"You"}],"count":{"Count":[{"Type":"Land"},{"ControlledBy":"You"}]}}}]}}}"#;
    const LOSE: &str = r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsEnters":[{"LoseLife":{"amount":{"Life":"You"}}}]}}}"#;

    fn land() -> Arc<CardDefinition> {
        Arc::new(CardDefinition::new("Forest").with_type(CardType::Land))
    }

    /// Seat 0 holds the Source (with `rules`) and a Bear and controls `lands` Forests; seat 1 controls a Forest.
    fn game(rules: &str, lands: usize) -> GameState {
        let rule: Ability = serde_json::from_str(rules).unwrap();
        let source = CardDefinition::new("Source")
            .with_type(CardType::Enchantment)
            .with_rules(rule);
        state(
            vec![vec![Arc::new(source), creature("Bear", 2, 2)], vec![]],
            vec![(0..lands).map(|_| land()).collect(), vec![land()]],
        )
    }

    fn enters(game: &GameState, index: usize) -> (ObjectId, Event) {
        let card = game.zone(Zone::Hand(PlayerId(0)))[index];
        let event = Event::ZoneChanged {
            object: card,
            from: Zone::Hand(PlayerId(0)),
            to: Zone::Battlefield,
            cause: ZoneCause::Moved,
        };
        (card, event)
    }

    fn events(game: &GameState, batch: Vec<Event>) -> Vec<Event> {
        match process(game, batch, &[]).unwrap() {
            Processed::Events(events) => events,
            Processed::Ask { .. } => panic!("nothing is asked"),
        }
    }

    #[rstest]
    #[case::no_land(0)]
    #[case::one_land(1)]
    #[case::three_lands(3)]
    fn the_controllers_lands_are_sacrificed_before_it_enters(#[case] lands: usize) {
        let game = game(SACRIFICE, lands);
        let (source, entering) = enters(&game, 0);
        let out = events(&game, vec![entering.clone()]);
        assert_eq!(out.last(), Some(&entering), "{out:?}");
        let sacrificed: Vec<_> = out
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    Event::ZoneChanged {
                        from: Zone::Battlefield,
                        to: Zone::Graveyard(PlayerId(0)),
                        ..
                    }
                )
            })
            .collect();
        assert_eq!(sacrificed.len(), lands, "{out:?}");
        assert!(out.iter().all(|event| !matches!(
            event,
            Event::ZoneChanged {
                to: Zone::Graveyard(PlayerId(1)),
                ..
            }
        )));
        assert!(
            out.iter().any(
                |event| matches!(event, Event::ZoneChanged { object, .. } if *object == source)
            )
        );
    }

    #[rstest]
    #[case::as_enters(r#"{"AsEnters":[EFFECTS]}"#)]
    #[case::with_counters(r#"{"AsEntersWith":{"effects":[EFFECTS],"counter":"+1/+1","count":1}}"#)]
    fn clread17_what_is_exiled_as_it_enters_is_exiled_with_it(#[case] by: &str) {
        let effects = r#"{"Exile":{"what":{"Each":[{"In":"Hand"},{"OwnedBy":"You"},"Other"]}}}"#;
        let game = game(
            &format!(
                r#"{{"Replacement":{{"when":{{"Enters":{{"what":["This"]}}}},"by":{}}}}}"#,
                by.replace("EFFECTS", effects)
            ),
            0,
        );
        let (source, entering) = enters(&game, 0);
        let (other, _) = enters(&game, 1);
        let out = events(&game, vec![entering.clone()]);
        let at = |found: &dyn Fn(&Event) -> bool| out.iter().position(found);
        let remembered = at(&|event| {
            matches!(event, Event::Remembered(kept)
                if kept.source.id == source
                    && kept.source.counter == game.object(source).unwrap().counter() + 1
                    && kept.objects.iter().map(|kept| kept.id).eq([other]))
        });
        assert!(remembered.is_some(), "{out:?}");
        assert!(remembered > at(&|event| *event == entering), "{out:?}");
    }

    const PHYLACTERY: &str = r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsEnters":[{"Choose":{"from":{"Each":[{"Type":"Artifact"},{"ControlledBy":"You"}]},"as":"chosen"}},{"PutCounters":{"on":{"Bound":"chosen"},"counter":{"Other":"phylactery"}}}]}}}"#;

    #[rstest]
    #[case::the_first(0)]
    #[case::the_second(1)]
    fn the_chosen_artifact_gets_the_counter_before_it_enters(#[case] pick: usize) {
        let rule: Ability = serde_json::from_str(PHYLACTERY).unwrap();
        let lich = CardDefinition::new("Lich")
            .with_type(CardType::Creature)
            .with_rules(rule);
        let relic = || Arc::new(CardDefinition::new("Relic").with_type(CardType::Artifact));
        let game = state(
            vec![vec![Arc::new(lich)], vec![]],
            vec![vec![relic(), relic()], vec![relic()]],
        );
        let (_, entering) = enters(&game, 0);
        let mine: Vec<ObjectId> = game.zone(Zone::Battlefield)[..2].to_vec();
        let decision = match process(&game, vec![entering.clone()], &[]).unwrap() {
            Processed::Ask { decision, .. } => decision,
            Processed::Events(events) => panic!("the controller chooses: {events:?}"),
        };
        assert_eq!(decision.player, PlayerId(0));
        let journal = [(PlayerId(0), crate::choose::Choice::Cards(vec![mine[pick]]))];
        let out = match process(&game, vec![entering.clone()], &journal).unwrap() {
            Processed::Events(events) => events,
            Processed::Ask { decision, .. } => panic!("asked again: {decision:?}"),
        };
        assert_eq!(out.last(), Some(&entering), "{out:?}");
        let countered: Vec<_> = out
            .iter()
            .filter_map(|event| match event {
                Event::CountersChanged(changed) => Some(changed.on),
                _ => None,
            })
            .collect();
        assert_eq!(
            countered,
            vec![crate::choose::Target::Object(
                game.object(mine[pick]).unwrap().reference()
            )],
            "{out:?}"
        );
    }

    const THIEF: &str = r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsEntersWith":{"effects":[{"Let":{"as":"removed","amount":{"AnyCounters":{"Each":[]}}}},{"RemoveAllCounters":{"from":{"Each":[]}}}],"counter":"+1/+1","count":{"Bound":"removed"}}}}}"#;
    const THRESHER: &str = r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsEntersWith":{"effects":[{"Choose":{"from":{"Each":[{"Type":"Artifact"},"Other",{"In":"Hand"},{"OwnedBy":"You"}]},"count":{"min":0,"max":null},"as":"revealed"}},{"Reveal":{"what":{"Bound":"revealed"}}}],"counter":"+1/+1","count":{"CountOf":{"of":{"Bound":"revealed"},"filter":[]}}}}}}"#;

    /// The +1/+1 counters the entering card gets as the permanent it becomes, after it enters.
    fn counters_after(out: &[Event], entering: &Event, card: ObjectId, game: &GameState) -> i32 {
        let at = out
            .iter()
            .position(|event| event == entering)
            .expect("it enters");
        let becomes = crate::object::ObjectRef {
            id: card,
            counter: game.object(card).unwrap().counter() + 1,
        };
        out[at..]
            .iter()
            .filter_map(|event| match event {
                Event::CountersChanged(changed)
                    if changed.on == crate::choose::Target::Object(becomes) =>
                {
                    Some(changed.delta)
                }
                _ => None,
            })
            .sum()
    }

    #[rstest]
    #[case::none(&[], 0)]
    #[case::one_permanent(&[3], 3)]
    #[case::three_permanents(&[1, 2, 4], 7)]
    fn the_counters_removed_from_every_permanent_go_on_it(
        #[case] each: &[i32],
        #[case] total: i32,
    ) {
        let rule: Ability = serde_json::from_str(THIEF).unwrap();
        let thief = CardDefinition::new("Thief")
            .with_type(CardType::Creature)
            .with_rules(rule);
        let mut game = state(
            vec![vec![Arc::new(thief)], vec![]],
            vec![
                each.iter().map(|_| creature("Bear", 2, 2)).collect(),
                vec![creature("Bear", 2, 2)],
            ],
        );
        for (at, delta) in each.iter().enumerate() {
            let id = game.zone(Zone::Battlefield)[at];
            let on = crate::choose::Target::Object(game.object(id).unwrap().reference());
            let put = Event::CountersChanged(crate::counters::CountersChanged {
                on,
                counter: mtg_cards::value::CounterKind::Other("charge".into()),
                delta: *delta,
            });
            crate::fold::apply_event(&mut game, &put).unwrap();
        }
        let (card, entering) = enters(&game, 0);
        let out = events(&game, vec![entering.clone()]);
        let removed: i32 = out
            .iter()
            .filter_map(|event| match event {
                Event::CountersChanged(changed) if changed.delta < 0 => Some(-changed.delta),
                _ => None,
            })
            .sum();
        assert_eq!(removed, total, "{out:?}");
        assert_eq!(
            counters_after(&out, &entering, card, &game),
            total,
            "{out:?}"
        );
    }

    #[rstest]
    #[case::none(0)]
    #[case::one(1)]
    #[case::both(2)]
    fn each_artifact_card_revealed_is_a_counter(#[case] shown: usize) {
        let rule: Ability = serde_json::from_str(THRESHER).unwrap();
        let thresher = CardDefinition::new("Thresher")
            .with_type(CardType::Artifact)
            .with_rules(rule);
        let relic = || Arc::new(CardDefinition::new("Relic").with_type(CardType::Artifact));
        let game = state(
            vec![
                vec![Arc::new(thresher), relic(), relic(), creature("Bear", 2, 2)],
                vec![],
            ],
            vec![vec![], vec![]],
        );
        let (card, entering) = enters(&game, 0);
        let relics: Vec<ObjectId> = game.zone(Zone::Hand(PlayerId(0)))[1..3].to_vec();
        let decision = match process(&game, vec![entering.clone()], &[]).unwrap() {
            Processed::Ask { decision, .. } => decision,
            Processed::Events(events) => panic!("the controller chooses: {events:?}"),
        };
        assert_eq!(decision.player, PlayerId(0));
        let journal = [(
            PlayerId(0),
            crate::choose::Choice::Cards(relics[..shown].to_vec()),
        )];
        let out = match process(&game, vec![entering.clone()], &journal).unwrap() {
            Processed::Events(events) => events,
            Processed::Ask { decision, .. } => panic!("asked again: {decision:?}"),
        };
        let expected = i32::try_from(shown).unwrap();
        assert_eq!(
            counters_after(&out, &entering, card, &game),
            expected,
            "{out:?}"
        );
    }

    const SPHINX: &str = r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsEntersWith":{"effects":[{"May":{"effects":[{"Choose":{"from":{"Each":[{"Not":{"Type":"Land"}},{"ControlledBy":"You"}]},"as":"returned"}},{"Move":{"what":{"Bound":"returned"},"to":"Hand"}}]}}],"counter":"+1/+1","count":{"CountOf":{"of":{"Bound":"returned"},"filter":[]}}}}}}"#;

    #[rstest]
    #[case::returned(true, 1)]
    #[case::declined(false, 0)]
    fn a_permanent_returned_is_a_counter(#[case] yes: bool, #[case] counters: i32) {
        let rule: Ability = serde_json::from_str(SPHINX).unwrap();
        let sphinx = CardDefinition::new("Sphinx")
            .with_type(CardType::Creature)
            .with_rules(rule);
        let game = state(
            vec![vec![Arc::new(sphinx)], vec![]],
            vec![vec![creature("Bear", 2, 2)], vec![]],
        );
        let bear = game.zone(Zone::Battlefield)[0];
        let (card, entering) = enters(&game, 0);
        let mut journal = vec![(PlayerId(0), crate::choose::Choice::YesNo(yes))];
        let out = loop {
            match process(&game, vec![entering.clone()], &journal).unwrap() {
                Processed::Events(events) => break events,
                Processed::Ask { .. } if journal.len() < 3 => {
                    journal.push((PlayerId(0), crate::choose::Choice::Cards(vec![bear])));
                }
                Processed::Ask { decision, .. } => panic!("asked again: {decision:?}"),
            }
        };
        let back = out.iter().any(|event| {
            matches!(event, Event::ZoneChanged { object, to: Zone::Hand(_), .. } if *object == bear)
        });
        assert_eq!(back, yes, "{out:?}");
        assert_eq!(
            counters_after(&out, &entering, card, &game),
            counters,
            "{out:?}"
        );
    }

    #[rstest]
    #[case::source(0, true)]
    #[case::another_card(1, false)]
    fn only_the_permanent_with_the_ability_loses_the_life(
        #[case] index: usize,
        #[case] loses: bool,
    ) {
        let game = game(LOSE, 1);
        let life = game.player(PlayerId(0)).unwrap().life;
        let (_, entering) = enters(&game, index);
        let out = events(&game, vec![entering.clone()]);
        let expected = if loses {
            vec![
                Event::LifeLost {
                    player: PlayerId(0),
                    amount: u32::try_from(life).unwrap(),
                },
                entering,
            ]
        } else {
            vec![entering]
        };
        assert_eq!(out, expected);
    }

    const FOUR: &str = r#"{"PutCounters":{"on":"This","counter":"+1/+1","count":4}}"#;

    /// "As ~ enters, `steps`".
    fn as_enters(steps: &str) -> String {
        format!(
            r#"{{"Replacement":{{"when":{{"Enters":{{"what":["This"]}}}},"by":{{"AsEnters":[{steps}]}}}}}}"#
        )
    }

    /// "As ~ enters, `effects`. ~ enters with a +1/+1 counter on it."
    fn as_enters_with(effects: &str) -> String {
        format!(
            r#"{{"Replacement":{{"when":{{"Enters":{{"what":["This"]}}}},"by":{{"AsEntersWith":{{"effects":[{effects}],"counter":"+1/+1","count":1}}}}}}}}"#
        )
    }

    /// A 2/2 Despoiler with `rules`, seat 0's, moved from the hand to `zone` first, beside two Forests; seat 1 controls a Bear.
    fn despoiler_in(rules: &str, zone: Zone) -> (GameState, ObjectId) {
        let rule: Ability = serde_json::from_str(rules).unwrap();
        let card = CardDefinition::new("Despoiler")
            .with_type(CardType::Creature)
            .with_power_toughness(2, 2)
            .with_rules(rule);
        let mut game = state(
            vec![vec![Arc::new(card)], vec![]],
            vec![vec![land(), land()], vec![creature("Bear", 2, 2)]],
        );
        let id = game.zone(Zone::Hand(PlayerId(0)))[0];
        if zone != Zone::Hand(PlayerId(0)) {
            let moved = Event::ZoneChanged {
                object: id,
                from: Zone::Hand(PlayerId(0)),
                to: zone,
                cause: ZoneCause::Moved,
            };
            crate::fold::apply_event(&mut game, &moved).unwrap();
        }
        (game, id)
    }

    /// The events of the card entering from where it is, the answers `yes` given in turn to the questions asked.
    fn entering_from(game: &GameState, card: ObjectId, yes: &[bool]) -> (Event, Vec<Event>) {
        let entering = Event::ZoneChanged {
            object: card,
            from: game.object(card).unwrap().zone(),
            to: Zone::Battlefield,
            cause: ZoneCause::Moved,
        };
        let journal: Vec<_> = yes
            .iter()
            .map(|yes| (PlayerId(0), crate::choose::Choice::YesNo(*yes)))
            .collect();
        match process(game, vec![entering.clone()], &journal).unwrap() {
            Processed::Events(events) => (entering, events),
            Processed::Ask { decision, .. } => panic!("asked more: {decision:?}"),
        }
    }

    /// The +1/+1 counters the permanent holds once `out` has folded onto `game`, and whether no card holds counters outside
    /// the battlefield (a spell, a card in exile).
    fn folded_counters(game: &GameState, card: ObjectId, out: &[Event]) -> (u32, bool) {
        let mut after = game.clone();
        for event in out {
            crate::fold::apply_event(&mut after, event).unwrap();
        }
        let permanent = after.object(card).unwrap();
        assert_eq!(permanent.zone(), Zone::Battlefield);
        let held = permanent
            .permanent()
            .map_or(0, |p| p.counters_of(&CounterKind::PlusOnePlusOne));
        let stray = after
            .objects()
            .any(|object| !object.card_counters.is_empty());
        (held, !stray)
    }

    #[rstest]
    #[case::put(FOUR.to_owned(), &[], 4)]
    #[case::paid(format!(r#"{{"Pay":{{"cost":[{{"PayLife":2}}],"paid":[{FOUR}]}}}}"#), &[true], 4)]
    #[case::not_paid(format!(r#"{{"Pay":{{"cost":[{{"PayLife":2}}],"paid":[{FOUR}]}}}}"#), &[false], 0)]
    #[case::may(format!(r#"{{"May":{{"effects":[{FOUR}]}}}}"#), &[true], 4)]
    #[case::declined(format!(r#"{{"May":{{"effects":[{FOUR}]}}}}"#), &[false], 0)]
    #[case::condition_holds(format!(r#"{{"If":{{"condition":{{"Compare":{{"left":{{"Life":"You"}},"op":"Ge","right":1}}}},"then":[{FOUR}]}}}}"#), &[], 4)]
    #[case::condition_fails(format!(r#"{{"If":{{"condition":{{"Compare":{{"left":{{"Life":"You"}},"op":"Ge","right":100}}}},"then":[{FOUR}]}}}}"#), &[], 0)]
    #[case::then_another_permanent(format!(r#"{FOUR},{{"PutCounters":{{"on":{{"Each":[{{"Type":"Land"}}]}},"counter":"+1/+1"}}}}"#), &[], 4)]
    fn counters_put_on_the_card_as_it_enters_are_on_the_permanent(
        #[case] steps: String,
        #[case] yes: &[bool],
        #[case] expected: u32,
        #[values(
            Zone::Hand(PlayerId(0)),
            Zone::Stack,
            Zone::Graveyard(PlayerId(0)),
            Zone::Exile,
            Zone::Library(PlayerId(0))
        )]
        from: Zone,
    ) {
        let (game, card) = despoiler_in(&as_enters(&steps), from);
        let (entering, out) = entering_from(&game, card, yes);
        let at = out.iter().position(|event| *event == entering).unwrap();
        // Nothing goes on the card before it enters: the counters wait for the permanent, just after it.
        let early = out[..at]
            .iter()
            .any(|event| matches!(event, Event::CountersChanged(changed) if changed.on.object().is_some_and(|on| on.id == card)));
        assert!(!early, "{out:?}");
        assert_eq!(
            counters_after(&out, &entering, card, &game),
            i32::try_from(expected).unwrap(),
            "{out:?}"
        );
        assert_eq!(
            folded_counters(&game, card, &out),
            (expected, true),
            "{out:?}"
        );
    }

    #[rstest]
    #[case::put(FOUR, 5)]
    #[case::none(r#"{"GainLife":{"amount":1}}"#, 1)]
    fn counters_put_before_the_count_add_to_it(#[case] effect: &str, #[case] expected: u32) {
        let (game, card) = despoiler_in(&as_enters_with(effect), Zone::Stack);
        let (entering, out) = entering_from(&game, card, &[]);
        assert_eq!(
            counters_after(&out, &entering, card, &game),
            i32::try_from(expected).unwrap(),
            "{out:?}"
        );
        assert_eq!(
            folded_counters(&game, card, &out),
            (expected, true),
            "{out:?}"
        );
    }

    #[rstest]
    #[case::no_land(0)]
    #[case::two_lands(2)]
    fn a_step_after_the_counters_reads_what_the_steps_before_did(#[case] lands: usize) {
        let steps = format!(
            r#"{{"Sacrifice":{{"filter":[{{"Type":"Land"}},{{"ControlledBy":"You"}}],"count":{lands}}}}},{FOUR},{{"GainLife":{{"amount":{{"Count":[{{"Type":"Land"}},{{"ControlledBy":"You"}}]}}}}}}"#
        );
        let (game, card) = despoiler_in(&as_enters(&steps), Zone::Stack);
        let (entering, out) = entering_from(&game, card, &[]);
        // The two Forests less those sacrificed: the life step reads the game the sacrifice left.
        let gained: u32 = out
            .iter()
            .filter_map(|event| match event {
                Event::LifeGained { amount, .. } => Some(*amount),
                _ => None,
            })
            .sum();
        assert_eq!(gained, u32::try_from(2 - lands).unwrap(), "{out:?}");
        assert_eq!(counters_after(&out, &entering, card, &game), 4, "{out:?}");
    }
}
