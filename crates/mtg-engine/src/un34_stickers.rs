//! Stickers (CR 123): the sticker sheets a seat brings, three of them chosen at random as the game begins; putting a
//! sticker on a permanent or card its player owns for the sticker's ticket cost; and the stickers each card has, which
//! stay on it in every zone. While it is on the battlefield each sticker's change applies as a continuous effect
//! derived with the layers (a name sticker in layer 3, at the place in the name its player chose, an ability sticker in layer 6, a power/toughness sticker in
//! layer 7b), timestamped when the sticker was put on or the permanent entered, whichever is later.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::{Ability, Sticker, StickerKind};
use mtg_cards::value::CounterKind;
use mtg_core::ids::{EffectId, ObjectId, PlayerId};

use crate::effects::{ContinuousEffect, Modification, Selector};
use crate::error::EngineError;
use crate::events::Event;
use crate::fold::invalid;
use crate::object::ObjectRef;
use crate::state::GameState;

/// The name under which a resolution keeps the unique vowels of the last name sticker it put on (`Amount::StickerVowels`).
pub(crate) const VOWELS: &str = "~sticker-vowels";

/// The number a trigger on putting a sticker on carries as its amount for the sticker's kind
/// (`Condition::TriggeringSticker`).
pub(crate) const fn kind_code(kind: StickerKind) -> u32 {
    match kind {
        StickerKind::Name => 1,
        StickerKind::Ability => 2,
        StickerKind::PowerToughness => 3,
        StickerKind::Art => 4,
    }
}

/// How many sticker sheets a seat plays with (CR 123).
pub const SHEETS_IN_PLAY: usize = 3;

/// The kind of counter a ticket is (`{TK}`).
pub(crate) fn ticket() -> CounterKind {
    CounterKind::Other("ticket".to_owned())
}

/// One sticker of a sheet a seat plays with: the sheet (an index into the sheets the seat brought) and the sticker
/// (an index among the stickers of that sheet).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct StickerAt {
    /// The seat whose sheet it is.
    pub player: PlayerId,
    /// The sheet, in the order the seat brought its sheets.
    pub sheet: usize,
    /// The sticker, in the order the sheet lists them.
    pub sticker: usize,
}

/// The stickers of a game: the sheets each seat brought, the ones it plays with, the stickers used and the stickers
/// on each permanent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stickers {
    pub(crate) brought: BTreeMap<PlayerId, Vec<Arc<CardDefinition>>>,
    pub(crate) chosen: BTreeMap<PlayerId, Vec<usize>>,
    pub(crate) used: BTreeSet<StickerAt>,
    pub(crate) on: BTreeMap<ObjectId, Vec<StickerAt>>,
    pub(crate) put_at: BTreeMap<StickerAt, u64>,
    /// After how many words of the name a name sticker was put, when it was not put before them all (CR 123.6b).
    pub(crate) ce6_after: BTreeMap<StickerAt, u32>,
}

impl Hash for Stickers {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for (player, sheets) in &self.brought {
            player.hash(state);
            for sheet in sheets {
                sheet.name.hash(state);
            }
        }
        self.chosen.hash(state);
        self.used.hash(state);
        self.on.hash(state);
        self.put_at.hash(state);
        self.ce6_after.hash(state);
    }
}

impl Stickers {
    /// Whether no seat brought a sticker sheet.
    pub fn is_empty(&self) -> bool {
        self.brought.values().all(Vec::is_empty)
    }

    /// The sheets a seat brings (setup): with no more than three it plays with all of them at once, else the opening
    /// chooses three at random (`choices`), and a game that skips the opening plays with the first three.
    pub(crate) fn bring(&mut self, player: PlayerId, sheets: Vec<Arc<CardDefinition>>) {
        if sheets.is_empty() {
            return;
        }
        self.chosen
            .insert(player, (0..sheets.len().min(SHEETS_IN_PLAY)).collect());
        self.brought.insert(player, sheets);
    }
}

