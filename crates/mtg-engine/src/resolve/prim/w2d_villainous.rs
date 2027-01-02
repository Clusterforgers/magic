//! `Effect::VillainousChoice`: a player faces a villainous choice (CR 701.56) and the resolution goes on with the option
//! they choose.

use mtg_cards::ability::Ability;
use mtg_cards::compile::table_words;
use mtg_cards::effect::Effect;
use mtg_cards::modify::{Duration, Modification};
use mtg_cards::refs::Ref;
use mtg_core::ids::PlayerId;

use super::repeat_each::{clear_pass, repeat_at};
use super::wrong_effect;
use crate::choose::Target;
use crate::choose::{ChoiceOption, OptionChooser, Optioned, pick_options};
use crate::resolve::tree::is_next_pass;
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::wording;

/// How an option is offered: what its effects do as a card says it (the prompt wording of a short effect, else the
/// card's own sentence), or its place when there are no words for them.
pub(super) fn w2d_label(effects: &[Effect], fallback: &str) -> ChoiceOption {
    let said = mp5_said(effects);
    let effects = said.as_slice();
    // The cost of a cumulative upkeep: "Add {R}, once for each counter".
    if let [
        Effect::RepeatWhile {
            effects,
            times: Some(mtg_cards::value::Amount::Counters { .. }),
            ask: None,
            ..
        },
    ] = effects
    {
        return match w2d_label(effects, fallback) {
            ChoiceOption::Label(text) if text != fallback => {
                ChoiceOption::Label(format!("{text}, once for each counter"))
            }
            other => other,
        };
    }
    let asked = wording::may_whole(effects);
    let sentence = || {
        let spell = |effects: Vec<Effect>| {
            table_words(&Ability::Spell {
                targets: Vec::new(),
                effects,
            })
        };
        // The name an effect binds its objects under changes none of its words ("discard a card").
        spell(effects.to_vec()).or_else(|| unbound(effects).and_then(spell))
    };
    let text = match asked.strip_suffix('?') {
        Some(text) if !text.is_empty() => text.to_owned(),
        _ => sentence().map_or_default(|text| {
            let mut text = text.trim_end_matches('.').to_owned();
            if let Some(first) = text.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            text
        }),
    };
    let text = if text.is_empty() {
        either_label(effects)
            .or_else(|| gained_label(effects))
            .or_else(|| super::ce7_chosen_words::label(effects))
            .or_else(|| super::ce7_chosen_words::from_exile(effects))
            .or_else(|| super::ce7_chosen_words::put(effects))
            .or_else(|| super::ce7_chosen_words::plain(effects))
            .or_else(|| super::ce8_option_words::label(effects))
            .or_else(|| each_label(effects))
            .or_else(|| repeated_label(effects))
            .unwrap_or_else(|| fallback.to_owned())
    } else {
        text
    };
    ChoiceOption::Label(text)
}

/// The words of an option that does `effects`; `None` while it has none and is offered by its place.
pub fn option_words(effects: &[Effect]) -> Option<String> {
    match w2d_label(effects, "") {
        ChoiceOption::Label(text) if !text.is_empty() => Some(text),
        _ => None,
    }
}

/// The words of an option that is a choice itself ("your choice of flying, vigilance, or lifelink" asks twice): both of
/// its options.
fn either_label(effects: &[Effect]) -> Option<String> {
    let [Effect::Either { first, second, .. }] = effects else {
        return None;
    };
    let words = |effects: &[Effect]| match w2d_label(effects, "") {
        ChoiceOption::Label(text) if !text.is_empty() => Some(text),
        _ => None,
    };
    let first = words(first)?;
    let second = words(second)?;
    let second = second
        .get(..1)
        .map(|letter| letter.to_ascii_lowercase() + &second[1..])
        .unwrap_or(second);
    Some(format!(
        "{}, or {second}",
        first.strip_prefix("You may ").unwrap_or(&first)
    ))
}

/// The words of several effects one after the other, or none when one of them has none.
fn each_label(effects: &[Effect]) -> Option<String> {
    let done: Vec<&Effect> = effects
        .iter()
        .filter(|effect| !matches!(effect, Effect::Bind { .. }))
        .collect();
    if done.len() == effects.len() && done.len() < 2 {
        return None;
    }
    let words = |effect: &&Effect| match w2d_label(std::slice::from_ref(*effect), "") {
        ChoiceOption::Label(text) if !text.is_empty() => Some(text),
        _ => None,
    };
    let said: Vec<String> = done.iter().map(words).collect::<Option<_>>()?;
    (!said.is_empty()).then(|| said.join(". "))
}

