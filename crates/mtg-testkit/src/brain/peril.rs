//! How near one commander's damage brings a player to losing ([`Rule::Danger`]).

use mtg_core::ids::{ObjectId, PlayerId};

use super::knobs::{Rule, follows};
use super::seen::Seen;

/// The life of `player` as the evaluation counts it: less than the total once a commander has hurt them
/// ([`endangered`]), for a team that shares its life once it has hurt any of them.
pub fn life_left(seen: &Seen<'_>, player: PlayerId) -> i32 {
    let (state, life) = (seen.state(), seen.life(player));
    let Some(lethal) = state.commander_lethal().filter(|_| follows(Rule::Danger)) else {
        return life;
    };
    let hurt = |id| {
        let sharing = seen.alive().into_iter().filter(|other| {
            *other == player || seen.shares_life() && seen.same_team(*other, player)
        });
        sharing.map(|other| seen.commander_damage(id, other)).max()
    };
    let dealt = state.commanders().filter_map(hurt).max().unwrap_or(0);
    endangered(life, dealt, lethal)
}

/// What `life` counts for once a commander has dealt `dealt` of the `lethal` damage that loses the game: all of it
/// before the first hit, and twice what is left to deal as that nears nothing.
fn endangered(life: i32, dealt: u32, lethal: u32) -> i32 {
    let (dealt, lethal) = (i64::from(dealt.min(lethal)), i64::from(lethal.max(1)));
    let near = i64::from(life).min(2 * (lethal - dealt));
    let left = i64::from(life) - dealt * (i64::from(life) - near) / lethal;
    i32::try_from(left).unwrap_or(life)
}

/// The damage the commander `id` still has to deal to the player of each opposing team it has hurt most; empty for a
/// creature that wins by life alone.
pub fn finishes(seen: &Seen<'_>, id: ObjectId) -> Vec<(u32, i32)> {
    if !follows(Rule::Danger) || !seen.is_commander(id) {
        return Vec::new();
    }
    let Some(lethal) = seen.state().commander_lethal() else {
        return Vec::new();
    };
    let mut least: Vec<(u32, i32)> = Vec::new();
    for player in seen.alive() {
        let left = lethal.saturating_sub(seen.commander_damage(id, player));
        let (team, left) = (
            seen.team_of(player),
            i32::try_from(left).unwrap_or(i32::MAX),
        );
        match least.iter_mut().find(|(other, _)| *other == team) {
            Some((_, held)) => *held = left.min(*held),
            None => least.push((team, left)),
        }
    }
    least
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
    }
}
