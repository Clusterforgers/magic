//! Synthetic cards for tests: basic lands and vanilla creatures with chosen costs and stats, and small spells.

use std::sync::Arc;

use mtg_cards::ability::{Ability, Timing};
use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::effect::{Destination, Effect, Order, Place};
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::{Bounds, Pred, Ref, Selector, TargetSpec, Targetable, ZoneKind};
use mtg_cards::value::Amount;
use mtg_cards::{CardDefinition, ManualClause};
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::mana::{ManaCost, ManaSymbol};

/// The basic land that taps for `color`.
pub fn land(color: Color) -> Arc<CardDefinition> {
    Arc::new(CardDefinition::basic_land(Some(color)))
}

/// A Forest.
pub fn forest() -> Arc<CardDefinition> {
    land(Color::Green)
}

/// A Plains.
pub fn plains() -> Arc<CardDefinition> {
    land(Color::White)
}

/// An Island.
pub fn island() -> Arc<CardDefinition> {
    land(Color::Blue)
}

/// A Swamp.
pub fn swamp() -> Arc<CardDefinition> {
    land(Color::Black)
}

/// A Mountain.
pub fn mountain() -> Arc<CardDefinition> {
    land(Color::Red)
}

/// Wastes, which taps for colorless mana.
pub fn wastes() -> Arc<CardDefinition> {
    Arc::new(CardDefinition::basic_land(None))
}

/// A mana cost of `generic` plus one colored symbol per entry of `colored`.
pub fn cost(generic: u32, colored: &[Color]) -> ManaCost {
    ManaCost::from_symbols(
        std::iter::once(ManaSymbol::Generic(generic))
            .chain(colored.iter().copied().map(ManaSymbol::Colored)),
    )
}

/// A creature with no abilities.
pub fn creature(
    name: &str,
    generic: u32,
    colored: &[Color],
    power: i32,
    toughness: i32,
) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Creature)
            .with_mana_cost(cost(generic, colored))
            .with_power_toughness(power, toughness),
    )
}

/// A creature that costs nothing, handy when a test is about combat rather than mana.
pub fn free_creature(name: &str, power: i32, toughness: i32) -> Arc<CardDefinition> {
    creature(name, 0, &[], power, toughness)
}

/// A creature that costs nothing and has these keywords.
pub fn keyworded(
    name: &str,
    power: i32,
    toughness: i32,
    keywords: &[Keyword],
) -> Arc<CardDefinition> {
    with_keywords(
        CardDefinition::new(name)
            .with_type(CardType::Creature)
            .with_power_toughness(power, toughness),
        keywords,
    )
}

/// A creature with a cost and these keywords.
pub fn keyworded_creature(
    name: &str,
    generic: u32,
    colored: &[Color],
    power: i32,
    toughness: i32,
    keywords: &[Keyword],
) -> Arc<CardDefinition> {
    with_keywords(
        CardDefinition::new(name)
            .with_type(CardType::Creature)
            .with_mana_cost(cost(generic, colored))
            .with_power_toughness(power, toughness),
        keywords,
    )
}

fn with_keywords(card: CardDefinition, keywords: &[Keyword]) -> Arc<CardDefinition> {
    Arc::new(keywords.iter().fold(card, |card, keyword| {
        card.with_rules(Ability::Keyword(keyword.clone()))
    }))
}

/// A creature whose cost is made of exactly these symbols, hybrid and Phyrexian ones included.
pub fn creature_costing(
    name: &str,
    symbols: &[ManaSymbol],
    power: i32,
    toughness: i32,
) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Creature)
            .with_mana_cost(ManaCost::from_symbols(symbols.iter().copied()))
            .with_power_toughness(power, toughness),
    )
}

/// A 2/2 for `{G/W}{G/W}`: two-colour hybrid.
pub fn hybrid_bear() -> Arc<CardDefinition> {
    let hybrid = ManaSymbol::Hybrid(Color::Green, Color::White);
    creature_costing("Hybrid Bear", &[hybrid, hybrid], 2, 2)
}

