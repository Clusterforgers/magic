//! Goal: no row of the table of small wordings holds a whole printed sentence of one corpus card, with holes or without:
//! such a row says what one card says and proves nothing about it. The rows whose words stand on one card alone as a part
//! of a sentence are those of a list that only shrinks.
#![allow(clippy::unwrap_used)]

use std::collections::{BTreeSet, HashMap};

use rstest::rstest;

use crate::common::printed;

/// The table of small wordings.
const TABLE: &str = include_str!("../../src/compile/read/czc_words.txt");
/// The rows whose words one card alone prints: the card and the row's first wording, sorted.
const ALONE: &str = include_str!("../fixtures/one_card_rows.txt");
/// The most characters a hole takes in a printed line.
const HOLE: usize = 160;
/// Fewer letters than this between two holes find no card.
const SHORT: usize = 3;
/// What a card calls itself.
const SELF_NOUNS: [&str; 16] = [
    "creature",
    "artifact",
    "enchantment",
    "land",
    "permanent",
    "spell",
    "vehicle",
    "aura",
    "equipment",
    "token",
    "card",
    "saga",
    "battle",
    "siege",
    "planeswalker",
    "class",
];

/// A text in single words as the table writes them.
fn worded(text: &str) -> String {
    let mut spaced = String::new();
    for letter in text.chars() {
        if ",.:;\"“”—•".contains(letter) {
            spaced.extend([' ', letter, ' ']);
        } else {
            spaced.push(letter);
        }
    }
    let spaced = spaced.replace("'s", " 's").replace("s' ", "s ' ");
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A text without what stands between the two signs.
fn without(text: &str, (open, close): (char, char)) -> String {
    let mut depth = 0_u32;
    let mut left = String::new();
    for letter in text.chars() {
        if letter == open {
            depth += 1;
        } else if letter == close {
            depth = depth.saturating_sub(1);
        } else if depth == 0 {
            left.push(letter);
        }
    }
    left
}

/// The printed lines of a face, the card's own name and "this creature" as "~".
fn lines(name: &str, text: &str) -> Vec<String> {
    let mut text = without(text, ('(', ')'));
    let mut names = vec![name];
    for end in [",", " the ", " of "] {
        names.extend(name.split(end).next());
    }
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    for name in names.into_iter().filter(|name| !name.is_empty()) {
        text = text.replace(name, "~");
    }
    text.to_lowercase()
        .lines()
        .map(|line| {
            let mut line = format!(" {} ", worded(line));
            for noun in SELF_NOUNS {
                line = line.replace(&format!(" this {noun} "), " ~ ");
            }
            line.trim().to_owned()
        })
        .collect()
}

/// The wordings of a line of the table, one for each choice.
fn choices(line: &str) -> Vec<String> {
    let Some((before, rest)) = line.split_once('[') else {
        return vec![line.to_owned()];
    };
    let Some((words, behind)) = rest.split_once(']') else {
        return vec![line.to_owned()];
    };
    words
        .split('|')
        .flat_map(|word| {
            choices(behind)
                .into_iter()
                .map(move |end| format!("{before}{word}{end}"))
        })
        .collect()
}

/// The words between the holes of a wording.
fn pieces(way: &str) -> Vec<String> {
    let mut pieces = vec![String::new()];
    let mut rest = way;
    while let Some((before, hole)) = rest.split_once('<') {
        let (hole, behind) = hole.split_once('>').unwrap_or((hole, ""));
        if let Some(last) = pieces.last_mut() {
            last.push_str(before);
        }
        // What the text has said before has no words here.
        if !hole.ends_with(" known")
            && !hole.ends_with(" said")
            && !hole.contains(" done ")
            && !hole.contains(" first ")
        {
            pieces.push(String::new());
        }
        rest = behind;
    }
    if let Some(last) = pieces.last_mut() {
        last.push_str(rest);
    }
    pieces
}

/// Where the pieces end in the line when the first begins at `at`.
fn ends(line: &str, at: usize, pieces: &[String], found: &mut BTreeSet<usize>) {
    let Some((first, rest)) = pieces.split_first() else {
        found.insert(at);
        return;
    };
    let Some(left) = line
        .get(at..)
        .filter(|left| left.starts_with(first.as_str()))
    else {
        return;
    };
    let at = at + first.len();
    let Some(next) = rest.first() else {
        found.insert(at);
        return;
    };
    let left = &left[first.len()..];
    if next.is_empty() {
        // A hole at the end takes the rest of the sentence.
        let end = left
            .find(" . ")
            .or_else(|| left.strip_suffix(" .").map(str::len));
        let end = end.unwrap_or(left.len());
        if end > 0 && rest.len() == 1 {
            found.insert(at + end);
        }
        return;
    }
    for (offset, _) in left.match_indices(next.as_str()) {
        if offset > 0 && offset <= HOLE {
            ends(line, at + offset, rest, found);
        }
    }
}

/// Whether the wording stands in the line, and whether it is a whole sentence there.
fn stands(line: &str, pieces: &[String]) -> (bool, bool) {
    let opens_with_hole = pieces.first().is_some_and(String::is_empty);
    let starts: Vec<usize> = if opens_with_hole {
        let sentences = line.match_indices(" . ").map(|(at, _)| at + 3);
        std::iter::once(0).chain(sentences).collect()
    } else {
        let first = pieces.first().map_or("", String::as_str);
        line.match_indices(first).map(|(at, _)| at).collect()
    };
    let (mut any, mut whole) = (false, false);
    for start in starts {
        if start > 0 && !line[..start].ends_with(' ') {
            continue;
        }
        let mut found = BTreeSet::new();
        ends(line, start, pieces, &mut found);
        for end in found {
            let behind = &line[end..];
            if !behind.is_empty() && !behind.starts_with(' ') {
                continue;
            }
            any = true;
            let opens = start == 0 || line[..start].ends_with(" . ");
            whole |= opens && (behind.is_empty() || behind.starts_with(" ."));
        }
    }
    (any, whole)
}

/// Each row's place in the file and its wordings.
fn rows(table: &str) -> Vec<(usize, Vec<String>)> {
    let mut rows: Vec<(usize, Vec<String>)> = Vec::new();
    for (at, line) in table.lines().enumerate() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if !line.starts_with(' ') {
            rows.push((at + 1, Vec::new()));
        } else if let Some((_, ways)) = rows.last_mut()
            && !line.trim().starts_with(['@', '=', '?'])
        {
            ways.extend(choices(line.trim()));
        }
    }
    rows
}

