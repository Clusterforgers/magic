//! Which events the layers of a state cannot read. A pass over the layers reads whatever its effects name, so an event
//! drops its result when an effect of the state reads something the event writes: whose turn and which step it is, what
//! is tapped, the combat, the cards outside the battlefield, what happened before. An effect that applies without a
//! condition to permanents picked by what they are reads none of these; a step that begins, a permanent that taps, an
//! attack or a card drawn changes nothing of the permanents themselves.
//!
//! What is not listed here reads everything: a new kind of effect, amount or selector works the layers out anew until
//! its reads are named. A debug build works every kept result out again and compares.

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::Modification as Mod;
use mtg_cards::refs::{Pred, Ref, Selector as Wanted, ZoneKind};
use mtg_cards::value::{Amount, Condition};

use crate::ability_reader::{added_by, printed, rules_of_every_face};
use crate::card_facts::{beyond_the_battlefield, may_apply_elsewhere};
use crate::effects::{ContinuousEffect, Duration, Modification, Selector};
use crate::events::Event;
use crate::object::ObjectKind;
use crate::state::GameState;
use crate::zones::Zone;

/// What an event leaves of what is kept with the layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Left {
    /// Nothing: some effect may read what the event changes.
    Nothing,
    /// What the layers make of the permanents, while an object changed zones or came to be.
    Layers,
    /// That and the lists of objects made from it.
    LayersAndLists,
}

/// What the effects of a state read besides the permanents themselves, or an event writes of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Reads(u8);

impl Reads {
    const NONE: Reads = Reads(0);
    /// Whose turn it is and its step.
    const TURN: Reads = Reads(1);
    /// Which permanents are tapped.
    const TAPPED: Reads = Reads(1 << 1);
    /// What attacks and blocks what.
    const COMBAT: Reads = Reads(1 << 2);
    /// The objects outside the battlefield, those on the stack among them.
    const CARDS: Reads = Reads(1 << 3);
    /// What happened before.
    const PAST: Reads = Reads(1 << 4);
    /// Anything: what is not named here.
    const ALL: Reads = Reads(u8::MAX);

    const fn or(self, other: Reads) -> Reads {
        Reads(self.0 | other.0)
    }

    const fn meets(self, other: Reads) -> bool {
        self.0 & other.0 != 0
    }
}

/// What all of `parts` read together.
fn all(parts: impl IntoIterator<Item = Reads>) -> Reads {
    parts.into_iter().fold(Reads::NONE, Reads::or)
}

/// What `event`, about to happen in `state`, leaves of what its layers hold.
pub(crate) fn left_by(state: &GameState, event: &Event) -> Left {
    let (left, writes) = match event {
        Event::StepBegan { .. } | Event::TurnBegan { .. } => (
            Left::LayersAndLists,
            Reads::TURN.or(Reads::COMBAT).or(Reads::PAST),
        ),
        Event::PermanentTapped { .. } | Event::PermanentUntapped { .. } => {
            (Left::LayersAndLists, Reads::TAPPED.or(Reads::PAST))
        }
        Event::AttackersDeclared { .. }
        | Event::BlockersDeclared { .. }
        | Event::CombatEnded
        | Event::NothingToDo { .. } => (
            Left::LayersAndLists,
            Reads::COMBAT.or(Reads::TAPPED).or(Reads::PAST),
        ),
        Event::CardDrawn { .. }
        | Event::SpellCast { .. }
        | Event::AbilityActivated { .. }
        | Event::AbilityPutOnStack(_)
        | Event::ResolutionEnded { .. } => (Left::Layers, Reads::CARDS.or(Reads::PAST)),
        _ => return Left::Nothing,
    };
    if state.layers_read().meets(writes) {
        Left::Nothing
    } else {
        left
    }
}

/// What the effects that change what the permanents of `state` are read besides those permanents.
pub(super) fn reads_of(state: &GameState) -> Reads {
    if !state.ring.is_empty() || !state.un34.on.is_empty() {
        return Reads::ALL;
    }
    let effects = state.effects.iter().map(|effect| of_effect(state, effect));
    let permanents = state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| state.object(*id))
        .map(|object| {
            all(printed(object).map(|(_, rules)| of_rules(rules))).or(all(
                crate::r111_way_riders::r111_riders(object)
                    .iter()
                    .map(|(_, rules)| of_rules(rules)),
            ))
        });
    let read = all(effects).or(all(permanents));
    let elsewhere = state.possible.elsewhere
        && state.objects().any(|object| {
            object.zone() != Zone::Battlefield
                && object.kind() != ObjectKind::Ability
                && may_apply_elsewhere(object)
                && !rules_of_every_face(object.whole_card()).all(|rules| to_itself(rules))
        });
    if elsewhere { Reads::ALL } else { read }
}

