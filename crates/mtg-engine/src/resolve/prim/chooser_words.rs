//! What an effect would do, in words for the player who chooses about it: "you" is the one who chooses, and the
//! controller of the spell or ability is named by its source ("~'s controller draws a card") when another player decides
//! for them.

use mtg_cards::effect::{Destination, Effect, Place};
use mtg_cards::refs::Ref;
use mtg_cards::value::{Amount, StatKind};
use mtg_core::ids::{ObjectId, PlayerId};

use super::pay;
use crate::resolve::Cx;
use crate::wording;
use crate::zones::Zone;

/// One thing an effect does: who does it, the verb and the rest.
struct Deed {
    who: PlayerId,
    verb: &'static str,
    rest: String,
}

impl Deed {
    /// "draw a card" for the one who chooses, "Hill Giant's controller draws a card" for the controller.
    fn said(&self, cx: &Cx<'_>, chooser: PlayerId, bare: bool) -> String {
        let Deed { who, verb, rest } = self;
        if *who == chooser {
            // A loss is said as what happens to the player, not as something to do.
            if bare && *verb != "lose" {
                format!("{verb} {rest}")
            } else {
                format!("you {verb} {rest}")
            }
        } else {
            format!("{} {} {rest}", named(cx, *who), third_person(verb))
        }
    }
}

/// The player as one who is not "you": the controller by the source, any other by their seat.
fn named(cx: &Cx<'_>, player: PlayerId) -> String {
    if player == cx.controller() {
        format!("{}'s controller", source_name(cx))
    } else {
        format!("seat {}", player.index() + 1)
    }
}

/// The name of the source of the spell or ability; an ability is named by the card it is of.
pub(super) fn source_name(cx: &Cx<'_>) -> String {
    let state = cx.state();
    state
        .object(cx.scope.source.id)
        .map_or_else(|| "this effect".to_owned(), |o| o.card().name.clone())
}

fn third_person(verb: &str) -> String {
    match verb {
        "scry" => "scries".to_owned(),
        _ => format!("{verb}s"),
    }
}

/// The options of a choice, or the question of a "may", for `chooser`: what the effects do, opening with a capital. None
/// when the controller chooses, whose own words the card has, or when an effect has no words here.
pub(super) fn for_chooser(cx: &Cx<'_>, chooser: PlayerId, effects: &[Effect]) -> Option<String> {
    if chooser == cx.controller() || effects.is_empty() {
        return None;
    }
    let mut said: Vec<String> = Vec::new();
    let mut own = false;
    for (at, effect) in effects.iter().enumerate() {
        said.push(match effect {
            // What a named thing is bound for says nothing.
            // What the controller goes on to choose or cast is no news about the option.
            Effect::Bind { .. }
            | Effect::Performed { .. }
            | Effect::Choose { .. }
            | Effect::CastFromZone { .. }
                if at > 0 =>
            {
                continue;
            }
            Effect::DealDamage {
                source: None,
                to,
                amount,
                ..
            } => {
                let [to] = cx.scope.players(to).ok()?[..] else {
                    return None;
                };
                let to = if to == chooser {
                    "you".to_owned()
                } else {
                    named(cx, to)
                };
                format!(
                    "{} deals {} to {to}",
                    source_name(cx),
                    counted(cx, amount, effects, "damage")?
                )
            }
            Effect::Pay {
                who,
                cost,
                paid,
                unpaid,
                ..
            } if paid.is_empty() && cx.scope.players(who).ok()? == [chooser] => {
                let price = wording::pay(&pay::said(&pay::price_of(cost).ok()?));
                let price = price.trim_end_matches('?');
                let or_else = for_chooser(cx, chooser, unpaid)?;
                format!("{}, or {}", lower_first(price), lower_first(&or_else))
            }
            other => {
                let deed = deed(cx, chooser, other, effects)?;
                // "Discard 3 cards, then draw 5 cards": what follows the chooser's own deed is said the same way.
                let bare = at == 0 || own;
                own = bare && deed.who == chooser;
                deed.said(cx, chooser, bare)
            }
        });
    }
    Some(capitalized(&said.join(", then ")))
}

/// The question whether `chooser` lets the effects happen: "Draw a card?" for their own doing, "Have Shakedown Heavy's
/// controller draw a card?" for the controller's.
pub(super) fn may_for(cx: &Cx<'_>, chooser: PlayerId, effects: &[Effect]) -> Option<String> {
    if chooser == cx.controller() {
        return None;
    }
    if let [effect] = effects
        && let Some(deed) = deed(cx, chooser, effect, effects)
        && deed.who != chooser
    {
        return Some(format!(
            "Have {} {} {}?",
            named(cx, deed.who),
            deed.verb,
            deed.rest
        ));
    }
    for_chooser(cx, chooser, effects).map(|said| format!("{said}?"))
}

