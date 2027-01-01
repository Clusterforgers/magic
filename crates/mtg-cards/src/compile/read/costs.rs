//! Costs: what is paid before the colon of an activated ability, read from "{2}, {T}, Sacrifice ~"
//! in the order it is printed and written back the same way.

use super::amounts::{cards, cards_text, count_word, number_word, points, points_text};
use super::effects::describes_a_kind;
use super::selectors::{Form, phrase, phrase_in, phrase_text};
use super::tokens::Reader;
use super::triggers::article;
use super::w2f_any_counters::w2f_text;
use crate::ability::Ability;
use crate::cost::{Alike, Cost, CostItem};
use crate::mana::ManaCostX;
use crate::refs::{Pred, Ref, Selector, TargetSet, ZoneKind};
use crate::seek::Seek as _;
use crate::value::{Amount, CounterKind};
use mtg_core::card::{CardType, Subtype};

/// The parts of a cost, separated by commas: `{T}`, `{Q}`, a run of mana symbols, "Pay 2 life",
/// "Sacrifice ~", "Sacrifice another creature", "Discard a card".
pub fn cost(r: &mut Reader<'_>) -> Option<Cost> {
    // An X in a cost is the one the player announces as they activate the ability: "Pay X life", "Sacrifice X creatures".
    let before = std::mem::replace(&mut r.x_free, true);
    let unpaid = std::mem::replace(&mut r.x_unpaid, !before);
    let items = items(r);
    r.x_free = before;
    r.x_unpaid = unpaid;
    items.map(Cost)
}

fn items(r: &mut Reader<'_>) -> Option<Vec<CostItem>> {
    let first = item(r)?;
    let mut items = vec![r115_or(r, first)];
    loop {
        if let Some(CostItem::Sacrifice { count, .. }) = items.last()
            && *count == Amount::one()
            && let Some(next) = r.attempt(and_sacrifice)
        {
            items.push(next);
        } else if r.punct(',') {
            items.push({
                let next = item(r)?;
                r115_or(r, next)
            });
        } else {
            return Some(items);
        }
    }
}

/// "and a Forest" after "Sacrifice a Swamp": one more permanent sacrificed, a part of its own.
fn and_sacrifice(r: &mut Reader<'_>) -> Option<CostItem> {
    r.word("and").then_some(())?;
    (r.word("a") || r.word("an")).then_some(())?;
    let filter = phrase(r, Form::Subject)?;
    filter.0.iter().all(is_cost_filter).then_some(())?;
    Some(CostItem::Sacrifice {
        filter,
        count: Amount::one(),
    })
}

/// One part of a cost.
fn item(r: &mut Reader<'_>) -> Option<CostItem> {
    if let Some(mana) = r.attempt(mana) {
        // An `{X}` paid here is the number announced, which the stat of a later part may name.
        if mana.has_x() {
            r.x_unpaid = false;
        }
        return Some(CostItem::Mana(mana));
    }
    if let Some(symbol) = r.attempt(|r| r.symbol().filter(|symbol| matches!(*symbol, "T" | "Q"))) {
        return Some(if symbol == "T" {
            CostItem::Tap
        } else {
            CostItem::Untap
        });
    }
    r.attempt(worded)
}

/// A run of mana symbols other than the tap symbols.
pub(super) fn mana(r: &mut Reader<'_>) -> Option<ManaCostX> {
    let mut text = String::new();
    while let Some(symbol) =
        r.attempt(|r| r.symbol().filter(|symbol| !matches!(*symbol, "T" | "Q")))
    {
        text.push('{');
        text.push_str(symbol);
        text.push('}');
    }
    if text.is_empty() {
        return None;
    }
    text.parse().ok()
}

/// "Pay 2 life", "Sacrifice ~", "Sacrifice a creature", "Discard a card".
fn worded(r: &mut Reader<'_>) -> Option<CostItem> {
    if let Some(item) = r.attempt(super::r2d_costs::r2d_item) {
        return Some(item);
    }
    if let Some(item) = r.attempt(super::r2e_costs::r2e_item) {
        return Some(item);
    }
    if r.word("pay") {
        if let Some(energy) = r.attempt(energy) {
            return Some(CostItem::PayEnergy(energy));
        }
        if let Some(half) = r.attempt(r408_half_life) {
            return Some(CostItem::PayLife(half));
        }
        let amount = points(r)?;
        r.word("life").then_some(())?;
        return Some(CostItem::PayLife(amount));
    }
    if r.word("discard") {
        return r
            .attempt(|r| r5518_alike(r, true))
            .or_else(|| discard(r).map(|item| r4709_apart(r, item)));
    }
    if r.word("tap") {
        return tap(r);
    }
    if r.word("exile") {
        return exile(r);
    }
    if r.word("reveal") {
        return r.attempt(|r| r5518_alike(r, false)).or_else(|| reveal(r));
    }
    if r.word("return") {
        return bounce(r);
    }
    if r.word("remove") {
        return remove(r);
    }
    if r.word("mill") {
        return cards(r).map(CostItem::Mill);
    }
    // Forage (CR 701.61): a Food sacrificed or three graveyard cards exiled, which the payer chooses as they pay.
    if r.word("forage") {
        return Some(CostItem::Forage);
    }
    if r.word("put") {
        return r
            .attempt(blight)
            .or_else(|| r.attempt(super::t20e_payments::t20e_exiled_to_graveyard))
            .or_else(|| put_on_source(r));
    }
    // "waterbend {X}" (Avatar): X announced with the cost (CR 601.2b); fixed waterbend costs read whole elsewhere.
    if r.word("waterbend") {
        return (r.symbol()? == "X").then_some(CostItem::Waterbend(Amount::X));
    }
    r.need("sacrifice")?;
    if r.source() {
        return Some(CostItem::SacrificeSelf);
    }
    sacrifice(r).map(|item| r4709_apart(r, item))
}

