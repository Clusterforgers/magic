//! Words for a value of the engine that has none of its own: its debug form read as a tree and told without the marks of
//! code, without what is empty or false, and with the names the protocol gives objects and players.

use std::iter::Peekable;
use std::str::Chars;

/// A value as its debug form nests.
#[derive(Debug, PartialEq, Eq)]
enum Tree {
    /// A number or a text.
    Leaf(String),
    /// A name with the fields or the values that follow it; a list and a tuple have no name.
    Node(String, Vec<(String, Tree)>),
}

/// Names that only wrap what they hold.
const WRAPPERS: [&str; 24] = [
    "Some",
    "Selector",
    "Subtype",
    "Object",
    "Player",
    "Target",
    "Targets",
    "Is",
    "Number",
    "Fixed",
    "Each",
    "Other",
    "Label",
    "Name",
    "Type",
    "Color",
    "ColorSet",
    "CardTypes",
    "ManaCost",
    "ManaCostX",
    "Payment",
    "Choices",
    "Planeswalker",
    "Keyword",
];

/// The words of the debug form `text`; `object` names an object by its id.
pub fn plain(text: &str, object: &dyn Fn(u64) -> String) -> String {
    let mut chars = text.chars().peekable();
    let mut parts = Vec::new();
    while chars.peek().is_some() {
        if let Some(said) = said(&tree(&mut chars), object) {
            parts.push(said);
        }
        // What no debug form holds is stepped over.
        while chars
            .next_if(|c| !(c.is_alphanumeric() || "\"([{-".contains(*c)))
            .is_some()
        {}
    }
    parts.join(" ")
}

/// A name in small letters: `CantBeBlocked` as "cant be blocked", without the marker of the piece that brought it.
pub fn spaced(name: &str) -> String {
    let mut out = String::new();
    let mut before = ' ';
    for c in unmarked(name).chars() {
        let begins = (c.is_uppercase() && !before.is_uppercase())
            || (c.is_ascii_digit() && !before.is_ascii_digit());
        if c == '_' || (begins && !out.is_empty() && !out.ends_with(' ')) {
            out.push(' ');
        }
        if c != '_' {
            out.extend(c.to_lowercase());
        }
        before = c;
    }
    out
}

/// The name without a marker as `R112`, `Clread20` or `r114_` before it.
fn unmarked(name: &str) -> &str {
    let letters = name.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let digits = letters.trim_start_matches(|c: char| c.is_ascii_digit());
    let marker = &name[..name.len() - letters.len()];
    let known = ["r", "c", "w", "cle", "clread", "ce", "p", "lc", "mp"];
    if digits.len() == letters.len() || !known.contains(&marker.to_lowercase().as_str()) {
        return name;
    }
    // A letter may name the part of the piece: `P170aSector`, `r6012f_paid`.
    let rest = match digits.char_indices().nth(1) {
        Some((at, next)) if digits.starts_with(char::is_lowercase) && !next.is_lowercase() => {
            &digits[at..]
        }
        _ => digits,
    };
    let rest = rest.trim_start_matches('_');
    if rest.is_empty() { name } else { rest }
}

fn blank(chars: &mut Peekable<Chars<'_>>) {
    while chars.next_if(|c| c.is_whitespace() || *c == ',').is_some() {}
}

/// Reads one value.
fn tree(chars: &mut Peekable<Chars<'_>>) -> Tree {
    blank(chars);
    match chars.peek() {
        Some('"') => Tree::Leaf(quoted(chars)),
        Some('(' | '[' | '{') => Tree::Node(String::new(), within(chars)),
        _ => {
            let mut word = String::new();
            while let Some(c) = chars.next_if(|c| c.is_alphanumeric() || "_-.:'/+".contains(*c)) {
                word.push(c);
            }
            if word.is_empty() {
                // Nothing a value begins with: it is told as it stands.
                return Tree::Leaf(chars.next().map_or_else(String::new, String::from));
            }
            if chars.peek() == Some(&' ') && {
                let mut ahead = chars.clone();
                ahead.next();
                ahead.peek() == Some(&'{')
            } {
                chars.next();
            }
            if chars.peek().is_some_and(|c| "({".contains(*c)) {
                return Tree::Node(word, within(chars));
            }
            if word.starts_with(|c: char| c.is_ascii_digit() || c == '-') {
                Tree::Leaf(word)
            } else {
                Tree::Node(word, Vec::new())
            }
        }
    }
}

fn quoted(chars: &mut Peekable<Chars<'_>>) -> String {
    let mut out = String::new();
    chars.next();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('n') => out.push_str(" / "),
                Some(c) => out.push(c),
                None => {}
            },
            c => out.push(c),
        }
    }
    out
}

/// The values between a bracket and its end, each with the name of its field.
fn within(chars: &mut Peekable<Chars<'_>>) -> Vec<(String, Tree)> {
    chars.next();
    let mut held = Vec::new();
    loop {
        blank(chars);
        match chars.peek() {
            None => return held,
            Some(')' | ']' | '}') => {
                chars.next();
                return held;
            }
            _ => {}
        }
        let mut one = tree(chars);
        let mut key = String::new();
        if let Tree::Node(name, inner) = &one
            && inner.is_empty()
            && let Some(name) = name.strip_suffix(':')
        {
            name.clone_into(&mut key);
            one = tree(chars);
        }
        held.push((key, one));
    }
}

/// The words of a value; nothing for one that is empty, absent or false.
fn said(tree: &Tree, object: &dyn Fn(u64) -> String) -> Option<String> {
    let (name, held) = match tree {
        Tree::Leaf(text) => return (!text.is_empty()).then(|| text.clone()),
        Tree::Node(name, held) => (name.as_str(), held),
    };
    let number = || match held.as_slice() {
        [(_, Tree::Leaf(number))] => number.parse::<u64>().ok(),
        _ => None,
    };
    match name {
        "None" | "false" => return None,
        "ObjectId" => return number().map(object),
        "PlayerId" => return number().map(|player| format!("P{player}")),
        "ObjectRef" => return held.first().and_then(|(_, id)| said(id, object)),
        _ => {}
    }
    let parts: Vec<String> = held
        .iter()
        .filter_map(|(key, tree)| {
            if matches!(tree, Tree::Node(name, held) if name == "true" && held.is_empty()) {
                return Some(spaced(key));
            }
            let said = said(tree, object)?;
            Some(if key.is_empty() {
                said
            } else {
                format!("{} {said}", spaced(key))
            })
        })
        .collect();
    let shown = if name.is_empty() || WRAPPERS.contains(&name) {
        String::new()
    } else {
        spaced(name.rsplit("::").next().unwrap_or(name))
    };
    if held.is_empty() {
        // `Other` and the like are names of their own once they hold nothing.
        return Some(spaced(name)).filter(|name| !name.is_empty());
    }
    match (shown.is_empty(), parts.as_slice()) {
        (true, []) => None,
        (false, []) => Some(shown),
        (true, [one]) => Some(one.clone()),
        (false, [one]) => Some(format!("{shown} {one}")),
        (true, many) => Some(format!("[{}]", many.join(", "))),
        (false, many) => Some(format!("{shown} [{}]", many.join(", "))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_told_in_small_letters_without_its_marker() {
        for (name, words) in [
            ("CantBeBlocked", "cant be blocked"),
            ("R112UntapChosenType", "untap chosen type"),
            ("P170aSectorBlocks", "sector blocks"),
            ("r114_enlist", "enlist"),
            ("X", "x"),
            ("Main1", "main 1"),
        ] {
            assert_eq!(spaced(name), words);
        }
    }
}
