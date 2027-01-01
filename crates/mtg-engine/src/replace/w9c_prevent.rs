//! Preventions that name the damage they prevent (CR 615): `ReplaceBy::PreventAnd` prevents all of it and runs effects
//! that read it ("prevent that damage and put that many +1/+1 counters on it"), `ReplaceBy::PreventAllBut` leaves a
//! fixed amount ("prevent all but 1 of that damage"); and the token replacements for one kind of token
//! (`ReplaceWhen::TokenCreation` with `what`), for which a run of tokens of several kinds is split by kind.

use mtg_cards::ability::Ability;
use mtg_cards::definition::CardDefinition;
use mtg_cards::effect::Effect;
use mtg_cards::refs::{Pred, Selector};
use mtg_cards::trigger::{ReplaceBy, ReplaceWhen};

use super::{Candidate, Item, Origin, Pass, Slot, slots_of};
use crate::events::Event;
use mtg_core::ids::ObjectId;

/// Whether the token's card is of the kind: each predicate is a type, subtype, supertype or colour (or the negation of
/// one), which the validator holds a kind of token to; any other predicate does not match.
fn w9c_token_is(definition: &CardDefinition, what: &Selector) -> bool {
    what.0.iter().all(|pred| w9c_token_pred(definition, pred))
}

fn w9c_token_pred(definition: &CardDefinition, pred: &Pred) -> bool {
    match pred {
        Pred::Type(kind) => definition.types.contains(kind),
        Pred::Subtype(subtype) => definition.subtypes.contains(subtype),
        Pred::Supertype(supertype) => definition.supertypes.contains(supertype),
        Pred::Color(color) => definition.colors().contains(*color),
        Pred::Not(inner) => !w9c_token_pred(definition, inner),
        Pred::AnyOf(any) => any.iter().any(|one| w9c_token_pred(definition, one)),
        _ => false,
    }
}