/// A discard or sacrifice of several followed by "with different names": its filter keeps them apart.
fn r4709_apart(r: &mut Reader<'_>, item: CostItem) -> CostItem {
    let several = matches!(&item, CostItem::Discard { count: Amount::Fixed(n), .. }
        | CostItem::Sacrifice { count: Amount::Fixed(n), .. } if *n > 1);
    if !several || !r.words("with different names") {
        return item;
    }
    let apart = Pred::Apart(TargetSet::DifferentNames);
    match item {
        CostItem::Discard { count, filter } => {
            let mut filter = filter.unwrap_or_default();
            filter.0.push(apart);
            CostItem::Discard {
                count,
                filter: Some(filter),
            }
        }
        CostItem::Sacrifice { mut filter, count } => {
            filter.0.push(apart);
            CostItem::Sacrifice { filter, count }
        }
        other => other,
    }
}

/// The words of a discard or sacrifice whose filter keeps what it takes apart: the cost without the rule, then the
/// rule ("Discard three cards with different names").
fn r4709_apart_text(item: &CostItem) -> Option<String> {
    let (filter, rebuild): (&Selector, fn(Selector, &CostItem) -> CostItem) = match item {
        CostItem::Discard {
            filter: Some(filter),
            ..
        } => (filter, |rest, item| match item {
            CostItem::Discard { count, .. } => CostItem::Discard {
                count: count.clone(),
                filter: (!rest.0.is_empty()).then_some(rest),
            },
            other => other.clone(),
        }),
        CostItem::Sacrifice { filter, .. } => (filter, |rest, item| match item {
            CostItem::Sacrifice { count, .. } => CostItem::Sacrifice {
                filter: rest,
                count: count.clone(),
            },
            other => other.clone(),
        }),
        _ => return None,
    };
    let [rule] = filter
        .0
        .iter()
        .filter_map(|pred| match pred {
            Pred::Apart(rule) => Some(rule),
            _ => None,
        })
        .collect::<Vec<_>>()[..]
    else {
        return None;
    };
    let words = match rule {
        TargetSet::DifferentNames => "with different names",
        TargetSet::DifferentPowers => "with different powers",
        TargetSet::DifferentManaValues => "with different mana values",
        _ => return Some(String::new()),
    };
    let rest = Selector(
        filter
            .0
            .iter()
            .filter(|pred| !matches!(pred, Pred::Apart(_)))
            .cloned()
            .collect(),
    );
    let plain = rebuild(rest, item);
    let several = matches!(&plain, CostItem::Discard { count: Amount::Fixed(n), .. }
        | CostItem::Sacrifice { count: Amount::Fixed(n), .. } if *n > 1);
    if !several {
        return Some(String::new());
    }
    Some(format!("{} {words}", item_text(&plain)?))
}

/// "Discard a card", "Discard two cards", "Discard a land card", "Discard X creature cards".
/// "and discard a card" after the mana of a payment ("you may pay {1}{R} and discard a card"): any cards, as
/// `l290_pay_phrase` writes it back.
pub(super) fn r5520_and_discard(r: &mut Reader<'_>) -> Option<CostItem> {
    r.need("and discard")?;
    let count = cards(r)?;
    matches!(count, Amount::Fixed(1..)).then_some(())?;
    Some(CostItem::Discard {
        count,
        filter: None,
    })
}

fn discard(r: &mut Reader<'_>) -> Option<CostItem> {
    if let Some(count) = r.attempt(cards) {
        return Some(CostItem::Discard {
            count,
            filter: None,
        });
    }
    let (form, count) = how_many(r)?;
    let filter = phrase_in(r, form, true)?;
    // "a land" is not a card to discard: the noun must be "card".
    matches!(r.last_word(), Some("card" | "cards")).then_some(())?;
    Some(CostItem::Discard {
        count,
        filter: Some(kinds_only(filter).filter(|kinds| !kinds.0.is_empty())?),
    })
}

/// "Discard two nonland cards with the same name", "Reveal two cards from your hand that share a color": cards of the
/// hand alike as a set.
fn r5518_alike(r: &mut Reader<'_>, discard: bool) -> Option<CostItem> {
    let (_, count) = how_many(r)?;
    matches!(count, Amount::Fixed(_)).then_some(())?;
    let filter = if r.word("nonland") {
        Selector(vec![Pred::Not(Box::new(Pred::Type(CardType::Land)))])
    } else {
        Selector::default()
    };
    r.word("cards").then_some(())?;
    let alike = if discard && r.words("with the same name") {
        Alike::SameName
    } else if !discard && r.words("from your hand that share a color") {
        Alike::ShareColor
    } else {
        return None;
    };
    Some(CostItem::AlikeFromHand {
        discard,
        filter,
        count,
        alike,
    })
}

/// "a" or "an" for one, a number above one for several, X for the number announced: how many a cost takes and how the
/// phrase after it reads.
fn how_many(r: &mut Reader<'_>) -> Option<(Form, Amount)> {
    if r.word("a") || r.word("an") {
        return Some((Form::Subject, Amount::one()));
    }
    if r.x_free && r.word("x") {
        return Some((Form::Targets, Amount::X));
    }
    let number = number_word(r.take_word()?).filter(|number| *number > 1)?;
    Some((Form::Targets, Amount::Fixed(i32::try_from(number).ok()?)))
}

/// Takes one `pred` out of a filter; `None` when it is not there.
fn without(filter: &mut Selector, pred: &Pred) -> Option<()> {
    let at = filter.0.iter().position(|found| found == pred)?;
    filter.0.remove(at);
    Some(())
}

/// What a cost that takes objects says of them: a kind, and nothing else.
fn kinds_only(filter: Selector) -> Option<Selector> {
    filter.0.iter().all(is_cost_filter).then_some(filter)
}

/// "Tap an untapped creature you control", "Tap two untapped creatures you control": the payer taps untapped
/// permanents they control, which the part says for itself.
fn tap(r: &mut Reader<'_>) -> Option<CostItem> {
    let (form, count) = how_many(r)?;
    let mut filter = phrase(r, form)?;
    without(&mut filter, &Pred::Untapped)?;
    without(&mut filter, &Pred::ControlledBy(Ref::You))?;
    Some(CostItem::TapPermanents {
        filter: kinds_only(filter)?,
        count,
    })
}

