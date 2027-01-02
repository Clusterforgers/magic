//! The one reader of an object's abilities: every path of the engine that needs an ability of an object, to offer it,
//! trigger it, cast it or resolve it, asks here and never indexes the rules of a card itself.
//!
//! An ability is named by an [`AbilityRef`] (the object, where the ability comes from and an index), so abilities that
//! are not printed on the card can be named and read through the same two functions (`docs/engine.md`, Spells and
//! abilities).

use std::rc::Rc;
use std::sync::Arc;

use mtg_cards::ability::{Ability, Timing};
use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::effect::{Effect, Produce};
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::Modification as WantedModification;
use mtg_cards::refs::{Ref, ZoneKind};
use mtg_cards::spend::ManaLasts;
use mtg_cards::value::Amount;
use mtg_cards::{AbilityDef, CardDefinition};
use mtg_core::ids::{EffectId, ObjectId};
use mtg_core::mana::ManaType;

use crate::abilities::{AbilityRef, AbilitySource, Grant};
use crate::effects::Modification;
use crate::keywords;
use crate::object::{GameObject, ObjectKind};
use crate::resolve::zone_kind;
use crate::snapshot::Snapshot;
use crate::state::GameState;
use crate::triggers::{has_state_trigger, triggers_something};
use crate::zones::Zone;

/// The object whose card the abilities of `id` are read from: the object itself, or the token it was before it
/// ceased to exist, since an ability it put on the stack still needs the rules it was printed with (CR 113.7a). An
/// ability on the stack has no abilities of its own.
fn holder(state: &GameState, id: ObjectId) -> Option<&GameObject> {
    state
        .source_object(id)
        .filter(|object| object.kind() != ObjectKind::Ability)
}

/// The abilities printed on the card of `object`, each with its address, in the order of the card's rules.
pub(crate) fn printed(object: &GameObject) -> impl Iterator<Item = (AbilityRef, &Arc<Ability>)> {
    object
        .card()
        .rules
        .iter()
        .enumerate()
        .map(|(index, rules)| (AbilityRef::printed(object.id(), index), rules))
}

/// The activated abilities a card lends to a permanent that gains the abilities of it, each with its index: the activated
/// rules in order (loyalty abilities among them, CR 606.1), then the plain mana abilities the card has (a basic land's own) numbered after the rules.
pub(crate) fn lendable(card: &CardDefinition) -> Vec<(usize, Arc<Ability>)> {
    let rules = card
        .rules
        .iter()
        .enumerate()
        .filter(|(_, rules)| {
            matches!(
                ***rules,
                Ability::Activated { .. } | Ability::Loyalty { .. }
            )
        })
        .map(|(index, rules)| (index, Arc::clone(rules)));
    let mana = card.abilities.iter().enumerate().map(|(at, def)| {
        let AbilityDef::Mana(mana) = def;
        (card.rules.len() + at, tap_for_mana(mana.produces))
    });
    rules.chain(mana).collect()
}

/// The plain mana abilities printed on a card (a basic land's own), which a permanent that has its abilities lends
/// after its rules (`r111_lent`).
pub(crate) fn r111_printed_mana(card: &CardDefinition) -> &[AbilityDef] {
    &card.abilities
}

/// The triggered abilities printed on a card, each with its index among its rules, which a permanent that gains the
/// activated and triggered abilities of the card has after the activated ones (`Modification::R6702GainActivatedAndTriggeredOf`).
pub(crate) fn r6702_lendable_triggers(card: &CardDefinition) -> Vec<(usize, Arc<Ability>)> {
    card.rules
        .iter()
        .enumerate()
        .filter(|(_, rules)| matches!(***rules, Ability::Triggered { .. }))
        .map(|(index, rules)| (index, Arc::clone(rules)))
        .collect()
}

/// Whether the ability on the stack is a craft ability of the object `source` (an activated ability whose cost exiles
/// craft materials, CR 702.167a).
pub(crate) fn r6702_crafts(ability: &crate::abilities::AbilityObject, source: ObjectId) -> bool {
    ability.source.id == source
        && matches!(&*ability.rules, Ability::Activated { cost, .. }
            if cost.0.iter().any(|item| matches!(item, CostItem::Craft { .. })))
}

/// "{T}: Add {X}" as a rules ability.
pub(crate) fn tap_for_mana(produces: ManaType) -> Arc<Ability> {
    Arc::new(Ability::Activated {
        cost: Cost(vec![CostItem::Tap]),
        timing: Timing::default(),
        condition: None,
        limit: None,
        by: mtg_cards::ability::Activators::Controller,
        from: ZoneKind::default(),
        uncopiable: false,
        targets: Vec::new(),
        effects: vec![Effect::AddMana {
            who: Ref::you(),
            mana: Produce::Fixed(vec![produces]),
            times: Amount::one(),
            only: Vec::new(),
            lasts: ManaLasts::default(),
            when_spent: None,
        }],
    })
}

/// The rules printed on a card with this definition, in order: what a spell announces and what the cards of a hand or a
/// graveyard are read for, with no object to address them.
pub(crate) fn printed_rules(definition: &CardDefinition) -> impl Iterator<Item = &Arc<Ability>> {
    definition.rules.iter()
}

/// The card with the changes of each static ability `waits` picks taken out: what it is while they do nothing yet.
pub(crate) fn cle3_without_changes(
    definition: &CardDefinition,
    waits: impl Fn(&Ability) -> bool,
) -> CardDefinition {
    let mut without = definition.clone();
    for rules in &mut without.rules {
        if waits(rules)
            && let Ability::Static { mods, .. } = Arc::make_mut(rules)
        {
            mods.clear();
        }
    }
    without
}

/// The rules printed on every face of a card with this definition, front face first: what the card can do in any of
/// its forms, read once as an object is made from it.
pub(crate) fn rules_of_every_face(
    definition: &CardDefinition,
) -> impl Iterator<Item = &Arc<Ability>> {
    definition.each_face().flat_map(|face| face.rules.iter())
}

/// The zone an ability names as the one it works from (`from`): where its source must be for it to be activated, to
/// apply or to replace. A triggered ability's events may function in other zones (`works_in`).
pub(crate) fn works_from(ability: &Ability) -> Option<ZoneKind> {
    match ability {
        Ability::Activated { from, .. }
        | Ability::Triggered { from, .. }
        | Ability::Static { from, .. }
        | Ability::Rule { from, .. }
        | Ability::Replacement { from, .. } => Some(*from),
        _ => None,
    }
}

/// Whether the ability works while its source is in `zone`: the zone it names, and for a triggered ability each zone
/// an event of its own card that can't happen on the battlefield functions in, whatever zone it names ("When you cast
/// this spell" on the stack, "causes you to discard this card" in the graveyard; CR 113.6j).
pub(crate) fn works_in(ability: &Ability, zone: ZoneKind) -> bool {
    match ability {
        Ability::Triggered { when, from, .. } => {
            crate::r1136j_zones::r1136j_triggers_in(when, *from, zone)
        }
        other => works_from(other) == Some(zone),
    }
}

/// Whether the ability works in a zone other than the battlefield (`works_in`).
pub(crate) fn works_elsewhere(ability: &Ability) -> bool {
    match ability {
        Ability::Triggered { when, from, .. } => {
            crate::r1136j_zones::r1136j_triggers_elsewhere(when, *from)
        }
        other => works_from(other).is_some_and(|from| !from.is_battlefield()),
    }
}

/// Whether the ability replaces its own object's move to a graveyard from anywhere ("If ~ would be put into a graveyard
/// from anywhere, ..."): it works in every zone the object can leave for a graveyard, whatever zone it names (CR 113.6).
pub(crate) fn works_anywhere(ability: &Ability) -> bool {
    matches!(
        ability,
        Ability::Replacement {
            when: mtg_cards::trigger::ReplaceWhen::ZoneChange {
                what,
                from: None,
                to: Some(ZoneKind::Graveyard),
            },
            ..
        } if what.0 == [mtg_cards::refs::Pred::This]
    )
}