impl Pass<'_> {
    /// The tokens that effects run in place of an event make get ids of their own: the effects number them from the
    /// state, as do the other events of the batch (the tokens of the event replaced, another death replaced the same way),
    /// so they take the next ids the batch has not given.
    pub(super) fn w9c_fresh_tokens(&mut self, mut events: Vec<Event>) -> Vec<Event> {
        let first = self.state.next_object().get();
        for event in &mut events {
            if let Event::TokenCreated(token) = event
                && token.object.get() >= first
            {
                token.object = ObjectId(self.next_id);
                self.next_id += 1;
            }
        }
        events
    }

    /// The kinds of token the replacement effects at hand name.
    fn w9c_token_kinds(&self) -> Vec<&Selector> {
        self.sources
            .iter()
            .filter_map(|source| match &*source.ability {
                Ability::Replacement {
                    when: ReplaceWhen::TokenCreation { what, .. },
                    ..
                } if !what.is_empty() => Some(what),
                _ => None,
            })
            .collect()
    }

    /// Splits the run of tokens at `at` by the kinds of token the replacement effects name, so an effect for one kind
    /// replaces only those tokens ("one or more creature tokens" of a Treasure and a Zombie made together): the groups
    /// keep the order of their first token and what was applied to the run.
    pub(super) fn w9c_split_tokens(&mut self, at: usize) {
        let Some(Item::Tokens(run)) = self.slots.get(at).map(|slot| &slot.item) else {
            return;
        };
        let kinds = self.w9c_token_kinds();
        if kinds.is_empty() {
            return;
        }
        let mut groups: Vec<(Vec<bool>, Vec<Event>)> = Vec::new();
        for token in run {
            let key: Vec<bool> = kinds
                .iter()
                .map(|what| w9c_token_is(token.shown(), what))
                .collect();
            let event = Event::TokenCreated(token.clone());
            match groups.iter_mut().find(|(seen, _)| *seen == key) {
                Some((_, events)) => events.push(event),
                None => groups.push((key, vec![event])),
            }
        }
        if groups.len() < 2 {
            return;
        }
        let Slot {
            applied, frozen, ..
        } = self.slots[at].clone();
        let parts: Vec<Slot> = groups
            .into_iter()
            .flat_map(|(_, events)| slots_of(events))
            .map(|mut slot| {
                slot.applied.clone_from(&applied);
                slot.frozen = frozen;
                slot
            })
            .collect();
        self.slots.splice(at..=at, parts);
    }

    /// Whether the item at `at` is of the kind of token `when` names; true for any other event or a pattern with no kind.
    pub(super) fn w9c_kind_matches(&self, at: usize, when: &ReplaceWhen) -> bool {
        let ReplaceWhen::TokenCreation { what, .. } = when else {
            return true;
        };
        match &self.slots[at].item {
            Item::Tokens(run) if !what.is_empty() => {
                run.iter().all(|token| w9c_token_is(token.shown(), what))
            }
            _ => true,
        }
    }

    /// Prevents all of the damage at `at`; the effects follow once the batch is through (`follow_prevention`), reading
    /// it as `Instead` does (its recipient, its amount and its source). Damage that can't be prevented is dealt, and the
    /// effects still follow (CR 615.12).
    pub(super) fn w9c_prevent_and(
        &mut self,
        at: usize,
        candidate: &Candidate,
        effects: &[Effect],
        applied: Vec<Origin>,
    ) {
        if let Item::One(Event::DamageDealt { amount, .. }) = &self.slots[at].item {
            let amount = *amount;
            self.note_prevented(at, candidate, effects, amount, &applied);
        }
        let unit = self.unit(&self.slots[at].item);
        if self.unpreventable(&self.slots[at], &unit) {
            self.slots[at].applied = applied;
            return;
        }
        self.prevent(at, candidate, &ReplaceBy::Prevent, applied);
    }

    /// Prevents all but `kept` of the damage at `at`; damage of `kept` or less is left as it is.
    pub(super) fn w9c_prevent_all_but(
        &mut self,
        at: usize,
        candidate: &Candidate,
        kept: u32,
        applied: Vec<Origin>,
    ) {
        let amount = match &self.slots[at].item {
            Item::One(Event::DamageDealt { amount, .. }) => *amount,
            _ => 0,
        };
        let by = ReplaceBy::PreventUpTo(amount.saturating_sub(kept));
        self.prevent(at, candidate, &by, applied);
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a prevention that names its damage prevents all of it and does what it says with its amount (counters on
    //! the creature), or all but the amount it keeps, does for damage that can't be prevented only what does not read the damage prevented, and a token
    //! replacement for one kind of token replaces only the tokens of that kind, as many as there are, splitting a run of
    //! several kinds, and two creatures one batch shuffles into a library are both in it; at two, three and four seats.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use mtg_cards::value::CounterKind;
    use mtg_core::card::CardType;
    use mtg_core::ids::{ObjectId, PlayerId};
    use rstest::rstest;

    use super::super::{Processed, process};
    use crate::choose::Target;
    use crate::combat::{DamageForm, DamageTarget};
    use crate::counters::CountersChanged;
    use crate::events::Event;
    use crate::fixtures::{creature, state};
    use crate::state::GameState;
    use crate::tokens::TokenCreated;
    use crate::zones::Zone;

    const COUNTERS: &str = r#"{"Replacement":{"when":{"Damage":{"to":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}},"by":{"PreventAnd":[{"PutCounters":{"on":"Triggering","counter":"+1/+1","count":"Triggering"}}]}}}"#;
    const ALL_BUT: &str = r#"{"Replacement":{"when":{"Damage":{"to":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}},"by":{"PreventAllBut":1}}}"#;
    const HALF: &str = r#"{"Replacement":{"when":{"Damage":{"to":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}},"by":"PreventHalf"}}"#;
    const ANGELS: &str = r#"{"Replacement":{"when":{"TokenCreation":{"what":[{"Type":"Creature"}]}},"by":{"Instead":[{"CreateToken":{"token":{"Custom":{"name":"Angel","colors":["White"],"types":["Creature"],"subtypes":["Angel"],"power":4,"toughness":4}},"count":"Triggering"}}]}}}"#;
    const UNPREVENTABLE: &str = r#"{"Rule":{"rule":{"DamageCantBePrevented":{}}}}"#;
    const SHEDS: &str = r#"{"Replacement":{"when":{"Damage":{"to":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}},"by":{"PreventAnd":[{"RemoveCounters":{"from":"Triggering","counter":"+1/+1","count":"Triggering"}}]}}}"#;

    fn ability(json: &str) -> Ability {
        serde_json::from_str(json).unwrap()
    }

    /// Seat 0 controls a Source with `rules` and a Wall; seat 1 controls a Bear; the other seats are empty.
    fn game(seats: usize, rules: &[&str]) -> GameState {
        let mut source = CardDefinition::new("Source").with_type(CardType::Enchantment);
        for rule in rules {
            source = source.with_rules(ability(rule));
        }
        let mut battlefields = vec![
            vec![Arc::new(source), creature("Wall", 0, 4)],
            vec![creature("Bear", 2, 2)],
        ];
        battlefields.resize(seats, Vec::new());
        state(vec![vec![]; seats], battlefields)
    }

    fn at(game: &GameState, index: usize) -> ObjectId {
        game.zone(Zone::Battlefield)[index]
    }

    /// The events of the batch, with the record of each prevention and of who puts the counters left out.
    fn events(game: &GameState, batch: Vec<Event>) -> Vec<Event> {
        all_events(game, batch)
            .into_iter()
            .filter(|event| {
                !matches!(
                    event,
                    Event::DamagePrevented { .. } | Event::R115CountersPutBy { .. }
                )
            })
            .collect()
    }

    fn all_events(game: &GameState, batch: Vec<Event>) -> Vec<Event> {
        match process(game, batch, &[]).unwrap() {
            Processed::Events(events) => events,
            Processed::Ask { .. } => panic!("nothing is asked"),
        }
    }

    fn hit(source: ObjectId, to: ObjectId, amount: u32) -> Event {
        Event::DamageDealt {
            source,
            target: DamageTarget::Object(to),
            amount,
            deathtouch: false,
            form: DamageForm::default(),
            toxic: 0,
            unpreventable: false,
        }
    }

    #[rstest]
    fn prevented_damage_becomes_that_many_counters(
        #[values(2, 3, 4)] seats: usize,
        #[values(1, 3)] amount: u32,
    ) {
        let game = game(seats, &[COUNTERS]);
        let (wall, bear) = (at(&game, 1), at(&game, 2));
        let out = events(&game, vec![hit(bear, wall, amount)]);
        assert!(
            matches!(&out[..], [Event::CountersChanged(CountersChanged { on: Target::Object(on), delta, .. })]
                if on.id == wall && *delta == i32::try_from(amount).unwrap()),
            "{out:?}"
        );
        // Damage to a creature of another player is dealt.
        let other = hit(wall, bear, amount);
        assert_eq!(events(&game, vec![other.clone()]), [other]);
    }

    /// Damage from several sources at once, each prevented to remove that many counters (Protean Hydra blocked by three
    /// creatures), removes no more counters than the creature has, and the batch folds (CR 122.8, 609.3).
    #[rstest]
    fn simultaneous_preventions_remove_no_more_counters_than_there_are(
        #[values(2, 4)] seats: usize,
        #[values(2, 3, 4)] hits: u32,
    ) {
        let mut game = game(seats, &[SHEDS]);
        let (wall, bear) = (at(&game, 1), at(&game, 2));
        let on = Target::Object(game.object(wall).unwrap().reference());
        crate::fold::apply_event(
            &mut game,
            &Event::CountersChanged(CountersChanged {
                on,
                counter: CounterKind::PlusOnePlusOne,
                delta: 4,
            }),
        )
        .unwrap();
        let out = events(&game, (0..hits).map(|_| hit(bear, wall, 2)).collect());
        let removed: i32 = out
            .iter()
            .map(|event| match event {
                Event::CountersChanged(CountersChanged { delta, .. }) => -delta,
                _ => 0,
            })
            .sum();
        assert_eq!(removed, 4.min(2 * i32::try_from(hits).unwrap()), "{out:?}");
        for event in &out {
            crate::fold::apply_event(&mut game, event).unwrap();
        }
    }

    #[rstest]
    #[case::more(3, 1)]
    #[case::one(1, 1)]
    fn all_but_one_of_the_damage_is_prevented(#[case] amount: u32, #[case] dealt: u32) {
        let game = game(2, &[ALL_BUT]);
        let (wall, bear) = (at(&game, 1), at(&game, 2));
        let out = events(&game, vec![hit(bear, wall, amount)]);
        assert!(
            matches!(&out[..], [Event::DamageDealt { amount: a, .. }] if *a == dealt),
            "{out:?}"
        );
    }

    #[rstest]
    #[case::one(1, 0)]
    #[case::two(2, 1)]
    #[case::three(3, 1)]
    #[case::five(5, 2)]
    #[case::six(6, 3)]
    fn half_of_the_damage_rounded_up_is_prevented(#[case] amount: u32, #[case] dealt: u32) {
        let game = game(2, &[HALF]);
        let (wall, bear) = (at(&game, 1), at(&game, 2));
        let prevented: u32 = all_events(&game, vec![hit(bear, wall, amount)])
            .iter()
            .map(|event| match event {
                Event::DamagePrevented { amount, .. } => *amount,
                _ => 0,
            })
            .sum();
        assert_eq!(
            prevented,
            amount - dealt,
            "the prevention is recorded with its amount"
        );
        let out = events(&game, vec![hit(bear, wall, amount)]);
        if dealt == 0 {
            assert!(out.is_empty(), "{out:?}");
        } else {
            assert!(
                matches!(&out[..], [Event::DamageDealt { amount: a, .. }] if *a == dealt),
                "{out:?}"
            );
        }
    }

    #[rstest]
    #[case::that_many_counters(COUNTERS, "PreventAnd", Some(3))]
    #[case::as_many_as_were_prevented(COUNTERS, "PreventedAnd", None)]
    #[case::that_many_less(SHEDS, "PreventAnd", Some(-3))]
    #[case::all_but(ALL_BUT, "PreventAnd", None)]
    #[case::half(HALF, "PreventAnd", None)]
    fn damage_that_cant_be_prevented_is_dealt(
        #[case] rule: &str,
        #[case] by: &str,
        #[case] counters: Option<i32>,
    ) {
        let rule = rule.replace("PreventAnd", by);
        let mut game = game(3, &[&rule, UNPREVENTABLE]);
        let (wall, bear) = (at(&game, 1), at(&game, 2));
        let on = Target::Object(game.object(wall).unwrap().reference());
        let put = |delta| {
            Event::CountersChanged(CountersChanged {
                on,
                counter: CounterKind::PlusOnePlusOne,
                delta,
            })
        };
        crate::fold::apply_event(&mut game, &put(5)).unwrap();
        let dealt = hit(bear, wall, 3);
        let expected: Vec<Event> = std::iter::once(dealt.clone())
            .chain(counters.map(put))
            .collect();
        assert_eq!(events(&game, vec![dealt]), expected);
    }

    fn token(game: &GameState, id: u64, kind: CardType) -> Event {
        let definition = CardDefinition::new("Thing").with_type(kind);
        Event::TokenCreated(TokenCreated {
            object: ObjectId(game.next_object + id),
            controller: PlayerId(0),
            name: "Thing".into(),
            tapped: false,
            attacking: None,
            blocking: None,
            definition: Arc::new(definition),
            copy_of: None,
            back_up: false,
        })
    }

    fn names(out: &[Event]) -> Vec<(String, bool)> {
        out.iter()
            .filter_map(|event| match event {
                Event::TokenCreated(made) => Some((
                    made.name.clone(),
                    made.definition.types.contains(&CardType::Creature),
                )),
                _ => None,
            })
            .collect()
    }

    #[rstest]
    fn creature_tokens_become_as_many_angels_and_the_rest_stay(
        #[values(2, 4)] seats: usize,
        #[values(1, 2)] creatures: u64,
    ) {
        let game = game(seats, &[ANGELS]);
        let mut batch = vec![token(&game, 0, CardType::Artifact)];
        batch.extend((1..=creatures).map(|id| token(&game, id, CardType::Creature)));
        let out = names(&events(&game, batch));
        let angels = out.iter().filter(|(name, _)| name == "Angel").count();
        assert_eq!(u64::try_from(angels).unwrap(), creatures, "{out:?}");
        assert_eq!(out.len(), 1 + angels, "{out:?}");
        assert!(out.contains(&("Thing".to_owned(), false)), "{out:?}");
    }

    const ZOMBIES: &str = r#"{"Replacement":{"when":{"ZoneChange":{"what":[{"Type":"Creature"}],"from":"Battlefield","to":"Graveyard"}},"by":{"Instead":[{"Exile":{"what":"Triggering"}},{"CreateToken":{"token":{"Custom":{"name":"Zombie","colors":["Black"],"types":["Creature"],"subtypes":["Zombie"],"power":2,"toughness":2}}}}]}}}"#;

    fn ids(out: &[Event]) -> Vec<ObjectId> {
        out.iter()
            .filter_map(|event| match event {
                Event::TokenCreated(made) => Some(made.object),
                _ => None,
            })
            .collect()
    }

    #[rstest]
    #[case::two_deaths_each_make_a_token(&[ZOMBIES], false)]
    #[case::angels_beside_the_tokens_kept(&[ANGELS], true)]
    #[case::angels_for_the_zombies_of_two_deaths(&[ZOMBIES, ANGELS], false)]
    fn the_tokens_made_instead_have_ids_no_other_token_of_the_batch_has(
        #[values(2, 4)] seats: usize,
        #[case] rules: &[&str],
        #[case] tokens: bool,
    ) {
        let game = game(seats, rules);
        let batch: Vec<Event> = if tokens {
            vec![
                token(&game, 0, CardType::Artifact),
                token(&game, 1, CardType::Creature),
            ]
        } else {
            [(1, PlayerId(0)), (2, PlayerId(1))]
                .map(|(index, owner)| Event::ZoneChanged {
                    object: at(&game, index),
                    from: Zone::Battlefield,
                    to: Zone::Graveyard(owner),
                    cause: crate::events::ZoneCause::Destroyed,
                })
                .to_vec()
        };
        let made = ids(&events(&game, batch));
        assert_eq!(made.len(), 2, "{made:?}");
        assert_ne!(made[0], made[1]);
        assert!(made.iter().all(|id| id.get() >= game.next_object));
    }

    const SHUFFLE_IN: &str = r#"{"Replacement":{"when":{"Damage":{"to":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}},"by":{"PreventAnd":[{"Move":{"what":"Triggering","to":{"Library":{"place":"Shuffled"}}}}]}}}"#;

    #[rstest]
    fn two_creatures_one_batch_shuffles_in_are_both_in_the_library(
        #[values(2, 3, 4)] seats: usize,
    ) {
        let mut game = {
            let source = CardDefinition::new("Source")
                .with_type(CardType::Enchantment)
                .with_rules(ability(SHUFFLE_IN));
            let mut battlefields = vec![
                vec![
                    Arc::new(source),
                    creature("Wall", 0, 4),
                    creature("Tower", 0, 5),
                ],
                vec![creature("Bear", 2, 2)],
            ];
            battlefields.resize(seats, Vec::new());
            state(vec![vec![]; seats], battlefields)
        };
        let (wall, tower, bear) = (at(&game, 1), at(&game, 2), at(&game, 3));
        let before = game.zone(Zone::Library(PlayerId(0))).len();
        let out = events(&game, vec![hit(bear, wall, 2), hit(bear, tower, 2)]);
        let shuffles = out
            .iter()
            .filter(|event| matches!(event, Event::LibraryShuffled { .. }))
            .count();
        assert_eq!(shuffles, 2, "{out:?}");
        for event in &out {
            crate::fold::apply_event(&mut game, event).unwrap();
        }
        assert_eq!(
            game.zone(Zone::Library(PlayerId(0))).len(),
            before + 2,
            "{out:?}"
        );
    }
}
