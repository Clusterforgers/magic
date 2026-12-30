//! Which monocolored hybrid symbol a reduction of generic mana comes off when a cost has several of different colors (CR
//! 601.2b, 601.2f): the one whose color the player has the fewest sources of, since the others are then paid with one mana
//! each. Reaper King with one Medallion is paid with four colors and one more mana, whichever color is missing.

use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use mtg_core::mana::{ManaCost, ManaSymbol};

use crate::characteristics::controller_of_object;
use crate::choose::Choices;
use crate::mana_kinds::{could_produce, mana_of};
use crate::state::GameState;
use crate::zones::Zone;

/// The colors of the monocolored hybrid symbols of `cost` in the order a reduction by `less` takes them, the scarcest
/// first, or the order the caster chose (`ce9_half_choice`); none when they have one color or nothing is taken off.
pub(super) fn order(
    state: &GameState,
    player: PlayerId,
    cost: &ManaCost,
    less: &ManaCost,
    choices: &Choices,
) -> Vec<Color> {
    let mut colors: Vec<Color> = Vec::new();
    for symbol in cost.symbols() {
        if let ManaSymbol::MonoHybrid(color) = symbol
            && !colors.contains(color)
        {
            colors.push(*color);
        }
    }
    if colors.len() < 2 || less.symbols().is_empty() {
        return Vec::new();
    }
    let chosen = choices.halves();
    if !chosen.is_empty() {
        colors.sort_by_key(|color| chosen.iter().position(|one| one == color));
        return colors;
    }
    let sources = sources(state, player);
    colors.sort_by_key(|color| sources(*color));
    colors
}

/// How many untapped permanents of the player and how much mana in their pool can pay each color.
fn sources(state: &GameState, player: PlayerId) -> impl Fn(Color) -> usize {
    let made: Vec<_> = (state.zone(Zone::Battlefield).iter())
        .filter_map(|id| state.object(*id))
        .filter(|object| {
            object
                .permanent()
                .is_some_and(|permanent| !permanent.tapped)
                && controller_of_object(state, object) == player
        })
        .map(|object| could_produce(state, object.id()))
        .collect();
    let pool = state.player(player).map(|player| player.mana().clone());
    move |color| {
        let mana = mana_of(color);
        let floating = pool.as_ref().map_or(0, |pool| pool.get(mana));
        made.iter().filter(|types| types.contains(&mana)).count()
            + usize::try_from(floating).unwrap_or(usize::MAX)
    }
}
