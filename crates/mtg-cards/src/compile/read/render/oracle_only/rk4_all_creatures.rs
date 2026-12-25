//! rk4: "All creatures can't attack this turn." is printed "Creatures can't attack this turn." (checker only).
use crate::compile::read::distinct::Distinct as _;

/// Adds the wordings with "creatures" for "all creatures" before "can't".
pub(super) fn add(texts: &mut Vec<String>) {
    let found: Vec<String> = texts
        .iter()
        .flat_map(|text| {
            // A wording without the words would come back as itself, which the list holds.
            [
                ("All creatures can't ", "Creatures can't "),
                ("all creatures can't ", "creatures can't "),
            ]
            .into_iter()
            .filter(|(all, _)| text.contains(all))
            .map(|(all, print)| text.replace(all, print))
        })
        .collect();
    let found = texts.absent(found);
    texts.extend(found);
}

#[cfg(test)]
mod tests {
    //! Goal: the wordings with "creatures" for "all creatures" come after the others in their order, and only a wording with
    //! those words before "can't" gives one.
    use rstest::rstest;

    use super::add;

    #[rstest]
    #[case::none(&["Draw a card.", "All creatures have flying."], &[])]
    #[case::first_word(&["All creatures can't attack."], &["Creatures can't attack."])]
    #[case::later_word(&["This turn, all creatures can't block."], &["This turn, creatures can't block."])]
    #[case::both(
        &["All creatures can't attack and all creatures can't block."],
        &["Creatures can't attack and all creatures can't block.", "All creatures can't attack and creatures can't block."]
    )]
    #[case::held(&["All creatures can't attack.", "Creatures can't attack."], &[])]
    #[case::in_order(
        &["All creatures can't attack.", "Draw a card.", "All creatures can't block."],
        &["Creatures can't attack.", "Creatures can't block."]
    )]
    fn only_wordings_with_the_words_give_one(#[case] given: &[&str], #[case] added: &[&str]) {
        let mut texts: Vec<String> = given.iter().map(ToString::to_string).collect();
        add(&mut texts);
        assert_eq!(texts, [given, added].concat());
    }
}
