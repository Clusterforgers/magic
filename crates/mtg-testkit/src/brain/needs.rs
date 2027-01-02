//! What the seat needs from its hand and library: how much a land or a spell is worth to it, by the lands it has in
//! play and in hand, the colours they lack and what it can cast soon; and where the cards it is asked about go.

use mtg_cards::ability::Ability;
use mtg_cards::cost::CostItem;
use mtg_cards::effect::{Destination, Effect, Place, Produce};
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::{Pred, Ref};
use mtg_cards::trigger::ReplaceBy;
use mtg_cards::{AbilityDef, CardDefinition};
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::ids::ObjectId;
use mtg_core::mana::ManaType;
use mtg_engine::zones::Zone;

use super::combo;
use super::knobs::{Rule, follows};
use super::rules;
use super::seen::Seen;
use super::threat::traits;

/// Lands, in play and in hand, past which another is a spare.
const PLENTY: usize = 7;
/// Lands in play below which a seat with none in hand looks for lands alone.
const SHORT: usize = 4;

/// What a card from the library is worth to a seat that has not seen it, by [`Needs::worth`].
const UNSEEN: f64 = 3.5;

/// Where an effect puts the cards it asks about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goes {
    /// To the hand.
    Hand,
    /// To the battlefield.
    Battlefield,
    /// To the graveyard.
    Graveyard,
    /// Elsewhere, or nothing says.
    Elsewhere,
}

/// The effects of what resolves now and of `source`, as their rules write them.
fn asking<'s>(seen: &'s Seen<'_>, source: ObjectId) -> impl Iterator<Item = Vec<&'s Effect>> {
    let state = seen.state();
    let last = seen.stack().last().copied();
    let objects = last.into_iter().chain(std::iter::once(source));
    objects
        .filter_map(|id| state.object(id))
        .filter_map(|object| {
            if let Some(ability) = object.ability() {
                return Some(rules::each(ability.rules().effects()));
            }
            let mut rules = object.card().rules.iter();
            let spell = rules.find(|rule| matches!(rule.as_ref(), Ability::Spell { .. }))?;
            Some(rules::each(spell.effects()))
        })
}

/// Whether `effect` makes a player discard, as the price of what follows included.
fn discards(effect: &Effect) -> bool {
    match effect {
        Effect::Discard { .. } => true,
        Effect::Pay { cost, .. } => {
            let discard = |item: &CostItem| matches!(item, CostItem::Discard { .. });
            cost.0.iter().any(discard)
        }
        _ => false,
    }
}

/// Whether what resolves now draws cards after it asked for discards: as many again, or so.
pub fn redraws(seen: &Seen<'_>, source: ObjectId) -> bool {
    asking(seen, source).any(|effects| {
        let mut then = effects.into_iter().skip_while(|effect| !discards(effect));
        then.any(rules::draws)
    })
}

/// Whether the permanent card `id` may rightly wait in the hand: it does its work as it enters (a target, something to
/// copy), the seat has the same card out, or it is an Aura that helps and harms.
pub fn waits(seen: &Seen<'_>, id: ObjectId) -> bool {
    let Some(card) = seen.card(id) else {
        return true;
    };
    if card.subtypes.iter().any(|kind| kind.0 == "Aura") {
        return super::aim::of_attached(card).wants_own().is_none();
    }
    let again = seen.battlefield().iter().any(|other| {
        seen.controller(*other) == Some(seen.seat())
            && seen.card(*other).is_some_and(|out| out.name == card.name)
    });
    works_as_it_enters(card) || again || combo::plan::cast_last(seen, id)
}

/// Whether `card` does its work as it enters: it triggers on itself, copies something or devours.
pub fn works_as_it_enters(card: &CardDefinition) -> bool {
    card.rules.iter().any(|rule| match rule.as_ref() {
        Ability::Triggered { when, .. } => {
            rules::waits_for_entry(when, &|what| rules::asks(what, &|pred| *pred == Pred::This))
        }
        Ability::Replacement { by, .. } => {
            matches!(
                by,
                ReplaceBy::AsCopy { .. }
                    | ReplaceBy::R7071ExileTwoAsCopy { .. }
                    | ReplaceBy::Devour { .. }
            )
        }
        Ability::Keyword(Keyword::Devour { .. }) => true,
        _ => false,
    })
}

