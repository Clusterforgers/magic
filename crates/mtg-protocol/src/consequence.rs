//! What follows from an answer, in the few words of a button or a question: what a payment turned down leads to, and
//! what a chosen opponent does (`docs/ui-design.md`, Flows of several steps, rule 6).

use mtg_cards::effect::{Effect, branches};
use mtg_cards::refs::{Pred, Ref, Selector};
use mtg_cards::value::Amount;
use mtg_core::card::CardType;

/// What No does where a payment is turned down, `effects` opening with the one that asks and `own` telling whether the
/// payer is the "you" of the text: "Let them draw", "Sacrifice it"; `None` where no short words say it.
pub(crate) fn unpaid(effects: &[Effect], own: bool) -> Option<String> {
    let [Effect::Pay { who, unpaid, .. }, ..] = effects else {
        return None;
    };
    // What the payer does is said to them; what the other player gets is let happen.
    let [only] = unpaid.as_slice() else {
        return None;
    };
    let payer = |player: &Ref| player == who;
    let theirs = |player: &Ref| *player == Ref::You && !own;
    let inner = match only {
        Effect::May { who, effects, .. } if theirs(who) => match effects.as_slice() {
            [inner] => inner,
            _ => return None,
        },
        other => other,
    };
    Some(match inner {
        Effect::Draw { who, .. } if theirs(who) => "Let them draw".to_owned(),
        Effect::CreateToken { who, .. } if theirs(who) => "Let them make a token".to_owned(),
        Effect::Counter { .. } => "Let it be countered".to_owned(),
        Effect::Destroy { what, .. } if one(what) => "Let it be destroyed".to_owned(),
        Effect::Sacrifice {
            who, filter, count, ..
        } if payer(who) && *count == Amount::one() => format!("Sacrifice {}", sacrificed(filter)?),
        Effect::Discard {
            who,
            count,
            random: false,
            filter: None,
            ..
        } if payer(who) => match fixed(count)? {
            1 => "Discard a card".to_owned(),
            count => format!("Discard {count} cards"),
        },
        Effect::LoseLife { who, amount } if payer(who) => format!("Lose {} life", fixed(amount)?),
        Effect::DealDamage { to, amount, .. } if payer(to) => {
            format!("Take {} damage", fixed(amount)?)
        }
        Effect::LoseGame { who, .. } if payer(who) => "Lose the game".to_owned(),
        _ => return None,
    })
}

/// The question of a choice of one opponent, `effects` opening with the one that asks, with what that opponent does:
/// "Choose an opponent to split the cards into two piles."; `None` where no short words say it.
pub(crate) fn opponent(effects: &[Effect]) -> Option<String> {
    let (first, rest) = effects.split_first()?;
    let Effect::Choose {
        from: Ref::Opponents,
        bind,
        ..
    } = first
    else {
        return None;
    };
    let does = rest.iter().find_map(|effect| done_by(effect, bind))?;
    Some(format!("Choose an opponent {does}."))
}

/// What the player bound as `bind` does in `effect`, after "Choose an opponent": "to draw 3 cards", "who loses 3 life".
fn done_by(effect: &Effect, bind: &str) -> Option<String> {
    let they = |player: &Ref| matches!(player, Ref::Bound(name) if name == bind);
    let cards = |count: &Amount| match count {
        Amount::Fixed(1) => "a card".to_owned(),
        Amount::Fixed(count) => format!("{count} cards"),
        _ => "cards".to_owned(),
    };
    Some(match effect {
        Effect::Choose {
            who,
            rest_as: Some(_),
            ..
        } if they(who) => "to split the cards into two piles".to_owned(),
        Effect::SeparatePiles { who, .. } if they(who) => {
            "to split the cards into two piles".to_owned()
        }
        Effect::SeparatePiles { chooser, .. } if they(chooser) => "to choose a pile".to_owned(),
        Effect::Draw { who, count, .. } if they(who) => format!("to draw {}", cards(count)),
        Effect::Discard { who, count, .. } if they(who) => format!("to discard {}", cards(count)),
        Effect::Mill { who, count, .. } if they(who) => format!("to mill {}", cards(count)),
        Effect::Sacrifice { who, filter, .. } if they(who) => {
            format!("to sacrifice {}", sacrificed(filter)?)
        }
        Effect::GainLife { who, amount } if they(who) => {
            format!("to gain {}life", amount_before(amount))
        }
        Effect::LoseLife { who, amount } if they(who) => {
            format!("to lose {}life", amount_before(amount))
        }
        Effect::CreateToken { who, .. } if they(who) => "to get a token".to_owned(),
        Effect::LookAtHand { of, .. } if they(of) => "whose hand you look at".to_owned(),
        other => {
            return branches(other)
                .into_iter()
                .flatten()
                .find_map(|inner| done_by(inner, bind));
        }
    })
}

