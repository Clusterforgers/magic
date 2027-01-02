//! Options whose words are the same: each says what it stands for besides, so the player who chooses tells them apart ("turn
//! a pile of your choice face up", "puts one of those piles into your hand").

use mtg_cards::effect::Effect;
use mtg_cards::refs::Ref;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::choose::{ChoiceOption, Target};
use crate::resolve::Cx;
use crate::zones::Zone;

/// Words for the places of the options.
const PLACES: [&str; 6] = ["first", "second", "third", "fourth", "fifth", "sixth"];

/// The options as `player` is offered them, those with the same words told apart by what their first bound name stands for.
pub(super) fn told_apart(
    cx: &Cx<'_>,
    player: PlayerId,
    mut labels: Vec<ChoiceOption>,
    ways: &[&[Effect]],
) -> Vec<ChoiceOption> {
    let alike: Vec<bool> = labels
        .iter()
        .map(|one| labels.iter().filter(|other| *other == one).count() > 1)
        .collect();
    for (at, label) in labels.iter_mut().enumerate() {
        let (true, ChoiceOption::Label(text), Some(way)) = (alike[at], label, ways.get(at)) else {
            continue;
        };
        let place = PLACES.get(at).copied().unwrap_or("last");
        let named = stands_for(cx, player, way);
        *text = match named {
            Some(named) => format!("{text} (the {place}: {named})"),
            None => format!("{text} (the {place})"),
        };
    }
    labels
}

/// What the first name the steps read stands for: the names of its cards where the choice tells nobody more than they may
/// see, else how many cards it holds.
fn stands_for(cx: &Cx<'_>, player: PlayerId, way: &[Effect]) -> Option<String> {
    let value = serde_json::to_value(way).ok()?;
    let name = first_bound(&value)?;
    let found = cx.scope.refs(&Ref::Bound(name)).ok()?;
    if found.is_empty() {
        return Some("nothing".to_owned());
    }
    let reveals = matches!(way.first(), Some(Effect::Reveal { .. }));
    let state = cx.state();
    let names: Option<Vec<String>> = found
        .iter()
        .map(|target| match target {
            Target::Object(object) => {
                let seen = if reveals {
                    sees(cx, player, object.id)
                } else {
                    state.alive_players().all(|seat| sees(cx, seat, object.id))
                };
                let card = state.object(object.id).filter(|_| seen)?;
                Some(card.card().name.clone())
            }
            Target::Player(_) => None,
        })
        .collect();
    Some(names.map_or_else(
        || match found.len() {
            1 => "one card".to_owned(),
            many => format!("{many} cards"),
        },
        |names| names.join(", "),
    ))
}

/// Whether the seat knows which card it is: it was shown to them, or it lies in a zone for all to see and not face down
/// for them.
fn sees(cx: &Cx<'_>, seat: PlayerId, id: ObjectId) -> bool {
    let state = cx.state();
    let open = state.object(id).is_some_and(|object| {
        !matches!(object.zone(), Zone::Hand(_) | Zone::Library(_)) && state.may_look_at(seat, id)
    });
    open || state.is_shown_to(seat, id)
}

/// The first name a step reads what was bound under.
fn first_bound(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::Object(fields) => fields
            .get("Bound")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .or_else(|| fields.values().find_map(first_bound)),
        serde_json::Value::Array(items) => items.iter().find_map(first_bound),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: options with the same words are offered with what each stands for, and options that differ stay as they are.
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::resolve::{Resolving, Scope};

    #[rstest]
    #[case::alike(["Reveal them", "Reveal them"], ["Reveal them (the first: One)", "Reveal them (the second: Two)"])]
    #[case::apart(["Reveal them", "Draw a card"], ["Reveal them", "Draw a card"])]
    fn the_same_words_are_told_apart(#[case] words: [&str; 2], #[case] offered: [&str; 2]) {
        let game = state(
            vec![vec![], vec![]],
            vec![vec![creature("One", 1, 1), creature("Two", 1, 1)], vec![]],
        );
        let on_table = game.zone(Zone::Battlefield).to_vec();
        let mut resolving = Resolving::begin(on_table[0]);
        for (name, id) in ["a", "b"].into_iter().zip(&on_table) {
            let held = Target::Object(game.object(*id).unwrap().reference());
            resolving.bindings.insert(name.to_owned(), vec![held]);
        }
        let mut scope = Scope::announcing(
            &game,
            PlayerId(0),
            game.object(on_table[0]).unwrap().reference(),
        );
        scope.bindings = &resolving.bindings;
        let cx = Cx {
            scope,
            resolving: &resolving,
        };
        let ways: Vec<Vec<Effect>> = ["a", "b"]
            .iter()
            .map(|name| {
                serde_json::from_str(&format!(
                    r#"[{{"Reveal":{{"what":{{"Bound":"{name}"}}}}}}]"#
                ))
                .unwrap()
            })
            .collect();
        let ways: Vec<&[Effect]> = ways.iter().map(Vec::as_slice).collect();
        let labels = words
            .map(|one| ChoiceOption::Label(one.to_owned()))
            .to_vec();
        let got = told_apart(&cx, PlayerId(0), labels, &ways);
        assert_eq!(
            got,
            offered
                .map(|one| ChoiceOption::Label(one.to_owned()))
                .to_vec()
        );
    }
}
