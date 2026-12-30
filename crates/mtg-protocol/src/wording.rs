//! The activated abilities of an object in the words of its card (`ObjectView.activated`).

use mtg_cards::AbilityDef;
use mtg_cards::ability::{Ability, LoyaltyCost};
use mtg_cards::compile::render_cost;
use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::{Pred, Selector};
use mtg_core::card::{CardType, Supertype};
use mtg_core::ids::ObjectId;
use mtg_core::mana::ManaType;
use mtg_engine::abilities::AbilitySource;
use mtg_engine::ability_reader::{abilities_of, keyword_adding};
use mtg_engine::mana_tally::{Traced, mana_made};
use mtg_engine::state::GameState;

use crate::view::{ActivatedView, ManaSourceView, ManaWayView};
use crate::wording_memo::written_words;

/// The effect of an ability neither the card writer nor the printed card has words for.
const NO_WORDS: &str = "Use its ability.";

/// Words that end the phrase of a target in an effect ("target creature" in "Destroy target creature.").
const PHRASE_ENDS: [&str; 26] = [
    ",",
    ".",
    ";",
    " and ",
    " to ",
    " until ",
    " gets ",
    " gains ",
    " deals ",
    " can't ",
    " doesn't ",
    " into ",
    " onto ",
    " on top",
    " or ",
    " draws ",
    " loses ",
    " discards ",
    " sacrifices ",
    " mills ",
    " becomes ",
    " fights ",
    " attacks ",
    " blocks ",
    " phases ",
    " puts ",
];

/// Words before "target" that belong to its phrase ("any target", "another target", "up to two target").
const PHRASE_STARTS: [&str; 16] = [
    "any", "another", "other", "one", "two", "three", "four", "five", "six", "seven", "eight",
    "nine", "ten", "X", "each", "of",
];

/// The words before "target" that belong to its phrase only together.
const PHRASE_LEADS: [&str; 2] = ["up to", "any number of"];

/// The activated abilities of `id` in oracle wording: the plain tap-for-mana abilities of `mana` first, then every
/// activated and loyalty ability `abilities_of` lists, with the address `PriorityOptions.abilities` uses. `name` stands
/// for the card's own name (`~`) in the words. A mana ability carries the ways its controller can use it now, with what
/// others add to them, whom `source` names as the viewer may know them.
pub fn activated_views(
    state: &GameState,
    id: ObjectId,
    mana: &[AbilityDef],
    name: &str,
    source: impl Fn(ObjectId) -> (String, Option<ObjectId>),
) -> Vec<ActivatedView> {
    // What its mana abilities make now, worked out at the first one.
    let mut made = (!mana.is_empty()).then(|| mana_made(state, id));
    let mut views: Vec<ActivatedView> = mana
        .iter()
        .zip(made.iter().flatten())
        .map(|(AbilityDef::Mana(ability), (_, ways))| {
            let ways = ways.iter().map(|way| way_of(way, &source)).collect();
            plain_mana(ability.produces, ways)
        })
        .collect();
    for (address, rules) in abilities_of(state, id) {
        let loyalty = match &*rules {
            Ability::Loyalty { cost, .. } => Some(*cost),
            Ability::Activated { .. } => None,
            _ => continue,
        };
        let adding = match address.source {
            AbilitySource::PrintedKeyword(_) | AbilitySource::GrantedKeyword(_) => {
                keyword_adding(state, address)
            }
            AbilitySource::Printed | AbilitySource::Granted(_) | AbilitySource::R111WayRider => {
                None
            }
        };
        let keyword = adding
            .as_ref()
            .map(|keyword| keyword_line(&keyword.shown_name(), &rules));
        let reminder = || {
            adding
                .as_ref()
                .and_then(|keyword| cycling_words(keyword, &rules))
        };
        let printed = || {
            let line = state.object(id)?.card().printed_line(&rules)?;
            view_of(&line.text, &rules, loyalty)
        };
        let mut view = worded(&rules, name, loyalty)
            .or_else(reminder)
            .or_else(printed)
            .unwrap_or_else(|| ActivatedView {
                ability: None,
                cost: match &*rules {
                    Ability::Activated { cost, .. } => {
                        render_cost(cost).map_or_default(|text| named(&text, name))
                    }
                    _ => loyalty.map_or_default(loyalty_text),
                },
                effect: keyword.clone().unwrap_or_else(|| NO_WORDS.to_owned()),
                targets: Vec::new(),
                loyalty,
                mana: false,
                announced: false,
                keyword: None,
                unworded: true,
                ways: Vec::new(),
            });
        view.ability = Some(address);
        view.mana = rules.is_mana_ability();
        view.announced = mtg_engine::mana_announced(&rules);
        view.keyword = keyword;
        if view.mana {
            let made = made.get_or_insert_with(|| mana_made(state, id));
            view.ways = made
                .iter()
                .find(|(at, _)| *at == Some(address))
                .map_or_default(|(_, ways)| ways.iter().map(|way| way_of(way, &source)).collect());
        }
        views.push(view);
    }
    views
}

