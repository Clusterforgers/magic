//! The ways a card can be cast from where it is (CR 601.2b, 601.3, 118.9): its mana cost from a hand, an alternative
//! cost a keyword gives (flashback, evoke, overload), and what a cast permission lets a player do (cast from another
//! zone, without paying the mana cost, as though the card had flash).
//!
//! `of` lists them for a card and a player; the options of a player offer a card when one of its ways can be used now
//! (`castable_now`), and the announcement of the cast asks which one when there is more than one (`announce/alternative.rs`).

use std::cell::Cell;

use mtg_cards::ability::Ability;
use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::definition::Layout;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::SpendAs;
use mtg_cards::refs::{Pred, Selector, ZoneKind};
use mtg_cards::value::{Amount, CastWay};
use mtg_core::card::{CardType, Supertype};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;

use crate::ability_reader;
use crate::announce::{self, Granted};
use crate::any_mana::AnyMana;
use crate::attach;
use crate::characteristics::controller_of;
use crate::choose::announceable;
use crate::decision::{Unplayable, Why};
use crate::face_down;
use crate::faces;
use crate::help;
use crate::keywords::{self, aftermath, keywords_of};
use crate::mana::{ManaOption, ManaPool, can_afford, can_afford_with};
use crate::mana_takes::for_card;
use crate::merged;
use crate::mp5_two_costs;
use crate::object::{FaceDown, GameObject, ObjectKind};
use crate::parts::Part;
use crate::permit_costs::{self, Added};
use crate::price::Price;
use crate::priority::{mana_options, sorcery_timing};
use crate::resolve::{Scope, spell_ability, zone_kind};
use crate::rules::{Cast, cast_permissions};
use crate::spend::Spend;
use crate::state::GameState;
use crate::zones::Zone;

/// One way a card can be cast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Way {
    /// The alternative cost, or `None` for the mana cost printed on the card.
    pub(crate) alternative: Option<CastWay>,
    /// What the player reads: the cost, or the permission.
    pub(crate) label: String,
    /// The mana paid instead of the printed cost; `None` for the printed cost itself.
    pub(crate) mana: Option<ManaCost>,
    /// The card may be cast whenever its caster has priority, as an instant is.
    pub(crate) instant: bool,
    /// What paying the way takes besides mana: life and the objects the player picks.
    pub(crate) parts: Vec<Part>,
    /// Which of the costs the card lets its caster choose between the way pays (`announce/required.rs`); 0 for a way with
    /// no such choice.
    pub(crate) variant: u8,
}

impl Way {
    /// Whether this is the way `choices` announced: the cast way and the cost chosen between.
    pub(crate) fn is(&self, choices: &crate::choose::Choices) -> bool {
        self.alternative == choices.way && self.variant == choices.cost_variant()
    }

    /// The mana cost this way pays for `printed`.
    pub(crate) fn cost(&self, printed: Option<&ManaCost>) -> Option<ManaCost> {
        self.mana.clone().or_else(|| printed.cloned())
    }
}

/// The mana of the cost of a keyword when it is paid with mana alone: the engine pays no other part yet.
fn mana_only(cost: &mtg_cards::cost::Cost) -> Option<ManaCost> {
    let price = Price::of(cost).ok()?;
    if price.tap || price.moves_source() {
        return None;
    }
    price.mana
}

/// The mana and the parts of the cost of a keyword that is paid as a spell is cast (flashback, evoke, overload, madness):
/// the mana, and life and the objects the player picks. A cost that taps or loses its source, counts X or removes counters
/// is not paid; nor is one with nothing to pay.
pub(crate) fn cast_cost(cost: &mtg_cards::cost::Cost) -> Option<(ManaCost, Vec<Part>)> {
    cast_cost_counting(cost, false)
}

/// [`cast_cost`], where a part that counts the X announced is paid too when `counted` (the required additional cost of a
/// spell: "pay X life", "sacrifice X creatures").
pub(crate) fn cast_cost_counting(
    cost: &mtg_cards::cost::Cost,
    counted: bool,
) -> Option<(ManaCost, Vec<Part>)> {
    cast_cost_x(cost, counted)
        .filter(|(_, _, x)| *x == 0)
        .map(|(mana, parts, _)| (mana, parts))
}

/// [`cast_cost_counting`] that also allows `{X}` in the mana, which the caller reads apart.
fn cast_cost_mana(cost: &mtg_cards::cost::Cost, counted: bool) -> Option<(ManaCost, Vec<Part>)> {
    cast_cost_x(cost, counted).map(|(mana, parts, _)| (mana, parts))
}

/// [`cast_cost_counting`] that also allows `{X}` in the mana: the mana without the X, the parts, and how many `{X}` the
/// cost holds.
fn cast_cost_x(cost: &mtg_cards::cost::Cost, counted: bool) -> Option<(ManaCost, Vec<Part>, u32)> {
    let price = Price::announced(cost).ok()?;
    let unpaid = price.tap
        || price.untap
        || price.moves_source()
        || !price.changes.is_empty()
        || (price.mana.is_none() && price.parts.is_empty())
        || price.parts.iter().any(|part| {
            (part.is_counted() && !counted)
                || matches!(
                    part,
                    Part::Counters { .. } | Part::PutCounters { .. } | Part::Exert
                )
        });
    (!unpaid).then(|| (price.mana.unwrap_or(ManaCost::ZERO), price.parts, price.x))
}

/// How many `{X}` the cost of the alternative way `way` of the card `id` holds: the miracle and cleave costs may hold some
/// ("Miracle {X}{W}{W}", "Cleave {X}{R}{W}", CR 107.3), whose X is announced in place of the one of the printed cost; any
/// other way holds none.
pub(crate) fn alternative_x(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    way: CastWay,
    variant: u8,
) -> u32 {
    if way == CastWay::Harmonize {
        return crate::c9_emerge_ways::c9_emerge_harmonize_x(&keywords_of(state, id));
    }
    // A keyword's alternative cost printed as an `AltCast` ("Surge {X}{R}", "Warp {X}{G}") holds its own `{X}`.
    if let Some(x) = r301_alt_cast_x(state, id, way) {
        return x;
    }
    if way == CastWay::Emerge {
        return mp6_emerge_x(state, player, id);
    }
    mp5_two_costs::cost_of(state, player, id, way, variant)
        .and_then(|cost| cast_cost_x(&cost, true))
        .map_or(0, |(_, _, x)| x)
}

/// The `{X}` symbols of the emerge cost of the card, its own or one a static ability gives it (`c9_emerge_ways` lists its
/// ways): one equal to the mana cost has those of the mana cost.
fn mp6_emerge_x(state: &GameState, player: PlayerId, id: ObjectId) -> u32 {
    let given = crate::spell_keywords::given_to_spell(state, player, id);
    keywords_of(state, id)
        .into_iter()
        .chain(&given)
        .find_map(|keyword| match keyword {
            Keyword::Emerge(cost) | Keyword::R6701EmergeFromArtifact(cost) => {
                cast_cost_x(cost, true).map(|(_, _, x)| x)
            }
            _ => None,
        })
        .unwrap_or(0)
}

/// The `{X}` symbols of the cost of the card's `AltCast` for `way`; `None` when the card has none for it.
fn r301_alt_cast_x(state: &GameState, id: ObjectId, way: CastWay) -> Option<u32> {
    ability_reader::printed_rules(state.object(id)?.card()).find_map(|rules| match &**rules {
        Ability::AltCast {
            way: own,
            cost: Some(cost),
            ..
        } if *own == way => cast_cost_x(cost, false).map(|(_, _, x)| x),
        _ => None,
    })
}

/// The ways whose keyword cost may hold an `{X}` the mana cost lacks ("Madness {X}{B}{B}", "Foretell {X}{X}{W}",
/// "Freerunning {X}{R}"), announced as the spell is cast that way and 0 otherwise (CR 107.3b), as a cleave cost's is.
pub(crate) const R283_X_WAYS: [CastWay; 6] = [
    CastWay::Flashback,
    CastWay::Escape,
    CastWay::Cleave,
    CastWay::Madness,
    CastWay::Foretold,
    CastWay::Freerunning,
];

/// The most `{X}` any keyword cost of the card holds that its mana cost may lack (`R283_X_WAYS`).
pub(crate) fn r283_keyword_x(state: &GameState, player: PlayerId, id: ObjectId) -> u32 {
    mp5_two_costs::costs(state, player, id)
        .iter()
        .filter(|(way, _)| R283_X_WAYS.contains(way))
        .filter_map(|(_, cost)| cast_cost_x(cost, true).map(|(_, _, x)| x))
        .max()
        .unwrap_or(0)
}

/// [`cast_cost`] that also allows `{X}` in the mana: the mana without the X, the parts, and how many `{X}` the cost holds.
pub(crate) fn cast_cost_with_x(cost: &mtg_cards::cost::Cost) -> Option<(ManaCost, Vec<Part>, u32)> {
    cast_cost_x(cost, false)
}

/// A cost in words: its mana, then its parts.
pub(crate) fn cost_words(mana: &ManaCost, parts: &[Part]) -> String {
    let mut words: Vec<String> = Vec::new();
    if mana.mana_value() > 0 || parts.is_empty() {
        words.push(mana.to_string());
    }
    words.extend(parts.iter().map(Part::text));
    words.join(", ")
}

/// The label of a way to cast a card for `mana` and `parts`: "Cast for {1}{G}, discard a card", and what is done alone
/// where no mana is paid, "Pay 4 life, exile a red card from your hand".
fn paid_label(mana: &ManaCost, parts: &[Part]) -> String {
    let bare = mana.mana_value() == 0 && !parts.is_empty();
    let mut words: Vec<String> = Vec::new();
    if !bare {
        words.push(format!("Cast for {mana}"));
    }
    for part in parts {
        let part = part.text();
        words.push(if words.is_empty() {
            part
        } else {
            crate::wording::lower_first(&part)
        });
    }
    words.join(", ")
}

/// Whether `player` can give what the parts of a way take besides mana for the card `id`.
fn parts_payable(state: &GameState, player: PlayerId, id: ObjectId, parts: &[Part]) -> bool {
    parts.is_empty()
        || Price::casting(parts.to_vec())
            .claimed(state, player, id)
            .is_some()
}

/// The help `base` offers when the spell `id` is cast the way `way`, a waterbend of it added: what its parts take is not
/// there to help pay, but for a permanent they sacrifice, return or exile, which is tapped first. Before the picks are made the player is assumed to give what leaves the most help.
fn help_in(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    base: &help::Offered,
    way: &Way,
) -> help::Offered {
    let parts = &way.parts;
    let mut base = base.clone();
    if let Some(part) = waterbent(state, player, id, way.alternative) {
        base.add_waterbend(state, player, part);
    }
    if parts.is_empty() || base.is_empty() {
        return base;
    }
    let price = Price::casting(parts.clone());
    let taken = price
        .r5506_claimed_parts(state, player, id, &base.objects())
        .unwrap_or_default();
    base.without(&crate::mana_takes::split_by_leaving(price.parts.iter(), &taken).1)
}

/// Whether the card is a split card as a whole, which is never cast: one of its halves is (CR 709.3a).
fn both_halves(card: &GameObject) -> bool {
    card.whole_card().layout == Layout::Split && card.face().is_none()
}

