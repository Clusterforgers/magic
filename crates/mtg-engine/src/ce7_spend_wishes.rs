//! The mana a spell or ability counts, which the automatic payment spends where it can: converge and sunburst count the
//! colors spent, adamant and "if {W} was spent to cast it" ask for a type, "for each {S} spent" counts snow mana.
//!
//! The wishes of a payment are read off the rules of what is paid for and kept with its `Spend`. The automatic payment grants
//! them one by one: a generic or hybrid symbol of the cost is replaced by the symbol wished for, and the change stays
//! while the narrower cost can still be paid the same way (no more life, no more sources given up, tapped or doing more
//! than add mana). Whatever pays the narrower cost pays the printed one.

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_core::color::Color;
use mtg_core::ids::ObjectId;
use mtg_core::mana::{ManaCost, ManaSymbol, ManaType};
use serde_json::Value;

use crate::mana::{ManaOption, Payment};
use crate::state::GameState;

/// Mana the spell or ability being paid for counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpendWish {
    /// As many different colors as can be ("for each color of mana spent to cast it").
    Colors,
    /// As much mana of the symbol as can be ("for each {S} spent").
    Each(ManaSymbol),
    /// This much mana of the symbol ("if at least three red mana was spent").
    AtLeast(ManaSymbol, u32),
}

/// The wishes of casting `spell`: those its rules read outside its activated abilities, and a sunburst it was given.
pub(crate) fn of_spell(state: &GameState, spell: ObjectId) -> Vec<SpendWish> {
    let mut found = Vec::new();
    let Some(object) = state.object(spell) else {
        return found;
    };
    let card = object.card();
    of_card(card, &mut found);
    for face in &card.faces {
        of_card(face, &mut found);
    }
    if crate::keywords::has_keyword(state, spell, &Keyword::Sunburst) {
        note(&mut found, SpendWish::Colors);
    }
    found
}

/// The wishes of activating an ability with these rules.
pub(crate) fn of_ability(rules: &Ability) -> Vec<SpendWish> {
    let mut found = Vec::new();
    of_rules(rules, &mut found);
    found
}

fn of_card(card: &CardDefinition, found: &mut Vec<SpendWish>) {
    for rules in crate::ability_reader::printed_rules(card) {
        if !matches!(**rules, Ability::Activated { .. }) {
            of_rules(rules, found);
        }
    }
}

fn of_rules(rules: &Ability, found: &mut Vec<SpendWish>) {
    if let Ok(value) = serde_json::to_value(rules) {
        read(&value, found);
    }
}

fn note(found: &mut Vec<SpendWish>, wish: SpendWish) {
    if !found.contains(&wish) {
        found.push(wish);
    }
}

/// Reads the wishes out of the written form of a rule, in the order it names them.
fn read(value: &Value, found: &mut Vec<SpendWish>) {
    match value {
        Value::String(word) if word == "ColorsSpent" || word == "Sunburst" => {
            note(found, SpendWish::Colors);
        }
        Value::Array(items) => items.iter().for_each(|item| read(item, found)),
        Value::Object(map) => {
            for (key, inner) in map {
                match key.as_str() {
                    "Compare" => compared(inner, found),
                    // The colors spent on another object (`Void Mirror`).
                    "Stat" if inner["of"] != "This" => {}
                    "ManaSpent" => {
                        if let Some(symbol) = symbol_of(inner) {
                            note(
                                found,
                                match inner {
                                    Value::String(_) => SpendWish::AtLeast(symbol, 1),
                                    _ => SpendWish::Each(symbol),
                                },
                            );
                        }
                    }
                    _ => read(inner, found),
                }
            }
        }
        _ => {}
    }
}

/// A comparison: "at least three {R} was spent" wishes for three, any other is read by its parts.
fn compared(inner: &Value, found: &mut Vec<SpendWish>) {
    let least = inner["right"].as_u64().and_then(|n| u32::try_from(n).ok());
    let more = u32::from(inner["op"] == "Gt");
    if let (Some(symbol), Some(least)) = (symbol_of(&inner["left"]["ManaSpent"]), least) {
        if least + more > 0 {
            note(found, SpendWish::AtLeast(symbol, least + more));
        }
    } else {
        read_parts(inner, found);
    }
}

fn read_parts(inner: &Value, found: &mut Vec<SpendWish>) {
    if let Value::Object(map) = inner {
        map.values().for_each(|part| read(part, found));
    }
}

/// The symbol whose mana a `ManaSpent` counts: of a type, or of snow sources; none for all mana and for mana of other sources.
fn symbol_of(inner: &Value) -> Option<ManaSymbol> {
    let named = match inner {
        Value::String(_) => inner,
        Value::Object(map) => {
            let from = map.get("from").filter(|from| !from.is_null());
            if let Some(from) = from {
                let snow = *from == serde_json::json!({"supertypes": ["Snow"]});
                return (snow && inner["of"].is_null()).then_some(ManaSymbol::Snow);
            }
            map.get("of")?
        }
        _ => return None,
    };
    let mana: ManaType = serde_json::from_value(named.clone()).ok()?;
    Some(
        mana.color()
            .map_or(ManaSymbol::Colorless, ManaSymbol::Colored),
    )
}