/// A 2/2 for `{2/G}`: monocolored hybrid.
pub fn mono_hybrid_bear() -> Arc<CardDefinition> {
    creature_costing(
        "Mono Hybrid Bear",
        &[ManaSymbol::MonoHybrid(Color::Green)],
        2,
        2,
    )
}

/// A 2/2 for `{1}{G/P}`: Phyrexian.
pub fn phyrexian_bear() -> Arc<CardDefinition> {
    creature_costing(
        "Phyrexian Bear",
        &[ManaSymbol::Generic(1), ManaSymbol::Phyrexian(Color::Green)],
        2,
        2,
    )
}

/// A 3/3 for `{1}{B/P}{B/P}`: two Phyrexian symbols and a generic one, like Dismember.
pub fn double_phyrexian_ogre() -> Arc<CardDefinition> {
    let phyrexian = ManaSymbol::Phyrexian(Color::Black);
    creature_costing(
        "Double Phyrexian Ogre",
        &[ManaSymbol::Generic(1), phyrexian, phyrexian],
        3,
        3,
    )
}

/// A 1/1 for `{G/U/P}`: hybrid Phyrexian.
pub fn hybrid_phyrexian_elf() -> Arc<CardDefinition> {
    creature_costing(
        "Hybrid Phyrexian Elf",
        &[ManaSymbol::HybridPhyrexian(Color::Green, Color::Blue)],
        1,
        1,
    )
}

/// A 1/1 for `{C/G}`: colorless hybrid.
pub fn colorless_hybrid_elf() -> Arc<CardDefinition> {
    creature_costing(
        "Colorless Hybrid Elf",
        &[ManaSymbol::ColorlessHybrid(Color::Green)],
        1,
        1,
    )
}

/// A 1/1 for `{C/P}`: colorless Phyrexian.
pub fn colorless_phyrexian_elf() -> Arc<CardDefinition> {
    creature_costing(
        "Colorless Phyrexian Elf",
        &[ManaSymbol::ColorlessPhyrexian],
        1,
        1,
    )
}

/// A 2/2 for {1}{G}.
pub fn bear() -> Arc<CardDefinition> {
    creature("Grizzly Bears", 1, &[Color::Green], 2, 2)
}

/// A 1/1 for {G}.
pub fn elf() -> Arc<CardDefinition> {
    creature("Llanowar Elf", 0, &[Color::Green], 1, 1)
}

/// A 4/4 for {3}{G}{G}.
pub fn giant() -> Arc<CardDefinition> {
    creature("Craw Wurm", 3, &[Color::Green, Color::Green], 4, 4)
}

/// An instant with no effect, used to test instant-speed timing.
pub fn instant(name: &str, generic: u32, colored: &[Color]) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(generic, colored)),
    )
}

/// A target specification for exactly one target of the kind `what`.
pub fn one_target(what: Targetable) -> TargetSpec {
    TargetSpec {
        what,
        bounds: Bounds::default(),
        divide: None,
    }
}

/// An effect that deals `amount` damage to what `to` names.
pub fn damage(to: Ref, amount: i32) -> Effect {
    Effect::DealDamage {
        excess: None,
        unpreventable: false,
        source: None,
        to,
        amount: Amount::Fixed(amount),
    }
}

/// An effect that makes its controller gain `amount` life.
pub fn gain_life(amount: i32) -> Effect {
    Effect::GainLife {
        who: Ref::You,
        amount: Amount::Fixed(amount),
    }
}

/// An effect that makes its controller draw `count` cards.
pub fn draw(count: i32) -> Effect {
    Effect::Draw {
        bind: None,
        who: Ref::You,
        count: Amount::Fixed(count),
    }
}

/// `card` with the clause `text` left to the table: the engine runs the rest and the players apply `text` by hand.
pub fn by_hand(card: Arc<CardDefinition>, text: &str) -> Arc<CardDefinition> {
    let mut card = Arc::unwrap_or_clone(card);
    card.manual
        .push(ManualClause::new(text, "left to the table"));
    Arc::new(card)
}