/// Whether nobody can cast the card `id` from the graveyard or library it lies in: no permission is in force, nothing gives
/// a spell a way to be cast, no effect changes the card and it prints no way itself. Most cards of a long game are such.
fn lies_shut(state: &GameState, id: ObjectId) -> bool {
    state.object(id).is_some_and(|card| {
        matches!(card.zone(), Zone::Graveyard(_) | Zone::Library(_))
            && crate::card_facts::prints_no_way(card)
            && cast_permissions(state).is_empty()
            && state.rules().ce6_graveyards_as_own.is_empty()
            && state.layers().get(id).is_none()
            && crate::spell_keywords::gives_none(state)
    })
}

/// Every way `player` may cast the card `id` from where it is, whatever the timing and the mana in hand. Each way takes
/// the required additional costs of the card (`announce/required.rs`).
pub(crate) fn of(state: &GameState, player: PlayerId, id: ObjectId) -> Vec<Way> {
    if lies_shut(state, id) {
        debug_assert!(
            listed_in(state, player, id, true).is_empty(),
            "a card passed over has a way to be cast"
        );
        return Vec::new();
    }
    crate::faces::remembered(state, crate::faces::ways_table, (player, id), || {
        let mut ways = allowed(state, player, id, listed(state, player, id));
        // The bans in force are asked about the card where it is, what lets it be cast about the player's own graveyard.
        if let Some(view) = crate::ce6_as_own::view(state, player, id) {
            for way in allowed(state, player, id, listed(&view, player, id)) {
                if !ways.contains(&way) {
                    ways.push(way);
                }
            }
        }
        with_required(state, player, id, ways)
    })
}

/// Whether the card `id` may have two or more ways to be cast from where it is, those closed to `player` now counted.
pub(crate) fn has_several(state: &GameState, player: PlayerId, id: ObjectId) -> bool {
    let ways = of(state, player, id);
    ways.len() > 1 || (!ways.is_empty() && may_close(state, player, id))
}

/// Whether something could keep a way of the card `id` out of [`of`]: a rule against casting, or a way of the card that
/// asks for a turn, a condition or a host.
fn may_close(state: &GameState, player: PlayerId, id: ObjectId) -> bool {
    let asks = |keyword: &Keyword| {
        matches!(
            keyword,
            Keyword::Mutate(_)
                | Keyword::Prowl(_)
                | Keyword::Spectacle(_)
                | Keyword::Freerunning(_)
        )
    };
    crate::prohibit::limits_casts(state)
        || keywords_of(state, id).into_iter().any(asks)
        || state.object(id).is_some_and(|card| {
            ability_reader::printed_rules(card.card())
                .any(|rule| matches!(&**rule, Ability::AltCast { .. } | Ability::FreeCast { .. }))
        })
        || crate::spell_keywords::given_to_spell(state, player, id)
            .iter()
            .any(asks)
}

/// Every way the card `id` has where it is, in their order: those of `open`, which [`of`] lists, and the ones closed to
/// `player` now, each with why (the rule that forbids it, the host it lacks, or the condition the card sets for it).
/// While only an added cost lets a card in hand be cast as an instant, its plain way waits for the time of a sorcery.
pub(crate) fn every(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    open: &[Way],
) -> Vec<(Way, Option<Why>)> {
    let mut found: Vec<(Way, Option<Why>)> = if open.is_empty() || !may_close(state, player, id) {
        open.iter().map(|way| (way.clone(), None)).collect()
    } else {
        let listed =
            |closed| with_required(state, player, id, listed_in(state, player, id, closed));
        let same = |ways: &[Way], way: &Way| {
            ways.iter()
                .find(|other| other.alternative == way.alternative && other.variant == way.variant)
                .cloned()
        };
        let now = listed(false);
        listed(true)
            .into_iter()
            .map(|way| {
                if let Some(open) = same(open, &way) {
                    return (open, None);
                }
                let forbidden = same(&now, &way).and_then(|_| ban_on(state, player, id, &way));
                let why = forbidden
                    .or_else(|| {
                        (way.alternative == Some(CastWay::Mutate))
                            .then(|| crate::why::host(state, player, id, way.alternative))?
                    })
                    .or_else(|| crate::why::way_condition(state.object(id)?, way.alternative?))
                    .unwrap_or(Why::OwnCondition);
                (way, Some(why))
            })
            .collect()
    };
    if let Some(at) = found.iter().position(|(way, _)| way.alternative.is_none())
        && let Some(plain) = plain_beside_flash(state, player, id)
    {
        found.insert(at, (plain, Some(Why::SorcerySpeed)));
    }
    found
}

/// The rule that forbids `player` to cast the card `id` in `way`, in words.
fn ban_on(state: &GameState, player: PlayerId, id: ObjectId, way: &Way) -> Option<Why> {
    let view = as_cast(state, id, way.alternative);
    let doing = crate::prohibit::Doing::Cast {
        player,
        card: id,
        x: None,
    };
    let state = view.as_ref().unwrap_or(state);
    crate::prohibit::forbidding(state, doing).map(|ban| crate::why::forbidden_by_ban(state, ban))
}

/// The way to cast the card `id` for its mana cost alone, which [`of`] leaves out while only a cast with an added cost has
/// flash; `None` at any other time.
fn plain_beside_flash(state: &GameState, player: PlayerId, id: ObjectId) -> Option<Way> {
    if sorcery_timing(state, player) || !cast_permissions(state).iter().any(|p| p.flash) {
        return None;
    }
    let card = state.object(id)?;
    let permissions: Vec<&Cast> = cast_permissions(state)
        .iter()
        .filter(|permission| permission.covers(state, player, card))
        .collect();
    let open = card.zone() == Zone::Hand(player) && !ep29_instant(state, card, &permissions);
    ep29_paid_flash(state, player, &permissions, open)?;
    let cost = card.card().mana_cost.as_ref()?;
    with_required(
        state,
        player,
        id,
        vec![printed_way(card.card(), cost, false)],
    )
    .pop()
}

/// The mana cost `card` is cast for as it is printed, its `{X}` with it: "{X}{G}{G}".
fn printed_cost(card: &mtg_cards::CardDefinition, cost: &ManaCost) -> String {
    let x = "{X}".repeat(usize::from(card.x_in_cost));
    if x.is_empty() || *cost != ManaCost::ZERO {
        format!("{x}{cost}")
    } else {
        x
    }
}

/// The way to cast `card` for the mana cost printed on it.
fn printed_way(card: &mtg_cards::CardDefinition, cost: &ManaCost, instant: bool) -> Way {
    Way {
        alternative: None,
        label: format!("Cast for {}", printed_cost(card, cost)),
        mana: None,
        instant,
        variant: 0,
        parts: Vec::new(),
    }
}

/// `ways` with the required additional costs of the card `id` added to each, their counts counted for `player` now.
fn with_required(state: &GameState, player: PlayerId, id: ObjectId, ways: Vec<Way>) -> Vec<Way> {
    state.object(id).map_or_else(Vec::new, |card| {
        announce::required::add_to(ways, card.card(), Some((state, player, id)))
    })
}

/// The ways of an emerge cost a static ability gives the spell (`given`, [`crate::spell_keywords::given_to_spell`]) and
/// its card does not have ("Each creature spell you cast has emerge", CR 702.119).
fn r5510_given_emerge(
    state: &GameState,
    id: ObjectId,
    given: &[Keyword],
    here: bool,
    instant: bool,
) -> Vec<Way> {
    let emerge = |keyword: &&Keyword| {
        matches!(
            keyword,
            Keyword::Emerge(_) | Keyword::R6701EmergeFromArtifact(_)
        )
    };
    if !given.iter().any(|keyword| emerge(&keyword)) {
        return Vec::new();
    }
    let own_keywords: Vec<Keyword> = keywords_of(state, id).into_iter().cloned().collect();
    given
        .iter()
        .filter(|keyword| emerge(keyword) && !own_keywords.contains(keyword))
        .flat_map(|keyword| {
            crate::c9_emerge_ways::c9_emerge_ways(state, id, keyword, here, instant)
        })
        .collect()
}

/// The ways of [`of`] before the required additional costs.
fn listed(state: &GameState, player: PlayerId, id: ObjectId) -> Vec<Way> {
    listed_in(state, player, id, false)
}

/// [`listed`], with the ways whose turn, condition or host is not there now too when `closed`.
#[allow(clippy::too_many_lines)]
fn listed_in(state: &GameState, player: PlayerId, id: ObjectId, closed: bool) -> Vec<Way> {
    let Some(card) = state.object(id) else {
        return Vec::new();
    };
    if card.kind() != ObjectKind::Card && !card.is_card_copy() {
        return Vec::new();
    }
    let zone = card.zone();
    // A land is played, never cast, except face down: a land card with morph is a 2/2 creature spell then (CR 702.37c).
    if card.base_types().contains(CardType::Land) {
        return face_down_only(state, player, card);
    }
    let allowed = match zone {
        Zone::Command(owner) => owner == player,
        // Another player's graveyard, hand or library is open only to a permission that names its cards or their owner
        // (`Cast::covers`). Only the top card of a library may be cast, by a permission.
        Zone::Graveyard(owner) | Zone::Hand(owner) | Zone::Library(owner) => {
            (!matches!(zone, Zone::Library(_)) || state.zone(zone).last() == Some(&id))
                && (owner == player
                    || cast_permissions(state)
                        .iter()
                        .any(|permission| permission.covers(state, player, card)))
        }
        Zone::Exile => true,
        Zone::Battlefield | Zone::PhasedOut | Zone::Stack => false,
    };
    if !allowed {
        return Vec::new();
    }
    // The half with aftermath is cast from a graveyard and from no other zone (CR 702.127a).
    let by_aftermath = aftermath::has(state, id);
    if by_aftermath && !matches!(zone, Zone::Graveyard(_)) {
        return Vec::new();
    }
    // A split card is cast as one of its halves, never as both (CR 709.3a): its halves are tried one at a time.
    if both_halves(card) {
        return Vec::new();
    }
    let in_hand = zone == Zone::Hand(player);
    // A commander is cast from its owner's command zone for its mana cost and the tax (CR 903.8), a Satchel card for its
    // mana cost like a card in hand.
    let from_command =
        matches!(zone, Zone::Command(_)) && (state.is_commander(id) || state.in_satchel(id));
    // The creature card of an Adventure that was exiled on an adventure (CR 715.4).
    let on_adventure =
        zone == Zone::Exile && card.on_adventure() == Some(player) && card.face().is_none();
    // The copy of the spell face of a prepared permanent is cast for its mana cost by the permanent's controller.
    let by_prepared =
        crate::prepared::permanent_of(state, card).is_some() && card.owner() == player;
    let permissions: Vec<_> = cast_permissions(state)
        .iter()
        .filter(|permission| permission.covers(state, player, card))
        .collect();
    let instant = ep29_instant(state, card, &permissions);
    let ep29_paid_flash = ep29_paid_flash(state, player, &permissions, !instant);
    let mut ways = Vec::new();
    let printed = card.card().mana_cost.as_ref();
    // Cast for its mana cost from a hand, or from the zone a permission names, which may add costs.
    let own = in_hand || from_command || on_adventure || by_aftermath || by_prepared;
    let by_permission: Vec<&Cast> = permissions
        .iter()
        .copied()
        .filter(|permission| permission.adds_to_printed(zone_kind(zone)))
        .collect();
    let paid_flash = ep29_paid_flash.is_some();
    let added = if own {
        Some(ep29_paid_flash.unwrap_or_default())
    } else {
        permit_costs::added(by_permission.iter().copied())
            .map(|added| added.and(ep29_paid_flash.unwrap_or_default()))
    };
    // A cost paid rather than the mana cost is open wherever the card is cast for its mana cost.
    let here = added.is_some();
    let beside = if own { None } else { added.clone() };
    if let Some(cost) = printed
        && let Some(added) = added
    {
        let mut way = added.onto(
            printed_way(card.card(), cost, instant || paid_flash),
            printed,
        );
        if paid_flash {
            let whole = way.cost(printed).unwrap_or(ManaCost::ZERO);
            way.label = format!("Cast with flash for {}", cost_words(&whole, &way.parts));
        }
        ways.push(way);
    }
    ways.extend(rather_way(state, player, card, &permissions, instant));
    let free_permissions = permissions
        .iter()
        .copied()
        .filter(|permission| permission.free);
    if free_permissions.clone().next().is_some() {
        let instant = instant || free_permissions.clone().any(|permission| permission.flash);
        ways.extend(
            permit_costs::added(free_permissions)
                .map(|added| added.onto(free_way(instant), printed)),
        );
    } else if !ways.is_empty()
        && let Some(way) = w14c_printed_alternative(state, player, card, (instant, closed))
    {
        ways.push(way);
    }
    let kept = crate::r110_foretell::r110_kept_keyword(state, id);
    let given = crate::spell_keywords::given_to_spell(state, player, id);
    let costs = mp5_two_costs::costs_among(state, id, kept.as_ref(), &given);
    for keyword in keywords_of(state, id) {
        ways.extend(crate::c9_emerge_ways::c9_emerge_ways(
            state, id, keyword, here, instant,
        ));
        if let Some(way) = keyword_way(state, player, id, keyword, (here, closed), instant) {
            mp5_two_costs::add(&mut ways, &costs, keyword, way);
        }
    }
    // A card foretold with a foretell cost it was only given is cast for the cost it kept (CR 702.143a).
    if let Some(kept) = kept
        && let Some(way) = keyword_way(state, player, id, &kept, (here, closed), instant)
    {
        mp5_two_costs::add(&mut ways, &costs, &kept, way);
    }
    ways.extend(r5510_given_emerge(state, id, &given, here, instant));
    mp5_two_costs::tell_apart(&mut ways, CastWay::Emerge);
    // An alternative cost a static ability gives the spell as it is cast ("Each creature spell you cast ... has blitz").
    for keyword in &given {
        if let Some(way) = keyword_way(state, player, id, keyword, (here, closed), instant) {
            mp5_two_costs::add(&mut ways, &costs, keyword, way);
        }
    }
    // A way that makes another spell of the card is open when a permission covers that spell (CR 601.3e, 702.103d): it is
    // asked below. One the card opens by itself follows and stays.
    if !own {
        ways.retain(|way| !way.alternative.is_some_and(remakes));
    }
    r282_ways(state, player, id, here, instant, &mut ways);
    // The back face of a card with disturb is cast from its graveyard (CR 702.146a).
    ways.extend(keywords::disturb::way(state, id, instant));
    ways.extend(alt_cast_ways(state, player, card, (here, closed), instant));
    if let Some(added) = beside {
        ways = ways
            .into_iter()
            .map(|way| crate::mp1_ways_anywhere::through(way, &added, printed))
            .collect();
    }
    if !own {
        ways.extend(permitted_as(
            state,
            player,
            card,
            face_down_ways(state, id, instant),
        ));
        for keyword in keywords_of(state, id) {
            ways.extend(permitted_as(
                state,
                player,
                card,
                keyword_way(state, player, id, keyword, (true, closed), instant).filter(|way| {
                    way.alternative
                        .is_some_and(|way| way != CastWay::FaceDown && remakes(way))
                }),
            ));
        }
    }
    ways.extend(prototype_instead(state, player, id, instant));
    ep24_rule_costs(state, player, id, &mut ways, printed);
    ways
}