/// A row of which one card alone holds the words.
#[derive(Debug)]
struct Alone {
    /// The row's line in the table.
    at: usize,
    /// The card.
    card: String,
    /// The row's first wording.
    way: String,
    /// Whether the words are a whole sentence of the card.
    whole: bool,
}

/// The rows of which one card alone holds the words.
fn of_one_card(table: &str, cards: &[(String, Vec<String>)]) -> Vec<Alone> {
    let mut known: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for (name, lines) in cards {
        for line in lines {
            known.entry(line).or_default().insert(name);
        }
    }
    let rows = rows(table);
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let share = rows.len().div_ceil(threads).max(1);
    let judge = |rows: &[(usize, Vec<String>)]| {
        let mut found = Vec::new();
        for (at, ways) in rows {
            let (mut held, mut whole) = (BTreeSet::new(), false);
            for way in ways {
                let pieces = pieces(&worded_way(way));
                let Some(longest) = pieces.iter().max_by_key(|piece| piece.trim().len()) else {
                    continue;
                };
                if longest.trim().len() < SHORT {
                    continue;
                }
                for (line, names) in &known {
                    if held.len() > 1 {
                        break;
                    }
                    if line.contains(longest.trim()) {
                        let (any, all) = stands(line, &pieces);
                        whole |= all;
                        if any {
                            held.extend(names.iter().copied());
                        }
                    }
                }
            }
            if let (Some(name), 1) = (held.first(), held.len()) {
                found.push(Alone {
                    at: *at,
                    card: (*name).to_owned(),
                    way: ways.first().cloned().unwrap_or_default(),
                    whole,
                });
            }
        }
        found
    };
    std::thread::scope(|scope| {
        let parts: Vec<_> = rows
            .chunks(share)
            .map(|rows| scope.spawn(move || judge(rows)))
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap())
            .collect()
    })
}