/// The label of an option whose words are the card's to its controller ("you" is not the one who chooses).
pub(super) fn quoted(cx: &Cx<'_>, chooser: PlayerId, text: &str) -> String {
    if chooser == cx.controller() {
        return text.to_owned();
    }
    let speaks_to_you = text
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| matches!(word.to_lowercase().as_str(), "you" | "your"));
    if speaks_to_you {
        format!("For {}: \"{text}\"", named(cx, cx.controller()))
    } else {
        text.to_owned()
    }
}

/// What the effect has one player do, when it is one of the plain deeds.
fn deed(cx: &Cx<'_>, chooser: PlayerId, effect: &Effect, among: &[Effect]) -> Option<Deed> {
    let one = |who: &Ref| match cx.scope.players(who).ok()?.as_slice() {
        [player] => Some(*player),
        _ => None,
    };
    let (who, verb, rest) = match effect {
        Effect::Draw { who, count, .. } => (one(who)?, "draw", cards(cx, count)?),
        Effect::Discard {
            who,
            count,
            random: false,
            filter: None,
            by: None,
            optional: false,
            ..
        } => (one(who)?, "discard", cards(cx, count)?),
        Effect::Mill { who, count, .. } => (one(who)?, "mill", cards(cx, count)?),
        Effect::Scry { who, count } => (one(who)?, "scry", number(cx, count)?.to_string()),
        Effect::Surveil { who, count, .. } => {
            (one(who)?, "surveil", number(cx, count)?.to_string())
        }
        Effect::GainLife { who, amount } => {
            (one(who)?, "gain", counted(cx, amount, among, "life")?)
        }
        Effect::LoseLife { who, amount } => {
            (one(who)?, "lose", counted(cx, amount, among, "life")?)
        }
        Effect::Sacrifice {
            who, filter, count, ..
        } => {
            let count = usize::try_from(number(cx, count)?).ok()?;
            let text = wording::sacrifice(filter, count);
            let rest = text.strip_prefix("Sacrifice ")?.trim_end_matches('.');
            (one(who)?, "sacrifice", rest.to_owned())
        }
        // The controller moves a pile: a card the chooser may not look at is only counted.
        Effect::Move {
            what,
            to: to @ (Destination::Hand | Destination::Graveyard),
            ..
        } => {
            let ids: Vec<ObjectId> = cx.scope.objects(what).ok()?.iter().map(|o| o.id).collect();
            let place = match to {
                Destination::Hand => "hand",
                _ => "graveyard",
            };
            (
                cx.controller(),
                "put",
                format!("{} into their {place}", pile(cx, chooser, &ids)?),
            )
        }
        // The owner puts their card away.
        Effect::Move {
            what,
            to: Destination::Library { place, .. },
            ..
        } => {
            let [object] = cx.scope.objects(what).ok()?[..] else {
                return None;
            };
            let card = cx.state().object(object.id)?;
            let place = match place {
                Place::Top => "on top",
                Place::Bottom => "on the bottom",
                _ => return None,
            };
            let whose = if card.owner() == chooser {
                "your"
            } else {
                "its owner's"
            };
            let name = &card.card().name;
            (chooser, "put", format!("{name} {place} of {whose} library"))
        }
        _ => return None,
    };
    Some(Deed { who, verb, rest })
}

/// The names of the cards `viewer` may identify and how many they may not: "Bear and 2 face-down cards"; none when a
/// card is a permanent or a spell, which goes to its owner.
fn pile(cx: &Cx<'_>, viewer: PlayerId, ids: &[ObjectId]) -> Option<String> {
    let state = cx.state();
    let mut names = Vec::new();
    let mut unseen = 0_usize;
    for id in ids {
        let object = state.object(*id)?;
        let seen = match object.zone() {
            Zone::Battlefield | Zone::Stack => return None,
            Zone::Hand(_) | Zone::Library(_) => state.is_shown_to(viewer, *id),
            _ => state.may_look_at(viewer, *id),
        };
        if seen {
            names.push(object.card().name.clone());
        } else {
            unseen += 1;
        }
    }
    match unseen {
        0 => {}
        1 => names.push("1 face-down card".to_owned()),
        count => names.push(format!("{count} face-down cards")),
    }
    let last = names.pop()?;
    Some(if names.is_empty() {
        last
    } else {
        format!("{} and {last}", names.join(", "))
    })
}

/// "a card", "3 cards".
fn cards(cx: &Cx<'_>, count: &Amount) -> Option<String> {
    Some(match number(cx, count)? {
        1 => "a card".to_owned(),
        count => format!("{count} cards"),
    })
}

fn number(cx: &Cx<'_>, amount: &Amount) -> Option<i64> {
    cx.scope.amount(amount).ok().filter(|count| *count >= 0)
}