/// Whether a card with this definition prints an ability that works from a zone other than the battlefield, or a static
/// ability that gives something to the cards of another zone ("Each creature card in your hand has cycling {1}{U}")
/// (`GameState::possible`).
pub(crate) fn definition_works_elsewhere(definition: &CardDefinition) -> bool {
    let elsewhere = |rules: &Ability| {
        works_elsewhere(rules)
            || works_anywhere(rules)
            || crate::l292_haunt::works_in_exile_too(rules)
    };
    definition.rules.iter().any(|rules| match &**rules {
        Ability::Keyword(keyword) => keywords::rules(keyword)
            .adds_abilities(keyword)
            .iter()
            .any(elsewhere),
        Ability::Static {
            affected: mtg_cards::refs::Ref::Each(selector),
            ..
        } => {
            elsewhere(rules)
                || crate::layers::ep22_zones_named(selector)
                    .iter()
                    .any(|zone| !zone.is_battlefield())
        }
        other => elsewhere(other),
    })
}

/// Whether a card with this definition prints an activated ability that players other than its controller may activate
/// (`GameState::possible`).
pub(crate) fn definition_lets_others_activate(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        matches!(&**rules, Ability::Activated { by, .. } if !by.is_controller())
            || r6022_grants_granter_only(rules)
    })
}

/// Whether the rules give an ability only the player who gave it may activate (`Activators::R6022Granter`), which that
/// player may hold on a permanent another player controls; read once per card as the game is set up.
fn r6022_grants_granter_only(rules: &Ability) -> bool {
    !matches!(rules, Ability::Activated { .. } | Ability::Keyword(_))
        && serde_json::to_string(rules).is_ok_and(|json| json.contains(r#""by":"R6022Granter""#))
}

/// The abilities that the keywords printed on `object`, which is not on the battlefield, add and that work from the
/// zone it is in (cycling works from a hand).
pub(crate) fn provided_here(
    state: &GameState,
    object: &GameObject,
) -> Vec<(AbilityRef, Arc<Ability>)> {
    if object.zone() == Zone::PhasedOut {
        return Vec::new();
    }
    let zone = zone_kind(object.zone());
    // A keyword a static ability gave to the card (a hand's cycling, a graveyard's flashback) adds its abilities too.
    let Some(held) = state.layers().get(object.id()) else {
        // What `printed_and_provided` lists less the printed abilities, without copying those: this runs for every
        // card outside the battlefield on every event.
        let mut found = Vec::new();
        for (address, rules) in printed(object) {
            if let Ability::Keyword(keyword) = &**rules {
                found.extend(
                    provided(
                        object.id(),
                        keyword,
                        AbilitySource::PrintedKeyword(address.ability),
                    )
                    .into_iter()
                    .filter(|(_, rules)| works_in(rules, zone)),
                );
            }
        }
        found.extend(
            crate::r111_way_riders::r111_riders(object)
                .into_iter()
                .filter(|(_, rules)| works_in(rules, zone)),
        );
        return found;
    };
    held.abilities
        .iter()
        .filter(|held| {
            !matches!(held.address.source, AbilitySource::Printed) && works_in(&held.body, zone)
        })
        .map(|held| (held.address, Arc::clone(&held.body)))
        .collect()
}

/// The abilities printed on `object`, which is not on the battlefield, that work from the zone it is in: what its owner
/// may activate there, what watches for events there and what applies while it is there. Only a permanent has other
/// abilities than the printed ones, so these are all there are.
pub(crate) fn working_here(
    object: &GameObject,
) -> impl Iterator<Item = (AbilityRef, &Arc<Ability>)> {
    let zone = zone_kind(object.zone());
    // A permanent that is phased out is treated as though it does not exist (CR 702.26b): none of its abilities work.
    let phased_out = object.zone() == Zone::PhasedOut;
    printed(object).filter(move |(_, rules)| {
        !phased_out && (works_in(rules, zone) || crate::l292_haunt::works_here_too(rules, zone))
    })
}

/// The abilities of [`working_here`] the card still has: an effect that reaches the zone it is in may have taken them
/// ("Cards in graveyards lose all abilities").
pub(crate) fn rul5_kept_here<'a>(
    state: &'a GameState,
    object: &'a GameObject,
) -> impl Iterator<Item = (AbilityRef, &'a Arc<Ability>)> {
    let held = state.layers().get(object.id());
    working_here(object).filter(move |(address, _)| {
        held.is_none_or(|held| held.abilities.iter().any(|kept| kept.address == *address))
    })
}

/// Whether a card with this definition prints a static ability or a keyword that adds one (`GameState::statics_possible`).
pub(crate) fn definition_has_static(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| match &**rules {
        Ability::Static { .. } => true,
        Ability::Keyword(keyword) => keyword_adds_static(keyword),
        _ => false,
    })
}

/// The abilities each keyword adds, by keyword: the keys are the cards' own, so the fast hash of the state fingerprints
/// serves where `SipHash` guards against chosen keys.
type Added = std::collections::HashMap<
    Keyword,
    Rc<[Arc<Ability>]>,
    std::hash::BuildHasherDefault<crate::hash::StableHasher>,
>;

thread_local! {
    /// The abilities each keyword adds, as [`added_by`] built them on this thread.
    static ADDED: std::cell::RefCell<Added> = std::cell::RefCell::new(Added::default());
}

/// The abilities `keyword` adds (`KeywordRules::adds_abilities`): they depend on the keyword alone, so each keyword's
/// are built once per thread.
pub fn added_by(keyword: &Keyword) -> Rc<[Arc<Ability>]> {
    if let Some(known) = ADDED.with_borrow(|known| known.get(keyword).cloned()) {
        return known;
    }
    let added: Rc<[Arc<Ability>]> = keywords::rules(keyword)
        .adds_abilities(keyword)
        .into_iter()
        .map(Arc::new)
        .collect();
    ADDED.with_borrow_mut(|known| known.insert(keyword.clone(), Rc::clone(&added)));
    added
}

/// Whether `keyword` adds a static ability.
fn keyword_adds_static(keyword: &Keyword) -> bool {
    added_by(keyword)
        .iter()
        .any(|added| matches!(**added, Ability::Static { .. }))
}

/// Whether a card with this definition has a static ability or an effect that gives or takes a supertype (CR 205.4).
pub(crate) fn definition_gives_supertype(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        matches!(&**rules, Ability::Static { mods, .. }
            if mods.iter().any(|given| matches!(given, WantedModification::AddSupertype(_) | WantedModification::RemoveSupertype(_))))
            // An effect of a spell or ability may change supertypes too ("target snow land is no longer snow"), at any
            // depth of its steps: the data names the change, so its words are looked for once as the game is set up.
            || serde_json::to_string(&**rules).is_ok_and(|text| {
                text.contains("\"AddSupertype\"") || text.contains("\"RemoveSupertype\"")
            })
    })
}

/// Whether a card with this definition has or gives a static ability that sets who controls a permanent.
pub(crate) fn definition_sets_controller(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        serde_json::to_string(&**rules)
            .is_ok_and(|text| text.contains("\"Static\"") && text.contains("\"SetController\""))
    })
}

/// Whether a card with this definition has or gives a static ability that changes the types, colors, names or abilities of
/// permanents, so that a permanent may enter as something else than its card (CR 614.12).
pub(crate) fn mp6_definition_changes_what_enters(definition: &CardDefinition) -> bool {
    const CHANGES: [&str; 17] = [
        "\"AddType\"",
        "\"RemoveType\"",
        "\"SetTypes\"",
        "\"AddSubtype\"",
        "\"AddAllCreatureTypes",
        "\"AddCreatureTypeChosen",
        "\"AddLandTypeChosen",
        "\"AddChosenSubtype",
        "\"SetCreatureTypes",
        "\"SetLandTypes",
        "\"SetColors",
        "\"AddColors",
        "\"SetChosenColor",
        "\"AddChosenColor",
        "\"ChangeText",
        "\"LoseAbilities",
        "\"LosePrinted",
    ];
    definition.rules.iter().any(|rules| {
        serde_json::to_string(&**rules).is_ok_and(|text| {
            text.contains("\"Static\"") && CHANGES.iter().any(|change| text.contains(change))
        })
    })
}

/// Whether a card with this definition has a static ability that gives permanents an effect about their own entering, which
/// a permanent already has as it enters (CR 614.12).
pub(crate) fn clread27_grants_entering(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        let Ability::Static { mods, .. } = &**rules else {
            return false;
        };
        mods.iter().any(|change| {
            matches!(change, WantedModification::GrantAbility(given)
                if crate::replace::clread27_own_entering(given))
        })
    })
}