/// `card` with the triggered line `text` left to the table and its event read, as an assembled card has it: the engine
/// logs the line as due (`ByHandDue`) when the event happens.
pub fn by_hand_due(card: Arc<CardDefinition>, text: &str) -> Arc<CardDefinition> {
    let mut card = Arc::unwrap_or_clone(card);
    let clause =
        ManualClause::new(text, "left to the table").reading_when(std::slice::from_ref(&card.name));
    card.manual.push(clause);
    Arc::new(card)
}

/// A 1/1 creature for `{generic}{W}` with "{T}: You gain 1 life."
pub fn healer(name: &str, generic: u32) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Creature)
            .with_mana_cost(cost(generic, &[Color::White]))
            .with_power_toughness(1, 1)
            .with_rules(tap_ability(Timing::Instant, Vec::new(), vec![gain_life(1)])),
    )
}

/// An ability a player activates by tapping the permanent: `{T}: effects`.
fn tap_ability(timing: Timing, targets: Vec<TargetSpec>, effects: Vec<Effect>) -> Ability {
    Ability::Activated {
        cost: Cost(vec![CostItem::Tap]),
        timing,
        condition: None,
        limit: None,
        by: mtg_cards::ability::Activators::Controller,
        from: ZoneKind::Battlefield,
        uncopiable: false,
        targets,
        effects,
    }
}

/// An instant for `{R}` that deals `amount` damage to any target, like Lightning Bolt.
pub fn burn(name: &str, amount: i32) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(0, &[Color::Red]))
            .with_rules(Ability::Spell {
                targets: vec![one_target(Targetable::AnyTarget)],
                effects: vec![damage(Ref::Target(0), amount)],
            }),
    )
}

/// An instant for `{1}{G}` with three steps: 2 damage to any target, its controller gains 2 life and draws a card.
pub fn salve(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(1, &[Color::Green]))
            .with_rules(Ability::Spell {
                targets: vec![one_target(Targetable::AnyTarget)],
                effects: vec![damage(Ref::Target(0), 2), gain_life(2), draw(1)],
            }),
    )
}

/// An instant for `{1}{R}{R}` with two target specifications: 2 damage to one target and 2 damage to another.
pub fn twin_burn(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(1, &[Color::Red, Color::Red]))
            .with_rules(Ability::Spell {
                targets: vec![
                    one_target(Targetable::AnyTarget),
                    one_target(Targetable::AnyTarget),
                ],
                effects: vec![damage(Ref::Target(0), 2), damage(Ref::Target(1), 2)],
            }),
    )
}

/// An instant for `{R}`: 1 damage to target creature its controller controls, so it is cast only with one.
pub fn burn_own_creature(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(0, &[Color::Red]))
            .with_rules(Ability::Spell {
                targets: vec![one_target(Targetable::Object(Selector(vec![
                    Pred::Type(CardType::Creature),
                    Pred::ControlledBy(Ref::You),
                ])))],
                effects: vec![damage(Ref::Target(0), 1)],
            }),
    )
}

/// A sorcery for `{B}{B}`: target opponent loses 2 life and its controller gains 2.
pub fn drain(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Sorcery)
            .with_mana_cost(cost(0, &[Color::Black, Color::Black]))
            .with_rules(Ability::Spell {
                targets: vec![one_target(Targetable::Opponent)],
                effects: vec![
                    Effect::LoseLife {
                        who: Ref::Target(0),
                        amount: Amount::Fixed(2),
                    },
                    gain_life(2),
                ],
            }),
    )
}

/// A sorcery for `{U}` with no target: its controller draws two cards.
pub fn study(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Sorcery)
            .with_mana_cost(cost(0, &[Color::Blue]))
            .with_rules(Ability::Spell {
                targets: Vec::new(),
                effects: vec![draw(2)],
            }),
    )
}