/// One way to use a mana ability as the payment offers it, with who adds to it.
fn way_of(way: &Traced, source: impl Fn(ObjectId) -> (String, Option<ObjectId>)) -> ManaWayView {
    let changed = way
        .changed
        .iter()
        .map(|(id, more)| (*id, *more, Vec::new()));
    let added = way.added.iter().map(|(id, mana)| {
        let more = i32::try_from(mana.len()).unwrap_or(i32::MAX);
        (*id, more, mana.clone())
    });
    let mut by: Vec<ManaSourceView> = Vec::new();
    for (id, more, mana) in changed.chain(added) {
        let (name, id) = source(id);
        match by.iter_mut().find(|kept| kept.name == name) {
            Some(kept) => {
                kept.more += more;
                kept.mana.extend(mana);
            }
            None => by.push(ManaSourceView {
                name,
                id,
                more,
                mana,
            }),
        }
    }
    ManaWayView {
        mana: way.option.made(),
        cost: way.option.cost.clone(),
        sacrifice: way.option.sacrifice,
        tapless: way.option.tapless,
        by,
    }
}

/// Cycling and typecycling in their reminder words (CR 702.29a, 702.29e), for a hand ability the writer cannot word:
/// the cost with the discard, and "Draw a card." or the search.
fn cycling_words(keyword: &Keyword, rules: &Ability) -> Option<ActivatedView> {
    let Ability::Activated { cost, .. } = rules else {
        return None;
    };
    let effect = match keyword {
        Keyword::Cycling(_) => "Draw a card.".to_owned(),
        Keyword::Typecycling { find, .. } => format!(
            "Search your library for {}, reveal it, put it into your hand, then shuffle.",
            found_words(find)
        ),
        _ => return None,
    };
    let rest = Cost(
        cost.0
            .iter()
            .filter(|item| !matches!(item, CostItem::DiscardSelf))
            .cloned()
            .collect(),
    );
    let paid = if rest.0.is_empty() {
        String::new()
    } else {
        render_cost(&rest)?
    };
    let cost = [paid.as_str(), "Discard this card"]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    Some(ActivatedView {
        ability: None,
        cost,
        effect,
        targets: Vec::new(),
        loyalty: None,
        mana: false,
        announced: false,
        keyword: None,
        unworded: false,
        ways: Vec::new(),
    })
}

/// The card a typecycling searches for: "a Plains card", "a land card", "a basic land card".
fn found_words(find: &Selector) -> String {
    let basic = find
        .0
        .iter()
        .any(|pred| matches!(pred, Pred::Supertype(Supertype::Basic)));
    let kind = find.0.iter().find_map(|pred| match pred {
        Pred::Subtype(kind) => Some(kind.0.clone()),
        Pred::Type(CardType::Land) => Some("land".to_owned()),
        _ => None,
    });
    match (basic, kind) {
        (true, Some(kind)) => format!("a basic {kind} card"),
        (false, Some(kind)) => format!("a {kind} card"),
        (_, None) => "a card of that type".to_owned(),
    }
}

/// The keyword line that adds an ability: the keyword's name and the mana of the ability's cost (`Cycling {2}`).
fn keyword_line(keyword: &str, rules: &Ability) -> String {
    let mana = match rules {
        Ability::Activated { cost, .. } => cost
            .0
            .iter()
            .find(|item| matches!(item, CostItem::Mana(_)))
            .and_then(|item| render_cost(&Cost(vec![item.clone()]))),
        _ => None,
    };
    mana.map_or_else(|| keyword.to_owned(), |mana| format!("{keyword} {mana}"))
}