/// Whether a card with this definition asks for the cards exiled with it (`Pred::ExiledWith`, `Ref::LastExiledWith`, the
/// slot of its exiles).
pub(crate) fn clread27_reads_exiled(definition: &CardDefinition) -> bool {
    const ASKS: [&str; 3] = ["ExiledWith", "\"exiled\"", "ExiledToGraveyard"];
    definition.rules.iter().any(|rules| {
        serde_json::to_string(&**rules)
            .is_ok_and(|text| ASKS.iter().any(|asks| text.contains(asks)))
    })
}

/// Whether a card with this definition asks which card was exiled with it last (`Ref::LastExiledWith`).
pub(crate) fn ce7_reads_last_exiled(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        serde_json::to_string(&**rules).is_ok_and(|text| text.contains("\"LastExiledWith\""))
    })
}

/// Whether a card with this definition has a static ability that reads a mana pool (`Amount::ManaInPoolOf`,
/// `Amount::ManaInPool`).
pub(crate) fn r5523_static_reads_pool(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        matches!(&**rules, Ability::Static { .. })
            && serde_json::to_string(&**rules).is_ok_and(|text| {
                text.contains("\"ManaInPoolOf\"") || text.contains("\"ManaInPool\"")
            })
    })
}

/// Whether a card with this definition reads the counters put this turn from the turn's log
/// (`TallyEvent::CountersPut`, `TallyEvent::PlusOneCountersPut`), whichever part of it does.
pub(crate) fn definition_reads_counter_log(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        serde_json::to_string(&**rules).is_ok_and(|text| {
            ["\"CountersPut\"", "\"PlusOneCountersPut\""]
                .iter()
                // A key of that name is a trigger or a replacement, not the log.
                .any(|name| text.split(name).skip(1).any(|rest| !rest.starts_with(':')))
        })
    })
}

/// Whether a card with this definition reads the order of a graveyard ("the top card of your graveyard", "directly above
/// it"), whichever part of it does.
pub(crate) fn ce8_reads_graveyard_order(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        serde_json::to_string(&**rules).is_ok_and(|text| {
            [
                "\"CardsAbove\"",
                "TopOfGraveyard\"",
                "TopCreatureOfGraveyard\"",
                "BottomOfGraveyard\"",
            ]
            .iter()
            .any(|name| text.contains(name))
        })
    })
}

/// Whether a card with this definition changes the color words in the text of spells (Swirl the Mists).
pub(crate) fn cls2_changes_spell_words(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        matches!(&**rules, Ability::Static { mods, .. }
            if mods.contains(&WantedModification::Lc4ChosenColorWords))
    })
}

/// Whether a card with this definition has a static ability that makes it the color chosen for it as a commander.
pub(crate) fn definition_sets_commander_color(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        matches!(&**rules, Ability::Static { mods, .. }
            if mods.contains(&WantedModification::SetCommanderColor))
    })
}

/// How many colors a card with this definition circles as its deck is built (`Ability::CircleColors`); none without it.
pub(crate) fn definition_circles_colors(definition: &CardDefinition) -> Option<u32> {
    definition.rules.iter().find_map(|rules| match &**rules {
        Ability::CircleColors(count) => Some(*count),
        _ => None,
    })
}

/// Whether a card with this definition counts as a card named `name` for spells of that name while in a graveyard
/// (`GameRule::CountsAsNamed`).
pub(crate) fn r4703_counts_as_named(definition: &CardDefinition, name: &str) -> bool {
    printed_rules(definition).any(|rules| {
        matches!(
            &**rules,
            Ability::Rule {
                rule: mtg_cards::modify::GameRule::CountsAsNamed(named),
                from: mtg_cards::refs::ZoneKind::Graveyard,
                condition: None,
            } if named == name
        )
    })
}

/// Whether a card with this definition prints a rule of the game as an ability or a static ability that grants one
/// (`GameState::rules`).
pub(crate) fn definition_has_rule(definition: &CardDefinition) -> bool {
    definition
        .rules
        .iter()
        .any(|rules| is_rule(rules) || static_grants(rules, is_rule))
}

/// Whether `ability` is a static ability that grants an ability `kind` accepts (CR 613.1f).
fn static_grants(ability: &Ability, kind: impl Fn(&Ability) -> bool) -> bool {
    let Ability::Static { mods, .. } = ability else {
        return false;
    };
    mods.iter()
        .any(|given| matches!(given, WantedModification::GrantAbility(granted) if kind(granted)))
}

/// Whether the object `id` prints an ability `kind` accepts, or holds one an effect or a static ability gave it: the
/// cheap check before its abilities are read for rules or cost modifiers.
pub(crate) fn may_hold(
    state: &GameState,
    object: &GameObject,
    printed: fn(&CardDefinition) -> bool,
    kind: fn(&Ability) -> bool,
) -> bool {
    printed(object.card())
        || state.layers().get(object.id()).is_some_and(|held| {
            held.abilities
                .iter()
                .any(|held| !held.address.source.is_printed() && kind(&held.body))
        })
}

/// Whether an ability is a rule of the game.
pub(crate) const fn is_rule(ability: &Ability) -> bool {
    matches!(ability, Ability::Rule { .. })
}

/// Whether an ability is a cost modifier, or changes how abilities of a kind are activated.
pub(crate) const fn is_cost_modifier(ability: &Ability) -> bool {
    matches!(
        ability,
        Ability::CostModifier { .. }
            | Ability::FreeActivation { .. }
            | Ability::InstantActivation { .. }
    )
}

/// Whether a card with this definition prints that counters remain on it as it changes zones (CR 122.2); the rule works
/// in every zone, so the printed definition is read whatever the layers did.
pub(crate) fn w17b_definition_keeps_counters(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        matches!(
            &**rules,
            Ability::Rule {
                rule: mtg_cards::modify::GameRule::CountersRemain,
                ..
            }
        )
    })
}

/// Whether a card with this definition prints a cost modifier, a keyword that adds one or a static ability that gives
/// spells an affinity (`GameState::possible`).
pub(crate) fn definition_has_cost_modifier(definition: &CardDefinition) -> bool {
    let modifier = |rules: &Ability| match rules {
        Ability::CostModifier { .. }
        | Ability::FreeActivation { .. }
        | Ability::InstantActivation { .. }
        | Ability::Rule {
            rule: mtg_cards::modify::GameRule::SpellCost { .. },
            ..
        } => true,
        Ability::Static { mods, .. } => {
            mods.iter()
                .any(|given| matches!(given, WantedModification::AddKeyword(Keyword::Affinity(_))))
                || static_grants(rules, is_cost_modifier)
        }
        _ => false,
    };
    definition.rules.iter().any(|rules| match &**rules {
        Ability::Keyword(keyword) => added_by(keyword).iter().any(|added| modifier(added)),
        other => modifier(other),
    })
}

/// Whether a card with this definition prints a replacement effect, grants one or has a keyword that adds one
/// (`GameState::possible`).
pub(crate) fn definition_has_replacement(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| match &**rules {
        Ability::Replacement { .. } => true,
        // What is cast or played through the permission enters tapped or with a counter (`replace/r401_riders.rs`).
        Ability::Rule {
            rule: mtg_cards::modify::GameRule::MayCast(permission),
            ..
        } => !permission.riders.is_empty(),
        Ability::AltCast { .. } => crate::r111_way_riders::r111_rides(rules, |rider| {
            matches!(rider, Ability::Replacement { .. })
        }),
        Ability::Static { mods, .. } => {
            mods.iter().any(grants_replacement_by)
                || crate::r111_way_riders::r111_rides(rules, |rider| {
                    matches!(rider, Ability::Replacement { .. })
                })
        }
        Ability::Triggered { effects, .. }
        | Ability::Activated { effects, .. }
        | Ability::Spell { effects, .. }
        | Ability::Loyalty { effects, .. } => effects.iter().any(grants_replacement),
        Ability::Keyword(keyword) => keywords::rules(keyword)
            .adds_abilities(keyword)
            .iter()
            .any(|added| matches!(added, Ability::Replacement { .. })),
        _ => false,
    })
}

/// Whether a card with this definition has protection, gives it, or chooses a colour to give it
/// (`GameState::possible`).
pub(crate) fn definition_has_protection(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        let used = mtg_cards::validate::used_primitives(rules);
        used.contains("Keyword.Protection")
            || used.contains("Keyword.ProtectionSparing")
            || used.contains("Mod.AddProtectionFromChosenColor")
            || used.contains("Mod.AddProtectionFromChosenCardType")
    })
}

