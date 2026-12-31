//! What changes an object now, in words, each with its source as the viewer may know it (`ObjectView.modifiers`): the
//! engine's modifiers (`mtg_engine::modifiers`) worded, and identical ones from sources of one name added together.

use mtg_cards::CardDefinition;
use mtg_cards::ability::{Ability, CostChange};
use mtg_cards::effect::{Destination, Effect, branches};
use mtg_cards::modify::{Attacked, Duration};
use mtg_cards::read::duration_wording;
use mtg_cards::refs::{Pred, Ref, ZoneKind};
use mtg_cards::trigger::{Step, TriggerPattern};
use mtg_core::color::ColorSet;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::effects::Modification;
use mtg_engine::modifiers::{
    CostChangeBy, ModifierChange, ModifierSource, cost_changes_by_source, modifiers,
};
use mtg_engine::object::{GameObject, ObjectKind};
use mtg_engine::rules::{PlayerEffect, player_effect_sources};
use mtg_engine::standing::{PlaySource, lasting, plays_from_exile};
use mtg_engine::state::GameState;
use mtg_engine::triggers::effect_words;
use mtg_engine::zones::Zone;

use crate::project::{Look, Sight, given_keyword_names, type_list};
use crate::view::{LastingView, ModifierView, PlayableView, PlayerEffectSourceView};
use crate::viewer::Viewer;
use crate::wording::named;
use crate::wording_memo::{rules_words_of, written_words};

/// What one origin does, as a key of the adding up: its power and toughness change apart, so identical ones add.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Phrase {
    power: i32,
    toughness: i32,
    words: Vec<String>,
    /// Words about players, which end the phrase, and those players.
    aimed: Option<(&'static str, Vec<PlayerId>)>,
}

impl Phrase {
    /// Ends the phrase with `words` and the names of `players`; players the same words name already are added to them.
    fn aim(&mut self, words: &'static str, players: &[PlayerId]) {
        match &mut self.aimed {
            Some((said, named)) if *said == words => {
                named.extend(
                    players
                        .iter()
                        .filter(|player| !named.contains(player))
                        .copied()
                        .collect::<Vec<_>>(),
                );
            }
            // Two kinds of words about players from one origin: the first keeps the players, the second its words.
            Some(_) => self.words.push(words.to_owned()),
            None => self.aimed = Some((words, players.to_vec())),
        }
    }
}

/// The words of a restriction on attacking that ends with the names of players.
const fn cant_attack(attacked: Attacked) -> &'static str {
    match attacked {
        Attacked::Player | Attacked::Both | Attacked::Permanents => "Can't attack",
        Attacked::Planeswalkers => "Can't attack planeswalkers of",
    }
}

/// One line before identical ones are added together.
struct Line {
    phrase: Phrase,
    source: String,
    id: Option<ObjectId>,
    duration: Option<String>,
    by: Option<PlayerId>,
}

