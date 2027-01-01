//! Building a viewer's [`StateView`] from the full game state, and the visibility rule it rests on.

use std::borrow::Cow;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::forecast_cache::top_forecast;
use mtg_cards::ability::Ability;
use mtg_cards::compile::protection_quality_word;
use mtg_cards::definition::Layout;
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::ZoneKind;
use mtg_cards::value::CounterKind;
use mtg_cards::{CardDefinition, CardIdentity};
use mtg_core::card::{CardType, CardTypes, Subtype};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;
use mtg_engine::abilities::{AbilityObject, AbilityRef};
use mtg_engine::ability_reader::keyword_adding;
use mtg_engine::characteristics::{Characteristics, characteristics, controller_of};
use mtg_engine::choose::Target;
use mtg_engine::combat::Attacker;
use mtg_engine::companions::CompanionStage;
use mtg_engine::fall::Fall;
use mtg_engine::forecast::pending_combat_forecast;
use mtg_engine::gives::gives;
use mtg_engine::keywords::{keywords_of, summoning_sick};
use mtg_engine::loyalty::loyalty_abilities;
use mtg_engine::mana_tally::ManaFrom;
use mtg_engine::object::{FaceDown, GameObject, ObjectKind};
use mtg_engine::player::{Player, PlayerStatus};
use mtg_engine::resolve::targets_legal;
use mtg_engine::sight::offered_to;
use mtg_engine::standing::{
    chosen_for, chosen_object, chosen_secretly, exiled_until, linked_exile, players_kept,
};
use mtg_engine::state::{GameState, Stage};
use mtg_engine::w11d_dungeon::room_of;
use mtg_engine::zones::Zone;

use crate::events::knows;
use crate::message::AutoYield;
use crate::modifiers::{
    cost_views, delayed_words, lasting_views, modifier_views, playable_views, player_effect_views,
    source_name,
};
use crate::view::{
    AttackerView, CombatView, CommanderDamageView, CommanderView, CompanionView, CopyView,
    DungeonView, GivesView, Granter, LoyaltyAbilityView, ManaFromView, ManaNowView, ManaPartView,
    MergedCardView, ObjectView, PermanentView, PileGoalView, PlayerView, PriorityView, StateView,
    StickerSheetView, StickerView, TableView, TokenOfferView, TriggerView, TurnView, ZoneView,
};
use crate::viewer::Viewer;
use crate::wording::activated_views;
use crate::wording_memo::{row_words, rules_words_of};

/// Every card type, for expanding a [`CardTypes`] set into a list.
const ALL_TYPES: [CardType; 9] = [
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Instant,
    CardType::Kindred,
    CardType::Land,
    CardType::Planeswalker,
    CardType::Sorcery,
];

// A new `CardType` variant fails to compile here, which is the cue to extend `ALL_TYPES`.
const fn _all_types_is_exhaustive(ty: CardType) {
    match ty {
        CardType::Artifact
        | CardType::Battle
        | CardType::Creature
        | CardType::Enchantment
        | CardType::Instant
        | CardType::Kindred
        | CardType::Land
        | CardType::Planeswalker
        | CardType::Sorcery => {}
    }
}

/// Whether `viewer` may see which cards are in `zone`.
///
/// Libraries are hidden from everyone, hands from everyone but their owner; a viewer who is not a
/// seat (a spectator) sees no hands. A zone says which cards are there, never which of them lie face down: that is
/// judged object by object (`Sight::look`, which asks `GameState::may_look_at`), so a face-down card is listed in its
/// zone for every seat and identified only to the seat that may look at it.
pub fn zone_is_visible(zone: Zone, viewer: PlayerId) -> bool {
    match zone {
        Zone::Library(_) => false,
        Zone::Hand(owner) => owner == viewer,
        Zone::Battlefield
        | Zone::PhasedOut
        | Zone::Graveyard(_)
        | Zone::Stack
        | Zone::Exile
        | Zone::Command(_) => true,
    }
}

/// Whether `viewer` may see which cards are in `zone` of the game `state`: [`zone_is_visible`], and every hand when the
/// table has open hands, the hand of a teammate while the table shows hands within a team, and the hand of a player the
/// viewer controls (CR 722.3); a spectator on a side sees what the player there does, less the hands of players who hide.
pub fn zone_is_visible_in(state: &GameState, zone: Zone, viewer: impl Into<Viewer>) -> bool {
    viewer.into().sees_into(state, zone)
}

/// What `viewer` may identify in a state: the cards of the zones they see into, the cards the resolution in progress
/// showed them (looked at, found, revealed) and the cards they are asked to choose among or to put in an order.
pub(crate) struct Sight<'a> {
    state: &'a GameState,
    /// Who looks; read through [`Sight::viewer`] alone.
    looking: Viewer,
    /// Whether anything asked who looks since [`Sight::unasked`].
    asked: Cell<bool>,
    /// The cards the viewer is asked about ([`offered_to`], which runs the next step of a resolution in progress), worked
    /// out only once an object is not seen otherwise.
    offered: OnceCell<Vec<ObjectId>>,
    /// The cards in exile by the permanent they are linked to, worked out at the first permanent.
    linked: OnceCell<BTreeMap<ObjectId, Vec<ObjectId>>>,
}

impl<'a> Sight<'a> {
    pub(crate) fn new(state: &'a GameState, viewer: Viewer) -> Self {
        Sight {
            state,
            looking: viewer,
            asked: Cell::new(false),
            offered: OnceCell::new(),
            linked: OnceCell::new(),
        }
    }

    /// Who looks. What is worked out without asking this is the same for every viewer of the state ([`OpenViews`]).
    fn viewer(&self) -> Viewer {
        self.asked.set(true);
        self.looking
    }

    /// What `view` works out, and whether it did so without asking who looks.
    fn unasked<T>(&self, view: impl FnOnce(&Self) -> T) -> (T, bool) {
        self.asked.set(false);
        let seen = view(self);
        (seen, !self.asked.get())
    }

