//! The opponents the controller attacked this turn, read from the turn's log of attacks (`Ref::AttackedThisTurn`), and
//! the opponents of named players (`Ref::OpponentsOf`).

use mtg_cards::value::TallyEvent;
use mtg_core::ids::PlayerId;

use super::Scope;
use crate::choose::Target;

impl Scope<'_> {
    /// The opponents of the controller that a creature the controller attacked with this turn attacked, in turn order: the
    /// players themselves, not those whose planeswalkers and battles alone were attacked (CR 508.6).
    pub(super) fn r5523_attacked_this_turn(&self, left: bool) -> Vec<PlayerId> {
        self.attacked_since(0, left)
    }

    /// The same of this combat (melee): a creature that entered attacking was never declared an attacker (CR 508.4).
    pub(super) fn attacked_opponents(&self, left: bool) -> Vec<PlayerId> {
        self.attacked_since(self.state.tallies.combat_from, left)
    }

    /// The opponents attacked in the turn's records from the place `from` on.
    fn attacked_since(&self, from: usize, left: bool) -> Vec<PlayerId> {
        let attacked: Vec<PlayerId> = self
            .state
            .tallies
            .records
            .iter()
            .skip(from)
            .filter(|record| {
                record.event == TallyEvent::Attacked && record.player == Some(self.controller)
            })
            .filter_map(|record| match record.other {
                Some(Target::Player(player)) => Some(player),
                Some(Target::Object(_)) | None => None,
            })
            .collect();
        self.opponents_among(&attacked, left)
    }

    /// The opponents of the controller among the players named, in turn order; with `left` those who have left the game
    /// follow, whom an amount counts though nothing can be done to them.
    pub(super) fn opponents_among(&self, named: &[PlayerId], left: bool) -> Vec<PlayerId> {
        let state = self.state;
        let gone = (0..state.players().len())
            .map(PlayerId::from_index)
            .filter(|player| left && !state.is_alive(*player));
        state
            .turn_order_from(state.turn().active())
            .into_iter()
            .chain(gone)
            .filter(|player| state.is_opponent(self.controller, *player) && named.contains(player))
            .collect()
    }

    /// How many players `who` names: the opponents attacked stay counted once they have left the game (melee).
    pub(super) fn players_counted(
        &self,
        who: &mtg_cards::refs::Ref,
    ) -> Result<usize, super::ResolveError> {
        use mtg_cards::refs::Ref;
        Ok(match who {
            Ref::Attacked => self.attacked_opponents(true).len(),
            Ref::AttackedThisTurn => self.r5523_attacked_this_turn(true).len(),
            Ref::PlayersWhere { who: of, test } if asks_the_turn(test) => {
                self.happened_to(of, test)?
            }
            who => self.players(who)?.len(),
        })
    }

    /// How many players of `of` something happened to this turn, those who left the game since among them (the Tymna the
    /// Weaver and Kaito, Bane of Nightmares rulings).
    fn happened_to(
        &self,
        of: &mtg_cards::refs::Ref,
        test: &mtg_cards::value::Condition,
    ) -> Result<usize, super::ResolveError> {
        let mut count = 0;
        for player in self.ce6_counted(of)? {
            let each = Scope {
                controller: player,
                asker: Some(self.controller),
                ..self.clone()
            };
            count += usize::from(each.holds(test)?);
        }
        Ok(count)
    }

    /// Whether a creature the controller attacked with this turn attacked one of the players `who` names, directly or
    /// through a planeswalker they controlled as it was attacked (`Condition::R123AttackedThisTurn`).
    pub(super) fn r123_attacked_this_turn(
        &self,
        who: &mtg_cards::refs::Ref,
    ) -> Result<bool, super::ResolveError> {
        let named = self.players(who)?;
        Ok(self.state.tallies.records.iter().any(|record| {
            record.event == TallyEvent::Attacked
                && record.player == Some(self.controller)
                && match record.other {
                    Some(Target::Player(player)) => named.contains(&player),
                    Some(Target::Object(_)) => record.other_shot.as_ref().is_some_and(|shot| {
                        shot.characteristics
                            .types
                            .contains(mtg_core::card::CardType::Planeswalker)
                            && named.contains(&shot.controller)
                    }),
                    None => false,
                }
        }))
    }

    /// The opponents of the players `inner` names, in turn order (`Ref::OpponentsOf`).
    pub(super) fn r5523_opponents_of(
        &self,
        inner: &mtg_cards::refs::Ref,
    ) -> Result<Vec<Target>, super::ResolveError> {
        let of = self.players(inner)?;
        let state = self.state;
        Ok(state
            .turn_order_from(state.turn().active())
            .into_iter()
            .filter(|player| of.iter().any(|named| state.is_opponent(*named, *player)))
            .map(Target::Player)
            .collect())
    }
}

/// Whether the condition reads how often something happened to "you" this turn and nothing of the table as it is.
fn asks_the_turn(test: &mtg_cards::value::Condition) -> bool {
    use mtg_cards::refs::Ref;
    use mtg_cards::value::{Amount, Condition};
    matches!(
        test,
        Condition::Compare { left: Amount::Tallied { who, .. }, right: Amount::Fixed(_), .. } if *who == Ref::You
    )
}
