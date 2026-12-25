//! Who a line of chat calls with `@name` (`docs/chat.md`, Being called).

use mtg_protocol::chat::{ChatPerson, ChatWho};

/// The people of `here` that `text` calls, each once, in the order they are called. A name may hold spaces and is
/// read in any case; the longest that fits is meant. Of several people with one name all are called, unless `picked`
/// (whom the writer chose from their list) names some of them.
pub(super) fn called(text: &str, here: &[ChatPerson], picked: &[ChatWho]) -> Vec<ChatPerson> {
    let mut found: Vec<ChatPerson> = Vec::new();
    let mut before = None;
    for (at, c) in text.char_indices() {
        let opens = c == '@' && !before.is_some_and(char::is_alphanumeric);
        before = Some(c);
        if !opens {
            continue;
        }
        let rest = &text[at + c.len_utf8()..];
        let longest = here
            .iter()
            .filter_map(|person| Some((name_length(rest, &person.name)?, person)))
            .max_by_key(|(length, _)| *length);
        let Some((_, named)) = longest else {
            continue;
        };
        let name = named.name.to_lowercase();
        let of_that_name = || here.iter().filter(|p| p.name.to_lowercase() == name);
        let chosen = of_that_name().any(|person| picked.contains(&person.who));
        for person in of_that_name() {
            let meant = !chosen || picked.contains(&person.who);
            if meant && found.iter().all(|other| other.who != person.who) {
                found.push(person.clone());
            }
        }
    }
    found
}

/// How many characters of `text` are `name` in any case, when it begins with it and a word ends there.
fn name_length(text: &str, name: &str) -> Option<usize> {
    if name.is_empty() {
        return None;
    }
    let mut rest = text.chars();
    for wanted in name.chars() {
        let got = rest.next()?;
        if got != wanted && !got.to_lowercase().eq(wanted.to_lowercase()) {
            return None;
        }
    }
    let ends = !rest.next().is_some_and(char::is_alphanumeric);
    ends.then(|| name.chars().count())
}

#[cfg(test)]
mod tests {
    //! Goal: a call reaches the people whose name it is and no other, whatever the name holds and wherever it stands in the line.
    use super::*;
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    /// Seats `0..` with these names, then watchers `0..`.
    fn table(seats: &[&str], watchers: &[&str]) -> Vec<ChatPerson> {
        let person = |who, name: &&str| ChatPerson {
            who,
            name: (*name).to_owned(),
            sees_hands: false,
        };
        let seated = seats
            .iter()
            .enumerate()
            .map(|(n, name)| person(ChatWho::Seat(PlayerId::from_index(n)), name));
        let watching = (0u32..)
            .zip(watchers)
            .map(|(n, name)| person(ChatWho::Watcher(n), name));
        seated.chain(watching).collect()
    }

    /// `s1` is seat 1 and `w0` watcher 0.
    fn who(short: &str) -> ChatWho {
        let number: u32 = short[1..].parse().unwrap();
        if short.starts_with('s') {
            ChatWho::Seat(PlayerId::from_index(number as usize))
        } else {
            ChatWho::Watcher(number)
        }
    }

    #[rstest]
    #[case::plain("@Bo your turn", &["s1"])]
    #[case::any_case("hey @bO", &["s1"])]
    #[case::punctuation("(@Bo, @Mira!)", &["s1", "w0"])]
    #[case::twice_is_once("@Bo @Bo", &["s1"])]
    #[case::the_longest_name("@Bo Diddley plays", &["s2"])]
    #[case::the_short_one_of_two("@Bo Did he?", &["s1"])]
    #[case::a_longer_word("@Bob", &[])]
    #[case::an_address("me@Bo", &[])]
    #[case::nobody("@Nobody @ @@", &[])]
    #[case::doubled_sign("@@Bo", &["s1"])]
    #[case::two_of_one_name("@Sam", &["s3", "w1"])]
    #[case::letters_that_lower_to_two("@İda", &["w2"])]
    #[case::an_empty_seat("@", &[])]
    fn a_name_calls_whoever_has_it(#[case] text: &str, #[case] expected: &[&str]) {
        let here = table(
            &["Ada", "Bo", "Bo Diddley", "Sam", ""],
            &["Mira", "Sam", "İda"],
        );
        let got: Vec<ChatWho> = called(text, &here, &[]).iter().map(|p| p.who).collect();
        let expected: Vec<ChatWho> = expected.iter().map(|short| who(short)).collect();
        assert_eq!(got, expected);
    }

    #[rstest]
    #[case::one_of_them(&["w1"], &["w1"])]
    #[case::both(&["s3", "w1"], &["s3", "w1"])]
    #[case::somebody_else(&["s0"], &["s3", "w1"])]
    #[case::somebody_who_left(&["w7"], &["s3", "w1"])]
    fn a_pick_tells_two_of_one_name_apart(#[case] picked: &[&str], #[case] expected: &[&str]) {
        let here = table(&["Ada", "Bo", "Cy", "Sam"], &["Mira", "Sam"]);
        let picked: Vec<ChatWho> = picked.iter().map(|short| who(short)).collect();
        let got: Vec<ChatWho> = called("@sam", &here, &picked)
            .iter()
            .map(|p| p.who)
            .collect();
        let expected: Vec<ChatWho> = expected.iter().map(|short| who(short)).collect();
        assert_eq!(got, expected);
    }
}