/// "Exile a creature card from your graveyard", "Exile two cards from your graveyard".
fn exile(r: &mut Reader<'_>) -> Option<CostItem> {
    if r.source() {
        // "Exile ~ from your graveyard" is an ability of the graveyard; "Exile ~" is one of the battlefield.
        r.from_graveyard = r.words("from your graveyard");
        return Some(CostItem::ExileSelf);
    }
    if let Some(types) = r.attempt(r5511_card_types) {
        return Some(CostItem::ExileCardTypes(types));
    }
    if let Some(item) = r.attempt(r6703_total_value) {
        return Some(item);
    }
    let (form, count) = how_many(r)?;
    let mut filter = phrase(r, form)?;
    // "Exile a creature you control": a permanent of the battlefield.
    if without(&mut filter, &Pred::ControlledBy(Ref::You)).is_some() {
        return Some(CostItem::ExilePermanents {
            filter: kinds_only(filter)?,
            count,
        });
    }
    let from_hand = without(&mut filter, &Pred::In(ZoneKind::Hand)).is_some();
    if !from_hand {
        without(&mut filter, &Pred::In(ZoneKind::Graveyard))?;
    }
    without(&mut filter, &Pred::OwnedBy(Ref::You))?;
    let filter = kinds_only(filter)?;
    Some(if from_hand {
        CostItem::ExileFromHand { filter, count }
    } else {
        CostItem::ExileFromGraveyard {
            filter,
            any_player: false,
            count,
        }
    })
}

/// "any number of historic cards from your graveyard with total mana value 30 or greater" (The Capitoline Triad).
fn r6703_total_value(r: &mut Reader<'_>) -> Option<CostItem> {
    r.words("any number of").then_some(())?;
    let mut filter = phrase(r, Form::Targets)?;
    without(&mut filter, &Pred::In(ZoneKind::Graveyard))?;
    without(&mut filter, &Pred::OwnedBy(Ref::You))?;
    let filter = kinds_only(filter)?;
    if r.words("with total mana value") {
        let total = r.take_word()?.parse::<u32>().ok()?;
        r.words("or greater").then_some(())?;
        return Some(CostItem::ExileTotalValue {
            filter,
            total,
            symbols: None,
        });
    }
    // "with fifteen or more black mana symbols among their mana costs" (Baron Helmut Zemo).
    r.word("with").then_some(())?;
    let total = number_word(r.take_word()?)?;
    r.words("or more").then_some(())?;
    let color = super::selectors::color(r.take_word()?)?;
    r.words("mana symbols among their mana costs")
        .then_some(())?;
    Some(CostItem::ExileTotalValue {
        filter,
        total,
        symbols: Some(color),
    })
}

/// "any number of other cards from your graveyard with four or more card types among them" (Nethergoyf's escape).
fn r5511_card_types(r: &mut Reader<'_>) -> Option<u32> {
    r.words("any number of other cards from your graveyard with")
        .then_some(())?;
    let types = number_word(r.peek_word()?)?;
    r.word(r.peek_word()?).then_some(())?;
    r.words("or more card types among them").then_some(types)
}

/// "Reveal a creature card from your hand", "Reveal a Giant card from your hand", the morph cost "Reveal a white card in
/// your hand": the card stays in the hand.
fn reveal(r: &mut Reader<'_>) -> Option<CostItem> {
    let (form, count) = how_many(r)?;
    // A count reads "in your hand" where a subject reads "from your hand".
    let mut filter = r
        .attempt(|r| phrase(r, form))
        .or_else(|| phrase(r, Form::Count))?;
    without(&mut filter, &Pred::In(ZoneKind::Hand))?;
    without(&mut filter, &Pred::OwnedBy(Ref::You))?;
    Some(CostItem::RevealFromHand {
        filter: kinds_only(filter)?,
        count,
    })
}

/// "Return a land you control to its owner's hand", "Return two Islands you control to their owner's hand".
fn bounce(r: &mut Reader<'_>) -> Option<CostItem> {
    let (form, count) = how_many(r)?;
    (count != Amount::X).then_some(())?;
    let mut filter = phrase(r, form)?;
    without(&mut filter, &Pred::ControlledBy(Ref::You))?;
    let owner = if count == Amount::one() {
        "to its owner's hand"
    } else {
        "to their owner's hand"
    };
    r.words(owner).then_some(())?;
    Some(CostItem::ReturnToHand {
        filter: kinds_only(filter)?,
        count,
    })
}

/// "Remove a charge counter from ~": counters of the card itself.
/// "Put a -1/-1 counter on a creature you control": blight 1 (CR 701.66), the payer picks the creature.
fn blight(r: &mut Reader<'_>) -> Option<CostItem> {
    let (counter, count) = super::w2f_any_counters::w2f_counters(r)?;
    (counter == Some(CounterKind::MinusOneMinusOne) && count == Amount::one()).then_some(())?;
    r.need("on a creature you control")?;
    Some(CostItem::Blight(count))
}

/// "Put a -0/-1 counter on this creature": counters of a kind put on the source.
fn put_on_source(r: &mut Reader<'_>) -> Option<CostItem> {
    let number = super::amounts::number_word(r.take_word()?)?;
    let counter = r
        .attempt(super::counters::sized)
        .or_else(|| r.attempt(super::counters::kind))?;
    r.word(if number == 1 { "counter" } else { "counters" })
        .then_some(())?;
    r.need("on")?;
    r.source().then_some(())?;
    Some(CostItem::PutCounters {
        counter,
        count: Amount::Fixed(i32::try_from(number).ok()?),
    })
}

/// After "Remove X +1/+1 counters from among": the permanents of the payer the counters come from ("creatures you
/// control"); the cost names the payer's own permanents, so the words must say "you control".
fn dk27_among(r: &mut Reader<'_>, counter: Option<CounterKind>, count: Amount) -> Option<CostItem> {
    let mut from = super::selectors::phrase(r, super::selectors::Form::All)?;
    let mine = from
        .0
        .iter()
        .position(|pred| *pred == Pred::ControlledBy(Ref::You))?;
    from.0.remove(mine);
    (!from.is_empty()).then_some(CostItem::RemoveCountersAmong {
        counter,
        count,
        from,
    })
}