/// The modifiers of `object` as `sight` sees them, `name` being the name the viewer reads on it. An object the viewer
/// sees face down without its card loses what it does to itself and its copy effect, which would tell the card.
pub(crate) fn modifier_views(
    state: &GameState,
    sight: &Sight<'_>,
    object: &GameObject,
    look: Look,
    name: &str,
) -> Vec<ModifierView> {
    let id = object.id();
    let mut lines: Vec<Line> = Vec::new();
    for modifier in modifiers(state, id) {
        let (source, shown) = match &modifier.source {
            ModifierSource::Object(source) if *source == id => {
                if look != Look::Whole {
                    continue;
                }
                (name.to_owned(), Some(id))
            }
            ModifierSource::Object(source) => source_name(state, sight, *source),
            ModifierSource::Ring { .. } => ("The Ring".to_owned(), None),
            ModifierSource::Counters => (String::new(), None),
            ModifierSource::Game => ("An effect".to_owned(), None),
        };
        let mut phrase = Phrase {
            power: 0,
            toughness: 0,
            words: Vec::new(),
            aimed: None,
        };
        let mut counters = None;
        for change in &modifier.changes {
            match change {
                ModifierChange::Modification(modification) => {
                    add(&mut phrase, modification, name, object.owner());
                }
                ModifierChange::Copy { name: of } => {
                    if look != Look::Whole {
                        continue;
                    }
                    phrase.words.push(format!("Copy of {of}"));
                }
                ModifierChange::Counters { kind, count } => {
                    let (power, toughness) = kind.power_toughness();
                    phrase.power += power;
                    phrase.toughness += toughness;
                    if let Some(keyword) = kind.keyword() {
                        phrase.words.extend(given_keyword_names(&[keyword]));
                    }
                    counters = Some((format!("{} counter", kind.name()), *count));
                }
            }
        }
        if phrase.power == 0
            && phrase.toughness == 0
            && phrase.words.is_empty()
            && phrase.aimed.is_none()
        {
            continue;
        }
        let duration = modifier
            .duration
            .as_ref()
            .and_then(|d| duration_text(d, &source));
        if let Some((source, count)) = counters {
            // Each counter is a source of its own: "+1/+1 counter ×3".
            for _ in 0..count {
                lines.push(Line {
                    phrase: phrase.clone(),
                    source: source.clone(),
                    id: None,
                    duration: None,
                    by: None,
                });
            }
        } else {
            lines.push(Line {
                phrase,
                source,
                id: shown,
                by: whose(duration.as_deref(), modifier.controller),
                duration,
            });
        }
    }
    add_up(lines)
}

/// The name the viewer reads for the source `id`, with the id when the viewer sees it on the table.
pub(crate) fn source_name(
    state: &GameState,
    sight: &Sight<'_>,
    id: ObjectId,
) -> (String, Option<ObjectId>) {
    let Some(source) = state.object(id) else {
        return ("A card that left the game".to_owned(), None);
    };
    match sight.look(source) {
        Look::Whole => {
            let card = if source.face_down().is_some() {
                source.whole_card()
            } else {
                source.card()
            };
            (card.name.clone(), Some(id))
        }
        Look::FaceDown => ("A face-down card".to_owned(), Some(id)),
        Look::Hidden => ("A hidden card".to_owned(), None),
    }
}

/// Whose "you" or "your" a duration says, where it says one.
fn whose(duration: Option<&str>, controller: Option<PlayerId>) -> Option<PlayerId> {
    controller.filter(|_| {
        duration.is_some_and(|words| {
            words
                .split(|c: char| !c.is_alphabetic())
                .any(|word| matches!(word, "you" | "your"))
        })
    })
}

/// How long an effect lasts; "while this …" names its source, and one that lasts while its source stays or for good is no news.
fn duration_text(duration: &Duration, source: &str) -> Option<String> {
    if matches!(
        duration,
        Duration::WhileSourceOnBattlefield | Duration::Forever
    ) {
        return None;
    }
    let words = duration_wording(duration);
    Some(if words.starts_with("while ") {
        words.replace(" this", &format!(" {source}"))
    } else {
        words
    })
}

/// Identical lines added together in the order first seen: power and toughness by the count, the sources' ids listed.
fn add_up(lines: Vec<Line>) -> Vec<ModifierView> {
    let mut groups: Vec<(Line, u32, Vec<ObjectId>)> = Vec::new();
    for line in lines {
        let same = groups.iter_mut().find(|(seen, ..)| {
            seen.phrase == line.phrase
                && seen.source == line.source
                && seen.duration == line.duration
                && seen.by == line.by
        });
        if let Some((_, count, ids)) = same {
            *count += 1;
            ids.extend(line.id.filter(|id| !ids.contains(id)));
        } else {
            let ids = line.id.into_iter().collect();
            groups.push((line, 1, ids));
        }
    }
    groups
        .into_iter()
        .map(|(line, count, sources)| {
            let factor = i32::try_from(count).unwrap_or(i32::MAX);
            let mut parts = Vec::new();
            if line.phrase.power != 0 || line.phrase.toughness != 0 {
                parts.push(format!(
                    "{}/{}",
                    signed(line.phrase.power.saturating_mul(factor)),
                    signed(line.phrase.toughness.saturating_mul(factor))
                ));
            }
            parts.extend(line.phrase.words);
            let mut players = Vec::new();
            if let Some((words, aimed)) = line.phrase.aimed {
                parts.push(words.to_owned());
                players = aimed;
            }
            ModifierView {
                effect: parts.join(", "),
                players,
                source: line.source,
                sources,
                count,
                duration: line.duration,
                by: line.by,
            }
        })
        .collect()
}

