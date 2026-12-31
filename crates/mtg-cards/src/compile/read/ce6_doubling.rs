//! Doubling a creature's power or toughness (CR 701.10a, 701.10b): it gets +X/+0 where X is its power, and a power below
//! zero is doubled too, which no other "+X/+0" does (CR 107.1b). `Amount::Ce6Doubling` marks the X of a doubling; the readers
//! and writers work on the plain amount, and here the words "double its power" and the mark go together.

use serde_json::Value;

use crate::ability::Ability;

/// The tag of the marked amount.
const MARK: &str = "Ce6Doubling";

/// Whether the text doubles a power or a toughness: "double target creature's power", "double the power and toughness
/// of each creature you control".
fn doubles(text: &str) -> bool {
    text.to_ascii_lowercase()
        .split("double ")
        .skip(1)
        .any(|rest| {
            let part = rest
                .find(['.', ',', '\n'])
                .map_or(rest, |end| rest.get(..end).unwrap_or(rest));
            part.contains("power") || part.contains("toughness")
        })
}

/// Rewrites every change of power and toughness by the subject's own: marked, or without its mark.
fn walk(value: &mut Value, affected: Option<&Value>, marking: bool) {
    match value {
        Value::Object(fields) => {
            let own = fields.get("affected").cloned();
            let affected = own.as_ref().or(affected);
            if let Some(Value::Object(change)) = fields.get_mut("ModifyPT") {
                for (field, stat) in [("power", "Power"), ("toughness", "Toughness")] {
                    let Some(amount) = change.get_mut(field) else {
                        continue;
                    };
                    if marking {
                        let Some(subject) = affected else {
                            continue;
                        };
                        let plain = serde_json::json!({ "Stat": { "of": subject, "stat": stat } });
                        if *amount == plain {
                            *amount = serde_json::json!({ MARK: plain });
                        }
                    } else if let Some(inner) = amount.get_mut(MARK) {
                        *amount = inner.take();
                    }
                }
            }
            for inner in fields.values_mut() {
                walk(inner, affected, marking);
            }
        }
        Value::Array(list) => {
            for inner in list {
                walk(inner, affected, marking);
            }
        }
        _ => {}
    }
}

/// The ability with every change by the subject's own power or toughness marked, or with the marks gone.
fn rewritten(ability: &Ability, marking: bool) -> Option<Ability> {
    let mut value = serde_json::to_value(ability).ok()?;
    walk(&mut value, None, marking);
    serde_json::from_value(value).ok()
}

/// What `text` was read as, with its doublings marked.
pub(super) fn ce6_marked(text: &str, found: Ability) -> Ability {
    if !doubles(text) {
        return found;
    }
    rewritten(&found, true).unwrap_or(found)
}

/// The wordings of an ability with a marked doubling: those of `written` for the plain amounts that say it; `None` for
/// any other ability.
pub(super) fn ce6_texts(
    ability: &Ability,
    written: impl Fn(&Ability) -> Vec<String>,
) -> Option<Vec<String>> {
    if !serde_json::to_string(ability).is_ok_and(|json| json.contains(MARK)) {
        return None;
    }
    let plain = rewritten(ability, false)?;
    // A mark that stands inside another amount has no words, and asking for them again would never end.
    if serde_json::to_string(&plain).is_ok_and(|json| json.contains(MARK)) {
        return Some(Vec::new());
    }
    let mut texts = written(&plain);
    texts.retain(|text| doubles(text));
    Some(texts)
}

/// Leaves out the wordings that double a power the ability adds without the mark.
pub(super) fn ce6_keep(ability: &Ability, texts: &mut Vec<String>) {
    if texts.iter().any(|text| doubles(text))
        && rewritten(ability, true).is_some_and(|marked| marked != *ability)
    {
        texts.retain(|text| !doubles(text));
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a doubling of power or toughness is read with its mark and written back in the words of a doubling alone,
    //! while the same change without the mark is "+X/+0, where X is its power" and never a doubling.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case("Double target creature's power until end of turn.", true)]
    #[case(
        "Whenever ~ attacks, double its power and toughness until end of turn.",
        true
    )]
    #[case("Until end of turn, double target creature's toughness.", true)]
    #[case("Target creature gains double strike. Its power is 2.", false)]
    #[case("Target creature gets +X/+0, where X is its power.", false)]
    #[case(
        "Double the number of counters on ~, if its power is 16 or less.",
        false
    )]
    fn the_words_of_a_doubling(#[case] text: &str, #[case] says: bool) {
        assert_eq!(doubles(text), says);
    }

    fn pump(mark: bool) -> Ability {
        let stat = r#"{"Stat":{"of":{"Target":0},"stat":"Power"}}"#;
        let power = if mark {
            format!(r#"{{"Ce6Doubling":{stat}}}"#)
        } else {
            stat.to_owned()
        };
        serde_json::from_str(&format!(
            r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{{"Type":"Creature"}}]}}}}],"effects":[{{"Continuous":{{"affected":{{"Target":0}},"mods":[{{"ModifyPT":{{"power":{power},"toughness":0}}}}],"duration":"UntilEndOfTurn"}}}}]}}}}"#
        ))
        .unwrap()
    }

    #[rstest]
    #[case(true)]
    #[case(false)]
    fn a_doubling_and_a_bonus_are_told_apart(#[case] mark: bool) {
        let texts = super::super::render::written_variants(&pump(mark));
        assert_ne!(texts.len(), 0);
        for text in &texts {
            assert_eq!(doubles(text), mark, "{text}");
        }
    }

    #[test]
    fn a_mark_no_change_of_size_holds_is_not_written() {
        let drawn: Ability = serde_json::from_str(
            r#"{"Spell":{"effects":[{"Draw":{"count":{"Ce6Doubling":{"Stat":{"of":"This","stat":"Power"}}}}}]}}"#,
        )
        .unwrap();
        assert_eq!(
            super::super::render::written_variants(&drawn),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_doubling_is_read_with_its_mark() {
        let text = "Double target creature's power until end of turn.";
        assert_eq!(ce6_marked(text, pump(false)), pump(true));
        let text = "Target creature gets +X/+0 until end of turn, where X is its power.";
        assert_eq!(ce6_marked(text, pump(false)), pump(false));
    }
}