/// "You may spend mana as though it were mana of any color" and "you may pay 2 life rather than {B}": the rules reach
/// every way of the cast.
/// Whether the card may be cast as an instant: an instant, a card a keyword gives that timing, or one a permission lets
/// be cast as though it had flash for no added cost.
fn ep29_instant(state: &GameState, card: &GameObject, permissions: &[&Cast]) -> bool {
    card.base_types().contains(CardType::Instant)
        || keywords::grants_instant_timing(state, card.id())
        || permissions
            .iter()
            .any(|p| p.clread16_flash_alone() && p.additional.is_none())
}

/// "You may cast this spell as though it had flash if you pay {2} more": when `player` could not cast a sorcery now, a cast
/// goes through such a permission and pays what it adds (CR 601.3b); `None` when no such permission is open. `open` is
/// false for a card that may be cast as an instant anyway.
fn ep29_paid_flash(
    state: &GameState,
    player: PlayerId,
    permissions: &[&Cast],
    open: bool,
) -> Option<Added> {
    if !open || sorcery_timing(state, player) {
        return None;
    }
    permit_costs::added(
        permissions
            .iter()
            .copied()
            .filter(|permission| permission.flash && permission.additional.is_some()),
    )
}

fn ep24_rule_costs(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    ways: &mut [Way],
    printed: Option<&ManaCost>,
) {
    for way in ways {
        let cost = way.cost(printed);
        // A next-spell rule lets any mana pay the mana cost itself, not a cost paid in its place.
        let cost = match way.alternative {
            None => {
                cost.map(|cost| crate::r112_next_spend::r112_mana_cost(state, player, id, cost))
            }
            Some(_) => cost,
        };
        let cost = cost.map(|cost| crate::rules::ep24_life_for_mana(state, player, cost));
        let cost = cost.map(|cost| crate::rules::r284_life_for_one(state, player, Some(id), cost));
        if cost != way.cost(printed) {
            way.mana = cost;
        }
    }
}

/// The ways the `AltCast` rules printed on the card give `player` now (CR 118.9): each names the zone the card is cast
/// from, a condition that holds for the caster, and what is paid in place of the mana cost. The list of castable cards and
/// the announcement both read this, so a card is offered exactly when its cost can be announced.
fn alt_cast_ways(
    state: &GameState,
    player: PlayerId,
    card: &GameObject,
    (anywhere, closed): (bool, bool),
    instant: bool,
) -> Vec<Way> {
    let zone = zone_kind(card.zone());
    let scope = Scope::announcing(state, player, card.reference());
    let mut found: Vec<Way> = Vec::new();
    let mut given = crate::spell_keywords::r6701_alt_casts_given(state, player, card.id());
    // The alternative costs a static ability gives the card where it is ("Artifact cards ... in your hand have warp").
    given.extend(
        ability_reader::abilities_of(state, card.id())
            .into_iter()
            .filter(|(address, _)| {
                matches!(address.source, crate::abilities::AbilitySource::Granted(_))
            })
            .map(|(_, body)| body),
    );
    for rule in ability_reader::printed_rules(card.card()).chain(given.iter()) {
        let Ability::AltCast {
            way,
            cost,
            from,
            condition,
            flash,
        } = &**rule
        else {
            continue;
        };
        let here = (*from == zone && (zone == ZoneKind::Hand || card.owner() == player))
            || (*from == ZoneKind::Hand
                && anywhere
                && crate::mp1_ways_anywhere::open_anywhere(*way))
            || (*from == ZoneKind::Hand
                && crate::r111_way_riders::r111_cast_from(state, player, card, *way, zone));
        let open = closed
            || condition
                .as_ref()
                .is_none_or(|held| scope.holds(held).unwrap_or(false));
        if !here || !open || found.iter().any(|seen| seen.alternative == Some(*way)) {
            continue;
        }
        let instant = instant || *flash;
        // An `{X}` of the cost ("Warp {X}{G}") is announced with the cast (`alternative_x`).
        let (mana, parts, x) = match cost {
            None => (ManaCost::default(), Vec::new(), 0),
            Some(cost) => match cast_cost_with_x(cost) {
                Some(paid) => paid,
                None => continue,
            },
        };
        let symbols = "{X}".repeat(usize::try_from(x).unwrap_or(0));
        found.push(Way {
            alternative: Some(*way),
            label: format!("{} {symbols}{}", way_label(*way), cost_words(&mana, &parts)),
            mana: Some(mana),
            instant,
            variant: 0,
            parts,
        });
    }
    found
}

/// The name a way of the `AltCast` table goes by in the list of ways.
const fn way_label(way: CastWay) -> &'static str {
    match way {
        CastWay::Warp => "Warp",
        CastWay::Surge => "Surge",
        CastWay::WebSlinging => "Web-slinging",
        CastWay::Impending => "Impending",
        CastWay::Sneak => "Sneak",
        _ => "Alternative cost",
    }
}

/// The way of casting a card without paying its mana cost (CR 118.9): no mana, and the other parts and the cost increases of
/// the cast stay.
/// The way to cast for the mana cost a permission puts in place of the printed one (airbend).
fn rather_way(
    state: &GameState,
    player: PlayerId,
    card: &GameObject,
    permissions: &[&Cast],
    instant: bool,
) -> Option<Way> {
    if let Some((cost, flash)) = permissions
        .iter()
        .find_map(|permission| Some((permission.instead.as_ref()?, permission.flash)))
    {
        return instead_way(state, player, card, cost, instant || flash);
    }
    let cost = permissions
        .iter()
        .find_map(|permission| permission.rather.as_ref())?;
    Some(Way {
        alternative: Some(CastWay::Alternative),
        label: format!("Cast for {cost}"),
        mana: Some(cost.clone()),
        instant,
        variant: 0,
        parts: Vec::new(),
    })
}

/// The way to cast `card` for `cost` rather than its mana cost (CR 118.9): "pay life equal to its mana value rather than
/// pay its mana cost". Each amount of the cost is counted now with the card as `This`; a cost the engine cannot pay as a
/// cast gives no way.
pub(crate) fn instead_way(
    state: &GameState,
    player: PlayerId,
    card: &GameObject,
    cost: &Cost,
    instant: bool,
) -> Option<Way> {
    let settled = settled_for(state, player, card, cost)?;
    let (mana, parts) = cast_cost(&crate::announce::required::r109_waterbend_as_mana(
        &settled,
    )?)?;
    Some(Way {
        alternative: Some(CastWay::Alternative),
        label: paid_label(&mana, &parts),
        mana: Some(mana),
        instant,
        variant: 0,
        parts,
    })
}

/// `cost` with each amount counted now for `player` with `card` as `This`; `None` for one that cannot be counted.
fn settled_for(
    state: &GameState,
    player: PlayerId,
    card: &GameObject,
    cost: &Cost,
) -> Option<Cost> {
    let scope = Scope::announcing(state, player, card.reference());
    let mut settled = cost.clone();
    for item in &mut settled.0 {
        if matches!(item, CostItem::OwnManaValue) {
            *item = CostItem::Mana(r400_generic(
                scope
                    .amount(&Amount::Stat {
                        of: mtg_cards::refs::Ref::This,
                        stat: mtg_cards::value::StatKind::ManaValue,
                    })
                    .ok()?,
            )?);
            continue;
        }
        let Some(amount) = item.amount_mut() else {
            continue;
        };
        if matches!(amount, Amount::Fixed(_) | Amount::X) {
            continue;
        }
        let number = i32::try_from(scope.amount(amount).ok()?.max(0)).ok()?;
        *amount = Amount::Fixed(number);
    }
    Some(settled)
}

/// How much generic mana `player` waterbends to cast the card `id` the way `way`, where a permission has it cast "by
/// waterbending {X} rather than paying its mana cost": artifacts and creatures may tap for it (CR 701.67b). `None` for a
/// way that waterbends nothing.
pub(crate) fn waterbent(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    way: Option<CastWay>,
) -> Option<u32> {
    if way != Some(CastWay::Alternative) {
        return None;
    }
    let card = state.object(id)?;
    let cost = cast_permissions(state)
        .iter()
        .filter(|permission| permission.instead.is_some())
        .find(|permission| permission.covers(state, player, card))?
        .instead
        .as_ref()?;
    if !cost
        .0
        .iter()
        .any(|item| matches!(item, CostItem::Waterbend(_)))
    {
        return None;
    }
    settled_for(state, player, card, cost)?
        .0
        .iter()
        .find_map(|item| match item {
            CostItem::Waterbend(Amount::Fixed(number)) => u32::try_from(*number).ok(),
            _ => None,
        })
}