/// What changes the cost the owner of `object` pays for it now, each change with its source (`ObjectView.modifiers`):
/// the increases and reductions of cost modifiers and the colors a rule draws anew. Only for a card the viewer sees
/// whole in a hand or a command zone, where it waits to be cast, and for a spell on the stack while it is paid for; `name` is the name the viewer reads on it.
pub(crate) fn cost_views(
    state: &GameState,
    sight: &Sight<'_>,
    object: &GameObject,
    look: Look,
    name: &str,
) -> Vec<ModifierView> {
    let priced = matches!(
        object.zone(),
        Zone::Hand(_) | Zone::Command(_) | Zone::Stack
    );
    if look != Look::Whole || !priced || object.kind() != ObjectKind::Card {
        return Vec::new();
    }
    let Some(printed) = object.card().mana_cost.as_ref() else {
        return Vec::new();
    };
    let owner = if object.zone() == Zone::Stack {
        object.controller()
    } else {
        object.owner()
    };
    let named = |source: ObjectId| {
        if source == object.id() {
            (name.to_owned(), Some(source))
        } else {
            source_name(state, sight, source)
        }
    };
    let mut out: Vec<ModifierView> = cost_changes_by_source(state, owner, object.id())
        .into_iter()
        .map(|change| {
            let (source, id) = named(change.source.id);
            sourced(cost_words(&change), source, id)
        })
        .collect();
    let now = mtg_engine::cost_colors::redrawn(state, owner, printed);
    if now != *printed {
        let by = player_effect_sources(state, owner)
            .into_iter()
            .find(|(effect, ..)| matches!(effect, PlayerEffect::CostColorsDrawn(_)));
        let (source, id) = by.map_or_else(
            || ("An effect".to_owned(), None),
            |(_, source, _)| named(source.id),
        );
        out.push(sourced(format!("Costs {now} this round"), source, id));
    }
    out
}

/// The effects on `player` an object brings, each with that object as the viewer may know it (`PlayerView.sources`).
pub(crate) fn player_effect_views(
    state: &GameState,
    viewer: Viewer,
    player: PlayerId,
) -> Vec<PlayerEffectSourceView> {
    let found = player_effect_sources(state, player);
    if found.is_empty() {
        return Vec::new();
    }
    let sight = Sight::new(state, viewer);
    found
        .into_iter()
        .map(|(effect, source, lasts)| {
            let (name, id) = source_name(state, &sight, source.id);
            let duration = lasts
                .as_ref()
                .and_then(|(duration, _)| duration_text(duration, &name));
            PlayerEffectSourceView {
                effect,
                source: name,
                id,
                by: whose(duration.as_deref(), lasts.map(|(_, by)| by)),
                duration,
            }
        })
        .collect()
}

/// Who may play the card `object` in exile (`ObjectView.playable`). A permission that judges the card tells something of
/// it, so of a card the viewer sees face down only the others are listed.
pub(crate) fn playable_views(
    state: &GameState,
    sight: &Sight<'_>,
    object: &GameObject,
    look: Look,
) -> Vec<PlayableView> {
    plays_from_exile(state, object.id())
        .into_iter()
        .filter(|play| look == Look::Whole || !play.judged)
        .map(|play| {
            let (source, id) = match play.source {
                PlaySource::Object(id) => source_name(state, sight, id),
                PlaySource::Foretold => ("Foretold".to_owned(), None),
                PlaySource::Plotted => ("Plotted".to_owned(), None),
                PlaySource::Adventure => ("Adventure".to_owned(), None),
            };
            let duration = play
                .duration
                .as_ref()
                .and_then(|duration| duration_text(duration, &source));
            let by = play.controller;
            PlayableView {
                player: play.player,
                source,
                id,
                by: whose(duration.as_deref(), by),
                duration,
                free: play.free,
            }
        })
        .collect()
}