    /// Whether the viewer sees which cards are in `zone`; a zone a spectator sees into is open to all.
    fn sees_into(&self, zone: Zone) -> bool {
        zone_is_visible(zone, spectator_viewer(self.state))
            || zone_is_visible_in(self.state, zone, self.viewer())
    }

    /// The cards in exile linked to the permanent `id`.
    fn exiled_with(&self, id: ObjectId) -> Vec<ObjectId> {
        self.linked
            .get_or_init(|| linked_exile(self.state))
            .get(&id)
            .cloned()
            .unwrap_or_default()
    }

    /// The cards the viewer is asked to choose among or to put in an order now.
    fn offered(&self) -> &[ObjectId] {
        let viewer = self.viewer();
        self.offered.get_or_init(|| {
            let mut offered = offered_to(self.state, viewer.eyes());
            offered.retain(|id| !viewer.kept_secret(self.state, *id));
            offered
        })
    }

    /// Whether the viewer reads the rules of the object: not those of a card in another seat's hand or library, even one
    /// a reveal showed them.
    pub(crate) fn reads_rules_of(&self, object: &GameObject) -> bool {
        !matches!(object.zone(), Zone::Hand(_) | Zone::Library(_))
            || self.viewer().sees_for(self.state, object.owner())
    }

    /// How the viewer sees the object: whole, as a face-down card that is there with no identity, or not at all.
    pub(crate) fn look(&self, object: &GameObject) -> Look {
        let id = object.id();
        // A card of an Attraction or Contraption deck is in no zone a seat looks into: the deck is a count.
        let in_view = self.sees_into(object.zone())
            && !self.state.in_attraction_deck(id)
            && !self.state.in_contraption_deck(id);
        let open = object.face_down().is_none();
        if (in_view && (open || self.viewer().may_look_at(self.state, id)))
            || self.offered().contains(&id)
            || self.viewer().is_shown(self.state, id)
        {
            Look::Whole
        } else if in_view {
            Look::FaceDown
        } else {
            Look::Hidden
        }
    }
}

/// How a viewer sees an object (`Sight::look`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// They identify it.
    Whole,
    /// It lies face down in a zone they see into and they may not look at it: they see that it is there and nothing else.
    FaceDown,
    /// It is in a zone they cannot see into.
    Hidden,
}

/// What each half of a split card costs its owner now; none for a half in use and any other card.
fn half_costs(state: &GameState, object: &GameObject) -> Vec<ManaCost> {
    let card = object.whole_card();
    if card.layout != Layout::Split || object.face().is_some() || object.permanent().is_some() {
        return Vec::new();
    }
    card.faces
        .iter()
        .filter_map(|half| half.mana_cost.as_ref())
        .map(|cost| cost_now(state, object, cost).unwrap_or_else(|| cost.clone()))
        .collect()
}

/// The cost the owner of `object` pays for it now where a rule draws the colors of their costs anew, for a card off the
/// battlefield and the stack; `None` when it is the printed cost.
fn cost_now(state: &GameState, object: &GameObject, printed: &ManaCost) -> Option<ManaCost> {
    if matches!(object.zone(), Zone::Battlefield | Zone::Stack) {
        return None;
    }
    let now = mtg_engine::cost_colors::redrawn(state, object.owner(), printed);
    (now != *printed).then_some(now)
}