/// A fixed amount with a space after it, and nothing for one the game counts.
fn amount_before(amount: &Amount) -> String {
    fixed(amount).map_or_else(String::new, |amount| format!("{amount} "))
}

/// The number of a fixed amount.
fn fixed(amount: &Amount) -> Option<i32> {
    match amount {
        Amount::Fixed(amount) => Some(*amount),
        _ => None,
    }
}

/// Whether `what` names one permanent the question is about.
fn one(what: &Ref) -> bool {
    matches!(
        what,
        Ref::This | Ref::Target(_) | Ref::Triggering | Ref::Attached
    )
}

/// What is sacrificed: "it" for the source, "a creature", "a permanent".
fn sacrificed(filter: &Selector) -> Option<&'static str> {
    Some(match filter.0.as_slice() {
        [] => "a permanent",
        [Pred::This] => "it",
        [Pred::Type(CardType::Creature)] => "a creature",
        [Pred::Type(CardType::Land)] => "a land",
        [Pred::Type(CardType::Artifact)] => "an artifact",
        [Pred::Type(CardType::Enchantment)] => "an enchantment",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    //! Goal: a payment turned down says what follows for the seat that pays, whoever "you" is, and a choice of an opponent says what that opponent does; whatever has no short true words keeps the plain ones.
    use rstest::rstest;

    use super::*;

    fn read(effects: &str) -> Vec<Effect> {
        serde_json::from_str(effects).unwrap()
    }

    #[rstest]
    #[case::rhystic_study(
        r#""who":"Triggering""#,
        r#"{"May":{"effects":[{"Draw":{}}]}}"#,
        false,
        Some("Let them draw")
    )]
    #[case::a_token(
        r#""who":"Opponents""#,
        r#"{"CreateToken":{"token":{"Named":"Treasure"}}}"#,
        false,
        Some("Let them make a token")
    )]
    #[case::your_own_draw(r#""who":"You""#, r#"{"Draw":{}}"#, true, None)]
    #[case::a_countered_spell(
        r#""who":{"ControllerOf":{"Target":0}}"#,
        r#"{"Counter":{"what":{"Target":0}}}"#,
        false,
        Some("Let it be countered")
    )]
    #[case::destroyed(
        r#""who":"You""#,
        r#"{"Destroy":{"what":"This"}}"#,
        true,
        Some("Let it be destroyed")
    )]
    #[case::upkeep(
        r#""who":"You""#,
        r#"{"Sacrifice":{"filter":["This"]}}"#,
        true,
        Some("Sacrifice it")
    )]
    #[case::a_creature(
        r#""who":"Triggering""#,
        r#"{"Sacrifice":{"who":"Triggering","filter":[{"Type":"Creature"}]}}"#,
        false,
        Some("Sacrifice a creature")
    )]
    #[case::somebody_elses_sacrifice(
        r#""who":"Triggering""#,
        r#"{"Sacrifice":{"filter":["This"]}}"#,
        false,
        None
    )]
    #[case::a_discard(r#""who":"You""#, r#"{"Discard":{}}"#, true, Some("Discard a card"))]
    #[case::two_discards(
        r#""who":"You""#,
        r#"{"Discard":{"count":2}}"#,
        true,
        Some("Discard 2 cards")
    )]
    #[case::at_random(r#""who":"You""#, r#"{"Discard":{"random":true}}"#, true, None)]
    #[case::life(
        r#""who":"Triggering""#,
        r#"{"LoseLife":{"who":"Triggering","amount":3}}"#,
        false,
        Some("Lose 3 life")
    )]
    #[case::counted_life(
        r#""who":"Triggering""#,
        r#"{"LoseLife":{"who":"Triggering","amount":"X"}}"#,
        false,
        None
    )]
    #[case::damage(
        r#""who":"Triggering""#,
        r#"{"DealDamage":{"to":"Triggering","amount":2}}"#,
        false,
        Some("Take 2 damage")
    )]
    #[case::a_pact(r#""who":"You""#, r#"{"LoseGame":{}}"#, true, Some("Lose the game"))]
    #[case::two_things(
        r#""who":"You""#,
        r#"{"LoseLife":{"amount":1}},{"Discard":{}}"#,
        true,
        None
    )]
    fn a_payment_turned_down_says_what_follows(
        #[case] who: &str,
        #[case] then: &str,
        #[case] own: bool,
        #[case] expected: Option<&str>,
    ) {
        let effects = read(&format!(
            r#"[{{"Pay":{{{who},"cost":"{{1}}","unpaid":[{then}]}}}}]"#
        ));
        assert_eq!(unpaid(&effects, own).as_deref(), expected);
    }

    #[rstest]
    #[case::splits(
        r#"{"Choose":{"who":{"Bound":"p"},"from":{"Bound":"top"},"as":"a","rest_as":"b"}}"#,
        Some("Choose an opponent to split the cards into two piles.")
    )]
    #[case::separates(r#"{"SeparatePiles":{"who":{"Bound":"p"},"what":{"Bound":"top"},"chooser":"You","as":"a","rest_as":"b"}}"#, Some("Choose an opponent to split the cards into two piles."))]
    #[case::picks_a_pile(r#"{"SeparatePiles":{"what":{"Bound":"top"},"chooser":{"Bound":"p"},"as":"a","rest_as":"b"}}"#, Some("Choose an opponent to choose a pile."))]
    #[case::draws_after_you(
        r#"{"Draw":{"count":3}},{"Draw":{"who":{"Bound":"p"},"count":3}}"#,
        Some("Choose an opponent to draw 3 cards.")
    )]
    #[case::sacrifices(
        r#"{"Sacrifice":{"who":{"Bound":"p"},"filter":[{"Type":"Creature"}]}}"#,
        Some("Choose an opponent to sacrifice a creature.")
    )]
    #[case::life(
        r#"{"GainLife":{"who":{"Bound":"p"},"amount":1}}"#,
        Some("Choose an opponent to gain 1 life.")
    )]
    #[case::counted_life(
        r#"{"LoseLife":{"who":{"Bound":"p"},"amount":"X"}}"#,
        Some("Choose an opponent to lose life.")
    )]
    #[case::looks(
        r#"{"LookAtHand":{"of":{"Bound":"p"}}}"#,
        Some("Choose an opponent whose hand you look at.")
    )]
    #[case::within_a_may(
        r#"{"May":{"effects":[{"Draw":{"who":{"Bound":"p"}}}]}}"#,
        Some("Choose an opponent to draw a card.")
    )]
    #[case::another_player(r#"{"Draw":{"who":{"Bound":"q"}}}"#, None)]
    #[case::kept_for_later(r#"{"Forget":{"slot":"chosen"}}"#, None)]
    fn a_choice_of_an_opponent_says_what_they_do(
        #[case] then: &str,
        #[case] expected: Option<&str>,
    ) {
        let effects = read(&format!(
            r#"[{{"Choose":{{"from":"Opponents","as":"p"}}}},{then}]"#
        ));
        assert_eq!(opponent(&effects).as_deref(), expected);
    }
}