/// The words of a delayed trigger: the sentence of `card` that sets it up, else what the card writer says of it, with "the
/// next" step where it triggers `once`; `about` is how many objects it names.
pub fn delayed_words(
    ability: &Ability,
    card: Option<&CardDefinition>,
    once: bool,
    about: usize,
) -> Option<String> {
    if let Some(sentence) = card.and_then(|card| card.printed_later(ability.effects())) {
        return Some(sentence.to_owned());
    }
    let of_its_kind = |text: String| match ability {
        Ability::Triggered {
            when: TriggerPattern::StepBegins { .. },
            ..
        } if once => next_step(&text),
        _ if once => next_event(text),
        _ => text,
    };
    rules_words_of(ability)
        .map(of_its_kind)
        .or_else(|| keyword_later(ability))
        .or_else(|| fate_words(ability, about))
        .or_else(|| mtg_cards::read::plain_trigger(ability, "this permanent").map(of_its_kind))
}

/// The delayed trigger a keyword of its own sets up, in the words of the keyword's reminder: warp (CR 702.185a),
/// decayed and earthbend (CR 701.65a).
fn keyword_later(ability: &Ability) -> Option<String> {
    let Ability::Triggered { when, effects, .. } = ability else {
        return None;
    };
    match (when, effects.as_slice()) {
        (
            TriggerPattern::StepBegins {
                step: Step::End, ..
            },
            [
                Effect::Exile {
                    what: Ref::Bound(name),
                    ..
                },
                ..,
            ],
        ) if name == "warped" => Some(
            "Exile this permanent at the beginning of the next end step, then you may cast it from exile on a later turn."
                .to_owned(),
        ),
        // Decayed (CR 702.147a) and "sacrifice it at the beginning of the next cleanup step" of a card with flash.
        (
            TriggerPattern::StepBegins {
                step: step @ (Step::EndCombat | Step::Cleanup),
                ..
            },
            [
                Effect::Sacrifice {
                    who: Ref::ControllerOf(of),
                    filter,
                    ..
                },
            ],
        ) if matches!(filter.0.as_slice(), [Pred::Is(what)] if *what == **of) => Some(
            if *step == Step::EndCombat {
                "At end of combat, sacrifice this permanent."
            } else {
                "At the beginning of the next cleanup step, sacrifice this permanent."
            }
            .to_owned(),
        ),
        (
            TriggerPattern::AnyOf(ways),
            [
                Effect::Move {
                    what: Ref::Triggering,
                    to:
                        Destination::Battlefield {
                            tapped: true,
                            under: Some(Ref::You),
                            ..
                        },
                    ..
                },
            ],
        ) if matches!(ways.as_slice(), [died, exiled]
            if leaves_for(died, ZoneKind::Graveyard) && leaves_for(exiled, ZoneKind::Exile)) =>
        {
            Some(
                "When that permanent dies or is exiled, return it to the battlefield tapped under your control."
                    .to_owned(),
            )
        }
        _ => None,
    }
}

/// Whether the event is something leaving the battlefield for `zone`.
fn leaves_for(when: &TriggerPattern, zone: ZoneKind) -> bool {
    matches!(when, TriggerPattern::ZoneChange { from: Some(ZoneKind::Battlefield), to: Some(to), .. } if *to == zone)
}

/// "Whenever you cast an instant spell, ..." as a trigger that waits for one alone: "When you next cast an instant spell".
fn next_event(text: String) -> String {
    match text.strip_prefix("Whenever you cast ") {
        Some(rest) => format!("When you next cast {rest}"),
        None => match text.strip_prefix("Whenever ") {
            Some(rest) => format!("When {rest}"),
            None => text,
        },
    }
}