/// A sorcery for `{1}{B}`: target opponent sacrifices a creature of their choice.
pub fn edict(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Sorcery)
            .with_mana_cost(cost(1, &[Color::Black]))
            .with_rules(Ability::Spell {
                targets: vec![one_target(Targetable::Opponent)],
                effects: vec![Effect::Sacrifice {
                    who: Ref::Target(0),
                    filter: Selector(vec![Pred::Type(CardType::Creature)]),
                    count: Amount::Fixed(1),
                    bind: None,
                }],
            }),
    )
}

/// A sorcery for `{B}{B}`: target opponent discards two cards of their choice.
pub fn mind_rot(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Sorcery)
            .with_mana_cost(cost(0, &[Color::Black, Color::Black]))
            .with_rules(Ability::Spell {
                targets: vec![one_target(Targetable::Opponent)],
                effects: vec![Effect::Discard {
                    who: Ref::Target(0),
                    count: Amount::Fixed(2),
                    random: false,
                    filter: None,
                    by: None,
                    optional: false,
                    bind: None,
                }],
            }),
    )
}

/// A planeswalker for `{generic}` with no abilities, which is a permanent a player can be made to sacrifice.
pub fn walker(name: &str, generic: u32) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Planeswalker)
            .with_mana_cost(cost(generic, &[]))
            .with_loyalty(3),
    )
}

/// A 1/1 creature for `{generic}{R}` with "{T}: deals 1 damage to any target".
pub fn pinger(name: &str, generic: u32) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Creature)
            .with_mana_cost(cost(generic, &[Color::Red]))
            .with_power_toughness(1, 1)
            .with_rules(tap_ability(
                Timing::Instant,
                vec![one_target(Targetable::AnyTarget)],
                vec![damage(Ref::Target(0), 1)],
            )),
    )
}

/// A sorcery for `{generic}{U}` with "Scry `count`."
pub fn scryer(name: &str, generic: u32, count: i32) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Sorcery)
            .with_mana_cost(cost(generic, &[Color::Blue]))
            .with_rules(Ability::Spell {
                targets: Vec::new(),
                effects: vec![Effect::Scry {
                    who: Ref::You,
                    count: Amount::Fixed(count),
                }],
            }),
    )
}

/// An instant for `{U}` with "You become the monarch."
pub fn monarcher(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(0, &[Color::Blue]))
            .with_rules(Ability::Spell {
                targets: Vec::new(),
                effects: vec![Effect::BecomeMonarch { who: Ref::You }],
            }),
    )
}

/// An instant for `{0}` with "You take the initiative."
pub fn w15a_initiator(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(0, &[]))
            .with_rules(Ability::Spell {
                targets: Vec::new(),
                effects: vec![Effect::TakeInitiative { who: Ref::You }],
            }),
    )
}

/// An instant for `{0}` with "Venture into the dungeon."
pub fn w11d_venturer(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(0, &[]))
            .with_rules(Ability::Spell {
                targets: Vec::new(),
                effects: vec![Effect::Venture {
                    who: Ref::You,
                    undercity: false,
                }],
            }),
    )
}

/// An Attraction with "Visit — Draw a card." (CR 717).
pub fn un33_attraction(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Artifact)
            .with_subtype("Attraction")
            .with_rules(Ability::Triggered {
                when: mtg_cards::trigger::TriggerPattern::Visit {},
                intervening_if: None,
                limit: None,
                from: mtg_cards::refs::ZoneKind::Battlefield,
                targets: Vec::new(),
                effects: vec![Effect::Draw {
                    who: Ref::You,
                    count: mtg_cards::value::Amount::one(),
                    bind: None,
                }],
            }),
    )
}

/// An instant for {0} with "Open an Attraction." `count` times, or "Roll to visit your Attractions." for `None`.
pub fn un33_opener(name: &str, count: Option<i32>) -> Arc<CardDefinition> {
    let effect = match count {
        Some(count) => Effect::OpenAttraction {
            who: Ref::You,
            count: mtg_cards::value::Amount::Fixed(count),
        },
        None => Effect::RollToVisit { who: Ref::You },
    };
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(0, &[]))
            .with_rules(Ability::Spell {
                targets: Vec::new(),
                effects: vec![effect],
            }),
    )
}