/// Whether a card with this definition has daybound or nightbound, so the game watches the day and night
/// (`GameState::possible`).
pub(crate) fn definition_has_day_night(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        matches!(
            **rules,
            Ability::Keyword(
                mtg_cards::keyword::Keyword::Daybound | mtg_cards::keyword::Keyword::Nightbound
            )
        )
    })
}

/// Whether a card with this definition has ascend, so the game watches for the city's blessing (`GameState::possible`).
pub(crate) fn definition_has_ascend(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        matches!(
            **rules,
            Ability::Keyword(mtg_cards::keyword::Keyword::Ascend)
        )
    })
}

/// Whether a card with this definition has space sculptor, so the game watches the sectors (`GameState::possible`).
pub(crate) fn p170a_definition_has_space_sculptor(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        matches!(
            **rules,
            Ability::Keyword(mtg_cards::keyword::Keyword::SpaceSculptor)
        )
    })
}

/// Whether a card with this definition has storied, so the game watches for the enduring story (`GameState::possible`).
pub(crate) fn definition_has_storied(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        matches!(
            **rules,
            Ability::Keyword(mtg_cards::keyword::Keyword::Storied)
        )
    })
}

/// Whether a card with this definition has start your engines!, so the game watches for the speed it starts
/// (`GameState::possible`).
pub(crate) fn definition_has_engines(definition: &CardDefinition) -> bool {
    definition.rules.iter().any(|rules| {
        matches!(
            **rules,
            Ability::Keyword(mtg_cards::keyword::Keyword::StartYourEngines)
        )
    })
}

/// Whether the split card with this definition may be cast as both halves: the card as a whole holds the spell of its
/// fused halves (CR 702.102) when it has fuse and a spell on each half.
pub(crate) fn definition_fuses(definition: &CardDefinition) -> bool {
    definition
        .rules
        .iter()
        .any(|rules| matches!(**rules, Ability::Spell { .. }))
}

/// Whether a modification gives an ability that is a replacement effect.
fn grants_replacement_by(modification: &WantedModification) -> bool {
    match modification {
        WantedModification::GrantAbility(granted) => {
            matches!(**granted, Ability::Replacement { .. })
        }
        // A keyword that adds an enters replacement (riot) given to a creature that is not in play yet.
        WantedModification::AddKeyword(keyword) => keywords::rules(keyword)
            .adds_abilities(keyword)
            .iter()
            .any(|added| matches!(added, Ability::Replacement { .. })),
        _ => false,
    }
}

/// Whether an effect gives an ability that is a replacement effect.
fn grants_replacement(effect: &mtg_cards::effect::Effect) -> bool {
    match effect {
        mtg_cards::effect::Effect::Continuous { mods, .. } => {
            mods.iter().any(grants_replacement_by)
        }
        _ => false,
    }
}

/// Whether anything a card with this definition does can make something trigger (`GameState::watches`): it prints a
/// triggered ability, sets up a delayed one, grants one or has a by-hand line that comes due on an event.
pub(crate) fn definition_triggers(definition: &CardDefinition) -> bool {
    definition
        .rules
        .iter()
        .any(|rules| triggers_something(rules))
        || definition.manual.iter().any(|clause| clause.when.is_some())
}

/// Whether an effect in the rules of this definition gives its object one of the subtypes `names` ("it becomes an Aura
/// with enchant creature", CR 205.1b), so the game holds attachments though no card prints one.
pub(crate) fn c6_blk_definition_gives_subtype(definition: &CardDefinition, names: &[&str]) -> bool {
    definition.rules.iter().any(|rules| {
        rules.effects().iter().any(|effect| {
            matches!(effect, mtg_cards::effect::Effect::Continuous { mods, .. }
                if mods.iter().any(|modification| matches!(modification,
                    mtg_cards::modify::Modification::AddSubtype(subtype) if names.contains(&subtype.0.as_str()))))
        })
    })
}

/// Whether a card with this definition prints a state trigger or gives one (`GameState::possible`).
pub(crate) fn definition_has_state_trigger(definition: &CardDefinition) -> bool {
    definition
        .rules
        .iter()
        .any(|rules| has_state_trigger(rules))
}

/// What the keyword `keyword` of `object`, which comes from `source`, stands for: the abilities it adds
/// (`KeywordRules::adds_abilities`), each with its address. `source` is `PrintedKeyword` or `GrantedKeyword`, and the
/// index of an address is the ability's place among those the keyword adds, so the name holds wherever the list
/// stands.
pub(crate) fn provided(
    object: ObjectId,
    keyword: &Keyword,
    source: AbilitySource,
) -> Vec<(AbilityRef, Arc<Ability>)> {
    added_by(keyword)
        .iter()
        .enumerate()
        .map(|(index, added)| {
            (
                AbilityRef::keyword(object, source, index),
                Arc::clone(added),
            )
        })
        .collect()
}

/// The abilities printed on the card of `object` and the ones its keywords add, each after the keyword that adds
/// it, with their addresses.
pub(crate) fn printed_and_provided(object: &GameObject) -> Vec<(AbilityRef, Arc<Ability>)> {
    let mut found = Vec::new();
    for (address, rules) in printed(object) {
        found.push((address, Arc::clone(rules)));
        if let Ability::Keyword(keyword) = &**rules {
            found.extend(provided(
                object.id(),
                keyword,
                AbilitySource::PrintedKeyword(address.ability),
            ));
        }
    }
    found.extend(crate::r111_way_riders::r111_riders(object));
    found
}

/// The abilities `id` has, each with the address that names it: those printed on its card in the order of its rules,
/// each keyword followed by the abilities it adds, less the ones other effects took away, then the ones they gave it
/// (a keyword with the abilities it adds) in the order the layers applied them.
///
/// Printed abilities are shared with the card (`Arc`) and a granted one with the effect that grants it. An effect
/// that takes every ability away (`LoseAbilities`) empties the list as it stands where it applies, and a keyword taken
/// away is no longer listed, nor what it added. Only a permanent has effects: for any other object, wherever it is,
/// these are the printed abilities, and whether one works from a zone is for the caller to ask. An object that is not
/// in the game, and an ability on the stack, have none.
pub fn abilities_of(state: &GameState, id: ObjectId) -> Vec<(AbilityRef, Arc<Ability>)> {
    let Some(object) = holder(state, id) else {
        return Vec::new();
    };
    if let Some(held) = state.layers().get(object.id()) {
        return held
            .abilities
            .iter()
            .map(|held| (held.address, Arc::clone(&held.body)))
            .collect();
    }
    printed_and_provided(object)
}

/// The abilities the object `id` has as it arrives on the battlefield, before what the permanents there make of them: what
/// a rule about the zone it comes from took away is back ("Cards in graveyards lose all abilities", CR 614.12). An
/// effect on this very object goes with it.
pub(crate) fn arriving(state: &GameState, id: ObjectId) -> Vec<(AbilityRef, Arc<Ability>)> {
    let mut found = abilities_of(state, id);
    let Some(object) = state
        .object(id)
        .filter(|object| object.permanent().is_none())
    else {
        return found;
    };
    let named = state.effects.iter().any(|effect| {
        matches!(&effect.selector, crate::effects::Selector::Objects(objects)
            if objects.contains(&object.reference()))
    });
    if !named && state.layers().get(id).is_some() {
        for (address, rules) in printed_and_provided(object) {
            if !found.iter().any(|(kept, _)| *kept == address) {
                found.push((address, rules));
            }
        }
    }
    found
}

/// [`abilities_of`] for an object of the game, each in turn lent to `each`: where the layers hold the object its list
/// is read in place, so nothing is collected.
pub(crate) fn each_ability_of(
    state: &GameState,
    object: &GameObject,
    mut each: impl FnMut(AbilityRef, &Arc<Ability>),
) {
    if object.kind() == ObjectKind::Ability {
        return;
    }
    match state.layers().get(object.id()) {
        Some(held) => held
            .abilities
            .iter()
            .for_each(|held| each(held.address, &held.body)),
        None => printed_and_provided(object)
            .iter()
            .for_each(|(address, rules)| each(*address, rules)),
    }
}