/// "At the beginning of each upkeep, ..." as a trigger that waits for one step alone: "At the beginning of the next upkeep".
fn next_step(text: &str) -> String {
    let (event, rest) = text.split_at(text.find(", ").unwrap_or(text.len()));
    let event = if event.contains("next ") {
        event.to_owned()
    } else if event.contains(" of each ") {
        event.replacen(" of each ", " of the next ", 1)
    } else if event.contains(" of your ") {
        event.replacen(" of your ", " of your next ", 1)
    } else {
        event.replacen("'s ", "'s next ", 1)
    };
    format!("{event}{rest}")
}

/// What a delayed trigger does to the `about` objects it names, where the card writer has no words for "that creature"
/// apart from the spell that named it: "At the beginning of the next end step, sacrifice it."
fn fate_words(ability: &Ability, about: usize) -> Option<String> {
    let Ability::Triggered {
        when: TriggerPattern::StepBegins { step, whose },
        intervening_if: None,
        effects,
        ..
    } = ability
    else {
        return None;
    };
    let [effect] = effects.as_slice() else {
        return None;
    };
    let next = match whose {
        Ref::EachPlayer => "At the beginning of the next",
        Ref::You => "At the beginning of your next",
        _ => return None,
    };
    let when = match step {
        Step::Untap => format!("{next} untap step"),
        Step::Upkeep => format!("{next} upkeep"),
        Step::End => format!("{next} end step"),
        Step::EndCombat => "At end of combat".to_string(),
        _ => return None,
    };
    let what = match about {
        0 => return None,
        1 => "it",
        _ => "them",
    };
    let fate = match effect {
        Effect::Sacrifice {
            who: Ref::You,
            filter,
            ..
        } if filter
            .0
            .iter()
            .any(|pred| matches!(pred, Pred::Is(Ref::Bound(_)))) =>
        {
            format!("sacrifice {what}")
        }
        Effect::Destroy {
            what: Ref::Bound(_),
            ..
        } => format!("destroy {what}"),
        Effect::Exile {
            what: Ref::Bound(_),
            duration: None,
            ..
        } => format!("exile {what}"),
        Effect::Move {
            what: Ref::Bound(_),
            to: Destination::Hand,
            ..
        } => format!("return {what} to its owner's hand"),
        Effect::Move {
            what: Ref::Bound(_),
            to: Destination::Battlefield { .. },
            ..
        } => format!("return {what} to the battlefield"),
        _ => return None,
    };
    Some(format!("{when}, {fate}."))
}

/// What the rules the card `id` set for a while do, in its words: the sentences of its one ability that sets any, else the
/// whole of that ability; nothing for a card with two such abilities.
fn rule_words(state: &GameState, id: ObjectId, name: &str) -> Option<String> {
    let card = state.source_object(id)?.card();
    let mut setting = card
        .rules
        .iter()
        .map(|rules| (rules, rule_effects(rules.effects())))
        .filter(|(_, effects)| !effects.is_empty());
    let (rules, effects) = setting.next()?;
    if setting.next().is_some() {
        return None;
    }
    rules_words_of(&Ability::Spell {
        targets: Vec::new(),
        effects,
    })
    .or_else(|| Some(effect_words(rules, name, Some(card))).filter(|text| !text.is_empty()))
}

/// The effects among `effects`, at any depth, that change a rule for a while.
fn rule_effects(effects: &[Effect]) -> Vec<Effect> {
    effects
        .iter()
        .flat_map(|effect| match effect {
            Effect::Rule { .. } | Effect::Shield { .. } => vec![effect.clone()],
            _ => branches(effect)
                .into_iter()
                .flat_map(rule_effects)
                .collect(),
        })
        .collect()
}

