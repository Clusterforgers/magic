//! `ReplaceBy::Instead` (CR 614.1a): effects that happen in place of the event. They read the event as a trigger reads
//! its cause: the player or object it is about (`Triggering`), its amount and the source of its damage (`Dealer`). A
//! question of the effects ("you may ... instead", a choice of one way) is asked of the player the effect names as
//! the step's own decision (CR 614.1, 616); a single "may" declined leaves the event as it is.

use mtg_cards::effect::Effect;
use mtg_cards::trigger::ReplaceBy;

use super::{Candidate, Item, Origin, Pass, Slot, Unit, slots_of};
use crate::abilities::Cause;
use crate::choose::Target;
use crate::combat::DamageTarget;
use crate::counters::CountersChanged;
use crate::decision::Decision;
use crate::events::{Event, ZoneCause};
use crate::object::ObjectRef;
use crate::resolve::{Inline, w5d_run_instead};
use crate::snapshot::Snapshot;
use crate::state::GameState;
use crate::zones::Zone;
use mtg_core::ids::PlayerId;

/// What running the effects of a replacement came to for the pass.
pub(super) enum Ran {
    /// The events of the effects.
    Events(Vec<Event>),
    /// The event stays as it is: the effects were declined or cannot run.
    Kept,
    /// A player has to answer first.
    Ask(Decision),
}

