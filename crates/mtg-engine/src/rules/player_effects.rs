//! The effects in force on one player, as the table shows them on the player's pod: the rules that name the player
//! and the keywords the player has. Read from the rules in force, so each holds exactly while the game applies it;
//! each rule read alone tells which source brings which effect.

use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use serde::{Deserialize, Serialize};

use super::{HandSize, RulesInForce, seat_bit};
use crate::modifiers::Span;
use crate::object::ObjectRef;
use crate::state::GameState;

/// One effect in force on a player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum PlayerEffect {
    /// The player can't lose the game (CR 104.3).
    CantLose,
    /// The player doesn't lose the game for having 0 or less life (CR 704.5a).
    LifeSpared,
    /// The player can't win the game.
    CantWin,
    /// The player can't cast spells now.
    CantCastSpells,
    /// The player can't gain life.
    CantGainLife,
    /// The player can't lose life (CR 119.8).
    CantLoseLife,
    /// The player's life total can't change (CR 119.7, 119.8).
    LifeCantChange,
    /// Damage dealt to the player causes no loss of life.
    NoLifeLossFromDamage,
    /// Damage can't take the player's life below this total.
    LifeFloor(i32),
    /// The player can't draw cards.
    CantDraw,
    /// The player skips their draw step.
    SkipsDrawStep,
    /// The player can't search libraries.
    CantSearch,
    /// The player skips each extra turn they would begin.
    SkipsExtraTurns,
    /// The player has no maximum hand size.
    NoMaxHandSize,
    /// The player's maximum hand size is this many cards.
    MaxHandSize(u32),
    /// The player may play this many lands more each turn.
    ExtraLandPlays(u32),
    /// The player plays with their hand revealed.
    HandRevealed,
    /// The player plays with the top card of their library revealed.
    TopRevealed,
    /// The player may look at the top card of their library any time.
    LooksAtTop,
    /// Another player may look at the top card of the player's library any time.
    TopSeenByAnother,
    /// The colors in the costs of the player's spells stand for others this round (`cost_colors`): each color of their
    /// commanders' identity with the one it stands for, in color order.
    CostColorsDrawn(Vec<(Color, Color)>),
    /// The player has this keyword (hexproof, protection, shroud), by its shown name.
    Keyword(String),
}

/// Every effect in force on `player`, in the order of [`PlayerEffect`], keywords last and each once.
#[must_use]
pub fn player_effects(state: &GameState, player: PlayerId) -> Vec<PlayerEffect> {
    with_keywords(
        ruled(state, state.rules(), player),
        crate::keywords::player_keywords(state, player),
    )
}

/// Each effect in force on `player` that a rule of an object brings, with that object; an effect two objects bring is
/// listed once for each, in the order of [`PlayerEffect`] within the rules of one object. One that a resolved spell or
/// ability set comes with its duration and whose "your" that is.
#[must_use]
pub fn player_effect_sources(
    state: &GameState,
    player: PlayerId,
) -> Vec<(PlayerEffect, ObjectRef, Option<Span>)> {
    let mut out = Vec::new();
    for (rule, controller, source) in super::rules_by_source(state) {
        let Some(source) = source else { continue };
        let mut alone = RulesInForce::default();
        alone.put(&rule, controller, Some(source));
        let keywords = alone
            .player_keywords
            .iter()
            .filter(|(who, _)| *who == player)
            .map(|(_, keyword)| keyword);
        let effects = with_keywords(ruled(state, &alone, player), keywords);
        if effects.is_empty() {
            continue;
        }
        let lasts = state
            .rule_effects()
            .iter()
            .find(|effect| effect.source == Some(source) && effect.rule == rule)
            .map(|effect| (effect.duration.clone(), effect.controller));
        out.extend(
            effects
                .into_iter()
                .map(|effect| (effect, source, lasts.clone())),
        );
    }
    out
}