/// `count` generic mana as a cost ("pay {X} ..., where X is that spell's mana value"): none for a negative count.
fn r400_generic(count: i64) -> Option<mtg_cards::mana::ManaCostX> {
    let count = u32::try_from(count).ok()?;
    format!("{{{count}}}").parse().ok()
}

fn free_way(instant: bool) -> Way {
    Way {
        alternative: Some(CastWay::Free),
        label: "Cast without paying its mana cost".to_owned(),
        mana: Some(ManaCost::default()),
        instant,
        variant: 0,
        parts: Vec::new(),
    }
}

/// The mark in `Way::variant` of a prototyped spell cast without paying its mana cost (CR 718.3b).
pub(crate) const PROTOTYPE_FREE: u8 = 1 << 7;

/// The mark in `Way::variant` of a prototyped spell cast for a cost a permission puts in place of its mana cost.
pub(crate) const PROTOTYPE_RATHER: u8 = PROTOTYPE_FREE | 1 << 6;

/// The way of casting a card with prototype as a prototyped spell without paying its mana cost: that is no alternative cost
/// of its own, so a free cast is one of the card or of its prototype (CR 718.3b).
fn prototype_free_way(state: &GameState, id: ObjectId, instant: bool) -> Option<Way> {
    keywords_of(state, id)
        .into_iter()
        .any(|keyword| matches!(keyword, Keyword::Prototype { .. }))
        .then(|| Way {
            alternative: Some(CastWay::Prototype),
            label: "Prototype without paying its mana cost".to_owned(),
            variant: PROTOTYPE_FREE,
            ..free_way(instant)
        })
}

/// The ways of casting the card as a prototyped spell through the permissions that cover that spell and put another cost in
/// place of its mana cost: for nothing, with what they add, or for the cost they name (As Foretold, Fist of Suns).
fn prototype_instead(state: &GameState, player: PlayerId, id: ObjectId, instant: bool) -> Vec<Way> {
    let permissions = cast_permissions(state);
    if !permissions
        .iter()
        .any(|cast| cast.free || cast.instead.is_some() || cast.rather.is_some())
    {
        return Vec::new();
    }
    let Some(way) = prototype_free_way(state, id, instant) else {
        return Vec::new();
    };
    let Some(view) = as_cast(state, id, way.alternative) else {
        return Vec::new();
    };
    let (Some(spell), Some(card)) = (view.object(id), state.object(id)) else {
        return Vec::new();
    };
    let open: Vec<&Cast> = permissions
        .iter()
        .filter(|permission| permission.covers(&view, player, spell))
        .collect();
    let free: Vec<&Cast> = open
        .iter()
        .copied()
        .filter(|permission| permission.free)
        .collect();
    let mut ways = Vec::new();
    if !free.is_empty() {
        let instant = instant || free.iter().any(|permission| permission.flash);
        ways.extend(
            permit_costs::added(free)
                .map(|added| added.onto(Way { instant, ..way }, card.card().mana_cost.as_ref())),
        );
    }
    ways.extend(
        rather_way(&view, player, spell, &open, instant).map(|way| Way {
            alternative: Some(CastWay::Prototype),
            label: way.label.replacen("Cast", "Prototype", 1),
            variant: PROTOTYPE_RATHER,
            ..way
        }),
    );
    ways
}

/// The printed alternative cost of the card that is open to `player` now (CR 118.9): "you may cast this spell without
/// paying its mana cost" or "you may sacrifice a Mountain rather than pay this spell's mana cost" whose condition holds
/// for them, the free cast first. It replaces the mana cost, so it adds a way only where the card is cast for that cost.
fn w14c_printed_alternative(
    state: &GameState,
    player: PlayerId,
    card: &GameObject,
    (instant, closed): (bool, bool),
) -> Option<Way> {
    let scope = Scope::announcing(state, player, card.reference());
    let open: Vec<Option<&Cost>> = ability_reader::printed_rules(card.card())
        .filter_map(|rule| match &**rule {
            Ability::FreeCast { condition, cost }
                if closed
                    || condition
                        .as_ref()
                        .is_none_or(|held| scope.holds(held).unwrap_or(false)) =>
            {
                Some(cost.as_ref())
            }
            _ => None,
        })
        .collect();
    if open.contains(&None) {
        return Some(free_way(instant));
    }
    // A pick by the X the spell announces ("a red card with mana value X") is paid once X is.
    let (mana, parts) = open
        .into_iter()
        .flatten()
        .find_map(|cost| cast_cost_counting(cost, true))?;
    Some(Way {
        alternative: Some(CastWay::Free),
        label: paid_label(&mana, &parts),
        mana: Some(mana),
        instant,
        variant: 0,
        parts,
    })
}

/// The alternative cost the keyword gives the card `id` for casting it where it is, when it gives one; `here` says whether
/// the card can be cast for its mana cost from there, `closed` whether a way whose turn or host is not there counts too.
// One arm for each keyword that gives an alternative cost.
#[allow(clippy::too_many_lines)]
fn keyword_way(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    keyword: &Keyword,
    (here, closed): (bool, bool),
    instant: bool,
) -> Option<Way> {
    let zone = state.object(id)?.zone();
    let in_graveyard = matches!(zone, Zone::Graveyard(_));
    let (way, name, cost, from_here) = match keyword {
        Keyword::Flashback(cost) => (CastWay::Flashback, "Flashback", cost, in_graveyard),
        Keyword::Escape(cost) => (CastWay::Escape, "Escape", cost, in_graveyard),
        // Only instant and sorcery spells are cast with beam me up.
        Keyword::R116BeamMeUp(cost) => (
            CastWay::R116BeamMeUp,
            "Beam me up",
            cost,
            in_graveyard && r116_instant_or_sorcery(state, id),
        ),
        Keyword::JumpStart if in_graveyard => {
            return discard_way(state, id, CastWay::JumpStart, instant);
        }
        Keyword::Retrace if in_graveyard => {
            return discard_way(state, id, CastWay::Retrace, instant);
        }
        Keyword::Evoke(cost) => (CastWay::Evoke, "Evoke", cost, here),
        Keyword::Overload(cost) => (CastWay::Overload, "Overload", cost, here),
        Keyword::Cleave { cost, .. } => (CastWay::Cleave, "Cleave", cost, here),
        Keyword::Dash(cost) => (CastWay::Dash, "Dash", cost, here && is_creature(state, id)),
        Keyword::Bestow(cost) => (
            CastWay::Bestow,
            "Bestow",
            cost,
            here && is_creature(state, id),
        ),
        Keyword::Blitz(cost) => (
            CastWay::Blitz,
            "Blitz",
            cost,
            here && is_creature(state, id),
        ),
        // Offered only with a creature to merge with (CR 702.140a).
        Keyword::Mutate(cost) => (
            CastWay::Mutate,
            "Mutate",
            cost,
            here && is_creature(state, id) && (closed || merged::announceable(state, player, id)),
        ),
        Keyword::Prowl(cost) => (
            CastWay::Prowl,
            "Prowl",
            cost,
            here && (closed || prowl_open(state, player, id)),
        ),
        // Cast from the graveyard in the turn its owner discarded the card; the timing of the card still applies (CR 702.190a).
        Keyword::Mayhem(cost) => (
            CastWay::Mayhem,
            "Mayhem",
            cost,
            in_graveyard && state.discarded_this_turn(player, id),
        ),
        // Open in a turn in which an opponent of the caster lost life (CR 702.137a).
        Keyword::Spectacle(cost) => (
            CastWay::Spectacle,
            "Spectacle",
            cost,
            here && (closed || state.opponent_lost_life(player)),
        ),
        // Open in a turn in which an Assassin or a commander of the caster dealt combat damage to a player (CR 702.173a).
        Keyword::Freerunning(cost) => (
            CastWay::Freerunning,
            "Freerunning",
            cost,
            here && (closed || state.freerunning_open(player)),
        ),
        Keyword::Awaken { cost, .. } => (CastWay::Awaken, "Awaken", cost, here),
        Keyword::Prototype { cost, .. } => (CastWay::Prototype, "Prototype", cost, here),
        Keyword::Morph(_) | Keyword::Megamorph(_) | Keyword::Disguise(_) if here => {
            let instant = instant_in(state, player, id, CastWay::FaceDown, instant);
            return Some(face_down_way(instant));
        }
        Keyword::Plot(_) => return plot_way(state, player, id),
        Keyword::Foretell(cost) => (
            CastWay::Foretold,
            "Foretell",
            cost,
            foretold_before_now(state, player, id),
        ),
        _ => return None,
    };
    if !from_here {
        return None;
    }
    let instant = instant_in(state, player, id, way, instant);
    // Beam me up adds the return of a creature to its cost.
    let beamed;
    let cost = if way == CastWay::R116BeamMeUp {
        beamed = keywords::r116_beam_me_up::r116_beam_cost(cost);
        &beamed
    } else {
        cost
    };
    // Overload and foretell are paid with mana alone. An `{X}` of the cost is announced as the spell is cast.
    let mut cost_x = 0;
    let (mana, parts) = if way == CastWay::Flashback {
        // A flashback part may count the X the spell announces ("Discard X cards"): it takes the spell's X.
        cost_x = cast_cost_x(cost, true)?.2;
        cast_cost_mana(cost, true)?
    } else if matches!(
        way,
        CastWay::Evoke
            | CastWay::Escape
            | CastWay::Dash
            | CastWay::Bestow
            | CastWay::Blitz
            | CastWay::Prowl
            | CastWay::Spectacle
            | CastWay::Mayhem
            | CastWay::Mutate
            | CastWay::R116BeamMeUp
            | CastWay::Prototype
    ) {
        // A part that counts X is paid at the X of the mana cost, announced for the cast (Conflagrate's flashback).
        let counted = state.object(id)?.card().x_in_cost > 0;
        cost_x = cast_cost_x(cost, counted)?.2;
        cast_cost_mana(cost, counted)?
    } else if matches!(
        way,
        CastWay::Cleave | CastWay::Freerunning | CastWay::Foretold
    ) {
        // A cleave, freerunning or foretell cost may hold `{X}`, announced as the spell is cast (`alternative_x`).
        let (mana, parts, x) = cast_cost_with_x(cost).filter(|(_, parts, _)| parts.is_empty())?;
        cost_x = x;
        (mana, parts)
    } else {
        (mana_only(cost)?, Vec::new())
    };
    let x = "{X}".repeat(usize::try_from(cost_x).unwrap_or(0));
    let made = Way {
        alternative: Some(way),
        label: format!("{name} {x}{}", cost_words(&mana, &parts)),
        mana: Some(mana),
        instant,
        variant: 0,
        parts,
    };
    Some(if instant {
        made
    } else {
        ce8_paid_flash(state, player, id, made)
    })
}

/// The way with the cost paid too that lets the card be cast as though it had flash, while no sorcery could be cast.
fn ce8_paid_flash(state: &GameState, player: PlayerId, id: ObjectId, way: Way) -> Way {
    if !cast_permissions(state)
        .iter()
        .any(|permission| permission.flash && permission.additional.is_some())
    {
        return way;
    }
    let Some(card) = state.object(id) else {
        return way;
    };
    let permissions: Vec<&Cast> = cast_permissions(state)
        .iter()
        .filter(|permission| permission.covers(state, player, card))
        .collect();
    match ep29_paid_flash(state, player, &permissions, true) {
        Some(added) => Way {
            instant: true,
            ..added.onto(way, None)
        },
        None => way,
    }
}

