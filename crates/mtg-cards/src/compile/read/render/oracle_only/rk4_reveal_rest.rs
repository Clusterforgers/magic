//! rk4: the rest of the cards revealed until one is found, said other ways (checker only): "all other cards revealed
//! this way" for "the rest", "shuffle the rest into your library" for a rest put on the bottom before the shuffle, and
//! "you may reveal ... . If you do, put that card" for a choice of both.

/// The other ways to say a part of the text.
const WAYS: [(&str, &str); 8] = [
    (
        " and all other cards revealed this way into ",
        " and put all other cards revealed this way into ",
    ),
    (
        " and the rest into ",
        " and all other cards revealed this way into ",
    ),
    (
        " and the rest on the bottom of your library in any order, then shuffle your library.",
        " and shuffle the rest into your library.",
    ),
    (
        " and the rest on the bottom of your library in any order and shuffle your library.",
        " and shuffle the rest into your library.",
    ),
    (
        " and shuffle the rest into your library.",
        " and shuffle all other cards revealed this way into your library.",
    ),
    (
        " and shuffle the rest into your library.",
        ", then shuffle the rest into your library.",
    ),
    (
        " and the rest on the bottom ",
        ", then put the rest on the bottom ",
    ),
    (
        " card and put that card ",
        " card. If you do, put that card ",
    ),
];

/// Adds the wordings of a rest of revealed cards said another way.
pub(super) fn add(texts: &mut Vec<String>) {
    let mut at = 0;
    while let Some(text) = texts.get(at).cloned() {
        at += 1;
        if text
            .matches(" from the top of your library until you reveal ")
            .count()
            != 1
        {
            continue;
        }
        for (way, other) in WAYS {
            // "If you do" follows a choice alone.
            let chosen = !other.contains("If you do")
                || text.contains("you may reveal cards from the top of your library until ");
            if chosen && text.matches(way).count() == 1 {
                let said = text.replacen(way, other, 1);
                if !texts.contains(&said) {
                    texts.push(said);
                }
            }
        }
    }
}