fn count(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

fn zone_view(state: &GameState, viewer: Viewer, zone: Zone) -> ZoneView {
    let ids = state.zone(zone);
    ZoneView {
        count: count(ids.len()),
        cards: zone_is_visible_in(state, zone, viewer).then(|| ids.to_vec()),
    }
}

/// The stickers on the object, each in its words.
fn sticker_texts(state: &GameState, id: ObjectId) -> Vec<String> {
    state
        .stickers_on(id)
        .iter()
        .filter_map(|at| state.sticker(*at))
        .map(mtg_engine::un34_stickers::sticker_text)
        .collect()
}

/// The sticker sheets `seat` plays with, each sticker with its words, cost and whether it is used.
fn sticker_sheets(state: &GameState, seat: PlayerId) -> Vec<StickerSheetView> {
    state
        .sticker_sheets(seat)
        .into_iter()
        .map(|(sheet, card)| StickerSheetView {
            name: card.name.clone(),
            stickers: mtg_engine::un34_stickers::stickers_of(card)
                .enumerate()
                .map(|(sticker, found)| StickerView {
                    text: mtg_engine::un34_stickers::sticker_text(found),
                    tickets: found.tickets(),
                    used: state.sticker_used(mtg_engine::un34_stickers::StickerAt {
                        player: seat,
                        sheet,
                        sticker,
                    }),
                })
                .collect(),
        })
        .collect()
}

/// The command zone of `seat` without the face-down cards of its Attraction and Contraption decks, which
/// `attraction_deck` and `contraption_deck` count, and without its Satchel, which `satchel` lists.
fn command_view(state: &GameState, viewer: Viewer, seat: PlayerId) -> ZoneView {
    let mut view = zone_view(state, viewer, Zone::Command(seat));
    let mut apart = state.attraction_deck(seat).to_vec();
    apart.extend(state.contraption_deck(seat));
    apart.extend(state.satchel(seat));
    if !apart.is_empty() {
        view.count = view.count.saturating_sub(count(apart.len()));
        if let Some(cards) = view.cards.as_mut() {
            cards.retain(|id| !apart.contains(id));
        }
    }
    view
}

/// The names of the keywords of `id`, each once, in the order the object lists them.
fn keyword_names(state: &GameState, id: ObjectId) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for keyword in keywords_of(state, id) {
        let name = keyword.shown_name();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// What the attachment `id` gives its host now, the keywords by name; none while it gives nothing.
fn gives_view(state: &GameState, id: ObjectId) -> Option<GivesView> {
    let gives = gives(state, id)?;
    Some(GivesView {
        power: gives.power,
        toughness: gives.toughness,
        set: gives.set,
        keywords: given_keyword_names(&gives.keywords),
        rules: gives.rules,
    })
}

/// The names of granted keywords, protection with its qualities in oracle wording: "Protection from creatures", and
/// one name for protections granted one after the other ("Protection from red and from blue"). A quality without a
/// word stays "Protection".
pub(crate) fn given_keyword_names(keywords: &[Keyword]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut protecting = false;
    for keyword in keywords {
        let word = match keyword {
            Keyword::Protection(quality) | Keyword::ProtectionSparing { from: quality, .. } => {
                protection_quality_word(quality)
            }
            _ => None,
        };
        match (word, names.last_mut()) {
            (Some(word), Some(last)) if protecting => {
                last.push_str(" and from ");
                last.push_str(word);
            }
            (Some(word), _) => names.push(format!("Protection from {word}")),
            (None, _) => names.push(keyword.shown_name()),
        }
        protecting = word.is_some();
    }
    names
}

/// The names of the keywords a card prints, each once: what the controller of a face-down permanent reads on its card.
fn printed_keyword_names(card: &CardDefinition) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for rules in &card.rules {
        if let Ability::Keyword(keyword) = &**rules {
            let name = keyword.shown_name();
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// What the card prints, then what effects gave it, less what effects took away; nothing for an ability on the stack.
fn shown_subtypes(card: &CardDefinition, chars: &Characteristics, printed: bool) -> Vec<Subtype> {
    if !printed {
        return Vec::new();
    }
    let mut all = card.subtypes.clone();
    let given: Vec<Subtype> = chars
        .subtypes
        .iter()
        .filter(|subtype| !all.contains(subtype))
        .cloned()
        .collect();
    all.extend(given);
    all.retain(|subtype| chars.has_subtype(&card.subtypes, subtype));
    all
}

pub(crate) fn type_list(types: CardTypes) -> Vec<CardType> {
    ALL_TYPES
        .into_iter()
        .filter(|ty| types.contains(*ty))
        .collect()
}

/// What the viewer reads of the copy effect an object is under, or of the spell it copies.
fn copy_view(state: &GameState, sight: &Sight<'_>, object: &GameObject) -> Option<CopyView> {
    object
        .copy_effect()
        .map(mtg_engine::copies::CopyEffect::of)
        .or_else(|| object.copied_from())
        .map(|original| CopyView {
            // The original is named only while the viewer can see that very object.
            of: Some(original.id).filter(|original_id| {
                state.object(*original_id).is_some_and(|seen| {
                    seen.counter() == original.counter && !matches!(sight.look(seen), Look::Hidden)
                })
            }),
            printed: printed_under_copy(object).map(|own| own.name.clone()),
            printed_identity: printed_under_copy(object).and_then(|own| own.identity.clone()),
        })
}

/// The card printed under a permanent that copies another one: Clone.
fn printed_under_copy(object: &GameObject) -> Option<&CardDefinition> {
    let copy = object.copy_effect()?;
    let own = object.own_card();
    let told = object.kind() == ObjectKind::Card && object.face_down().is_none();
    (told && own.name != copy.shown().name).then_some(own)
}

/// The player who protects `object`, a battle on the battlefield with a protector.
fn protector_of(state: &GameState, object: &GameObject) -> Option<PlayerId> {
    object
        .permanent()
        .and_then(|_| mtg_engine::battle::protector(state, object.id()))
}

/// The counters on a permanent, or on a card elsewhere (the time counters of a suspended card), by kind in the order of
/// the kind.
fn counters_view(object: &GameObject) -> Vec<(CounterKind, u32)> {
    object.permanent().map_or_else(
        || {
            object
                .card_counters()
                .map(|(kind, count)| (kind.clone(), count))
                .collect()
        },
        |permanent| {
            permanent
                .counters()
                .map(|(kind, count)| (kind.clone(), count))
                .collect()
        },
    )
}

/// The cards of a merged permanent from the top down; every card of a face-up permanent is public (CR 729).
fn merged_view(object: &GameObject) -> Vec<MergedCardView> {
    object.merged().map_or_else(Vec::new, |merged| {
        merged
            .from_the_top()
            .into_iter()
            .map(|card| MergedCardView {
                id: card.id(),
                name: card.card().name.clone(),
                identity: card.card().identity.clone(),
            })
            .collect()
    })
}

/// The abilities of a token or an emblem without a printed card, a line each in the card writer's words; the keywords and
/// the activated ones have fields of their own.
fn token_rules(object: &GameObject, card: &CardDefinition) -> Vec<String> {
    let itself = match object.kind() {
        ObjectKind::Emblem => "this emblem",
        _ if object.is_token() => "this token",
        _ => return Vec::new(),
    };
    if card.identity.is_some() {
        return Vec::new();
    }
    card.rules
        .iter()
        .filter(|rules| {
            !matches!(
                &***rules,
                Ability::Keyword(_) | Ability::Activated { .. } | Ability::Loyalty { .. }
            )
        })
        .filter_map(|rules| rules_words_of(&as_printed(rules)))
        .map(|text| {
            let mut line = crate::wording::named(&text, itself);
            if let Some(first) = line.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            line
        })
        .collect()
}

/// The ability without the zone it works from: every ability of an emblem works from the command zone (CR 114.4), which
/// its words do not say.
fn as_printed(ability: &Ability) -> Cow<'_, Ability> {
    let mut printed = Cow::Borrowed(ability);
    if let Ability::Triggered { from, .. }
    | Ability::Static { from, .. }
    | Ability::Rule { from, .. }
    | Ability::Replacement { from, .. } = ability
        && *from == ZoneKind::Command
        && let Ability::Triggered { from, .. }
        | Ability::Static { from, .. }
        | Ability::Rule { from, .. }
        | Ability::Replacement { from, .. } = printed.to_mut()
    {
        *from = ZoneKind::Battlefield;
    }
    printed
}

/// Which printed card the object shows: the card of the face in use. A Room has no printed side of its own while both
/// doors are locked, so a Room shows the whole card's.
fn identity_of(
    state: &GameState,
    object: &GameObject,
    card: &CardDefinition,
) -> Option<CardIdentity> {
    let shown = if state.dk1c5_doors(object.id()).is_some() {
        object.whole_card()
    } else {
        card
    };
    shown.identity.clone()
}

/// What the triggered ability `object` on the stack triggered on, as the viewer may know it (`ObjectView.trigger`).
fn trigger_view(sight: &Sight<'_>, object: &GameObject) -> Option<TriggerView> {
    let ability = object.ability()?;
    let state = sight.state;
    let kept = match ability.delayed() {
        Some(_) => players_kept(ability.rules(), ability.bindings()),
        None => Vec::new(),
    };
    let Some(cause) = ability.cause() else {
        return (!kept.is_empty()).then(|| TriggerView {
            kept,
            ..TriggerView::default()
        });
    };
    let mut view = TriggerView {
        amount: (cause.amount > 0).then_some(cause.amount),
        kept,
        ..TriggerView::default()
    };
    for subject in &cause.subjects {
        match subject {
            Target::Player(player) => view.players.push(*player),
            Target::Object(subject) => {
                // The object as it was when it triggered the ability, named so while the viewer could identify it then.
                let printed = state.object(subject.id).map(|now| now.card().name.clone());
                let was = cause.snapshots.iter().find(|shot| shot.id == subject.id);
                let name = match (was, printed) {
                    (Some(shot), Some(printed))
                        if sight.sees_into(shot.zone) && shot.face_down.is_none() =>
                    {
                        Some(shot.characteristics.name_for(&printed))
                    }
                    (None, _) => state
                        .object(subject.id)
                        .filter(|now| sight.look(now) == Look::Whole)
                        .map(|now| shown_name(sight, now, &now.card().name)),
                    _ => None,
                };
                view.objects.extend(name.filter(|name| !name.is_empty()));
            }
        }
    }
    (view != TriggerView::default()).then_some(view)
}

/// The words of the ability an object is on the stack, or nothing for a card, a hidden source or an unworded ability.
fn stack_text(
    state: &GameState,
    object: &GameObject,
    shown: &str,
    granter: Option<Granter>,
) -> Option<String> {
    if shown.is_empty() {
        return None;
    }
    let ability = object.ability()?;
    if let Some(id) = ability.delayed() {
        let repeats = state.delayed().iter().any(|waiting| waiting.id() == id);
        if let Some(text) = delayed_words(ability.rules(), Some(object.card()), !repeats, 0) {
            return Some(crate::wording::named(&text, shown));
        }
    }
    // The words of the rules text that gives the ability; the delayed trigger it sets up has rules of its own.
    if let Some(rules) = granter
        .filter(|_| ability.delayed().is_none())
        .and_then(Granter::rules)
    {
        return Some(rules.to_owned());
    }
    let Some(text) = rules_words_of(ability.rules()) else {
        let printed = object.card().printed_line(ability.rules());
        return printed
            .map(|line| line.text.clone())
            .or_else(|| keyword_text(state, ability, shown));
    };
    let stands_for_source = match granter {
        Some(granter) => granter.source_words(),
        None => shown,
    };
    Some(crate::wording::named(&text, stands_for_source))
}

/// What a keyword's ability does that the card writer has no words for: the keyword's reminder, else its name.
fn keyword_text(state: &GameState, ability: &AbilityObject, shown: &str) -> Option<String> {
    let source = ability.source();
    let known = state.object(source.id)?.counter() == source.counter;
    if !known || ability.delayed().is_some() {
        return None;
    }
    let address = AbilityRef {
        object: source.id,
        ability: ability.index(),
        source: ability.origin(),
    };
    Some(match keyword_adding(state, address)? {
        Keyword::Hideaway(count) => format!(
            "When {shown} enters, look at the top {count} cards of your library, exile one face down, then put the \
             rest on the bottom in a random order."
        ),
        keyword => keyword.shown_name(),
    })
}

/// What the ability an object is on the stack belongs to when no object does: the Ring that gave its source the ability.
fn granter_of(object: &GameObject) -> Option<Granter> {
    let (_, level) = object.ability()?.origin().ring()?;
    Some(Granter::Ring { level })
}

/// The name the viewer reads on the object: the card's, except for an ability on the stack of a permanent that still lies
/// face down and that the viewer may not look at, which is named after its source, and a face-down permanent has no name
/// (CR 708.2a).
fn shown_name(sight: &Sight<'_>, object: &GameObject, card_name: &str) -> String {
    let state = sight.state;
    let hidden = object.ability().is_some_and(|ability| {
        let source = ability.source();
        state.object(source.id).is_some_and(|source_object| {
            source_object.counter() == source.counter
                && source_object
                    .face_down()
                    .is_some_and(FaceDown::shows_characteristics)
                && !sight.viewer().may_look_at(state, source.id)
        })
    });
    if hidden {
        String::new()
    } else {
        card_name.to_owned()
    }
}

impl AutoYield {
    /// The key of the ability `id` is on the stack, read as a spectator reads it so that it holds only what every player
    /// sees; `None` for a spell, an object off the stack or an ability whose source is hidden from a spectator.
    ///
    /// It is the name and words of the spectator's [`ObjectView`] of `id`, read without the rest of that view.
    pub fn of(state: &GameState, id: ObjectId) -> Option<AutoYield> {
        let object = state.object(id)?;
        if object.kind() != ObjectKind::Ability || object.zone() != Zone::Stack {
            return None;
        }
        let sight = Sight::new(state, spectator_viewer(state).into());
        let Reading::Named(named) = Reading::of(state, &sight, object)? else {
            return None;
        };
        let text = stack_text(state, object, &named.name, named.granter);
        (!named.name.is_empty()).then(|| AutoYield {
            name: named.name,
            text: text.unwrap_or_default(),
        })
    }
}

/// How a viewer first reads an object, before the rest of its view.
// Taken apart as soon as it is read, so boxing the larger variant would only allocate once for every view.
#[allow(clippy::large_enum_variant)]
enum Reading<'s> {
    /// It lies face down and shows them no characteristics: they see the view of a face-down card.
    FaceDown,
    /// They read its characteristics and its name.
    Named(Named<'s>),
}

/// The characteristics and the name a viewer reads on an object they see whole or face down showing characteristics.
struct Named<'s> {
    /// How they see it.
    look: Look,
    /// Whether they read the card behind such a face-down permanent.
    behind: bool,
    /// Its characteristics.
    chars: Characteristics,
    /// The card they read: the one behind the face-down permanent when `behind`.
    card: &'s CardDefinition,
    /// The Ring that gave the ability it is on the stack.
    granter: Option<Granter>,
    /// The name they read on it.
    name: String,
}

impl<'s> Reading<'s> {
    /// How the viewer of `sight` reads `object`; `None` when it is hidden from them or has no characteristics.
    fn of(state: &GameState, sight: &Sight<'_>, object: &'s GameObject) -> Option<Reading<'s>> {
        let look = sight.look(object);
        // A face-down creature shows every seat the characteristics of a 2/2 (CR 708.2a); the card behind it is the
        // controller's alone.
        let shows = object
            .face_down()
            .is_some_and(FaceDown::shows_characteristics);
        match look {
            Look::Hidden => return None,
            Look::FaceDown if !shows => return Some(Reading::FaceDown),
            Look::FaceDown | Look::Whole => {}
        }
        let chars = characteristics(state, object.id())?;
        let behind = shows && look == Look::Whole;
        let card = if behind {
            object.whole_card()
        } else {
            object.card()
        };
        // A name sticker adds its words to the name the table reads, and an effect may set it (layer 3).
        let stickered = if behind {
            card.name.clone()
        } else {
            chars.name_for(&card.name)
        };
        // The Ring's ability on the stack is the Ring's, named so whoever its Ring-bearer is and whether or not the viewer
        // may look at it: the Ring and its bearer are public.
        let granter = granter_of(object);
        let name = granter.map_or_else(
            || shown_name(sight, object, &stickered),
            |granter| granter.name().to_owned(),
        );
        Some(Reading::Named(Named {
            look,
            behind,
            chars,
            card,
            granter,
            name,
        }))
    }
}

thread_local! {
    /// How many object views this thread has built, without the objects hidden from who asked.
    static VIEWS_BUILT: Cell<u64> = const { Cell::new(0) };
}

/// How many views of an object this thread has built; for tests of what a pass reads.
pub fn object_views_built() -> u64 {
    VIEWS_BUILT.get()
}

impl ObjectView {
    /// The view of `id` for `viewer`, or `None` when the object is unknown or hidden from them.
    pub fn of(state: &GameState, viewer: impl Into<Viewer>, id: ObjectId) -> Option<ObjectView> {
        let sight = Sight::new(state, viewer.into());
        Self::with_attachments(state, &sight, id, || state.attachments_of(id))
    }

    /// The name `viewer` reads on `id`, as its [`ObjectView::of`] shows it, read without the rest of the view; `None`
    /// when the object is unknown or hidden from them.
    pub fn name_of(state: &GameState, viewer: impl Into<Viewer>, id: ObjectId) -> Option<String> {
        let object = state.object(id)?;
        let sight = Sight::new(state, viewer.into());
        Some(match Reading::of(state, &sight, object)? {
            Reading::FaceDown => String::new(),
            Reading::Named(named) => named.name,
        })
    }

    /// The permanent facts of an object on the battlefield.
    fn permanent_view(
        state: &GameState,
        id: ObjectId,
        object: &GameObject,
        subtypes: &[Subtype],
        creature: bool,
    ) -> Option<PermanentView> {
        object.permanent().map(|p| PermanentView {
            tapped: p.tapped(),
            damage: p.damage(),
            // Haste excuses it, so the view says whether sickness holds it back, not only when it arrived; only a creature
            // is ever held back (CR 302.6).
            summoning_sick: creature && summoning_sick(state, id),
            prepared: p.prepared(),
            suspected: p.suspected(),
            solved: p.solved(),
            phased_out: object.zone() == Zone::PhasedOut,
            exerted: !p.exerted().is_empty(),
            level: subtypes
                .iter()
                .any(|subtype| subtype.0 == "Class")
                .then(|| p.level()),
            doors: state.dk1c5_doors(id),
            sector: p.sector(),
            sprocket: p.sprocket(),
        })
    }

    /// [`ObjectView::of`] with the attachments of `id` given by `attachments`, which is asked only for a permanent: a whole
    /// view works them out once for every object (`GameState::attachment_index`).
    #[allow(clippy::too_many_lines)]
    fn with_attachments(
        state: &GameState,
        sight: &Sight<'_>,
        id: ObjectId,
        attachments: impl FnOnce() -> Vec<ObjectId>,
    ) -> Option<ObjectView> {
        let object = state.object(id)?;
        let reading = Reading::of(state, sight, object)?;
        VIEWS_BUILT.set(VIEWS_BUILT.get().saturating_add(1));
        let Named {
            look,
            behind,
            chars,
            card,
            granter,
            name,
        } = match reading {
            Reading::FaceDown => return Some(Self::face_down(state, sight, object)),
            Reading::Named(named) => named,
        };
        let creature = chars.is_creature();
        // An ability on the stack is named after its source and has nothing else of the source's printed side.
        let printed = object.kind() != ObjectKind::Ability;
        let is_token = object.is_token() && !behind;
        // An ability on the stack tells whether its source's card is owed when it resolves wherever it names the source,
        // so a client holds the seat across batches without the source in its view.
        let rules_text = stack_text(state, object, &name, granter);
        let manual_owed = (printed || !name.is_empty()) && card.manual_owed();
        // A face-down permanent's abilities are the 2/2's; the card behind it is read off `abilities`.
        let mut modifiers = modifier_views(state, sight, object, look, &name);
        modifiers.extend(cost_views(state, sight, object, look, &name));
        let activated = if printed && !behind && sight.reads_rules_of(object) {
            activated_views(state, id, &chars.abilities, &card.name, |source| {
                source_name(state, sight, source)
            })
        } else {
            Vec::new()
        };
        Some(ObjectView {
            id,
            owner: object.owner(),
            controller: controller_of(state, id).unwrap_or_else(|| object.controller()),
            zone: object.zone(),
            name,
            mana_cost: card.mana_cost.clone().filter(|_| printed),
            cost_now: card
                .mana_cost
                .as_ref()
                .filter(|_| printed)
                .and_then(|cost| cost_now(state, object, cost)),
            halves: if printed {
                half_costs(state, object)
            } else {
                Vec::new()
            },
            supertypes: card
                .supertypes
                .iter()
                .copied()
                .filter(|_| printed)
                .collect(),
            types: type_list(chars.types),
            subtypes: shown_subtypes(card, &chars, printed),
            colors: chars.colors.iter().collect(),
            power: chars.power,
            toughness: chars.toughness,
            lights: state
                .lights(id)
                .map_or_default(mtg_core::attraction::Lights::numbers),
            stickers: sticker_texts(state, id),
            printed_power: card.power.filter(|_| is_token),
            printed_toughness: card.toughness.filter(|_| is_token),
            abilities: if behind {
                card.abilities.clone()
            } else {
                chars.abilities
            },
            keywords: if behind {
                printed_keyword_names(card)
            } else {
                keyword_names(state, id)
            },
            permanent: Self::permanent_view(state, id, object, &chars.subtypes, creature),
            kind: object.kind(),
            source: object.ability().map(|ability| ability.source().id),
            granter,
            rules_text,
            trigger: trigger_view(sight, object),
            targets: object.choices().targets.clone(),
            targets_legal: targets_legal(state, id),
            forecast: if state.stack().last() == Some(&id) {
                top_forecast(state)
            } else {
                Vec::new()
            },
            amounts: mtg_engine::resolve::amounts_ahead(state, id),
            // Counters and attachments are public, shown to every seat that sees the object they are on.
            counters: counters_view(object),
            // The abilities of a planeswalker on the battlefield are printed on the card every seat can read.
            loyalty_abilities: loyalty_abilities(state, id)
                .into_iter()
                .map(|(ability, cost)| LoyaltyAbilityView { ability, cost })
                .collect(),
            attached_to: state.host_of(id),
            attached_player: state.player_host_of(id),
            protector: protector_of(state, object),
            paired_with: state.partner_of(id),
            attachments: if object.permanent().is_some() {
                attachments()
            } else {
                Vec::new()
            },
            gives: gives_view(state, id),
            modifiers,
            face_down: object.face_down().is_some(),
            face: object.face().filter(|_| printed),
            copy: copy_view(state, sight, object),
            merged: merged_view(object),
            // The clauses the engine leaves to the table are printed on the card every seat can read.
            manual: if printed {
                card.manual.clone()
            } else {
                Vec::new()
            },
            manual_owed,
            read: printed && card.read,
            unverified: printed && card.unverified.0,
            partial: printed && card.partial,
            note: mtg_engine::sight::note_of(state, id).map(str::to_owned),
            granted: mtg_engine::manual_grant::granted_by_hand(state, id),
            identity: identity_of(state, object, card).filter(|_| printed),
            activated,
            chosen: chosen_for(state, id)
                .filter(|_| {
                    !chosen_secretly(state, id)
                        || controller_of(state, id)
                            .is_some_and(|by| sight.viewer().sees_for(state, by))
                })
                .cloned(),
            chosen_secretly: chosen_secretly(state, id),
            chosen_object: chosen_object(state, id),
            exiled_with: if object.permanent().is_some() {
                sight.exiled_with(id)
            } else {
                Vec::new()
            },
            exiled_until: exiled_until(state, id),
            token_rules: if behind {
                Vec::new()
            } else {
                token_rules(object, card)
            },
            playable: playable_views(state, sight, object, look),
        })
    }

    /// A face-down object as a seat that may not look at it sees it: where it is and whose it is, with no characteristics.
    fn face_down(state: &GameState, sight: &Sight<'_>, object: &GameObject) -> ObjectView {
        ObjectView {
            id: object.id(),
            owner: object.owner(),
            controller: controller_of(state, object.id()).unwrap_or_else(|| object.controller()),
            zone: object.zone(),
            name: String::new(),
            mana_cost: None,
            cost_now: None,
            halves: Vec::new(),
            supertypes: Vec::new(),
            types: Vec::new(),
            subtypes: Vec::new(),
            colors: Vec::new(),
            power: None,
            toughness: None,
            lights: Vec::new(),
            stickers: Vec::new(),
            printed_power: None,
            printed_toughness: None,
            abilities: Vec::new(),
            keywords: Vec::new(),
            permanent: None,
            kind: ObjectKind::Card,
            source: None,
            granter: None,
            rules_text: None,
            trigger: None,
            targets: Vec::new(),
            targets_legal: Vec::new(),
            forecast: Vec::new(),
            amounts: Vec::new(),
            counters: Vec::new(),
            loyalty_abilities: Vec::new(),
            attached_to: None,
            attached_player: None,
            protector: None,
            // Who is paired with whom is told by the public `Paired` event, so a face-down permanent shows it too.
            paired_with: state.partner_of(object.id()),
            attachments: Vec::new(),
            gives: None,
            modifiers: Vec::new(),
            face_down: true,
            face: None,
            copy: None,
            merged: Vec::new(),
            manual: Vec::new(),
            manual_owed: false,
            read: false,
            unverified: false,
            partial: false,
            note: None,
            granted: Vec::new(),
            identity: None,
            activated: Vec::new(),
            chosen: None,
            chosen_secretly: false,
            chosen_object: None,
            exiled_with: Vec::new(),
            exiled_until: exiled_until(state, object.id()),
            token_rules: Vec::new(),
            playable: playable_views(state, sight, object, Look::FaceDown),
        }
    }
}

/// What the player in `seat` fell to, without the name of a card that has gone where the viewer cannot see it.
fn fall_view(state: &GameState, viewer: Viewer, seat: PlayerId) -> Option<Fall> {
    let mut fall = state.fall(seat).cloned()?;
    let source = state.fall_source(seat);
    if source.is_some_and(|id| state.object(id).is_some() && !knows(state, id, viewer)) {
        fall.card = None;
    }
    Some(fall)
}

impl PlayerView {
    fn of(state: &GameState, viewer: Viewer, player: &Player) -> PlayerView {
        let seat = player.id();
        PlayerView {
            seat,
            life: player.life(),
            lost: match player.status() {
                PlayerStatus::InGame => None,
                PlayerStatus::Lost(reason) => Some(reason.clone()),
            },
            fall: fall_view(state, viewer, seat),
            lost_turn: state.lost_turn(seat),
            mana: player.mana().clone(),
            mana_now: mana_now_view(state, viewer, seat),
            counters: player
                .counters()
                .map(|(kind, count)| (kind.clone(), count))
                .collect(),
            citys_blessing: state.has_citys_blessing(seat),
            enduring_story: state.has_enduring_story(seat),
            speed: state.speed(seat),
            ring_level: state.ring_level(seat),
            ring_bearer: state.ring_bearer(seat),
            dungeon: room_of(state, seat).map(|(object, dungeon, room)| DungeonView {
                object,
                name: dungeon.name.clone(),
                room: room.name.clone(),
                text: room.text.clone(),
                next: room
                    .next
                    .iter()
                    .filter_map(|next| dungeon.rooms.get(usize::from(*next)))
                    .map(|next| next.name.clone())
                    .collect(),
            }),
            dungeons_completed: state.w11d_completed(seat),
            enchanted_by: state.attachments_of_player(seat),
            effects: mtg_engine::rules::player_effects(state, seat),
            sources: player_effect_views(state, viewer, seat),
            spirit: player.is_spirit(),
            eyes: mtg_engine::spotlight::focus(state, seat),
            boss: crate::boss_view::of(state, player),
            mulligans: player.mulligans(),
            mulligan: player.mulligan_status(),
            hand: zone_view(state, viewer, Zone::Hand(seat)),
            library: zone_view(state, viewer, Zone::Library(seat)),
            revealed_top: state
                .revealed_top(seat)
                .or_else(|| mtg_engine::sight::revealed_top_by_hand(state, seat)),
            revealed_hand: mtg_engine::sight::revealed_hand(state, seat),
            known_top: if viewer.is(seat) {
                mtg_engine::sight::known_top(state, seat)
            } else {
                mtg_engine::sight::cle3_top_seen_by(state, viewer.eyes(), seat)
                    .into_iter()
                    .filter(|top| !viewer.kept_secret(state, *top))
                    .collect()
            },
            graveyard: zone_view(state, viewer, Zone::Graveyard(seat)),
            graveyard_goals: mtg_engine::pile_goals::pile_goals(state, seat, |of| viewer.is(of))
                .into_iter()
                .map(|goal| PileGoalView {
                    what: goal.what,
                    have: goal.have,
                    need: goal.need,
                    cards: goal.cards,
                })
                .collect(),
            command: command_view(state, viewer, seat),
            satchel: state.satchel(seat),
            attraction_deck: count(state.attraction_deck(seat).len()),
            contraption_deck: count(state.contraption_deck(seat).len()),
            sprocket_marker: state.sprocket_marker(seat),
            sticker_sheets: sticker_sheets(state, seat),
            commanders: state
                .commanders()
                .filter(|id| state.object(*id).is_some_and(|card| card.owner() == seat))
                .map(|id| CommanderView {
                    object: id,
                    casts: state.commander_casts(id),
                    tax: state.commander_tax(id),
                })
                .collect(),
            commander_damage: state
                .commanders()
                .filter_map(|id| {
                    let damage = state.commander_damage(id, seat);
                    (damage > 0).then_some(CommanderDamageView {
                        commander: id,
                        name: state.commander_name(id).unwrap_or_default().to_owned(),
                        damage,
                    })
                })
                .collect(),
            commander_lethal: state.commander_lethal(),
            companion: companion_view(state, viewer, seat),
            bank: 0,
            turn_time_ms: 0,
            turn_time_running: false,
            connected: true,
        }
    }
}

/// The mana `seat` can make now and where it comes from, the same for every viewer; `None` while it can make none.
fn mana_now_view(state: &GameState, viewer: Viewer, seat: PlayerId) -> Option<ManaNowView> {
    let now = mtg_engine::mana_tally::mana_now(state, seat);
    if now.parts.is_empty() {
        return None;
    }
    let sight = Sight::new(state, viewer);
    let parts = now.parts.into_iter().map(|part| {
        let (from, source) = match part.from {
            ManaFrom::Pool => (ManaFromView::Pool, None),
            ManaFrom::Lands => (ManaFromView::Lands, None),
            ManaFrom::Creatures => (ManaFromView::Creatures, None),
            ManaFrom::Named(id) => (ManaFromView::Named, Some(id)),
            ManaFrom::Bonus(id) => (ManaFromView::Bonus, Some(id)),
        };
        let (name, id) = source.map_or_default(|id| {
            let (name, id) = source_name(state, &sight, id);
            (Some(name), id)
        });
        ManaPartView {
            from,
            name,
            id,
            count: part.count,
            mana: part.mana,
            only: part.only,
        }
    });
    Some(ManaNowView {
        total: now.total,
        kinds: now.kinds,
        parts: parts.collect(),
    })
}

/// The companion of `owner` as `viewer` sees it: that it exists to everyone, which card it is to its owner and, once
/// revealed, to every seat, and the object it became once it is in the game.
fn companion_view(state: &GameState, viewer: Viewer, owner: PlayerId) -> Option<CompanionView> {
    let info = state.companion(owner)?;
    let known = viewer.is(owner) || info.stage != CompanionStage::Hidden;
    Some(CompanionView {
        stage: info.stage,
        name: known.then_some(info.name),
        object: (info.stage == CompanionStage::Brought).then_some(info.card),
    })
}

fn attacker_view(attacker: &Attacker) -> AttackerView {
    AttackerView {
        object: attacker.object(),
        target: attacker.target(),
        blocked: attacker.blocked(),
        blockers: attacker.blockers().to_vec(),
    }
}

impl TableView {
    /// The table as `viewer` may see it: public zones listed, their own hand listed, counts for the rest.
    pub fn of(state: &GameState, viewer: impl Into<Viewer>) -> TableView {
        let viewer = viewer.into();
        let turn = state.turn();
        let combat = state.combat();
        TableView {
            viewer: viewer.side(),
            spectator: viewer.is_spectator(state),
            hiding: viewer.keeping(state),
            format: state.format().name().to_owned(),
            house_rules: Some(state.house_rules().clone()).filter(|rules| !rules.is_empty()),
            stage: state.stage(),
            first_player: state.first_player(),
            turn: TurnView {
                number: turn.number(),
                round: turn.round(),
                active: turn.active(),
                active_left: state.stage() == Stage::Turns && state.active_player().is_none(),
                extra: turn.is_extra(),
                extra_turns: state
                    .extra_turns()
                    .iter()
                    .map(|extra| extra.player)
                    .collect(),
                step: turn.step(),
                lands_played: turn.lands_played(),
                day_night: state.day_night(),
                monarch: state.monarch(),
                initiative: state.w15a_initiative(),
                controlled_by: state
                    .active_player()
                    .map(|active| state.player_controller(active))
                    .filter(|by| Some(*by) != state.active_player()),
            },
            priority: state.priority().map(|p| PriorityView {
                holder: p.holder(),
                passed: p.passed().iter().copied().collect(),
                team: state.priority_holders().into_iter().skip(1).collect(),
            }),
            players: state
                .players()
                .iter()
                .map(|p| PlayerView::of(state, viewer, p))
                .collect(),
            battlefield: zone_view(state, viewer, Zone::Battlefield),
            phased_out: state.zone(Zone::PhasedOut).to_vec(),
            stack: zone_view(state, viewer, Zone::Stack),
            exile: zone_view(state, viewer, Zone::Exile),
            lasting: lasting_views(state, viewer),
            combat: CombatView {
                attackers: combat.attackers().iter().map(attacker_view).collect(),
                attackers_declared: combat.attackers_declared(),
                blockers_declared: combat.blockers_declared().to_vec(),
            },
            combat_forecast: pending_combat_forecast(state),
            result: state.result(),
            loop_draw: state.loop_draw().map(<[String]>::to_vec),
            tokens: token_offers(state, viewer),
        }
    }
}

/// The object views of one state for all of its viewers. A view worked out without asking who looks ([`Sight::viewer`])
/// is every viewer's, so an object all may see is viewed once however many look; the rest is viewed for each.
pub(crate) struct OpenViews<'a> {
    state: &'a GameState,
    /// The attachments of every host.
    attached: OnceCell<BTreeMap<ObjectId, Vec<ObjectId>>>,
    /// The views that are the same for every viewer.
    open: RefCell<BTreeMap<ObjectId, Arc<ObjectView>>>,
}