/// The one way a land card is cast: face down, when it has morph, megamorph or disguise, from its owner's hand or through a
/// permission.
fn face_down_only(state: &GameState, player: PlayerId, card: &GameObject) -> Vec<Way> {
    if card.zone() == Zone::Hand(player) {
        return face_down_ways(state, card.id(), false)
            .into_iter()
            .collect();
    }
    permitted_as(state, player, card, face_down_ways(state, card.id(), false))
}

/// Whether the card has a keyword that lets it be cast face down.
fn lies_down(state: &GameState, id: ObjectId) -> bool {
    keywords_of(state, id).into_iter().any(|keyword| {
        matches!(
            keyword,
            Keyword::Morph(_) | Keyword::Megamorph(_) | Keyword::Disguise(_)
        )
    })
}

/// The way of casting the card face down, when a keyword gives it one.
fn face_down_ways(state: &GameState, id: ObjectId, instant: bool) -> Option<Way> {
    lies_down(state, id).then(|| face_down_way(instant))
}

/// Whether the spell cast in `way` is another one than the card: a colorless 2/2 creature face down, an Aura bestowed, of
/// other cost, color and size prototyped (CR 708.4, 702.103d, 718.3a).
const fn remakes(way: CastWay) -> bool {
    matches!(
        way,
        CastWay::FaceDown | CastWay::Bestow | CastWay::Prototype
    )
}

/// `way`, which remakes the spell, through the permissions that open the card's zone for its mana cost: each is asked
/// about the spell the way makes, and what they add is paid.
fn permitted_as(
    state: &GameState,
    player: PlayerId,
    card: &GameObject,
    way: Option<Way>,
) -> Vec<Way> {
    let through = || {
        let way = way?;
        let zone = zone_kind(card.zone());
        let open: Vec<&Cast> = cast_permissions(state)
            .iter()
            .filter(|permission| permission.adds_to_printed(zone))
            .collect();
        if open.is_empty() {
            return None;
        }
        let view = as_cast(state, card.id(), way.alternative)?;
        let spell = view.object(card.id())?;
        let added = permit_costs::added(
            open.into_iter()
                .filter(|permission| permission.covers(&view, player, spell)),
        )?;
        let printed = card.card().mana_cost.as_ref();
        Some(crate::mp1_ways_anywhere::through(way, &added, printed))
    };
    through().into_iter().collect()
}

/// The way of casting a card with morph, megamorph or disguise face down as a 2/2 creature spell for {3} (CR 702.37c, 702.168a).
fn face_down_way(instant: bool) -> Way {
    let cost = face_down::cast_cost();
    Way {
        alternative: Some(CastWay::FaceDown),
        label: format!("Cast face down for {cost}"),
        mana: Some(cost),
        instant,
        variant: 0,
        parts: Vec::new(),
    }
}

/// Jump-start (CR 702.133) and retrace (CR 702.81): the card is cast from a graveyard for its mana cost and the discard of a
/// card, a land card for retrace. Nothing replaces the mana cost, so its X is announced as for a card cast from a hand.
fn discard_way(state: &GameState, id: ObjectId, way: CastWay, instant: bool) -> Option<Way> {
    let printed = state.object(id)?.card().mana_cost.as_ref()?;
    let (name, filter, words) = if way == CastWay::Retrace {
        (
            "Retrace",
            Some(Selector(vec![Pred::Type(CardType::Land)])),
            "discard a land card",
        )
    } else {
        ("Jump-start", None, "discard a card")
    };
    let price = Price::announced(&Cost(vec![CostItem::Discard {
        count: Amount::one(),
        filter,
    }]))
    .ok()?;
    Some(Way {
        alternative: Some(way),
        label: format!("{name} {printed}, {words}"),
        mana: None,
        instant,
        variant: 0,
        parts: price.parts,
    })
}

/// Whether the card `id` is a creature card: dash is an alternative cost for a creature spell only (CR 702.109a).
fn r116_instant_or_sorcery(state: &GameState, id: ObjectId) -> bool {
    state.object(id).is_some_and(|card| {
        let types = card.base_types();
        types.contains(CardType::Instant) || types.contains(CardType::Sorcery)
    })
}

fn is_creature(state: &GameState, id: ObjectId) -> bool {
    state
        .object(id)
        .is_some_and(|card| card.base_types().contains(CardType::Creature))
}

/// Whether a creature `player` controlled dealt combat damage to a player this turn and shared a creature type with the card
/// `id` (CR 702.76a).
fn prowl_open(state: &GameState, player: PlayerId, id: ObjectId) -> bool {
    let (types, every_type) = crate::characteristics::creature_types(state, id);
    state.dealt_combat_damage_with(player, &types, every_type)
}

/// Whether `player` foretold the card `id` on an earlier turn and it still lies face down in exile (CR 702.143a): the cast
/// for its foretell cost is open to them then, and never on the turn it was foretold in.
fn foretold_before_now(state: &GameState, player: PlayerId, id: ObjectId) -> bool {
    state.object(id).is_some_and(|card| {
        card.zone() == Zone::Exile
            && card.owner() == player
            && matches!(card.face_down(), Some(FaceDown::Foretold { turn }) if turn < state.turn().number())
    })
}

/// The ways of the r28-2 pieces: a card an effect plotted is cast as a plotted card is, with or without plot
/// (CR 702.170d), and the back face of a card with More Than Meets the Eye is cast from its owner's hand (CR 702.162a).
fn r282_ways(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    here: bool,
    instant: bool,
    ways: &mut Vec<Way>,
) {
    if !ways
        .iter()
        .any(|way| way.alternative == Some(CastWay::Plotted))
        && let Some(way) = plot_way(state, player, id)
    {
        ways.push(way);
    }
    ways.extend(keywords::r282_more_than_meets::way(
        state, id, here, instant,
    ));
}

/// The free cast of a plotted card as a sorcery (CR 702.170a), open on a later turn than the plot.
fn plot_way(state: &GameState, player: PlayerId, id: ObjectId) -> Option<Way> {
    plotted_before_now(state, player, id).then(|| Way {
        alternative: Some(CastWay::Plotted),
        label: "Cast without paying its mana cost".to_owned(),
        mana: Some(ManaCost::default()),
        instant: false,
        variant: 0,
        parts: Vec::new(),
    })
}

/// Whether `player` plotted the card `id` on an earlier turn and it still lies in exile (CR 702.170a): the free cast is open
/// to them then, and never on the turn it was plotted in.
fn plotted_before_now(state: &GameState, player: PlayerId, id: ObjectId) -> bool {
    state.object(id).is_some_and(|card| {
        card.zone() == Zone::Exile
            && card.owner() == player
            && card
                .plotted()
                .is_some_and(|turn| turn < state.turn().number())
    })
}

/// The way `player` casts the card `id` when a resolution lets them (CR 608.2g): for its mana cost, or without paying it.
/// A land cannot be cast, nor can a card that is on the battlefield or the stack. The way takes the required additional
/// costs of the card.
pub(crate) fn granted_ways(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    granted: &Granted,
) -> Vec<Way> {
    with_required(
        state,
        player,
        id,
        allowed(
            state,
            player,
            id,
            granted_with_added(state, player, id, granted),
        ),
    )
}

/// The state with the card `id` as the spell it is when cast in `way`, for the rules that ask about the spell (CR 601.3e): an Aura when
/// bestowed, a 2/2 creature when face down, with the prototype values when prototyped. `None` for a way that leaves the
/// card as it is.
pub(crate) fn as_cast(state: &GameState, id: ObjectId, way: Option<CastWay>) -> Option<GameState> {
    match way? {
        CastWay::FaceDown => face_down::laid_down(state, id),
        way @ (CastWay::Bestow | CastWay::Prototype) => {
            let mut view = state.clone();
            view.objects.get_mut(&id)?.choices.way = Some(way);
            Some(view)
        }
        _ => None,
    }
}

/// Those of `ways` that no rule in force forbids: each is judged as the spell it makes of the card, with X open when the
/// way announces one and 0 when it does not (CR 601.3a, 107.3b).
fn allowed(state: &GameState, player: PlayerId, id: ObjectId, mut ways: Vec<Way>) -> Vec<Way> {
    if ways.is_empty() || !crate::prohibit::limits_casts(state) {
        return ways;
    }
    let printed_x = state
        .object(id)
        .map_or(0, |card| u32::from(card.card().x_in_cost));
    ways.retain(|way| {
        let symbols = way
            .alternative
            .filter(|way| way.replaces_cost())
            .map_or(printed_x, |kind| {
                alternative_x(state, player, id, kind, way.variant)
            });
        let view = as_cast(state, id, way.alternative);
        !crate::prohibit::forbidden(
            view.as_ref().unwrap_or(state),
            crate::prohibit::Doing::Cast {
                player,
                card: id,
                x: (symbols == 0).then_some(0),
            },
        )
    });
    ways
}

/// Whether the card may be cast in `way` as an instant, `plain` being the answer for the card as it is: a permission is asked
/// about the spell the way makes of it (CR 601.3b).
fn instant_in(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    way: CastWay,
    plain: bool,
) -> bool {
    if !cast_permissions(state)
        .iter()
        .any(|permission| permission.flash)
    {
        return plain;
    }
    let Some(view) = as_cast(state, id, Some(way)) else {
        return plain;
    };
    let Some(spell) = view.object(id) else {
        return plain;
    };
    let permissions: Vec<_> = cast_permissions(state)
        .iter()
        .filter(|permission| permission.covers(&view, player, spell))
        .collect();
    ep29_instant(&view, spell, &permissions)
}

/// The ways of a granted cast with what the effect has its caster pay in addition (CR 601.2f): none when that cost is no
/// cost of a cast.
fn granted_with_added(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    granted: &Granted,
) -> Vec<Way> {
    let ways = granted_before_required(state, player, id, granted);
    let Some(cost) = &granted.additional else {
        return ways;
    };
    let printed = state
        .object(id)
        .and_then(|card| card.card().mana_cost.as_ref());
    let Some(added) = permit_costs::of_cost(cost) else {
        return Vec::new();
    };
    ways.into_iter()
        .map(|way| added.clone().onto(way, printed))
        .collect()
}

