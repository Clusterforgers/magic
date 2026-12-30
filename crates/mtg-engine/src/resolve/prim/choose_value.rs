//! `Effect::ChooseValue`: a player chooses a colour, a type, a card name, a number or one of some words, and the
//! resolution remembers the choice under a name for `Pred::ChosenAs` and `Amount::ChosenAs`.

use mtg_cards::cost::CostItem;
use mtg_cards::effect::{Effect, ValueKind};
use mtg_cards::refs::Selector;
use mtg_cards::value::Amount;
use mtg_core::card::{CardType, Subtype};
use mtg_core::color::Color;
use mtg_core::ids::PlayerId;

use super::wrong_effect;
use crate::choose::values;
use crate::choose::{
    Choice, ChoiceOption, NameKinds, NameOptions, NumberOptions, OptionChooser, Optioned,
    pick_options,
};
use crate::decision::{Decision, DecisionKind};
use crate::object::Chosen;
use crate::resolve::{CHOSEN_VALUE, Cx, Next, ResolveError, Run};

/// The player `who` names (exactly one) chooses what `kind` asks for. A choice with one option is taken without a
/// question, one with none binds nothing, and a number is bounded by its two amounts (the larger of the two when they
/// are reversed).
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::ChooseValue { who, kind, bind } = effect else {
        return Err(wrong_effect("ChooseValue"));
    };
    let choosers: Vec<PlayerId> = cx
        .scope
        .players(who)?
        .into_iter()
        .filter(|player| cx.state().is_alive(*player))
        .collect();
    let player = match choosers.as_slice() {
        [] => return Ok(done(None, bind)),
        [player] => *player,
        several if r6600_by_options(kind) => return r6600_each_chooses(cx, several, kind, bind),
        _ => {
            return Err(ResolveError::Invalid(
                "a value is chosen by one player".into(),
            ));
        }
    };
    match choice(cx, player, kind, bind)? {
        Ok(chosen) => Ok(done(chosen, bind)),
        Err(decision) => Ok(Run::Ask(decision)),
    }
}

/// The value the player chose, or the question that is still to be answered.
fn choice(
    cx: &Cx<'_>,
    player: PlayerId,
    kind: &ValueKind,
    bind: &str,
) -> Result<Result<Option<Chosen>, Decision>, ResolveError> {
    if let ValueKind::Number(low, high) = kind {
        let low = u32::try_from(cx.scope.amount(low)?.max(0)).unwrap_or(u32::MAX);
        let high = u32::try_from(cx.scope.amount(high)?.max(0)).unwrap_or(u32::MAX);
        let high = high.max(low);
        let text = number_question(cx, bind, low, high);
        return Ok(number(cx, player, low, high, text)?.map(|n| Some(Chosen::Number(n))));
    }
    if let ValueKind::CardName(filter) = kind {
        return name(cx, player, filter);
    }
    if *kind == ValueKind::Colors {
        return colors(cx, player);
    }
    if let ValueKind::R111SpellDamage { caster, filter } = kind {
        return r111_spell_damage(cx, player, caster, filter);
    }
    let options = match kind {
        ValueKind::LikeChosen(name) => like_chosen(cx.scope.chosen_value(name)),
        ValueKind::R112CreatureTypeNotNoted => {
            let noted = crate::memory::r112_noted_words(cx.state(), cx.scope.source);
            values::creature_types()
                .into_iter()
                .filter(
                    |option| !matches!(option, ChoiceOption::Label(name) if noted.contains(name)),
                )
                .collect()
        }
        ValueKind::OptionsNotNoted(words) => {
            let noted = crate::memory::r112_noted_words(cx.state(), cx.scope.source);
            words
                .iter()
                .filter(|word| !noted.contains(*word))
                .map(|word| ChoiceOption::Label(word.clone()))
                .collect()
        }
        ValueKind::R113CreatureTypeOfNotNoted(of) => {
            let noted = crate::memory::r112_noted_words(cx.state(), cx.scope.source);
            // Its creature types as the game sees them now; a changeling has every one (CR 702.73).
            let (types, every) = cx
                .scope
                .objects(of)?
                .first()
                .map_or((Vec::new(), false), |object| {
                    crate::characteristics::creature_types(cx.state(), object.id)
                });
            values::creature_types()
                .into_iter()
                .filter(|option| {
                    matches!(option, ChoiceOption::Label(name)
                        if (every || types.iter().any(|kind| kind.0 == *name)) && !noted.contains(name))
                })
                .collect()
        }
        _ => options(kind),
    };
    // A spell whose creature types are all noted leaves nothing to note.
    if options.is_empty()
        && matches!(
            kind,
            ValueKind::R113CreatureTypeOfNotNoted(_) | ValueKind::OptionsNotNoted(_)
        )
    {
        return Ok(Ok(None));
    }
    let chooser = OptionChooser {
        player,
        text: question(kind),
        options: options.clone(),
    };
    Ok(match pick_options(cx, &[chooser])? {
        Optioned::Ask(decision) => Err(decision),
        Optioned::Done(taken) => Ok(taken
            .first()
            .and_then(|(_, index)| options.get(*index))
            .and_then(|option| {
                value(
                    kind,
                    option,
                    cx.scope.chosen_value(match kind {
                        ValueKind::LikeChosen(name) => name,
                        _ => "",
                    }),
                )
            })),
    })
}