/// The effects `rules` put on `player`, their keywords included.
fn ruled(state: &GameState, rules: &RulesInForce, player: PlayerId) -> Vec<PlayerEffect> {
    let fixed = rules.no_life_change.contains(&player);
    let [cant_lose, spared, winless, cant_cast] =
        rules.w17b.w17b_flags(player, |turn| state.is_active(turn));
    let cant_cast = cant_cast || rules.cants.iter().any(|ban| ban.stops_casting(player));
    let flags = [
        (cant_lose, PlayerEffect::CantLose),
        (spared, PlayerEffect::LifeSpared),
        (winless, PlayerEffect::CantWin),
        (cant_cast, PlayerEffect::CantCastSpells),
        (
            !fixed && rules.no_life_gain.contains(&player),
            PlayerEffect::CantGainLife,
        ),
        (
            !fixed && rules.no_life_loss.contains(&player),
            PlayerEffect::CantLoseLife,
        ),
        (fixed, PlayerEffect::LifeCantChange),
        (
            !fixed && rules.no_damage_loss.contains(&player),
            PlayerEffect::NoLifeLossFromDamage,
        ),
    ];
    let mut out: Vec<PlayerEffect> = flags
        .into_iter()
        .filter_map(|(on, effect)| on.then_some(effect))
        .collect();
    if let Some(floor) = rules
        .life_floors
        .get(&player)
        .and_then(|floors| floors.iter().copied().max())
    {
        out.push(PlayerEffect::LifeFloor(floor));
    }
    // The last rule that sets the hand size or takes its limit away is the one in force.
    let hand = rules
        .hand_sizes
        .iter()
        .rev()
        .filter(|rule| rule.player == player)
        .map(|rule| rule.size)
        .find(|size| !matches!(size, HandSize::Change(_)));
    let more = [
        (rules.no_draw.contains(&player), PlayerEffect::CantDraw),
        (
            rules.skip_draw.contains(&player),
            PlayerEffect::SkipsDrawStep,
        ),
        (rules.no_search.contains(&player), PlayerEffect::CantSearch),
        (
            rules.skip_extra_turns.contains(&player),
            PlayerEffect::SkipsExtraTurns,
        ),
        (
            hand == Some(HandSize::NoMaximum),
            PlayerEffect::NoMaxHandSize,
        ),
    ];
    out.extend(
        more.into_iter()
            .filter_map(|(on, effect)| on.then_some(effect)),
    );
    if let Some(HandSize::Set(max)) = hand {
        out.push(PlayerEffect::MaxHandSize(max));
    }
    if let Some(lands) = rules.extra_lands.get(&player).filter(|lands| **lands > 0) {
        out.push(PlayerEffect::ExtraLandPlays(*lands));
    }
    let sight = [
        (
            rules.reveal_hand.contains(&player),
            PlayerEffect::HandRevealed,
        ),
        (
            rules.reveal_top.contains(&player),
            PlayerEffect::TopRevealed,
        ),
        (rules.look_top.contains(&player), PlayerEffect::LooksAtTop),
        (
            rules
                .cle3_look_top_of
                .iter()
                .any(|(viewer, owner)| *owner == player && *viewer != player),
            PlayerEffect::TopSeenByAnother,
        ),
    ];
    out.extend(
        sight
            .into_iter()
            .filter_map(|(on, effect)| on.then_some(effect)),
    );
    // The colors are drawn from the identity and the round, whichever rule draws them.
    if rules.cost_colors & seat_bit(player) != 0
        && let Some(colors) = crate::cost_colors::drawn(state, player)
    {
        out.push(PlayerEffect::CostColorsDrawn(colors.into_iter().collect()));
    }
    out
}

/// `out` with each of `keywords` the player has added once, after the rest.
fn with_keywords<'a>(
    mut out: Vec<PlayerEffect>,
    keywords: impl IntoIterator<Item = &'a mtg_cards::keyword::Keyword>,
) -> Vec<PlayerEffect> {
    for keyword in keywords {
        let shown = PlayerEffect::Keyword(keyword.shown_name());
        if !out.contains(&shown) {
            out.push(shown);
        }
    }
    out
}