/// The ways of [`granted_ways`] before what the effect adds and what the card requires: a cost paid rather than the mana
/// cost is the one way.
fn granted_before_required(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    granted: &Granted,
) -> Vec<Way> {
    let (free, way) = (granted.free, granted.way);
    let Some(card) = state.object(id) else {
        return Vec::new();
    };
    let castable = (card.kind() == ObjectKind::Card || card.is_card_copy())
        && !card.base_types().contains(CardType::Land)
        && !matches!(card.zone(), Zone::Battlefield | Zone::Stack);
    if !castable
        || both_halves(card)
        || (aftermath::has(state, id) && !matches!(card.zone(), Zone::Graveyard(_)))
    {
        return Vec::new();
    }
    if let Some(named @ (CastWay::Madness | CastWay::Miracle | CastWay::R122SuspendCost)) = way {
        // Miracle is cast from the hand the card was drawn into (CR 702.94a).
        if matches!(named, CastWay::Miracle | CastWay::R122SuspendCost)
            && !matches!(card.zone(), Zone::Hand(_))
        {
            return Vec::new();
        }
        // A card with two different costs of the keyword may be cast for either.
        let costs = mp5_two_costs::costs(state, player, id);
        let mut ways = Vec::new();
        for keyword in keywords_of(state, id) {
            let Some((mana, parts, x)) =
                mp5_two_costs::cost_for(keyword, named).and_then(|cost| cast_cost_x(cost, false))
            else {
                continue;
            };
            let way = Way {
                alternative: Some(named),
                label: format!(
                    "{} {}{}",
                    way_name(named),
                    "{X}".repeat(usize::try_from(x).unwrap_or(0)),
                    cost_words(&mana, &parts)
                ),
                mana: Some(mana),
                instant: true,
                variant: 0,
                parts,
            };
            mp5_two_costs::add(&mut ways, &costs, keyword, way);
        }
        return ways;
    }
    if let Some(cost) = &granted.rather {
        return instead_way(state, player, card, cost, true)
            .into_iter()
            .collect();
    }
    if free {
        let whole = Way {
            alternative: Some(way.unwrap_or(CastWay::Free)),
            ..free_way(true)
        };
        let prototype = (way.is_none() && granted.allows_form(Granted::PROTOTYPE))
            .then(|| prototype_free_way(state, id, true))
            .flatten();
        return (prototype.is_none() || granted.allows_form(None))
            .then_some(whole)
            .into_iter()
            .chain(prototype)
            .collect();
    }
    card.card()
        .mana_cost
        .as_ref()
        .map(|cost| Way {
            alternative: None,
            label: format!("Cast for {}", printed_cost(card.card(), cost)),
            mana: None,
            instant: true,
            variant: 0,
            parts: Vec::new(),
        })
        .into_iter()
        .collect()
}

/// The time counters and the mana of the suspend cost of the card `id` (CR 702.62), when the cost is paid with mana alone.
pub(crate) fn suspend_of(state: &GameState, id: ObjectId) -> Option<(u32, ManaCost)> {
    keywords_of(state, id)
        .into_iter()
        .find_map(|keyword| {
            let Keyword::Suspend { time, cost } = keyword else {
                return None;
            };
            Some((*time, mana_only(cost)?))
        })
        // Suspend X is judged at the least X it allows.
        .or_else(|| {
            suspend_x_of(state, id).map(|(mana, symbols, least)| {
                (
                    0,
                    mana.with(mtg_core::mana::ManaSymbol::Generic(symbols * least)),
                )
            })
        })
}

/// Suspend X (CR 702.62a, "Suspend X—{X}{3}{U}. X can't be 0."): a suspend keyword with no fixed number of time counters
/// and an `{X}` in its cost. The mana without the X, how many `{X}` it holds and the least X; `None` for another suspend.
pub(crate) fn suspend_x_of(state: &GameState, id: ObjectId) -> Option<(ManaCost, u32, u32)> {
    keywords_of(state, id).into_iter().find_map(|keyword| {
        let Keyword::Suspend { time: 0, cost } = keyword else {
            return None;
        };
        let price = Price::announced(cost).ok()?;
        if price.x == 0 || price.tap || price.moves_source() || !price.parts.is_empty() {
            return None;
        }
        let least = cost
            .0
            .iter()
            .find_map(|item| match item {
                CostItem::XAtLeast(least) => Some(*least),
                _ => None,
            })
            .unwrap_or(0);
        Some((price.mana.unwrap_or_default(), price.x, least))
    })
}

/// Whether `player` can suspend the card `id` now: it is in their hand and could be cast at this time (CR 702.62a, whether
/// or not it has a legal target), and they can pay the suspend cost with the mana that floats and what they control.
pub(crate) fn can_suspend(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    pool: &ManaPool,
    sources: &[ManaOption],
    life: i32,
) -> bool {
    let Some(card) = state.object(id) else {
        return false;
    };
    let Some((_, cost)) = suspend_of(state, id) else {
        return false;
    };
    if card.kind() != ObjectKind::Card
        || card.base_types().contains(CardType::Land)
        || card.zone() != Zone::Hand(player)
        // A card that can't be cast can't be suspended either (CR 702.62a).
        || keywords::split_second_on_stack(state)
        || crate::w17b_statics::w17b_cant_cast(state, player)
        || cast_ban(state, player, id).is_some()
    {
        return false;
    }
    let instant = card.base_types().contains(CardType::Instant)
        || keywords::grants_instant_timing(state, id)
        || cast_permissions(state).iter().any(|permission| {
            permission.clread16_flash_alone() && permission.covers(state, player, card)
        });
    (instant || sorcery_timing(state, player))
        && can_afford(
            &cost,
            pool,
            &for_card(state, sources, id),
            life,
            &Spend::other().r111_by(state, player),
        )
}

/// The mana the special action of foretell costs its owner for the card `id` (CR 702.143a), when it has the keyword: {2}
/// with the changes of foretelling costs in play.
pub(crate) fn foretell_action_cost(state: &GameState, id: ObjectId) -> Option<ManaCost> {
    let owner = state.object(id)?.owner();
    keywords_of(state, id)
        .into_iter()
        .any(|keyword| matches!(keyword, Keyword::Foretell(_)))
        .then(|| crate::r110_foretell::r110_action_cost(state, owner, id))
}

/// Whether `player` can foretell the card `id` now: it is in their hand, it is their turn, and they can pay {2} with the
/// mana that floats and what they control (CR 702.143a). Priority is theirs when the options are asked, and the timing is
/// any time during their turn, so the step and the stack do not matter.
pub(crate) fn can_foretell(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    pool: &ManaPool,
    sources: &[ManaOption],
    life: i32,
) -> bool {
    let Some(card) = state.object(id) else {
        return false;
    };
    let Some(cost) = foretell_action_cost(state, id) else {
        return false;
    };
    card.kind() == ObjectKind::Card
        && card.zone() == Zone::Hand(player)
        && crate::r110_foretell::r110_may_foretell_now(state, player)
        && can_afford(
            &cost,
            pool,
            &for_card(state, sources, id),
            life,
            &Spend::special(mtg_cards::spend::SpecialAction::Foretell).r111_by(state, player),
        )
}

/// The mana the special action of plot costs for the card `id` (CR 702.170a): the plot cost, when it has the keyword and the
/// cost is mana alone.
pub(crate) fn plot_action_cost(state: &GameState, id: ObjectId) -> Option<ManaCost> {
    keywords_of(state, id).into_iter().find_map(|keyword| {
        let Keyword::Plot(cost) = keyword else {
            return None;
        };
        mana_only(cost).map(|cost| crate::r6018_plot_less::r6018_plot_cost(state, id, cost))
    })
}

/// The cards of `hand` that `player` can plot now.
pub(crate) fn plottable(
    state: &GameState,
    player: PlayerId,
    hand: &[ObjectId],
    pool: &ManaPool,
    sources: &[ManaOption],
    life: i32,
) -> Vec<ObjectId> {
    hand.iter()
        .copied()
        .chain(crate::r111_plot_top::r111_plottable_top(state, player))
        .filter(|id| can_plot(state, player, *id, pool, sources, life))
        .collect()
}

/// Whether `player` can plot the card `id` now: it is in their hand, they can cast a sorcery now and can pay the plot
/// cost (CR 702.170a).
pub(crate) fn can_plot(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    pool: &ManaPool,
    sources: &[ManaOption],
    life: i32,
) -> bool {
    let Some(card) = state.object(id) else {
        return false;
    };
    let Some(cost) = plot_action_cost(state, id) else {
        return false;
    };
    card.kind() == ObjectKind::Card
        && (card.zone() == Zone::Hand(player)
            || crate::r111_plot_top::r111_may_plot_from_top(state, player, id))
        && sorcery_timing(state, player)
        && can_afford(
            &cost,
            pool,
            &for_card(state, sources, id),
            life,
            &Spend::other().r111_by(state, player),
        )
}

/// Whether `player` can turn the face-down permanent `id` face up now: they control it and can pay one of its costs (CR
/// 702.37e). It is a special action, so the timing is any time they have priority.
pub(crate) fn can_turn_up(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    pool: &ManaPool,
    sources: &[ManaOption],
    life: i32,
) -> bool {
    // Most permanents are face up, which is asked before the layers are.
    state
        .object(id)
        .is_some_and(|object| object.face_down().is_some())
        && controller_of(state, id) == Some(player)
        && face_down::turn_ups(state, id)
            .iter()
            .any(|up| crate::mp6_turn_up::can_pay(state, (player, id), up, (pool, sources, life)))
}

/// The way and the mana, in words, of the madness or miracle cost of the card `id` (CR 702.35, 702.94) when a resolution
/// casts it in that way and the card has a cost the engine pays; a miracle cost with `{X}` names them first.
pub(crate) fn alternative_cost(
    state: &GameState,
    id: ObjectId,
    way: Option<CastWay>,
) -> Option<(CastWay, String)> {
    let way = way.filter(|way| {
        matches!(
            way,
            CastWay::Madness | CastWay::Miracle | CastWay::R122SuspendCost
        )
    })?;
    let costs: Vec<String> = mp5_two_costs::costs(
        state,
        state.object(id).map_or(PlayerId(0), GameObject::owner),
        id,
    )
    .iter()
    .filter(|(own, _)| *own == way)
    .filter_map(|(_, cost)| cast_cost_x(cost, false))
    .map(|(mana, _, x)| format!("{}{mana}", "{X}".repeat(usize::try_from(x).unwrap_or(0))))
    .collect();
    (!costs.is_empty()).then(|| (way, costs.join(" or ")))
}

/// The name a cost-bearing way goes by in a label.
const fn way_name(way: CastWay) -> &'static str {
    match way {
        CastWay::Miracle => "Miracle",
        CastWay::R122SuspendCost => "Suspend",
        _ => "Madness",
    }
}

/// Whether a resolution can have `player` cast the card `id` now: its targets can be announced and, unless it is cast
/// free, the mana can be paid with what floats and what they control. Cost increases count even for a free cast.
pub(crate) fn grantable(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    granted: &Granted,
) -> bool {
    // Players cannot cast spells while a spell with split second is on the stack, whatever lets them (CR 702.61a, 101.2).
    if crate::keywords::split_second_on_stack(state)
        || crate::w17b_statics::w17b_cant_cast(state, player)
    {
        return false;
    }
    if faces::is_multi_face(state, id) {
        return !faces::grantable_faces(state, player, id, granted).is_empty();
    }
    if granted.transformed || !granted.allows(None) {
        return false;
    }
    grantable_as_is(state, player, id, granted)
}

/// [`grantable`] for the card as it stands: a card with several faces is judged as the face it is in use as.
pub(crate) fn grantable_as_is(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    granted: &Granted,
) -> bool {
    let Some(card) = state.object(id) else {
        return false;
    };
    let Some(seat) = state.player(player) else {
        return false;
    };
    // What the card says of when it is cast holds for a cast an effect grants too (CR 601.3).
    if !w17c_cast_only_holds(state, player, card) {
        return false;
    }
    let all = mana_options(state, player);
    let sources = for_card(state, &all, id);
    let spend = Spend::for_spell(state, id, player, card.card().x_in_cost > 0);
    let base = help::offered(state, player, id, &[], None);
    granted_ways(state, player, id, granted).iter().any(|way| {
        let help = help_in(state, player, id, &base, way);
        let any = AnyMana::of(state, player, id, granted.spend_as, !help.is_empty());
        let spend = any.spend(spend.clone());
        let paid = |cost: &ManaCost| {
            announce::payable(
                state,
                player,
                id,
                (
                    way.alternative.is_some_and(CastWay::replaces_cost),
                    way.alternative,
                ),
                cost,
                |total, more| {
                    let life =
                        crate::r4707_pay_costs::r4707_phyrexian_life(state, player, seat.life());
                    can_afford_with(
                        &any.cost(total),
                        seat.mana(),
                        &sources,
                        help.help(),
                        life,
                        &spend.taking_more(more, total),
                    )
                },
            )
        };
        let cost = way
            .cost(card.card().mana_cost.as_ref())
            .map(|cost| crate::c9_emerge_ways::c9_emerge_offered(state, player, id, way, cost));
        parts_payable(state, player, id, &way.parts)
            && cost.is_some_and(|cost| {
                paid(&cost)
                    && targets_open(state, player, id, way.alternative, |more| {
                        paid(&with(&cost, more))
                    })
            })
    })
}