/// A Contraption with "Whenever you crank this Contraption, draw a card."
pub fn p170b_contraption(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Artifact)
            .with_subtype("Contraption")
            .with_rules(Ability::Triggered {
                when: mtg_cards::trigger::TriggerPattern::P170bCranked {},
                intervening_if: None,
                limit: None,
                from: ZoneKind::Battlefield,
                targets: Vec::new(),
                effects: vec![Effect::Draw {
                    who: Ref::You,
                    count: Amount::one(),
                    bind: None,
                }],
            }),
    )
}

/// A 1/1 Goblin Rigger for {0} with "{T}: Assemble `count` Contraptions."
pub fn p170b_rigger(name: &str, count: i32) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Creature)
            .with_subtype("Goblin")
            .with_subtype("Rigger")
            .with_mana_cost(cost(0, &[]))
            .with_power_toughness(1, 1)
            .with_rules(tap_ability(
                Timing::Instant,
                Vec::new(),
                vec![Effect::P170bAssemble {
                    who: Ref::You,
                    count: Amount::Fixed(count),
                }],
            )),
    )
}

/// A sticker sheet (CR 123) with these stickers, in order.
pub fn un34_sheet(name: &str, stickers: Vec<mtg_cards::ability::Sticker>) -> Arc<CardDefinition> {
    let mut sheet = CardDefinition::new(name);
    for sticker in stickers {
        sheet = sheet.with_rules(Ability::Sticker(sticker));
    }
    Arc::new(sheet)
}

/// An instant for {0} with "Put a sticker on a nonland permanent you own."
pub fn un34_stickerer(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(0, &[]))
            .with_rules(Ability::Spell {
                targets: Vec::new(),
                effects: vec![Effect::PutSticker {
                    who: Ref::You,
                    on: Selector(vec![
                        Pred::Not(Box::new(Pred::Type(CardType::Land))),
                        Pred::OwnedBy(Ref::You),
                    ]),
                    kind: None,
                    up_to: 0,
                    r114_free_at_most: None,
                }],
            }),
    )
}

/// An Attraction with "Visit — Claim the prize." and "Prize — Draw a card."
pub fn un34_prize_attraction(name: &str) -> Arc<CardDefinition> {
    let triggered = |when, effect| Ability::Triggered {
        when,
        intervening_if: None,
        limit: None,
        from: mtg_cards::refs::ZoneKind::Battlefield,
        targets: Vec::new(),
        effects: vec![effect],
    };
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Artifact)
            .with_subtype("Attraction")
            .with_rules(triggered(
                mtg_cards::trigger::TriggerPattern::Visit {},
                Effect::ClaimPrize { who: Ref::You },
            ))
            .with_rules(triggered(
                mtg_cards::trigger::TriggerPattern::Prize {},
                Effect::Draw {
                    who: Ref::You,
                    count: Amount::one(),
                    bind: None,
                },
            )),
    )
}

/// A 1/1 creature with "Whenever you visit an Attraction, you gain 1 life." and "Whenever you claim the prize of an
/// Attraction, you gain 2 life."
pub fn un34_fan(name: &str) -> Arc<CardDefinition> {
    let gain = |when, amount| Ability::Triggered {
        when,
        intervening_if: None,
        limit: None,
        from: mtg_cards::refs::ZoneKind::Battlefield,
        targets: Vec::new(),
        effects: vec![Effect::GainLife {
            who: Ref::You,
            amount: Amount::Fixed(amount),
        }],
    };
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Creature)
            .with_power_toughness(1, 1)
            .with_rules(gain(
                mtg_cards::trigger::TriggerPattern::VisitedAttraction {
                    who: Ref::You,
                    what: mtg_cards::refs::Selector::default(),
                },
                1,
            ))
            .with_rules(gain(
                mtg_cards::trigger::TriggerPattern::ClaimedPrize { who: Ref::You },
                2,
            )),
    )
}

