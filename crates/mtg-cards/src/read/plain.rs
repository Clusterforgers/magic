//! What effects do in one line of plain words, for a question or a label whose card has no sentence of its own.

use super::{ability_steps, names, steps, unphrased_steps};
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Ref, ZoneKind};
use crate::trigger::{Step, TriggerPattern};

/// What `effects`, some of those of `rules`, do, the player `who` (who is asked, or acts) spoken to as "you" and the
/// source by its `name`: "Draw a card, then discard a card". `None` when a part of them has no words.
pub fn plain_words(rules: &Ability, effects: &[Effect], who: &Ref, name: &str) -> Option<String> {
    let spoken = if *who == Ref::You {
        effects.to_vec()
    } else {
        spoken_to(effects, who)?
    };
    let targets = match rules {
        Ability::Spell { targets, .. }
        | Ability::Triggered { targets, .. }
        | Ability::Activated { targets, .. }
        | Ability::Loyalty { targets, .. } => targets.clone(),
        _ => Vec::new(),
    };
    let when = match rules {
        Ability::Triggered { when, .. } => when.clone(),
        _ => TriggerPattern::StepBegins {
            step: Step::Upkeep,
            whose: Ref::EachPlayer,
        },
    };
    let it = match &when {
        TriggerPattern::SpellCast { .. } => "that spell",
        TriggerPattern::ZoneChange { .. } => "that card",
        _ => "it",
    };
    let ability = Ability::Triggered {
        when,
        intervening_if: None,
        limit: None,
        from: ZoneKind::Battlefield,
        targets,
        effects: spoken,
    };
    if unphrased_steps(&ability) > 0 {
        return None;
    }
    let mut steps = steps::unnamed(&ability);
    names::worded(rules, &mut steps);
    let begins = steps
        .iter()
        .take_while(|step| step.text.starts_with("when: ") || step.text.starts_with("choose: "))
        .count();
    let steps = steps.get(begins..)?;
    let bare = |step: &super::Step| step.text.starts_with("also: ") || step.text.contains(" ones");
    if steps.is_empty() || steps.iter().any(bare) {
        return None;
    }
    let line = in_a_line(steps);
    if line.split_whitespace().any(inner_name) {
        return None;
    }
    let line = line
        .replace("this permanent", name)
        .replace("this spell", name)
        .replace("what triggered this", it)
        .replace("the amount from the triggering event", "that many");
    let mut line = line;
    steps::articles(&mut line);
    let mut letters = line.chars();
    let first = letters.next()?.to_uppercase();
    Some(first.chain(letters).collect())
}

/// Whether `word` is a name only the rules know: letters and a number run together ("r122", "exiled2").
fn inner_name(word: &str) -> bool {
    let word = word.trim_matches(|sign: char| !sign.is_ascii_alphanumeric());
    word.starts_with(|sign: char| sign.is_ascii_lowercase())
        && word.contains(|sign: char| sign.is_ascii_digit())
}

/// A triggered ability in one line of plain words, `it` for its source: "Whenever a creature dies, draw a card.". `None`
/// when a part of it has no words or it triggers only under a condition.
pub fn plain_trigger(ability: &Ability, it: &str) -> Option<String> {
    let Ability::Triggered {
        effects,
        targets,
        intervening_if: None,
        ..
    } = ability
    else {
        return None;
    };
    if !targets.is_empty() {
        return None;
    }
    let steps = worded_whole(ability)?;
    let event = steps.first()?.text.strip_prefix("when: ")?;
    let does = plain_words(ability, effects, &Ref::You, it)?;
    let mut letters = does.chars();
    let first = letters.next()?.to_lowercase();
    let lead = if event.starts_with("the beginning of ") {
        "At"
    } else {
        "Whenever"
    };
    Some(format!(
        "{lead} {}, {}.",
        event.replace("this permanent", it),
        first.chain(letters).collect::<String>()
    ))
}

/// The steps of `ability` while every part of it has words.
fn worded_whole(ability: &Ability) -> Option<Vec<super::Step>> {
    if unphrased_steps(ability) > 0 {
        return None;
    }
    let steps = ability_steps(ability);
    let bare = steps.iter().any(|step| step.text.starts_with("also: "));
    (!bare).then_some(steps)
}