/// `cost` with the mana `more` added to it.
fn with(cost: &ManaCost, more: &ManaCost) -> ManaCost {
    ManaCost::from_symbols(cost.symbols().iter().chain(more.symbols()).copied())
}

/// Whether the targets of the card `id` can be announced when it is cast in `way`, as it is or once an optional cost is
/// paid whose mana `pays` accepts: a kicked spell or a promised gift may have other targets (CR 601.2b, 601.2c).
pub(crate) fn targets_open(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    way: Option<CastWay>,
    pays: impl Fn(&ManaCost) -> bool,
) -> bool {
    announceable_in(state, player, id, way)
        || (attach::announceable(state, player, id)
            && announce::met_once_paid(state, player, id, way, pays))
}

/// Whether the targets of the card `id` can be announced when it is cast in `way`: an overloaded spell has none.
pub(crate) fn announceable_in(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    way: Option<CastWay>,
) -> bool {
    if way == Some(CastWay::Bestow) {
        // The creature card is an Aura spell with the one target of its enchant ability and no other (CR 702.103b).
        return attach::bestow_announceable(state, player, id);
    }
    if way == Some(CastWay::Mutate) {
        // The creature spell has the one target of mutate and no other (CR 702.140a).
        return merged::announceable(state, player, id);
    }
    if let Some(rules) = crate::keywords::cleave::cleaved(state, id, way) {
        return announceable(state, player, id, &rules) && attach::announceable(state, player, id);
    }
    matches!(
        way,
        Some(CastWay::Overload | CastWay::FaceDown | CastWay::R6008FaceDown)
    ) || (spell_ability(state, id).is_none_or(|(_, rules)| announceable(state, player, id, &rules))
        && attach::announceable(state, player, id))
}

/// Whether `player` can cast `id` now in some way: at a time the way allows, with targets to announce and mana to pay
/// with what floats and what they control.
pub(crate) fn castable_now(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    pool: &ManaPool,
    sources: &[ManaOption],
    life: i32,
) -> bool {
    if lies_shut(state, id) {
        return false;
    }
    if faces::is_multi_face(state, id) {
        return !faces::castable_faces(state, player, id, pool, sources, life).is_empty();
    }
    castable_as_is(state, player, id, pool, sources, life)
}

/// Why `player` cannot cast `id` now, or `None` when [`castable_now`] holds: a card with several faces gives the reason of
/// the face that comes closest.
pub(crate) fn hindrance_now(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    pool: &ManaPool,
    sources: &[ManaOption],
    life: i32,
) -> Option<Unplayable> {
    if !faces::is_multi_face(state, id) {
        return hindrance_as_is(state, player, id, pool, sources, life);
    }
    let mut nearest = None;
    for face in faces::candidates(state, id) {
        let view = state.with_face(id, face);
        // A land face is never cast, so it says nothing of what the spell is short of.
        if view
            .object(id)
            .is_some_and(|card| card.base_types().contains(CardType::Land))
        {
            continue;
        }
        match hindrance_as_is(&view, player, id, pool, sources, life) {
            None => return None,
            reason => nearest = nearest.max(reason),
        }
    }
    Some(nearest.unwrap_or(Unplayable::Cost))
}

/// [`castable_now`] for the card as it stands: a card with several faces is judged as the face it is in use as.
pub(crate) fn castable_as_is(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    pool: &ManaPool,
    sources: &[ManaOption],
    life: i32,
) -> bool {
    hindrance_as_is(state, player, id, pool, sources, life).is_none()
}

/// The rule in force that keeps `player` from casting the card `id` as it is, whatever the X.
fn cast_ban(state: &GameState, player: PlayerId, id: ObjectId) -> Option<&crate::prohibit::Banned> {
    crate::prohibit::forbidding(
        state,
        crate::prohibit::Doing::Cast {
            player,
            card: id,
            x: None,
        },
    )
}

/// Why `player` cannot cast `id` as it stands now, or `None` when one of its ways can be used: the reason of the way
/// that comes closest (`Unplayable` order), and `Restricted` when a way could be used but a "Cast this spell only ..."
/// does not hold. A card with no way at all has no cost to be cast by (`Cost`).
pub(crate) fn hindrance_as_is(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    pool: &ManaPool,
    sources: &[ManaOption],
    life: i32,
) -> Option<Unplayable> {
    hindrance_noting(state, player, id, (pool, sources, life), &Cell::new(None))
}

/// The first way of casting `id` that [`hindrance_as_is`] judges by its targets because no X it pays for leaves a target
/// that reads X a legal choice (CR 601.2c): the way, and the most X it pays for.
fn x_short_way(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    at_hand: (&ManaPool, &[ManaOption], i32),
) -> Option<(Option<CastWay>, u32)> {
    let noted = Cell::new(None);
    hindrance_noting(state, player, id, at_hand, &noted);
    noted.get()
}

/// The parts of a way with the least X it allows.
fn parts_from(way: &Way, least: u32) -> std::borrow::Cow<'_, [Part]> {
    if least == 0 {
        std::borrow::Cow::Borrowed(&way.parts)
    } else {
        way.parts.iter().map(|part| part.at(least)).collect()
    }
}

/// The greatest mana value mana at hand asks of its spell; 0 for a spell without X, whose mana value is fixed.
fn most_of_value(card: &GameObject, pool: &ManaPool, sources: &[ManaOption]) -> u32 {
    if card.card().x_in_cost == 0 {
        return 0;
    }
    (crate::spend::value_thresholds(pool, sources)
        .last()
        .copied())
    .unwrap_or(0)
}

/// What a spell is paid as once X is chosen; as it is when no mana asks for a mana value.
fn spend_at_x<'a>(
    state: &GameState,
    id: ObjectId,
    spend: &'a Spend,
    (x, most): (u32, u32),
) -> std::borrow::Cow<'a, Spend> {
    use std::borrow::Cow;
    if most == 0 {
        return Cow::Borrowed(spend);
    }
    Cow::Owned(
        spend
            .clone()
            .clp_at_x(state, &announce::What::Spell(id), Some(x)),
    )
}

/// [`hindrance_as_is`], noting the first way [`x_short_way`] names in `x_short`.
fn hindrance_noting(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    (pool, sources, life): (&ManaPool, &[ManaOption], i32),
    x_short: &Cell<Option<(Option<CastWay>, u32)>>,
) -> Option<Unplayable> {
    let life = crate::r4707_pay_costs::r4707_phyrexian_life(state, player, life);
    let Some(card) = state.object(id) else {
        return Some(Unplayable::Cost);
    };
    let ways = of(state, player, id);
    if ways.is_empty() && cast_ban(state, player, id).is_some() {
        return Some(Unplayable::Restricted);
    }
    // A card with no way, and none a mutate would give it, is judged by nothing below.
    let unhosted = if ways.is_empty() {
        hx29_unhosted_mutate(state, player, id, &ways)
    } else {
        None
    };
    if ways.is_empty() && unhosted.is_none() {
        return Some(Unplayable::Cost);
    }
    let timing = sorcery_timing(state, player);
    // Out of time for every way, and so for a mutate without a host, which is as fast as they are: what would pay for one
    // is not asked.
    if !timing && !ways.iter().any(|way| way.instant) {
        return Some(Unplayable::Timing);
    }
    let printed_spend = Spend::for_spell(state, id, player, card.card().x_in_cost > 0);
    let all_sources = sources;
    let no_pool = ManaPool::default();
    let no_mana = crate::r400_no_mana::r400_no_mana(state, id);
    let base = help::offered(state, player, id, &[], None);
    // The checks of one way, cheapest first within the order of `Unplayable`.
    let hindrance = |way: &Way| {
        if !(way.instant || timing) {
            return Some(Unplayable::Timing);
        }
        // A rule of the card may limit the mana of one way of casting it ("to cast it this way").
        let sources =
            &crate::mana_takes::r112_for_card_way(state, all_sources, id, way.alternative);
        let only_from = crate::r4705_spend_from::r4705_pool(state, id, way.alternative, pool);
        let pool = if no_mana {
            &no_pool
        } else {
            only_from.as_ref().unwrap_or(pool)
        };
        let help = help_in(state, player, id, &base, way);
        // A bestowed spell is an Aura spell and a face-down one a plain creature spell, whose mana restrictions read it so.
        let any = AnyMana::of(state, player, id, SpendAs::Normal, !help.is_empty());
        let spend = any.spend(printed_spend.clone().cast_as(way.alternative));
        let cost = way
            .cost(card.card().mana_cost.as_ref())
            .map(|cost| crate::c9_emerge_ways::c9_emerge_offered(state, player, id, way, cost));
        let most = most_of_value(card, pool, sources);
        let paid = |cost: &ManaCost| {
            announce::paid_for_x(
                state,
                player,
                id,
                (
                    way.alternative.is_some_and(CastWay::replaces_cost),
                    way.alternative,
                ),
                cost,
                most,
                |total, x, more| {
                    let spend = spend_at_x(state, id, &spend, (x, most));
                    let spend = spend.taking_more(more, total);
                    can_afford_with(&any.cost(total), pool, sources, help.help(), life, &spend)
                },
            )
        };
        match cost.as_ref().map(paid) {
            Some(announce::XPaid::Short) => return Some(Unplayable::Mana),
            Some(announce::XPaid::Forbidden) => return Some(Unplayable::Restricted),
            Some(announce::XPaid::NoTarget { most }) => {
                if x_short.get().is_none() {
                    x_short.set(Some((way.alternative, most)));
                }
                return Some(Unplayable::Targets);
            }
            Some(announce::XPaid::Paid) | None => {}
        }
        let with_more = |more: &ManaCost| {
            cost.as_ref()
                .is_some_and(|cost| paid(&with(cost, more)) == announce::XPaid::Paid)
        };
        if !targets_open(state, player, id, way.alternative, with_more) {
            return Some(Unplayable::Targets);
        }
        // "X can't be 0": a part that counts X takes at least the least X the way allows; a way with no least X is judged
        // by its parts as they are (a Shoal's pick sets its own X).
        let least = r115_way_least_x(state, player, id, way.alternative, way.variant);
        let parts = parts_from(way, least);
        (cost.is_none() || !parts_payable(state, player, id, &parts)).then_some(Unplayable::Cost)
    };
    let mut nearest = None;
    for way in &ways {
        match hindrance(way) {
            None => {
                return (!w17c_cast_only_holds(state, player, card))
                    .then_some(Unplayable::Restricted);
            }
            reason => nearest = nearest.max(reason),
        }
    }
    // A mutating creature with nothing to merge with has no mutate way; judged as one, only its host is missing.
    if nearest < Some(Unplayable::Targets)
        && let Some(way) = unhosted.or_else(|| hx29_unhosted_mutate(state, player, id, &ways))
    {
        nearest = nearest.max(hindrance(&way));
    }
    Some(nearest.unwrap_or(Unplayable::Cost))
}