impl Pass<'_> {
    /// What the effects of a replacement read of the event at `at`: who or what it is about, how much and its source.
    pub(super) fn w5d_cause(&self, at: usize, unit: &Unit) -> Cause {
        let object = |id| self.reference(id).map(Target::Object);
        let drawn_by = matches!(unit, Unit::Draw { .. })
            .then(|| super::r111_draw_cause::r111_draw_cause(self.state))
            .flatten()
            .map(|(_, shot)| shot);
        let (subject, source) = match unit {
            Unit::Tokens { controller } => (Some(Target::Player(*controller)), None),
            Unit::Damage { source, target, .. } => (
                match target {
                    DamageTarget::Player(player) => Some(Target::Player(*player)),
                    DamageTarget::Object(id) => object(*id),
                },
                self.reference(*source),
            ),
            Unit::Counters { on, .. } => (Some(*on), None),
            // A draw's source is the spell or ability that causes it (CR 614.11).
            Unit::Draw { player } => (
                Some(Target::Player(*player)),
                drawn_by.as_ref().map(Snapshot::reference),
            ),
            Unit::Life { player }
            | Unit::Loss { player }
            | Unit::LifeLoss { player }
            | Unit::R115LifePay { player, .. } => (Some(Target::Player(*player)), None),
            Unit::Move { object: id, .. }
            | Unit::Enter { object: id, .. }
            | Unit::Attach { object: id }
            | Unit::R115Untap { object: id }
            | Unit::Transform { object: id, .. } => (object(*id), None),
            Unit::R115StepBegins { .. } => {
                (Some(Target::Player(self.state.active_or_next())), None)
            }
            Unit::Other => (None, None),
        };
        let amount = match &self.slots[at].item {
            Item::Tokens(run) => u32::try_from(run.len()).unwrap_or(u32::MAX),
            Item::One(Event::DamageDealt { amount, .. } | Event::LifeGained { amount, .. }) => {
                *amount
            }
            Item::One(Event::CountersChanged(CountersChanged { delta, .. })) => {
                delta.unsigned_abs()
            }
            Item::One(Event::CardDrawn { .. } | Event::DrewFromEmptyLibrary { .. }) => 1,
            Item::One(Event::LifePaid { amount, .. }) => *amount,
            Item::One(_) => 0,
        };
        Cause {
            r115_causer: None,
            r121_made: Vec::new(),
            dealers: Vec::new(),
            subjects: subject.into_iter().collect(),
            snapshots: drawn_by.into_iter().collect(),
            amount,
            source,
            against: None,
            counters: match &self.slots[at].item {
                Item::One(Event::CountersChanged(CountersChanged { counter, delta, .. }))
                    if *delta > 0 =>
                {
                    vec![(counter.clone(), delta.unsigned_abs())]
                }
                _ => Vec::new(),
            },
            r111_paid: Vec::new(),
            bound: Vec::new(),
            r113_spent_from: Vec::new(),
            event: None,
            ability: None,
        }
    }

    /// Runs the effects of `candidate` in place of the event at `at`, taking the answers of the batch's journal in
    /// order for the questions they ask.
    pub(super) fn w5d_run(
        &mut self,
        at: usize,
        candidate: &Candidate,
        effects: &[Effect],
        unit: &Unit,
    ) -> Ran {
        self.r614_run(at, candidate, effects, unit, None)
    }

    /// [`Pass::w5d_run`] for the card `entering` names as it is and as the permanent it becomes, when the effects are an
    /// "as enters" replacement's: the counters they put on that card are put on that permanent (`Scope::r614_enters`).
    pub(super) fn r614_run(
        &mut self,
        at: usize,
        candidate: &Candidate,
        effects: &[Effect],
        unit: &Unit,
        entering: Option<(ObjectRef, ObjectRef)>,
    ) -> Ran {
        let cause = self.w5d_cause(at, unit);
        // A draw sees the draws and replacements before it (CR 121.6); simultaneous events take apart.
        let taken = if matches!(unit, Unit::Draw { .. }) {
            self.lg1_before_draw(at)
        } else {
            self.taken_by_the_batch(at)
        };
        let state = taken.as_ref().unwrap_or(self.state);
        let mut applied = self.slots[at].applied.clone();
        if !applied.contains(&candidate.origin) {
            applied.push(candidate.origin);
        }
        let answers = std::cell::RefCell::new(self.answers.clone());
        let settled = std::cell::RefCell::new(Vec::new());
        let replaced = std::cell::RefCell::new(Vec::new());
        let inner = super::r114_inner_draws::Inner {
            answers: &answers,
            applied,
            settled: &settled,
            replaced: &replaced,
        };
        let bound = self.r370_shield_bound(candidate);
        let ran = w5d_run_instead(
            state,
            (candidate.controller, candidate.object),
            &cause,
            effects,
            &mut || answers.borrow_mut().next().cloned(),
            Some(&mut |now: &GameState, events: Vec<Event>| self.r114_inner(now, events, &inner)),
            (entering, &bound),
        );
        self.answers = answers.into_inner();
        self.r114_settled = settled.into_inner();
        self.r109_replaced.extend(replaced.into_inner());
        match ran {
            Ok(Inline::Events(mut events)) => {
                // A permanent remembers what its replacement exiled, as any effect of it (CR 607.2a: Uba Mask).
                if let Some(remembered) = crate::memory::exiled_by(candidate.object, &events, state)
                {
                    let origin = super::ce7_linked::origin(self.state, candidate);
                    events.extend(crate::ce6_linked::apart(origin, &remembered));
                    events.push(remembered);
                }
                // A shuffle is drawn once the batch is known (`g12a_order_shuffles`): two effects of one batch that
                // each shuffle a card into the same library shuffle both cards.
                for event in &mut events {
                    if let Event::LibraryShuffled { order, .. } = event {
                        order.clear();
                    }
                }
                if entering.is_none() {
                    events = self.clp_put_by(candidate.controller, events);
                }
                Ran::Events(events)
            }
            // The cast and the steps after it go on as part of the resolution the event is in (CR 608.2g); with nothing
            // resolving, nothing can hold them.
            Ok(Inline::R115Continue {
                mut events,
                position,
                bound,
                snapshots,
            }) if self.state.resolving().is_some() => {
                events.push(Event::R115Continued {
                    source: candidate.object,
                    controller: candidate.controller,
                    effects: effects.to_vec(),
                    position,
                    bound,
                    snapshots,
                });
                Ran::Events(events)
            }
            Ok(Inline::Ask(decision)) => Ran::Ask(decision),
            Ok(Inline::Declined | Inline::R115Continue { .. }) | Err(_) => Ran::Kept,
        }
    }

    /// The events with the counters they put said to be put by `controller`, who controls the effect that puts them in
    /// place of another event, where someone else caused the batch (CR 122.6).
    fn clp_put_by(&self, controller: PlayerId, events: Vec<Event>) -> Vec<Event> {
        if self.putter.is_some_and(|(player, _)| player == controller)
            || events
                .iter()
                .any(|event| matches!(event, Event::R115CountersPutBy { .. }))
        {
            return events;
        }
        let mut out = Vec::with_capacity(events.len());
        for event in events {
            if matches!(&event, Event::CountersChanged(changed) if changed.delta > 0) {
                out.push(Event::R115CountersPutBy { player: controller });
            }
            out.push(event);
        }
        out
    }

    /// The state with the cards the batch's other events take from a library or a graveyard and the permanents another
    /// replacement of the batch sacrifices already gone, and the counters
    /// they remove already off, when there are such: effects run in place of two events of one batch (two combat damage
    /// events that each become "exile that many cards from the top of their library" or "remove that many +1/+1 counters
    /// from it") take different cards and remove no more counters than there are (CR 122.8, 609.3).
    fn taken_by_the_batch(&self, at: usize) -> Option<GameState> {
        let taken: Vec<&Event> = self
            .slots
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != at)
            .filter_map(|(_, slot)| match &slot.item {
                Item::One(
                    event @ Event::ZoneChanged {
                        from: Zone::Library(_) | Zone::Graveyard(_),
                        ..
                    },
                ) => Some(event),
                // A land played from a library is no card on top of it while it enters (CR 614.13b).
                Item::One(event @ Event::LandPlayed { object, .. }) => self
                    .state
                    .object(*object)
                    .is_some_and(|land| {
                        matches!(land.zone(), Zone::Library(_) | Zone::Graveyard(_))
                    })
                    .then_some(event),
                // Nor are the cards another one draws drawn twice (two gains under Nefarious Lich).
                Item::One(event @ Event::CardDrawn { .. }) if !slot.applied.is_empty() => {
                    Some(event)
                }
                // What another replacement of the batch sacrifices is not sacrificed twice (Dralnu, Lich Lord).
                Item::One(
                    event @ Event::ZoneChanged {
                        from: Zone::Battlefield,
                        cause: ZoneCause::Sacrificed,
                        ..
                    },
                ) if !slot.applied.is_empty() => Some(event),
                Item::One(event @ Event::CountersChanged(CountersChanged { delta: ..0, .. })) => {
                    Some(event)
                }
                _ => None,
            })
            .collect();
        if taken.is_empty() {
            return None;
        }
        let mut state = self.state.clone();
        for event in taken {
            crate::fold::apply_event(&mut state, event).ok()?;
        }
        Some(state)
    }

    /// The effects run in place of the event at `at`: their events take its place and carry the effects already applied
    /// to it, this one included, so it does not apply to them again (CR 614.5). Effects that are declined or cannot run
    /// leave the event as it is. `Plus` keeps the event and adds the tokens (`ep21_plus`); `PreventAnd` prevents the
    /// damage and adds the events (`w9c_prevent_and`).
    pub(super) fn w5d_instead(
        &mut self,
        at: usize,
        candidate: &Candidate,
        by: &ReplaceBy,
        effects: &[Effect],
        unit: &Unit,
        applied: Vec<Origin>,
    ) -> Option<Decision> {
        if matches!(by, ReplaceBy::Plus(_)) {
            return self.ep21_plus(at, candidate, effects, unit, applied);
        }
        if matches!(by, ReplaceBy::PreventAnd(_) | ReplaceBy::PreventedAnd(_)) {
            self.w9c_prevent_and(at, candidate, effects, applied);
            return None;
        }
        if let ReplaceBy::PreventCountedAnd { most, .. } = by {
            let most = match most {
                mtg_cards::value::Amount::Fixed(most) => u32::try_from(*most).unwrap_or(0),
                _ => 0,
            };
            self.r283_prevent_counted_and(at, candidate, most, effects, applied);
            return None;
        }
        let events = match self.w5d_run(at, candidate, effects, unit) {
            Ran::Events(events) => events,
            Ran::Ask(decision) => return Some(decision),
            Ran::Kept => {
                self.slots[at].applied = applied;
                return None;
            }
        };
        // Damage redirected to a recipient that is gone is dealt as it was.
        if events.is_empty()
            && matches!(unit, Unit::Damage { .. })
            && effects
                .iter()
                .any(|effect| matches!(effect, Effect::DealDamage { .. }))
        {
            self.slots[at].applied = applied;
            return None;
        }
        self.end_once_shield(candidate);
        if matches!(unit, Unit::Draw { .. }) {
            self.draws_changed = true;
        }
        // What happens instead of damage is not that damage: its source gains life only for damage it deals now.
        if let Item::One(Event::DamageDealt { source, amount, .. }) = self.slots[at].item {
            self.follow_lifelink(at, source, amount, 0);
        }
        let mut events = self.w9c_fresh_tokens(events);
        self.r7018_same_deed(at, unit, &mut events);
        if let Item::Tokens(run) = &self.slots[at].item {
            for event in &mut events {
                if let Event::TokenCreated(token) = event {
                    *token = entering_like(token.clone(), &run[0]);
                }
            }
        }
        let slots: Vec<_> = slots_of(events)
            .into_iter()
            .map(|mut slot| {
                slot.applied.clone_from(&applied);
                slot
            })
            .collect();
        let count = slots.len();
        self.slots.splice(at..=at, slots);
        self.r114_freeze_settled(at, count);
        if let Unit::Enter { object, .. } = unit {
            self.drop_stray_entered(*object);
        }
        None
    }

    /// The card a player discards or the permanent they sacrifice is discarded or sacrificed though an effect sends it
    /// elsewhere instead (CR 701.8c, 701.21a): the move of that object among `events` keeps the cause it had.
    fn r7018_same_deed(&self, at: usize, unit: &Unit, events: &mut [Event]) {
        let Unit::Move { object: moved, .. } = unit else {
            return;
        };
        let deed = match &self.slots[at].item {
            Item::One(Event::CardDiscarded { .. }) => ZoneCause::Discarded,
            Item::One(Event::ZoneChanged {
                cause: cause @ (ZoneCause::Discarded | ZoneCause::Sacrificed),
                ..
            }) => *cause,
            _ => return,
        };
        for event in events {
            if let Event::ZoneChanged { object, cause, .. } = event
                && object == moved
            {
                *cause = deed;
            }
        }
    }

    /// The permanent of the event at `at` goes where it goes, and what the effects do follows it, without the stack.
    fn clw_and(
        &mut self,
        at: usize,
        candidate: &Candidate,
        effects: &[Effect],
        unit: &Unit,
        applied: Vec<Origin>,
    ) -> Option<Decision> {
        let events = match self.w5d_run(at, candidate, effects, unit) {
            Ran::Events(events) => events,
            Ran::Ask(decision) => return Some(decision),
            Ran::Kept => Vec::new(),
        };
        let more: Vec<Slot> = (slots_of(events).into_iter())
            .map(|mut slot| {
                slot.applied.clone_from(&applied);
                slot
            })
            .collect();
        self.slots[at].applied = applied;
        let rest = self.slots.split_off(at + 1);
        self.slots.extend(more.into_iter().chain(rest));
        None
    }

    /// The tokens of the event at `at` are created and the tokens the effects make join them: one event, so the
    /// replacements still to apply see them all (CR 614.5: this one does not apply again). Effects that cannot run
    /// leave the event as it is.
    pub(super) fn ep21_plus(
        &mut self,
        at: usize,
        candidate: &Candidate,
        effects: &[Effect],
        unit: &Unit,
        applied: Vec<Origin>,
    ) -> Option<Decision> {
        let Item::Tokens(run) = self.slots[at].item.clone() else {
            return self.clw_and(at, candidate, effects, unit, applied);
        };
        let events = match self.w5d_run(at, candidate, effects, unit) {
            Ran::Events(events) => events,
            Ran::Ask(decision) => return Some(decision),
            Ran::Kept => {
                self.slots[at].applied = applied;
                return None;
            }
        };
        let first = run[0].clone();
        let controller = first.controller;
        let mut made = run;
        let mut rest = Vec::new();
        for event in self.w9c_fresh_tokens(events) {
            match event {
                Event::TokenCreated(token) if token.controller == controller => {
                    made.push(entering_like(token, &first));
                }
                other => rest.push(other),
            }
        }
        let mut slots = vec![Slot {
            item: Item::Tokens(made),
            applied: applied.clone(),
            frozen: false,
        }];
        slots.extend(slots_of(rest).into_iter().map(|mut slot| {
            slot.applied.clone_from(&applied);
            slot
        }));
        self.slots.splice(at..=at, slots);
        None
    }
}