/// The words of [`dk27_among`]: "Remove X +1/+1 counters from among creatures you control".
fn dk27_among_text(
    counter: Option<&CounterKind>,
    count: &Amount,
    from: &Selector,
) -> Option<String> {
    // One counter is "a counter from a creature you control", which the payer picks (`RemoveCounters` with `from`).
    if from.is_empty() || from.0.contains(&Pred::ControlledBy(Ref::You)) || count.is_one() {
        return None;
    }
    let mut said = from.clone();
    said.0.push(Pred::ControlledBy(Ref::You));
    Some(format!(
        "Remove {} from among {}",
        w2f_text(counter, count)?,
        super::selectors::phrase_text(&said, super::selectors::Form::All)?
    ))
}

fn remove(r: &mut Reader<'_>) -> Option<CostItem> {
    if let Some(all) = r.attempt(ep29_remove_all) {
        return Some(all);
    }
    let (counter, count) = super::w2f_any_counters::w2f_counters(r)?;
    r.need("from")?;
    if r.word("among") {
        return dk27_among(r, counter, count);
    }
    if r.source() {
        // A counter of any kind from the source asks for its kind, which the engine does not yet.
        counter.as_ref()?;
        return Some(CostItem::RemoveCounters {
            counter,
            count,
            from: None,
        });
    }
    // "Remove a +1/+1 counter from a creature you control": one counter from a permanent the payer picks.
    (count == Amount::one()).then_some(())?;
    let from = c11c_permanent(r)?;
    Some(CostItem::RemoveCounters {
        counter,
        count,
        from: Some(from),
    })
}

/// "a creature you control", "another creature you control", "a permanent you control": a kind of permanent the payer
/// controls, named without "you control".
fn c11c_permanent(r: &mut Reader<'_>) -> Option<Selector> {
    let another = r.peek_word() == Some("another");
    if !another {
        (r.word("a") || r.word("an")).then_some(())?;
    }
    let mut filter = phrase(r, Form::Subject)?;
    without(&mut filter, &Pred::ControlledBy(Ref::You))?;
    (another == filter.0.contains(&Pred::Other)).then_some(())?;
    kinds_only(filter)
}

/// The energy symbols of an amount: "{E}{E}" for two, "X {E}" for the number announced.
pub(super) fn energy_text(amount: &Amount) -> Option<String> {
    match amount {
        Amount::Fixed(count) if *count > 0 => Some("{E}".repeat(usize::try_from(*count).ok()?)),
        Amount::X => Some("X {E}".to_owned()),
        _ => None,
    }
}

/// The ticket symbols of a count (CR 107.17): "{TK}{TK}" for two.
pub(super) fn tickets_text(amount: &Amount) -> Option<String> {
    match amount {
        Amount::Fixed(count) if *count > 0 => Some("{TK}".repeat(usize::try_from(*count).ok()?)),
        _ => None,
    }
}

/// A run of ticket symbols (CR 107.17): "{TK}{TK}" is two ticket counters.
pub(super) fn tickets(r: &mut Reader<'_>) -> Option<Amount> {
    let mut count = 0;
    while r
        .attempt(|r| r.symbol().filter(|symbol| *symbol == "TK"))
        .is_some()
    {
        count += 1;
    }
    (count > 0).then_some(Amount::Fixed(count))
}

/// A run of energy symbols: "{E}{E}" is two energy, "X {E}" the number announced.
pub(super) fn energy(r: &mut Reader<'_>) -> Option<Amount> {
    let x = r.x_free && r.word("x");
    let mut count = 0;
    while r
        .attempt(|r| r.symbol().filter(|symbol| *symbol == "E"))
        .is_some()
    {
        count += 1;
    }
    match (x, count) {
        (true, 1) => Some(Amount::X),
        (false, 1..) => Some(Amount::Fixed(count)),
        _ => None,
    }
}

/// What is sacrificed: "a creature", "another artifact", "two Goblins".
fn sacrifice(r: &mut Reader<'_>) -> Option<CostItem> {
    if let Some(either) = r.attempt(super::t20e_payments::t20e_either_sacrifice) {
        return Some(either);
    }
    if let Some(filter) = r.attempt(w9c_either_subtype) {
        return Some(CostItem::Sacrifice {
            filter,
            count: Amount::one(),
        });
    }
    if let Some(half) = r.attempt(r5506_half_sacrifice) {
        return Some(half);
    }
    let (filter, count) = if r.word("a") || r.word("an") || r.peek_word() == Some("another") {
        (phrase(r, Form::Subject)?, Amount::one())
    } else {
        let (_, count) = how_many(r)?;
        (phrase(r, Form::Targets)?, count)
    };
    // The payer sacrifices what they control: a cost says nothing of who controls it or where it is.
    filter.0.iter().all(is_cost_filter).then_some(())?;
    Some(CostItem::Sacrifice { filter, count })
}

/// "half the lands you control, rounded up": that share of the payer's permanents of the kind, counted as the cost is
/// announced.
fn r5506_half_sacrifice(r: &mut Reader<'_>) -> Option<CostItem> {
    r.words("half the").then_some(())?;
    let counted = phrase(r, Form::Targets)?;
    r.punct(',').then_some(())?;
    r.word("rounded").then_some(())?;
    let up = if r.word("up") {
        true
    } else if r.word("down") {
        false
    } else {
        return None;
    };
    let you = Pred::ControlledBy(Ref::You);
    let (yours, filter): (Vec<&Pred>, Vec<&Pred>) =
        counted.0.iter().partition(|pred| **pred == you);
    (yours.len() == 1).then_some(())?;
    let filter = Selector(filter.into_iter().cloned().collect());
    (!filter.0.is_empty() && filter.0.iter().all(is_cost_filter)).then_some(())?;
    Some(CostItem::Sacrifice {
        filter,
        count: Amount::Half {
            of: Box::new(Amount::Count(counted)),
            up,
        },
    })
}