impl<'a> OpenViews<'a> {
    pub(crate) fn of(state: &'a GameState) -> Self {
        OpenViews {
            state,
            attached: OnceCell::new(),
            open: RefCell::default(),
        }
    }

    /// The state the views are of.
    pub(crate) fn state(&self) -> &'a GameState {
        self.state
    }

    /// Every object `viewer` may know of, in id order.
    pub(crate) fn seen_by(&self, viewer: Viewer) -> Vec<Arc<ObjectView>> {
        let attached = self.attached.get_or_init(|| self.state.attachment_index());
        let sight = Sight::new(self.state, viewer);
        let mut open = self.open.borrow_mut();
        self.state
            .objects()
            .filter_map(|object| {
                let id = object.id();
                if let Some(view) = open.get(&id) {
                    return Some(Arc::clone(view));
                }
                let (view, for_all) = sight.unasked(|sight| {
                    ObjectView::with_attachments(self.state, sight, id, || {
                        attached.get(&id).cloned().unwrap_or_default()
                    })
                });
                let view = Arc::new(view?);
                if for_all {
                    open.insert(id, Arc::clone(&view));
                }
                Some(view)
            })
            .collect()
    }
}

/// The viewer id of a spectator of the game `state`: the number of seats, which names no seat. Every view and event batch
/// built for it is a spectator's (`TableView::spectator`).
pub fn spectator_viewer(state: &GameState) -> PlayerId {
    PlayerId::from_index(state.players().len())
}