/// Whether the object, as the reference names it, has a sticker on it, of the kind when one is given; a card keeps its
/// stickers in every zone, and an object that has changed zones since the reference is another object.
pub(crate) fn has_sticker(
    state: &GameState,
    reference: ObjectRef,
    kind: Option<StickerKind>,
) -> bool {
    stickers_of_kind(state, reference, kind) > 0
}

/// The ability stickers on the objects, each with its ability, in the order named and put on; none on an object a
/// reference no longer names (`Modification::R114StickerAbilitiesOf`).
pub(crate) fn r114_ability_stickers_on(
    state: &GameState,
    objects: &[ObjectRef],
) -> Vec<crate::effects::R114StickerGiven> {
    let mut found: Vec<crate::effects::R114StickerGiven> = Vec::new();
    for reference in objects {
        if state
            .object(reference.id)
            .is_none_or(|object| object.counter() != reference.counter)
        {
            continue;
        }
        for at in state.stickers_on(reference.id) {
            if let Some(Sticker::Ability { ability, .. }) = state.sticker(*at)
                && !found.iter().any(|given| given.at == *at)
            {
                found.push(crate::effects::R114StickerGiven {
                    at: *at,
                    body: Arc::new((**ability).clone()),
                });
            }
        }
    }
    found
}

/// The abilities of the ability stickers the seats brought, as the rules of one definition; none without one.
pub(crate) fn ability_sticker_rules(stickers: &Stickers) -> Option<CardDefinition> {
    let abilities: Vec<Ability> = stickers
        .brought
        .values()
        .flatten()
        .flat_map(|sheet| stickers_of(sheet))
        .filter_map(|sticker| match sticker {
            Sticker::Ability { ability, .. } => Some((**ability).clone()),
            _ => None,
        })
        .collect();
    (!abilities.is_empty()).then(|| {
        abilities
            .into_iter()
            .fold(CardDefinition::new("stickers"), CardDefinition::with_rules)
    })
}

/// The object the sticker is on, if it has been put on one.
pub(crate) fn r114_sticker_holder(state: &GameState, at: StickerAt) -> Option<ObjectId> {
    state
        .un34
        .on
        .iter()
        .find(|(_, stickers)| stickers.contains(&at))
        .map(|(id, _)| *id)
}