/// Whether a static ability of a card outside the battlefield changes that card alone, which the pass does not hold.
fn to_itself(rules: &Ability) -> bool {
    match rules {
        Ability::Static { affected, .. } => {
            *affected == Ref::This || !beyond_the_battlefield(rules)
        }
        _ => true,
    }
}

/// What an ability reads where it changes what permanents are.
fn of_rules(rules: &Ability) -> Reads {
    match rules {
        Ability::Static {
            affected,
            mods,
            condition,
            ..
        } => condition
            .as_ref()
            .map_or(Reads::NONE, of_condition)
            .or(of_ref(affected))
            .or(all(mods.iter().map(of_mod))),
        Ability::Keyword(keyword) => of_keyword(keyword),
        _ => Reads::NONE,
    }
}

fn of_keyword(keyword: &Keyword) -> Reads {
    all(added_by(keyword)
        .iter()
        .filter(|rules| matches!(***rules, Ability::Static { .. }))
        .map(|rules| of_rules(rules)))
}

fn of_condition(condition: &Condition) -> Reads {
    match condition {
        Condition::YourTurn => Reads::TURN,
        Condition::Not(inner) => of_condition(inner),
        Condition::All(inner) | Condition::Any(inner) => all(inner.iter().map(of_condition)),
        Condition::Compare { left, right, .. } => of_amount(left).or(of_amount(right)),
        Condition::Matches { subject, selector } => of_ref(subject).or(of_selector(selector)),
        _ => Reads::ALL,
    }
}

fn of_amount(amount: &Amount) -> Reads {
    match amount {
        Amount::Fixed(_) | Amount::Devotion(_) => Reads::NONE,
        Amount::Count(counted) => of_selector(counted),
        Amount::Life(who) => of_ref(who),
        Amount::Counters { on, .. } => of_ref(on),
        Amount::Sum(parts) => all(parts.iter().map(of_amount)),
        Amount::Times { of, .. } => of_amount(of),
        _ => Reads::ALL,
    }
}

fn of_ref(named: &Ref) -> Reads {
    match named {
        Ref::This | Ref::Attached | Ref::You | Ref::Opponents => Reads::NONE,
        Ref::Each(named) => of_selector(named),
        _ => Reads::ALL,
    }
}

fn of_selector(named: &Wanted) -> Reads {
    all(named.0.iter().map(of_pred))
}

fn of_pred(pred: &Pred) -> Reads {
    match pred {
        Pred::This
        | Pred::Other
        | Pred::Type(_)
        | Pred::Supertype(_)
        | Pred::Subtype(_)
        | Pred::ChosenSubtype
        | Pred::Color(_)
        | Pred::Colorless
        | Pred::Token
        | Pred::Commander
        | Pred::HasKeyword(_)
        | Pred::HasCounter(_)
        | Pred::HasAnyCounter
        | Pred::CounterCount { .. }
        | Pred::Named(_)
        | Pred::In(ZoneKind::Battlefield) => Reads::NONE,
        Pred::ControlledBy(who) | Pred::OwnedBy(who) => of_ref(who),
        Pred::HasAttached(attached) => of_selector(attached),
        Pred::AnyOf(any) => all(any.iter().map(of_pred)),
        Pred::Tapped | Pred::Untapped => Reads::TAPPED,
        Pred::Attacking | Pred::Blocking => Reads::COMBAT,
        Pred::In(_) | Pred::Spell => Reads::CARDS,
        Pred::Compare { to, .. } => of_amount(to),
        // What is not on the battlefield is a card elsewhere.
        Pred::Not(pred) if names_a_zone(pred) => Reads::CARDS.or(of_pred(pred)),
        Pred::Not(pred) => of_pred(pred),
        _ => Reads::ALL,
    }
}

fn names_a_zone(pred: &Pred) -> bool {
    match pred {
        Pred::In(_) => true,
        Pred::AnyOf(any) => any.iter().any(names_a_zone),
        Pred::Not(pred) => names_a_zone(pred),
        _ => false,
    }
}