/// Whether the permanent `id` may have an ability to activate, a mana ability or a loyalty ability among them: one that
/// is printed on it counts also while it is lost.
pub(crate) fn acts(state: &GameState, id: ObjectId) -> bool {
    let activated =
        |rules: &Ability| matches!(rules, Ability::Activated { .. } | Ability::Loyalty { .. });
    let Some(object) = state.object(id) else {
        return false;
    };
    if object.card().rules.iter().any(|rules| activated(rules))
        || crate::characteristics::borrowed(state, id)
            .is_some_and(|chars| !chars.abilities.is_empty())
    {
        return true;
    }
    let mut acts = false;
    each_ability_of(state, object, |_, rules| acts |= activated(rules));
    acts
}

/// The ability at `index` among those the keyword adds, rebuilt from the keyword alone.
fn provided_at(keyword: &Keyword, index: usize) -> Option<Arc<Ability>> {
    keywords::rules(keyword)
        .adds_abilities(keyword)
        .into_iter()
        .nth(index)
        .map(Arc::new)
}

/// The ability `address` names, or `None` when it names nothing in the game: the object is not there (an ability that
/// resolved, an id that was never used) or has no such ability.
///
/// A name is read from the data: a printed ability from the card, a granted one from the effect or the static ability
/// that grants it, one a keyword adds from the keyword (the card's rule, or the effect or static ability that gave
/// it). All of these stay readable after the effect has ended or the object with the static ability has left, so an
/// ability that is on its way (a cost sacrificed its source) is still the one that was named; a permanent with the
/// static ability that left as another card than the one it was (a back face, a copy) is read as it was by
/// [`ability_as_it_was`]. Whether the object has the ability now is for [`abilities_of`] to say.
pub fn ability(state: &GameState, address: AbilityRef) -> Option<Arc<Ability>> {
    read(state, address, None)
}

/// What an as-it-was read looks back at (CR 603.10a, 608.2h): the source of the ability as it was, and the other
/// objects the event that names the ability kept as they were (what a trigger's cause kept, what a cost took), among
/// them the permanent whose static ability gave the ability once that permanent has left.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AsItWas<'a> {
    /// The source of the ability.
    source: &'a Snapshot,
    /// The other objects.
    kept: &'a [Snapshot],
}

impl<'a> AsItWas<'a> {
    /// The source with the other objects its event kept.
    pub(crate) const fn with(source: &'a Snapshot, kept: &'a [Snapshot]) -> Self {
        Self { source, kept }
    }

    /// The source of the ability as it was.
    pub(crate) const fn source(self) -> &'a Snapshot {
        self.source
    }

    /// The object `id` as it was, when it is among them.
    fn of(self, id: ObjectId) -> Option<&'a Snapshot> {
        std::iter::once(self.source)
            .chain(self.kept)
            .find(|shot| shot.id == id)
    }
}

/// [`ability`] for an object that has left since `was.source` was taken: a trigger that looks back (CR 603.10a) reads
/// the abilities the object had in the zone it left, so a copy that died is not read as the card that lies in the
/// graveyard, and an ability a static ability gave is read from the permanent that gave it as it was when `was` keeps it.
pub(crate) fn ability_as_it_was(
    state: &GameState,
    address: AbilityRef,
    was: AsItWas<'_>,
) -> Option<Arc<Ability>> {
    read(state, address, Some(was))
}

fn read(state: &GameState, address: AbilityRef, was: Option<AsItWas<'_>>) -> Option<Arc<Ability>> {
    holder(state, address.object)?;
    let shot = was.map(|was| was.source);
    match address.source {
        AbilitySource::Printed => card_of(state, address.object, shot)?
            .rules
            .get(address.ability)
            .cloned(),
        AbilitySource::Granted(_) if address.ability != 0 => None,
        AbilitySource::Granted(grant @ Grant::R111Lent { .. }) => {
            crate::r111_lent::r111_read(state, address.object, grant)
        }
        // The effect that lends an ability may limit it (`Modification::GainAbilitiesOfOnceEachTurn`), which the card it is
        // printed on does not say.
        AbilitySource::Granted(grant @ Grant::Borrowed { .. }) => {
            crate::r111_lent::held(state, address).or_else(|| granted_ability(state, grant, was))
        }
        AbilitySource::Granted(grant) => granted_ability(state, grant, was),
        AbilitySource::PrintedKeyword(_) | AbilitySource::GrantedKeyword(_) => {
            provided_at(&keyword_added(state, address, was)?, address.ability)
        }
        AbilitySource::R111WayRider => {
            // A permanent that has left reads the way it was cast as it last was.
            let object = holder(state, address.object)?;
            let (way, paid) = match shot
                .filter(|shot| shot.id == address.object && shot.counter != object.counter())
            {
                Some(shot) => (shot.way, shot.paid.as_slice()),
                None => (object.cast_way(), object.paid_costs()),
            };
            crate::r111_way_riders::r111_rider_at(
                card_of(state, address.object, shot)?,
                way,
                paid,
                address.ability,
            )
        }
    }
}

/// The card whose rules the abilities of `id` are read from. An object that has changed zones since `shot` was taken
/// is a new object (CR 400.7) that is no longer under the copy effect it was, so the values of that copy are in its
/// last known information.
fn card_of<'a>(
    state: &'a GameState,
    id: ObjectId,
    shot: Option<&'a Snapshot>,
) -> Option<&'a CardDefinition> {
    let object = holder(state, id)?;
    let left = shot.filter(|shot| shot.id == id && shot.counter != object.counter());
    match left.and_then(|shot| shot.merged.as_deref().or(shot.copy.as_deref())) {
        // A copy of a Room had the abilities of its unlocked doors.
        // A flipped copy of a flip card had those of the bottom half.
        Some(copy) if copy.is_room() || copy.layout == mtg_cards::definition::Layout::Flip => Some(
            left.and_then(|shot| shot.face)
                .map_or(copy, |door| copy.face(door)),
        ),
        Some(copy) => Some(copy),
        // The new object is the card as a whole, whatever it is now (face down, a copy, merged, a Room); the abilities were
        // those of the face the permanent was in use as.
        None => match left {
            Some(shot) => Some(match shot.face {
                Some(face) => object.def.face(face),
                None => &object.def,
            }),
            None => Some(object.card()),
        },
    }
}

/// The keyword that adds the ability `address` names, when a keyword does: the card's rule, or the keyword the
/// effect or static ability gave.
pub fn keyword_adding(state: &GameState, address: AbilityRef) -> Option<Keyword> {
    keyword_added(state, address, None)
}

/// [`keyword_adding`] for an object that has left since `was.source` was taken.
pub(crate) fn keyword_adding_as_it_was(
    state: &GameState,
    address: AbilityRef,
    was: AsItWas<'_>,
) -> Option<Keyword> {
    keyword_added(state, address, Some(was))
}

fn keyword_added(
    state: &GameState,
    address: AbilityRef,
    was: Option<AsItWas<'_>>,
) -> Option<Keyword> {
    match address.source {
        AbilitySource::PrintedKeyword(rule) => {
            match card_of(state, address.object, was.map(|was| was.source))?
                .rules
                .get(rule)
                .map(|rules| &**rules)
            {
                Some(Ability::Keyword(keyword)) => Some(keyword.clone()),
                _ => None,
            }
        }
        AbilitySource::GrantedKeyword(grant) => {
            let keyword = granted_keyword(state, grant, address.object, was)?;
            // "The scavenge cost is equal to its mana cost": the cost of the card that has the keyword.
            let card = card_of(state, address.object, was.map(|was| was.source))?;
            Some(keyword.with_own_mana_cost_x(card.mana_cost.as_ref(), card.x_in_cost))
        }
        AbilitySource::Printed | AbilitySource::Granted(_) | AbilitySource::R111WayRider => None,
    }
}

/// The modification `index` of the static ability `rule` printed on the card of `source`, or of the static ability that
/// the keyword printed as `rule` adds. A source that has left since `was` kept it is read as the card it was (a back
/// face, a copy), since the new object is the card as a whole (CR 400.7, 608.2h).
fn static_mod(
    state: &GameState,
    source: ObjectId,
    rule: usize,
    index: usize,
    was: Option<AsItWas<'_>>,
) -> Option<WantedModification> {
    let shot = was.and_then(|was| was.of(source));
    match &**card_of(state, source, shot)?.rules.get(rule)? {
        Ability::Static { mods, .. } => mods.get(index).cloned(),
        Ability::Keyword(keyword) => keywords::rules(keyword)
            .adds_abilities(keyword)
            .into_iter()
            .find_map(|added| match added {
                Ability::Static { mods, .. } => mods.get(index).cloned(),
                _ => None,
            }),
        _ => None,
    }
}