/// "3 life", or "life equal to the total mana value of those cards" for the cards an effect among these is yet to bind.
fn counted(cx: &Cx<'_>, amount: &Amount, among: &[Effect], of: &str) -> Option<String> {
    if let Amount::Stat {
        of: Ref::Bound(name),
        stat: StatKind::ManaValue,
    } = amount
        && among
            .iter()
            .any(|effect| matches!(effect, Effect::Mill { bind: Some(bound), .. } if bound == name))
    {
        return Some(format!("{of} equal to the total mana value of those cards"));
    }
    Some(format!("{} {of}", number(cx, amount)?))
}

fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The text opening in lower case, a name kept as it is.
fn lower_first(text: &str) -> String {
    let opens_deed = [
        "You ",
        "Pay ",
        "Sacrifice ",
        "Discard ",
        "Exile ",
        "Tap ",
        "Return ",
        "Put ",
    ]
    .iter()
    .any(|word| text.starts_with(word));
    if !opens_deed {
        return text.to_owned();
    }
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests {
    //! Goal: a choice about another player's effect is worded for the player who chooses: "you" is the chooser and the controller is named by the source, for each plain deed, an amount yet to be counted, a payment with its price and an owner's choice of place; the controller's own choices keep the card's words, and words that speak to the controller are quoted as theirs.
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::resolve::{Resolving, Scope};
    fn with<T>(run: impl FnOnce(&Cx<'_>) -> T) -> T {
        let game = state(
            vec![vec![], vec![]],
            vec![vec![creature("Stone", 1, 1)], vec![]],
        );
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let resolving = Resolving::begin(source.id());
        run(&Cx {
            scope: Scope::announcing(&game, PlayerId(0), source.reference()),
            resolving: &resolving,
        })
    }

    fn effects(json: &str) -> Vec<Effect> {
        serde_json::from_str(json).unwrap()
    }

    #[rstest]
    #[case::the_controllers_draw(r#"[{"Draw":{}}]"#, "Stone's controller draws a card")]
    #[case::the_choosers_draw(r#"[{"Draw":{"who":"Opponents","count":2}}]"#, "Draw 2 cards")]
    #[case::a_loss(r#"[{"LoseLife":{"who":"Opponents","amount":3}}]"#, "You lose 3 life")]
    #[case::cards_yet_to_be_milled(
        r#"[{"Mill":{"count":2,"as":"m"}},{"LoseLife":{"who":"Opponents","amount":{"Stat":{"of":{"Bound":"m"},"stat":"ManaValue"}}}}]"#,
        "Stone's controller mills 2 cards, then you lose life equal to the total mana value of those cards"
    )]
    #[case::damage(
        r#"[{"DealDamage":{"to":"Opponents","amount":3}}]"#,
        "Stone deals 3 damage to you"
    )]
    #[case::a_price(
        r#"[{"Pay":{"who":"Opponents","cost":[{"Discard":{}}],"unpaid":[{"LoseLife":{"who":"Opponents","amount":3}}]}}]"#,
        "Discard a card, or you lose 3 life"
    )]
    #[case::someone_elses_card(
        r#"[{"Move":{"what":"This","to":{"Library":{"place":"Top"}}}}]"#,
        "Put Stone on top of its owner's library"
    )]
    fn says_an_option_from_the_choosers_side(#[case] json: &str, #[case] said: &str) {
        with(|cx| {
            let effects = effects(json);
            assert_eq!(
                for_chooser(cx, PlayerId(1), &effects).as_deref(),
                Some(said)
            );
            assert_eq!(for_chooser(cx, PlayerId(0), &effects), None);
        });
    }

    #[rstest]
    #[case::let_the_controller(r#"[{"Draw":{}}]"#, Some("Have Stone's controller draw a card?"))]
    #[case::do_it(r#"[{"Draw":{"who":"Opponents"}}]"#, Some("Draw a card?"))]
    #[case::no_words(r#"[{"Shuffle":{}}]"#, None)]
    fn asks_a_may_from_the_choosers_side(#[case] json: &str, #[case] said: Option<&str>) {
        with(|cx| {
            assert_eq!(may_for(cx, PlayerId(1), &effects(json)).as_deref(), said);
            assert_eq!(may_for(cx, PlayerId(0), &effects(json)), None);
        });
    }

    #[rstest]
    #[case::to_the_controller("You gain 4 life", "For Stone's controller: \"You gain 4 life\"")]
    #[case::to_nobody("Destroy it", "Destroy it")]
    fn words_to_the_controller_are_quoted(#[case] text: &str, #[case] label: &str) {
        with(|cx| {
            assert_eq!(quoted(cx, PlayerId(1), text), label);
            assert_eq!(quoted(cx, PlayerId(0), text), text);
        });
    }
}