/// `token`, made beside or in place of `first`, entering as the effect that makes `first` says: tapped, and a creature
/// attacking what `first` attacks (CR 614.5).
fn entering_like(
    mut token: crate::tokens::TokenCreated,
    first: &crate::tokens::TokenCreated,
) -> crate::tokens::TokenCreated {
    token.tapped |= first.tapped;
    if token
        .definition
        .types
        .contains(&mtg_core::card::CardType::Creature)
    {
        token.attacking = token.attacking.or(first.attacking);
    }
    token
}

#[cfg(test)]
mod tests {
    //! Goal: an effect that happens instead takes the place of the event and reads its player, its amount and the
    //! source of its damage (life gained becomes life lost, damage to a player is dealt to a creature by the same source,
    //! tokens become as many other tokens, a death becomes an exile), applies once to what replaces it, and asks its
    //! controller when its steps ask a question, a no leaving the event as it is.
    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use mtg_core::card::CardType;
    use mtg_core::ids::ObjectId;
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::super::{Processed, process};
    use crate::choose::Choice;
    use crate::combat::DamageTarget;
    use crate::decision::DecisionKind;
    use crate::events::{Event, ZoneCause};
    use crate::fixtures::{creature, state};
    use crate::state::GameState;
    use crate::zones::Zone;

