//! The spell being cast, as it is on the stack: its card is there before its cost is worked out (CR 601.2a, 601.2f), so what
//! static abilities make of spells and what the permission it is cast through says of it count ("permanent spells you
//! control are enchantments in addition to their other types" with "Enchantment spells you cast cost {1} less").

use mtg_cards::modify::CastRider;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::characteristics::{Characteristics, characteristics};
use crate::state::GameState;
use crate::zones::{Placement, Zone};

/// The subtypes the permission `player` casts `spell` through gives the spell ("it's a Vampire in addition to its other
/// types").
fn ridden(state: &GameState, player: PlayerId, spell: ObjectId, from: Zone) -> Vec<CastRider> {
    let also = |rider: &CastRider| matches!(rider, CastRider::AlsoSubtype(_));
    if !crate::rules::cast_permissions(state)
        .iter()
        .any(|cast| cast.riders.iter().any(also))
    {
        return Vec::new();
    }
    let kind = (crate::rules::PlayedAs::Spell(None), None);
    let mut riders = crate::rules::r401_cast_riders(state, player, spell, from, kind);
    riders.retain(also);
    riders
}

/// The characteristics of the card `spell` as the spell `player` casts; `None` when they are those of the card where it
/// is. Worked out once for the options of a decision, which ask it of every card in hand several times
/// ([`crate::faces::FaceViews`]).
pub(crate) fn as_spell(
    state: &GameState,
    player: PlayerId,
    spell: ObjectId,
) -> Option<Characteristics> {
    if state.object(spell)?.zone() == Zone::Stack {
        return None;
    }
    let table = crate::faces::spells_table;
    crate::faces::remembered(state, table, (player, spell), || {
        read_as_spell(state, player, spell)
    })
}

/// [`as_spell`], read from the game: it is copied only while something in play changes spells on the stack.
fn read_as_spell(state: &GameState, player: PlayerId, spell: ObjectId) -> Option<Characteristics> {
    let from = state.object(spell)?.zone();
    let riders = ridden(state, player, spell, from);
    let changed = state.possible.mp6_changes && crate::layers::changes_spells(state);
    if !changed && riders.is_empty() {
        return None;
    }
    let mut chars = on_the_stack(state, player, spell)?;
    for rider in riders {
        if let CastRider::AlsoSubtype(subtype) = rider
            && !chars.subtypes.contains(&subtype)
        {
            chars.subtypes.push(subtype);
        }
    }
    Some(chars)
}

/// The characteristics of the card `spell` in a copy of the game that has it on the stack under `player`.
fn on_the_stack(state: &GameState, player: PlayerId, spell: ObjectId) -> Option<Characteristics> {
    let from = state.object(spell)?.zone();
    let mut view = state.clone();
    view.zones.remove(from, spell);
    view.zones.insert(Zone::Stack, spell, Placement::Top);
    let object = view.objects.get_mut(&spell)?;
    object.zone = Zone::Stack;
    object.controller = player;
    view.layers.reset();
    characteristics(&view, spell)
}

#[cfg(test)]
mod tests {
    //! Goal: what a card is as the spell it would be is the same read for one question and kept for the options of a
    //! decision ([`FaceViews`]), for every card and player and every kind of change; it differs between players and goes
    //! with the scope, so a change of the game is seen.
    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use mtg_core::card::CardType;
    use rstest::rstest;

    use super::*;
    use crate::faces::FaceViews;
    use crate::fixtures::{creature, state};

    /// A game whose first player has the permanent with the static ability `mods` for the spells they control.
    fn game(mods: &str) -> GameState {
        let rule = format!(
            r#"{{"Static":{{"affected":{{"Each":["Spell",{{"ControlledBy":"You"}}]}},"mods":[{mods}]}}}}"#
        );
        let rule: Ability = serde_json::from_str(&rule).unwrap();
        let giver = CardDefinition::new("Giver")
            .with_type(CardType::Enchantment)
            .with_rules(rule);
        let hand = || vec![creature("Bear", 2, 2), creature("Wolf", 4, 4)];
        let mut game = state(
            vec![hand(), hand()],
            vec![vec![std::sync::Arc::new(giver)], vec![]],
        );
        game.possible.mp6_changes = true;
        game
    }

    /// Each card in hand as the spell of its owner and as one of the other player.
    fn spells(game: &GameState) -> Vec<Option<Characteristics>> {
        let players = [PlayerId(0), PlayerId(1)];
        let cards = players.map(|player| game.zone(Zone::Hand(player)).to_vec());
        let read = |card: &ObjectId| players.map(|player| as_spell(game, player, *card));
        cards.iter().flatten().flat_map(read).collect()
    }

    #[rstest]
    #[case::a_type(r#"{"AddType":"Enchantment"}"#)]
    #[case::a_subtype(r#"{"AddSubtype":"Zombie"}"#)]
    #[case::a_type_and_a_subtype(r#"{"AddType":"Artifact"},{"AddSubtype":"Elf"}"#)]
    fn a_spell_kept_for_the_options_is_the_spell_read_afresh(#[case] mods: &str) {
        let mut game = game(mods);
        let bare = spells(&game);
        assert_ne!(bare[0], bare[1], "the ability names one player's spells");
        {
            let _scope = FaceViews::open(&game);
            assert_eq!(spells(&game), bare);
            assert_eq!(spells(&game), bare, "a second question");
        }
        let giver = game.zone(Zone::Battlefield)[0];
        game.zones.remove(Zone::Battlefield, giver);
        game.zones.insert(Zone::Exile, giver, Placement::Top);
        game.objects.get_mut(&giver).unwrap().zone = Zone::Exile;
        game.layers.reset();
        let _scope = FaceViews::open(&game);
        assert!(spells(&game).iter().all(|spell| *spell != bare[0]));
    }

    /// A way to pay does not change what a spell is: the card where it is has the same types, colors, names and size as
    /// the card on the stack, so the game is not copied for it. Beside a change it is no reason to skip the copy.
    #[rstest]
    #[case::affinity(r#"{"AddKeyword":{"Affinity":[{"Subtype":"Aura"}]}}"#, false)]
    #[case::convoke(r#"{"AddKeyword":"Convoke"}"#, false)]
    #[case::two_ways(r#"{"AddKeyword":"Delve"},{"AddKeyword":"Improvise"}"#, false)]
    #[case::every_creature_type(r#"{"AddKeyword":"Changeling"}"#, true)]
    #[case::no_color(r#"{"AddKeyword":"Devoid"}"#, true)]
    #[case::flash(r#"{"AddKeyword":"Flash"}"#, true)]
    #[case::with_a_type(r#"{"AddKeyword":"Convoke"},{"AddType":"Artifact"}"#, true)]
    fn a_way_to_pay_changes_no_spell(#[case] mods: &str, #[case] copied: bool) {
        let game = game(mods);
        assert_eq!(crate::layers::changes_spells(&game), copied);
        for player in [PlayerId(0), PlayerId(1)] {
            for card in game.zone(Zone::Hand(player)) {
                assert_eq!(as_spell(&game, player, *card).is_some(), copied);
                let mut on_stack = on_the_stack(&game, player, *card).unwrap();
                let mut here = characteristics(&game, *card).unwrap();
                if !copied {
                    for chars in [&mut on_stack, &mut here] {
                        chars.abilities.clear();
                    }
                    assert_eq!(on_stack, here);
                }
            }
        }
    }
}