/// `{T}: Add {G}.`, the ability a basic land type gives and any plain tap-for-mana ability.
fn plain_mana(produces: ManaType, ways: Vec<ManaWayView>) -> ActivatedView {
    let symbol = match produces {
        ManaType::White => "{W}",
        ManaType::Blue => "{U}",
        ManaType::Black => "{B}",
        ManaType::Red => "{R}",
        ManaType::Green => "{G}",
        ManaType::Colorless => "{C}",
    };
    ActivatedView {
        ability: None,
        cost: "{T}".to_owned(),
        effect: format!("Add {symbol}."),
        targets: Vec::new(),
        loyalty: None,
        mana: true,
        announced: false,
        keyword: None,
        unworded: false,
        ways,
    }
}

/// The ability in the writer's words split at its colon, or `None` when the writer cannot word it.
fn worded(rules: &Ability, name: &str, loyalty: Option<LoyaltyCost>) -> Option<ActivatedView> {
    view_of(&named(&written_words(rules)?, name), rules, loyalty)
}

/// The row of an ability from its whole text, "cost: effect".
fn view_of(text: &str, rules: &Ability, loyalty: Option<LoyaltyCost>) -> Option<ActivatedView> {
    let (cost, effect) = split_cost(text)?;
    Some(ActivatedView {
        ability: None,
        cost: cost.to_owned(),
        effect: effect.to_owned(),
        targets: target_phrases(effect, rules.targets().len()),
        loyalty,
        mana: false,
        announced: false,
        keyword: None,
        unworded: false,
        ways: Vec::new(),
    })
}

/// The text with the card's name for `~`; in an ability it gives to something else ("gains \"When this creature dies,
/// …\"") `~` is what has the ability then.
pub(crate) fn named(text: &str, name: &str) -> String {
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

/// The cost and the effect of "cost: effect", split at the first colon outside quotes.
fn split_cost(text: &str) -> Option<(&str, &str)> {
    let mut quoted = false;
    for (at, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ':' if !quoted => return Some((text[..at].trim(), text[at + 1..].trim())),
            _ => {}
        }
    }
    None
}

/// The loyalty cost as a card prints it: `+1`, `−2`, `0`, `−X` (with a minus sign).
fn loyalty_text(cost: LoyaltyCost) -> String {
    match cost {
        LoyaltyCost::Plus(n) => format!("+{n}"),
        LoyaltyCost::Minus(n) => format!("\u{2212}{n}"),
        LoyaltyCost::Zero => "0".to_owned(),
        LoyaltyCost::MinusX => "\u{2212}X".to_owned(),
    }
}

/// The phrase of each target in the order the effect names them ("any target", "target creature you control"); empty
/// when the effect does not name as many targets as the ability has.
fn target_phrases(effect: &str, wanted: usize) -> Vec<String> {
    let spans = target_spans(effect);
    if spans.len() != wanted {
        return Vec::new();
    }
    spans
        .into_iter()
        .map(|span| effect[span].to_owned())
        .collect()
}

/// Where each target's phrase stands in `text`, in bytes: "up to one target creature", "any target", "four targets".
pub(crate) fn target_spans(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut spans = Vec::new();
    let mut from = 0;
    while let Some(at) = ["target", "targets"]
        .iter()
        .filter_map(|word| find_word(&text[from..], word))
        .min()
        .map(|at| from + at)
    {
        let mut start = from + phrase_start(&text[from..at]);
        let end = PHRASE_ENDS
            .iter()
            .filter_map(|word| text[at..].find(word))
            .min()
            .map_or(text.len(), |len| at + len);
        start += text[start..at].len() - text[start..at].trim_start().len();
        spans.push(start..at + text[at..end].trim_end().len());
        from = end;
    }
    spans
}

