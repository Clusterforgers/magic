//! What a player has beside cards in hand, permanents and life: the monarch, the initiative, emblems, energy,
//! experience and cards that are used from the graveyard, and how near one commander's damage brings them to losing.

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::ids::PlayerId;
use mtg_engine::object::{GameObject, ObjectKind};
use mtg_engine::player::Player;
use mtg_engine::zones::Zone;

use super::eval::CARD;
use super::knobs::{Rule, follows};
use super::seen::Seen;

/// The monarch draws a card a turn, for the two turns or so until another player takes it.
const MONARCH: f64 = 2.0 * CARD;
/// The initiative brings a room of the Undercity a turn, for as long.
const INITIATIVE: f64 = 2.0 * CARD;
/// An emblem works for the rest of the game.
const EMBLEM: f64 = 3.0 * CARD;
/// An energy counter, up to [`MOST_ENERGY`].
const ENERGY: f64 = 0.4;
/// The energy that is worth keeping.
const MOST_ENERGY: u32 = 10;
/// An experience counter: what the commander that counts them does, for the rest of the game.
const EXPERIENCE: f64 = 1.0;
/// A card its owner may still use from the graveyard, up to [`MOST_AGAIN`].
const AGAIN: f64 = 0.35 * CARD;
/// The cards of a graveyard that get used before the game ends.
const MOST_AGAIN: usize = 4;

/// Whether `keyword` lets its card be used from the graveyard.
fn works_from_the_grave(keyword: &Keyword) -> bool {
    matches!(
        keyword,
        Keyword::Flashback(_)
            | Keyword::Escape(_)
            | Keyword::Unearth(_)
            | Keyword::Disturb(_)
            | Keyword::JumpStart
            | Keyword::Retrace
            | Keyword::Embalm(_)
            | Keyword::Eternalize(_)
            | Keyword::Encore(_)
            | Keyword::Scavenge(_)
    )
}

/// What `player` has beside cards in hand, permanents and life.
pub fn beside(seen: &Seen<'_>, player: PlayerId) -> f64 {
    let mut worth = 0.0;
    if follows(Rule::Crowns) {
        worth += crowns(seen, player);
    }
    if follows(Rule::Stores) {
        worth += stores(seen, player);
    }
    worth
}

/// What the monarch, the initiative and emblems are worth to `player`.
fn crowns(seen: &Seen<'_>, player: PlayerId) -> f64 {
    let state = seen.state();
    let emblems = state.zone(Zone::Command(player)).iter().filter(|id| {
        let object = state.object(**id);
        object.is_some_and(|object| object.kind() == ObjectKind::Emblem)
    });
    let mut worth = EMBLEM * f64::from(u32::try_from(emblems.count()).unwrap_or(u32::MAX));
    if state.monarch() == Some(player) {
        worth += MONARCH;
    }
    if state.w15a_initiative() == Some(player) {
        worth += INITIATIVE;
    }
    worth
}

/// What energy, experience and the cards used from the graveyard are worth to `player`.
fn stores(seen: &Seen<'_>, player: PlayerId) -> f64 {
    let state = seen.state();
    let counters = state.player(player).into_iter().flat_map(Player::counters);
    let kept = counters.map(|(kind, count)| match kind {
        CounterKind::Other(name) if name == "energy" => ENERGY * f64::from(count.min(MOST_ENERGY)),
        CounterKind::Other(name) if name == "experience" => EXPERIENCE * f64::from(count),
        _ => 0.0,
    });
    let again = state.zone(Zone::Graveyard(player)).iter().filter(|id| {
        let card = state.object(**id).map(GameObject::card);
        card.is_some_and(|card| {
            card.rules.iter().any(|rule| {
                matches!(rule.as_ref(), Ability::Keyword(keyword) if works_from_the_grave(keyword))
            })
        })
    });
    let again = u32::try_from(again.take(MOST_AGAIN).count()).unwrap_or(u32::MAX);
    kept.sum::<f64>() + AGAIN * f64::from(again)
}

/// The `life` of `player` as the commander damage of the commander that has hurt them most leaves it ([`endangered`]).
pub fn life_left(seen: &Seen<'_>, player: PlayerId, life: i32) -> i32 {
    let state = seen.state();
    let Some(lethal) = state.commander_lethal().filter(|_| follows(Rule::Danger)) else {
        return life;
    };
    let dealt = state
        .commanders()
        .map(|id| seen.commander_damage(id, player));
    endangered(life, dealt.max().unwrap_or(0), lethal)
}

/// What `life` counts for once a commander has dealt `dealt` of the `lethal` damage that loses the game: all of it
/// before the first hit, and twice what is left to deal as that nears nothing.
fn endangered(life: i32, dealt: u32, lethal: u32) -> i32 {
    let (dealt, lethal) = (i64::from(dealt.min(lethal)), i64::from(lethal.max(1)));
    let near = i64::from(life).min(2 * (lethal - dealt));
    let left = i64::from(life) - dealt * (i64::from(life) - near) / lethal;
    i32::try_from(left).unwrap_or(life)
}

#[cfg(test)]
mod tests {
    //! Goal: each point of commander damage takes from what a life total counts for, never more than losing.
    use rstest::rstest;

    use super::endangered;

    #[rstest]
    fn commander_damage_takes_from_what_life_counts_for(
        #[values(1, 5, 20, 40, 120)] life: i32,
        #[values(10, 21)] lethal: u32,
    ) {
        let left: Vec<i32> = (0..=lethal)
            .map(|dealt| endangered(life, dealt, lethal))
            .collect();
        assert_eq!((left[0], left[lethal as usize]), (life, 0));
        assert!(
            left.is_sorted_by(|before, after| before >= after),
            "{left:?}"
        );
        assert_eq!(endangered(life, lethal + 5, lethal), 0);
        // Two thirds of the way there, a high life total counts for little more than what is left to deal.
        let late = endangered(life, 2 * lethal / 3, lethal);
        assert!(late <= life / 2 + 5 || life <= 20, "{late} of {life}");
    }
}