/// Whether a value of this kind is one pick among fixed options, which several players can each make in one step.
fn r6600_by_options(kind: &ValueKind) -> bool {
    !matches!(
        kind,
        ValueKind::Number(..)
            | ValueKind::R112CreatureTypeNotNoted
            | ValueKind::R113CreatureTypeOfNotNoted(_)
            | ValueKind::OptionsNotNoted(_)
            | ValueKind::CardName(_)
            | ValueKind::Colors
            | ValueKind::LikeChosen(_)
            | ValueKind::R111SpellDamage { .. }
    )
}

/// Each of several players chooses one of the options, in turn order from the active player (CR 101.4); each value is
/// remembered for its player (`r6600_player_value`).
fn r6600_each_chooses(
    cx: &Cx<'_>,
    players: &[PlayerId],
    kind: &ValueKind,
    bind: &str,
) -> Result<Run, ResolveError> {
    let state = cx.state();
    let options = options(kind);
    let choosers: Vec<OptionChooser> = state
        .turn_order_from(state.turn().active())
        .into_iter()
        .filter(|player| players.contains(player))
        .map(|player| OptionChooser {
            player,
            text: question(kind),
            options: options.clone(),
        })
        .collect();
    let taken = match pick_options(cx, &choosers)? {
        Optioned::Ask(decision) => return Ok(Run::Ask(decision)),
        Optioned::Done(taken) => taken,
    };
    let bound = taken
        .into_iter()
        .filter_map(|(player, index)| {
            let chosen = value(kind, options.get(index)?, None)?;
            let json = serde_json::to_string(&chosen).ok()?;
            let name = crate::resolve::r6600_player_value(bind, player);
            Some((format!("{CHOSEN_VALUE}{name}\t{json}"), Vec::new()))
        })
        .collect();
    Ok(Run::Done {
        events: Vec::new(),
        bound,
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}

/// The step that remembers the value, if there is one.
fn done(chosen: Option<Chosen>, bind: &str) -> Run {
    let bound = chosen
        .and_then(|value| serde_json::to_string(&value).ok())
        .map(|json| (format!("{CHOSEN_VALUE}{bind}\t{json}"), Vec::new()))
        .into_iter()
        .collect();
    Run::Done {
        events: Vec::new(),
        bound,
        snapshots: Vec::new(),
        next: Next::Sibling,
    }
}

/// What the number chosen under `bind` is for, with its range: "Choose how many cards to draw, from 0 to 2.", in the
/// words of the first later step of its list that counts it; "Choose a number from 0 to 2." when none does.
fn number_question(cx: &Cx<'_>, bind: &str, low: u32, high: u32) -> String {
    let range = format!("from {low} to {high}");
    match number_use(cx, bind) {
        Some(what) => format!("Choose {what}, {range}."),
        None => format!("Choose a number {range}."),
    }
}

/// What the step that chooses a number under `bind` chooses it for: the words of the first step after it in its list
/// that counts that many ("how many cards to draw"); `None` for a step run outside the rules of what resolves.
fn number_use(cx: &Cx<'_>, bind: &str) -> Option<String> {
    let state = cx.state();
    let object = state.object(cx.resolving.object())?;
    let rules = crate::resolve::rules_of(state, object)?;
    let (effects, modes) = (rules.effects(), &object.choices().modes);
    let position = cx.resolving.position();
    if !matches!(
        crate::resolve::tree::effect_at(effects, modes, position),
        Some(Effect::ChooseValue { bind: here, .. }) if here == bind
    ) {
        return None;
    }
    let chosen = Amount::ChosenAs(bind.to_owned());
    crate::resolve::tree::later(effects, modes, position)?
        .iter()
        .find_map(|effect| counted_by(effect, &chosen))
}

/// The words of what `effect` does that many of, when `chosen` is its count: "how many cards to draw".
fn counted_by(effect: &Effect, chosen: &Amount) -> Option<String> {
    let words = match effect {
        Effect::Draw { count, .. } if count == chosen => "how many cards to draw",
        Effect::Mill { count, .. } if count == chosen => "how many cards to mill",
        Effect::Discard { count, .. } if count == chosen => "how many cards to discard",
        Effect::Sacrifice { count, .. } if count == chosen => "how many to sacrifice",
        Effect::GainLife { amount, .. } if amount == chosen => "how much life to gain",
        Effect::LoseLife { amount, .. } if amount == chosen => "how much life to lose",
        Effect::PutCounters { counter, count, .. } if count == chosen => {
            return Some(format!("how many {} counters to put", counter.name()));
        }
        Effect::RemoveCounters { counter, count, .. }
        | Effect::MoveCounters { counter, count, .. }
            if count == chosen =>
        {
            let verb = if matches!(effect, Effect::RemoveCounters { .. }) {
                "remove"
            } else {
                "move"
            };
            let kind = counter
                .as_ref()
                .map_or(String::new(), |kind| format!("{} ", kind.name()));
            return Some(format!("how many {kind}counters to {verb}"));
        }
        Effect::Pay { cost, .. } => cost.0.iter().find_map(|item| match item {
            CostItem::PayLife(amount) if amount == chosen => Some("how much life to pay"),
            CostItem::PayEnergy(amount) if amount == chosen => Some("how much energy to pay"),
            _ => None,
        })?,
        _ => return None,
    };
    Some(words.to_owned())
}

/// The number the player chose, read from the journal, or the question for it in the words `text`; a single allowed
/// number is not asked.
fn number(
    cx: &Cx<'_>,
    player: PlayerId,
    low: u32,
    high: u32,
    text: String,
) -> Result<Result<u32, Decision>, ResolveError> {
    if low == high {
        return Ok(Ok(low));
    }
    match cx.journal() {
        [] => Ok(Err(Decision {
            player,
            kind: DecisionKind::ChooseNumber(NumberOptions {
                source: cx.scope.source.id,
                min: low,
                max: Some(high),
                except: Vec::new(),
                text,
                can_cancel: false,
                cost: None,
                per_x: 0,
                x_left: Box::default(),
                secret: false,
            }),
        })),
        [(who, Choice::Number(number))] if *who == player && (low..=high).contains(number) => {
            Ok(Ok(*number))
        }
        other => Err(ResolveError::Invalid(format!(
            "{other:?} is no number from {low} to {high} chosen by {player:?}"
        ))),
    }
}

/// The card name the player gave, read from the journal, or the question for it. Any card may be named (CR 201.3), so the
/// question carries no list; naming nothing is no value. What the card must be goes
/// on to the client, and a card of the game that is not it is refused (CR 201.4a).
fn name(
    cx: &Cx<'_>,
    player: PlayerId,
    filter: &Selector,
) -> Result<Result<Option<Chosen>, Decision>, ResolveError> {
    let kinds = NameKinds::of(filter);
    match cx.journal() {
        [(who, Choice::Name(name))] if *who == player && kinds.exclude(cx.state(), name) => {
            Err(ResolveError::Invalid(format!(
                "{name} is no name {player:?} may choose here: {}",
                kinds.question()
            )))
        }
        [(who, Choice::Name(name))] if *who == player => {
            Ok(Ok((!name.is_empty()).then(|| Chosen::Name(name.clone()))))
        }
        [] => Ok(Err(Decision {
            player,
            kind: DecisionKind::ChooseName(NameOptions {
                source: cx.scope.source.id,
                text: kinds.question(),
                kinds,
                looked: Vec::new(),
            }),
        })),
        other => Err(ResolveError::Invalid(format!(
            "{other:?} is no name chosen by {player:?}"
        ))),
    }
}

/// The option that ends a choice of colours with the ones chosen so far.
const NO_MORE_COLORS: &str = "No more colors";

/// The options of the next question of a choice of colours: no more (once one is chosen, first, so the default answer
/// stops) and the colours not chosen yet.
fn color_options(chosen: &[Color]) -> Vec<ChoiceOption> {
    let stop = (!chosen.is_empty()).then(|| ChoiceOption::Label(NO_MORE_COLORS.to_owned()));
    stop.into_iter()
        .chain(
            Color::ALL
                .iter()
                .filter(|color| !chosen.contains(color))
                .copied()
                .map(ChoiceOption::Color),
        )
        .collect()
}

/// One or more colours, one question at a time: each answer adds a colour not chosen yet until the player stops or every
/// colour is chosen. The answers are read back from the journal in order.
fn colors(cx: &Cx<'_>, player: PlayerId) -> Result<Result<Option<Chosen>, Decision>, ResolveError> {
    let mut chosen: Vec<Color> = Vec::new();
    let mut answers = cx.journal().iter();
    while chosen.len() < Color::ALL.len() {
        let options = color_options(&chosen);
        let Some(answer) = answers.next() else {
            return Ok(Err(Decision {
                player,
                kind: DecisionKind::ChooseOption(crate::choose::OptionOptions {
                    can_cancel: false,
                    barred: Vec::new(),
                    source: cx.scope.source.id,
                    options,
                    text: if chosen.is_empty() {
                        "Choose a color.".to_owned()
                    } else {
                        "Choose another color, or no more.".to_owned()
                    },
                }),
            }));
        };
        match answer {
            (who, Choice::Option(index)) if *who == player => match options.get(*index) {
                Some(ChoiceOption::Color(color)) => chosen.push(*color),
                Some(ChoiceOption::Label(_)) => break,
                _ => {
                    return Err(ResolveError::Invalid(format!(
                        "{index} is no option of the choice of colors"
                    )));
                }
            },
            other => {
                return Err(ResolveError::Invalid(format!(
                    "{other:?} is no color chosen by {player:?}"
                )));
            }
        }
    }
    if answers.next().is_some() {
        return Err(ResolveError::Invalid(
            "an answer was given to a choice of colors that was not asked".into(),
        ));
    }
    Ok(Ok(Some(Chosen::Colors(chosen))))
}

/// One of the spells the players `caster` names cast this turn that the filter matches, picked by `player` and kept as
/// the damage it dealt this turn; a single spell is not asked about, and none binds nothing.
fn r111_spell_damage(
    cx: &Cx<'_>,
    player: PlayerId,
    caster: &mtg_cards::refs::Ref,
    filter: &Selector,
) -> Result<Result<Option<Chosen>, Decision>, ResolveError> {
    let spells = cx.scope.r111_spell_damages(caster, filter)?;
    let options: Vec<ChoiceOption> = spells
        .iter()
        .map(|(shot, damage)| {
            let name = cx
                .state()
                .source_object(shot.id)
                .map_or_default(|object| object.card().name.clone());
            ChoiceOption::Label(format!("{name} ({damage} damage)"))
        })
        .collect();
    let chooser = OptionChooser {
        player,
        text: "Choose one of those spells.".to_owned(),
        options,
    };
    Ok(match pick_options(cx, &[chooser])? {
        Optioned::Ask(decision) => Err(decision),
        Optioned::Done(taken) => Ok(taken
            .first()
            .and_then(|(_, index)| spells.get(*index))
            .map(|(_, damage)| Chosen::Number(*damage))),
    })
}

/// What the player chooses between.
fn options(kind: &ValueKind) -> Vec<ChoiceOption> {
    match kind {
        ValueKind::Colors => color_options(&[]),
        ValueKind::Color => Color::ALL
            .iter()
            .copied()
            .map(ChoiceOption::Color)
            .collect(),
        ValueKind::CreatureType => values::creature_types(),
        ValueKind::CardType => values::card_types(),
        ValueKind::LandType => values::land_types(),
        ValueKind::BasicLandType => values::basic_land_types(),
        ValueKind::R114PlaneswalkerType => values::r6700_planeswalker_types(),
        ValueKind::NonbasicLandType => {
            let basics = values::basic_land_types();
            values::land_types()
                .into_iter()
                .filter(|option| !basics.contains(option))
                .collect()
        }
        ValueKind::Options(words) => words.iter().cloned().map(ChoiceOption::Label).collect(),
        ValueKind::P170aSector => crate::p170a_sectors::Sector::ALL
            .iter()
            .map(|sector| ChoiceOption::Label(sector.word().to_owned()))
            .collect(),
        ValueKind::Letter => ('a'..='z')
            .map(|letter| ChoiceOption::Label(letter.to_string()))
            .collect(),
        ValueKind::CardTypeOf(kinds) => values::CARD_TYPES
            .iter()
            .filter(|kind| kinds.contains(kind))
            .map(|kind| ChoiceOption::Label(format!("{kind:?}")))
            .collect(),
        ValueKind::CreatureTypeExcept(left_out) => values::creature_types()
            .into_iter()
            .filter(
                |option| !matches!(option, ChoiceOption::Label(name) if left_out.contains(name)),
            )
            .collect(),
        ValueKind::ColorOrBasicLandType => Color::ALL
            .iter()
            .copied()
            .map(ChoiceOption::Color)
            .chain(basic_land_types())
            .collect(),
        ValueKind::CardName(_)
        | ValueKind::Number(..)
        | ValueKind::LikeChosen(_)
        | ValueKind::R112CreatureTypeNotNoted
        | ValueKind::R113CreatureTypeOfNotNoted(_)
        | ValueKind::OptionsNotNoted(_)
        | ValueKind::R111SpellDamage { .. } => Vec::new(),
    }
}

/// The five basic land types (CR 205.3i).
fn basic_land_types() -> Vec<ChoiceOption> {
    BASIC_LAND_TYPES
        .iter()
        .map(|name| ChoiceOption::Label((*name).to_owned()))
        .collect()
}

const BASIC_LAND_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// The words of the kind of `chosen` other than it: what a text change writes in place of the word it replaces.
fn like_chosen(chosen: Option<&Chosen>) -> Vec<ChoiceOption> {
    match chosen {
        Some(Chosen::Color(color)) => Color::ALL
            .iter()
            .filter(|other| *other != color)
            .copied()
            .map(ChoiceOption::Color)
            .collect(),
        Some(Chosen::LandType(kind)) => basic_land_types()
            .into_iter()
            .filter(|option| !matches!(option, ChoiceOption::Label(name) if *name == kind.0))
            .collect(),
        Some(Chosen::CreatureType(kind)) => values::creature_types()
            .into_iter()
            .filter(|option| !matches!(option, ChoiceOption::Label(name) if *name == kind.0))
            .collect(),
        _ => Vec::new(),
    }
}

/// The question in the words of a card.
fn question(kind: &ValueKind) -> String {
    match kind {
        ValueKind::Color | ValueKind::Colors => "Choose a color.".to_owned(),
        ValueKind::CreatureType => "Choose a creature type.".to_owned(),
        ValueKind::R112CreatureTypeNotNoted => {
            "Note a creature type that hasn't been noted.".to_owned()
        }
        ValueKind::R113CreatureTypeOfNotNoted(_) => {
            "Note one of its creature types that hasn't been noted.".to_owned()
        }
        ValueKind::CreatureTypeExcept(left_out) => {
            format!(
                "Choose a creature type other than {}.",
                left_out.join(" or ")
            )
        }
        ValueKind::CardType => "Choose a card type.".to_owned(),
        ValueKind::CardTypeOf(kinds) => format!(
            "Choose {}.",
            kinds
                .iter()
                .map(|kind| format!("{kind:?}").to_lowercase())
                .collect::<Vec<_>>()
                .join(" or ")
        ),
        ValueKind::LandType => "Choose a land type.".to_owned(),
        ValueKind::BasicLandType => "Choose a basic land type.".to_owned(),
        ValueKind::R114PlaneswalkerType => "Choose a planeswalker type.".to_owned(),
        ValueKind::NonbasicLandType => "Choose a nonbasic land type.".to_owned(),
        ValueKind::ColorOrBasicLandType => {
            "Choose a color word or a basic land type to replace.".to_owned()
        }
        ValueKind::LikeChosen(_) => "Choose the word to write in its place.".to_owned(),
        ValueKind::CardName(_) => "Choose a card name.".to_owned(),
        ValueKind::Options(words) => format!("Choose {}.", crate::wording::listed_or(words)),
        ValueKind::OptionsNotNoted(words) => {
            format!("Choose one that hasn't been chosen: {}.", words.join(", "))
        }
        ValueKind::Letter => "Choose a letter.".to_owned(),
        ValueKind::P170aSector => "Choose a sector: alpha, beta or gamma.".to_owned(),
        ValueKind::Number(..) => "Choose a number.".to_owned(),
        ValueKind::R111SpellDamage { .. } => "Choose one of those spells.".to_owned(),
    }
}

/// The value an option stands for.
fn value(kind: &ValueKind, option: &ChoiceOption, like: Option<&Chosen>) -> Option<Chosen> {
    match (kind, option) {
        (ValueKind::LikeChosen(_), option) => match (like?, option) {
            (Chosen::Color(_), ChoiceOption::Color(color)) => Some(Chosen::Color(*color)),
            (Chosen::LandType(_), ChoiceOption::Label(name)) => {
                Some(Chosen::LandType(Subtype(name.clone())))
            }
            (Chosen::CreatureType(_), ChoiceOption::Label(name)) => {
                Some(Chosen::CreatureType(Subtype(name.clone())))
            }
            _ => None,
        },
        (ValueKind::ColorOrBasicLandType, ChoiceOption::Color(color)) => {
            Some(Chosen::Color(*color))
        }
        (
            ValueKind::LandType
            | ValueKind::BasicLandType
            | ValueKind::NonbasicLandType
            | ValueKind::ColorOrBasicLandType,
            ChoiceOption::Label(name),
        ) => Some(Chosen::LandType(Subtype(name.clone()))),
        (ValueKind::R114PlaneswalkerType, ChoiceOption::Label(name)) => {
            Some(Chosen::R6700PlaneswalkerType(Subtype(name.clone())))
        }
        (ValueKind::Color, ChoiceOption::Color(color)) => Some(Chosen::Color(*color)),
        (
            ValueKind::CreatureType
            | ValueKind::CreatureTypeExcept(_)
            | ValueKind::R112CreatureTypeNotNoted
            | ValueKind::R113CreatureTypeOfNotNoted(_),
            ChoiceOption::Label(name),
        ) => Some(Chosen::CreatureType(Subtype(name.clone()))),
        (ValueKind::CardType | ValueKind::CardTypeOf(_), ChoiceOption::Label(name)) => {
            values::CARD_TYPES
                .into_iter()
                .find(|card_type: &CardType| format!("{card_type:?}") == *name)
                .map(Chosen::CardType)
        }
        (
            ValueKind::Options(_) | ValueKind::OptionsNotNoted(_) | ValueKind::P170aSector,
            ChoiceOption::Label(word),
        ) => Some(Chosen::Word(word.clone())),
        (ValueKind::Letter, ChoiceOption::Label(word))
            if word.len() == 1 && word.chars().all(|c| c.is_ascii_lowercase()) =>
        {
            Some(Chosen::Word(word.clone()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a chosen value is asked of exactly one player with the options its kind offers (colours, card and land types, the names of the cards in the game the filter accepts, the words of the card, a number in its bounds, asked for what counts it with its range), a choice with one option is not asked, the answer is read from the journal and remembered under the name as the value its option stands for, and an answer outside the options is refused.
    use rstest::rstest;

    use mtg_core::card::LAND_TYPES;

    use std::sync::Arc;

    use mtg_cards::CardDefinition;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::resolve::Resolving;
    use crate::resolve::Scope;
    use crate::state::GameState;
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);

    fn game() -> GameState {
        state(
            vec![vec![creature("A", 1, 1), creature("B", 1, 1)], vec![]],
            vec![vec![creature("Source", 1, 1)], vec![]],
        )
    }

    fn run_with(journal: Vec<(PlayerId, Choice)>, json: &str) -> Result<Run, ResolveError> {
        let game = game();
        let effect: Effect = serde_json::from_str(json).unwrap();
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let resolving = Resolving {
            journal,
            ..Resolving::begin(source.id())
        };
        let cx = Cx {
            scope: Scope::announcing(&game, ME, source.reference()),
            resolving: &resolving,
        };
        run(&cx, &effect)
    }

    /// The value a finished step remembers under `hue`, if it remembers one.
    fn remembered(run: Run) -> Option<Chosen> {
        let Run::Done { bound, .. } = run else {
            panic!("the step was to be done: {run:?}");
        };
        bound.first().map(|(name, targets)| {
            assert_eq!(targets.as_slice(), []);
            let json = name.strip_prefix("~value:hue\t").unwrap();
            serde_json::from_str(json).unwrap()
        })
    }

    fn kind(json: &str) -> String {
        format!(r#"{{"ChooseValue":{{"kind":{json},"as":"hue"}}}}"#)
    }

    #[rstest]
    #[case::colors(r#""Color""#, 5, "Choose a color.")]
    #[case::card_types(r#""CardType""#, 9, "Choose a card type.")]
    #[case::land_types(r#""LandType""#, 17, "Choose a land type.")]
    #[case::basic_land_types(r#""BasicLandType""#, 5, "Choose a basic land type.")]
    #[case::words(r#"{"Options":["odd","even"]}"#, 2, "Choose odd or even.")]
    #[case::e14c_named_card_types(
        r#"{"CardTypeOf":["Creature","Land"]}"#,
        2,
        "Choose creature or land."
    )]
    #[case::e14c_permanent_types(
        r#"{"CardTypeOf":["Artifact","Battle","Creature","Enchantment","Land","Planeswalker"]}"#,
        6,
        "Choose artifact or battle or creature or enchantment or land or planeswalker."
    )]
    fn the_player_is_asked_between_the_options_of_the_kind(
        #[case] json: &str,
        #[case] count: usize,
        #[case] text: &str,
    ) {
        let Run::Ask(decision) = run_with(vec![], &kind(json)).unwrap() else {
            panic!("the controller is asked");
        };
        assert_eq!(decision.player, ME);
        let DecisionKind::ChooseOption(options) = decision.kind else {
            panic!("a choice of option was expected");
        };
        assert_eq!(
            (options.options.len(), options.text.as_str()),
            (count, text)
        );
    }

    #[rstest]
    #[case::a_color(r#""Color""#, 1, Chosen::Color(Color::ALL[1]))]
    #[case::a_land_type(r#""LandType""#, 0, Chosen::LandType(Subtype(LAND_TYPES[0].to_owned())))]
    #[case::a_basic_land_type(r#""BasicLandType""#, 0, Chosen::LandType(Subtype("Plains".to_owned())))]
    #[case::a_card_type(r#""CardType""#, 2, Chosen::CardType(CardType::Creature))]
    #[case::a_word(r#"{"Options":["odd","even"]}"#, 1, Chosen::Word("even".to_owned()))]
    #[case::e14c_a_named_card_type(
        r#"{"CardTypeOf":["Creature","Land"]}"#,
        1,
        Chosen::CardType(CardType::Land)
    )]
    #[case::e14c_a_creature_type_but_wall(
        r#"{"CreatureTypeExcept":["Wall"]}"#,
        0,
        Chosen::CreatureType(Subtype(mtg_cards::compile::creature_types()[0].to_owned()))
    )]
    fn the_answer_is_remembered_as_the_value_of_its_option(
        #[case] json: &str,
        #[case] index: usize,
        #[case] expected: Chosen,
    ) {
        let journal = vec![(ME, Choice::Option(index))];
        let done = run_with(journal, &kind(json)).unwrap();
        assert_eq!(remembered(done), Some(expected));
    }

    #[rstest]
    #[case::inside(r#"{"Number":[1,5]}"#, 3, Some(Chosen::Number(3)), "from 1 to 5")]
    #[case::lowest(r#"{"Number":[0,2]}"#, 0, Some(Chosen::Number(0)), "from 0 to 2")]
    #[case::an_amount_bounds_it(
        r#"{"Number":[1,{"Sum":[2,3]}]}"#,
        3,
        Some(Chosen::Number(3)),
        "from 1 to 5"
    )]
    #[case::above(r#"{"Number":[1,5]}"#, 6, None, "from 1 to 5")]
    #[case::below(r#"{"Number":[2,5]}"#, 1, None, "from 2 to 5")]
    fn a_number_is_held_to_its_bounds(
        #[case] json: &str,
        #[case] number: u32,
        #[case] expected: Option<Chosen>,
        #[case] range: &str,
    ) {
        let asked = run_with(vec![], &kind(json)).unwrap();
        let Run::Ask(Decision {
            kind: DecisionKind::ChooseNumber(options),
            ..
        }) = asked
        else {
            panic!("a number is asked: {asked:?}");
        };
        // Nothing the source resolves counts it: the question gives the range alone.
        assert_eq!(options.text, format!("Choose a number {range}."));
        let answered = run_with(vec![(ME, Choice::Number(number))], &kind(json));
        match expected {
            Some(_) => assert_eq!(remembered(answered.unwrap()), expected),
            None => assert!(answered.is_err()),
        }
    }

    #[rstest]
    #[case::draw(
        r#"{"Draw":{"count":{"ChosenAs":"n"}}}"#,
        Some("how many cards to draw")
    )]
    #[case::mill(
        r#"{"Mill":{"count":{"ChosenAs":"n"}}}"#,
        Some("how many cards to mill")
    )]
    #[case::discard(
        r#"{"Discard":{"count":{"ChosenAs":"n"}}}"#,
        Some("how many cards to discard")
    )]
    #[case::sacrifice(
        r#"{"Sacrifice":{"filter":[{"Type":"Creature"}],"count":{"ChosenAs":"n"}}}"#,
        Some("how many to sacrifice")
    )]
    #[case::gain_life(
        r#"{"GainLife":{"amount":{"ChosenAs":"n"}}}"#,
        Some("how much life to gain")
    )]
    #[case::lose_life(
        r#"{"LoseLife":{"amount":{"ChosenAs":"n"}}}"#,
        Some("how much life to lose")
    )]
    #[case::put_counters(
        r#"{"PutCounters":{"on":"This","counter":"+1/+1","count":{"ChosenAs":"n"}}}"#,
        Some("how many +1/+1 counters to put")
    )]
    #[case::remove_counters(
        r#"{"RemoveCounters":{"from":"This","counter":"charge","count":{"ChosenAs":"n"}}}"#,
        Some("how many charge counters to remove")
    )]
    #[case::move_any_counters(
        r#"{"MoveCounters":{"from":"This","to":{"Target":0},"count":{"ChosenAs":"n"}}}"#,
        Some("how many counters to move")
    )]
    #[case::pay_life(
        r#"{"Pay":{"cost":[{"PayLife":{"ChosenAs":"n"}}]}}"#,
        Some("how much life to pay")
    )]
    #[case::another_name(r#"{"Draw":{"count":{"ChosenAs":"m"}}}"#, None)]
    #[case::a_fixed_count(r#"{"Draw":{"count":2}}"#, None)]
    #[case::another_effect(r#"{"Scry":{"count":{"ChosenAs":"n"}}}"#, None)]
    fn fm2_a_number_is_asked_for_what_counts_it(#[case] json: &str, #[case] words: Option<&str>) {
        let effect: Effect = serde_json::from_str(json).unwrap();
        let chosen = Amount::ChosenAs("n".to_owned());
        assert_eq!(counted_by(&effect, &chosen).as_deref(), words);
    }

    #[rstest]
    #[case::one_number(r#"{"Number":[4,4]}"#, Some(Chosen::Number(4)))]
    #[case::reversed_bounds_take_the_lower(r#"{"Number":[4,2]}"#, Some(Chosen::Number(4)))]
    #[case::one_word(r#"{"Options":["only"]}"#, Some(Chosen::Word("only".to_owned())))]
    fn a_choice_with_one_option_or_none_is_not_asked(
        #[case] json: &str,
        #[case] expected: Option<Chosen>,
    ) {
        let done = run_with(vec![], &kind(json)).unwrap();
        assert_eq!(remembered(done), expected);
    }

    #[rstest]
    #[case::an_index_past_the_options(vec![(ME, Choice::Option(9))])]
    #[case::another_player(vec![(PlayerId(1), Choice::Option(0))])]
    #[case::a_number_for_options(vec![(ME, Choice::Number(1))])]
    fn an_answer_outside_the_options_is_refused(#[case] journal: Vec<(PlayerId, Choice)>) {
        assert!(run_with(journal, &kind(r#""Color""#)).is_err());
    }

    #[test]
    fn several_choosers_each_choose_in_turn_order_and_nobody_chooses_nothing() {
        let each = r#"{"ChooseValue":{"who":"EachPlayer","kind":"Color","as":"hue"}}"#;
        let Run::Ask(first) = run_with(vec![], each).unwrap() else {
            panic!("the active player is asked first");
        };
        assert_eq!(first.player, ME);
        let Run::Ask(second) = run_with(vec![(ME, Choice::Option(0))], each).unwrap() else {
            panic!("the next player is asked");
        };
        assert_eq!(second.player, PlayerId(1));
        let both = vec![(ME, Choice::Option(0)), (PlayerId(1), Choice::Option(1))];
        let Run::Done { bound, .. } = run_with(both, each).unwrap() else {
            panic!("both chose");
        };
        assert_eq!(bound.len(), 2, "one value for each player");
        let numbers = r#"{"ChooseValue":{"who":"EachPlayer","kind":{"Number":[1,3]},"as":"n"}}"#;
        assert!(
            run_with(vec![], numbers).is_err(),
            "a number is chosen by one player"
        );
        let nobody = r#"{"ChooseValue":{"who":{"Target":0},"kind":"Color","as":"hue"}}"#;
        assert_eq!(remembered(run_with(vec![], nobody).unwrap()), None);
    }

    #[rstest]
    #[case::any_card(r#"{"CardName":[]}"#, "Choose a card name.", &[])]
    #[case::a_filter_without_lands(
        r#"{"CardName":[{"Not":{"Type":"Land"}}]}"#,
        "Choose a nonland card name.",
        &[CardType::Land]
    )]
    fn a_card_name_is_asked_as_text_with_no_list(
        #[case] json: &str,
        #[case] text: &str,
        #[case] isnt: &[CardType],
    ) {
        let Run::Ask(decision) = run_with(vec![], &kind(json)).unwrap() else {
            panic!("the controller is asked");
        };
        assert_eq!(decision.player, ME);
        let DecisionKind::ChooseName(options) = decision.kind else {
            panic!("a name was expected");
        };
        assert_eq!((options.text.as_str(), &*options.kinds.isnt), (text, isnt));
    }

    #[rstest]
    #[case::a_name_outside_the_game("Black Lotus", Some(Chosen::Name("Black Lotus".to_owned())))]
    #[case::a_name_in_the_game("Source", Some(Chosen::Name("Source".to_owned())))]
    #[case::no_name("", None)]
    fn the_name_given_is_remembered(#[case] given: &str, #[case] expected: Option<Chosen>) {
        let journal = vec![(ME, Choice::Name(given.to_owned()))];
        let done = run_with(journal, &kind(r#"{"CardName":[]}"#)).unwrap();
        assert_eq!(remembered(done), expected);
    }

    /// A card in an opponent's hand and one in a library, with a name and a creature type nobody else has.
    fn secret_game() -> GameState {
        let hidden = |name: &str| {
            Arc::new(
                CardDefinition::new(name)
                    .with_type(CardType::Creature)
                    .with_subtype("Zzxsubtype")
                    .with_power_toughness(1, 1),
            )
        };
        state(
            vec![vec![], vec![hidden("Zzxhand")]],
            vec![vec![creature("Source", 1, 1)], vec![]],
        )
    }

    #[rstest]
    #[case::a_card_name(r#"{"CardName":[]}"#)]
    #[case::a_creature_type(r#""CreatureType""#)]
    #[case::a_card_type(r#""CardType""#)]
    #[case::a_land_type(r#""LandType""#)]
    #[case::a_color(r#""Color""#)]
    fn a_prompt_holds_nothing_of_a_hidden_zone(#[case] json: &str) {
        let game = secret_game();
        let effect: Effect = serde_json::from_str(&kind(json)).unwrap();
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let resolving = Resolving::begin(source.id());
        let cx = Cx {
            scope: Scope::announcing(&game, ME, source.reference()),
            resolving: &resolving,
        };
        let Run::Ask(decision) = run(&cx, &effect).unwrap() else {
            panic!("the controller is asked");
        };
        let wire = serde_json::to_string(&decision).unwrap();
        assert!(!wire.contains("Zzx"), "{wire}");
    }
}