/// A wording as printed texts are worded; the holes stay as they are.
fn worded_way(way: &str) -> String {
    way.replace(" 's", "'s").replace("'s", " 's")
}

/// What keeps the rows that stand on one card from being exactly the listed ones: a new one, a listed one that is gone or
/// stands on a second card, a list out of order.
fn alone_problems(found: &BTreeSet<String>, list: &str) -> Vec<String> {
    let listed: BTreeSet<String> = list.lines().map(str::to_owned).collect();
    let new = (found.difference(&listed))
        .map(|row| format!("{row}: a new row on one card's words; find a second card or drop it"));
    let gone = (listed.difference(found))
        .map(|row| format!("{row}: stands on one card no more; take it off one_card_rows.txt"));
    let order = (!list.lines().is_sorted_by(|one, next| one < next))
        .then(|| "one_card_rows.txt is not sorted without duplicates".to_owned());
    new.chain(gone).chain(order).collect()
}

#[rstest]
#[case::as_listed(&["Opt: one", "Opt: two"], "Opt: one\nOpt: two\n", 0)]
#[case::a_new_row(&["Opt: one", "Opt: two"], "Opt: one\n", 1)]
#[case::a_row_gone(&["Opt: one"], "Opt: one\nOpt: two\n", 1)]
#[case::one_for_another(&["Opt: one"], "Opt: two\n", 2)]
#[case::out_of_order(&["Opt: one", "Opt: two"], "Opt: two\nOpt: one\n", 1)]
fn a_row_joins_the_list_by_no_change(
    #[case] found: &[&str],
    #[case] list: &str,
    #[case] problems: usize,
) {
    let found = found.iter().map(|row| (*row).to_owned()).collect();
    let told = alone_problems(&found, list);
    assert_eq!(told.len(), problems, "{told:?}");
}

#[test]
fn no_new_row_stands_on_one_card_and_none_is_its_sentence() {
    let cards: Vec<(String, Vec<String>)> = printed()
        .into_iter()
        .map(|card| {
            let texts = card
                .faces
                .iter()
                .flat_map(|face| lines(&face.name, &face.oracle_text));
            (card.name.clone(), texts.collect())
        })
        .collect();
    let found = of_one_card(TABLE, &cards);
    let whole: Vec<(usize, &str)> = (found.iter())
        .filter(|row| row.whole)
        .map(|row| (row.at, row.card.as_str()))
        .collect();
    assert!(
        whole.is_empty(),
        "rows that are one card's sentence (line, card): {whole:#?}"
    );
    let rows = (found.iter())
        .map(|row| format!("{}: {}", row.card, row.way))
        .collect();
    let problems = alone_problems(&rows, ALONE);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[rstest]
#[case::the_sentence("  destroy all goblins and all orcs", true)]
#[case::with_a_hole("  destroy all <a kinds> and all <b kinds>", true)]
#[case::a_choice("  [destroy|exile] all goblins and all orcs", true)]
#[case::a_part_of_it("  all goblins and all orcs", false)]
#[case::on_two_cards("  draw <n n> cards", false)]
#[case::on_no_card("  destroy all elves", false)]
#[case::the_second_sentence("  its controller <e steps>", true)]
#[case::one_word_less("  destroy all goblins and all", false)]
fn a_whole_sentence_of_one_card_is_refused(#[case] way: &str, #[case] refused: bool) {
    let card = |name: &str, text: &str| (name.to_owned(), lines(name, text));
    let cards = [
        card(
            "Raid",
            "Destroy all Goblins and all Orcs. Its controller loses 2 life.",
        ),
        card("Insight", "Draw two cards."),
        card("Study", "Draw three cards. (You may.)"),
    ];
    let found = of_one_card(&format!("step \"$x\"\n{way}\n"), &cards);
    let whole = found.iter().filter(|row| row.whole).count();
    assert_eq!(whole, usize::from(refused), "{found:?}");
}