/// What waits or lasts without a permanent that shows it (`TableView.lasting`).
pub(crate) fn lasting_views(state: &GameState, viewer: Viewer) -> Vec<LastingView> {
    let found = lasting(state);
    if found.is_empty() {
        return Vec::new();
    }
    let sight = Sight::new(state, viewer);
    found
        .into_iter()
        .map(|entry| {
            let (source, id) = source_name(state, &sight, entry.source);
            let named_source = id.is_some()
                && state
                    .object(entry.source)
                    .is_some_and(|object| sight.look(object) == Look::Whole);
            LastingView {
                duration: entry
                    .duration
                    .as_ref()
                    .and_then(|duration| duration_text(duration, &source)),
                text: match entry.ability {
                    _ if !named_source => None,
                    Some(ability) => {
                        let card = state.source_object(entry.source).map(GameObject::card);
                        delayed_words(ability, card, entry.once, entry.about.len())
                    }
                    None => rule_words(state, entry.source, &source),
                }
                .map(|text| named(&text, &source)),
                source,
                id,
                controller: entry.controller,
                waits: entry.ability.is_some(),
                players: entry.players,
                about: entry
                    .about
                    .into_iter()
                    .filter(|id| {
                        state
                            .object(*id)
                            .is_some_and(|object| sight.look(object) != Look::Hidden)
                    })
                    .collect(),
            }
        })
        .collect()
}

/// One line of the preview from `source` alone, lasting as long as it does.
fn sourced(effect: String, source: String, id: Option<ObjectId>) -> ModifierView {
    ModifierView {
        effect,
        players: Vec::new(),
        source,
        sources: id.into_iter().collect(),
        count: 1,
        duration: None,
        by: None,
    }
}

/// A cost change in words: "Costs {1} less", "Costs {2} more", "Costs {1} and 2 life more".
fn cost_words(change: &CostChangeBy) -> String {
    let mana = (!change.mana.symbols().is_empty()).then(|| change.mana.to_string());
    let life = (change.life > 0).then(|| format!("{} life", change.life));
    let what = [mana, life]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" and ");
    match change.change {
        CostChange::Increase => format!("Costs {what} more"),
        CostChange::Reduce => format!("Costs {what} less"),
        CostChange::ReduceColored => format!("Costs {what} less (colored mana only)"),
        CostChange::R122ReduceOrGeneric => format!("Costs {what} (or that much generic mana) less"),
    }
}

/// A number with its sign: "+2", "-1", "+0".
fn signed(value: i32) -> String {
    if value < 0 {
        value.to_string()
    } else {
        format!("+{value}")
    }
}

/// The colours of a set in words, "colorless" for none.
fn colors(set: ColorSet) -> String {
    let words: Vec<String> = set.iter().map(|color| format!("{color:?}")).collect();
    if words.is_empty() {
        "colorless".to_owned()
    } else {
        words.join(" and ")
    }
}