    const DRONE: &str = r#"{"Replacement":{"when":{"LifeGain":{"who":"Opponents"}},"by":{"Instead":[{"LoseLife":{"who":"Triggering","amount":"Triggering"}}]}}}"#;
    const REDIRECT: &str = r#"{"Replacement":{"when":{"Damage":{"to":"You"}},"by":{"Instead":[{"DealDamage":{"source":"Dealer","to":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},"Other"]},"amount":"Triggering"}}]}}}"#;
    const NO_DAMAGE: &str = r#"{"Replacement":{"when":{"Damage":{"to":"You"}},"by":{"Instead":[{"Mill":{"who":"Triggering","count":"Triggering"}}]}}}"#;
    const EXILE: &str = r#"{"Replacement":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},{"ControlledBy":"Opponents"}],"from":"Battlefield","to":"Graveyard"}},"by":{"Instead":[{"Exile":{"what":"Triggering"}}]}}}"#;
    const ASKS: &str = r#"{"Replacement":{"when":{"LifeGain":{"who":"Opponents"}},"by":{"Instead":[{"May":{"effects":[{"Draw":{}}]}}]}}}"#;
    const ENTERS_EXILED: &str = r#"{"Replacement":{"when":{"Enters":{"what":[{"Type":"Creature"}]}},"by":{"Instead":[{"Exile":{"what":"Triggering"}}]}}}"#;