/// The detail of `reason`, which [`hindrance_now`] gave for `player` and `id` (or the offer, for `Restricted` when
/// `restricted` silences every cast), read off the same checks; for a card with several faces, off the first face whose
/// own reason it is.
pub(crate) fn why_now(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    reason: Unplayable,
    (pool, sources, life): (&ManaPool, &[ManaOption], i32),
    restricted: bool,
) -> Option<Why> {
    if !faces::is_multi_face(state, id) {
        return why_as_is(state, player, id, reason, (pool, sources, life), restricted);
    }
    faces::candidates(state, id).into_iter().find_map(|face| {
        let view = state.with_face(id, face);
        (hindrance_as_is(&view, player, id, pool, sources, life) == Some(reason))
            .then(|| why_as_is(&view, player, id, reason, (pool, sources, life), restricted))
            .flatten()
    })
}

/// [`why_now`] for the card as it stands.
pub(crate) fn why_as_is(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    reason: Unplayable,
    (pool, sources, life): (&ManaPool, &[ManaOption], i32),
    restricted: bool,
) -> Option<Why> {
    let card = state.object(id)?;
    match reason {
        Unplayable::Timing => Some(Why::SorcerySpeed),
        Unplayable::LandPlayed => None,
        Unplayable::Mana => {
            let timing = sorcery_timing(state, player);
            let sources = &for_card(state, sources, id);
            let way = of(state, player, id)
                .into_iter()
                .find(|way| way.instant || timing)?;
            let cost = way.cost(card.card().mana_cost.as_ref()).map(|cost| {
                crate::c9_emerge_ways::c9_emerge_offered(state, player, id, &way, cost)
            })?;
            // The total the payment is asked for, after increases and reductions.
            let asked = std::cell::RefCell::new(None);
            announce::payable(
                state,
                player,
                id,
                (
                    way.alternative.is_some_and(CastWay::replaces_cost),
                    way.alternative,
                ),
                &cost,
                |total, _| {
                    asked.borrow_mut().get_or_insert_with(|| total.clone());
                    false
                },
            );
            // The commander tax is in the asked total unless it is paid in life (CR 903.8).
            let tax = if crate::r5500_tax_life::r5500_tax_life(state, id).is_some() {
                0
            } else {
                crate::commanders::tax_for(state, id)
            };
            let helped = !help::offered(state, player, id, &[], None).is_empty();
            let any = AnyMana::of(state, player, id, SpendAs::Normal, helped);
            let spend = Spend::for_spell(state, id, player, card.card().x_in_cost > 0);
            Some(crate::why::mana(
                any.cost(&asked.into_inner().unwrap_or(cost)).into_owned(),
                pool,
                sources,
                tax,
                &any.spend(spend.cast_as(way.alternative)),
            ))
        }
        // The target no payable X leaves, a target of the spell's own, else the host of an Aura, bestowed or mutating
        // spell.
        Unplayable::Targets => {
            let (_, rules) = spell_ability(state, id).unzip();
            x_short_way(state, player, id, (pool, sources, life))
                .and_then(|(way, most)| {
                    let least = r115_way_least_x(state, player, id, way, 0).min(most);
                    crate::why::x_target(rules.as_ref()?, least, most)
                })
                .or_else(|| crate::why::target(state, player, id, rules.as_ref()?))
                .or_else(|| crate::why::host_of_any_way(state, player, id))
        }
        Unplayable::Cost => Some(if of(state, player, id).is_empty() {
            Why::NoWay
        } else {
            Why::OtherCost
        }),
        Unplayable::Restricted => {
            if let Some(ban) = cast_ban(state, player, id) {
                Some(crate::why::forbidden_by_ban(state, ban))
            } else if !w17c_cast_only_holds(state, player, card) {
                Some(Why::OwnCondition)
            } else if restricted {
                crate::why::split_second(state).or_else(|| {
                    crate::w17b_statics::w17b_cant_cast_by(state, player)
                        .map(|source| crate::why::forbidden_by(state, source))
                })
            } else {
                None
            }
        }
    }
}

/// The cards `player` may be able to cast, in the zones other than their hand: their graveyard, exile, the top of their
/// library, and the graveyards, the hands or the top cards of the libraries of the other players while a permission names
/// the cards of such a zone or their owner.
pub(crate) fn elsewhere(state: &GameState, player: PlayerId) -> Vec<ObjectId> {
    let mut found: Vec<ObjectId> = state.zone(Zone::Graveyard(player)).to_vec();
    let opened = |zone: ZoneKind| {
        cast_permissions(state)
            .iter()
            .any(|cast| cast.cle3_opens_others(zone))
    };
    let others = || {
        state
            .players()
            .iter()
            .map(crate::player::Player::id)
            .filter(|p| *p != player)
    };
    if opened(ZoneKind::Graveyard) || state.rules().ce6_graveyards_as_own.contains(&player) {
        found.extend(others().flat_map(|other| state.zone(Zone::Graveyard(other)).iter().copied()));
    }
    if opened(ZoneKind::Hand) {
        found.extend(others().flat_map(|other| state.zone(Zone::Hand(other)).iter().copied()));
    }
    if opened(ZoneKind::Library) {
        found.extend(others().filter_map(|other| state.zone(Zone::Library(other)).last().copied()));
    }
    found.extend(state.zone(Zone::Exile).iter().copied());
    found.extend(state.zone(Zone::Library(player)).last().copied());
    found.extend(state.zone(Zone::Command(player)).iter().copied());
    found
}

/// The lands in exile, in the graveyard and on top of the library of `player` that they may play (CR 305.1): the land
/// cards exiled on an adventure they may play from there (CR 715.4), those with mayhem they discarded this turn, and those under a cast permission that lets them play
/// the cards it covers. The timing and the land plays left are those of any land, judged
/// by the caller.
pub(crate) fn lands_elsewhere(state: &GameState, player: PlayerId) -> Vec<ObjectId> {
    let permissions: Vec<_> = cast_permissions(state)
        .iter()
        .filter(|permission| permission.play)
        .collect();
    let on_adventure =
        |card: &GameObject| card.zone() == Zone::Exile && card.on_adventure() == Some(player);
    // A land's mayhem plays it from the graveyard the turn it was discarded (CR 702.190b).
    let mayhem = |card: &GameObject| {
        card.zone() == Zone::Graveyard(player)
            && card.base_types().contains(CardType::Land)
            && state.discarded_this_turn(player, card.id())
            && keywords_of(state, card.id())
                .iter()
                .any(|keyword| matches!(keyword, Keyword::Mayhem(_)))
    };
    if permissions.is_empty()
        && !state
            .zone(Zone::Exile)
            .iter()
            .chain(state.zone(Zone::Graveyard(player)))
            .any(|id| {
                state
                    .object(*id)
                    .is_some_and(|card| on_adventure(card) || mayhem(card))
            })
    {
        return Vec::new();
    }
    elsewhere(state, player)
        .into_iter()
        .filter(|id| {
            state.object(*id).is_some_and(|card| {
                card.kind() == ObjectKind::Card
                    && card.base_types().contains(CardType::Land)
                    && (on_adventure(card)
                        || mayhem(card)
                        || permissions
                            .iter()
                            .any(|permission| permission.plays(state, player, card)))
            })
        })
        .collect()
}

/// The land faces of the cards with several faces outside the hand of `player` that a permission to play lands covers, each
/// with its card (`None` the front): "play lands from your graveyard" opens the land behind a spell as that face alone
/// (CR 712.12).
pub(crate) fn land_faces_elsewhere(
    state: &GameState,
    player: PlayerId,
) -> Vec<(ObjectId, Option<u8>)> {
    let permissions: Vec<_> = cast_permissions(state)
        .iter()
        .filter(|permission| permission.play)
        .collect();
    if permissions.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for id in elsewhere(state, player) {
        if !faces::is_multi_face(state, id) {
            continue;
        }
        for face in faces::land_faces(state, id) {
            let view = state.with_face(id, face);
            let covered = view.object(id).is_some_and(|card| {
                card.kind() == ObjectKind::Card
                    && permissions
                        .iter()
                        .any(|permission| permission.plays(&view, player, card))
            });
            if covered && !found.contains(&(id, face)) {
                found.push((id, face));
            }
        }
    }
    found
}

/// Whether `player` controls the legendary creature or planeswalker a legendary instant or sorcery card asks for
/// (CR 205.4e); any other card asks for none.
fn legendary_spell_open(state: &GameState, player: PlayerId, card: &GameObject) -> bool {
    let types = card.base_types();
    if !(types.contains(CardType::Instant) || types.contains(CardType::Sorcery))
        || !card.card().supertypes.contains(&Supertype::Legendary)
    {
        return true;
    }
    state.zone(Zone::Battlefield).iter().any(|id| {
        crate::characteristics::controller_of(state, *id) == Some(player)
            && crate::characteristics::has_supertype(state, *id, Supertype::Legendary)
            && crate::characteristics::characteristics(state, *id)
                .is_some_and(|now| now.is_creature() || now.types.contains(CardType::Planeswalker))
    })
}

/// Whether every "Cast this spell only ..." of the card holds for `player` now (CR 601.3): "only during combat", "only
/// during combat on an opponent's turn".
fn w17c_cast_only_holds(state: &GameState, player: PlayerId, card: &GameObject) -> bool {
    if !legendary_spell_open(state, player, card) {
        return false;
    }
    let scope = Scope::announcing(state, player, card.reference());
    ability_reader::printed_rules(card.card()).all(|rule| match &**rule {
        Ability::CastOnly { condition } => scope.holds(condition).unwrap_or(false),
        _ => true,
    })
}

/// Whether `player` could pay one of the optional costs of the card `id`, its mana left aside: "you may cast this spell
/// as though it had flash if its additional cost was paid" asks for one.
pub(crate) fn may_pay_more(state: &GameState, player: PlayerId, id: ObjectId) -> bool {
    announce::optional_costs_of(state, id)
        .iter()
        .any(|cost| cost.offerable && parts_payable(state, player, id, &cost.parts))
}

/// The least X the keyword cost of the way `way` lets the caster of the card `id` announce ("Flashback—{3}{R}, Remove X
/// loyalty counters from among planeswalkers you control. If you cast this spell this way, X can't be 0.", CR 107.3,
/// 601.2b); 0 for the mana cost and a way whose cost sets no least X.
pub(crate) fn r115_way_least_x(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    way: Option<CastWay>,
    variant: u8,
) -> u32 {
    way.and_then(|way| mp5_two_costs::cost_of(state, player, id, way, variant))
        .map_or(0, |cost| announce::least_of(&cost))
}

/// The mutate way of the creature card `id` in `player`'s hand while it has no creature to merge with, which [`of`]
/// leaves out (CR 702.140a): judged at the timing of its other ways, so a refusal names the host it lacks.
pub(crate) fn hx29_unhosted_mutate(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    ways: &[Way],
) -> Option<Way> {
    let card = state.object(id)?;
    if card.zone() != Zone::Hand(player) || !is_creature(state, id) {
        return None;
    }
    // The keyword first: looking for a host walks every creature, and most cards in hand have no mutate.
    let cost = keywords_of(state, id)
        .into_iter()
        .find_map(|keyword| match keyword {
            Keyword::Mutate(cost) => Some(cost.clone()),
            _ => None,
        })?;
    if merged::announceable(state, player, id) {
        return None;
    }
    Some(Way {
        alternative: Some(CastWay::Mutate),
        label: "Mutate".to_owned(),
        mana: Some(mana_only(&cost)?),
        instant: ways.iter().any(|way| way.instant),
        variant: 0,
        parts: Vec::new(),
    })
}