/// Where the first cards that what resolves now moves go, read from its rules; `source` is what asks.
pub fn goes(seen: &Seen<'_>, source: ObjectId) -> Goes {
    for effects in asking(seen, source) {
        let to = effects.into_iter().find_map(|effect| match effect {
            Effect::Move { to, .. } => Some(to),
            _ => None,
        });
        match to {
            Some(Destination::Hand) => return Goes::Hand,
            Some(Destination::Battlefield { .. }) => return Goes::Battlefield,
            Some(Destination::Graveyard) => return Goes::Graveyard,
            _ => {}
        }
    }
    Goes::Elsewhere
}

/// Whether what resolves now puts cards of a hand on top of the library, where they are drawn again (Brainstorm).
pub fn put_back(seen: &Seen<'_>, source: ObjectId) -> bool {
    asking(seen, source).flatten().any(|effect| {
        matches!(
            effect,
            Effect::Move {
                what: Ref::Bound(_),
                to: Destination::Library {
                    place: Place::Top,
                    ..
                },
                ..
            }
        )
    })
}

/// Whether what resolves now untaps the permanents that are chosen (Peregrine Drake).
pub fn untaps(seen: &Seen<'_>, source: ObjectId) -> bool {
    asking(seen, source).any(|effects| {
        let first = effects.into_iter().find(|effect| {
            let moves = matches!(effect, Effect::Move { .. } | Effect::Tap { .. });
            moves || matches!(effect, Effect::Untap { .. })
        });
        matches!(
            first,
            Some(Effect::Untap {
                what: Ref::Bound(_)
            })
        )
    })
}

/// The colours some mana abilities make.
#[derive(Default)]
struct Made {
    /// Any colour, or one the table decides.
    any: bool,
    /// Those they name.
    colors: Vec<Color>,
}

impl Made {
    /// Adds mana of `kinds`.
    fn add<'k>(&mut self, kinds: impl IntoIterator<Item = &'k ManaType>) {
        let colors = kinds.into_iter().filter_map(|kind| kind.color());
        self.colors.extend(colors);
    }

    /// Adds what `mana` gives.
    fn read(&mut self, mana: &Produce) {
        match mana {
            Produce::Fixed(kinds) | Produce::OneOf(kinds) => self.add(kinds),
            Produce::AnyCombination { among, .. } | Produce::R112OneOfCount { among, .. } => {
                self.add(among);
            }
            Produce::OneOfLists(lists) => self.add(lists.iter().flatten()),
            Produce::Instead { base, instead, .. } => {
                self.read(base);
                self.read(instead);
            }
            Produce::R6501UnspentDoubled | Produce::R112Noted { .. } => {}
            _ => self.any = true,
        }
    }
}

/// The colours the mana abilities of `card` make, as its rules name them.
fn colors_made(card: &CardDefinition) -> impl Iterator<Item = Color> {
    let mut made = Made::default();
    for AbilityDef::Mana(ability) in &card.abilities {
        made.add([&ability.produces]);
    }
    for rule in card.rules.iter().filter(|rule| rule.is_mana_ability()) {
        for effect in rules::each(rule.effects()) {
            if let Effect::AddMana { mana, .. } = effect {
                made.read(mana);
            }
        }
    }
    Color::ALL
        .into_iter()
        .filter(move |color| made.any || made.colors.contains(color))
}

/// Whether `card` makes mana once it is out, or finds lands.
fn ramps(card: &CardDefinition) -> bool {
    let source = !card.types.contains(&CardType::Land)
        && (!card.abilities.is_empty() || card.rules.iter().any(|rule| rule.is_mana_ability()));
    source
        || card.rules.iter().any(|rule| {
            matches!(rule.as_ref(), Ability::Spell { .. })
                && rules::any(rule.effects(), &rules::finds_land)
        })
}

/// The seat's lands and what they lack.
#[derive(Debug, Clone)]
pub struct Needs {
    /// Lands it controls.
    pub out: usize,
    /// Lands in its hand.
    pub held: usize,
    /// Colours of its cards in hand and commanders that none of its mana sources makes.
    pub lacking: Vec<Color>,
}

/// What a card of middling use is worth by [`Needs::worth`], and what a point of that is to the evaluation, which counts
/// every card in hand alike.
const MIDDLING: f64 = 5.0;
const POINT: f64 = 0.5;