/// The words of what is done at least once and then as often as the player likes: "flip a coin".
fn repeated_label(effects: &[Effect]) -> Option<String> {
    match effects.first()? {
        Effect::RepeatWhile {
            effects,
            at_least_once: true,
            ..
        } => option_words(effects),
        _ => None,
    }
}

/// The question of a "may" before a choice of two effects: both of them, or none when one has no words.
pub(super) fn ce7_either_question(effects: &[Effect]) -> Option<String> {
    either_label(effects).map(|said| format!("{said}?"))
}

/// The words of keywords one object gains: "Gains flying until end of turn", "Gains flying" for good.
fn gained_label(effects: &[Effect]) -> Option<String> {
    let [
        Effect::Continuous {
            affected: Ref::Target(_) | Ref::Bound(_) | Ref::This | Ref::Triggering,
            mods,
            duration,
        },
    ] = effects
    else {
        return None;
    };
    if !mods
        .iter()
        .all(|change| matches!(change, Modification::AddKeyword(_)))
    {
        return None;
    }
    let of_source = Effect::Continuous {
        affected: Ref::This,
        mods: mods.clone(),
        duration: if *duration == Duration::Forever {
            Duration::UntilEndOfTurn
        } else {
            duration.clone()
        },
    };
    let text = table_words(&Ability::Spell {
        targets: Vec::new(),
        effects: vec![of_source],
    })?;
    let (_, gains) = text.trim_end_matches('.').split_once("gains ")?;
    let gains = if *duration == Duration::Forever {
        gains.trim_end_matches(" until end of turn")
    } else {
        gains
    };
    Some(format!("Gains {gains}"))
}

/// The effects a player reads: the entries for the log that something was done (`Effect::Performed`) say nothing.
fn mp5_said(effects: &[Effect]) -> Vec<Effect> {
    effects
        .iter()
        .filter(|effect| !matches!(effect, Effect::Performed { .. }))
        .cloned()
        .collect()
}

/// The option as `player` is offered it: from their side when another player's effect asks them (`chooser_words`).
pub(super) fn w2d_option(
    cx: &Cx<'_>,
    player: PlayerId,
    effects: &[Effect],
    fallback: &str,
) -> ChoiceOption {
    if let Some(said) = super::chooser_words::for_chooser(cx, player, effects) {
        return ChoiceOption::Label(said);
    }
    let mut label = w2d_label(effects, fallback);
    if matches!(&label, ChoiceOption::Label(text) if text == fallback)
        && let Some(own) = clp_done_by_chooser(cx, player, effects)
    {
        label = w2d_label(&own, fallback);
    }
    match label {
        ChoiceOption::Label(text) => {
            let said = super::chooser_words::quoted(cx, player, &text);
            ChoiceOption::Label(said.replace('~', &super::chooser_words::source_name(cx)))
        }
        other => other,
    }
}

/// The effects with every step the chooser does said of "you", for those no words say otherwise ("its controller creates
/// a token", chosen by that controller); none when no step names them.
fn clp_done_by_chooser(cx: &Cx<'_>, player: PlayerId, effects: &[Effect]) -> Option<Vec<Effect>> {
    let mut value = serde_json::to_value(effects).ok()?;
    let mut named = false;
    for step in value.as_array_mut()? {
        let Some(fields) = step
            .as_object_mut()
            .and_then(|step| step.values_mut().next())
            .and_then(serde_json::Value::as_object_mut)
        else {
            continue;
        };
        let by_chooser = fields
            .get("who")
            .and_then(|who| serde_json::from_value::<Ref>(who.clone()).ok())
            .and_then(|who| cx.scope.players(&who).ok())
            .is_some_and(|players| players == [player]);
        if by_chooser {
            fields.remove("who");
            named = true;
        }
    }
    named.then(|| serde_json::from_value(value).ok()).flatten()
}

