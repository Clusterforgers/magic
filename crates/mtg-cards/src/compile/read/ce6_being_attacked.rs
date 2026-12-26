//! "Each player being attacked", "the number of opponents being attacked": the players a creature is attacking now, not
//! only a planeswalker of theirs; one whose attacker left combat is no longer attacked (CR 506.4).

use mtg_core::card::CardType;

use crate::refs::{Pred, Ref, Selector};
use crate::value::{Amount, Cmp, Condition};

/// "Player being attacked", as a card writes it after "for each".
pub(super) fn ce6_each_text(counted: &Amount) -> Option<String> {
    (*counted == ce6_being_attacked(Ref::EachPlayer)).then(|| "player being attacked".to_owned())
}

/// How many of the players `who` names are being attacked.
pub(super) fn ce6_being_attacked(who: Ref) -> Amount {
    Amount::Players(Ref::PlayersWhere {
        who: Box::new(who),
        test: Box::new(Condition::CountOf {
            subject: Ref::Each(Selector(vec![
                Pred::Type(CardType::Creature),
                Pred::AttackingPlayer(Ref::You),
            ])),
            selector: Selector::default(),
            op: Cmp::Gt,
            right: Amount::Fixed(0),
        }),
    })
}