/// `effects` with "you" for `who`, and the controller by name; `None` when an effect means the controller without saying it.
fn spoken_to(effects: &[Effect], who: &Ref) -> Option<Vec<Effect>> {
    let rules = serde_json::to_string(effects).ok()?;
    let said = rules.matches("\"You\"").count();
    let meant = format!("{effects:?}")
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .filter(|word| *word == "You")
        .count();
    if said != meant {
        return None;
    }
    let who = serde_json::to_string(who).ok()?;
    let rules = rules
        .replace("\"You\"", r#"{"ControllerOf":"This"}"#)
        .replace(&who, "\"You\"");
    serde_json::from_str(&rules).ok()
}

/// Who or what a step changes and for how long, said after what it gets.
fn changed(text: &str) -> Option<(&str, String)> {
    let (who, time) = text.strip_suffix(':')?.rsplit_once(", ")?;
    match time {
        "permanently" => Some((who, String::new())),
        _ if ["until ", "while ", "for as long "]
            .iter()
            .any(|lead| time.starts_with(lead)) =>
        {
            (!who.starts_with("if ")).then(|| (who, format!(" {time}")))
        }
        _ => None,
    }
}

/// The steps in one line: "choose one creature, then if it is red: destroy it; draw a card".
fn in_a_line(steps: &[super::Step]) -> String {
    let mut line = String::new();
    let mut at = 0;
    while let Some(step) = steps.get(at) {
        let opens = at > 0
            && steps
                .get(at - 1)
                .is_some_and(|last| last.text.ends_with(':'));
        let lead = if at == 0 {
            ""
        } else if opens {
            " "
        } else if step.depth == 0 {
            ", then "
        } else {
            "; "
        };
        line.push_str(lead);
        at += 1;
        // "the creature, until end of turn:" and what it gets: one sentence.
        if let Some((who, time)) = changed(&step.text) {
            let gets: Vec<&str> = steps[at..]
                .iter()
                .take_while(|under| under.depth > step.depth)
                .map(|under| under.text.as_str())
                .collect();
            at += gets.len();
            line.push_str(who);
            line.push(' ');
            line.push_str(&gets.join(" and "));
            line.push_str(&time);
        } else {
            line.push_str(&step.text);
        }
    }
    line
}

#[cfg(test)]
mod tests {
    //! Goal: the effects of any kind read as one line, spoken to the player who is asked; a shape without words has none.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::numbered("r122", true)]
    #[case::found_second("exiled2,", true)]
    #[case::a_number("4", false)]
    #[case::a_size("+1/+1", false)]
    #[case::mana("{2}{R}", false)]
    #[case::a_word("cards.", false)]
    fn a_name_of_the_rules_is_told_from_a_word(#[case] word: &str, #[case] inner: bool) {
        assert_eq!(inner_name(word), inner);
    }

    #[rstest]
    #[case::a_step(
        r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"Draw":{}}]}}"#,
        Some("At the beginning of each player's upkeep, draw a card.")
    )]
    #[case::an_event(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Draw":{}}]}}"#,
        Some("Whenever Bear dies, draw a card.")
    )]
    #[case::under_a_condition(
        r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"if":"InCombat","effects":[{"Draw":{}}]}}"#,
        None
    )]
    #[case::no_trigger(r#"{"Spell":{"effects":[{"Draw":{}}]}}"#, None)]
    fn a_trigger_reads_as_one_line(#[case] ability: &str, #[case] line: Option<&str>) {
        let ability: Ability = serde_json::from_str(ability).unwrap();
        assert_eq!(plain_trigger(&ability, "Bear").as_deref(), line);
    }

    #[rstest]
    #[case::two_steps(
        r#"[{"Draw":{}},{"LoseLife":{"amount":1}}]"#,
        r#""You""#,
        Some("Draw a card, then lose 1 life")
    )]
    #[case::its_own_name(
        r#"[{"Transform":{"what":"This"}}]"#,
        r#""You""#,
        Some("Transform Bear")
    )]
    #[case::another_player_asked(
        r#"[{"Draw":{"who":"ActivePlayer"}}]"#,
        r#""ActivePlayer""#,
        Some("Draw a card")
    )]
    #[case::the_controller_unsaid(r#"[{"Draw":{}}]"#, r#""ActivePlayer""#, None)]
    #[case::a_condition(
        r#"[{"If":{"condition":"InCombat","then":[{"Draw":{}}]}}]"#,
        r#""You""#,
        Some("If it is combat: draw a card")
    )]
    #[case::a_change(
        r#"[{"Continuous":{"affected":"This","mods":[{"AddKeyword":"Flying"},{"AddKeyword":"Haste"}],"duration":"UntilEndOfTurn"}}]"#,
        r#""You""#,
        Some("Bear gains flying and gains haste until end of turn")
    )]
    #[case::a_copy_with_a_loyalty_of_its_own(
        r#"[{"CopySpell":{"what":"This","new_targets":true,"except":[{"RemoveSupertype":"Legendary"},{"SetLoyalty":"X"}]}}]"#,
        r#""You""#,
        Some("You copy Bear and may choose new targets for the copy, except it isn't legendary and has starting loyalty X")
    )]
    #[case::nothing("[]", r#""You""#, None)]
    fn effects_read_as_one_line(
        #[case] effects: &str,
        #[case] who: &str,
        #[case] line: Option<&str>,
    ) {
        let effects: Vec<Effect> = serde_json::from_str(effects).unwrap();
        let who: Ref = serde_json::from_str(who).unwrap();
        let rules = Ability::Spell {
            targets: Vec::new(),
            effects: effects.clone(),
        };
        assert_eq!(plain_words(&rules, &effects, &who, "Bear").as_deref(), line);
    }
}