/// What the cards that came to the seat's hand from `before` to `after` are worth beyond as many middling ones; only those
/// the seat could see count, so that no answer is told by a card drawn in a simulation.
pub fn brought(before: &Seen<'_>, after: &Seen<'_>) -> f64 {
    let (held, needs) = (before.own_hand(), Needs::of(before));
    let new = after.own_hand().iter().copied();
    new.filter(|id| !held.contains(id) && before.visible(*id))
        .map(|id| POINT * (needs.worth(before, id) - MIDDLING))
        .sum()
}

impl Needs {
    /// What the seat of `seen` needs.
    pub fn of(seen: &Seen<'_>) -> Needs {
        let seat = seen.seat();
        let own: Vec<ObjectId> = seen
            .battlefield()
            .iter()
            .copied()
            .filter(|id| seen.controller(*id) == Some(seat))
            .collect();
        let land = |id: &&ObjectId| is_land(seen, **id);
        let mut made = Vec::new();
        for id in own.iter().chain(seen.own_hand()) {
            if let Some(card) = seen.card(*id) {
                made.extend(colors_made(card));
            }
        }
        let commanders = seen.state().zone(Zone::Command(seat)).iter();
        let wanted = seen
            .own_hand()
            .iter()
            .chain(commanders)
            .filter_map(|id| seen.chars(*id));
        let mut lacking = Vec::new();
        for chars in wanted {
            for color in chars.colors.iter() {
                if !made.contains(&color) && !lacking.contains(&color) {
                    lacking.push(color);
                }
            }
        }
        Needs {
            out: own.iter().filter(land).count(),
            held: seen.own_hand().iter().filter(land).count(),
            lacking,
        }
    }

    /// Whether the seat has few lands and none in hand.
    fn short(&self) -> bool {
        self.held == 0 && self.out < SHORT
    }

    /// The mana the seat can count on next turn.
    fn reach(&self) -> u32 {
        u32::try_from(self.out + 1).unwrap_or(u32::MAX)
    }

    /// What the land `id` is worth beside `others` lands in hand.
    fn land(&self, seen: &Seen<'_>, id: ObjectId, others: usize) -> f64 {
        let all = self.out + others;
        let mut worth = match all {
            0..=2 => 10.0,
            3 => 8.5,
            4 => 7.0,
            5 => 5.5,
            6 => 4.5,
            _ => 1.0,
        };
        if others == 0 && all <= PLENTY {
            worth += 1.0;
        }
        // A hand with land drops for the turns to come wants spells.
        if others >= 3 {
            worth = f64::min(worth, if others > 3 { 2.0 } else { 4.0 });
        }
        let fixes = seen
            .card(id)
            .is_some_and(|card| colors_made(card).any(|color| self.lacking.contains(&color)));
        worth + if fixes { 1.0 } else { 0.0 }
    }

    /// What the spell `id` is worth: more the more mana it uses of what the seat has soon, less the further out of
    /// reach.
    fn spell(&self, seen: &Seen<'_>, id: ObjectId) -> f64 {
        let cost = seen.mana_value(id);
        let reach = self.reach() + u32::from(self.held > 0);
        let ramp = self.out + self.held <= SHORT
            && follows(Rule::Ramp)
            && seen.card(id).is_some_and(ramps);
        if cost > reach {
            let worth = 5.0 - 0.8 * f64::from(cost - reach);
            return worth + if ramp { 1.0 } else { 0.0 };
        }
        let extra = seen.card(id).map_or(0.0, |card| {
            let read = traits(card);
            if ramp {
                return 2.5;
            }
            let engine = (read.draws && !read.draws_once) || (read.tokens && !read.tokens_once);
            if engine || read.removal || read.wipe {
                1.0
            } else {
                0.0
            }
        });
        5.0 + 0.3 * f64::from(cost.min(7)) + extra
    }

    /// What the card `id` is worth in the seat's hand, where it lies or once it gets there.
    pub fn worth(&self, seen: &Seen<'_>, id: ObjectId) -> f64 {
        if is_land(seen, id) {
            let itself = usize::from(seen.own_hand().contains(&id));
            self.land(seen, id, self.held.saturating_sub(itself)) + wins_with(seen, id)
        } else {
            self.spell(seen, id) + wins_with(seen, id)
        }
    }

