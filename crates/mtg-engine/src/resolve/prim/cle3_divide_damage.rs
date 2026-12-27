//! `Effect::DivideDamage`: a source deals damage divided among any number of a group as the effect resolves (CR 120.1,
//! 608.2d).

use mtg_cards::effect::Effect;
use mtg_core::ids::ObjectId;

use super::r6702_distribute::{Cle3Shared, cle3_shares};
use super::wrong_effect;
use crate::choose::Target;
use crate::combat::DamageTarget;
use crate::damage::{self, Dealer};
use crate::resolve::{Cx, ResolveError, Run};

/// The player named picks the permanents and their shares among those that can be dealt damage, and the source, as it
/// last was when it has left, deals every share at once. No source, amount or permanent is no damage and no question.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::DivideDamage {
        who,
        source,
        among,
        amount,
    } = effect
    else {
        return Err(wrong_effect("DivideDamage"));
    };
    let state = cx.state();
    let source = match source {
        None => Some(cx.scope.source),
        Some(named) => cx.scope.objects(named)?.first().copied(),
    };
    let player = cx
        .scope
        .players(who)?
        .into_iter()
        .find(|player| state.is_alive(*player));
    let (Some(source), Some(player)) = (source, player) else {
        return Ok(Run::events(Vec::new()));
    };
    let from: Vec<ObjectId> = cx
        .scope
        .refs(among)?
        .into_iter()
        .filter_map(Target::object)
        .filter(|object| cx.scope.can_be_dealt_damage(*object))
        .map(|object| object.id)
        .collect();
    let total = u32::try_from(cx.scope.amount(amount)?.max(0)).unwrap_or(u32::MAX);
    let shares = match cle3_shares(cx, player, total, &from, Cle3Shared::Damage)? {
        Ok(shares) => shares,
        Err(asked) => return Ok(asked),
    };
    let dealer = match cx.scope.snapshot_of(source) {
        Some(shot) => Dealer::known(shot),
        None => Dealer::live(state, source.id),
    };
    let events = shares
        .into_iter()
        .flat_map(|(on, share)| damage::dealt_by(state, &dealer, DamageTarget::Object(on), share))
        .collect();
    Ok(Run::events(damage::one_gain_a_source(events)))
}

#[cfg(test)]
mod tests {
    //! Goal: the player named divides the source's damage among the permanents of the group as the effect resolves: at
    //! least 1 to each one picked, all at once, a lone one unasked; no damage, no group and no source ask nothing.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::choose::Choice;
    use crate::events::Event;
    use crate::fixtures::{creature, state};
    use crate::resolve::{Resolving, Scope};
    use crate::state::GameState;
    use crate::zones::Zone;

    const FOE: PlayerId = PlayerId(1);

    /// Seat 0 has the source and seat 1 `wolves` creatures.
    fn game(wolves: usize) -> GameState {
        state(
            vec![vec![], vec![]],
            vec![
                vec![creature("Source", 4, 4)],
                (0..wolves)
                    .map(|at| creature(&format!("Wolf {at}"), 2, 2))
                    .collect(),
            ],
        )
    }

    fn play(game: &GameState, amount: i32, journal: Vec<(PlayerId, Choice)>) -> Run {
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let resolving = Resolving {
            journal,
            ..Resolving::begin(source.id())
        };
        let cx = Cx {
            scope: Scope::announcing(game, PlayerId(0), source.reference()),
            resolving: &resolving,
        };
        let effect = format!(
            r#"{{"DivideDamage":{{"who":"Opponents","source":"This","among":{{"Each":[{{"Type":"Creature"}},{{"ControlledBy":"Opponents"}}]}},"amount":{amount}}}}}"#
        );
        run(&cx, &serde_json::from_str(&effect).unwrap()).unwrap()
    }

    fn dealt(run: Run) -> Vec<u32> {
        let Run::Done { events, .. } = run else {
            panic!("the damage is dealt");
        };
        events
            .iter()
            .map(|event| match event {
                Event::DamageDealt { amount, .. } => *amount,
                other => panic!("unexpected {other:?}"),
            })
            .collect()
    }

    #[rstest]
    #[case::a_lone_wolf(1, 4, &[4])]
    #[case::no_wolf(0, 4, &[])]
    #[case::no_damage(3, 0, &[])]
    #[case::negative_power(3, -2, &[])]
    fn cle3_nothing_is_asked_with_nothing_to_divide(
        #[case] wolves: usize,
        #[case] amount: i32,
        #[case] want: &[u32],
    ) {
        assert_eq!(dealt(play(&game(wolves), amount, Vec::new())), want);
    }

    #[rstest]
    #[case::one_of_three(1, &[], &[4])]
    #[case::uneven(2, &[3], &[3, 1])]
    #[case::three(3, &[2], &[2, 1, 1])]
    fn cle3_the_player_named_picks_and_divides(
        #[case] picked: usize,
        #[case] shares: &[u32],
        #[case] want: &[u32],
    ) {
        let game = game(3);
        let Run::Ask(asked) = play(&game, 4, Vec::new()) else {
            panic!("the permanents are picked");
        };
        assert_eq!(asked.player, FOE);
        let wolves = game.zone(Zone::Battlefield)[1..=picked].to_vec();
        let journal = std::iter::once((FOE, Choice::Cards(wolves)))
            .chain(shares.iter().map(|share| (FOE, Choice::Number(*share))))
            .collect();
        assert_eq!(dealt(play(&game, 4, journal)), want);
    }
}