/// The effects with the names they bind objects under left out, and the player who puts counters, who is the one the
/// option is shown to; none when they no longer read as effects.
fn unbound(effects: &[Effect]) -> Option<Vec<Effect>> {
    fn strip(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(map) => {
                map.remove("as");
                if let Some(put) = map
                    .get_mut("PutCounters")
                    .and_then(|put| put.as_object_mut())
                {
                    put.remove("by");
                }
                map.values_mut().for_each(strip);
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut value = serde_json::to_value(effects).ok()?;
    strip(&mut value);
    serde_json::from_value(value).ok()
}

/// The name under which the times the player still faces the choice after this one are counted, one name for each
/// choice; no card can write it, since a name has no `~`.
fn faces_name(cx: &Cx<'_>) -> String {
    let at: Vec<String> = repeat_at(cx).iter().map(ToString::to_string).collect();
    format!("~faces:{}", at.join("."))
}

/// The first player the effect names who is still in the game chooses one of the two options, a public choice, and the
/// step goes into it; nobody in the game to choose is no choice. A player a rule makes face the choice additional times
/// (`Rule::R6700VillainousAgain`) faces it again after each option done (the tree comes back to the choice), the names
/// the option bound freed, until they faced it that many more times.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::VillainousChoice {
        who, first, second, ..
    } = effect
    else {
        return Err(wrong_effect("VillainousChoice"));
    };
    let state = cx.state();
    let Some(player) = cx
        .scope
        .players(who)?
        .into_iter()
        .find(|player| state.is_alive(*player))
    else {
        return Ok(Run::events(Vec::new()));
    };
    let name = faces_name(cx);
    let again = is_next_pass(cx.resolving.position());
    let left = if again {
        cx.resolving.bindings().get(&name).map_or(0, Vec::len)
    } else {
        crate::rules::r6700_villainous_extra(state, player)
    };
    let mut bound: Vec<(String, Vec<Target>)> = Vec::new();
    if again {
        // The last time faced is done: what its option bound stays for the effects after the choice.
        if left == 0 {
            return Ok(Run::Done {
                events: Vec::new(),
                bound,
                snapshots: Vec::new(),
                next: Next::Sibling,
            });
        }
        let options: Vec<Effect> = first.iter().chain(second.iter()).cloned().collect();
        bound.extend(clear_pass(cx, &options, std::slice::from_ref(&name)));
    }
    let run = choose_between(cx, player, first, second, "Face a villainous choice.")?;
    Ok(match run {
        Run::Done {
            events,
            bound: chosen,
            snapshots,
            next,
        } => {
            // Only the length counts: one stand-in entry for each time the player faces the choice after this one.
            let remaining = if again { left - 1 } else { left };
            if remaining > 0 {
                bound.push((name, vec![Target::Player(player); remaining]));
            }
            bound.extend(chosen);
            Run::Done {
                events,
                bound,
                snapshots,
                next,
            }
        }
        other => other,
    })
}

/// `player` chooses one of the two lists, a public choice, and the step goes into it.
pub(super) fn choose_between(
    cx: &Cx<'_>,
    player: PlayerId,
    first: &[Effect],
    second: &[Effect],
    text: &str,
) -> Result<Run, ResolveError> {
    let chooser = OptionChooser {
        player,
        options: super::cl20_apart::told_apart(
            cx,
            player,
            vec![
                w2d_option(cx, player, first, "The first option"),
                w2d_option(cx, player, second, "The second option"),
            ],
            &[first, second],
        ),
        text: text.to_owned(),
    };
    Ok(match pick_options(cx, &[chooser])? {
        Optioned::Ask(decision) => Run::Ask(decision),
        Optioned::Done(taken) => Run::Done {
            events: Vec::new(),
            bound: Vec::new(),
            snapshots: Vec::new(),
            next: Next::Enter(taken.first().map_or(0, |(_, picked)| *picked)),
        },
    })
}

#[cfg(test)]
mod tests {
    //! Goal: a villainous choice asks the player it names (not the controller) between the two options in the words of their effects, goes into the option chosen, asks nobody when that player has left, and refuses another effect by name.
    use rstest::rstest;

    use super::*;
    use crate::choose::Choice;
    use crate::decision::DecisionKind;
    use crate::fixtures::{creature, state};
    use crate::resolve::{Resolving, Scope};
    use crate::state::GameState;
    use crate::zones::Zone;
    use mtg_core::ids::PlayerId;

    const FACED: &str = r#"{"VillainousChoice":{"who":"Opponents","first":[{"Draw":{}}],"second":[{"GainLife":{"amount":3}}]}}"#;

    fn game() -> GameState {
        state(
            vec![vec![], vec![]],
            vec![vec![creature("Source", 1, 1)], vec![]],
        )
    }

    fn play(
        game: &GameState,
        journal: Vec<(PlayerId, Choice)>,
        json: &str,
    ) -> Result<Run, ResolveError> {
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let resolving = Resolving {
            journal,
            ..Resolving::begin(source.id())
        };
        let cx = Cx {
            scope: Scope::announcing(game, PlayerId(0), source.reference()),
            resolving: &resolving,
        };
        run(&cx, &serde_json::from_str(json).unwrap())
    }