fn of_mod(change: &Mod) -> Reads {
    match change {
        Mod::ModifyPT { power, toughness } | Mod::SetPT { power, toughness } => {
            of_amount(power).or(of_amount(toughness))
        }
        Mod::SetPower(amount) | Mod::SetToughness(amount) => of_amount(amount),
        Mod::AddType(_)
        | Mod::RemoveType(_)
        | Mod::SetTypes(_)
        | Mod::AddSupertype(_)
        | Mod::RemoveSupertype(_)
        | Mod::AddSubtype(_)
        | Mod::SetCreatureTypes(_)
        | Mod::SetLandTypes(_)
        | Mod::AddAllCreatureTypes
        | Mod::SetColors(_)
        | Mod::AddColors(_)
        | Mod::RemoveKeyword(_)
        | Mod::LoseAbilities
        | Mod::CantAttack
        | Mod::CantBlock
        | Mod::CantBeBlocked
        | Mod::DoesntUntap
        | Mod::MinBlockers(_)
        | Mod::MaxBlockers(_) => Reads::NONE,
        Mod::AddKeyword(keyword) => of_keyword(keyword),
        Mod::GrantAbility(rules) => of_rules(rules),
        _ => Reads::ALL,
    }
}

fn of_effect(state: &GameState, effect: &ContinuousEffect) -> Reads {
    let lasts = matches!(
        effect.duration,
        Duration::UntilEndOfTurn | Duration::Forever | Duration::WhileSourceOnBattlefield
    );
    let picks_permanents = match &effect.selector {
        // A card elsewhere the pass holds is read there.
        Selector::Objects(named) => named.iter().all(|named| {
            state.object(named.id).is_none_or(|object| {
                object.zone() == Zone::Battlefield || object.counter() != named.counter
            })
        }),
        Selector::AllCreatures | Selector::CreaturesControlledBy(_) => true,
        Selector::Arriving(_) => false,
    };
    if lasts && picks_permanents {
        of_change(&effect.modification)
    } else {
        Reads::ALL
    }
}