/// The ability `grant` gives, if it gives one.
fn granted_ability(
    state: &GameState,
    grant: Grant,
    was: Option<AsItWas<'_>>,
) -> Option<Arc<Ability>> {
    match grant {
        Grant::Effect(id) => {
            let ring = crate::ring::effects(state);
            let stickers = crate::un34_stickers::effects(state);
            state
                .effects()
                .iter()
                .chain(&ring)
                .chain(&stickers)
                .find(|effect| effect.id == id)
                .and_then(|effect| match &effect.modification {
                    Modification::GrantAbility(granted) => Some(Arc::clone(granted)),
                    _ => None,
                })
        }
        Grant::Static {
            source,
            rule,
            index,
        } => match static_mod(state, source, rule, index, was)? {
            WantedModification::GrantAbility(granted) => Some(granted),
            _ => None,
        },
        Grant::R6701Nested { effect, index } => match r6701_nested_mod(state, effect, index)? {
            WantedModification::GrantAbility(granted) => Some(granted),
            _ => None,
        },
        // The ability is printed on the donor, and it is only an ability of the object while the donor is the same object.
        // A text box taken from the donor (`Modification::R612TextBoxOf`) lends every ability of its rules.
        Grant::Borrowed { donor, ability } => {
            let card = card_of(state, donor, None)?;
            card.rules.get(ability).cloned().or_else(|| {
                lendable(card)
                    .into_iter()
                    .find_map(|(index, body)| (index == ability).then_some(body))
            })
        }
        Grant::Ring { player, level } => crate::ring::ability_given(state, player, level),
        // Read with its holder (`r111_lent::r111_read`).
        Grant::R111Lent { .. } | Grant::Mp6Counter { .. } => None,
        Grant::R114Sticker(at) => match state.sticker(at) {
            Some(mtg_cards::ability::Sticker::Ability { ability, .. }) => {
                Some(Arc::new((**ability).clone()))
            }
            _ => None,
        },
    }
}

/// The keyword `grant` gives, if it gives one.
fn granted_keyword(
    state: &GameState,
    grant: Grant,
    holder_id: ObjectId,
    was: Option<AsItWas<'_>>,
) -> Option<Keyword> {
    let shot = was.map(|was| was.source);
    match grant {
        Grant::Effect(id) => state
            .effects()
            .iter()
            .find(|effect| effect.id == id)
            .and_then(|effect| match &effect.modification {
                Modification::AddKeyword(keyword) => Some(keyword.clone()),
                _ => None,
            }),
        Grant::Static {
            source,
            rule,
            index,
        } => match static_mod(state, source, rule, index, was)? {
            WantedModification::AddKeyword(keyword) => Some(keyword),
            // A number the object counts for itself is counted as the ability resolves, as the keyword's own amount.
            WantedModification::R6601KeywordX {
                keyword: Keyword::Annihilator(_),
                count,
            } if source == holder_id => Some(Keyword::Annihilator(count)),
            // A counted keyword is the one the holder has with its number worked out, or had as it left.
            WantedModification::R6601KeywordX { keyword, .. } => {
                let kind = std::mem::discriminant(&keyword);
                let left = shot.filter(|shot| {
                    shot.id == holder_id
                        && holder(state, holder_id)
                            .is_none_or(|object| object.counter() != shot.counter)
                });
                match left {
                    Some(shot) => shot
                        .keywords
                        .iter()
                        .find(|held| std::mem::discriminant(*held) == kind)
                        .cloned(),
                    None => keywords::keywords_of(state, holder_id)
                        .into_iter()
                        .find(|held| std::mem::discriminant(*held) == kind)
                        .cloned(),
                }
            }
            _ => None,
        },
        Grant::R6701Nested { effect, index } => match r6701_nested_mod(state, effect, index)? {
            WantedModification::AddKeyword(keyword) => Some(keyword),
            _ => None,
        },
        // A keyword of a text box taken from another object (`Modification::R612TextBoxOf`).
        Grant::Borrowed { donor, ability } => match card_of(state, donor, None)?
            .rules
            .get(ability)
            .map(|rules| &**rules)
        {
            Some(Ability::Keyword(keyword)) => Some(keyword.clone()),
            _ => None,
        },
        Grant::R111Lent { .. } | Grant::Ring { .. } => None,
        Grant::Mp6Counter { decayed, .. } => Some(if decayed {
            Keyword::Decayed
        } else {
            Keyword::Exalted
        }),
        // A sticker that is a keyword gives it.
        Grant::R114Sticker(at) => match state.sticker(at) {
            Some(mtg_cards::ability::Sticker::Ability { ability, .. }) => match &**ability {
                Ability::Keyword(keyword) => Some(keyword.clone()),
                _ => None,
            },
            _ => None,
        },
    }
}

/// The modification `index` of the static ability the continuous effect `effect` grants.
fn r6701_nested_mod(
    state: &GameState,
    effect: EffectId,
    index: usize,
) -> Option<WantedModification> {
    let found = state.effects().iter().find(|found| found.id == effect)?;
    let Modification::GrantAbility(granted) = &found.modification else {
        return None;
    };
    match &**granted {
        Ability::Static { mods, .. } => mods.get(index).cloned(),
        _ => None,
    }
}

/// The keyword abilities of `id` in the order of their indices, borrowed from the state: the keywords `keywords_of`
/// starts from, before the ones continuous effects grant and take away.
pub(crate) fn keyword_abilities(state: &GameState, id: ObjectId) -> Vec<&Keyword> {
    holder(state, id).map_or_else(Vec::new, |object| {
        printed(object)
            .filter_map(|(_, rules)| match &**rules {
                Ability::Keyword(keyword) => Some(keyword),
                _ => None,
            })
            .collect()
    })
}

/// Whether the printed rules of the object hold an ability that may read what it remembered once it has left: a triggered
/// one, or an activated one whose cost takes the object away ("Sacrifice this creature: The chosen creature ...").
pub(crate) fn cle_reads_after_leaving(object: &GameObject) -> bool {
    object.card().rules.iter().any(|rule| match &**rule {
        Ability::Triggered { .. } => true,
        Ability::Activated { cost, .. } => {
            crate::price::Price::announced(cost).is_ok_and(|price| price.moves_source())
        }
        _ => false,
    })
}

/// Whether `copy` has every ability written on `card`, as a copy with exceptions has those of what it copied.
pub(crate) fn clw_has_all_of(copy: &CardDefinition, card: &CardDefinition) -> bool {
    let mana = card
        .abilities
        .iter()
        .all(|has| copy.abilities.contains(has));
    mana && card.rules.iter().all(|rule| copy.rules.contains(rule))
}

