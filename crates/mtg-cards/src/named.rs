//! The words of the compiler with a name in them: `~` stands for the source of the ability they tell.

/// The text with the card's name for `~`; in an ability it gives to something else ("gains \"When this creature dies,
/// …\"") `~` is what has the ability then.
pub fn named(text: &str, name: &str) -> String {
    if !text.contains('"') {
        return text.replace('~', name);
    }
    let mut said = String::with_capacity(text.len());
    let mut before = "";
    for (at, part) in text.split('"').enumerate() {
        if at > 0 {
            said.push('"');
        }
        if at % 2 == 0 {
            said.push_str(&part.replace('~', name));
            before = part;
        } else {
            let bearer = if before.trim_end().ends_with("with") && before.contains("token") {
                "this token"
            } else if before.to_ascii_lowercase().contains("creature") {
                "this creature"
            } else {
                "this permanent"
            };
            let granted = part.replace('~', bearer);
            let mut letters = granted.chars();
            said.extend(letters.next().map(|first| first.to_ascii_uppercase()));
            said.push_str(letters.as_str());
        }
    }
    said
}

#[cfg(test)]
mod tests {
    //! Goal: the name stands where the text means the card, and never in an ability the text gives to something else.
    use rstest::rstest;

    use super::named;

    #[rstest]
    #[case::the_card(
        "When ~ enters, draw a card.",
        "When Squee, Dubious Monarch enters, draw a card."
    )]
    #[case::a_token(
        "Create a 0/1 Eldrazi Spawn creature token with \"Sacrifice ~: Add {C}.\"",
        "Create a 0/1 Eldrazi Spawn creature token with \"Sacrifice this token: Add {C}.\""
    )]
    #[case::a_creature(
        "Target creature gains \"When ~ dies, draw a card.\" Exile ~.",
        "Target creature gains \"When this creature dies, draw a card.\" Exile Squee, Dubious Monarch."
    )]
    #[case::another_permanent(
        "Enchanted land has \"{T}, Sacrifice ~: Draw a card.\"",
        "Enchanted land has \"{T}, Sacrifice this permanent: Draw a card.\""
    )]
    fn a_name_stands_for_the_card_alone(#[case] text: &str, #[case] said: &str) {
        assert_eq!(named(text, "Squee, Dubious Monarch"), said);
    }
}