fn of_change(change: &Modification) -> Reads {
    match change {
        Modification::AddType(_)
        | Modification::RemoveType(_)
        | Modification::SetTypes(_)
        | Modification::AddSubtype(_)
        | Modification::SetCreatureTypes(_)
        | Modification::SetLandTypes(_)
        | Modification::SetColors(_)
        | Modification::AddColors(_)
        | Modification::RemoveKeyword(_)
        | Modification::LoseAbilities
        | Modification::SetController(_)
        | Modification::SetPowerToughness { .. }
        | Modification::SetPower(_)
        | Modification::SetToughness(_)
        | Modification::ModifyPowerToughness { .. }
        | Modification::CantAttack
        | Modification::CantBlock
        | Modification::CantBeBlocked
        | Modification::DoesntUntap => Reads::NONE,
        Modification::AddKeyword(keyword) => of_keyword(keyword),
        Modification::AddKeywords(keywords) => all(keywords.iter().map(of_keyword)),
        Modification::GrantAbility(rules) => of_rules(rules),
        _ => Reads::ALL,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a step, a tap, an attack and a card drawn work the layers out again only where an effect of the state reads what they write (the turn, the tapped, the combat, a hand), in its condition, its amounts, its selector or an ability it gives, and after each of them for an effect whose reads are not named or whose duration follows the turn; either way they are what a new pass makes.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_core::card::CardType;
    use mtg_core::ids::{ObjectId, PlayerId};
    use rstest::rstest;

    use super::super::COMPUTED;
    use super::super::tests::rules;
    use super::*;
    use crate::characteristics::characteristics;
    use crate::combat::AttackTarget;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::turn::Step;

    const ME: PlayerId = PlayerId(0);

    fn source(ability: &str) -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Source")
                .with_type(CardType::Enchantment)
                .with_rules(rules(ability)),
        )
    }

    /// Seat 0 with a permanent that has `ability` and two creatures, a card on its library.
    fn table(ability: &str) -> GameState {
        let mut setup = crate::fixtures::setup(
            vec![vec![], vec![]],
            vec![
                vec![
                    source(ability),
                    creature("Bear", 2, 2),
                    creature("Ox", 1, 3),
                ],
                vec![],
            ],
        );
        setup.players[0].library = vec![creature("Drawn", 1, 1)];
        GameState::from_setup(&setup).unwrap()
    }

    fn named(game: &GameState, name: &str) -> ObjectId {
        game.objects()
            .find(|object| object.card().name == name)
            .unwrap()
            .id()
    }

    fn events(game: &GameState) -> Vec<Event> {
        let (bear, ox) = (named(game, "Bear"), named(game, "Ox"));
        vec![
            Event::StepBegan { step: Step::Upkeep },
            Event::PermanentTapped { object: ox },
            Event::PermanentUntapped { object: ox },
            Event::StepBegan { step: Step::Draw },
            Event::CardDrawn {
                player: ME,
                object: named(game, "Drawn"),
            },
            Event::StepBegan {
                step: Step::BeginCombat,
            },
            Event::StepBegan {
                step: Step::DeclareAttackers,
            },
            Event::AttackersDeclared {
                player: ME,
                attackers: vec![(bear, AttackTarget::Player(PlayerId(1)))],
            },
            Event::PermanentTapped { object: bear },
            Event::CombatEnded,
        ]
    }

    /// How often the events work the layers out, each state after them read once; every reading equals a fresh one.
    fn passes(mut game: GameState) -> u64 {
        let everything = |game: &GameState| -> Vec<_> {
            game.objects()
                .map(|object| characteristics(game, object.id()))
                .collect()
        };
        everything(&game);
        let mut made = 0;
        for event in events(&game) {
            apply_event(&mut game, &event).unwrap();
            COMPUTED.with(|count| count.set(0));
            let read = everything(&game);
            made += COMPUTED.with(std::cell::Cell::get);
            // A plain clone works out its own.
            assert_eq!(read, everything(&game.clone()), "{event:?}");
        }
        made
    }

    #[rstest]
    #[case::anthem(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#)]
    #[case::keyword(r#"{"Static":{"affected":{"Each":["Other",{"Type":"Creature"}]},"mods":[{"AddKeyword":"Flying"}]}}"#)]
    #[case::type_of_itself(r#"{"Static":{"affected":"This","mods":[{"AddType":"Artifact"}]}}"#)]
    #[case::all_but_a_type(
        r#"{"Static":{"affected":{"Each":[{"Not":{"Type":"Land"}}]},"mods":["LoseAbilities"]}}"#
    )]
    #[case::an_ability_that_is_still(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"GrantAbility":{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":0,"toughness":2}}]}}}]}}"#)]
    #[case::a_count_of_permanents(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"toughness":0}}]}}"#)]
    #[case::a_condition_of_permanents(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"}]},"op":"Ge","right":2}}}}"#)]
    #[case::no_static(r#"{"Keyword":"Vigilance"}"#)]
    fn effects_that_read_the_permanents_alone_are_worked_out_once(#[case] ability: &str) {
        assert_eq!(passes(table(ability)), 0);
    }

    #[rstest]
    #[case::the_turn(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}],"condition":"YourTurn"}}"#, 4)]
    #[case::tapped(r#"{"Static":{"affected":{"Each":["Tapped",{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":2,"toughness":0}}]}}"#, 5)]
    #[case::attacking(
        r#"{"Static":{"affected":{"Each":["Attacking"]},"mods":[{"AddKeyword":"Trample"}]}}"#,
        6
    )]
    #[case::a_hand(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"toughness":0}}]}}"#, 1)]
    #[case::cards_not_on_the_battlefield(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"OwnedBy":"You"},{"Not":{"In":"Battlefield"}}]},"mods":[{"AddKeyword":"Flash"}]}}"#, 1)]
    #[case::a_count_of_cards_not_on_the_battlefield(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":{"Count":[{"Not":{"In":"Battlefield"}},{"OwnedBy":"You"}]},"toughness":0}}]}}"#, 1)]
    #[case::within_a_granted_ability(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"GrantAbility":{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":0}}],"condition":"YourTurn"}}}]}}"#, 4)]
    #[case::a_condition_not_named(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"condition":{"Monarch":"You"}}}"#, 10)]
    fn an_effect_is_worked_out_after_the_events_that_write_what_it_reads(
        #[case] ability: &str,
        #[case] times: u64,
    ) {
        assert_eq!(passes(table(ability)), times);
    }

    #[rstest]
    #[case::until_end_of_turn(Duration::UntilEndOfTurn, true)]
    #[case::forever(Duration::Forever, true)]
    #[case::until_end_of_combat(Duration::UntilEndOfCombat, false)]
    #[case::until_your_next_turn(Duration::UntilYourNextTurn, false)]
    fn a_resolved_effect_reads_the_permanents_alone_while_its_duration_does(
        #[case] duration: Duration,
        #[case] still: bool,
    ) {
        let mut game = state(
            vec![vec![], vec![]],
            vec![vec![creature("Bear", 2, 2)], vec![]],
        );
        let bear = game.object(named(&game, "Bear")).unwrap().reference();
        let effect: ContinuousEffect = serde_json::from_value(serde_json::json!({
            "id": 1,
            "layer": Modification::ModifyPowerToughness { power: 3, toughness: 3 }.layer(),
            "selector": Selector::Objects(vec![bear]),
            "modification": Modification::ModifyPowerToughness { power: 3, toughness: 3 },
            "duration": duration,
            "timestamp": 1,
            "source": null,
            "controller": 0,
            "turn": 1,
        }))
        .unwrap();
        assert_eq!(reads_of(&game), Reads::NONE);
        apply_event(
            &mut game,
            &Event::EffectCreated {
                effect: Box::new(effect),
            },
        )
        .unwrap();
        assert_eq!(reads_of(&game) == Reads::NONE, still);
    }
}