    #[test]
    fn the_player_it_names_is_asked_between_the_two_options() {
        let Run::Ask(decision) = play(&game(), Vec::new(), FACED).unwrap() else {
            panic!("a villainous choice asks");
        };
        assert_eq!(decision.player, PlayerId(1));
        let DecisionKind::ChooseOption(options) = decision.kind else {
            panic!("the options are labels");
        };
        assert_eq!(
            options.options,
            [
                ChoiceOption::Label("Source's controller draws a card".to_owned()),
                ChoiceOption::Label("Source's controller gains 3 life".to_owned())
            ]
        );
    }

    #[rstest]
    #[case::the_first(0)]
    #[case::the_second(1)]
    fn the_option_chosen_is_entered(#[case] picked: usize) {
        let run = play(&game(), vec![(PlayerId(1), Choice::Option(picked))], FACED).unwrap();
        assert!(matches!(run, Run::Done { next: Next::Enter(n), .. } if n == picked));
    }

    #[rstest]
    #[case::a_keyword_of_a_target(
        r#"[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Flying"}],"duration":"UntilEndOfTurn"}}]"#,
        "Gains flying until end of turn"
    )]
    #[case::a_choice_within(
        r#"[{"Either":{"first":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Vigilance"}],"duration":"UntilEndOfTurn"}}],"second":[{"Draw":{}}]}}]"#,
        "Gains vigilance until end of turn, or draw a card"
    )]
    #[case::an_upkeep_paid_for_each_counter(
        r#"[{"RepeatWhile":{"condition":{"Compare":{"left":1,"op":"Ge","right":1}},"effects":[{"Choose":{"from":"Opponents","as":"o"}},{"GainLife":{"who":{"Bound":"o"},"amount":1}}],"most":20,"times":{"Counters":{"on":"This","counter":{"Other":"age"}}}}}]"#,
        "An opponent gains 1 life, once for each counter"
    )]
    fn an_option_says_what_the_target_gains(#[case] effects: &str, #[case] said: &str) {
        let effects: Vec<Effect> = serde_json::from_str(effects).unwrap();
        assert_eq!(
            w2d_label(&effects, "The first option"),
            ChoiceOption::Label(said.to_owned())
        );
    }

    #[test]
    fn another_effect_is_refused_by_name() {
        assert!(matches!(
            play(&game(), Vec::new(), r#"{"Draw":{}}"#),
            Err(ResolveError::Invalid(message)) if message.contains("VillainousChoice")
        ));
    }

    /// The option `list` with the steps that `chooser` does said of "you".
    fn said_to_the_chooser(
        mut list: serde_json::Value,
        chooser: &serde_json::Value,
    ) -> serde_json::Value {
        let steps = list.as_array_mut().into_iter().flatten();
        for fields in steps
            .filter_map(|step| step.as_object_mut()?.values_mut().next()?.as_object_mut())
            .filter(|fields| fields.get("who") == Some(chooser))
        {
            fields.remove("who");
        }
        list
    }

    /// The options of the choices in `value` that have no words, each with the card.
    fn wordless(value: &serde_json::Value, name: &str, found: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, body) in map {
                    let lists: Vec<&serde_json::Value> = match key.as_str() {
                        "OneOf" => (body["options"].as_array().into_iter().flatten()).collect(),
                        "Either" | "VillainousChoice" => vec![&body["first"], &body["second"]],
                        _ => Vec::new(),
                    };
                    for list in lists {
                        let silent = |list: serde_json::Value| {
                            serde_json::from_value::<Vec<Effect>>(list).is_ok_and(|effects| {
                                w2d_label(&effects, "") == ChoiceOption::Label(String::new())
                            })
                        };
                        // A step the chooser does is offered as their own (`clp_done_by_chooser`).
                        if silent(list.clone())
                            && silent(said_to_the_chooser(list.clone(), &body["who"]))
                        {
                            found.push(format!("{name}: {list}"));
                        }
                    }
                    wordless(body, name, found);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    wordless(item, name, found);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn ce7_the_options_of_the_cards_are_offered_in_words() {
        let mut found = Vec::new();
        for dir in ["../mtg-cards/cards", "../mtg-cli/drafts"] {
            for file in std::fs::read_dir(dir).unwrap() {
                let path = file.unwrap().path();
                if path.extension().is_none_or(|kind| kind != "json") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                // Reading a file is the slow part: most cards ask no such choice.
                if ["\"OneOf\"", "\"Either\"", "\"VillainousChoice\""]
                    .iter()
                    .any(|choice| text.contains(choice))
                {
                    let card: serde_json::Value = serde_json::from_str(&text).unwrap();
                    wordless(
                        &card,
                        path.file_stem().unwrap().to_str().unwrap(),
                        &mut found,
                    );
                }
            }
        }
        assert!(
            found.is_empty(),
            "options offered by their place alone:\n{}",
            found.join("\n")
        );
    }
}