/// How many stickers are on the object, of the kind when one is given; none on an object the reference no longer names.
pub(crate) fn stickers_of_kind(
    state: &GameState,
    reference: ObjectRef,
    kind: Option<StickerKind>,
) -> u32 {
    if state.un34.on.is_empty()
        || state
            .object(reference.id)
            .is_none_or(|object| object.counter() != reference.counter)
    {
        return 0;
    }
    let count = state
        .stickers_on(reference.id)
        .iter()
        .filter_map(|at| state.sticker(*at))
        .filter(|sticker| kind.is_none_or(|kind| sticker.kind() == kind))
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// The words of the name stickers on the object, as the reference names it; none on an object it no longer names.
pub(crate) fn name_words(state: &GameState, reference: ObjectRef) -> Vec<&str> {
    if state
        .object(reference.id)
        .is_none_or(|object| object.counter() != reference.counter)
    {
        return Vec::new();
    }
    state
        .stickers_on(reference.id)
        .iter()
        .filter_map(|at| match state.sticker(*at) {
            Some(Sticker::Name { words, .. }) => Some(words.as_str()),
            _ => None,
        })
        .collect()
}

/// The total power or toughness of the power and toughness stickers on the object, as the reference names it.
pub(crate) fn sticker_stats(
    state: &GameState,
    reference: ObjectRef,
    stat: mtg_cards::value::StatKind,
) -> i64 {
    if state
        .object(reference.id)
        .is_none_or(|object| object.counter() != reference.counter)
    {
        return 0;
    }
    state
        .stickers_on(reference.id)
        .iter()
        .filter_map(|at| match state.sticker(*at) {
            Some(Sticker::PowerToughness {
                power, toughness, ..
            }) => match stat {
                mtg_cards::value::StatKind::Power => Some(i64::from(*power)),
                mtg_cards::value::StatKind::Toughness => Some(i64::from(*toughness)),
                _ => None,
            },
            _ => None,
        })
        .sum()
}

/// The stickers a sheet lists, in order.
pub fn stickers_of(sheet: &CardDefinition) -> impl Iterator<Item = &Sticker> {
    sheet.rules.iter().filter_map(|rule| match &**rule {
        Ability::Sticker(sticker) => Some(sticker),
        _ => None,
    })
}

impl GameState {
    /// The sticker sheets the player plays with, as indexes into the sheets they brought, with the sheets.
    pub fn sticker_sheets(&self, player: PlayerId) -> Vec<(usize, &Arc<CardDefinition>)> {
        let Some(brought) = self.un34.brought.get(&player) else {
            return Vec::new();
        };
        self.un34.chosen.get(&player).map_or_default(|chosen| {
            chosen
                .iter()
                .filter_map(|at| brought.get(*at).map(|sheet| (*at, sheet)))
                .collect()
        })
    }

    /// The sticker at `at`, if the seat brought it.
    pub fn sticker(&self, at: StickerAt) -> Option<&Sticker> {
        let sheet = self.un34.brought.get(&at.player)?.get(at.sheet)?;
        stickers_of(sheet).nth(at.sticker)
    }

    /// Whether the sticker has been put on a permanent; each is used once.
    pub fn sticker_used(&self, at: StickerAt) -> bool {
        self.un34.used.contains(&at)
    }

    /// The stickers on the permanent, in the order they were put on.
    pub fn stickers_on(&self, id: ObjectId) -> &[StickerAt] {
        self.un34.on.get(&id).map_or(&[], Vec::as_slice)
    }

    /// The object's name as the game sees it: the printed name with the words of its name stickers before it
    /// (`Characteristics::name_words`, layer 3).
    pub fn name_of(&self, id: ObjectId) -> Option<String> {
        let object = self.object(id)?;
        let printed = &object.card().name;
        // A permanent's name stickers and set name are in its layers; a card elsewhere has none unless stickered.
        if object.zone() == crate::zones::Zone::Battlefield
            && let Some(held) = self.layers().get(id)
        {
            return Some(held.chars.name_for(printed));
        }
        if self.un34.on.is_empty() {
            return Some(printed.clone());
        }
        Some(
            crate::characteristics::seen_as(self, id)
                .map_or_else(|| printed.clone(), |(chars, _)| chars.name_for(printed)),
        )
    }
}

/// A printed name with the words name stickers gave it, each put after as many words of the name it found as `after`
/// says, before them all by default (CR 123.6b).
pub fn name_with(words: &[String], after: &[u32], printed: &str) -> String {
    let mut parts: Vec<&str> = printed.split(' ').collect();
    for (at, added) in words.iter().enumerate() {
        let after = after.get(at).map_or(0, |after| *after as usize);
        let place = after.min(parts.len());
        parts.splice(place..place, added.split(' '));
    }
    parts.join(" ")
}

/// The name the object would have with the words put after each number of its words, from none to all.
pub(crate) fn ce6_places(state: &GameState, on: ObjectId, words: &str) -> Vec<String> {
    ce7_places_in(&state.name_of(on).unwrap_or_default(), words)
}

/// `name` with the words put after each number of its words, from none to all.
pub(crate) fn ce7_places_in(name: &str, words: &str) -> Vec<String> {
    let count = u32::try_from(name.split(' ').count()).unwrap_or(0);
    let added = [words.to_owned()];
    (0..=count)
        .map(|after| name_with(&added, &[after], name))
        .collect()
}

/// The unused stickers of the sheets the player plays with, whatever their ticket cost.
pub(crate) fn r114_unused(state: &GameState, player: PlayerId) -> Vec<(StickerAt, &Sticker)> {
    state
        .sticker_sheets(player)
        .into_iter()
        .flat_map(|(sheet, card)| {
            stickers_of(card).enumerate().map(move |(sticker, found)| {
                (
                    StickerAt {
                        player,
                        sheet,
                        sticker,
                    },
                    found,
                )
            })
        })
        .filter(|(at, _)| !state.sticker_used(*at))
        .collect()
}

/// The words of a sticker, as the table sees it beside its sheet: the name words, the ability or the power and
/// toughness, and its ticket cost.
pub fn sticker_text(sticker: &Sticker) -> String {
    let what = match sticker {
        Sticker::Name { words, .. } => format!("\u{201c}{words}\u{201d}"),
        Sticker::Ability { ability, .. }
            if mtg_cards::compile::sticker_keywords(ability).len() > 1 =>
        {
            // A run of keywords is written as the sheet prints it ("Vigilance, reach").
            let words: Option<Vec<String>> = mtg_cards::compile::sticker_keywords(ability)
                .into_iter()
                .map(mtg_cards::compile::keyword_text)
                .collect();
            words.map_or_else(
                || "an ability".to_owned(),
                |words| capitalized(&words.join(", ")),
            )
        }
        Sticker::Ability { ability, .. } => {
            // A keyword has no sentence of its own: it is written as the keyword ("Flying").
            // A line only a whole-text table reads is written as the sheet prints it.
            mtg_cards::compile::rules_words(ability)
                .or_else(|| match &**ability {
                    Ability::Keyword(keyword) => {
                        mtg_cards::compile::keyword_text(keyword).map(|text| capitalized(&text))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| "an ability".to_owned())
        }
        Sticker::PowerToughness {
            power, toughness, ..
        } => format!("{power}/{toughness}"),
        Sticker::Art {} => "art".to_owned(),
    };
    match sticker.tickets() {
        0 => what,
        count => format!(
            "{what} ({})",
            "{TK}".repeat(usize::try_from(count).unwrap_or(0))
        ),
    }
}

/// The words with their first letter in capitals ("Flying").
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The change a sticker makes to the permanent it is on; an art sticker makes none.
fn modification(sticker: &Sticker, after: u32) -> Option<Modification> {
    match sticker {
        Sticker::Name { words, .. } => Some(if after == 0 {
            Modification::AddNameWords(words.clone())
        } else {
            Modification::Ce6AddNameWords {
                words: words.clone(),
                after,
            }
        }),
        Sticker::Ability { ability, .. } => {
            Some(Modification::GrantAbility(Arc::new((**ability).clone())))
        }
        Sticker::PowerToughness {
            power, toughness, ..
        } => Some(Modification::SetPowerToughness {
            power: *power,
            toughness: *toughness,
        }),
        Sticker::Art {} => None,
    }
}

/// The events of putting the sticker `at` on `on`: the tickets paid, unless it is put on without paying them, and the
/// sticker put on, a name sticker `after` so many words of the name.
pub(crate) fn put_events(
    state: &GameState,
    at: StickerAt,
    on: ObjectRef,
    pay: bool,
    after: u32,
) -> Vec<Event> {
    let Some(sticker) = state.sticker(at) else {
        return Vec::new();
    };
    let mut events = Vec::new();
    let tickets = sticker.tickets();
    if pay && tickets > 0 {
        events.push(Event::CountersChanged(crate::counters::CountersChanged {
            on: crate::choose::Target::Player(at.player),
            counter: ticket(),
            delta: -i32::try_from(tickets).unwrap_or(i32::MAX),
        }));
    }
    events.push(Event::StickerPut {
        player: at.player,
        object: on.id,
        sheet: at.sheet,
        sticker: at.sticker,
        ce6_after: after,
    });
    events
}

/// The random choice of three sheets for every seat that brought more (CR 103.2d), `offset` being the first substream
/// of the batch left to it.
pub(crate) fn choices(state: &GameState, offset: u64) -> Vec<Event> {
    state
        .un34
        .brought
        .iter()
        .filter(|(_, sheets)| sheets.len() > SHEETS_IN_PLAY)
        .zip(offset..)
        .map(|((player, sheets), offset)| {
            let order: Vec<ObjectId> = (0..sheets.len())
                .map(|at| ObjectId(u64::try_from(at).unwrap_or(u64::MAX)))
                .collect();
            let mut chosen: Vec<usize> = crate::mulligan::shuffled(state, offset, order)
                .into_iter()
                .take(SHEETS_IN_PLAY)
                .filter_map(|id| usize::try_from(id.0).ok())
                .collect();
            chosen.sort_unstable();
            Event::StickerSheetsChosen {
                player: *player,
                sheets: chosen,
            }
        })
        .collect()
}

/// Folds the choice of a seat's sheets: three distinct sheets it brought.
pub(crate) fn fold_chosen(
    state: &mut GameState,
    player: PlayerId,
    sheets: &[usize],
) -> Result<(), EngineError> {
    let brought = state.un34.brought.get(&player).map_or(0, Vec::len);
    let distinct: BTreeSet<usize> = sheets.iter().copied().collect();
    if sheets.len() != brought.min(SHEETS_IN_PLAY)
        || distinct.len() != sheets.len()
        || sheets.iter().any(|at| *at >= brought)
    {
        return Err(invalid(format!(
            "{player:?} plays with sticker sheets they did not bring: {sheets:?}"
        )));
    }
    state.un34.chosen.insert(player, sheets.to_vec());
    Ok(())
}

/// Folds a sticker put on a permanent: the sticker is used and the permanent has it.
pub(crate) fn fold_put(
    state: &mut GameState,
    at: StickerAt,
    object: ObjectId,
    after: u32,
) -> Result<(), EngineError> {
    let playing = state
        .un34
        .chosen
        .get(&at.player)
        .is_some_and(|chosen| chosen.contains(&at.sheet));
    if !playing || state.sticker(at).is_none() || !state.un34.used.insert(at) {
        return Err(invalid(format!(
            "{:?} has no unused sticker {at:?} to put on",
            at.player
        )));
    }
    state.un34.on.entry(object).or_default().push(at);
    state.un34.put_at.insert(at, state.next_timestamp);
    if after > 0 {
        state.un34.ce6_after.insert(at, after);
    }
    state.next_timestamp += 1;
    Ok(())
}

/// A token that leaves the battlefield ceases to exist with its stickers; a card keeps them in every zone.
pub(crate) fn fold_left(state: &mut GameState, object: ObjectId) {
    if !state.un34.on.is_empty()
        && state
            .object(object)
            .is_some_and(|found| found.kind() == crate::object::ObjectKind::Token)
    {
        state.un34.on.remove(&object);
    }
}

/// The continuous effects of the stickers on permanents and spells (CR 123): one per sticker that changes something, on
/// that object as it is now, timestamped when the sticker was put on or the permanent entered, whichever is later.
pub(crate) fn effects(state: &GameState) -> Vec<ContinuousEffect> {
    let mut found = Vec::new();
    for (id, stickers) in &state.un34.on {
        let Some(object) = state
            .object(*id)
            // A spell has its stickers too: one put on as it was cast is seen by what triggers on the cast.
            .filter(|object| {
                matches!(
                    object.zone(),
                    crate::zones::Zone::Battlefield | crate::zones::Zone::Stack
                )
            })
        else {
            continue;
        };
        let entered = object
            .permanent()
            .map_or(0, crate::object::PermanentState::timestamp);
        for (index, at) in stickers.iter().enumerate() {
            let Some(modification) = state.sticker(*at).and_then(|sticker| {
                modification(sticker, state.un34.ce6_after.get(at).copied().unwrap_or(0))
            }) else {
                continue;
            };
            let put = state.un34.put_at.get(at).copied().unwrap_or(0);
            // An id far past any the game hands out keeps these apart from the registered effects and from each other.
            let offset = id.0.saturating_mul(64).saturating_add(index as u64);
            found.push(
                ContinuousEffect::new(
                    EffectId((u64::MAX / 2).saturating_sub(offset)),
                    Selector::Objects(vec![object.reference()]),
                    modification,
                    mtg_cards::modify::Duration::Forever,
                    put.max(entered),
                )
                .begun(at.player, 0),
            );
        }
    }
    found
}

#[cfg(test)]
mod tests {
    //! Goal: a seat with more than three sticker sheets plays with three distinct ones chosen at random by the seed, one with three or fewer plays with all of them from the start, and the fold refuses a choice of sheets the seat did not bring.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::{Ability, Sticker};
    use rstest::rstest;

    use super::*;
    use crate::fixtures::setup;

    #[rstest]
    #[case::before(&["Wicked"], &[0], "Wicked Grizzly Bears")]
    #[case::between(&["Wicked"], &[1], "Grizzly Wicked Bears")]
    #[case::after(&["Wicked"], &[2], "Grizzly Bears Wicked")]
    #[case::the_second_counts_the_words_of_the_first(&["Hot Dog", "Wicked"], &[1, 2], "Grizzly Hot Wicked Dog Bears")]
    #[case::no_further_than_the_end(&["Wicked"], &[9], "Grizzly Bears Wicked")]
    #[case::before_when_nothing_is_said(&["Wicked"], &[], "Wicked Grizzly Bears")]
    fn a_name_sticker_goes_where_its_player_puts_it(
        #[case] words: &[&str],
        #[case] after: &[u32],
        #[case] expected: &str,
    ) {
        let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        assert_eq!(name_with(&words, after, "Grizzly Bears"), expected);
    }

    fn sheet(at: usize) -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new(format!("Sheet {at}")).with_rules(Ability::Sticker(
                Sticker::Name {
                    words: format!("Word{at}"),
                    tickets: 0,
                },
            )),
        )
    }

    fn game(sheets: usize, seed: u64) -> GameState {
        let mut setup = setup(vec![vec![], vec![]], vec![vec![], vec![]]);
        setup.players[0].stickers = (0..sheets).map(sheet).collect();
        let mut game = GameState::from_setup(&setup).unwrap();
        game.seed = seed;
        game
    }

    #[rstest]
    #[case::none(0, 0)]
    #[case::two(2, 2)]
    #[case::three(3, 3)]
    fn three_or_fewer_sheets_are_all_in_play(#[case] sheets: usize, #[case] playing: usize) {
        let game = game(sheets, 1);
        assert_eq!(choices(&game, 1), []);
        assert_eq!(game.sticker_sheets(PlayerId(0)).len(), playing);
        assert_eq!(game.sticker_sheets(PlayerId(1)), []);
    }

    #[rstest]
    fn more_sheets_are_chosen_three_at_random(#[values(4, 5, 9)] sheets: usize) {
        let mut seen = BTreeSet::new();
        for seed in 0..32 {
            let mut game = game(sheets, seed);
            let events = choices(&game, 1);
            let [
                Event::StickerSheetsChosen {
                    player,
                    sheets: chosen,
                },
            ] = events.as_slice()
            else {
                panic!("{events:?}");
            };
            assert_eq!(*player, PlayerId(0));
            crate::fold::apply_event(&mut game, &events[0]).unwrap();
            let playing: Vec<usize> = game
                .sticker_sheets(PlayerId(0))
                .into_iter()
                .map(|(at, _)| at)
                .collect();
            assert_eq!(&playing, chosen);
            assert_eq!(playing.len(), SHEETS_IN_PLAY);
            assert!(playing.windows(2).all(|pair| pair[0] < pair[1]));
            seen.extend(playing);
        }
        assert_eq!(seen.len(), sheets, "every sheet is chosen for some seed");
    }

    #[rstest]
    #[case::too_few(vec![0, 1])]
    #[case::twice(vec![0, 0, 1])]
    #[case::not_brought(vec![0, 1, 7])]
    fn a_choice_of_sheets_not_brought_is_refused(#[case] sheets: Vec<usize>) {
        let mut game = game(5, 1);
        let event = Event::StickerSheetsChosen {
            player: PlayerId(0),
            sheets,
        };
        assert!(crate::fold::apply_event(&mut game, &event).is_err());
    }
}
