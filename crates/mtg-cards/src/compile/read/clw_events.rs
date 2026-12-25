//! clw: a player named again by the word the print uses, a cost's number chosen in the cost and what is said of a whole
//! group. `clw_phrases` applies the rules.

use super::clw_phrases::Told;
use super::subtypes::plural_subtype;
use crate::seek::Seek as _;

/// "that player discards" as "that opponent discards", after an event or a step whose one player is an opponent.
pub(super) fn that_opponent(text: &str, _: &Told) -> Vec<String> {
    let Some((head, rest)) = text.cut_once("that player ") else {
        return Vec::new();
    };
    let other = [
        " a player",
        "target player",
        "each player",
        "each opponent",
        "owner",
        "controller",
    ];
    if head.matches("an opponent").count() != 1 || other.iter().any(|word| head.contains(word)) {
        return Vec::new();
    }
    vec![format!("{head}that opponent {rest}")]
}

/// "as long as any player controls an enchantment" as "if an enchantment is on the battlefield".
pub(super) fn on_the_battlefield(text: &str, _: &Told) -> Vec<String> {
    const OLD: &str = " as long as any player controls ";
    let Some((head, kind)) = text.split_once(OLD) else {
        return Vec::new();
    };
    let kind = kind.trim_end_matches('.');
    if !kind.starts_with('a') || kind.contains([',', '.', '"']) || kind.contains(" and ") {
        return Vec::new();
    }
    vec![
        format!("{head} if {kind} is on the battlefield."),
        format!("{head} as long as {kind} is on the battlefield."),
    ]
}

/// "Remove X charge counters from ~: ~ deals X damage" as "Remove any number of ...: ~ deals that much damage": the
/// number is chosen as the cost is paid.
pub(super) fn any_number_in_cost(text: &str, _: &Told) -> Vec<String> {
    let Some((cost, effect)) = text.cut_once(": ") else {
        return Vec::new();
    };
    let once = |part: &str| {
        part.split(' ')
            .filter(|word| word.trim_matches('.') == "X")
            .count()
            == 1
    };
    if !cost.contains("emove X ") || cost.contains("{X}") || !once(cost) || !once(effect) {
        return Vec::new();
    }
    let cost = cost.swap_once("emove X ", "emove any number of ");
    [
        (" deals X damage", " deals that much damage"),
        ("raw X cards", "raw that many cards"),
        ("ou gain X life", "ou gain that much life"),
        ("dd X mana", "dd that much mana"),
    ]
    .iter()
    .filter(|(x, _)| effect.contains(x))
    .map(|(x, that)| format!("{cost}: {}", effect.replacen(x, that, 1)))
    .collect()
}

/// "Each permanent is an enchantment in addition to its other types." as "All permanents are enchantments ... their
/// other types."
pub(super) fn all_are(text: &str, told: &Told) -> Vec<String> {
    let changed = text
        .strip_prefix("Each ")
        .filter(|_| told.is_static)
        .and_then(|rest| rest.cut_once(" is a"))
        .and_then(|(group, kind)| {
            let kind = kind.strip_prefix(' ').or_else(|| kind.strip_prefix("n "))?;
            let kind = kind.strip_suffix(" in addition to its other types.")?;
            let (noun, tail) = group
                .split_once(' ')
                .map_or((group, String::new()), |(noun, tail)| {
                    (noun, format!(" {tail}"))
                });
            let plain =
                !kind.contains(' ') && !tail.contains(',') && noun.chars().all(char::is_alphabetic);
            // A group of two words has its noun last.
            let whole = tail.is_empty() || tail.starts_with(" you ") || tail.starts_with(" your ");
            (plain && whole).then(|| {
                let (nouns, kinds) = (plural_subtype(noun), plural_subtype(kind));
                [
                    format!("All {nouns}{tail} are {kinds} in addition to their other types."),
                    format!(
                        "{}{tail} are {kinds} in addition to their other types.",
                        super::clw_phrases::capital(&nouns)
                    ),
                ]
            })
        });
    changed.into_iter().flatten().collect()
}