#[cfg(test)]
mod tests {
    //! Goal: an object has the abilities printed on its card, in the order of its rules, each under the address that names it, wherever it is (battlefield, hand, stack, graveyard) and whether it is a card or a token; an address resolves to the very ability it was read with and to nothing when the object is not in the game, is an ability on the stack or has no such ability; and no module other than this one reads the rules of a card, or other than `characteristics` its plain mana abilities, directly.
    use std::fs;
    use std::path::{Path, PathBuf};

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Timing;
    use mtg_cards::cost::Cost;
    use mtg_cards::effect::Effect;
    use mtg_cards::refs::{Ref, Selector, ZoneKind};
    use mtg_cards::trigger::TriggerPattern;
    use mtg_cards::value::Amount;
    use mtg_core::card::CardType;
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::abilities::PutOnStack;
    use crate::choose::Choices;
    use crate::events::{Event, ResolutionOutcome, ZoneCause};
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::snapshot::snapshot;
    use crate::tokens::TokenCreated;
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);

    fn gain() -> Vec<Effect> {
        vec![Effect::GainLife {
            who: Ref::You,
            amount: Amount::Fixed(1),
        }]
    }

    fn activated() -> Ability {
        Ability::Activated {
            cost: Cost(Vec::new()),
            timing: Timing::Instant,
            condition: None,
            limit: None,
            by: mtg_cards::ability::Activators::Controller,
            from: ZoneKind::Battlefield,
            uncopiable: false,
            targets: Vec::new(),
            effects: gain(),
        }
    }

    fn triggered() -> Ability {
        Ability::Triggered {
            when: TriggerPattern::Attacks {
                what: Selector::this(),
            },
            intervening_if: None,
            limit: None,
            from: ZoneKind::Battlefield,
            targets: Vec::new(),
            effects: gain(),
        }
    }

    /// Flying, an activated ability and a triggered one, in that order: three abilities of three kinds.
    fn veteran() -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Veteran")
                .with_type(CardType::Creature)
                .with_power_toughness(1, 1)
                .with_rules(Ability::Keyword(Keyword::Flying))
                .with_rules(activated())
                .with_rules(triggered()),
        )
    }

    /// An instant with the one ability a spell has.
    fn zap() -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Zap")
                .with_type(CardType::Instant)
                .with_rules(Ability::Spell {
                    targets: Vec::new(),
                    effects: gain(),
                }),
        )
    }

    /// Flying and haste with an ability that is not a keyword between them.
    fn raider() -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Raider")
                .with_type(CardType::Creature)
                .with_power_toughness(2, 1)
                .with_rules(Ability::Keyword(Keyword::Flying))
                .with_rules(activated())
                .with_rules(Ability::Keyword(Keyword::Haste)),
        )
    }

    /// What a test reads the abilities of.
    #[derive(Debug, Clone, Copy)]
    enum Place {
        Battlefield,
        Hand,
        Stack,
        Graveyard,
        Token,
        CeasedToken,
        Vanilla,
        Raider,
        AbilityOnStack,
        ResolvedAbility,
        Unknown,
    }

    /// Seat 0 holds a Zap and controls a Veteran, a Bear and a Raider.
    fn game() -> GameState {
        state(
            vec![vec![zap()], vec![]],
            vec![vec![veteran(), creature("Bear", 2, 2), raider()], vec![]],
        )
    }

    fn fold(game: &mut GameState, events: &[Event]) {
        for event in events {
            apply_event(game, event).unwrap_or_else(|error| panic!("{event:?}: {error}"));
        }
    }

    /// A token with one printed ability.
    fn make_token(game: &mut GameState) -> ObjectId {
        let object = game.next_object();
        let created = TokenCreated {
            object,
            copy_of: None,
            back_up: false,
            controller: ME,
            name: "Gem".into(),
            tapped: false,
            attacking: None,
            blocking: None,
            definition: Arc::new(
                CardDefinition::new("Gem")
                    .with_type(CardType::Artifact)
                    .with_rules(activated()),
            ),
        };
        fold(game, &[Event::TokenCreated(created)]);
        object
    }

    fn put_on_stack(game: &mut GameState, source: ObjectId, ability: usize) -> ObjectId {
        let object = game.next_object();
        let put = PutOnStack {
            origin: crate::abilities::AbilitySource::default(),
            object,
            source: game.object(source).unwrap().reference(),
            snapshot: snapshot(game, source).unwrap(),
            ability,
            controller: ME,
            choices: Choices::default(),
            cause: None,
            delayed: None,
        };
        fold(game, &[Event::AbilityPutOnStack(Box::new(put))]);
        object
    }

    /// A game and the object of `place` in it.
    fn at(place: Place) -> (GameState, ObjectId) {
        let mut game = game();
        let battlefield = game.zone(Zone::Battlefield).to_vec();
        let (veteran, bear, raider) = (battlefield[0], battlefield[1], battlefield[2]);
        let zap = game.zone(Zone::Hand(ME))[0];
        let id = match place {
            Place::Battlefield => veteran,
            Place::Hand => zap,
            Place::Stack => {
                let cast = Event::SpellCast {
                    player: ME,
                    object: zap,
                    choices: Choices::default(),
                };
                fold(&mut game, &[cast]);
                zap
            }
            Place::Graveyard => {
                let died = Event::ZoneChanged {
                    object: veteran,
                    from: Zone::Battlefield,
                    to: Zone::Graveyard(ME),
                    cause: ZoneCause::Destroyed,
                };
                fold(&mut game, &[died]);
                veteran
            }
            Place::Token => make_token(&mut game),
            Place::CeasedToken => {
                let token = make_token(&mut game);
                let sacrificed = Event::ZoneChanged {
                    object: token,
                    from: Zone::Battlefield,
                    to: Zone::Graveyard(ME),
                    cause: ZoneCause::Sacrificed,
                };
                fold(&mut game, &[sacrificed]);
                assert!(game.has_ceased(token));
                token
            }
            Place::Vanilla => bear,
            Place::Raider => raider,
            Place::AbilityOnStack => put_on_stack(&mut game, veteran, 1),
            Place::ResolvedAbility => {
                let ability = put_on_stack(&mut game, veteran, 1);
                let ended = Event::ResolutionEnded {
                    object: ability,
                    outcome: ResolutionOutcome::Countered,
                };
                fold(&mut game, &[ended]);
                assert!(game.object(ability).is_none());
                ability
            }
            Place::Unknown => ObjectId(9_999),
        };
        (game, id)
    }

    #[rstest]
    #[case::on_the_battlefield(Place::Battlefield, 3)]
    #[case::in_hand(Place::Hand, 1)]
    #[case::as_a_spell_on_the_stack(Place::Stack, 1)]
    #[case::in_a_graveyard(Place::Graveyard, 3)]
    #[case::a_token(Place::Token, 1)]
    #[case::a_token_that_ceased_to_exist(Place::CeasedToken, 1)]
    #[case::a_card_with_no_rules(Place::Vanilla, 0)]
    #[case::an_ability_on_the_stack(Place::AbilityOnStack, 0)]
    #[case::an_object_that_is_not_in_the_game(Place::Unknown, 0)]
    fn an_object_has_the_abilities_printed_on_its_card_in_the_order_of_its_rules(
        #[case] place: Place,
        #[case] count: usize,
    ) {
        let (game, id) = at(place);
        let found = abilities_of(&game, id);
        assert_eq!(found.len(), count, "{place:?}");
        let card = game.source_object(id).map(GameObject::card);
        for (index, (address, rules)) in found.iter().enumerate() {
            assert_eq!(*address, AbilityRef::printed(id, index));
            let printed = card.and_then(|card| card.rules.get(index));
            assert!(
                printed.is_some_and(|printed| Arc::ptr_eq(rules, printed)),
                "the ability is the card's own, not a copy"
            );
        }
    }

    #[test]
    fn the_abilities_of_a_card_come_in_the_order_of_its_rules() {
        let (game, id) = at(Place::Battlefield);
        let kinds: Vec<&str> = abilities_of(&game, id)
            .iter()
            .map(|(_, rules)| match &**rules {
                Ability::Keyword(_) => "keyword",
                Ability::Activated { .. } => "activated",
                Ability::Triggered { .. } => "triggered",
                other => panic!("unexpected {other:?}"),
            })
            .collect();
        assert_eq!(kinds, ["keyword", "activated", "triggered"]);
    }

    #[rstest]
    #[case::the_first(Place::Battlefield, 0, true)]
    #[case::the_last(Place::Battlefield, 2, true)]
    #[case::one_past_the_end(Place::Battlefield, 3, false)]
    #[case::far_past_the_end(Place::Battlefield, usize::MAX, false)]
    #[case::in_hand(Place::Hand, 0, true)]
    #[case::as_a_spell_on_the_stack(Place::Stack, 0, true)]
    #[case::after_a_zone_change_the_printed_ability_is_the_same(Place::Graveyard, 1, true)]
    #[case::a_token(Place::Token, 0, true)]
    #[case::a_token_that_ceased_still_has_what_it_put_on_the_stack(Place::CeasedToken, 0, true)]
    #[case::a_card_with_no_rules(Place::Vanilla, 0, false)]
    #[case::an_ability_on_the_stack_has_none_of_its_own(Place::AbilityOnStack, 0, false)]
    #[case::an_ability_that_resolved_is_gone(Place::ResolvedAbility, 0, false)]
    #[case::an_id_never_used(Place::Unknown, 0, false)]
    fn an_address_names_the_ability_it_was_read_with_and_nothing_once_it_is_stale(
        #[case] place: Place,
        #[case] index: usize,
        #[case] resolves: bool,
    ) {
        let (game, id) = at(place);
        let address = AbilityRef::printed(id, index);
        let read = ability(&game, address);
        assert_eq!(read.is_some(), resolves, "{place:?} {index}");
        if let Some(read) = read {
            let listed = abilities_of(&game, id);
            let same = listed
                .iter()
                .find(|(listed, _)| *listed == address)
                .is_some_and(|(_, rules)| Arc::ptr_eq(&read, rules));
            assert!(
                same,
                "{place:?} {index}: the list holds what the address reads"
            );
        }
    }

    #[rstest]
    #[case::one_keyword(Place::Battlefield, &[Keyword::Flying])]
    #[case::two_among_other_abilities(Place::Raider, &[Keyword::Flying, Keyword::Haste])]
    #[case::none_among_other_rules(Place::Hand, &[])]
    #[case::a_card_with_no_rules(Place::Vanilla, &[])]
    #[case::an_ability_on_the_stack(Place::AbilityOnStack, &[])]
    #[case::an_object_that_is_not_in_the_game(Place::Unknown, &[])]
    fn the_keyword_abilities_are_the_keywords_among_the_abilities_in_order(
        #[case] place: Place,
        #[case] expected: &[Keyword],
    ) {
        let (game, id) = at(place);
        let found = keyword_abilities(&game, id);
        assert_eq!(found, expected.iter().collect::<Vec<_>>(), "{place:?}");
    }

    /// The receivers of the reads of the field `field` in `source`, with the comments taken out and a method chain
    /// split over several lines joined. A call (`.rules()`) and a longer name are not reads.
    fn field_readers(source: &str, field: &str) -> Vec<String> {
        let code = source
            .lines()
            .map(|line| line.split("//").next().unwrap_or_default())
            .collect::<Vec<_>>()
            .join(" ");
        let code = code
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace(" .", ".")
            .replace(". ", ".");
        let name_start = |text: &str| {
            text.char_indices()
                .rev()
                .take_while(|(_, c)| c.is_alphanumeric() || *c == '_')
                .last()
                .map_or(text.len(), |(at, _)| at)
        };
        let dotted = format!(".{field}");
        code.match_indices(&dotted)
            .filter(|(at, name)| {
                let next = code[at + name.len()..].chars().next();
                next.is_none_or(|c| c != '(' && c != '_' && !c.is_alphanumeric())
            })
            .map(|(at, _)| {
                let before = &code[..at];
                let (name, call) = match before.strip_suffix("()") {
                    Some(name) => (name, "()"),
                    None => (before, ""),
                };
                format!("{}{call}", &name[name_start(name)..])
            })
            .collect()
    }

    #[rstest]
    #[case::the_rules_of_an_object("let r = object.card().rules.get(0);", "rules", &["card()"])]
    #[case::a_definition("let r = object.def.rules.iter();", "rules", &["def"])]
    #[case::a_bound_card("for r in card.rules.iter() {}", "rules", &["card"])]
    #[case::a_chain_over_several_lines(
        "object\n    .card()\n    .rules\n    .iter()",
        "rules",
        &["card()"]
    )]
    #[case::an_index("made[0].definition.rules[0]", "rules", &["definition"])]
    #[case::several_reads("a.def.rules.len() + b.card().rules.len()", "rules", &["def", "card()"])]
    #[case::the_plain_mana_abilities_of_a_card("let a = card.abilities.clone();", "abilities", &["card"])]
    #[case::the_result_of_a_call("characteristics(s, id)?.abilities.len()", "abilities", &[""])]
    #[case::the_other_field_is_not_read("object.card().rules.len()", "abilities", &[])]
    #[case::a_call_is_not_a_read("ability.rules()", "rules", &[])]
    #[case::a_builder_is_not_a_read("CardDefinition::new(n).with_rules(r)", "rules", &[])]
    #[case::a_longer_name_is_not_a_read("x.rules_of(y)", "rules", &[])]
    #[case::a_comment_is_not_code(
        "// object.card().rules.len()\nlet x = 1; // y.def.rules",
        "rules",
        &[]
    )]
    fn the_search_for_reads_of_a_cards_printed_side_finds_them_however_the_code_is_laid_out(
        #[case] source: &str,
        #[case] field: &str,
        #[case] expected: &[&str],
    ) {
        assert_eq!(field_readers(source, field), expected);
    }

    fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
        let entries = fs::read_dir(dir).unwrap_or_else(|error| panic!("{dir:?}: {error}"));
        for entry in entries {
            let path = entry
                .unwrap_or_else(|error| panic!("{dir:?}: {error}"))
                .path();
            if path.is_dir() {
                rust_files(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }

    /// The modules that read the `rules` of a card directly: the reader, and no other.
    const RULES_OWNERS: [&str; 1] = ["ability_reader.rs"];

    /// The modules that read the plain mana abilities (`abilities`) of a card directly: the reader, and the derivation of
    /// characteristics, through which every other module reads them.
    const ABILITIES_OWNERS: [&str; 2] = ["ability_reader.rs", "characteristics.rs"];

    /// The receivers of a `rules` field that is not a card's: a pending trigger, a delayed trigger and an ability on
    /// the stack each hold the one ability they are.
    const OTHER_RULES: [&str; 4] = ["self", "waiting", "delayed", "sheet"];

    /// What a card is called where its `abilities` are read; `chars.abilities` and `options.abilities` are not a card's.
    const CARDS: [&str; 4] = ["card()", "card", "def", "definition"];

    #[test]
    fn no_module_but_the_owners_reads_the_rules_or_the_plain_mana_abilities_of_a_card() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        rust_files(&src, &mut files);
        assert!(files.len() > 40, "the sources were found: {}", files.len());
        let mut offenders = Vec::new();
        for file in files {
            let relative = file.strip_prefix(&src).unwrap_or(&file);
            let owns = |owners: &[&str]| owners.iter().any(|owner| relative == Path::new(owner));
            let text =
                fs::read_to_string(&file).unwrap_or_else(|error| panic!("{file:?}: {error}"));
            if !owns(&RULES_OWNERS) {
                for receiver in field_readers(&text, "rules") {
                    if !OTHER_RULES.contains(&receiver.as_str()) {
                        offenders.push(format!(
                            "{} reads `{receiver}.rules`: read abilities through `ability_reader`",
                            relative.display()
                        ));
                    }
                }
            }
            if !owns(&ABILITIES_OWNERS) {
                for receiver in field_readers(&text, "abilities") {
                    if CARDS.contains(&receiver.as_str()) {
                        offenders.push(format!(
                            "{} reads `{receiver}.abilities`: read plain mana abilities through `characteristics`",
                            relative.display()
                        ));
                    }
                }
            }
        }
        assert!(offenders.is_empty(), "{offenders:#?}");
    }

    /// A card with cycling, flying, an activated ability and unearth: keywords that work from a hand, the battlefield
    /// and a graveyard.
    fn cycler() -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Cycler")
                .with_type(CardType::Creature)
                .with_power_toughness(1, 1)
                .with_rules(Ability::Keyword(Keyword::Cycling(Cost(Vec::new()))))
                .with_rules(Ability::Keyword(Keyword::Flying))
                .with_rules(activated())
                .with_rules(Ability::Keyword(Keyword::Unearth(Cost(Vec::new())))),
        )
    }

    #[rstest]
    #[case::in_hand(false, 1)]
    #[case::in_a_graveyard(true, 1)]
    fn the_abilities_provided_outside_the_battlefield_are_the_keywords_own_that_work_there(
        #[case] graveyard: bool,
        #[case] expected: usize,
    ) {
        let mut game = state(vec![vec![cycler()], vec![]], vec![vec![], vec![]]);
        let id = game.zone(Zone::Hand(ME))[0];
        if graveyard {
            let discarded = Event::ZoneChanged {
                object: id,
                from: Zone::Hand(ME),
                to: Zone::Graveyard(ME),
                cause: ZoneCause::Discarded,
            };
            fold(&mut game, &[discarded]);
        }
        let object = game.object(id).unwrap();
        let zone = zone_kind(object.zone());
        let reference: Vec<AbilityRef> = printed_and_provided(object)
            .into_iter()
            .filter(|(address, rules)| {
                !matches!(address.source, AbilitySource::Printed) && works_in(rules, zone)
            })
            .map(|(address, _)| address)
            .collect();
        let found: Vec<AbilityRef> = provided_here(&game, object)
            .into_iter()
            .map(|(address, _)| address)
            .collect();
        assert_eq!(found, reference);
        assert_eq!(found.len(), expected);
    }
}