/// The best payment `pay` finds for `cost` that grants the wishes, each in turn as far as it goes; none when it grants no
/// wish the payment of the plain cost would not.
pub(crate) fn granted<T>(
    cost: &ManaCost,
    wishes: &[SpendWish],
    mut pay: impl FnMut(&ManaCost) -> Option<T>,
) -> Option<T> {
    let mut held: (ManaCost, Option<T>) = (cost.clone(), None);
    let mut grant = |held: &mut (ManaCost, Option<T>), symbol: ManaSymbol| {
        for next in narrower(&held.0, symbol) {
            if let Some(payment) = pay(&next) {
                *held = (next, Some(payment));
                return true;
            }
        }
        false
    };
    for wish in wishes {
        match *wish {
            SpendWish::Colors => {
                for symbol in Color::ALL.map(ManaSymbol::Colored) {
                    if count(&held.0, symbol) == 0 {
                        grant(&mut held, symbol);
                    }
                }
            }
            SpendWish::Each(symbol) => while grant(&mut held, symbol) {},
            // Fewer than asked for are worth nothing.
            SpendWish::AtLeast(symbol, least) => {
                let mut tried = (held.0.clone(), None);
                while count(&tried.0, symbol) < least && grant(&mut tried, symbol) {}
                if tried.1.is_some() && count(&tried.0, symbol) >= least {
                    held = tried;
                }
            }
        }
    }
    held.1
}

fn count(cost: &ManaCost, symbol: ManaSymbol) -> u32 {
    let same = cost.symbols().iter().filter(|s| **s == symbol).count();
    u32::try_from(same).unwrap_or(u32::MAX)
}

/// `cost` with one of its symbols that `symbol` can pay replaced by it: a hybrid symbol first, then one generic mana.
fn narrower(cost: &ManaCost, symbol: ManaSymbol) -> Vec<ManaCost> {
    let symbols = cost.symbols();
    let pays = |held: ManaSymbol| match (held, symbol) {
        (ManaSymbol::Hybrid(a, b) | ManaSymbol::HybridPhyrexian(a, b), ManaSymbol::Colored(c)) => {
            a == c || b == c
        }
        (
            ManaSymbol::MonoHybrid(a)
            | ManaSymbol::Phyrexian(a)
            | ManaSymbol::ColorlessHybrid(a)
            | ManaSymbol::MonoHybridPhyrexian(a)
            | ManaSymbol::ColorlessHybridPhyrexian(a),
            ManaSymbol::Colored(c),
        ) => a == c,
        (
            ManaSymbol::ColorlessHybrid(_)
            | ManaSymbol::ColorlessPhyrexian
            | ManaSymbol::ColorlessHybridPhyrexian(_),
            ManaSymbol::Colorless,
        ) => true,
        _ => false,
    };
    let with = |at: usize, rest: Option<ManaSymbol>| {
        let others = symbols
            .iter()
            .enumerate()
            .filter(|(place, _)| *place != at)
            .map(|(_, held)| *held);
        ManaCost::from_symbols(others.chain(rest).chain([symbol]))
    };
    let hybrid = symbols.iter().position(|held| pays(*held));
    let generic = symbols
        .iter()
        .position(|held| matches!(held, ManaSymbol::Generic(n) if *n > 0));
    hybrid
        .map(|at| with(at, None))
        .into_iter()
        .chain(generic.map(|at| with(at, Some(ManaSymbol::Generic(symbols[at].mana_value() - 1)))))
        .collect()
}

/// Whether `payment` costs the player no more than `base`: life, sources given up or doing more than add mana, sources
/// tapped, and help.
pub(crate) fn no_worse(payment: &Payment, base: &Payment, sources: &[ManaOption]) -> bool {
    let costs = |of: &Payment| {
        let used = |test: fn(&ManaOption) -> bool| {
            of.taps
                .iter()
                .filter(|tap| sources.iter().any(|o| o.source == **tap && test(o)))
                .count()
        };
        [
            usize::try_from(of.life).unwrap_or(usize::MAX),
            used(ManaOption::gives_up),
            used(|o| o.extra || o.life > 0 || o.energy > 0 || !o.takes.is_empty()),
            of.taps.len(),
            of.convoke.len() + of.improvise.len() + of.delve.len(),
        ]
    };
    costs(payment)
        .iter()
        .zip(costs(base))
        .all(|(spent, held)| *spent <= held)
}

#[cfg(test)]
mod tests {
    //! Goal: the wishes of a payment are read from the rules (colors spent, a type once or several times, as much as can be,
    //! snow mana; not the mana of other spells or other sources), and granting them narrows the cost symbol by symbol, hybrid
    //! before generic, only as far as the sources go.
    use rstest::rstest;