    /// The `n` cards of `hand` the seat misses least until it draws them again: first those furthest from being cast,
    /// a land counting by the land drops of the others before it, then the least useful ones.
    pub fn later(&self, seen: &Seen<'_>, hand: &[ObjectId], n: usize) -> Vec<ObjectId> {
        let reach = u32::try_from(self.out + self.held.min(1)).unwrap_or(u32::MAX);
        let mut drops = 0;
        let mut waits: Vec<(u32, f64, ObjectId)> = hand
            .iter()
            .map(|id| {
                let turns = if is_land(seen, *id) {
                    drops += 1;
                    drops - 1
                } else {
                    let chars = seen.chars(*id);
                    let lacks = chars.is_some_and(|chars| {
                        let mut colors = chars.colors.iter();
                        colors.any(|color| self.lacking.contains(&color))
                    });
                    seen.mana_value(*id).saturating_sub(reach) + if lacks { 2 } else { 0 }
                };
                (turns, self.worth(seen, *id), *id)
            })
            .collect();
        waits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
        waits.truncate(n);
        waits.into_iter().map(|(.., id)| id).collect()
    }

    /// The cards of `hand` worth less to the seat than one it has not seen, the worst first.
    pub fn spares(&self, seen: &Seen<'_>, hand: &[ObjectId]) -> Vec<ObjectId> {
        let mut spares: Vec<(f64, ObjectId)> = hand
            .iter()
            .map(|id| (self.worth(seen, *id), *id))
            .filter(|(worth, _)| *worth < UNSEEN)
            .collect();
        spares.sort_by(|a, b| a.0.total_cmp(&b.0));
        spares.into_iter().map(|(_, id)| id).collect()
    }

    /// What the card `id` is worth put onto the battlefield: a land by the colours it brings, anything else by its cost.
    pub fn land_or_cost(&self, seen: &Seen<'_>, id: ObjectId) -> f64 {
        if !is_land(seen, id) {
            return 1.0 + f64::from(seen.mana_value(id)) + wins_with(seen, id);
        }
        let fixes = seen.card(id).map_or(0, |card| {
            colors_made(card)
                .filter(|color| self.lacking.contains(color))
                .count()
        });
        if fixes > 0 { 1.5 } else { 1.0 }
    }

    /// Whether the land `card` makes a colour the seat lacks.
    pub fn fixes(&self, card: &CardDefinition) -> bool {
        colors_made(card).any(|color| self.lacking.contains(&color))
    }

    /// Counts `id` as taken, to the hand or to the battlefield.
    pub fn take(&mut self, seen: &Seen<'_>, id: ObjectId, to_hand: bool) {
        if is_land(seen, id) {
            if to_hand {
                self.held += 1;
            } else {
                self.out += 1;
            }
            if let Some(card) = seen.card(id) {
                let made: Vec<Color> = colors_made(card).collect();
                self.lacking.retain(|color| !made.contains(color));
            }
        }
    }

    /// Whether `id` is a card the seat wants to draw next.
    pub fn wants(&self, seen: &Seen<'_>, id: ObjectId) -> bool {
        if is_land(seen, id) {
            return self.out + self.held < PLENTY;
        }
        !self.short() && self.spell(seen, id) >= 4.0
    }
}

/// What a card of the seat's own combo is worth to it beyond itself, in the points of [`Needs::worth`].
fn wins_with(seen: &Seen<'_>, id: ObjectId) -> f64 {
    let piece = seen.card(id).and_then(combo::piece);
    if piece.is_none() || !follows(Rule::Assemble) {
        return 0.0;
    }
    COMBO * combo::hand_worth(seen, id, &seen.bodies()) / combo::WORTH
}

/// What the card that makes a win of the seat's cards is worth: more than any other.
const COMBO: f64 = 15.0;

/// Whether `id` is a land, as the seat reads it.
pub fn is_land(seen: &Seen<'_>, id: ObjectId) -> bool {
    seen.chars(id)
        .is_some_and(|chars| chars.types.contains(CardType::Land))
}

/// The `n` cards of `hand` worth least to the seat, each judged with those before it gone.
pub fn least(seen: &Seen<'_>, hand: &[ObjectId], n: usize) -> Vec<ObjectId> {
    let mut kept: Vec<ObjectId> = hand.to_vec();
    let mut needs = Needs::of(seen);
    let mut out = Vec::new();
    for _ in 0..n.min(hand.len()) {
        needs.held = kept.iter().filter(|id| is_land(seen, **id)).count();
        let found = kept
            .iter()
            .enumerate()
            .map(|(at, id)| (at, needs.worth(seen, *id)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((at, _)) = found else { break };
        out.push(kept.remove(at));
    }
    out
}