    /// Seat 0 controls a Source with `rules` and a Wall; seat 1 controls a Bear.
    fn game(rules: &str) -> GameState {
        let rule: Ability = serde_json::from_str(rules).unwrap();
        let source = CardDefinition::new("Source")
            .with_type(CardType::Enchantment)
            .with_rules(rule);
        state(
            vec![vec![], vec![]],
            vec![
                vec![std::sync::Arc::new(source), creature("Wall", 0, 4)],
                vec![creature("Bear", 2, 2)],
            ],
        )
    }

    /// The permanent at this place on the battlefield: the Source, the Wall, the Bear.
    fn at(game: &GameState, index: usize) -> ObjectId {
        game.zone(Zone::Battlefield)[index]
    }

    fn events(game: &GameState, batch: Vec<Event>) -> Vec<Event> {
        match process(game, batch, &[]).unwrap() {
            Processed::Events(events) => events,
            Processed::Ask { .. } => panic!("nothing is asked"),
        }
    }

    #[rstest]
    #[case::one(1)]
    #[case::five(5)]
    fn life_an_opponent_would_gain_is_lost(#[case] amount: u32) {
        let game = game(DRONE);
        let gained = Event::LifeGained {
            player: PlayerId(1),
            amount,
        };
        assert_eq!(
            events(&game, vec![gained]),
            [Event::LifeLost {
                player: PlayerId(1),
                amount
            }]
        );
        let mine = Event::LifeGained {
            player: PlayerId(0),
            amount,
        };
        assert_eq!(events(&game, vec![mine.clone()]), [mine]);
    }

    #[rstest]
    #[case::two(2)]
    #[case::three(3)]
    fn damage_to_the_controller_is_dealt_to_the_creature_by_the_same_source(#[case] amount: u32) {
        let game = game(REDIRECT);
        let bear = at(&game, 2);
        let wall = at(&game, 1);
        let dealt = events(
            &game,
            vec![Event::DamageDealt {
                source: bear,
                target: DamageTarget::Player(PlayerId(0)),
                amount,
                deathtouch: false,
                form: crate::combat::DamageForm::default(),
                toxic: 0,
                unpreventable: false,
            }],
        );
        assert!(
            matches!(&dealt[..], [Event::DamageDealt { source, target: DamageTarget::Object(to), amount: a, .. }]
                if *source == bear && *to == wall && *a == amount),
            "{dealt:?}"
        );
    }