/// "each player returns a card from their graveyard to the battlefield" as "puts a card from their graveyard onto the
/// battlefield".
pub(super) fn puts_onto(text: &str, _: &Told) -> Vec<String> {
    const TO: &str = " from their graveyard to the battlefield";
    let Some((head, tail)) = text.split_once(TO) else {
        return Vec::new();
    };
    ["returns ", "return "]
        .iter()
        .find_map(|verb| {
            let (before, what) = head.rsplit_once(verb)?;
            let put = verb.swap_all("return", "put");
            (!what.contains(['.', ','])).then(|| {
                format!("{before}{put}{what} from their graveyard onto the battlefield{tail}")
            })
        })
        .into_iter()
        .collect()
}

/// A restriction a joined step took into its middle, put at the end where it belongs to the whole ability.
pub(super) fn only_as_a_sorcery(text: &str, _: &Told) -> Vec<String> {
    const ONLY: &str = " then activate only as a sorcery";
    if let Some((head, tail)) = text.split_once(ONLY) {
        let step = tail.trim_end_matches('.');
        if !tail.starts_with(" and ") || step.contains('.') {
            return Vec::new();
        }
        return vec![format!("{head}{step}. Activate only as a sorcery.")];
    }
    text.contains(" Then activate only ")
        .then(|| text.swap_once(" Then activate only ", " Activate only "))
        .into_iter()
        .collect()
}

/// "Those creatures gain" as "they gain", after an event of one group.
pub(super) fn they_of_the_event(text: &str, _: &Told) -> Vec<String> {
    const THOSE: &str = ", those creatures ";
    let group = text.starts_with("Whenever one or more ") && text.matches("creatures").count() == 2;
    (group && text.contains(THOSE))
        .then(|| text.replacen(THOSE, ", they ", 1))
        .into_iter()
        .collect()
}

/// "that much damage plus 1 instead" with the one it is dealt to, said once more.
pub(super) fn to_that_player(text: &str, _: &Told) -> Vec<String> {
    let Some((event, change)) = text.cut_once(", it deals ") else {
        return Vec::new();
    };
    let one = [
        ("a player", "that player"),
        ("a permanent or player", "that permanent or player"),
    ];
    one.iter()
        .filter(|(to, that)| event.ends_with(&format!(" damage to {to}")) && !change.contains(that))
        .filter_map(|(_, that)| {
            let change = change.strip_suffix(" instead.")?;
            Some(format!("{event}, it deals {change} to {that} instead."))
        })
        .collect()
}

/// "if you control a creature with flying, ~ gains flying, then if you control a creature with haste, ~ gains haste" as
/// "~ gains flying ... if you control a creature with flying. The same is true for haste."
pub(super) fn same_is_true(text: &str, _: &Told) -> Vec<String> {
    const IF: &str = "f you control a creature with ";
    let Some(at) = text.find(IF).filter(|_| text.matches(IF).count() > 1) else {
        return Vec::new();
    };
    let head = text[..at].trim_end_matches(['i', 'I']);
    let mut keywords = Vec::new();
    for part in text[at + IF.len()..].split(IF) {
        let Some((keyword, gains)) = part.cut_once(", ~ gains ") else {
            return Vec::new();
        };
        let after = gains
            .strip_prefix(keyword)
            .map(|after| after.trim_end_matches(['i', 'I']));
        let joint = matches!(
            after,
            Some("." | ". " | ", then " | ", " | ", and " | " and " | ". Then ")
        );
        if !joint {
            return Vec::new();
        }
        keywords.push(keyword);
    }
    let Some((first, rest)) = keywords.split_first() else {
        return Vec::new();
    };
    let list = match rest {
        [one] => (*one).to_owned(),
        [a, b] => format!("{a} and {b}"),
        [many @ .., last] => format!("{}, and {last}", many.join(", ")),
        [] => return Vec::new(),
    };
    let (head, turn) = head
        .strip_suffix("until end of turn, ")
        .map_or((head, ""), |head| (head, " until end of turn"));
    vec![format!(
        "{head}~ gains {first}{turn} if you control a creature with {first}. The same is true for {list}."
    )]
}