    use super::*;

    fn red(n: u32) -> SpendWish {
        SpendWish::AtLeast(ManaSymbol::Colored(Color::Red), n)
    }

    #[rstest]
    #[case::converge(r#"{"Spell":{"effects":[{"Draw":{"count":"ColorsSpent"}}]}}"#, vec![SpendWish::Colors])]
    #[case::sunburst(r#"{"Keyword":"Sunburst"}"#, vec![SpendWish::Colors])]
    #[case::one(r#"{"Spell":{"effects":[{"If":{"condition":{"ManaSpent":"Red"},"then":[{"Draw":{}}]}}]}}"#, vec![red(1)])]
    #[case::unless(r#"{"Spell":{"effects":[{"If":{"condition":{"Not":{"ManaSpent":"Red"}},"then":[{"Draw":{}}]}}]}}"#, vec![red(1)])]
    #[case::adamant(r#"{"Spell":{"effects":[{"If":{"condition":{"Compare":{"left":{"ManaSpent":{"of":"Red"}},"op":"Ge","right":3}},"then":[{"Draw":{}}]}}]}}"#, vec![red(3)])]
    #[case::each(r#"{"Spell":{"effects":[{"Draw":{"count":{"ManaSpent":{"of":"Red"}}}}]}}"#, vec![SpendWish::Each(ManaSymbol::Colored(Color::Red))])]
    #[case::snow(r#"{"Spell":{"effects":[{"Scry":{"count":{"ManaSpent":{"of":null,"from":{"supertypes":["Snow"]}}}}}]}}"#, vec![SpendWish::Each(ManaSymbol::Snow)])]
    #[case::treasure(r#"{"Spell":{"effects":[{"Scry":{"count":{"ManaSpent":{"of":null,"from":{"subtypes":["Treasure"]}}}}}]}}"#, vec![])]
    #[case::all_mana(r#"{"Spell":{"effects":[{"Draw":{"count":{"ManaSpent":{"of":null}}}}]}}"#, vec![])]
    #[case::another_spell(r#"{"Triggered":{"when":{"SpellCast":{}},"if":{"Compare":{"left":{"Stat":{"of":"Triggering","stat":"ColorsSpent"}},"op":"Eq","right":0}},"effects":[{"Draw":{}}]}}"#, vec![])]
    fn the_wishes_are_read_from_the_rules(#[case] rules: &str, #[case] expected: Vec<SpendWish>) {
        let rules: Ability = serde_json::from_str(rules).unwrap();
        assert_eq!(of_ability(&rules), expected);
    }

    /// The cost paid from single sources of the letters: the printed form of the narrowest that can be.
    fn paid(cost: &str, lands: &str, wishes: &[SpendWish]) -> Option<String> {
        let affords = |cost: &ManaCost| {
            let mut left: Vec<ManaType> = lands
                .chars()
                .map(|c| {
                    ManaType::ALL
                        .into_iter()
                        .find(|mana| mana.symbol() == c)
                        .unwrap()
                })
                .collect();
            let total = left.len();
            for mana in ManaType::ALL {
                for _ in 0..cost.required(mana) {
                    left.remove(left.iter().position(|held| *held == mana)?);
                }
            }
            (usize::try_from(cost.mana_value()).unwrap() <= total).then(|| cost.to_string())
        };
        granted(&ManaCost::parse(cost).unwrap(), wishes, affords)
    }

    #[rstest]
    #[case::three_colors("{2}{B}", "BBBWU", vec![SpendWish::Colors], Some("{W}{U}{B}"))]
    #[case::as_many_as_there_are("{4}", "GGGGR", vec![SpendWish::Colors], Some("{2}{R}{G}"))]
    #[case::one_color("{2}{B}", "BBB", vec![SpendWish::Colors], None)]
    #[case::a_hybrid_first("{1}{B/R}", "BR", vec![red(1)], Some("{1}{R}"))]
    #[case::three_or_none("{3}{R}", "RRGGG", vec![red(3)], None)]
    #[case::adamant("{3}{R}", "GRRR", vec![red(3)], Some("{1}{R}{R}{R}"))]
    #[case::already_there("{R}{R}{R}", "RRR", vec![red(3)], None)]
    #[case::two_wishes("{3}{G}", "GUUUR", vec![red(1), SpendWish::AtLeast(ManaSymbol::Colored(Color::Blue), 1)], Some("{1}{U}{R}{G}"))]
    #[case::as_much_as_there_is("{5}", "RRRGG", vec![SpendWish::Each(ManaSymbol::Colored(Color::Red))], Some("{2}{R}{R}{R}"))]
    fn wishes_narrow_the_cost_as_far_as_the_sources_go(
        #[case] cost: &str,
        #[case] lands: &str,
        #[case] wishes: Vec<SpendWish>,
        #[case] expected: Option<&str>,
    ) {
        assert_eq!(paid(cost, lands, &wishes).as_deref(), expected);
    }
}