    #[rstest]
    #[case::dealt_to_a_creature_instead(REDIRECT, 1)]
    #[case::exiled_from_the_library_instead(NO_DAMAGE, 0)]
    fn lifelink_gains_only_for_the_damage_dealt_now(#[case] rules: &str, #[case] gains: usize) {
        let linked = CardDefinition::new("Bear")
            .with_type(CardType::Creature)
            .with_power_toughness(2, 2)
            .with_rules(serde_json::from_str(r#"{"Keyword":"Lifelink"}"#).unwrap());
        let source = CardDefinition::new("Source")
            .with_type(CardType::Enchantment)
            .with_rules(serde_json::from_str(rules).unwrap());
        let game = state(
            vec![vec![], vec![]],
            vec![
                vec![std::sync::Arc::new(source), creature("Wall", 0, 4)],
                vec![std::sync::Arc::new(linked)],
            ],
        );
        let bear = at(&game, 2);
        let batch = crate::damage::dealt_by(
            &game,
            &crate::damage::Dealer::live(&game, bear),
            DamageTarget::Player(PlayerId(0)),
            3,
        );
        assert_eq!(batch.len(), 2, "the damage and its life");
        let done = events(&game, batch);
        let gained: Vec<&Event> = done
            .iter()
            .filter(|event| matches!(event, Event::LifeGained { .. }))
            .collect();
        assert_eq!(gained.len(), gains, "{done:?}");
    }

    #[test]
    fn a_death_becomes_an_exile() {
        let game = game(EXILE);
        let bear = at(&game, 2);
        let died = Event::ZoneChanged {
            object: bear,
            from: Zone::Battlefield,
            to: Zone::Graveyard(PlayerId(1)),
            cause: ZoneCause::Destroyed,
        };
        let moved = events(&game, vec![died]);
        assert!(
            matches!(&moved[..], [Event::ZoneChanged { object, to: Zone::Exile, .. }, Event::Remembered(_)] if *object == bear),
            "{moved:?}"
        );
    }

    #[test]
    fn a_creature_exiled_as_it_would_enter_leaves_no_enter_event_behind() {
        let game = game(ENTERS_EXILED);
        let bear = at(&game, 2);
        let entering = vec![
            Event::ZoneChanged {
                object: bear,
                from: Zone::Exile,
                to: Zone::Battlefield,
                cause: ZoneCause::Moved,
            },
            Event::Entered {
                object: bear,
                tapped: false,
                controller: PlayerId(1),
                chosen: None,
            },
        ];
        let moved = events(&game, entering);
        assert!(
            matches!(&moved[..], [Event::ZoneChanged { object, to: Zone::Exile, .. }, Event::Remembered(_)] if *object == bear),
            "{moved:?}"
        );
    }

    #[rstest]
    #[case::no_question_yet(&[], None)]
    #[case::declined(&[false], Some(false))]
    #[case::accepted(&[true], Some(true))]
    fn steps_that_ask_ask_the_controller_and_a_no_keeps_the_event(
        #[case] said: &[bool],
        #[case] replaced: Option<bool>,
    ) {
        let game = game(ASKS);
        let gained = Event::LifeGained {
            player: PlayerId(1),
            amount: 2,
        };
        let journal: Vec<_> = said
            .iter()
            .map(|yes| (PlayerId(0), crate::choose::Choice::YesNo(*yes)))
            .collect();
        match (
            process(&game, vec![gained.clone()], &journal).unwrap(),
            replaced,
        ) {
            (Processed::Ask { decision, .. }, None) => assert_eq!(decision.player, PlayerId(0)),
            (Processed::Events(events), Some(false)) => assert_eq!(events, [gained]),
            (Processed::Events(events), Some(true)) => assert!(
                matches!(&events[..], [Event::CardDrawn { player, .. }] if *player == PlayerId(0)),
                "{events:?}"
            ),
            (other, _) => panic!("{other:?}"),
        }
    }

    const SANCTUARY: &str = r#"{"Replacement":{"when":{"Damage":{"to":"EachPlayer"}},"by":{"Instead":[{"ExileTop":{"who":"Triggering","count":"Triggering","as":"exiled"}}]}}}"#;

    const LICH: &str = r#"{"Replacement":{"when":{"Damage":{"to":"You"}},"by":{"Instead":[{"Choose":{"from":{"Each":[{"In":"Graveyard"},{"OwnedBy":"You"}]},"count":{"min":"Triggering","max":"Triggering"},"as":"lich"}},{"Exile":{"what":{"Bound":"lich"}}}]}}}"#;

    const LENG: &str = r#"{"Replacement":{"when":{"Discarded":{"what":[{"In":"Hand"},{"OwnedBy":"You"}]}},"by":{"IntoLibrary":{"place":"Top"}}}}"#;

    /// A discard that is shuffled into the library may be drawn by the draw of the same batch, as Learn makes them with
    /// Darksteel Colossus.
    #[test]
    fn a_draw_after_a_discard_shuffled_away_takes_from_the_new_order() {
        const SHUFFLED: &str = r#"{"Replacement":{"when":{"Discarded":{"what":[{"In":"Hand"},{"OwnedBy":"You"}]}},"by":{"IntoLibrary":{"place":"Shuffled"}}}}"#;
        let source = CardDefinition::new("Source")
            .with_type(CardType::Enchantment)
            .with_rules(serde_json::from_str(SHUFFLED).unwrap());
        let mut setup = crate::fixtures::setup(
            vec![vec![creature("Discarded", 1, 1)], vec![]],
            vec![vec![std::sync::Arc::new(source)], vec![]],
        );
        setup.players[0].library = (0..12)
            .map(|n| creature(&format!("Card {n}"), 1, 1))
            .collect();
        let game = GameState::from_setup(&setup).unwrap();
        let player = PlayerId(0);
        let object = game.zone(Zone::Hand(player))[0];
        let top = *game.zone(Zone::Library(player)).last().unwrap();
        let replaced = events(
            &game,
            vec![
                Event::CardDiscarded { player, object },
                Event::CardDrawn {
                    player,
                    object: top,
                },
            ],
        );
        let mut after = game;
        for event in &replaced {
            crate::fold::apply_event(&mut after, event).unwrap();
        }
        assert_eq!(after.zone(Zone::Hand(player)).len(), 1, "{replaced:?}");
        assert_eq!(after.zone(Zone::Library(player)).len(), 12);
    }

    /// A discard put on top of the library is what the draw of the same batch takes, as Learn makes them under Library
    /// of Leng.
    #[test]
    fn the_discard_put_on_top_is_the_card_drawn_after_it() {
        let source = CardDefinition::new("Source")
            .with_type(CardType::Enchantment)
            .with_rules(serde_json::from_str(LENG).unwrap());
        let game = state(
            vec![vec![creature("Discarded", 1, 1)], vec![]],
            vec![vec![std::sync::Arc::new(source)], vec![]],
        );
        let player = PlayerId(0);
        let object = game.zone(Zone::Hand(player))[0];
        let top = *game.zone(Zone::Library(player)).last().unwrap();
        let batch = vec![
            Event::CardDiscarded { player, object },
            Event::CardDrawn {
                player,
                object: top,
            },
        ];
        let replaced = events(&game, batch);
        let mut after = game;
        for event in &replaced {
            crate::fold::apply_event(&mut after, event).unwrap();
        }
        let hand = after.zone(Zone::Hand(player));
        assert_eq!(hand.len(), 1, "{replaced:?}");
        assert_eq!(after.object(hand[0]).unwrap().card().name, "Discarded");
        assert_eq!(after.zone(Zone::Library(player)).last(), Some(&top));
    }

    const LICH_DRAWS: &str = r#"{"Replacement":{"when":{"LifeGain":{"who":"You"}},"by":{"Instead":[{"Draw":{"count":"Triggering"}}]}}}"#;

    /// Two life gains of one batch that each become draws draw different cards, from the top on, as two attackers with
    /// lifelink make them under Nefarious Lich.
    #[rstest]
    #[case::one_and_one(1, 1)]
    #[case::two_and_three(2, 3)]
    fn two_life_gains_turned_into_draws_draw_different_cards(
        #[case] first: u32,
        #[case] second: u32,
    ) {
        let rule: Ability = serde_json::from_str(LICH_DRAWS).unwrap();
        let source = CardDefinition::new("Source")
            .with_type(CardType::Enchantment)
            .with_rules(rule);
        let mut setup = crate::fixtures::setup(
            vec![vec![], vec![]],
            vec![vec![std::sync::Arc::new(source)], vec![]],
        );
        setup.players[0].library = (0..8)
            .map(|n| creature(&format!("Card {n}"), 1, 1))
            .collect();
        let game = GameState::from_setup(&setup).unwrap();
        let gained = |amount| Event::LifeGained {
            player: PlayerId(0),
            amount,
        };
        let replaced = events(&game, vec![gained(first), gained(second)]);
        let before = game.zone(Zone::Library(PlayerId(0))).len();
        let mut after = game;
        for event in &replaced {
            crate::fold::apply_event(&mut after, event).unwrap();
        }
        let left = after.zone(Zone::Library(PlayerId(0))).len();
        assert_eq!(before - left, (first + second) as usize, "{replaced:?}");
    }

    const DRALNU: &str = r#"{"Replacement":{"when":{"Damage":{"to":"This"}},"by":{"Instead":[{"Sacrifice":{"filter":[],"count":"Triggering"}}]}}}"#;

    /// Damage to Dralnu becomes sacrifices of the first permanents offered from the end of the list: a creature
    /// sacrificed that the same batch damages is dealt that damage first, and two such events never sacrifice the same
    /// permanent. The events apply one after the other.
    #[rstest]
    #[case::one_of_three(&[1], 1)]
    #[case::two_of_three(&[2], 2)]
    #[case::two_events(&[1, 1], 2)]
    #[case::more_than_there_are(&[2, 5], 3)]
    fn damage_turned_into_sacrifices_is_dealt_with_the_damage_of_the_batch(
        #[case] to_source: &[u32],
        #[case] sacrificed: usize,
    ) {
        let rule: Ability = serde_json::from_str(DRALNU).unwrap();
        let mut source = (*creature("Source", 4, 4)).clone();
        source = source.with_rules(rule);
        let game = GameState::from_setup(&crate::fixtures::setup(
            vec![vec![], vec![]],
            vec![
                vec![
                    std::sync::Arc::new(source),
                    creature("Bear", 2, 2),
                    creature("Elf", 1, 1),
                ],
                vec![creature("Dealer", 3, 3)],
            ],
        ))
        .unwrap();
        let dealt = |to, amount| Event::DamageDealt {
            source: at(&game, 3),
            target: DamageTarget::Object(to),
            amount,
            deathtouch: false,
            form: crate::combat::DamageForm::default(),
            toxic: 0,
            unpreventable: false,
        };
        let mut batch: Vec<Event> = to_source
            .iter()
            .map(|amount| dealt(at(&game, 0), *amount))
            .collect();
        batch.extend([dealt(at(&game, 1), 3), dealt(at(&game, 2), 3)]);
        let mut journal = Vec::new();
        let replaced = loop {
            match process(&game, batch.clone(), &journal).unwrap() {
                Processed::Events(events) => break events,
                Processed::Ask { decision, .. } => {
                    let DecisionKind::ChooseCards(options) = decision.kind else {
                        panic!("only cards are asked: {decision:?}");
                    };
                    let picked = options
                        .from
                        .iter()
                        .rev()
                        .take(options.min as usize)
                        .copied();
                    journal.push((decision.player, Choice::Cards(picked.collect())));
                }
            }
        };
        let mut after = game.clone();
        for event in &replaced {
            crate::fold::apply_event(&mut after, event).unwrap();
        }
        let left = game.zone(Zone::Battlefield).len() - after.zone(Zone::Battlefield).len();
        assert_eq!(left, sacrificed, "{replaced:?}");
        let hits = replaced
            .iter()
            .filter(|event| matches!(event, Event::DamageDealt { .. }))
            .count();
        assert_eq!(hits, 2, "{replaced:?}");
    }

    /// Two damage events of one batch that each become "exile that many cards from the top of their library" or
    /// "exile that many cards from your graveyard" exile different cards, as many as the damage of both (Crumbling
    /// Sanctuary or Nefarious Lich under two attackers); each choice is answered with the first cards offered.
    #[rstest]
    #[case::library_one_and_two(SANCTUARY, 1, 2)]
    #[case::library_two_and_two(SANCTUARY, 2, 2)]
    #[case::library_two_and_three(SANCTUARY, 2, 3)]
    #[case::graveyard_one_and_one(LICH, 1, 1)]
    #[case::graveyard_one_and_two(LICH, 1, 2)]
    #[case::graveyard_two_and_three(LICH, 2, 3)]
    fn two_damage_events_turned_into_exiles_take_different_cards(
        #[case] rules: &str,
        #[case] first: u32,
        #[case] second: u32,
    ) {
        let rule: Ability = serde_json::from_str(rules).unwrap();
        let source = CardDefinition::new("Source")
            .with_type(CardType::Enchantment)
            .with_rules(rule);
        let mut setup = crate::fixtures::setup(
            vec![vec![], vec![]],
            vec![
                vec![std::sync::Arc::new(source)],
                vec![creature("Bear", 2, 2)],
            ],
        );
        setup.players[0].graveyard = (0..6)
            .map(|n| creature(&format!("Dead {n}"), 1, 1))
            .collect();
        let game = GameState::from_setup(&setup).unwrap();
        let bear = at(&game, 1);
        let dealt = |amount| Event::DamageDealt {
            source: bear,
            target: DamageTarget::Player(PlayerId(0)),
            amount,
            deathtouch: false,
            form: crate::combat::DamageForm::default(),
            toxic: 0,
            unpreventable: false,
        };
        let mut journal = Vec::new();
        let replaced = loop {
            match process(&game, vec![dealt(first), dealt(second)], &journal).unwrap() {
                Processed::Events(events) => break events,
                Processed::Ask { decision, .. } => {
                    let DecisionKind::ChooseCards(options) = decision.kind else {
                        panic!("only cards are asked: {decision:?}");
                    };
                    let picked = options.from.iter().take(options.min as usize).copied();
                    journal.push((decision.player, Choice::Cards(picked.collect())));
                }
            }
        };
        let exiled: Vec<ObjectId> = replaced
            .iter()
            .filter_map(|event| match event {
                Event::ZoneChanged {
                    object,
                    from: Zone::Library(_) | Zone::Graveyard(_),
                    to: Zone::Exile,
                    ..
                } => Some(*object),
                _ => None,
            })
            .collect();
        let distinct: std::collections::BTreeSet<_> = exiled.iter().collect();
        assert_eq!(
            exiled.len(),
            usize::try_from(first + second).unwrap(),
            "{exiled:?}"
        );
        assert_eq!(distinct.len(), exiled.len(), "{exiled:?}");
    }
}