/// Where the word `word` begins in `text`, as a whole word in any case.
fn find_word(text: &str, word: &str) -> Option<usize> {
    let lower = text.to_ascii_lowercase();
    lower.match_indices(word).map(|(at, _)| at).find(|&at| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// Where the phrase of a target begins in the text before "target": the words of `PHRASE_STARTS` and `PHRASE_LEADS`
/// just before it belong to it.
fn phrase_start(before: &str) -> usize {
    let mut kept = before.trim_end();
    loop {
        let word = kept.rsplit(' ').next().unwrap_or_default();
        let lead = PHRASE_LEADS.iter().find(|lead| {
            kept.strip_suffix(**lead)
                .is_some_and(|before| before.is_empty() || before.ends_with(' '))
        });
        let taken = if let Some(lead) = lead {
            lead.len()
        } else if PHRASE_STARTS.contains(&word) {
            word.len()
        } else {
            break;
        };
        kept = kept[..kept.len() - taken].trim_end();
    }
    if kept.is_empty() { 0 } else { kept.len() + 1 }
}

#[cfg(test)]
mod tests {
    //! Goal: the words of an ability split into cost and effect at the colon outside quotes, and the phrase of each target is read off the effect, with "any", "another" and "up to N" before "target" kept and nothing when the count differs.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case("{T}: Add {G}.", Some(("{T}", "Add {G}.")))]
    #[case(
        "{2}, {T}, Sacrifice Mind Stone: Draw a card.",
        Some(("{2}, {T}, Sacrifice Mind Stone", "Draw a card."))
    )]
    #[case(
        "{1}: Target creature gains \"{T}: Add {G}.\" until end of turn.",
        Some(("{1}", "Target creature gains \"{T}: Add {G}.\" until end of turn."))
    )]
    #[case("Draw a card.", None)]
    fn the_cost_ends_at_the_first_colon_outside_quotes(
        #[case] text: &str,
        #[case] expected: Option<(&str, &str)>,
    ) {
        assert_eq!(split_cost(text), expected);
    }

    #[rstest]
    #[case("Destroy target creature.", 1, &["target creature"])]
    #[case("Pinger deals 1 damage to any target.", 1, &["any target"])]
    #[case("Tap up to two target creatures.", 1, &["up to two target creatures"])]
    #[case("Return another target creature you control to its owner's hand.", 1, &["another target creature you control"])]
    #[case("Target player draws a card and loses 1 life.", 1, &["Target player"])]
    #[case(
        "Put a +1/+1 counter on target creature. Tap target artifact.",
        2,
        &["target creature", "target artifact"]
    )]
    #[case("Draw a card.", 0, &[])]
    #[case("Destroy target creature.", 2, &[])]
    #[case("Targeted creatures draw.", 0, &[])]
    fn the_phrase_of_each_target_is_read_off_the_effect(
        #[case] effect: &str,
        #[case] wanted: usize,
        #[case] expected: &[&str],
    ) {
        assert_eq!(target_phrases(effect, wanted), expected);
    }

    #[rstest]
    #[case(LoyaltyCost::Plus(1), "+1")]
    #[case(LoyaltyCost::Minus(3), "\u{2212}3")]
    #[case(LoyaltyCost::Zero, "0")]
    #[case(LoyaltyCost::MinusX, "\u{2212}X")]
    fn a_loyalty_cost_is_printed_with_its_sign(#[case] cost: LoyaltyCost, #[case] text: &str) {
        assert_eq!(loyalty_text(cost), text);
    }

    #[rstest]
    #[case::plain("Exile ~ and its token.", "Exile Ape and its token.")]
    #[case::given_to_a_creature(
        "Target creature gains \"When ~ dies, draw a card.\" until end of turn. Sacrifice ~.",
        "Target creature gains \"When this creature dies, draw a card.\" until end of turn. Sacrifice Ape."
    )]
    #[case::of_a_token(
        "Create a 1/1 Rat creature token with \"~ can't block.\"",
        "Create a 1/1 Rat creature token with \"This token can't block.\""
    )]
    #[case::of_a_land("It gains \"Sacrifice ~.\"", "It gains \"Sacrifice this permanent.\"")]
    fn the_source_is_named_and_what_a_given_ability_is_on_is_not(
        #[case] text: &str,
        #[case] expected: &str,
    ) {
        assert_eq!(named(text, "Ape"), expected);
    }
}