/// A sorcery for `{generic}{U}` with "Surveil `count`."
pub fn surveiler(name: &str, generic: u32, count: i32) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Sorcery)
            .with_mana_cost(cost(generic, &[Color::Blue]))
            .with_rules(Ability::Spell {
                targets: Vec::new(),
                effects: vec![Effect::Surveil {
                    who: Ref::You,
                    count: Amount::Fixed(count),
                    bind: None,
                    kept: None,
                }],
            }),
    )
}

/// An instant for `{U}` with "Look at the top two cards of each opponent's library, then put them on the bottom of
/// it in any order."
pub fn bottomer(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(0, &[Color::Blue]))
            .with_rules(Ability::Spell {
                targets: Vec::new(),
                effects: vec![
                    Effect::LookAtTop {
                        who: Ref::Opponents,
                        count: Amount::Fixed(2),
                        bind: "peeked".into(),
                    },
                    Effect::Move {
                        what: Ref::Bound("peeked".into()),
                        to: Destination::Library {
                            place: Place::Bottom,
                            order: Some(Order::Chosen),
                        },
                        bind: None,
                    },
                ],
            }),
    )
}

/// An instant for `{U}` with "Look at each opponent's hand."
pub fn hand_peeker(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(0, &[Color::Blue]))
            .with_rules(Ability::Spell {
                targets: Vec::new(),
                effects: vec![Effect::LookAtHand {
                    of: Ref::Opponents,
                    only: None,
                }],
            }),
    )
}

/// An instant for `{U}` with "Each player shuffles their library."
pub fn stirrer(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(0, &[Color::Blue]))
            .with_rules(Ability::Spell {
                targets: Vec::new(),
                effects: vec![Effect::Shuffle {
                    who: Ref::EachPlayer,
                }],
            }),
    )
}

/// A sorcery for `{U}` with "Reveal your hand. Put the top card of your library on the bottom of it."
pub fn revealer(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Sorcery)
            .with_mana_cost(cost(0, &[Color::Blue]))
            .with_rules(Ability::Spell {
                targets: Vec::new(),
                effects: vec![
                    Effect::Reveal {
                        what: Ref::Each(Selector(vec![
                            Pred::In(ZoneKind::Hand),
                            Pred::OwnedBy(Ref::You),
                        ])),
                    },
                    Effect::LookAtTop {
                        who: Ref::You,
                        count: Amount::Fixed(1),
                        bind: "top".into(),
                    },
                    Effect::Move {
                        what: Ref::Bound("top".into()),
                        to: Destination::Library {
                            place: Place::Bottom,
                            order: None,
                        },
                        bind: None,
                    },
                ],
            }),
    )
}

/// An artifact for `{generic}` with "{T}: Draw a card. Activate only as a sorcery."
pub fn library_of_cards(name: &str, generic: u32) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Artifact)
            .with_mana_cost(cost(generic, &[]))
            .with_rules(tap_ability(Timing::Sorcery, Vec::new(), vec![draw(1)])),
    )
}

#[cfg(test)]
mod tests {
    //! Goal: synthetic cards have the costs, colors and types the test tables assume.
    use super::*;
    use mtg_core::mana::ManaType;
    use rstest::rstest;

    #[rstest]
    #[case(forest(), ManaType::Green)]
    #[case(plains(), ManaType::White)]
    #[case(island(), ManaType::Blue)]
    #[case(swamp(), ManaType::Black)]
    #[case(mountain(), ManaType::Red)]
    #[case(wastes(), ManaType::Colorless)]
    fn lands_tap_for_their_color(#[case] card: Arc<CardDefinition>, #[case] mana: ManaType) {
        assert_eq!(
            card.abilities,
            vec![mtg_cards::AbilityDef::Mana(mtg_cards::ManaAbility {
                produces: mana
            })]
        );
    }

