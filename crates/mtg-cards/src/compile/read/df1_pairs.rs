//! df1: two rules of one subject that each allow an action only at one time, said as one sentence ("Players can cast
//! spells and activate abilities only during their own turns.").

use crate::ability::Ability;
use crate::seek::Seek as _;

/// How many wordings of each rule the join compares.
const DF1_PAIR_TAKE: usize = 4;

/// The wordings of two rules said as one: "<subject> can <one> and <other> only <when>." from "<subject> can <one> only
/// <when>." and "<subject> can <other> only <when>."; empty for any other two abilities.
pub(super) fn df1_pair_texts(first: &Ability, second: &Ability) -> Vec<String> {
    if !matches!(first, Ability::Rule { .. }) || !matches!(second, Ability::Rule { .. }) {
        return Vec::new();
    }
    let seconds: Vec<String> = super::render::written_variants(second)
        .into_iter()
        .take(DF1_PAIR_TAKE)
        .collect();
    let mut texts = Vec::new();
    for one in super::render::written_variants(first)
        .iter()
        .take(DF1_PAIR_TAKE)
    {
        let Some((subject, one_action, when)) = parts(one) else {
            continue;
        };
        for other in &seconds {
            let Some((other_subject, other_action, other_when)) = parts(other) else {
                continue;
            };
            if subject != other_subject || when != other_when || one_action == other_action {
                continue;
            }
            let text = format!("{subject} can {one_action} and {other_action} only {when}");
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
    }
    texts
}

/// The subject, the action and the time of "<subject> can <action> only <when>": one sentence with one "can" and one
/// "only".
fn parts(text: &str) -> Option<(&str, &str, &str)> {
    let (subject, rest) = text.cut_once(" can ")?;
    let (action, when) = rest.cut_once(" only ")?;
    let one_sentence = !text.trim_end_matches('.').contains(['.', '\n']);
    (one_sentence && !rest.contains(" can ") && !when.contains(" only "))
        .then_some((subject, action, when))
}