/// The words of [`r5506_half_sacrifice`]: "Sacrifice half the lands you control, rounded up".
fn r5506_half_sacrifice_text(filter: &Selector, count: &Amount) -> Option<String> {
    let Amount::Half { of, up } = count else {
        return None;
    };
    let Amount::Count(counted) = &**of else {
        return None;
    };
    let mut yours = filter.0.clone();
    yours.push(Pred::ControlledBy(Ref::You));
    (counted.0 == yours).then_some(())?;
    let way = if *up { "up" } else { "down" };
    Some(format!(
        "Sacrifice half the {}, rounded {way}",
        phrase_text(counted, Form::Targets)?
    ))
}

/// "another Vampire or Zombie", "a Vampire or Zombie": one permanent of either of two subtypes.
fn w9c_either_subtype(r: &mut Reader<'_>) -> Option<Selector> {
    let other = r.word("another");
    if !other {
        (r.word("a") || r.word("an")).then_some(())?;
    }
    let first = super::selectors::subtype(r)?;
    r.word("or").then_some(())?;
    let second = super::selectors::subtype(r)?;
    let mut filter = vec![Pred::AnyOf(vec![
        Pred::Subtype(Subtype(first)),
        Pred::Subtype(Subtype(second)),
    ])];
    if other {
        filter.push(Pred::Other);
    }
    Some(Selector(filter))
}

/// Whether a predicate of a sacrificed permanent says what kind it is, or that it is another one.
fn is_cost_filter(pred: &Pred) -> bool {
    *pred == Pred::Other || describes_a_kind(pred) || matches!(pred, Pred::Named(_))
}

/// Whether the cost takes objects out of their zones (a sacrifice, a discard, an exile), which the effects name as
/// "the sacrificed creature's power".
pub(super) fn takes_objects(cost: &Cost) -> bool {
    cost.0.iter().any(|item| match item {
        CostItem::OneOf(costs) => costs.iter().any(takes_objects),
        other => matches!(
            other,
            CostItem::Sacrifice { .. }
                | CostItem::Discard { .. }
                | CostItem::ExileFromGraveyard { .. }
                | CostItem::ExileFromHand { .. }
                | CostItem::RevealFromHand { .. }
        ),
    })
}