/// Adds what one modification does to the phrase; `host` is the name of the object for `~` in a granted
/// ability and `owner` its owner.
#[allow(clippy::too_many_lines)]
fn add(phrase: &mut Phrase, modification: &Modification, host: &str, owner: PlayerId) {
    let words = match modification {
        Modification::ModifyPowerToughness { power, toughness } => {
            phrase.power += power;
            phrase.toughness += toughness;
            return;
        }
        Modification::SetPowerToughness { power, toughness } => {
            format!("Base power and toughness {power}/{toughness}")
        }
        Modification::SetPower(power) => format!("Base power {power}"),
        Modification::SetToughness(toughness) => format!("Base toughness {toughness}"),
        Modification::SwitchPowerToughness => "Power and toughness switched".to_owned(),
        Modification::AddKeyword(keyword) => {
            phrase
                .words
                .extend(given_keyword_names(std::slice::from_ref(keyword)));
            return;
        }
        Modification::AddKeywords(keywords) => {
            phrase.words.extend(given_keyword_names(keywords));
            return;
        }
        Modification::RemoveKeyword(keyword) | Modification::LockKeyword(keyword) => {
            format!("Loses {}", keyword.shown_name())
        }
        Modification::RemoveKeywordKind(kind) => format!("Loses all {kind:?}"),
        Modification::GrantAbility(ability) => written_words(ability).map_or_else(
            || "Gains an ability".to_owned(),
            |text| format!("Gains \u{201c}{}\u{201d}", named(&text, host)),
        ),
        Modification::GainAbilities(_) => "Gains the abilities of other cards".to_owned(),
        Modification::R114StickerAbilities(_) => {
            "Has the abilities of ability stickers on other objects".to_owned()
        }
        Modification::GrantText(text) => text.clone(),
        Modification::LoseAbilities => "Loses all abilities".to_owned(),
        Modification::LoseAbilitiesExceptMana => {
            "Loses all abilities but mana abilities".to_owned()
        }
        Modification::LoseAbility(_) => "Loses an ability".to_owned(),
        Modification::SetController(_) => "Control changed".to_owned(),
        Modification::ChangeText { from, to } => format!("Text changed: {from:?} to {to:?}"),
        Modification::R612ExchangeTextBoxes => "Text box exchanged".to_owned(),
        Modification::R612TextBoxOf(_) => "Has the text box of another creature".to_owned(),
        Modification::AddType(card_type) => format!("Is also {card_type:?}"),
        Modification::RemoveType(card_type) => format!("Is not {card_type:?}"),
        Modification::SetTypes(types) => {
            let names: Vec<String> = type_list(*types).iter().map(|t| format!("{t:?}")).collect();
            format!("Is {}", names.join(" "))
        }
        Modification::AddSupertype(supertype) => format!("Is {supertype:?}"),
        Modification::RemoveSupertype(supertype) => format!("Is not {supertype:?}"),
        Modification::AddSubtype(subtype) => format!("Is also {}", subtype.0),
        Modification::R2051RemoveSubtype(subtype) => format!("Is not {}", subtype.0),
        Modification::SetCreatureTypes(subtypes)
        | Modification::Cle2SetArtifactTypes(subtypes)
        | Modification::SetLandTypes(subtypes) => {
            let names: Vec<&str> = subtypes.iter().map(|s| s.0.as_str()).collect();
            format!("Is {}", names.join(" "))
        }
        Modification::AddAllCreatureTypes => "Is every creature type".to_owned(),
        Modification::SetColors(set) => format!("Is {}", colors(*set)),
        Modification::AddColors(set) => format!("Is also {}", colors(*set)),
        Modification::AddNameWords(words) | Modification::Ce6AddNameWords { words, .. } => {
            format!("Name adds \u{201c}{words}\u{201d}")
        }
        Modification::SetName(name) => format!("Named {name}"),
        Modification::R2013AllCreatureNames => {
            "Has every nonlegendary creature card's name".to_owned()
        }
        Modification::CantAttack => "Can't attack".to_owned(),
        Modification::CantBlock => "Can't block".to_owned(),
        Modification::DoesntUntap => "Doesn't untap".to_owned(),
        Modification::R6700KeepsLastLoyalty => "Keeps its last loyalty counter".to_owned(),
        Modification::CantBeTurnedFaceUp => "Can't be turned face up".to_owned(),
        Modification::R119CantBeBeamedUp => "Can't be beamed up".to_owned(),
        Modification::R1012ControlKept => "Can't come under another player's control".to_owned(),
        Modification::R3034CantBeEnchanted => "Can't be enchanted".to_owned(),
        Modification::CantBeBlocked => "Can't be blocked".to_owned(),
        Modification::CantBeBlockedBy { .. } | Modification::CantBeBlockedUnlessAttackingOwner => {
            "Can't be blocked by some creatures".to_owned()
        }
        Modification::CanBlockOnly { .. } => "Can block only some creatures".to_owned(),
        Modification::MinBlockers(count) => format!("Can't be blocked except by {count} or more"),
        Modification::MaxBlockers(count) => format!("Can't be blocked by more than {count}"),
        Modification::BlockedByAll => "Must be blocked by every creature able".to_owned(),
        Modification::BlocksAdditional(count) => format!("Can block {count} more"),
        Modification::CantAttackYou { you, attacked } => {
            phrase.aim(cant_attack(*attacked), &[*you]);
            return;
        }
        Modification::CantAttackOwner { attacked } => {
            phrase.aim(cant_attack(*attacked), &[owner]);
            return;
        }
        Modification::R6601CantAttackPlayers { players } => {
            phrase.aim("Can't attack", players);
            return;
        }
        Modification::Goaded { by } => {
            phrase.aim("Goaded by", &[*by]);
            return;
        }
    };
    if !phrase.words.contains(&words) {
        phrase.words.push(words);
    }
}