/// The tokens the cards of `viewer` make, as the manual panel offers them; none for a spectator.
fn token_offers(state: &GameState, viewer: Viewer) -> Vec<TokenOfferView> {
    if viewer.is_spectator(state) {
        return Vec::new();
    }
    mtg_engine::manual_tokens::card_tokens(state, viewer.eyes())
        .into_iter()
        .map(|offer| TokenOfferView {
            card: offer.card,
            index: offer.index,
            rules: offer.token.abilities.iter().filter_map(row_words).collect(),
            name: offer.token.name,
            colors: offer.token.colors,
            types: offer.token.types,
            subtypes: offer.token.subtypes,
            power: offer.token.power,
            toughness: offer.token.toughness,
        })
        .collect()
}

impl StateView {
    /// Builds what `viewer` may know: their own hand, every public zone, and counts for the rest. A viewer that is no
    /// seat gets a spectator's view, one on a player's side ([`Viewer::spectator`]) what that player may know.
    pub fn for_player(state: &GameState, viewer: impl Into<Viewer>) -> StateView {
        let viewer = viewer.into();
        let _kept = state.keep_readings();
        StateView {
            table: TableView::of(state, viewer),
            objects: OpenViews::of(state)
                .seen_by(viewer)
                .into_iter()
                .map(Arc::unwrap_or_clone)
                .collect(),
        }
    }

    /// Builds what a spectator may know: every public zone and the counts of the hands and libraries, with no seat's
    /// hidden cards. The table says it is a spectator's (`TableView::spectator`).
    pub fn for_spectator(state: &GameState) -> StateView {
        StateView::for_player(state, spectator_viewer(state))
    }
}