    #[rstest]
    #[case(hybrid_bear(), "{G/W}{G/W}", 2, "GW")]
    #[case(mono_hybrid_bear(), "{2/G}", 2, "G")]
    #[case(phyrexian_bear(), "{1}{G/P}", 2, "G")]
    #[case(double_phyrexian_ogre(), "{1}{B/P}{B/P}", 3, "B")]
    #[case(hybrid_phyrexian_elf(), "{G/U/P}", 1, "GU")]
    #[case(colorless_hybrid_elf(), "{C/G}", 1, "G")]
    #[case(colorless_phyrexian_elf(), "{C/P}", 1, "")]
    fn symbol_creatures_cost_what_their_names_say(
        #[case] card: Arc<CardDefinition>,
        #[case] cost: &str,
        #[case] value: u32,
        #[case] colors: &str,
    ) {
        assert_eq!(card.mana_cost, Some(ManaCost::parse(cost).unwrap()));
        assert_eq!(card.mana_value(), value);
        let expected: mtg_core::color::ColorSet =
            colors.chars().filter_map(Color::from_symbol).collect();
        assert_eq!(card.colors(), expected);
        assert!(card.is_type(CardType::Creature));
    }

    #[rstest]
    #[case::edict(edict("Edict"), CardType::Sorcery, "{1}{B}")]
    #[case::mind_rot(mind_rot("Rot"), CardType::Sorcery, "{B}{B}")]
    #[case::walker(walker("Walker", 2), CardType::Planeswalker, "{2}")]
    fn the_small_spells_have_the_types_and_costs_the_tables_assume(
        #[case] card: Arc<CardDefinition>,
        #[case] card_type: CardType,
        #[case] cost: &str,
    ) {
        assert!(card.is_type(card_type));
        assert_eq!(card.mana_cost, Some(ManaCost::parse(cost).unwrap()));
    }

    #[test]
    fn the_edict_and_the_discard_spell_aim_at_an_opponent() {
        for card in [edict("Edict"), mind_rot("Rot")] {
            let Some(Ability::Spell { targets, effects }) = card.rules.first().map(|rule| &**rule)
            else {
                panic!("a spell");
            };
            assert_eq!(targets, &[one_target(Targetable::Opponent)]);
            assert_eq!(effects.len(), 1);
        }
    }

    #[test]
    fn keyword_creatures_carry_their_keywords_in_order() {
        let free = keyworded("Free", 3, 2, &[Keyword::Flying, Keyword::Trample]);
        assert_eq!((free.power, free.toughness), (Some(3), Some(2)));
        assert_eq!(free.mana_value(), 0);
        let rules: Vec<&Ability> = free.rules.iter().map(|rule| &**rule).collect();
        assert_eq!(
            rules,
            [
                &Ability::Keyword(Keyword::Flying),
                &Ability::Keyword(Keyword::Trample)
            ]
        );
        let paid = keyworded_creature("Paid", 1, &[Color::Red], 1, 1, &[Keyword::Haste]);
        assert_eq!(paid.mana_value(), 2);
        assert_eq!(paid.rules.len(), 1);
        assert!(paid.is_type(CardType::Creature));
        assert_eq!(keyworded("Plain", 1, 1, &[]).rules.len(), 0);
    }

    #[rstest]
    #[case(bear(), 2, 2, 2)]
    #[case(elf(), 1, 1, 1)]
    #[case(giant(), 5, 4, 4)]
    #[case(free_creature("X", 3, 1), 0, 3, 1)]
    fn creatures_report_value_and_stats(
        #[case] card: Arc<CardDefinition>,
        #[case] value: u32,
        #[case] power: i32,
        #[case] toughness: i32,
    ) {
        assert_eq!(card.mana_value(), value);
        assert_eq!((card.power, card.toughness), (Some(power), Some(toughness)));
        assert!(card.is_type(CardType::Creature));
    }
}