/// The cost as the card prints it, parts in order: `{2}, {T}, Sacrifice ~`.
pub fn text(cost: &Cost) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut after_sacrifice = false;
    for item in &cost.0 {
        let part = ep29_remove_all_item(item).or_else(|| item_text(item))?;
        let single = matches!(item, CostItem::Sacrifice { filter, count }
            if *count == Amount::one() && !filter.0.contains(&Pred::Other));
        // "Sacrifice a Swamp and a Forest": a run of single sacrifices is one clause.
        match parts.last_mut() {
            Some(last) if single && after_sacrifice => {
                last.push_str(" and ");
                last.push_str(part.strip_prefix("Sacrifice ")?);
            }
            _ => parts.push(part),
        }
        after_sacrifice = single;
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// [`text`] of an ability that works from `zone`: its source is exiled from there.
pub fn text_from(cost: &Cost, zone: ZoneKind) -> Option<String> {
    let place = match zone {
        ZoneKind::Graveyard => return text(cost),
        ZoneKind::Hand => "Exile ~ from your hand",
        _ => "Exile ~",
    };
    text(cost).map(|text| text.replace("Exile ~ from your graveyard", place))
}

#[allow(clippy::too_many_lines)]
fn item_text(item: &CostItem) -> Option<String> {
    if let Some(text) = super::t20e_payments::t20e_exiled_to_graveyard_text(item) {
        return Some(text);
    }
    if let Some(text) = super::r2d_costs::r2d_item_text(item) {
        return Some(text);
    }
    if let Some(text) = super::r2e_costs::r2e_item_text(item) {
        return Some(text);
    }
    if let Some(text) = r4709_apart_text(item) {
        return (!text.is_empty()).then_some(text);
    }
    Some(match item {
        CostItem::Mana(mana) => mana.to_string(),
        CostItem::Tap => "{T}".to_owned(),
        CostItem::Untap => "{Q}".to_owned(),
        CostItem::PayLife(Amount::Half { of, up }) if **of == Amount::Life(Ref::You) => {
            format!(
                "Pay half your life, rounded {}",
                if *up { "up" } else { "down" }
            )
        }
        CostItem::PayLife(amount) => format!("Pay {} life", points_text(amount)?),
        CostItem::SacrificeSelf => "Sacrifice ~".to_owned(),
        CostItem::Unattach => "Unattach ~".to_owned(),
        CostItem::ExileSelf => "Exile ~ from your graveyard".to_owned(),
        CostItem::PayEnergy(Amount::Fixed(count)) if *count > 0 => {
            format!("Pay {}", "{E}".repeat(usize::try_from(*count).ok()?))
        }
        CostItem::PayEnergy(Amount::X) => "Pay X {E}".to_owned(),
        CostItem::Mill(count) => format!("Mill {}", cards_text(count)?),
        CostItem::R113BottomFromOneGraveyard { filter, count } if filter.is_empty() => format!(
            "Put {} from a single graveyard on the bottom of their owner's library",
            cards_text(count)?
        ),
        CostItem::ToLibrary {
            from,
            filter,
            count,
            bottom,
        } => {
            let mut said = filter.clone();
            said.0.extend([Pred::In(*from), Pred::OwnedBy(Ref::You)]);
            if *from == ZoneKind::Battlefield {
                return None;
            }
            let end = if *bottom { "the bottom" } else { "top" };
            format!("Put {} on {end} of your library", taken_text(&said, count)?)
        }
        CostItem::ExiledToGraveyard { filter, count }
            if filter.0 == [Pred::ExiledWith(Ref::This)] && *count == Amount::Fixed(1) =>
        {
            "Put a card exiled with ~ into its owner's graveyard".to_owned()
        }
        CostItem::DiscardRandom(count) => format!("Discard {} at random", cards_text(count)?),
        CostItem::Exert => "Exert ~".to_owned(),
        CostItem::Forage => "Forage".to_owned(),
        CostItem::CollectEvidence(total) => format!("Collect evidence {total}"),
        CostItem::R6702CollectEvidenceX => "Collect evidence X".to_owned(),
        CostItem::ExileCardTypes(types) => format!(
            "Exile any number of other cards from your graveyard with {} or more card types among them",
            count_word(*types)?
        ),
        CostItem::PutCounters { counter, count } => {
            format!("Put {} on ~", w2f_text(Some(counter), count)?)
        }
        CostItem::Blight(Amount::Fixed(1)) => {
            "Put a -1/-1 counter on a creature you control".to_owned()
        }
        CostItem::Sacrifice { filter, count } => sacrifice_text(filter, count)?,
        CostItem::Discard {
            count: Amount::Count(cards),
            filter: None,
        } if cards.0 == [Pred::In(ZoneKind::Hand), Pred::OwnedBy(Ref::You)] => {
            "Discard your hand".to_owned()
        }
        CostItem::Discard {
            count,
            filter: None,
        } => format!("Discard {}", cards_text(count)?),
        CostItem::Discard {
            count,
            filter: Some(filter),
        } => {
            let mut said = filter.clone();
            said.0
                .extend([Pred::In(ZoneKind::Hand), Pred::OwnedBy(Ref::You)]);
            let text = taken_text(&said, count)?;
            format!("Discard {}", text.strip_suffix(" from your hand")?)
        }
        CostItem::TapPermanents { filter, count } => tap_text(filter, count)?,
        CostItem::AlikeFromHand {
            discard,
            filter,
            count: Amount::Fixed(count),
            alike,
        } if *count > 1 => {
            let nonland = match filter.0.as_slice() {
                [] => "",
                [Pred::Not(not)] if **not == Pred::Type(CardType::Land) => "nonland ",
                _ => return None,
            };
            let number = count_word(u32::try_from(*count).ok()?)?;
            match (discard, alike) {
                (true, Alike::SameName) => {
                    format!("Discard {number} {nonland}cards with the same name")
                }
                (false, Alike::ShareColor) => {
                    format!("Reveal {number} {nonland}cards from your hand that share a color")
                }
                _ => return None,
            }
        }
        CostItem::Waterbend(Amount::Fixed(generic)) => format!("Waterbend {{{generic}}}"),
        CostItem::Waterbend(Amount::X) => "Waterbend {X}".to_owned(),
        CostItem::ExileFromGraveyard {
            filter,
            count,
            any_player: false,
        } if super::r4700_writers::r4700_top_cards_text(filter, count).is_some() => {
            super::r4700_writers::r4700_top_cards_text(filter, count)?
        }
        CostItem::ExileFromGraveyard {
            filter,
            count,
            any_player: false,
        } => {
            let mut said = filter.clone();
            said.0
                .extend([Pred::In(ZoneKind::Graveyard), Pred::OwnedBy(Ref::You)]);
            format!("Exile {}", taken_text(&said, count)?)
        }
        CostItem::ExileTotalValue {
            filter,
            total,
            symbols,
        } => {
            let mut said = filter.clone();
            said.0
                .extend([Pred::In(ZoneKind::Graveyard), Pred::OwnedBy(Ref::You)]);
            let cards = phrase_text(&said, Form::Targets)?;
            match symbols {
                None => {
                    format!("Exile any number of {cards} with total mana value {total} or greater")
                }
                Some(color) => format!(
                    "Exile any number of {cards} with {} or more {} mana symbols among their mana costs",
                    count_word(*total)?,
                    super::selectors::color_name(*color)
                ),
            }
        }
        CostItem::ExileFromHand { filter, count } => {
            let mut said = filter.clone();
            said.0
                .extend([Pred::In(ZoneKind::Hand), Pred::OwnedBy(Ref::You)]);
            format!("Exile {}", taken_text(&said, count)?)
        }
        CostItem::ExilePermanents { filter, count } => {
            let mut said = filter.clone();
            said.0.push(Pred::ControlledBy(Ref::You));
            format!("Exile {}", taken_text(&said, count)?)
        }
        CostItem::RevealFromHand { filter, count } => {
            let mut said = filter.clone();
            said.0
                .extend([Pred::In(ZoneKind::Hand), Pred::OwnedBy(Ref::You)]);
            format!("Reveal {}", taken_text(&said, count)?)
        }
        CostItem::OneOf(costs) => choice_text(costs)?,
        CostItem::ReturnToHand { filter, count } if *count == Amount::one() => {
            let mut said = filter.clone();
            said.0.push(Pred::ControlledBy(Ref::You));
            format!("Return {} to its owner's hand", taken_text(&said, count)?)
        }
        CostItem::RemoveCounters {
            counter,
            count,
            from: None,
        } => {
            format!("Remove {} from ~", w2f_text(counter.as_ref(), count)?)
        }
        CostItem::RemoveCounters {
            counter,
            count,
            from: Some(from),
        } => {
            let mut said = from.clone();
            // The payer's own permanents, said once whether or not the filter names the controller.
            if !said.0.contains(&Pred::ControlledBy(Ref::You)) {
                said.0.push(Pred::ControlledBy(Ref::You));
            }
            format!(
                "Remove {} from {}",
                w2f_text(counter.as_ref(), count)?,
                taken_text(&said, &Amount::one())?
            )
        }
        CostItem::Behold {
            filter,
            count,
            exile,
        } => match (count.is_one(), exile) {
            (_, false) => format!("Behold {}", taken_text(filter, count)?),
            (true, true) => format!("Behold {} and exile it", taken_text(filter, count)?),
            (false, true) => return None,
        },
        CostItem::OpponentGainsLife(amount) => format!("An opponent gains {amount} life"),
        other => return dk27_among_item(other),
    })
}

/// The words of a `RemoveCountersAmong` part ([`dk27_among_text`]); `None` for another part.
fn dk27_among_item(item: &CostItem) -> Option<String> {
    let CostItem::RemoveCountersAmong {
        counter,
        count,
        from,
    } = item
    else {
        return None;
    };
    dk27_among_text(counter.as_ref(), count, from)
}

/// "Tap an untapped creature you control", "Tap another untapped Rogue you control": untapped permanents the payer
/// controls, other than the source where the filter says so.
fn tap_text(filter: &Selector, count: &Amount) -> Option<String> {
    let mut said = filter.clone();
    let other = said.0.iter().position(|pred| *pred == Pred::Other);
    if let Some(at) = other {
        said.0.remove(at);
    }
    said.0
        .extend([Pred::Untapped, Pred::ControlledBy(Ref::You)]);
    let text = taken_text(&said, count)?;
    if other.is_none() {
        return Some(format!("Tap {text}"));
    }
    let rest = text
        .strip_prefix("an ")
        .or_else(|| text.strip_prefix("a "))?;
    Some(format!("Tap another {rest}"))
}

/// "a creature you control", "two untapped creatures you control": what a cost takes, in the words `phrase` reads.
fn taken_text(said: &Selector, count: &Amount) -> Option<String> {
    if *count == Amount::X {
        return Some(format!("X {}", phrase_text(said, Form::Targets)?));
    }
    let Amount::Fixed(number) = count else {
        // "cards from your graveyard equal to the number of opponents you have".
        return Some(format!(
            "{} equal to {}",
            phrase_text(said, Form::Targets)?,
            super::defining::value_text(count)?
        ));
    };
    if *number == 1 {
        let text = phrase_text(said, Form::Subject)?;
        // "another creature you control" takes no article of its own.
        if text.starts_with("another ") {
            return Some(text);
        }
        return Some(format!("{} {text}", article(&text)));
    }
    let text = phrase_text(said, Form::Targets)?;
    Some(format!(
        "{} {text}",
        count_word(u32::try_from(*number).ok().filter(|n| *n > 1)?)?
    ))
}

/// "a creature", "another creature", "two other creatures".
fn sacrifice_text(filter: &Selector, count: &Amount) -> Option<String> {
    if *count == Amount::one()
        && let Some(text) = super::t20e_payments::t20e_either_sacrifice_text(filter)
    {
        return Some(format!("Sacrifice {text}"));
    }
    if filter.0.is_empty() || !filter.0.iter().all(is_cost_filter) {
        return None;
    }
    if let Some(text) = r5506_half_sacrifice_text(filter, count) {
        return Some(text);
    }
    if *count == Amount::X {
        return Some(format!(
            "Sacrifice X {}",
            phrase_text(filter, Form::Targets)?
        ));
    }
    let Amount::Fixed(number) = count else {
        return None;
    };
    if *number == 1 {
        // A token the card names: "Sacrifice a token named Wood".
        let named = filter
            .0
            .contains(&Pred::Token)
            .then(|| super::rmt7_atoms::rmt7_named_phrase(filter, Form::Subject))
            .flatten();
        let text = named.or_else(|| phrase_text(filter, Form::Subject))?;
        return Some(if filter.0.contains(&Pred::Other) {
            format!("Sacrifice {text}")
        } else {
            format!("Sacrifice {} {text}", article(&text))
        });
    }
    let text = phrase_text(filter, Form::Targets)?;
    Some(format!(
        "Sacrifice {} {text}",
        count_word(u32::try_from(*number).ok().filter(|n| *n > 1)?)?
    ))
}

/// A cost with no choice in it: an "or" between the parts of an additional cost is read only by `alternatives`, so an
/// optional choice and a choice of an X stay with the table.
fn single_cost(r: &mut Reader<'_>) -> Option<Cost> {
    cost(r).filter(|cost| !cost.0.iter().any(|item| matches!(item, CostItem::OneOf(_))))
}

/// "As an additional cost to cast this spell, you may sacrifice an artifact.": a cost the caster may pay as the spell is
/// announced; without "you may" ("..., discard a card.") the caster must pay it.
pub(super) fn additional(r: &mut Reader<'_>) -> Option<Ability> {
    r.words("as an additional cost to cast").then_some(())?;
    r.source().then_some(())?;
    r.punct(',').then_some(())?;
    let required = !r.words("you may");
    let paid_in_mana = if required {
        None
    } else {
        r.attempt(|r| {
            r.word("pay").then_some(())?;
            mana(r).map(Cost::mana)
        })
    };
    let cost = match paid_in_mana {
        Some(cost) => cost,
        None if required => match r.attempt(alternatives) {
            Some(choice) => choice,
            None => single_cost(r)?,
        },
        None => single_cost(r)?,
    };
    // The caster announces the X of a required cost that counts it ("Pay X life", "sacrifice X creatures"); an `{X}` of
    // mana and the X of an optional cost are left.
    let mana_x = cost
        .0
        .iter()
        .any(|item| matches!(item, CostItem::Mana(mana) if mana.has_x()));
    if mana_x || (!required && cost.has_x()) {
        return None;
    }
    Some(Ability::AdditionalCost {
        cost,
        required,
        repeatable: false,
    })
}

/// "discard a card or pay 3 life", "sacrifice a creature, discard a card, or pay 4 life", "reveal a Giant card from your
/// hand or pay {2}": the caster pays one of the costs, each of one part.
fn alternatives(r: &mut Reader<'_>) -> Option<Cost> {
    let before = std::mem::replace(&mut r.x_free, false);
    let found = alternative_list(r);
    r.x_free = before;
    found
}

fn alternative_list(r: &mut Reader<'_>) -> Option<Cost> {
    let mut costs = vec![alternative(r)?];
    let mut chosen = false;
    loop {
        let comma = r.punct(',');
        let or = r.word("or");
        if !comma && !or {
            break;
        }
        chosen |= or;
        costs.push(alternative(r)?);
    }
    chosen.then(|| Cost(vec![CostItem::OneOf(costs)]))
}

/// One cost of a choice: "pay {2}" or a part.
fn alternative(r: &mut Reader<'_>) -> Option<Cost> {
    let paid = r.attempt(|r| {
        r.word("pay").then_some(())?;
        mana(r).map(Cost::mana)
    });
    paid.or_else(|| item(r).map(|item| Cost(vec![item])))
}

/// The words of a choice between costs: "Discard a card or pay 3 life", "Sacrifice a creature, discard a card, or pay 4 life".
fn choice_text(costs: &[Cost]) -> Option<String> {
    let mut words = Vec::new();
    for (at, cost) in costs.iter().enumerate() {
        let [item] = cost.0.as_slice() else {
            return None;
        };
        let text = match item {
            CostItem::Mana(mana) => format!("pay {mana}"),
            CostItem::OneOf(_) => return None,
            other => item_text(other)?,
        };
        words.push(if at == 0 { text } else { lowered(&text) });
    }
    match words.as_slice() {
        [] | [_] => None,
        [one, two] => Some(format!("{one} or {two}")),
        [rest @ .., last] => Some(format!("{}, or {last}", rest.join(", "))),
    }
}

/// `text` with its first letter in lower case.
pub(super) fn lowered(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_default(|first| first.to_lowercase().chain(chars).collect())
}

/// The sentences an additional cost is written as: the cost's own words, and "blight N" for a blight alone (CR 701.66).
pub(super) fn additional_texts(cost: &Cost, required: bool) -> Vec<String> {
    let mut out: Vec<String> = additional_text(cost, required).into_iter().collect();
    // A required cost of X things, where X may be 0, is "you may sacrifice any number of creatures".
    if required && cost.0.len() == 1 && cost.has_x() {
        let any: Vec<String> = out
            .iter()
            .filter_map(|text| {
                let body = text.strip_prefix("As an additional cost to cast ~, ")?;
                let (verb, rest) = body.cut_once(" X ")?;
                matches!(verb, "sacrifice" | "exile" | "discard" | "remove").then(|| {
                    format!("As an additional cost to cast ~, you may {verb} any number of {rest}")
                })
            })
            .collect();
        out.extend(any);
    }
    if let [CostItem::Blight(Amount::Fixed(count @ 1..))] = cost.0.as_slice() {
        let may = if required { "" } else { "you may " };
        out.push(format!(
            "As an additional cost to cast ~, {may}blight {count}."
        ));
    }
    out
}

/// The sentence an additional cost is written as; `None` for a cost the readers do not write.
fn additional_text(cost: &Cost, required: bool) -> Option<String> {
    let body = if let [CostItem::Mana(mana)] = cost.0.as_slice() {
        // The reader takes a cost of mana alone only after "you may".
        (!required).then(|| format!("pay {mana}"))?
    } else {
        let text = text(cost)?;
        let mut chars = text.chars();
        let first = chars.next()?;
        first.to_lowercase().chain(chars).collect()
    };
    let may = if required { "" } else { "you may " };
    Some(format!("As an additional cost to cast ~, {may}{body}."))
}

/// "Remove all charge counters from ~": every counter of the kind on the source, counted as the ability is announced;
/// "for each counter removed this way" reads the number (`Amount::CountersRemoved`).
fn ep29_remove_all(r: &mut Reader<'_>) -> Option<CostItem> {
    r.word("all").then_some(())?;
    let counter = super::counters::kind(r)?;
    r.need("counters from")?;
    r.source().then_some(())?;
    Some(CostItem::RemoveCounters {
        count: Amount::Counters {
            on: Ref::This,
            counter: counter.clone(),
        },
        counter: Some(counter),
        from: None,
    })
}

/// The words of a cost part that removes every counter of a kind from the source; `None` for another part.
fn ep29_remove_all_item(item: &CostItem) -> Option<String> {
    let CostItem::RemoveCounters {
        counter,
        count,
        from: None,
    } = item
    else {
        return None;
    };
    ep29_remove_all_text(counter.as_ref(), count)
}

/// The words of [`ep29_remove_all`]; `None` for another count.
fn ep29_remove_all_text(counter: Option<&CounterKind>, count: &Amount) -> Option<String> {
    let Amount::Counters {
        on: Ref::This,
        counter: all,
    } = count
    else {
        return None;
    };
    (Some(all) == counter).then_some(())?;
    Some(format!(
        "Remove all {} counters from ~",
        super::counters::kind_text(all)?
    ))
}

/// "half your life, rounded up" after "pay": half the payer's life total, rounded as it says.
fn r408_half_life(r: &mut Reader<'_>) -> Option<Amount> {
    r.need("half your life")?;
    r.punct(',').then_some(())?;
    let up = r.words("rounded up");
    if !up {
        r.need("rounded down")?;
    }
    Some(Amount::Half {
        of: Box::new(Amount::Life(Ref::You)),
        up,
    })
}

/// The part of "by tapping three untapped creatures you control with flying" after the verb: untapped permanents the
/// payer controls, of a kind and with any keyword.
pub(super) fn r4701_tap(r: &mut Reader<'_>) -> Option<CostItem> {
    let (form, count) = how_many(r)?;
    let mut filter = phrase(r, form)?;
    without(&mut filter, &Pred::Untapped)?;
    without(&mut filter, &Pred::ControlledBy(Ref::You))?;
    // "with flying" after "you control", which the phrase leaves.
    if r.word("with") {
        filter
            .0
            .push(Pred::HasKeyword(super::selectors::keyword(r)?));
    }
    filter
        .0
        .iter()
        .all(|pred| is_cost_filter(pred) || matches!(pred, Pred::HasKeyword(_)))
        .then_some(())?;
    Some(CostItem::TapPermanents { filter, count })
}

/// "Sacrifice an artifact or discard a nonland card" in the cost of an activated ability: `first` and the parts after
/// "or" are the alternatives the player chooses between as they activate it (CR 602.2b, `CostItem::OneOf`); `first` alone
/// without an "or".
fn r115_or(r: &mut Reader<'_>, first: CostItem) -> CostItem {
    if let Some(either) = r.attempt(|r| super::r2d_costs::r2d_sacrifice_or(r, &first)) {
        return either;
    }
    let mut rest = Vec::new();
    while let Some(next) = r.attempt(|r| {
        r.word("or").then_some(())?;
        alternative(r)
    }) {
        rest.push(next);
    }
    if rest.is_empty() {
        return first;
    }
    let mut costs = vec![Cost(vec![first])];
    costs.extend(rest);
    CostItem::OneOf(costs)
}
